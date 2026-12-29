//! Eén uitgang die de Stand van de server volgt (ADR 0001): de Ether, de Reserve, de Videowand, of het beeld van het
//! Voorbeeld voor een opname. Met of zonder venster; de lus die beelden vraagt bepaalt het tempo.

use std::fs::File;
use std::io::{LineWriter, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, ensure};
use gedeeld::volger::{Volger, volg};
use gedeeld::zaalprofiel::{Zaalprofiel, standaard};
use gedeeld::{Rol, Stand};
use heaven_gpu::Gpu;
use heaven_render::Timing;
use raw_window_handle::RawDisplayHandle;

use crate::app::Uitgang;
use crate::bestanden::Bron;
use crate::klok::{Beeldduur, Beeldklok};
use crate::kwaliteit::Kwaliteit;
use crate::samenstelling::{Getekend, Middelen, Samengesteld, Samensteller, Tijdstip, Werk};
use crate::volging::{Ontvangst, Verbinding};
use crate::zaal::Zaal;

/// Zo veel beelden achter elkaar mogen mislukken voordat de Renderer stopt en opnieuw start.
const MISLUKT: u32 = 100;

/// Wat elke uitgang nodig heeft.
#[derive(Clone, Debug)]
pub struct Instelling {
    pub rol: Rol,
    pub server: String,
    pub sleutel: String,
    pub zaal: Option<PathBuf>,
    /// Map met het Studiopakket voor AR.
    pub studio: Option<PathBuf>,
    /// Map voor de eigen kopie van lettertypes, logo's en foto's.
    pub kopie: PathBuf,
    /// Toon rol, volgnummer en verbinding in beeld.
    pub info: bool,
    /// De maat van het uiteindelijke beeld, ook bij een opname.
    pub maat: [u32; 2],
    /// PNG of reeks met supersampling. Metingen volgen de kwaliteit van de gekozen rol.
    pub opslaan: bool,
}

impl Instelling {
    fn bron(&self) -> Bron {
        Bron { adres: self.server.clone(), sleutel: self.sleutel.clone() }
    }

    pub fn volg(&self) -> Volger {
        volg(&self.server, &self.sleutel, self.rol)
    }
}

/// Een uitgang op de videokaart met zijn Zaal, opgewarmd: alle shaders zijn gebouwd en alles staat op de kaart.
pub struct Kant {
    pub uit: Uitgang,
    pub zaal: Option<Zaal>,
    pub middelen: Middelen,
}

/// Duurt openen langer dan zoveel seconden, zonder het lezen van de Zaal, dan zijn er shaders gebouwd die nog niet
/// bewaard waren.
const SHADERS_GEBOUWD: f64 = 3.0;

impl Kant {
    /// Na een update bouwt de engine eerst shaders, wat tientallen seconden kan duren. Zij bewaart die pas bij het sluiten,
    /// en een Renderer die omvalt of gestopt wordt, sluit niet. Daarom gaat de uitgang dan meteen een keer dicht en weer
    /// open: zo staat hij er de volgende keer snel, ook als dat midden in de uitzending is.
    pub fn open(i: &Instelling, scherm: Option<RawDisplayHandle>, met_studio: bool) -> Result<Self> {
        let begin = Instant::now();
        let kant = Self::laad(i, scherm, met_studio)?;
        let bouwen = begin.elapsed().as_secs_f64() - kant.uit.pakket_s;
        if bouwen < SHADERS_GEBOUWD {
            return Ok(kant);
        }
        eprintln!("INFO shaders gebouwd en bewaard in {bouwen:.1} s");
        kant.uit.sluit();
        Self::laad(i, scherm, met_studio)
    }

    fn laad(i: &Instelling, scherm: Option<RawDisplayHandle>, met_studio: bool) -> Result<Self> {
        let kwaliteit = Kwaliteit::voor(i.rol, i.opslaan);
        let maat = kwaliteit.tekenmaat(i.maat);
        let werkwijze = match kwaliteit {
            Kwaliteit::Voorbeeld => "Zaal op lagere resolutie",
            Kwaliteit::Live => "native",
            Kwaliteit::Opname => "vier monsters per pixel",
        };
        eprintln!("INFO {:?} tekent op {}x{} ({werkwijze})", i.rol, maat[0], maat[1]);
        let mut uit = Uitgang::voor_scherm(scherm, maat, kwaliteit.methode())?;
        // de Videowand toont nooit de Zaal
        let zaal = match i.zaal.as_ref().filter(|_| i.rol != Rol::Videowand) {
            Some(map) => {
                let map = std::fs::canonicalize(map).with_context(|| format!("--zaal {}", map.display()))?;
                let zaal = uit.laad_zaal(&map).with_context(|| format!("--zaal {}", map.display()))?;
                eprintln!("INFO Zaal geladen: {}, {:.2} s", zaal.profiel.naam, uit.pakket_s);
                Some(zaal)
            }
            None => None,
        };
        let mut middelen = Middelen::laad(&mut uit, maat, i.kopie.clone(), Some(i.bron()))?;
        if met_studio && i.rol != Rol::Videowand {
            middelen.laad_studio(&mut uit, i.studio.as_deref())?;
        }
        let mut kant = Self { uit, zaal, middelen };
        kant.warm()?;
        Ok(kant)
    }

    /// Het profiel van het zaalpakket: dat ligt vast.
    pub fn profiel(&self) -> Option<&Arc<Zaalprofiel>> {
        self.zaal.as_ref().map(|z| &z.profiel)
    }

    /// Een Stand zonder iets erin, voor zolang de server er geen gaf.
    pub fn lege_stand(&self) -> Stand {
        Stand { zaalprofiel: self.profiel().cloned().unwrap_or_else(standaard), ..Stand::default() }
    }

    fn warm(&mut self) -> Result<()> {
        let klok = Beeldklok::default();
        let mut samen = Samensteller::nieuw(Rol::Ether);
        samen.volg(&self.lege_stand(), &klok);
        let nu = Tijdstip { klok: &klok, uitzendtijd: 0.0, punt: None };
        samen.stap(&nu, &mut self.middelen, self.zaal.as_ref());
        let mut beeld = samen.beeld(&nu, &mut self.middelen, self.zaal.as_ref(), None);
        // met tekst, zodat ook die shaders er zijn
        beeld.met_info("-".into(), &self.middelen);
        match beeld {
            Samengesteld::Zaal(mut beeld) => self.uit.warm(&mut beeld),
            Samengesteld::Ander(frame) => {
                self.uit.ander_beeld(&frame)?;
                self.uit.wacht();
                Ok(())
            }
        }
    }

    /// Tekent dit beeld als er iets aan veranderde, of met `altijd` in elk geval.
    pub fn teken(&mut self, getekend: &mut Getekend, mut beeld: Samengesteld, altijd: bool) -> Result<(Werk, Vec<Timing>)> {
        let werk = getekend.kies(&mut beeld);
        if werk == Werk::Niets && !altijd {
            return Ok((werk, Vec::new()));
        }
        match beeld.teken(&mut self.uit, werk) {
            Ok(tijden) => Ok((werk, tijden)),
            Err(fout) => {
                getekend.vergeet();
                Err(fout)
            }
        }
    }
}

/// De uitzendtijd zolang de server nog geen camera's stuurt.
pub fn uitzendtijd(ontvangst: &Ontvangst, nu: Instant) -> f64 {
    let hier = || SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs_f64();
    ontvangst.camera.uitzendtijd(nu).unwrap_or_else(hier)
}

/// Vangt beelden op die niet getekend konden worden: het vorige beeld blijft dan staan.
#[derive(Debug, Default)]
pub struct Mislukt(u32);

impl Mislukt {
    /// `None` bij een fout. Pas na een hele reeks fouten achter elkaar geeft hij die door.
    pub fn vang<T>(&mut self, uitkomst: Result<T>) -> Result<Option<T>> {
        match uitkomst {
            Ok(goed) => {
                self.0 = 0;
                Ok(Some(goed))
            }
            Err(fout) => {
                if self.0 == 0 {
                    eprintln!("ERROR dit beeld is niet getekend: {fout:#}");
                }
                self.0 += 1;
                ensure!(self.0 < MISLUKT, "{MISLUKT} beelden achter elkaar mislukt: {fout:#}");
                Ok(None)
            }
        }
    }
}

/// Schrijft van elk beeld een regel in het bestand van `UITSLAGAVOND_TIJDEN`: milliseconden sinds de start, tot het beeld
/// naar de videokaart was, wat de videokaart aan een beeld kort hiervoor rekende, en wat er te tekenen was.
struct Tijden {
    begin: Instant,
    uit: LineWriter<File>,
}

impl Tijden {
    fn uit_omgeving() -> Result<Option<Self>> {
        let Some(pad) = std::env::var_os("UITSLAGAVOND_TIJDEN") else { return Ok(None) };
        Ok(Some(Self { begin: Instant::now(), uit: LineWriter::new(File::create(pad)?) }))
    }

    fn schrijf(&mut self, nu: Instant, werk: Werk, videokaart: &[Timing]) -> Result<()> {
        let ms = |d: Duration| d.as_secs_f64() * 1000.0;
        let kaart: f32 = videokaart.iter().map(|t| t.ms).sum();
        writeln!(self.uit, "{:.2} {:.2} {kaart:.2} {werk:?}", ms(nu - self.begin), ms(nu.elapsed()))?;
        Ok(())
    }
}

/// Eén uitgang in de tijd.
pub struct Uitzending {
    signalen: Option<crate::signalen::Zender>,
    paneel: bool,
    rol: Rol,
    info: bool,
    volger: Volger,
    pub ontvangst: Ontvangst,
    klok: Beeldklok,
    duur: Beeldduur,
    kant: Kant,
    samen: Samensteller,
    getekend: Getekend,
    mislukt: Mislukt,
    tijden: Option<Tijden>,
    /// Reken elk beeld helemaal door, ook als de Zaal stilstaat. Voor een meting.
    pub altijd_alles: bool,
}

impl Uitzending {
    pub fn open(i: &Instelling, scherm: Option<RawDisplayHandle>) -> Result<Self> {
        // de Stand komt binnen terwijl de Zaal laadt
        let volger = i.volg();
        let kant = Kant::open(i, scherm, true)?;
        let mut samen = Samensteller::nieuw(i.rol);
        samen.volg(&kant.lege_stand(), &Beeldklok::default());
        Ok(Self {
            signalen: (scherm.is_some() && matches!(i.rol, Rol::Ether | Rol::Reserve))
                .then(crate::signalen::Zender::default),
            paneel: false,
            rol: i.rol,
            info: i.info,
            volger,
            ontvangst: Ontvangst::default(),
            klok: Beeldklok::default(),
            duur: Beeldduur::default(),
            kant,
            samen,
            getekend: Getekend::default(),
            mislukt: Mislukt::default(),
            tijden: Tijden::uit_omgeving()?,
            altijd_alles: false,
        })
    }

    pub fn uit(&mut self) -> &mut Uitgang {
        &mut self.kant.uit
    }

    pub fn volgnummer(&self) -> Option<u64> {
        self.ontvangst.huidig.as_ref().map(|s| s.volgnummer)
    }

    /// Geeft de server een Opdracht, zoals een tik op de Videowand.
    pub fn stuur(&self, opdracht: gedeeld::Opdracht) {
        self.volger.opdrachtzender().stuur(opdracht);
    }

    /// Eén stap van de klok en één beeld. Mislukt het tekenen, dan komt er geen nieuw beeld (`None`) en blijft het vorige
    /// staan.
    pub fn beeld(&mut self, nu: Instant) -> Result<Option<Vec<Timing>>> {
        self.klok.stap(self.duur.tot(nu));
        let eerste = self.ontvangst.huidig.is_none();
        if self.ontvangst.ontvang(&self.volger.gebeurtenissen, self.kant.profiel())? {
            if eerste {
                // tot nu toe stond er een lege Stand: wat de server geeft, staat er meteen
                self.samen = Samensteller::nieuw(self.rol);
            }
            let stand = &self.ontvangst.huidig.as_ref().context("een nieuwe Stand")?.stand;
            self.kant.middelen.bestanden.volg(stand);
            self.samen.volg(stand, &self.klok);
        }
        let uitkomst = self.teken(nu);
        let getekend = self.mislukt.vang(uitkomst)?;
        if let Some(z) = &mut self.signalen
            && let Some(s) = &self.ontvangst.huidig
        {
            let actief = getekend.is_some() && matches!(self.ontvangst.verbinding, Verbinding::Verbonden);
            if let Some(storing) = z.stap(
                self.rol,
                &s.stand,
                &self.samen.zaal,
                self.klok.nu(),
                self.paneel,
                actief,
            ) {
                self.stuur(gedeeld::Opdracht::MeldGeluid {
                    uitgang: self.rol,
                    storing,
                });
            }
        }
        let Some((werk, videokaart)) = getekend else {
            return Ok(None);
        };
        if let Some(tijden) = &mut self.tijden {
            tijden.schrijf(nu, werk, &videokaart)?;
        }
        Ok(Some(videokaart))
    }

    fn teken(&mut self, nu: Instant) -> Result<(Werk, Vec<Timing>)> {
        let (gpu, renderer) = self.kant.uit.kaart();
        self.kant.middelen.bestanden.ontvang(gpu, renderer);
        let uitzendtijd = uitzendtijd(&self.ontvangst, nu);
        let tijdstip = Tijdstip { klok: &self.klok, uitzendtijd, punt: self.ontvangst.punt(self.rol, nu) };
        let Kant { uit, zaal, middelen } = &mut self.kant;
        let uitzicht = self.samen.stap(&tijdstip, middelen, zaal.as_ref());
        // de camera die klaarstaat, heeft bij Take zijn beeld al op de videokaart
        let volgende = self.ontvangst.punt(Rol::Voorbeeld, nu);
        let stand = self.ontvangst.huidig.as_ref();
        let studio = middelen.studios(uit, stand, &self.klok, volgende, uitzicht.as_slice())?.pop().flatten();
        if let Some(melding) = middelen.trackingmelding() {
            self.volger.trackingzender().stuur(melding);
        }
        self.paneel = studio.as_ref().is_some_and(|s| s.paneel);
        let mut beeld = self.samen.beeld(&tijdstip, middelen, zaal.as_ref(), studio);
        if self.info {
            beeld.met_info(self.inforegel(), &self.kant.middelen);
        }
        if self.altijd_alles {
            self.getekend.kies(&mut beeld);
            return Ok((Werk::Alles, beeld.teken(&mut self.kant.uit, Werk::Alles)?));
        }
        self.kant.teken(&mut self.getekend, beeld, true)
    }

    fn inforegel(&self) -> String {
        let volgnummer = self.volgnummer().map_or("-".to_string(), |v| v.to_string());
        let staat = match &self.ontvangst.verbinding {
            Verbinding::Zoeken => "zoekt de server".to_string(),
            Verbinding::Verbonden => "verbonden".to_string(),
            Verbinding::Geweigerd(reden) => format!("geweigerd: {reden}"),
            Verbinding::Verbroken(_) => "geen verbinding".to_string(),
        };
        format!("{:?} · volgnummer {volgnummer} · {staat}", self.rol)
    }

    /// Wacht hooguit `geduld` tot de eerste Stand er is, met zijn lettertypes en logo's.
    pub fn wacht_op_stand(&mut self, geduld: Duration) -> Result<()> {
        let tot = Instant::now() + geduld;
        while self.ontvangst.huidig.is_none() && Instant::now() < tot {
            self.beeld(Instant::now())?;
            std::thread::sleep(Duration::from_millis(10));
        }
        let (gpu, renderer) = self.kant.uit.kaart();
        self.kant.middelen.bestanden.wacht(gpu, renderer, tot.saturating_duration_since(Instant::now()));
        Ok(())
    }

    pub fn videokaart(&self) -> &Gpu {
        self.kant.uit.gpu()
    }

    pub fn sluit(self) {
        self.kant.uit.sluit();
    }
}

/// Wat het programma teruggeeft: 2 als de Regie of de installateur iets anders moet kiezen, anders 1.
pub fn foutcode(fout: &anyhow::Error) -> ExitCode {
    eprintln!("ERROR {fout:#}");
    ExitCode::from(if fout.is::<crate::volging::VerkeerdeZaal>() { 2 } else { 1 })
}

//! Beelden zonder venster: een draaiboek van Standen op een vaste klok van 50 beelden per seconde ([`Opname`]), en van een
//! [`Uitzending`] die de server volgt één beeld (`--beeld`), een reeks (`--reeks`) of een meting (`--meet`).

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, ensure};
use gedeeld::{Rol, Stand};
use heaven_render::{Ink, Timing};
use serde::{Deserialize, Serialize};

use crate::app::Uitgang;
use crate::klok::Beeldklok;
use crate::kwaliteit::Kwaliteit;
use crate::samenstelling::{Getekend, Middelen, Samengesteld, Samensteller, Tijdstip, Werk};
use crate::uitzending::Uitzending;
use crate::volging::zonder_camera;
use crate::zaal::Zaal;

/// Hoe lang één beeld duurt.
pub const BEELD: Duration = Duration::from_millis(20);
/// De uitzendtijd van het eerste beeld, in seconden: vast, zodat dezelfde opname steeds dezelfde beelden geeft.
const UITZENDTIJD: f64 = 1_800_000_000.0;
/// Zo lang wacht een opname op haar lettertypes, logo's en foto's.
const GEDULD: Duration = Duration::from_secs(30);

/// Wat er wanneer gebeurt. De eerste Stand staat er meteen, zoals bij het starten van de Renderer; elke volgende komt met
/// haar animatie in beeld.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Draaiboek {
    /// Hoe lang de opname duurt, in seconden.
    pub duur_s: f64,
    pub stappen: Vec<Stap>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Stap {
    pub op_s: f64,
    /// Zoals `stand` in het antwoord van `GET /api/stand`.
    pub stand: Stand,
}

/// Een uitgang van de Ether die in het geheugen tekent.
pub struct Opname {
    uit: Uitgang,
    maat: [u32; 2],
    getekend: Getekend,
    zaal: Option<Zaal>,
    pub klok: Beeldklok,
    samen: Samensteller,
    pub middelen: Middelen,
    stand: Option<Stand>,
    /// Vanaf hier keek de camera in het vorige beeld van de Zaal.
    vorig_standpunt: Option<String>,
}

impl Opname {
    #[cfg(test)]
    pub(crate) fn alleen_direct_licht(&mut self, aan: bool) {
        self.uit.kaart().1.straight = aan;
        self.getekend.vergeet();
    }
    /// Opname met vier monsters per pixel, met de Zaal uit de map `zaal` of zonder.
    pub fn open(zaal: Option<PathBuf>, kopie: PathBuf, maat: [u32; 2]) -> Result<Self> {
        Self::met_kwaliteit(zaal, kopie, maat, Kwaliteit::Opname)
    }

    /// Ook voor beeldproeven die precies de kwaliteit van een live-uitgang moeten meten.
    pub fn met_kwaliteit(zaal: Option<PathBuf>, kopie: PathBuf, maat: [u32; 2], kwaliteit: Kwaliteit) -> Result<Self> {
        let tekenmaat = kwaliteit.tekenmaat(maat);
        let mut uit = Uitgang::zonder_zaal(tekenmaat, kwaliteit.methode())?;
        let zaal = zaal.map(|map| uit.laad_zaal(&map)).transpose()?;
        let middelen = Middelen::laad(&mut uit, tekenmaat, kopie, None)?;
        let mut samen = Samensteller::nieuw(Rol::Ether);
        samen.leeg = [0.0, 0.0, 0.0, 1.0];
        Ok(Self {
            uit,
            maat,
            getekend: Getekend::default(),
            zaal,
            klok: Beeldklok::default(),
            samen,
            middelen,
            stand: None,
            vorig_standpunt: None,
        })
    }

    /// Wat er zonder Zaal achter de Graphics staat.
    pub fn leeg(&mut self, inkt: Ink) {
        self.samen.leeg = inkt;
    }

    /// Volgt een nieuwe Stand en wacht tot de bestanden die zij noemt er zijn.
    pub fn volg(&mut self, stand: &Stand) -> Result<()> {
        let mut stand = stand.clone();
        if let Some(zaal) = &self.zaal {
            stand.zaalprofiel = zaal.profiel.clone();
        }
        let bestanden = &mut self.middelen.bestanden;
        bestanden.volg(&stand);
        let (gpu, renderer) = self.uit.kaart();
        ensure!(bestanden.wacht(gpu, renderer, GEDULD), "niet alle bestanden zijn klaar");
        self.samen.volg(&stand, &self.klok);
        self.stand = Some(stand);
        Ok(())
    }

    /// Tekent het beeld van dit moment. Geeft wat de videokaart per onderdeel nam, van een beeld kort hiervoor.
    pub fn teken(&mut self) -> Result<Vec<Timing>> {
        self.teken_met_rust(true)
    }

    /// Een tijdproef tekent ook een stilstaande Zaal telkens opnieuw.
    pub(crate) fn teken_met_rust(&mut self, rust_toestaan: bool) -> Result<Vec<Timing>> {
        let (gpu, renderer) = self.uit.kaart();
        self.middelen.bestanden.ontvang(gpu, renderer);
        let nu = Tijdstip {
            klok: &self.klok,
            uitzendtijd: UITZENDTIJD + f64::from(self.klok.nu().sinds(Beeldklok::default().nu())),
            punt: self.stand.as_ref().and_then(|s| zonder_camera(s, Rol::Ether)),
        };
        self.samen.stap(&nu, &mut self.middelen, self.zaal.as_ref());
        let mut samengesteld = self.samen.beeld(&nu, &mut self.middelen, self.zaal.as_ref(), None);
        let standpunt = match &samengesteld {
            Samengesteld::Zaal(_) => self.stand.as_ref().map(|s| s.camera.standpunt.clone()),
            Samengesteld::Ander(_) => None,
        };
        if let Samengesteld::Zaal(beeld) = &mut samengesteld
            && self.vorig_standpunt != standpunt
        {
            self.uit.warm(beeld)?;
            beeld.frame.cut = false;
            self.getekend = Getekend::default();
        }
        self.vorig_standpunt = standpunt;
        let werk = self.getekend.kies(&mut samengesteld);
        let werk = if rust_toestaan { werk } else { Werk::Alles };
        samengesteld.teken(&mut self.uit, werk).inspect_err(|_| self.getekend.vergeet())
    }

    /// Hoeveel Stoelen de Zaal heeft.
    pub fn stoelen(&self) -> Option<usize> {
        self.zaal.as_ref().map(|z| z.profiel.stoelaantal)
    }

    /// Het laatste beeld: vier bytes per pixel, van boven naar beneden.
    pub fn lees(&mut self) -> Result<Vec<u8>> {
        self.uit.wacht();
        lees_op_maat(&mut self.uit, self.maat)
    }

    /// Speelt het draaiboek af en geeft elk beeld aan `per_beeld`, met zijn nummer en de tijden van [`Self::teken`].
    pub fn speel(
        &mut self,
        boek: &Draaiboek,
        mut per_beeld: impl FnMut(&mut Self, usize, Vec<Timing>) -> Result<()>,
    ) -> Result<()> {
        let beelden = (boek.duur_s / BEELD.as_secs_f64()).ceil() as usize + 1;
        let mut stappen = boek.stappen.iter().peekable();
        for i in 0..beelden {
            while let Some(stap) = stappen.next_if(|s| s.op_s <= i as f64 * BEELD.as_secs_f64()) {
                self.volg(&stap.stand)?;
            }
            let tijden = self.teken()?;
            per_beeld(self, i, tijden)?;
            self.klok.stap(BEELD);
        }
        Ok(())
    }

    pub fn sluit(self) {
        self.uit.sluit();
    }
}

/// Lees de volledige opname terug. Meetbeelden en beelden van een live-uitgang hebben
/// hun uiteindelijke maat al. Een opname heeft twee keer zoveel rijen en kolommen.
pub fn lees_op_maat(uit: &mut Uitgang, maat: [u32; 2]) -> Result<Vec<u8>> {
    let getekend = uit.kaart().1.size();
    if getekend == maat {
        return uit.lees();
    }
    ensure!(getekend == Kwaliteit::Opname.tekenmaat(maat), "onverwachte tekenmaat {getekend:?} voor {maat:?}");
    Ok(halveer(&uit.lees()?, maat[0] as usize))
}

/// Middel 2 × 2 pixels in lineair licht. Een donkere rand naast wit zou bij middelen in
/// sRGB te dik worden. De tabellen houden machtsverheffen buiten de lus over de pixels.
fn halveer(bron: &[u8], breedte: usize) -> Vec<u8> {
    use std::sync::LazyLock;
    static LICHT: LazyLock<[usize; 256]> = LazyLock::new(|| {
        std::array::from_fn(|i| {
            let c = i as f32 / 255.;
            let l = if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) };
            (l * 4095.).round() as usize
        })
    });
    static SRGB: LazyLock<[u8; 4096]> = LazyLock::new(|| {
        std::array::from_fn(|i| {
            let l = i as f32 / 4095.;
            let c = if l <= 0.0031308 { 12.92 * l } else { 1.055 * l.powf(1. / 2.4) - 0.055 };
            (c * 255.).round() as u8
        })
    });
    let (licht, srgb) = (&*LICHT, &*SRGB);
    let rij = breedte * 8;
    let mut uit = Vec::with_capacity(bron.len() / 4);
    for paar in bron.chunks_exact(rij * 2) {
        let (boven, onder) = paar.split_at(rij);
        for (a, b) in boven.as_chunks::<8>().0.iter().zip(onder.as_chunks::<8>().0) {
            for k in 0..3 {
                let som = licht[a[k] as usize] + licht[a[k + 4] as usize] + licht[b[k] as usize] + licht[b[k + 4] as usize];
                uit.push(srgb[(som + 2) / 4]);
            }
            uit.push(((u16::from(a[3]) + u16::from(a[7]) + u16::from(b[3]) + u16::from(b[7]) + 2) / 4) as u8);
        }
    }
    uit
}

/// Zo lang wacht een opname op een Stand van de server.
const WACHT_OP_STAND: Duration = Duration::from_secs(60);
/// Beelden tussen de Stand en `--beeld`, tot de ruis in de Zaal weg is.
const TOT_BEELD: u32 = 50;
/// Beelden die bij een meting niet meetellen.
const OPWARMEN: u32 = 120;

/// Roept `per_beeld` steeds `tempo` keer per seconde aan tot die `false` geeft. Een beeld dat te lang duurt, schuift de
/// volgende op en haalt niets in.
pub fn in_tempo(tempo: f64, mut per_beeld: impl FnMut(Instant) -> Result<bool>) -> Result<()> {
    let duur = Duration::from_secs_f64(1.0 / tempo.max(0.2));
    let mut volgende = Instant::now();
    loop {
        let nu = Instant::now();
        if !per_beeld(nu)? {
            return Ok(());
        }
        volgende = volgend_beeld(volgende, duur, Instant::now());
        std::thread::sleep(volgende.saturating_duration_since(Instant::now()));
    }
}

/// Wanneer het volgende beeld begint. Duurde dit beeld te lang, dan meteen, zonder de gemiste beelden in te halen.
fn volgend_beeld(vorige: Instant, duur: Duration, nu: Instant) -> Instant {
    (vorige + duur).max(nu)
}

/// Tekent tot de Stand met minstens dit volgnummer binnen is.
fn tot_volgnummer(u: &mut Uitzending, tempo: f64, volgnummer: u64) -> Result<()> {
    let begin = Instant::now();
    in_tempo(tempo, |nu| {
        ensure!(begin.elapsed() < WACHT_OP_STAND, "geen Stand met volgnummer {volgnummer} binnen {WACHT_OP_STAND:?}");
        u.beeld(nu)?;
        Ok(u.volgnummer().is_none_or(|v| v < volgnummer))
    })?;
    u.wacht_op_stand(GEDULD)
}

fn als_png(rgba: Vec<u8>, [breed, hoog]: [u32; 2], pad: &Path) -> Result<()> {
    let beeld = image::RgbaImage::from_raw(breed, hoog, rgba).context("een heel beeld")?;
    image::DynamicImage::ImageRgba8(beeld).to_rgb8().save(pad).with_context(|| pad.display().to_string())
}

/// `--beeld`: één beeld zodra de Stand binnen is.
pub fn neem_beeld(u: &mut Uitzending, maat: [u32; 2], tempo: f64, volgnummer: u64, pad: &Path) -> Result<()> {
    tot_volgnummer(u, tempo, volgnummer)?;
    let mut nog = TOT_BEELD;
    in_tempo(tempo, |nu| {
        nog -= u32::from(u.beeld(nu)?.is_some());
        Ok(nog > 0)
    })?;
    als_png(lees_op_maat(u.uit(), maat)?, maat, pad)?;
    eprintln!("INFO beeld opgeslagen: {}", pad.display());
    Ok(())
}

/// Wat `--reeks` opslaat.
pub struct Reeks {
    pub map: PathBuf,
    pub volgnummer: u64,
    pub elke: Duration,
    pub duur: Duration,
}

/// `--reeks`: vanaf de Stand met het volgnummer steeds een PNG. Ze heten `000.png`, `001.png`, ...
pub fn neem_reeks(u: &mut Uitzending, maat: [u32; 2], tempo: f64, reeks: &Reeks) -> Result<()> {
    std::fs::create_dir_all(&reeks.map).with_context(|| reeks.map.display().to_string())?;
    tot_volgnummer(u, tempo, reeks.volgnummer)?;
    let begin = Instant::now();
    let mut schrijvers = Vec::new();
    in_tempo(tempo, |nu| {
        u.beeld(nu)?;
        if begin.elapsed() >= reeks.elke * schrijvers.len() as u32 {
            let (rgba, pad) = (lees_op_maat(u.uit(), maat)?, reeks.map.join(format!("{:03}.png", schrijvers.len())));
            // een PNG schrijven duurt lang: dat gebeurt naast het tekenen
            schrijvers.push(std::thread::spawn(move || als_png(rgba, maat, &pad)));
        }
        Ok(begin.elapsed() <= reeks.duur)
    })?;
    let aantal = schrijvers.len();
    for s in schrijvers {
        s.join().map_err(|_| anyhow::anyhow!("een beeld is niet opgeslagen"))??;
    }
    eprintln!("INFO {aantal} beelden in {}", reeks.map.display());
    Ok(())
}

/// Het rapport van `--meet`.
#[derive(Serialize, Debug)]
pub struct Rapport {
    pub beelden: usize,
    pub seconden: f64,
    pub gemiddeld_ms: f64,
    pub p50_ms: f64,
    pub p99_ms: f64,
    pub p999_ms: f64,
    pub max_ms: f64,
    pub boven_20ms: usize,
}

/// Percentielen van de tijden in milliseconden (dichtstbijzijnde rang).
pub fn rapport(tijden_ms: &[f64]) -> Option<Rapport> {
    let mut s = tijden_ms.to_vec();
    s.sort_by(f64::total_cmp);
    let max_ms = *s.last()?;
    let p = |q: f64| s[((s.len() as f64 * q).ceil() as usize).clamp(1, s.len()) - 1];
    let som: f64 = s.iter().sum();
    Some(Rapport {
        beelden: s.len(),
        seconden: som / 1000.0,
        gemiddeld_ms: som / s.len() as f64,
        p50_ms: p(0.5),
        p99_ms: p(0.99),
        p999_ms: p(0.999),
        max_ms,
        boven_20ms: s.iter().filter(|t| **t > 20.0).count(),
    })
}

/// `--meet`: beelden zo snel als het kan, en na elk beeld wachten tot de videokaart klaar is. Elk beeld wordt helemaal
/// doorgerekend, ook als de Zaal stilstaat. Geeft of 99% van de beelden op tijd was voor 50 per seconde.
pub fn meet(u: &mut Uitzending, duur: Duration, uitslag: Option<&Path>) -> Result<bool> {
    u.altijd_alles = true;
    let (mut tijden, mut begin, mut vorige) = (Vec::new(), None, Instant::now());
    let mut opgewarmd = 0;
    while begin.is_none_or(|b: Instant| b.elapsed() < duur) {
        ensure!(u.beeld(Instant::now())?.is_some(), "een beeld van de meting is mislukt");
        u.uit().wacht();
        let nu = Instant::now();
        if begin.is_some() {
            tijden.push((nu - vorige).as_secs_f64() * 1000.0);
        } else {
            opgewarmd += 1;
            if opgewarmd == OPWARMEN {
                eprintln!("INFO meting gestart: {duur:?}");
                begin = Some(nu);
            }
        }
        vorige = nu;
    }
    let rapport = rapport(&tijden).context("geen enkel beeld gemeten")?;
    let json = serde_json::to_string_pretty(&rapport)?;
    println!("{json}");
    if let Some(pad) = uitslag {
        std::fs::write(pad, &json).with_context(|| pad.display().to_string())?;
    }
    Ok(rapport.p99_ms < 20.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vier_monsters_per_pixel_zonder_donkere_randen_of_kleurverschuiving() {
        let mut bron = vec![];
        for i in 0..=255 {
            bron.extend([i, 255 - i, i, 255].repeat(2));
        }
        let uit = halveer(&bron.repeat(2), 256);
        assert_eq!(uit.len(), 256 * 4);
        for (i, &pixel) in uit.as_chunks::<4>().0.iter().enumerate() {
            assert_eq!(pixel, [i as u8, 255 - i as u8, i as u8, 255]);
        }
        let blok = [[0, 0, 0, 255], [255, 0, 255, 255], [255, 0, 0, 255], [0, 0, 0, 255]];
        assert_eq!(halveer(blok.as_flattened(), 1), [188, 0, 137, 255]);
    }

    #[test]
    fn percentielen_van_een_bekende_reeks_en_een_uitschieter() {
        // 1000 beelden van 1 tot 1000 ms / 100: p99 is het 990e beeld, 9,90 ms
        let r = rapport(&(1..=1000).map(|i| f64::from(i) / 100.0).collect::<Vec<_>>()).unwrap();
        assert_eq!((r.beelden, r.p50_ms, r.p99_ms, r.p999_ms, r.max_ms, r.boven_20ms), (1000, 5.0, 9.9, 9.99, 10.0, 0));
        let mut t = vec![10.0; 199];
        t.push(31.0);
        let r = rapport(&t).unwrap();
        assert_eq!((r.p99_ms, r.max_ms, r.boven_20ms), (10.0, 31.0, 1));
        assert!(rapport(&[]).is_none());
    }

    #[test]
    fn een_beeld_dat_te_lang_duurt_haalt_niets_in() {
        let (begin, duur) = (Instant::now(), Duration::from_millis(10));
        let ms = |n| begin + Duration::from_millis(n);
        // op tijd klaar: het volgende beeld begint op de tik
        assert_eq!(volgend_beeld(ms(0), duur, ms(4)), ms(10));
        // een beeld van 60 ms: meteen verder, en daarna weer in het gewone tempo
        assert_eq!(volgend_beeld(ms(10), duur, ms(70)), ms(70));
        assert_eq!(volgend_beeld(ms(70), duur, ms(73)), ms(80));

        let mut beelden = 0;
        in_tempo(1000.0, |_| {
            beelden += 1;
            Ok(beelden < 5)
        })
        .unwrap();
        assert_eq!(beelden, 5);
    }
}

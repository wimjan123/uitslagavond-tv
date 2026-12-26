//! Beelden en reeksen zonder venster: een draaiboek van Standen, getekend op een vaste klok van 50 beelden per seconde.

use std::path::PathBuf;
use std::time::Duration;

use anyhow::{Context, Result, ensure};
use gedeeld::{GenummerdeStand, Rol, Stand};
use heaven_render::{Base, Frame, Ink, PassId, Settle, Timing};
use serde::{Deserialize, Serialize};

use crate::app::Uitgang;
use crate::bestanden::Bestanden;
use crate::graphic::{self, Beeldmoment};
use crate::klok::Beeldklok;
use crate::layout2d::Laag;
use crate::volging::Ontvangst;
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
    zaal: Option<Zaal>,
    maat: [u32; 2],
    /// Wat er zonder Zaal achter de Graphics staat.
    pub leeg: Ink,
    pub klok: Beeldklok,
    pub bestanden: Bestanden,
    laag: Laag,
    ontvangst: Ontvangst,
    glasplaten: PassId,
    /// Het vorige beeld kwam uit de Zaal, vanaf dit Standpunt.
    vorig_standpunt: Option<String>,
}

impl Opname {
    /// Met de Zaal uit de map `zaal`, of zonder. `kopie` is de map met bestanden ([`crate::bestanden`]).
    pub fn open(zaal: Option<PathBuf>, kopie: PathBuf, maat: [u32; 2], methode: Settle) -> Result<Self> {
        let (mut uit, zaal) = match zaal {
            Some(map) => Uitgang::open(&map, maat, methode).map(|(uit, zaal)| (uit, Some(zaal)))?,
            None => (Uitgang::zonder_zaal(maat, methode)?, None),
        };
        let (gpu, renderer) = uit.kaart();
        let glasplaten = graphic::laad_glasplaten(gpu, renderer)?;
        Ok(Self {
            uit,
            zaal,
            maat,
            leeg: [0.0, 0.0, 0.0, 1.0],
            klok: Beeldklok::default(),
            bestanden: Bestanden::new(kopie, None),
            laag: Laag::ether(),
            ontvangst: Ontvangst::default(),
            glasplaten,
            vorig_standpunt: None,
        })
    }

    /// Volgt een nieuwe Stand en wacht tot de bestanden die zij noemt er zijn.
    pub fn volg(&mut self, stand: &Stand) -> Result<()> {
        let mut stand = stand.clone();
        if let Some(zaal) = &self.zaal {
            stand.zaalprofiel = zaal.profiel.clone();
            self.ontvangst.zaal.volg(&zaal.profiel, &stand, Rol::Ether, &self.klok);
        }
        self.bestanden.volg(&stand);
        let (gpu, renderer) = self.uit.kaart();
        ensure!(self.bestanden.wacht(gpu, renderer, GEDULD)?, "niet alle bestanden zijn klaar");
        self.laag.volg(&stand, &stand.zaalprofiel, &self.klok)?;
        self.ontvangst.huidig = Some(GenummerdeStand { volgnummer: 0, stand });
        Ok(())
    }

    /// Tekent het beeld van dit moment. Geeft wat de videokaart per onderdeel nam, van een beeld kort hiervoor.
    pub fn teken(&mut self) -> Result<Vec<Timing>> {
        let (gpu, renderer) = self.uit.kaart();
        self.bestanden.ontvang(gpu, renderer)?;
        let nu = Beeldmoment {
            klok: &self.klok,
            uitzendtijd: UITZENDTIJD + f64::from(self.klok.nu().sinds(Beeldklok::default().nu())),
            maat: self.maat,
            opbouw: self.ontvangst.zaal.opbouw(),
            glasplaten: self.glasplaten,
        };
        let deel = graphic::teken(&self.laag, &mut self.bestanden, &nu);
        let Some(zaal) = self.zaal.as_ref().filter(|_| !deel.bedekt) else {
            self.vorig_standpunt = None;
            let mut frame = Frame { base: Base::Clear(self.leeg), ..Default::default() };
            deel.over(&mut frame);
            return self.uit.ander_beeld(&frame);
        };
        let stand = &self.ontvangst.huidig.as_ref().context("volg eerst een Stand")?.stand;
        let standpunt = stand.camera.standpunt.clone();
        let punt = self.ontvangst.punt(Rol::Ether, std::time::Instant::now()).context("geen Standpunt")?;
        let mut beeld = self.ontvangst.zaal.beeld(zaal, punt, self.maat, &self.klok);
        deel.over_zaal(&mut beeld.frame, self.maat);
        if self.vorig_standpunt.as_ref() != Some(&standpunt) {
            self.uit.warm(&mut beeld)?;
            beeld.frame.cut = false;
            self.vorig_standpunt = Some(standpunt);
        }
        self.uit.teken(&mut beeld, false)
    }

    /// Hoeveel Stoelen de Zaal heeft.
    pub fn stoelen(&self) -> Option<usize> {
        self.zaal.as_ref().map(|z| z.profiel.stoelaantal)
    }

    /// Het laatste beeld: vier bytes per pixel, van boven naar beneden.
    pub fn lees(&mut self) -> Result<Vec<u8>> {
        self.uit.wacht();
        self.uit.lees()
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

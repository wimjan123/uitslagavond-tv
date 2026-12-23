//! AR in een virtuele studio: de derde wereld naast de Zaal en de Kaart, in Provinciale Staten.
//!
//! Een Studiopakket (`docs/studiopakket.md`) levert een studio als vaste camerastanden, elk met een
//! beeld en een dieptekaart. De Renderer zet daar het AR-paneel in: een glazen plaat op de tafel met
//! de Kaart of één Provincie. Wat vóór het paneel staat, dekt het af.
//!
//! De camerastanden zijn gewone Standpunten in [`Wereld::Studio`], zodat Zet klaar, Take, Fade en
//! Knippen werken zoals bij de Zaal en de Kaart. Wat het paneel toont, is een eigen laag
//! ([`Arbeeld`]) die met Take in de Ether komt en met Uit beeld weer in de tafel zakt.

use std::path::Path;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::camera::{CameraOvergang, Camerastand, NaAankomst, OvergangSoort, Standpunt};
use crate::cijfers::Partij;
use crate::kaart::Wereld;
use crate::kaartbeeld::Kaartbeeld;
use crate::onderdeel::Onderdeel;
use crate::{Herkomst, Opdracht, Stand, Uitzendmodus, Weigering};

/// Wat er op het AR-paneel staat. De kleuren en Zetels volgen steeds de laatste cijfers, zoals bij
/// het Kaartbeeld.
#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(tag = "soort")]
#[ts(export)]
pub enum Arbeeld {
    /// Alleen de studio. Na Take verdwijnt het paneel.
    Leeg,
    /// Heel Nederland: elke Provincie in de kleur van haar grootste Partij.
    Nederland,
    /// Eén Provincie met haar grootste Partijen.
    Provincie { provincie: Onderdeel },
}

/// Een camerastand van de studio.
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq)]
#[ts(export)]
pub struct Studiostand {
    pub nummer: u16,
    pub naam: String,
    pub stand: Camerastand,
    /// Hoeveel groter het beeld in het pakket is dan wat de camera toont. Binnen die rand kan de
    /// camera draaien en zoomen.
    pub overscan: f32,
}

/// Een camera met bewegend beeld: een opname uit het Studiopakket, en later een echte camera.
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq)]
#[ts(export)]
pub struct Studiocamera {
    pub nummer: u16,
    pub naam: String,
    /// Ongeveer waar de camera staat, tot de tracking hem gevonden heeft.
    pub stand: Camerastand,
}

/// Waar de ledwand van de studio staat: het midden, en hoe groot hij is, in meter.
#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, PartialEq)]
#[ts(export)]
pub struct Ledwand {
    pub positie: [f32; 3],
    pub breedte: f32,
    pub hoogte: f32,
}

/// Hoe goed een Renderer de camera in het beeld volgt.
#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[ts(export)]
pub enum Trackingstand {
    /// Het paneel staat vast in het beeld.
    Vast,
    /// Even geen houvast: het paneel gaat door op de laatste beweging.
    Onzeker,
    /// De camera is niet te vinden, en het paneel is weg.
    Kwijt,
}

/// Wat een Renderer over zijn tracking meldt, hooguit een paar keer per seconde.
#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[ts(export)]
pub struct Trackingmelding {
    pub camera: u16,
    pub stand: Trackingstand,
    /// Hoeveel herkenbare punten van de studio passen.
    pub punten: u16,
}

/// Wat een vaste studiocamera doet zolang hij in beeld is. Zoals een cameraman het doet: één
/// beweging, één kant op, en daarna blijft het kader staan.
#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[ts(export)]
pub enum Studiobeweging {
    #[default]
    Stil,
    /// Heel langzaam inzoomen.
    In,
    /// Heel langzaam uitzoomen.
    Uit,
}

/// De virtuele studio die de server uit het Studiopakket las.
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq)]
#[ts(export)]
pub struct Studio {
    pub naam: String,
    pub standen: Vec<Studiostand>,
    /// Camera's met bewegend beeld, waarvan de Renderer de stand uit het beeld bepaalt.
    #[serde(default)]
    pub cameras: Vec<Studiocamera>,
    /// Of het pakket een ledwand heeft waarop de Renderer de Eerste Kamer kan zetten.
    #[serde(default)]
    pub ledwand: Option<Ledwand>,
    /// De ledwand toont de zetels van de Eerste Kamer.
    #[serde(default)]
    pub ledwand_aan: bool,
    /// Wat de vaste camera's doen zolang ze in beeld zijn.
    #[serde(default)]
    pub beweging: Studiobeweging,
    /// De camera waar de Ether het laatst stond: daar gaat hij heen vanaf de Kaart.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub laatste_camera: Option<String>,
}

/// Hoe groot het beeld op de ledwand is, in pixels.
pub const LEDWAND_PX: (u32, u32) = (1470, 997);

/// Hoeveel Partijen naast een Provincie op het paneel staan.
pub const PARTIJEN_OP_PANEEL: usize = 6;

impl Studio {
    /// Leest `studio.json` uit de map van het Studiopakket.
    pub fn laad(map: &Path) -> Result<Self, String> {
        let pad = map.join("studio.json");
        let tekst = std::fs::read_to_string(&pad).map_err(|e| format!("{}: {e}", pad.display()))?;
        let studio: Studio = serde_json::from_str(&tekst).map_err(|e| format!("{}: {e}", pad.display()))?;
        if studio.standen.is_empty() {
            return Err(format!("{}: geen camerastanden", pad.display()));
        }
        Ok(studio)
    }

    fn standpunten(&self) -> impl Iterator<Item = Standpunt> + '_ {
        let vast = self.standen.iter().map(|s| Standpunt {
            letter: studiosleutel(s.nummer),
            naam: s.naam.clone(),
            vast: true,
            toets: None,
            stand: s.stand,
            // de studio bestaat alleen vanaf zijn camera's: ertussen is niets om doorheen te bewegen
            overgang: CameraOvergang { soort: OvergangSoort::Knippen, ..CameraOvergang::default() },
            na_aankomst: NaAankomst::Statief { overscan: s.overscan, beweging: self.beweging },
            wereld: Wereld::Studio,
            provincie: None,
        });
        let live = self.cameras.iter().map(|c| Standpunt {
            letter: camerasleutel(c.nummer),
            naam: c.naam.clone(),
            vast: true,
            toets: None,
            stand: c.stand,
            overgang: CameraOvergang { soort: OvergangSoort::Knippen, ..CameraOvergang::default() },
            na_aankomst: NaAankomst::Stil,
            wereld: Wereld::Studio,
            provincie: None,
        });
        vast.chain(live)
    }
}

/// De sleutel van het Standpunt van een camerastand van de studio.
pub fn studiosleutel(nummer: u16) -> String {
    format!("studio-{nummer}")
}

/// De sleutel van het Standpunt van een camera met bewegend beeld.
pub fn camerasleutel(nummer: u16) -> String {
    format!("camera-{nummer}")
}

/// Het nummer van de camera met bewegend beeld bij de sleutel van een Standpunt.
pub fn camera_van_sleutel(letter: &str) -> Option<u16> {
    letter.strip_prefix("camera-")?.parse().ok()
}

/// Hoeveel het beeld per seconde groter of kleiner wordt als de studiocamera zoomt. Zo langzaam
/// dat je de beweging voelt en niet ziet beginnen.
const ZOOM_PER_S: f32 = 0.006;
/// Zo lang doet de zoom over op gang komen, en over uitlopen, in seconden.
const ZOOM_ZACHT_S: f32 = 3.0;
/// Hoeveel krapper dan zijn vaste kader de camera hooguit inzoomt.
const ZOOM_IN: f32 = 1.12;
/// Hoeveel ruimer hij hooguit uitzoomt, met wat speling tot de rand van het studiobeeld.
fn zoom_uit(overscan: f32) -> f32 {
    (overscan * 0.95).max(1.0)
}

/// Hoe ver een beweging is na `s` seconden, in seconden op volle snelheid. De snelheid loopt in
/// [`ZOOM_ZACHT_S`] vloeiend op en voor het eind weer af, zonder knik.
fn gezoomd(s: f32, duur: f32) -> f32 {
    let op_gang = |s: f32| {
        let u = (s / ZOOM_ZACHT_S).clamp(0.0, 1.0);
        ZOOM_ZACHT_S * (u * u * u - u * u * u * u / 2.0) + (s - ZOOM_ZACHT_S).max(0.0)
    };
    let s = s.clamp(0.0, duur);
    if s < duur / 2.0 { op_gang(s) } else { duur - ZOOM_ZACHT_S - op_gang(duur - s) }
}

/// De zoom van een studiocamera vanaf `van`: hoe ver hij gaat (als logaritme van de beeldmaat, zodat
/// het tempo gelijk blijft), en hoe lang dat duurt in seconden.
fn studiozoom(vast: Camerastand, overscan: f32, van: Camerastand, beweging: Studiobeweging) -> (f32, f32) {
    let half = |s: Camerastand| (s.beeldhoek / 2.0).tan();
    let nu = (half(van) / half(vast)).ln();
    let weg = match beweging {
        Studiobeweging::Stil => 0.0,
        Studiobeweging::In => (-ZOOM_IN.ln() - nu).min(0.0),
        Studiobeweging::Uit => (zoom_uit(overscan).ln() - nu).max(0.0),
    };
    let duur = if weg == 0.0 { 0.0 } else { (weg.abs() / ZOOM_PER_S + ZOOM_ZACHT_S).max(2.0 * ZOOM_ZACHT_S) };
    (weg, duur)
}

/// Hoeveel seconden een studiocamera vanaf `van` beweegt. Daarna staat hij stil.
pub fn studiobeweging_duur(vast: Camerastand, overscan: f32, van: Camerastand, beweging: Studiobeweging) -> f32 {
    studiozoom(vast, overscan, van, beweging).1
}

/// Waar een studiocamera staat die `s` seconden geleden vanaf `van` aan zijn beweging begon
/// ([`NaAankomst::Statief`]). `vast` is zijn kader uit het Studiopakket.
pub fn studiobeweging(vast: Camerastand, overscan: f32, van: Camerastand, beweging: Studiobeweging, s: f32) -> Camerastand {
    let (weg, duur) = studiozoom(vast, overscan, van, beweging);
    if duur == 0.0 {
        return van;
    }
    let deel = gezoomd(s, duur) / (duur - ZOOM_ZACHT_S);
    Camerastand { beeldhoek: 2.0 * ((van.beeldhoek / 2.0).tan() * (weg * deel).exp()).atan(), ..van }
}

/// Houdt een camera met de gamepad op zijn statief: hij draait en zoomt, maar blijft op zijn plek
/// en binnen de rand van het studiobeeld.
pub fn op_statief(statief: Camerastand, overscan: f32, wens: Camerastand) -> Camerastand {
    let vol = (statief.beeldhoek / 2.0).tan() * overscan;
    let wijdst = 2.0 * ((statief.beeldhoek / 2.0).tan() * zoom_uit(overscan)).atan();
    let beeldhoek = wens.beeldhoek.clamp(statief.beeldhoek * 0.35, wijdst);
    let half = (beeldhoek / 2.0).tan();
    let marge = |h: f32, vol: f32| (vol.atan() - h.atan()).max(0.0) * 0.98;
    let (opzij, op) = (marge(half * 16.0 / 9.0, vol * 16.0 / 9.0), marge(half, vol));
    Camerastand {
        positie: statief.positie,
        draai: statief.draai + (wens.draai - statief.draai).clamp(-opzij, opzij),
        helling: statief.helling + (wens.helling - statief.helling).clamp(-op, op),
        beeldhoek,
    }
}

/// Een regel naast de Provincie op het paneel.
#[derive(Clone, Debug, PartialEq)]
pub struct Paneelregel {
    pub partij: Partij,
    pub getal: u16,
}

/// De tekst op het AR-paneel.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Paneeltekst {
    pub kop: String,
    pub regels: Vec<Paneelregel>,
}

impl Stand {
    /// Koppelt de studio uit het Studiopakket, of haalt hem weg.
    pub fn gebruik_studio(&mut self, studio: Option<Studio>) {
        // wat de Regie aanzette, blijft na een herstart aan
        let (beweging, ledwand_aan, laatste_camera) =
            self.studio.as_ref().map_or_else(Default::default, |s| (s.beweging, s.ledwand_aan, s.laatste_camera.clone()));
        self.studio = studio.map(|s| Studio { beweging, ledwand_aan: ledwand_aan && s.ledwand.is_some(), laatste_camera, ..s });
        self.ververs_studiostandpunten();
        let weg = |s: &Stand, l: &str| (l.starts_with("studio-") || camera_van_sleutel(l).is_some()) && s.standpunt(l).is_none();
        if self.camera.klaar_standpunt.as_deref().is_some_and(|l| weg(self, l)) {
            self.camera.klaar_standpunt = None;
        }
        if weg(self, &self.camera.standpunt) {
            self.camera.standpunt = crate::kaart::NEDERLAND.into();
        }
        if self.studio.is_none() {
            self.klaar_ar = None;
            self.ether_ar = None;
        }
    }

    pub(crate) fn ververs_studiostandpunten(&mut self) {
        self.standpunten.retain(|s| !(s.vast && s.wereld == Wereld::Studio));
        if let Some(studio) = self.studio.as_ref().filter(|_| self.uitzendmodus == Uitzendmodus::ProvincialeStaten) {
            let na = self.standpunten.iter().take_while(|s| s.vast).count();
            self.standpunten.splice(na..na, studio.standpunten().collect::<Vec<_>>());
        }
    }

    /// Zet een AR-beeld klaar met de camera waarmee het in beeld komt: de gekozen camera, anders de
    /// klaargezette, die van de Ether of waar die het laatst stond, en anders de eerste van het pakket.
    pub(crate) fn zet_ar_klaar(&mut self, ar: Arbeeld, standpunt: Option<&str>) -> Result<(), Weigering> {
        self.alleen_provinciale_staten()?;
        let studio = self.studio.as_ref().ok_or(Weigering::GeenStudio)?;
        let in_studio = |l: &str| self.standpunt(l).is_some_and(|s| s.wereld == Wereld::Studio);
        let letter = match standpunt {
            Some(l) if in_studio(l) => l.to_owned(),
            Some(l) => return Err(Weigering::GeenStudiostandpunt(l.into())),
            None => [self.camera.klaar_standpunt.as_deref(), Some(self.camera.standpunt.as_str()), studio.laatste_camera.as_deref()]
                .into_iter()
                .flatten()
                .find(|l| in_studio(l))
                .map_or_else(|| studiosleutel(studio.standen[0].nummer), str::to_owned),
        };
        self.wis_klaar();
        self.klaar_ar = Some(ar);
        self.camera.klaar_standpunt = Some(letter);
        Ok(())
    }

    /// Wisselt tussen het AR-paneel en dezelfde inhoud in volledig beeld, in één keer live. Alles
    /// gaat op een kopie, zodat een weigering halverwege niets verandert.
    pub(crate) fn zet_ar_volledig(&mut self, aan: bool, h: &Herkomst) -> Result<(), Weigering> {
        let wereld = self.wereld_van(&self.camera.standpunt);
        let mut nu = self.clone();
        // de sprong hoort bij Bewegen; een gekozen Fade of Knippen geldt voor Take
        nu.camera.overgang = None;
        if aan {
            if wereld != Wereld::Studio {
                return Err(Weigering::GeenArLive);
            }
            let provincie = match self.ether_ar {
                Some(Arbeeld::Provincie { provincie }) => Some(provincie),
                _ => None,
            };
            nu.pas_opdracht_toe(&Opdracht::ZetProvincieKlaar { provincie }, h)?;
            // het paneel kleurt altijd de grootste Partij
            nu.klaar_kaartbeeld = Some(Kaartbeeld { labels: provincie.is_none(), legenda: provincie.is_none(), ..Kaartbeeld::default() });
        } else {
            if wereld != Wereld::Kaart {
                return Err(Weigering::GeenKaartLive);
            }
            let ar = match self.standpunt(&self.camera.standpunt).and_then(|s| s.provincie) {
                Some(provincie) => Arbeeld::Provincie { provincie },
                None => Arbeeld::Nederland,
            };
            nu.wis_klaar();
            nu.zet_ar_klaar(ar, None)?;
        }
        nu.pas_opdracht_toe(&Opdracht::Toon { versie: None }, h)?;
        nu.camera.overgang = self.camera.overgang;
        if self.kan_tonen() {
            nu.klaar.clone_from(&self.klaar);
            nu.klaar_ar = self.klaar_ar;
            nu.klaar_kaartbeeld.clone_from(&self.klaar_kaartbeeld);
            nu.klaar_stoelbeeld.clone_from(&self.klaar_stoelbeeld);
            nu.klaar_stoelkleuren.clone_from(&self.klaar_stoelkleuren);
            nu.camera.klaar_standpunt.clone_from(&self.camera.klaar_standpunt);
        }
        *self = nu;
        Ok(())
    }

    pub(crate) fn zet_studiobeweging(&mut self, beweging: Studiobeweging, h: &Herkomst) -> Result<(), Weigering> {
        self.studio.as_mut().ok_or(Weigering::GeenStudio)?.beweging = beweging;
        self.ververs_studiostandpunten();
        // de camera in de Ether begint meteen, vanaf het kader waar hij nu staat
        if self.wereld_van(&self.camera.standpunt) == Wereld::Studio {
            self.camera.sinds = h.volgnummer;
        }
        Ok(())
    }

    /// Zet de zetels van de Eerste Kamer op de ledwand van de studio, of haalt ze weg.
    pub(crate) fn zet_ledwand(&mut self, aan: bool) -> Result<(), Weigering> {
        let studio = self.studio.as_mut().ok_or(Weigering::GeenStudio)?;
        if studio.ledwand.is_none() {
            return Err(Weigering::GeenLedwand);
        }
        studio.ledwand_aan = aan;
        Ok(())
    }

    /// De Blokken op de ledwand, in een vlak van [`LEDWAND_PX`]: de Eerste Kamer in staven, met de
    /// Doorrekening als die er is en anders de hoogste directe uitslag.
    pub fn ledwandblokken(&self) -> Vec<crate::sjabloon::IngevuldBlok> {
        if !self.studio.as_ref().is_some_and(|s| s.ledwand_aan) {
            return Vec::new();
        }
        let set = self.cijfers.set(crate::doorrekening::DOORREKENING).or_else(|| self.cijfers.hoogste_set(Onderdeel::EersteKamer));
        let Some(set) = set else { return Vec::new() };
        let invulling = crate::sjabloon::Invulling {
            set: Some(set.id.clone()),
            vorige_set: self.cijfers.vergelijkingsset(Onderdeel::EersteKamer).map(|v| v.id.clone()),
            ..Default::default()
        };
        crate::sjabloon::staven_op_ledwand().vul_in_voor(&invulling, &self.cijfers, &self.stijl, &self.zaalprofiel)
    }

    /// Het AR-beeld dat de Ether toont, of met `voorbeeld` wat er na Take te zien is.
    pub fn ar_in_beeld(&self, voorbeeld: bool) -> Option<Arbeeld> {
        let ar = if voorbeeld { self.klaar_ar.or(self.ether_ar) } else { self.ether_ar };
        ar.filter(|ar| *ar != Arbeeld::Leeg)
    }

    /// De tekst op het paneel, met de laatste cijfers.
    pub fn paneeltekst(&self, ar: Arbeeld) -> Paneeltekst {
        let mut regels: Vec<Paneelregel> = Vec::new();
        let mut kop = String::new();
        match ar {
            Arbeeld::Leeg => {}
            Arbeeld::Nederland => {
                kop = "Grootste partij".into();
                // in hoeveel Provincies elke Partij de grootste is
                let winnaars = crate::kaartbeeld::Kaartbeeld::default().kleuren(&self.cijfers, &self.stijl.kaart).winnaars;
                for (partij, _) in winnaars.values() {
                    if let Some(r) = regels.iter_mut().find(|r| r.partij.sleutel == *partij || r.partij.kort == *partij) {
                        r.getal += 1;
                    } else if let Some(p) = self.cijfers.partijen.iter().find(|p| p.sleutel == *partij || p.kort == *partij) {
                        regels.push(Paneelregel { partij: p.clone(), getal: 1 });
                    }
                }
            }
            Arbeeld::Provincie { provincie } => {
                kop = crate::kaart::indeling().provincies.iter().find(|p| p.code == provincie).map(|p| p.naam.clone()).unwrap_or_default();
                if let Some(set) = self.cijfers.hoogste_set(provincie) {
                    regels = set.zetels.iter().filter(|(_, n)| **n > 0).filter_map(|(sleutel, n)| {
                        Some(Paneelregel { partij: self.cijfers.partij(sleutel)?.clone(), getal: *n })
                    }).collect();
                }
            }
        }
        regels.sort_by(|a, b| b.getal.cmp(&a.getal).then_with(|| a.partij.sleutel.cmp(&b.partij.sleutel)));
        regels.truncate(PARTIJEN_OP_PANEEL);
        Paneeltekst { kop, regels }
    }
}

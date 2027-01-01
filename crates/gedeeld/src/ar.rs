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
use crate::kaartbeeld::{Kaartbeeld, Kaartmodus};
use crate::lagen::{LosseLagen, Voorbeeldlagen};
use crate::onderdeel::Onderdeel;
use crate::{Herkomst, Stand, Uitzendmodus, Weigering};

/// Wat er op het AR-paneel staat. De kleuren en Zetels volgen steeds de laatste cijfers, zoals bij
/// het Kaartbeeld.
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq, Eq)]
#[serde(tag = "soort")]
#[ts(export)]
pub enum Arbeeld {
    /// Alleen de studio. Na Take verdwijnt het paneel.
    Leeg,
    /// Heel Nederland: elke Provincie in de kleur van haar grootste Partij.
    Nederland,
    /// Eén Provincie met haar grootste Partijen.
    Provincie { provincie: Onderdeel },
    /// Eén Provincie met de grootste winst en het grootste verlies.
    ProvincieVerschil { provincie: Onderdeel },
    /// Heel Nederland op de sterkte van één Partij.
    Partijsterkte { partij: String },
    /// Heel Nederland op winst en verlies van één Partij.
    Partijverschil { partij: String },
    /// Welke Provincies binnen zijn.
    Binnen,
    /// De Eerste Kamer in het klein: elke Stoel op zijn plek, in de kleur van zijn Partij.
    EersteKamerZaal,
    /// De Eerste Kamer in staven, de grootste Partij links.
    EersteKamerStaven,
    /// De Zetels van het Kabinet in de Eerste Kamer, op weg naar de Meerderheid.
    Kabinet,
    /// Hetzelfde, met één Partij erbij: haalt het Kabinet het dan wel?
    KabinetMet { partij: String },
    /// De koplopers in alle provincies, zonder landelijke doorrekening.
    Zetellijn,
    ZetellijnProvincie { provincie: Onderdeel },
    /// De landelijke zetelverdeling, ook zonder kabinetskeuze.
    ZetellijnEersteKamer,
    ZetellijnKabinet,
    ZetellijnMet { partij: String },
}

impl Arbeeld {
    pub fn is_zetellijn(&self) -> bool {
        matches!(self, Self::Zetellijn | Self::ZetellijnEersteKamer | Self::ZetellijnProvincie { .. } | Self::ZetellijnKabinet | Self::ZetellijnMet { .. })
    }

    /// Het bijbehorende paneel voor een studio zonder vaste wand of dieptekaart.
    pub fn zonder_zetellijn(&self) -> Option<Self> {
        match self {
            Self::Zetellijn => Some(Self::Nederland),
            Self::ZetellijnProvincie { provincie } => Some(Self::Provincie { provincie: *provincie }),
            Self::ZetellijnEersteKamer => Some(Self::EersteKamerStaven),
            Self::ZetellijnKabinet => Some(Self::Kabinet),
            Self::ZetellijnMet { partij } => Some(Self::KabinetMet { partij: partij.clone() }),
            _ => None,
        }
    }

    /// De Provincie waar dit beeld over gaat.
    pub fn provincie(&self) -> Option<Onderdeel> {
        match self {
            Arbeeld::Provincie { provincie } | Arbeeld::ProvincieVerschil { provincie } | Arbeeld::ZetellijnProvincie { provincie } => Some(*provincie),
            _ => None,
        }
    }

    /// Hoe het land op het paneel kleurt. `None`: dit beeld heeft geen land, dus er is ook niets dat
    /// naar volledig beeld kan vliegen.
    pub fn kaartbeeld(&self) -> Option<Kaartbeeld> {
        let met = |modus, partij: Option<&String>| Some(Kaartbeeld { modus, partij: partij.cloned(), ..Kaartbeeld::default() });
        match self {
            Arbeeld::Nederland | Arbeeld::Provincie { .. } | Arbeeld::ProvincieVerschil { .. } => met(Kaartmodus::GrootstePartij, None),
            Arbeeld::Partijsterkte { partij } => met(Kaartmodus::Partijsterkte, Some(partij)),
            Arbeeld::Partijverschil { partij } => met(Kaartmodus::WinstEnVerlies, Some(partij)),
            Arbeeld::Binnen => met(Kaartmodus::Binnen, None),
            Arbeeld::Zetellijn | Arbeeld::ZetellijnEersteKamer | Arbeeld::ZetellijnProvincie { .. } | Arbeeld::ZetellijnKabinet | Arbeeld::ZetellijnMet { .. } => None,
            Arbeeld::Leeg | Arbeeld::EersteKamerZaal | Arbeeld::EersteKamerStaven | Arbeeld::Kabinet | Arbeeld::KabinetMet { .. } => None,
        }
    }

    /// Heel Nederland op het paneel met dezelfde kleuring als dit Kaartbeeld.
    pub(crate) fn van_kaartbeeld(kb: Option<&Kaartbeeld>) -> Arbeeld {
        match kb.map(|k| (k.modus, k.partij.clone())) {
            Some((Kaartmodus::Partijsterkte, Some(partij))) => Arbeeld::Partijsterkte { partij },
            Some((Kaartmodus::WinstEnVerlies, Some(partij))) => Arbeeld::Partijverschil { partij },
            Some((Kaartmodus::Binnen, _)) => Arbeeld::Binnen,
            _ => Arbeeld::Nederland,
        }
    }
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

/// Hoe snel een vaste studiocamera zoomt.
#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[ts(export)]
pub enum Studiotempo {
    /// Bijna niet te zien.
    Rustig,
    #[default]
    Gewoon,
    Vlot,
}

impl Studiotempo {
    /// Hoeveel het beeld per seconde groter of kleiner wordt.
    fn per_s(self) -> f32 {
        match self {
            Studiotempo::Rustig => 0.0035,
            Studiotempo::Gewoon => 0.006,
            Studiotempo::Vlot => 0.012,
        }
    }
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
    /// Hoe snel de vaste camera's zoomen.
    #[serde(default)]
    pub tempo: Studiotempo,
    /// De camera waar de Ether het laatst stond: daar gaat hij heen vanaf de Kaart.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub laatste_camera: Option<String>,
}

/// Hoe groot het beeld op de ledwand is, in pixels.
pub const LEDWAND_PX: (u32, u32) = (1470, 997);

/// Hoeveel Partijen naast een Provincie op het paneel staan.
pub const PARTIJEN_OP_PANEEL: usize = 6;
/// Hoeveel staven de Eerste Kamer op het glazen paneel hooguit heeft.
pub const STAVEN_OP_PANEEL: usize = 7;
/// Hoeveel Partijen er hooguit boven de kleine Eerste Kamer en onder de balk van het Kabinet staan.
pub const PARTIJEN_IN_RIJEN: usize = 8;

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
            na_aankomst: NaAankomst::Statief { overscan: s.overscan, beweging: self.beweging, tempo: self.tempo },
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
fn studiozoom(vast: Camerastand, overscan: f32, van: Camerastand, beweging: Studiobeweging, tempo: Studiotempo) -> (f32, f32) {
    let half = |s: Camerastand| (s.beeldhoek / 2.0).tan();
    let nu = (half(van) / half(vast)).ln();
    let weg = match beweging {
        Studiobeweging::Stil => 0.0,
        Studiobeweging::In => (-ZOOM_IN.ln() - nu).min(0.0),
        Studiobeweging::Uit => (zoom_uit(overscan).ln() - nu).max(0.0),
    };
    let duur = if weg == 0.0 { 0.0 } else { (weg.abs() / tempo.per_s() + ZOOM_ZACHT_S).max(2.0 * ZOOM_ZACHT_S) };
    (weg, duur)
}

/// Hoeveel seconden een studiocamera vanaf `van` beweegt. Daarna staat hij stil.
pub fn studiobeweging_duur(vast: Camerastand, overscan: f32, van: Camerastand, beweging: Studiobeweging, tempo: Studiotempo) -> f32 {
    studiozoom(vast, overscan, van, beweging, tempo).1
}

/// Waar een studiocamera staat die `s` seconden geleden vanaf `van` aan zijn beweging begon
/// ([`NaAankomst::Statief`]). `vast` is zijn kader uit het Studiopakket.
pub fn studiobeweging(vast: Camerastand, overscan: f32, van: Camerastand, beweging: Studiobeweging, tempo: Studiotempo, s: f32) -> Camerastand {
    let (weg, duur) = studiozoom(vast, overscan, van, beweging, tempo);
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
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS, Eq)]
#[ts(export)]
pub struct Paneelregel {
    pub partij: Partij,
    /// De Zetels, ook bij winst en verlies.
    pub getal: u16,
    /// Wat er naast het logo staat: de Zetels, of "+3" en "−2".
    pub tekst: String,
}

impl Paneelregel {
    pub(crate) fn zetels(partij: Partij, getal: u16) -> Self {
        Self { partij, getal, tekst: getal.to_string() }
    }

    fn verschil(partij: Partij, getal: u16, verschil: i32) -> Self {
        Self { partij, getal, tekst: crate::podiumbeeld::met_teken(verschil) }
    }

    /// Alle Partijen die er niet bij staan, samen.
    pub(crate) fn overig(getal: u16) -> Self {
        let partij = Partij {
            sleutel: crate::cijfers::OVERIG.into(),
            naam: "Overig".into(),
            kort: "overig".into(),
            kleur: String::from(crate::sjabloon::GRIJS),
            ..Partij::default()
        };
        Self::zetels(partij, getal)
    }
}

/// De balk van het Kabinet op het paneel.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Paneelbalk {
    pub zetels: u16,
    pub drempel: u16,
    pub alle: u16,
}

/// De tekst op het AR-paneel.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS, Eq)]
#[ts(export)]
pub struct Paneeltekst {
    pub kop: String,
    /// Klein onder de kop; leeg bij de meeste beelden.
    pub onder: String,
    pub regels: Vec<Paneelregel>,
    /// Alleen bij [`Arbeeld::Kabinet`].
    pub balk: Option<Paneelbalk>,
}

impl Stand {
    /// Koppelt de studio uit het Studiopakket, of haalt hem weg.
    pub fn gebruik_studio(&mut self, studio: Option<Studio>) {
        // wat de Regie aanzette, blijft na een herstart aan
        let (beweging, tempo, ledwand_aan, laatste_camera) =
            self.studio.as_ref().map_or_else(Default::default, |s| (s.beweging, s.tempo, s.ledwand_aan, s.laatste_camera.clone()));
        self.studio = studio.map(|s| Studio { beweging, tempo, ledwand_aan: ledwand_aan && s.ledwand.is_some(), laatste_camera, ..s });
        self.ververs_studiostandpunten();
        let weg = |s: &Stand, l: &str| (l.starts_with("studio-") || camera_van_sleutel(l).is_some()) && s.standpunt(l).is_none();
        if self.camera.klaar_standpunt.as_deref().is_some_and(|l| weg(self, l)) {
            self.zet_camera_klaar(None);
        }
        if weg(self, &self.camera.standpunt) {
            self.camera.standpunt = crate::kaart::NEDERLAND.into();
        }
        if self.studio.is_none() {
            self.wis_ar();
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
        self.controleer_ar(&ar)?;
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
        self.avond.klaar = None;
        self.zet_voorbeeldlagen(Voorbeeldlagen {
            graphic: None,
            los: LosseLagen { ar: Some(ar), standpunt: Some(letter), ..Default::default() },
        });
        Ok(())
    }

    /// Weigert een AR-beeld waar nog niets voor te tonen is.
    pub(crate) fn controleer_ar(&self, ar: &Arbeeld) -> Result<(), Weigering> {
        if let Some(basis) = ar.zonder_zetellijn() {
            return self.controleer_ar(&basis);
        }
        match ar {
            Arbeeld::Partijsterkte { partij } | Arbeeld::Partijverschil { partij } => {
                self.cijfers.partij(partij).ok_or_else(|| Weigering::KaartbeeldOnbekendePartij(partij.clone()))?;
            }
            Arbeeld::EersteKamerZaal | Arbeeld::EersteKamerStaven => {
                self.eerste_kamer_set()?;
            }
            Arbeeld::Kabinet => {
                self.eerste_kamer_set()?;
                if self.kabinet.is_empty() {
                    return Err(Weigering::GeenKabinet);
                }
            }
            Arbeeld::KabinetMet { partij } => {
                self.controleer_ar(&Arbeeld::Kabinet)?;
                self.cijfers.partij(partij).ok_or_else(|| Weigering::KaartbeeldOnbekendePartij(partij.clone()))?;
            }
            Arbeeld::Provincie { provincie } | Arbeeld::ProvincieVerschil { provincie } if !provincie.is_provincie() => {
                return Err(Weigering::GeenProvincieInRonde);
            }
            _ => {}
        }
        Ok(())
    }

    pub(crate) fn zet_studiobeweging(&mut self, beweging: Studiobeweging, tempo: Option<Studiotempo>, h: &Herkomst) -> Result<(), Weigering> {
        let studio = self.studio.as_mut().ok_or(Weigering::GeenStudio)?;
        studio.beweging = beweging;
        studio.tempo = tempo.unwrap_or(studio.tempo);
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
        let ar = if voorbeeld { self.klaar_ar.as_ref().or(self.ether_ar.as_ref()) } else { self.ether_ar.as_ref() };
        ar.filter(|ar| **ar != Arbeeld::Leeg).cloned()
    }

    /// De tekst op het paneel, met de laatste cijfers.
    pub fn paneeltekst(&self, ar: &Arbeeld) -> Paneeltekst {
        let c = &self.cijfers;
        let mut uit = Paneeltekst::default();
        // per Provincie met een vergelijkingsset: winst en verlies
        let verschillen = |p: Onderdeel| c.hoogste_set(p).and_then(|s| c.winst_en_verlies(&s.id)).unwrap_or_default();
        match ar {
            Arbeeld::Zetellijn | Arbeeld::ZetellijnEersteKamer | Arbeeld::ZetellijnProvincie { .. } | Arbeeld::ZetellijnKabinet | Arbeeld::ZetellijnMet { .. } => {
                return self.paneeltekst(&ar.zonder_zetellijn().expect("zetellijn"));
            }
            Arbeeld::Leeg => {}
            Arbeeld::Nederland => {
                uit.kop = "Grootste partij".into();
                // in hoeveel Provincies elke Partij de grootste is
                let winnaars = Kaartbeeld::default().kleuren(c, &self.stijl.kaart).winnaars;
                let binnen = Onderdeel::PROVINCIES
                    .into_iter()
                    .filter(|o| c.hoogste_set(*o).is_some())
                    .count();
                if binnen > winnaars.len() {
                    uit.onder = format!("{} provincies onbeslist", binnen - winnaars.len())
                }
                let mut regels: Vec<(Partij, u16)> = Vec::new();
                for (partij, _) in winnaars.values() {
                    if let Some(r) = regels.iter_mut().find(|r| r.0.sleutel == *partij || r.0.kort == *partij) {
                        r.1 += 1;
                    } else if let Some(p) = c.partijen.iter().find(|p| p.sleutel == *partij || p.kort == *partij) {
                        regels.push((p.clone(), 1));
                    }
                }
                uit.regels = op_grootte(regels, PARTIJEN_OP_PANEEL);
            }
            Arbeeld::Provincie { provincie } => {
                uit.kop = provincienaam(*provincie);
                uit.onder = c.hoogste_set(*provincie).map(|s| s.bronregel()).unwrap_or_default();
                uit.regels = c
                    .hoogste_set(*provincie)
                    .map(|s| op_grootte(self.zetels_per_partij(s), PARTIJEN_OP_PANEEL))
                    .unwrap_or_default();
            }
            Arbeeld::ProvincieVerschil { provincie } => {
                uit.kop = provincienaam(*provincie);
                uit.onder = c.hoogste_set(*provincie).map(|s| s.bronregel()).unwrap_or_default();
                let mut v = verschillen(*provincie);
                v.retain(|r| r.verschil != 0);
                // wie het meest won of verloor, van winst naar verlies
                v.sort_by_key(|r| std::cmp::Reverse((r.verschil.unsigned_abs(), r.zetels)));
                v.truncate(PARTIJEN_OP_PANEEL);
                v.sort_by_key(|r| std::cmp::Reverse((r.verschil, r.zetels)));
                uit.regels = v
                    .into_iter()
                    .filter_map(|r| Some(Paneelregel::verschil(c.partij(&r.partij)?.clone(), r.zetels, r.verschil)))
                    .collect();
            }
            Arbeeld::Partijsterkte { partij } | Arbeeld::Partijverschil { partij } => {
                let Some(p) = c.partij(partij) else { return uit };
                uit.kop = p.kort.clone();
                let zetels = Onderdeel::PROVINCIES.into_iter().filter_map(|o| c.hoogste_set(o)).map(|s| s.zetels_van(partij)).sum::<u32>() as u16;
                if matches!(ar, Arbeeld::Partijsterkte { .. }) {
                    uit.onder = "zetels in de provincies".into();
                    uit.regels = vec![Paneelregel::zetels(p.clone(), zetels)];
                } else {
                    uit.onder = "winst en verlies".into();
                    let som = Onderdeel::PROVINCIES.into_iter().flat_map(verschillen).filter(|r| r.partij == *partij).map(|r| r.verschil).sum();
                    uit.regels = vec![Paneelregel::verschil(p.clone(), zetels, som)];
                }
            }
            Arbeeld::Binnen => {
                let n = Onderdeel::PROVINCIES.into_iter().filter(|o| c.hoogste_set(*o).is_some()).count();
                uit.kop = format!("{n} van {} binnen", Onderdeel::PROVINCIES.len());
            }
            Arbeeld::EersteKamerZaal | Arbeeld::EersteKamerStaven => {
                let Ok(set) = self.eerste_kamer_set() else { return uit };
                (uit.kop, uit.onder) = ("Eerste Kamer".into(), self.setregel(set));
                let alle = self.zetels_per_partij(set);
                let te_veel = *ar == Arbeeld::EersteKamerZaal && alle.len() > PARTIJEN_IN_RIJEN;
                uit.regels = op_grootte(alle, if te_veel { PARTIJEN_IN_RIJEN - 1 } else { STAVEN_OP_PANEEL.max(PARTIJEN_IN_RIJEN) });
                if te_veel {
                    // elke Stoel hoort ergens bij: de kleine Partijen en een onbesliste Zetel samen
                    let genoemd = uit.regels.iter().map(|r| r.getal).sum::<u16>();
                    uit.regels.push(Paneelregel::overig(crate::doorrekening::EK_ZETELS.saturating_sub(genoemd)));
                }
            }
            Arbeeld::Kabinet | Arbeeld::KabinetMet { .. } => {
                let Ok(set) = self.eerste_kamer_set() else { return uit };
                uit.kop = "Kabinet".into();
                let mut kabinet = self.coalitiecontext.clone().unwrap_or_default().partijen_in(set, &self.kabinet);
                if let Arbeeld::KabinetMet { partij } = ar
                    && !kabinet.contains(partij)
                    && let Some(p) = c.partij(partij)
                {
                    uit.kop = format!("Kabinet met {}", p.kort);
                    kabinet.push(partij.clone());
                }
                let alleen = self.zetels_per_partij(set).into_iter().filter(|(p, _)| kabinet.contains(&p.sleutel)).collect();
                uit.regels = op_grootte(alleen, PARTIJEN_IN_RIJEN);
                let zetels = uit.regels.iter().map(|r| r.getal).sum::<u16>();
                let alle = crate::doorrekening::EK_ZETELS;
                let telling = crate::coalitie::Telling { zetels: zetels.into(), drempel: u32::from(alle / 2 + 1) };
                uit.onder = telling.regel();
                uit.balk = Some(Paneelbalk { zetels, drempel: alle / 2 + 1, alle });
            }
        }
        uit
    }

    /// "Prognose" bij de Doorrekening, en anders de naam van de set.
    pub(crate) fn setregel(&self, set: &crate::cijfers::Cijferset) -> String {
        set.bronregel()
    }

    fn zetels_per_partij(&self, set: &crate::cijfers::Cijferset) -> Vec<(Partij, u16)> {
        set.zetels.iter().filter(|(_, n)| **n > 0).filter_map(|(p, n)| Some((self.cijfers.partij(p)?.clone(), *n))).collect()
    }

    /// De Stoelen van de kleine Eerste Kamer op het paneel: de plek van bovenaf (x naar rechts, z naar
    /// de Voorzitter, in meter) en de kleur. Leeg zonder cijfers.
    pub fn stoelen_op_paneel(&self) -> Vec<([f32; 2], crate::Kleur)> {
        let volgorde = self.uitslagvolgorde.bepaal(&self.cijfers);
        let Some(z) = self.eerste_kamer_set().ok()
            .and_then(|s| crate::uitslagindeling::Zetelstand::van_in_vaste_volgorde(&volgorde, &self.cijfers, &s.id))
        else {
            return Vec::new();
        };
        let kleuren = z.op_grootte().stoelkleuren_in(&self.zaalprofiel);
        self.zaalprofiel.stoelen.iter().map(|s| [s.positie[0], s.positie[2]]).zip(kleuren).collect()
    }
}

pub fn provincienaam(o: Onderdeel) -> String {
    crate::kaart::indeling().provincies.iter().find(|p| p.code == o).map(|p| p.naam.clone()).unwrap_or_default()
}

/// De grootste Partijen eerst, bij gelijke Zetels op hun sleutel.
fn op_grootte(mut regels: Vec<(Partij, u16)>, aantal: usize) -> Vec<Paneelregel> {
    regels.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.sleutel.cmp(&b.0.sleutel)));
    regels.truncate(aantal);
    regels.into_iter().map(|(p, n)| Paneelregel::zetels(p, n)).collect()
}

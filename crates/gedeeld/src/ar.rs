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
use crate::onderdeel::Onderdeel;
use crate::{Herkomst, Stand, Uitzendmodus, Weigering};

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

/// De virtuele studio die de server uit het Studiopakket las.
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq)]
#[ts(export)]
pub struct Studio {
    pub naam: String,
    pub standen: Vec<Studiostand>,
    /// De camera draait en zoomt langzaam, om te zien of het paneel op zijn plek blijft.
    #[serde(default)]
    pub beweegt: bool,
}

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
        self.standen.iter().map(|s| Standpunt {
            letter: studiosleutel(s.nummer),
            naam: s.naam.clone(),
            vast: true,
            toets: None,
            stand: s.stand,
            // de studio bestaat alleen vanaf zijn camera's: ertussen is niets om doorheen te bewegen
            overgang: CameraOvergang { soort: OvergangSoort::Knippen, ..CameraOvergang::default() },
            na_aankomst: NaAankomst::Statief { overscan: s.overscan, zweeft: self.beweegt },
            wereld: Wereld::Studio,
            provincie: None,
        })
    }
}

/// De sleutel van het Standpunt van een camerastand van de studio.
pub fn studiosleutel(nummer: u16) -> String {
    format!("studio-{nummer}")
}

/// Waar een camera staat die `s` seconden zweeft ([`NaAankomst::Statief`]): hij draait en zoomt
/// rustig om zijn eigen plek, vanuit stilstand, en blijft binnen de rand van het studiobeeld.
pub fn zweef(stand: Camerastand, overscan: f32, s: f32) -> Camerastand {
    use std::f32::consts::TAU;
    let begin = (s / 4.0).clamp(0.0, 1.0);
    let kracht = begin * begin * (3.0 - 2.0 * begin);
    let half = (stand.beeldhoek / 2.0).tan();
    // de vrije rand opzij en boven, als hoek
    let rand = |h: f32| ((h * overscan).atan() - h.atan()) * 0.8;
    Camerastand {
        draai: stand.draai + kracht * rand(half * 16.0 / 9.0) * (TAU * s / 15.0).sin(),
        helling: stand.helling + kracht * rand(half) * (TAU * s / 11.0).sin(),
        beeldhoek: stand.beeldhoek * (1.0 - kracht * 0.12 * (0.5 - 0.5 * (TAU * s / 19.0).cos())),
        ..stand
    }
}

/// Houdt een camera met de gamepad op zijn statief: hij draait en zoomt, maar blijft op zijn plek
/// en binnen de rand van het studiobeeld.
pub fn op_statief(statief: Camerastand, overscan: f32, wens: Camerastand) -> Camerastand {
    let vol = (statief.beeldhoek / 2.0).tan() * overscan;
    let beeldhoek = wens.beeldhoek.clamp(statief.beeldhoek * 0.35, statief.beeldhoek);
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
        // een Regie die de beweging aanzette, houdt die na een herstart
        let beweegt = self.studio.as_ref().is_some_and(|s| s.beweegt);
        self.studio = studio.map(|s| Studio { beweegt, ..s });
        self.ververs_studiostandpunten();
        let weg = |s: &Stand, l: &str| l.starts_with("studio-") && s.standpunt(l).is_none();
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
    /// klaargezette of die van de Ether, en anders de eerste van het pakket.
    pub(crate) fn zet_ar_klaar(&mut self, ar: Arbeeld, standpunt: Option<&str>) -> Result<(), Weigering> {
        self.alleen_provinciale_staten()?;
        let studio = self.studio.as_ref().ok_or(Weigering::GeenStudio)?;
        let in_studio = |l: &str| self.standpunt(l).is_some_and(|s| s.wereld == Wereld::Studio);
        let letter = match standpunt {
            Some(l) if in_studio(l) => l.to_owned(),
            Some(l) => return Err(Weigering::GeenStudiostandpunt(l.into())),
            None => [self.camera.klaar_standpunt.as_deref(), Some(self.camera.standpunt.as_str())]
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

    pub(crate) fn zet_studiobeweging(&mut self, aan: bool, h: &Herkomst) -> Result<(), Weigering> {
        self.studio.as_mut().ok_or(Weigering::GeenStudio)?.beweegt = aan;
        self.ververs_studiostandpunten();
        // de camera in de Ether begint meteen met bewegen, of gaat terug naar zijn vaste stand
        if self.wereld_van(&self.camera.standpunt) == Wereld::Studio {
            self.camera.knip = true;
            self.camera.sinds = h.volgnummer;
        }
        Ok(())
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

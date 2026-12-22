//! De verkiezing en Zaal waarvoor de Regie de uitzending voorbereidt.

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::camerarit::Camerarit;
use crate::zaalprofiel::{self, Zaalprofiel};
use crate::{Stand, Standpunt, Weigering};

#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[ts(export)]
pub enum Uitzendmodus {
    #[default]
    TweedeKamer,
    ProvincialeStaten,
}

/// De gegevens uit het actieve zaalprofiel die het dashboard nodig heeft om de Zaal te schetsen.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Zaalplattegrond {
    /// Posities (x, z) in de volgorde van de stoelkleuren op de draad.
    pub stoelen: Vec<[f32; 2]>,
    pub stoelvolgorde: Vec<usize>,
    pub meerderheid: u32,
    /// Naam en toelichting van de gerichte bewegingen die van de Zaal afhangen (Zetelverdeling,
    /// Coalitie en paneel), zoals "Coalitie richting de 38-grens". Het dashboard gebruikt die in
    /// plaats van de vaste namen van de Tweede Kamer (ADR 0006).
    #[serde(default)]
    pub bewegingen: Vec<Bewegingsnaam>,
}

/// De naam van een gerichte beweging in één Zaal.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Bewegingsnaam {
    pub sleutel: String,
    pub naam: String,
    pub toelichting: String,
}

impl From<&Zaalprofiel> for Zaalplattegrond {
    fn from(profiel: &Zaalprofiel) -> Self {
        use crate::camera::{Coalitiebeweging, Paneelbeweging, Zaalbeweging};
        let naam = |sleutel: &str, naam: String, toelichting: String| Bewegingsnaam { sleutel: sleutel.into(), naam, toelichting };
        let bewegingen = Zaalbeweging::ALLE.iter().map(|b| naam(b.sleutel(), b.naam().into(), b.toelichting(profiel)))
            .chain(Coalitiebeweging::ALLE.iter().map(|b| naam(b.sleutel(), b.naam(profiel), b.toelichting(profiel))))
            .chain(Paneelbeweging::ALLE.iter().map(|b| naam(b.sleutel(), b.naam().into(), b.toelichting(profiel))))
            .collect();
        Self {
            stoelen: profiel.stoelen.iter().map(|plek| [plek.positie[0], plek.positie[2]]).collect(),
            stoelvolgorde: profiel.stoelvolgorde.clone(),
            meerderheid: profiel.meerderheid,
            bewegingen,
        }
    }
}

/// Lokaal geladen zaalprofielen, gedeeld door alle kopieën van de Stand op de server.
#[derive(Clone, Debug, PartialEq)]
pub struct Zaalprofielen {
    pub tweede_kamer: Arc<Zaalprofiel>,
    pub eerste_kamer: Arc<Zaalprofiel>,
}

impl Default for Zaalprofielen {
    fn default() -> Self {
        Self {
            tweede_kamer: zaalprofiel::standaard(),
            eerste_kamer: zaalprofiel::eerste_kamer_proef(),
        }
    }
}

impl Zaalprofielen {
    pub fn voor(&self, modus: Uitzendmodus) -> Arc<Zaalprofiel> {
        Arc::clone(match modus {
            Uitzendmodus::TweedeKamer => &self.tweede_kamer,
            Uitzendmodus::ProvincialeStaten => &self.eerste_kamer,
        })
    }
}

/// Camera-instellingen en Presets worden per Zaal bewaard.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Zaalinstellingen {
    pub standpunten: Vec<Standpunt>,
    pub cameraritten: Vec<Camerarit>,
    pub presets: Vec<crate::presets::Preset>,
}

impl Stand {
    pub(crate) fn zet_uitzendmodus(&mut self, modus: Uitzendmodus) -> Result<(), Weigering> {
        if self.uitzendmodus == modus {
            return Ok(());
        }
        if !self.ether_is_leeg() {
            return Err(Weigering::UitzendmodusEtherNietLeeg);
        }

        let profiel = self.zaalprofielen.voor(modus);
        let bewaard = self.instellingen_per_zaal.remove(&profiel.naam);
        self.instellingen_per_zaal.insert(
            self.zaalprofiel.naam.clone(),
            Zaalinstellingen {
                standpunten: std::mem::take(&mut self.standpunten),
                cameraritten: std::mem::take(&mut self.cameraritten),
                presets: std::mem::take(&mut self.presets),
            },
        );

        self.uitzendmodus = modus;
        self.gebruik_zaalprofiel(profiel);
        if let Some(bewaard) = bewaard {
            self.standpunten = bewaard.standpunten;
            self.cameraritten = bewaard.cameraritten;
            self.presets = bewaard.presets;
        }
        self.wis_klaar();
        self.ether_stoelbeeld = None;
        self.ether_kleurkracht = None;
        self.ether_kaartbeeld = None;
        self.ether_ar = None;
        self.camera = Default::default();
        self.ververs_kaartstandpunten();
        Ok(())
    }

    /// Of er niets in de Ether staat: geen Graphic, geen Stoelbeeld en geen Kaartbeeld.
    pub fn ether_is_leeg(&self) -> bool {
        self.ether.is_none()
            && self.stoelkleuren.is_empty()
            && self.ether_stoelbeeld.is_none()
            && self.ether_kaartbeeld.is_none()
            && self.ether_ar.is_none()
    }

    pub(crate) fn alleen_provinciale_staten(&self) -> Result<(), Weigering> {
        if self.uitzendmodus == Uitzendmodus::ProvincialeStaten {
            Ok(())
        } else {
            Err(Weigering::AlleenProvincialeStaten)
        }
    }

    pub(crate) fn alleen_tweede_kamer(&self) -> Result<(), Weigering> {
        if self.uitzendmodus == Uitzendmodus::ProvincialeStaten {
            Err(Weigering::AlleenTweedeKamer)
        } else {
            Ok(())
        }
    }
}

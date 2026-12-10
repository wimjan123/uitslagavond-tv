//! De Kamers en de Provincies, met de CBS-gebiedscodes van het kaartbestand.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(
    Serialize, Deserialize, TS, Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash,
)]
#[ts(export)]
pub enum Onderdeel {
    #[default]
    TweedeKamer,
    EersteKamer,
    PV20,
    PV21,
    PV22,
    PV23,
    PV24,
    PV25,
    PV26,
    PV27,
    PV28,
    PV29,
    PV30,
    PV31,
}

impl Onderdeel {
    pub const PROVINCIES: [Self; 12] = [
        Self::PV20,
        Self::PV21,
        Self::PV22,
        Self::PV23,
        Self::PV24,
        Self::PV25,
        Self::PV26,
        Self::PV27,
        Self::PV28,
        Self::PV29,
        Self::PV30,
        Self::PV31,
    ];

    pub fn is_provincie(self) -> bool {
        !matches!(self, Self::TweedeKamer | Self::EersteKamer)
    }

    /// Zetels in 2027, op basis van CBS-inwoneraantallen per 1 januari 2026.
    pub fn standaard_zetelaantal(self) -> u16 {
        match self {
            Self::TweedeKamer => 150,
            Self::EersteKamer => 75,
            Self::PV29 => 39,
            Self::PV24 => 41,
            Self::PV20 | Self::PV21 | Self::PV22 => 43,
            Self::PV23 | Self::PV31 => 47,
            Self::PV26 => 49,
            Self::PV25 | Self::PV27 | Self::PV28 | Self::PV30 => 55,
        }
    }
}

#[derive(Serialize, Deserialize, TS, Clone, Debug, Default, PartialEq, Eq)]
#[ts(export)]
pub struct OnderdeelInstellingen {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub zetelaantal: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub vergelijk_met: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub sortering: Option<Uitslagsortering>,
}

#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Uitslagsortering {
    #[default]
    Vast,
    Grootte,
}

//! Stoelbeeld: een losse kleuring van de Stoelen in de Zaal zonder 2D-Graphic eroverheen
//! (ADR 0005), met eigen Kleurovergang en Kleurkracht.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::cijfers::CijferWeigering;
use crate::graphic::Indeling;
use crate::sjabloon::Kleurovergang;
use crate::uitslagindeling::{HUIDIGE_KAMER, Zetelstand};
use crate::{Kleur, Stand, Weigering};

/// Waar de stoelkleuren van een [`Stoelbeeld`] vandaan komen.
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq, Eq)]
#[serde(tag = "soort")]
#[ts(export)]
pub enum Stoelbron {
    /// Alle Stoelen terug naar hun eigen kleur.
    Uit,
    /// Een volledige uitslagset (in de Uitslagindeling) of de huidige Kamer (in het Stoelenplan).
    Set {
        set: String,
        #[serde(default)]
        indeling: Indeling,
    },
    /// Eén of meer Partijen uitgelicht in hun eigen kleur; alle andere Stoelen grijs.
    Partijen {
        set: String,
        partijen: Vec<String>,
    },
    /// Een coalitie als één blok links in de Zaal; de rest gedimd.
    Coalitie {
        set: String,
        partijen: Vec<String>,
    },
    /// Voor- en tegenkleuren van een Stemming op de Stoelen.
    Stemming {
        stemming: String,
    },
    /// Directe kleur per Stoel (leeg voor de basiskleur), bijv. los aangeklikte Stoelen.
    Los {
        #[ts(type = "Array<string>")]
        kleuren: Vec<Kleur>,
    },
}

/// Een losse stoelkleuring voor Voorbeeld (Preview) of Ether (Live).
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq, Eq)]
#[ts(export)]
pub struct Stoelbeeld {
    pub bron: Stoelbron,
    /// Eigen Kleurovergang (Golf, Vervagen of Opbouw); `None` gebruikt die van de Stijl.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub overgang: Option<Kleurovergang>,
    /// Eigen Kleurkracht (0..=100); `None` gebruikt die van de Stijl.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub kleurkracht: Option<u8>,
    /// Korte naam voor de laag-chip, zoals "VVD uitgelicht" of "Exitpoll 21:00".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub label: Option<String>,
}

impl Stoelbeeld {
    pub(crate) fn controleer_doorrekening(&self, stand: &Stand) -> Result<(), Weigering> {
        if let Stoelbron::Set { set, .. } | Stoelbron::Partijen { set, .. } | Stoelbron::Coalitie { set, .. } = &self.bron {
            stand.cijfers.controleer_doorrekening_set(set)?;
        }
        Ok(())
    }

    /// Controleert de velden en berekent de stoelkleuren van de actieve Zaal (of leeg bij [`Stoelbron::Uit`]).
    pub fn bereken_kleuren(&self, stand: &Stand) -> Result<Vec<Kleur>, Weigering> {
        self.controleer_doorrekening(stand)?;
        if let Some(k) = self.kleurkracht
            && k > 100
        {
            return Err(Weigering::KleurkrachtOngeldig(k));
        }
        let volgorde = stand.uitslagvolgorde.bepaal(&stand.cijfers);
        let onbekend = |set: &str| Weigering::from(CijferWeigering::OnbekendeSet(set.into()));
        let zetelstand_voor = |set: &str, vaste_volgorde: bool| -> Result<Zetelstand, Weigering> {
            let zetelstand = if set == HUIDIGE_KAMER {
                Zetelstand::van_kamer(&volgorde, &stand.cijfers, &stand.kamer)
            } else {
                let onderdeel = if stand.uitzendmodus == crate::Uitzendmodus::ProvincialeStaten {
                    crate::cijfers::Onderdeel::EersteKamer
                } else {
                    crate::cijfers::Onderdeel::TweedeKamer
                };
                stand.cijfers.controleer_onderdeel(set, onderdeel)?;
                let kopie = if vaste_volgorde { Zetelstand::van_in_vaste_volgorde } else { Zetelstand::van };
                kopie(&volgorde, &stand.cijfers, set).ok_or_else(|| onbekend(set))?
            };
            stand.controleer_zetelstand(Some(&zetelstand))?;
            Ok(zetelstand)
        };
        match &self.bron {
            Stoelbron::Uit => Ok(Vec::new()),
            Stoelbron::Set { set, indeling } => {
                let zs = match indeling {
                    Indeling::Stoelenplan => {
                        stand.alleen_tweede_kamer()?;
                        Zetelstand::van_zaal(&volgorde, &stand.cijfers, &stand.kamer, &stand.stoelenplan)
                    }
                    Indeling::Uitslagindeling => zetelstand_voor(set, false)?,
                    Indeling::VasteUitslagvolgorde => zetelstand_voor(set, true)?,
                };
                Ok(zs.stoelkleuren_in(&stand.zaalprofiel))
            }
            Stoelbron::Partijen { set, partijen } => {
                let zs = zetelstand_voor(set, false)?;
                Ok(zs.stoelkleuren_van_partijen_in(partijen, &stand.zaalprofiel))
            }
            Stoelbron::Coalitie { set, partijen } => {
                let zs = zetelstand_voor(set, false)?;
                Ok(zs.coalitiekleuren_in(partijen, &stand.zaalprofiel))
            }
            Stoelbron::Stemming { stemming } => {
                stand.alleen_tweede_kamer()?;
                let stoelbron = crate::stemmingen::Stoelbron {
                    zaal: &stand.stoelenplan,
                    volgorde: &volgorde,
                    profiel: &stand.zaalprofiel,
                };
                let s = stand
                    .stemmingen
                    .lijst
                    .iter()
                    .find(|x| x.punt.id == *stemming)
                    .ok_or_else(|| {
                        Weigering::from(crate::stemmingen::StemmingWeigering::OnbekendeStemming(
                            stemming.clone(),
                        ))
                    })?;
                let uitslag = crate::stemmingen::Stemmingsuitslag::van(
                    s,
                    &stand.kamer,
                    &stand.cijfers,
                    stand.stemmingen.indeling,
                    &stoelbron,
                )?;
                uitslag.stoelkleuren_voor(&stand.zaalprofiel)
            }
            Stoelbron::Los { kleuren } => {
                stand.controleer_stoelkleuren(kleuren)?;
                Ok(kleuren.clone())
            }
        }
    }
}

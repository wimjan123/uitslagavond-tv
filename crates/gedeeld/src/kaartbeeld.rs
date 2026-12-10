//! Kaartbeeld: een losse kleuring van de Provincies en gemeenten op de Kaart, de tegenhanger van
//! het Stoelbeeld (ADR 0005). Het staat los klaar in het Voorbeeld, in de Ether en in Presets, en
//! blijft bewaard bij een wissel tussen Zaal en Kaart.
//!
//! De Renderer rekent de kleuren zelf uit de Stand ([`Kaartbeeld::kleuren`]), zodat een nieuwe
//! uitslag of gemeente meteen op de Kaart komt en Ether en Reserve dezelfde Kaart tonen.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::Kleur;
use crate::cijfers::Cijfers;
use crate::onderdeel::Onderdeel;

/// Hoe de Kaart kleurt. De sterkte van één Partij en winst en verlies komen erbij in #68.
#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[ts(export)]
pub enum Kaartmodus {
    /// Elke Provincie in de kleur van de Partij met de meeste Zetels, en de gemeenten van de
    /// opgetilde Provincie in de kleur van de Partij met de meeste stemmen.
    #[default]
    GrootstePartij,
    /// Licht waar de uitslag binnen is, neutraal waar nog niet.
    Binnen,
}

/// Een losse kleuring van de Kaart voor Voorbeeld (Preview) of Ether (Live).
#[derive(Serialize, Deserialize, TS, Clone, Debug, Default, PartialEq, Eq)]
#[ts(export)]
pub struct Kaartbeeld {
    pub modus: Kaartmodus,
    /// Korte naam voor de laag-chip.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub label: Option<String>,
}

/// De kleur van een gebied waar de uitslag binnen is, in modus [`Kaartmodus::Binnen`]
/// (prototype, zee-achtergrond).
pub const BINNEN: Kleur = Kleur { r: 0xd9, g: 0xdc, b: 0xe3 };

/// De kleuren van de Kaart. Een gebied dat ontbreekt heeft nog geen cijfers: neutraal.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Kaartkleuren {
    pub provincies: BTreeMap<Onderdeel, Kleur>,
    /// Per CBS-gemeentecode, alleen waar gemeentecijfers zijn.
    pub gemeenten: BTreeMap<String, Kleur>,
}

impl Kaartbeeld {
    /// De kleuren uit de beste actuele set van elke Provincie ([`Cijfers::hoogste_set`]).
    pub fn kleuren(&self, cijfers: &Cijfers) -> Kaartkleuren {
        let mut uit = Kaartkleuren::default();
        for provincie in Onderdeel::PROVINCIES {
            let Some(set) = cijfers.hoogste_set(provincie) else { continue };
            let kleur = match self.modus {
                Kaartmodus::GrootstePartij => grootste(cijfers, set.zetels.iter().map(|(p, z)| (p, u64::from(*z)))),
                Kaartmodus::Binnen => (set.totaal() > 0).then_some(BINNEN),
            };
            if let Some(k) = kleur {
                uit.provincies.insert(provincie, k);
            }
            for (gemeente, stemmen) in &set.gemeenten {
                let kleur = match self.modus {
                    Kaartmodus::GrootstePartij => grootste(cijfers, stemmen.iter().map(|(p, s)| (p, *s))),
                    Kaartmodus::Binnen => (stemmen.values().sum::<u64>() > 0).then_some(BINNEN),
                };
                if let Some(k) = kleur {
                    uit.gemeenten.insert(gemeente.clone(), k);
                }
            }
        }
        uit
    }
}

/// De kleur van de Partij met het hoogste getal; bij gelijke stand de eerste in de partijlijst.
/// Geen kleur als niemand iets heeft.
fn grootste<'a>(cijfers: &Cijfers, getallen: impl Iterator<Item = (&'a String, u64)>) -> Option<Kleur> {
    let plek = |sleutel: &str| cijfers.partijen.iter().position(|p| p.sleutel == sleutel).unwrap_or(usize::MAX);
    let (sleutel, _) = getallen
        .filter(|(_, n)| *n > 0)
        .max_by(|(a, x), (b, y)| x.cmp(y).then_with(|| plek(b).cmp(&plek(a))))?;
    cijfers.partij(sleutel)?.kleur.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cijfers::{Cijferset, Partij, Soort};

    fn partij(sleutel: &str, kleur: &str) -> Partij {
        Partij { sleutel: sleutel.into(), naam: sleutel.into(), kort: sleutel.into(), kleur: kleur.into(), ..Default::default() }
    }

    fn set(id: &str, onderdeel: Onderdeel, soort: Soort, zetels: &[(&str, u16)]) -> Cijferset {
        Cijferset {
            id: id.into(),
            onderdeel,
            soort,
            zetels: zetels.iter().map(|(p, z)| (p.to_string(), *z)).collect(),
            ..Default::default()
        }
    }

    fn cijfers() -> Cijfers {
        let mut utrecht = set("ps2027-PV26", Onderdeel::PV26, Soort::Uitslag, &[("gl", 10), ("bbb", 12)]);
        utrecht.gemeenten.insert("GM0344".into(), [("gl".to_string(), 900), ("bbb".to_string(), 100)].into());
        utrecht.gemeenten.insert("GM0307".into(), [("gl".to_string(), 50), ("bbb".to_string(), 50)].into());
        Cijfers {
            partijen: vec![partij("bbb", "#94c11f"), partij("gl", "#c4122f"), partij("vvd", "#1f4e9c")],
            sets: vec![
                utrecht,
                // een peiling telt minder dan de uitslag; historisch telt niet
                set("peil-PV26", Onderdeel::PV26, Soort::Peiling, &[("vvd", 40)]),
                set("ps2023-PV20", Onderdeel::PV20, Soort::Uitslag, &[("vvd", 40)]),
                set("ps2027-PV31", Onderdeel::PV31, Soort::Tussenstand, &[("gl", 0)]),
            ]
            .into_iter()
            .map(|mut s| {
                s.historisch = s.id.starts_with("ps2023");
                s
            })
            .collect(),
            ..Default::default()
        }
    }

    #[test]
    fn grootste_partij_kleurt_elke_provincie_en_de_gemeenten_met_cijfers() {
        let k = Kaartbeeld::default().kleuren(&cijfers());
        assert_eq!(k.provincies.len(), 1, "alleen Utrecht heeft actuele Zetels: {k:?}");
        assert_eq!(k.provincies[&Onderdeel::PV26], "#94c11f".parse().unwrap());
        assert_eq!(k.gemeenten["GM0344"], "#c4122f".parse().unwrap());
        // gelijk: de eerste in de partijlijst
        assert_eq!(k.gemeenten["GM0307"], "#94c11f".parse().unwrap());
    }

    #[test]
    fn binnen_kleurt_licht_waar_cijfers_zijn_en_laat_de_rest_neutraal() {
        let k = Kaartbeeld { modus: Kaartmodus::Binnen, label: None }.kleuren(&cijfers());
        assert_eq!(k.provincies.keys().copied().collect::<Vec<_>>(), [Onderdeel::PV26]);
        assert_eq!(k.provincies[&Onderdeel::PV26], BINNEN);
        assert_eq!(k.gemeenten.len(), 2);
        assert!(k.gemeenten.values().all(|&g| g == BINNEN));
    }

    #[test]
    fn zonder_cijfers_blijft_de_hele_kaart_neutraal() {
        let k = Kaartbeeld::default().kleuren(&Cijfers::default());
        assert_eq!(k, Kaartkleuren::default());
    }
}

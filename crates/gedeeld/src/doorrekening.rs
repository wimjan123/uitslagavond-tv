//! Doorrekening van Provinciale Staten naar 75 Eerste Kamerzetels.

use std::{cmp::Ordering, collections::BTreeMap};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub const DOORREKENING: &str = "doorrekening";
pub const EK_ZETELS: u16 = 75;

#[derive(Serialize, Deserialize, TS, Clone, Debug, Default, PartialEq, Eq)]
#[ts(export)]
pub struct DoorrekeningDetails {
    pub onbeslist: Option<OnbeslisteZetels>,
    pub laatste_restzetel: Option<LaatsteRestzetel>,
    pub namen: BTreeMap<String, String>,
}

#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq, Eq)]
#[ts(export)]
pub struct OnbeslisteZetels {
    pub aantal: u16,
    pub partijen: Vec<String>,
}

#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq, Eq)]
#[ts(export)]
pub struct LaatsteRestzetel {
    pub winnaar: String,
    pub verliezer: String,
    /// Verschil tussen de twee gemiddelden, afgerond op honderdsten gewogen stem.
    #[ts(type = "number")]
    pub marge_honderdsten: u64,
}

pub struct Verdeling {
    pub zetels: BTreeMap<String, u16>,
    pub details: DoorrekeningDetails,
}

/// Kieswet U 7–9. Vergelijk gemiddelden exact met kruislings vermenigvuldigen.
pub fn verdeel_ek_zetels(stemmen: &BTreeMap<String, u64>) -> Option<Verdeling> {
    let totaal: u128 = stemmen.values().copied().map(u128::from).sum();
    if totaal == 0 {
        return None;
    }
    let mut lijsten: Vec<_> = stemmen
        .iter()
        .filter(|(_, s)| **s > 0)
        .map(|(partij, &stemmen)| {
            let volle = u128::from(stemmen) * u128::from(EK_ZETELS) / totaal;
            (partij, u128::from(stemmen), volle as u16)
        })
        .collect();
    let mut vrij = EK_ZETELS - lijsten.iter().map(|lijst| lijst.2).sum::<u16>();
    let gemiddeld = |a: &(&String, u128, u16), b: &(&String, u128, u16)| {
        (a.1 * (u128::from(b.2) + 1)).cmp(&(b.1 * (u128::from(a.2) + 1)))
    };
    let mut details = DoorrekeningDetails::default();
    while vrij > 0 {
        lijsten.sort_by(|a, b| gemiddeld(b, a).then_with(|| a.0.cmp(b.0)));
        let gelijk = lijsten
            .iter()
            .take_while(|b| gemiddeld(&lijsten[0], b) == Ordering::Equal)
            .count();
        // Als alle gelijkstaande lijsten een zetel krijgen, kan de volgorde niets veranderen.
        if gelijk > usize::from(vrij) {
            details.onbeslist = Some(OnbeslisteZetels {
                aantal: vrij,
                partijen: lijsten[..gelijk]
                    .iter()
                    .map(|lijst| lijst.0.clone())
                    .collect(),
            });
            break;
        }
        if vrij == 1
            && let [a, b, ..] = lijsten.as_slice()
        {
            let (deler_a, deler_b) = (u128::from(a.2) + 1, u128::from(b.2) + 1);
            let teller = 100 * (a.1 * deler_b - b.1 * deler_a);
            let noemer = deler_a * deler_b;
            details.laatste_restzetel = Some(LaatsteRestzetel {
                winnaar: a.0.clone(),
                verliezer: b.0.clone(),
                marge_honderdsten: u64::try_from((teller + noemer / 2) / noemer)
                    .unwrap_or(u64::MAX),
            });
        }
        for lijst in &mut lijsten[..gelijk] {
            lijst.2 += 1;
            vrij -= 1;
        }
    }
    Some(Verdeling {
        zetels: lijsten
            .into_iter()
            .filter(|lijst| lijst.2 > 0)
            .map(|(p, _, z)| (p.clone(), z))
            .collect(),
        details,
    })
}

use crate::cijfers::{CijferWeigering, Cijfers, Cijferset, Onderdeel, Soort};

#[derive(Serialize, Deserialize, TS, Clone, Debug, Default, PartialEq, Eq)]
#[ts(export)]
pub struct DoorrekeningStatus {
    pub bronnen: BTreeMap<Onderdeel, Provinciebron>,
    pub ontbrekend: BTreeMap<Onderdeel, String>,
    pub stemwaarden: BTreeMap<Onderdeel, u16>,
}

#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq, Eq)]
#[ts(export)]
pub struct Provinciebron {
    pub set: String,
    pub soort: Soort,
}

#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq, Eq)]
#[ts(export)]
pub struct KcniUitslag {
    pub stemwaarde: u16,
    /// Zetels per EK-Partij, nadat eventuele gezamenlijke lijsten zijn toegerekend.
    pub zetels: BTreeMap<String, u16>,
}

impl Cijfers {
    pub(crate) fn zet_stemwaarde(
        &mut self,
        provincie: Onderdeel,
        stemwaarde: u16,
    ) -> Result<(), CijferWeigering> {
        if !provincie.is_provincie() || stemwaarde == 0 {
            return Err(CijferWeigering::OngeldigeStemwaarde);
        }
        self.stemwaarden.insert(provincie, stemwaarde);
        Ok(())
    }

    pub(crate) fn zet_kcni_uitslag(
        &mut self,
        uitslag: Option<&KcniUitslag>,
    ) -> Result<(), CijferWeigering> {
        if let Some(u) = uitslag {
            let totaal = u.zetels.values().copied().map(u32::from).sum::<u32>();
            if u.stemwaarde == 0 || !(1..=55).contains(&totaal) {
                return Err(CijferWeigering::OngeldigeKcniUitslag);
            }
            if let Some(partij) = u.zetels.keys().find(|p| self.partij(p).is_none()) {
                return Err(CijferWeigering::OnbekendePartij(partij.clone()));
            }
        }
        self.kcni_uitslag = uitslag.cloned();
        Ok(())
    }

    /// Geeft dezelfde set terug als de gewone EK-setselectie, of de reden voor de blokkade.
    pub fn beschikbare_doorrekening(&self) -> Result<&Cijferset, CijferWeigering> {
        self.set(DOORREKENING).ok_or_else(|| {
            let aantal = self
                .doorrekening
                .as_ref()
                .map_or(Onderdeel::PROVINCIES.len(), |s| s.ontbrekend.len());
            CijferWeigering::DoorrekeningOntbreekt(aantal)
        })
    }

    pub(crate) fn controleer_doorrekening_set(&self, id: &str) -> Result<(), CijferWeigering> {
        if id == DOORREKENING {
            self.beschikbare_doorrekening()?;
        }
        Ok(())
    }

    pub fn herbereken_doorrekening(&mut self, versie: u64) {
        let mut status = DoorrekeningStatus::default();
        let mut gewogen = BTreeMap::<String, u64>::new();
        // Indicaties uit CBS StatLine 03759ned (inwoners op 1 januari 2026).
        let indicaties = [140, 155, 118, 256, 113, 395, 289, 547, 706, 101, 487, 242];
        for (provincie, indicatie) in Onderdeel::PROVINCIES.into_iter().zip(indicaties) {
            let waarde = self
                .stemwaarden
                .get(&provincie)
                .copied()
                .unwrap_or(indicatie);
            status.stemwaarden.insert(provincie, waarde);
            let mut beste = None;
            let mut probleem = "Geen actuele bron".into();
            let sets = self
                .sets_in(provincie)
                .filter(|s| !s.historisch && s.soort.bronrang() > Soort::Peiling.bronrang());
            for set in sets {
                let rang = (set.soort.bronrang(), &set.tijd);
                if beste.as_ref().is_some_and(|(r, _, _)| rang < *r) {
                    continue;
                }
                match self.provinciale_stemmen(provincie, set) {
                    Ok(stemmen) => beste = Some((rang, set, stemmen)),
                    Err(reden) => probleem = reden,
                }
            }
            if let Some((_, set, stemmen)) = beste {
                status.bronnen.insert(
                    provincie,
                    Provinciebron {
                        set: set.id.clone(),
                        soort: set.soort,
                    },
                );
                tel_gewogen(&mut gewogen, stemmen, waarde);
            } else {
                status.ontbrekend.insert(provincie, probleem);
            }
        }
        if let Some(kcni) = &self.kcni_uitslag {
            tel_gewogen(
                &mut gewogen,
                kcni.zetels.iter().map(|(p, z)| (p.as_str(), *z)),
                kcni.stemwaarde,
            );
        }
        let verdeling = status
            .ontbrekend
            .is_empty()
            .then(|| verdeel_ek_zetels(&gewogen))
            .flatten();
        self.doorrekening = Some(status);
        let bestaand = self.sets.iter().position(|s| s.id == DOORREKENING);
        if let Some(Verdeling {
            zetels,
            mut details,
        }) = verdeling
        {
            let laatste = details
                .laatste_restzetel
                .iter()
                .flat_map(|l| [&l.winnaar, &l.verliezer]);
            let gelijk = details.onbeslist.iter().flat_map(|l| l.partijen.iter());
            details.namen = laatste
                .chain(gelijk)
                .filter_map(|p| {
                    self.partij(p)
                        .map(|partij| (p.clone(), partij.kort.clone()))
                })
                .collect();
            let mut set = Cijferset {
                id: DOORREKENING.into(),
                onderdeel: Onderdeel::EersteKamer,
                soort: Soort::Doorrekening,
                label: "Prognose Eerste Kamer".into(),
                stemmen: Some(gewogen),
                zetels,
                vergrendeld: true,
                doorrekening: Some(details),
                versie,
                ..Cijferset::default()
            };
            if let Some(i) = bestaand {
                let oud = &mut self.sets[i];
                set.versie = oud.versie;
                if set != *oud {
                    set.versie = versie.max(oud.versie.saturating_add(1));
                    *oud = set;
                }
            } else {
                self.sets.push(set);
            }
        } else if let Some(i) = bestaand {
            self.sets.remove(i);
        }
    }

    fn provinciale_stemmen<'a>(
        &'a self,
        provincie: Onderdeel,
        set: &'a Cijferset,
    ) -> Result<Vec<(&'a str, u16)>, String> {
        let verwacht = self.zetelaantal(provincie);
        if set.totaal() != u32::from(verwacht) {
            return Err(format!("{} van {verwacht} zetels ingevoerd", set.totaal()));
        }
        set.zetels
            .iter()
            .filter(|(_, z)| **z > 0)
            .map(|(p, &z)| {
                let ek = self
                    .partij(p)
                    .and_then(|partij| partij.eerste_kamer_partij(provincie))
                    .filter(|ek| self.partij(ek).is_some())
                    .ok_or_else(|| format!("Geen EK-Partij voor \"{p}\""))?;
                Ok((ek, z))
            })
            .collect()
    }
}

fn tel_gewogen<'a>(
    gewogen: &mut BTreeMap<String, u64>,
    stemmen: impl IntoIterator<Item = (&'a str, u16)>,
    stemwaarde: u16,
) {
    for (partij, zetels) in stemmen {
        if zetels > 0 {
            *gewogen.entry(partij.into()).or_default() += u64::from(zetels) * u64::from(stemwaarde);
        }
    }
}

impl DoorrekeningDetails {
    fn naam<'a>(&'a self, sleutel: &'a str) -> &'a str {
        self.namen.get(sleutel).map_or(sleutel, String::as_str)
    }

    pub fn melding_onbeslist(&self) -> Option<String> {
        let gelijk = self.onbeslist.as_ref()?;
        let (laatste, overige) = gelijk.partijen.split_last()?;
        let partij_en = overige
            .iter()
            .map(|p| self.naam(p))
            .collect::<Vec<_>>()
            .join(", ");
        let zetels = if gelijk.aantal == 1 {
            "zetel"
        } else {
            "zetels"
        };
        Some(format!(
            "{} {zetels} onbeslist: gelijk tussen {partij_en} en {}",
            gelijk.aantal,
            self.naam(laatste)
        ))
    }

    pub fn restzetelregel(&self) -> Option<String> {
        let laatste = self.laatste_restzetel.as_ref()?;
        Some(format!(
            "Laatste restzetel: {} net wel, {} net niet",
            self.naam(&laatste.winnaar),
            self.naam(&laatste.verliezer)
        ))
    }
}

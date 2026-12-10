//! De Uitslagindeling: de Zetels van een set op de 150 Stoelen, per Partij één taartpunt van
//! voor tot achter (besluit #7).
//!
//! De Stoelen staan gesorteerd op hun hoek vanaf het midden van de Zaal, van links naar rechts
//! in beeld vanaf de hoofdcamera achter de Voorzitter ([`stoelen_van_links_naar_rechts`]). De
//! Partijen krijgen ze op volgorde: de vaste lijst van het programma ([`Uitslagvolgorde`]), die
//! de Regie vóór de uitzending instelt. Zetels zonder Partij zijn grijs, rechts achteraan.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::cijfers::{Cijfers, Cijferset, Partij, Soort};
use crate::kamer::Kamer;
use crate::stoelenplan::Stoelenplan;
use crate::sjabloon::GRIJS;
use crate::zaalprofiel::{STANDAARD, Zaalprofiel};
use crate::Kleur;

/// Het id van de set die een Zetelverdeling in het Stoelenplan vasthoudt.
pub const STOELENPLAN: &str = "stoelenplan";
/// Het id van de set met de Zetels van de huidige Kamer, uit de open data: per Fractie haar
/// Zetels. De Coalitiebouwer werkt er ook mee (besluit #7).
pub const HUIDIGE_KAMER: &str = "huidige-kamer";

/// De standaardvolgorde: politiek van links naar rechts, met de sleutels van het invoerbestand
/// (`cijfers/uitslag-tk2025.json`). De Regie stelt de echte lijst vóór de uitzending in.
pub const STANDAARD_VOLGORDE: [&str; 18] = [
    "sp", "pvdd", "bij1", "gl-pvda", "denk", "volt", "d66", "cu", "50plus", "cda", "nsc", "bbb",
    "vvd", "sgp", "ja21", "bvnl", "pvv", "fvd",
];

/// De volgorde van de Partijen in de Uitslagindeling, zoals de Regie die vóór de uitzending
/// instelt. Verandert niet tijdens de uitzending.
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq, Eq)]
#[ts(export)]
pub struct Uitslagvolgorde {
    /// Sleutels van Partijen (en Fracties zonder lijst), van links naar rechts.
    pub lijst: Vec<String>,
    /// Per Fractie zonder lijst de sleutel van de Fractie waar ze uit kwam. Staat ze zelf niet in
    /// de lijst, dan komt ze direct rechts naast die Fractie.
    pub herkomst: BTreeMap<String, String>,
}

impl Default for Uitslagvolgorde {
    fn default() -> Self {
        Uitslagvolgorde {
            lijst: STANDAARD_VOLGORDE.iter().map(|s| s.to_string()).collect(),
            herkomst: BTreeMap::new(),
        }
    }
}

/// De volgorde waarin de Partijen van de partijlijst nu in de Uitslagindeling staan.
#[derive(Serialize, Deserialize, TS, Clone, Debug, Default, PartialEq, Eq)]
#[ts(export)]
pub struct Volgorde {
    /// Elke Partij van de partijlijst, van links naar rechts.
    pub partijen: Vec<String>,
    /// Partijen met Zetels die niet in de lijst staan: ze staan rechts achteraan en de Regie
    /// krijgt een waarschuwing.
    pub niet_op_lijst: Vec<String>,
}

impl Volgorde {
    /// De plaats van een Partij van links naar rechts; een onbekende Partij achteraan.
    pub fn plaats(&self, sleutel: &str) -> usize {
        self.partijen
            .iter()
            .position(|p| p == sleutel)
            .unwrap_or(self.partijen.len())
    }
}

impl Uitslagvolgorde {
    /// De volgorde van alle Partijen in `cijfers`: eerst de lijst, dan elke Fractie zonder lijst
    /// direct rechts naast haar herkomst, dan de rest rechts achteraan in de volgorde van de
    /// partijlijst.
    pub fn bepaal(&self, cijfers: &Cijfers) -> Volgorde {
        let bekend = |s: &str| cijfers.partij(s).is_some();
        let mut uit: Vec<String> = Vec::new();
        for s in &self.lijst {
            if bekend(s) && !uit.contains(s) {
                uit.push(s.clone());
            }
        }
        let naast = |p: &Partij| {
            self.herkomst
                .get(&p.sleutel)
                .filter(|h| p.fractie_zonder_lijst && bekend(h) && **h != p.sleutel)
        };
        let mut niet_op_lijst = Vec::new();
        let met_zetels = |s: &str| cijfers.sets.iter().any(|set| set.zetels_van(s) > 0);
        for p in &cijfers.partijen {
            if !uit.contains(&p.sleutel) && naast(p).is_none() {
                uit.push(p.sleutel.clone());
                if met_zetels(&p.sleutel) {
                    niet_op_lijst.push(p.sleutel.clone());
                }
            }
        }
        // Fracties zonder lijst naast hun herkomst; ook naast een andere Fractie zonder lijst.
        let mut over: Vec<&Partij> = cijfers
            .partijen
            .iter()
            .filter(|p| !uit.contains(&p.sleutel))
            .collect();
        while !over.is_empty() {
            let voor = over.len();
            over.retain(|p| {
                let h = naast(p).expect("alleen Fracties met herkomst blijven over");
                let Some(mut i) = uit.iter().position(|s| s == h) else {
                    return true;
                };
                // na eerdere afsplitsingen van dezelfde Fractie
                while uit
                    .get(i + 1)
                    .is_some_and(|s| self.herkomst.get(s) == Some(h) && !self.lijst.contains(s))
                {
                    i += 1;
                }
                uit.insert(i + 1, p.sleutel.clone());
                false
            });
            if over.len() == voor {
                // een kring van herkomsten: rechts achteraan
                for p in over.drain(..) {
                    uit.push(p.sleutel.clone());
                    if met_zetels(&p.sleutel) {
                        niet_op_lijst.push(p.sleutel.clone());
                    }
                }
            }
        }
        Volgorde {
            partijen: uit,
            niet_op_lijst,
        }
    }
}

/// Stoelindices in vulvolgorde van de standaardzaal.
pub fn stoelen_van_links_naar_rechts() -> Vec<usize> {
    STANDAARD.stoelvolgorde.clone()
}

/// De kleur per Stoel voor set `id` in deze volgorde. `None` als de set er niet is.
pub fn zaal_voor_set(volgorde: &Volgorde, cijfers: &Cijfers, id: &str) -> Option<Vec<Kleur>> {
    let set = cijfers.set(id)?;
    Some(STANDAARD.verdeel(delen(volgorde, cijfers, set).map(|(p, z)| {
        (p.kleur.parse().unwrap_or(GRIJS), z)
    })))
}

/// De Partijen met Zetels in `set`, van links naar rechts, met hun Zetels.
fn delen<'a>(
    volgorde: &'a Volgorde,
    cijfers: &'a Cijfers,
    set: &'a Cijferset,
) -> impl Iterator<Item = (&'a Partij, u32)> + 'a {
    volgorde
        .partijen
        .iter()
        .filter_map(|s| cijfers.partij(s))
        .map(|p| (p, set.zetels_van(&p.sleutel)))
        .filter(|(_, z)| *z > 0)

}

/// De cijfers van een Zetelverdeling zoals ze waren bij klaarzetten: de set met zijn versie en
/// de Partijen met Zetels, van links naar rechts. Een Graphic met deze kopie verandert niet als
/// de set verandert, ook niet na een herstart, tot Bijwerken.
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq, Eq)]
#[ts(export)]
pub struct Zetelstand {
    pub set: Cijferset,
    pub partijen: Vec<Partij>,
    /// Zetelaantal uit de cijfers, indien het onderdeel van de Zaal kan afwijken.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub zetelaantal: Option<u16>,
    /// Alleen in het Stoelenplan: per Stoel, in de volgorde van [`crate::Stoel::alle`], de
    /// Partij van de Fractie van wie er zit. Leeg: niemand, grijs.
    #[serde(default)]
    #[ts(optional)]
    pub stoelen: Option<Vec<Option<String>>>,
    /// Alleen bij Twee sets naast elkaar: de oudste van de twee sets. `set` is dan de nieuwste,
    /// die de Zaal toont, en `partijen` zijn de Partijen met Zetels in een van beide.
    #[serde(default)]
    #[ts(optional)]
    pub vorige: Option<Cijferset>,
    /// Alleen voor de Coalitiebouwer in Uitzendmodus Provinciale Staten.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub coalitiecontext: Option<Box<crate::coalitie::Coalitiecontext>>,
    /// Voor de Verloopgrafiek: de laatste historische uitslagen van het onderdeel van `set`, van
    /// oud naar nieuw, alleen met hun Zetels ([`crate::cijfers::Cijfers::historie_van`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<_>", optional)]
    pub historie: Vec<Cijferset>,
    /// Het Kabinet bij klaarzetten, voor een Kabinetsteller. De koppelingen en de Tweede Kamer
    /// staan in `coalitiecontext`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub kabinet: Option<Vec<String>>,
}

impl Zetelstand {
    /// De kopie van set `id` in deze volgorde. `None` als de set er niet is.
    pub fn van(volgorde: &Volgorde, cijfers: &Cijfers, id: &str) -> Option<Zetelstand> {
        Self::van_in_vaste_volgorde(volgorde, cijfers, id).map(|stand| stand.gesorteerd(cijfers))
    }

    pub(crate) fn van_in_vaste_volgorde(volgorde: &Volgorde, cijfers: &Cijfers, id: &str) -> Option<Zetelstand> {
        let set = cijfers.set(id)?;
        Some(Zetelstand {
            set: set.clone(),
            zetelaantal: cijfers.zetelaantal_van_set(set),
            partijen: delen(volgorde, cijfers, set)
                .map(|(p, _)| p.clone())
                .collect(),
            stoelen: None,
            vorige: None,
            coalitiecontext: None,
            historie: Vec::new(),
            kabinet: None,
        })
    }

    /// Dezelfde kopie met de Partijen van groot naar klein, van links naar rechts; bij evenveel
    /// Zetels in de vaste volgorde. Zo staat de Zetelverdeling in de Zaal: de grootste Partij
    /// links, en de Opbouw (de grootste eerst) loopt van links naar rechts door het halfrond.
    pub fn op_grootte(mut self) -> Zetelstand {
        let set = &self.set;
        self.partijen.sort_by_key(|p| std::cmp::Reverse(set.zetels_van(&p.sleutel)));
        self
    }

    /// De kopie van twee sets: de set die later in de cijfers staat is de nieuwste. `None` als
    /// een van beide er niet is.
    pub fn van_twee(volgorde: &Volgorde, cijfers: &Cijfers, a: &str, b: &str) -> Option<Zetelstand> {
        let plaats = |id: &str| cijfers.sets.iter().position(|s| s.id == id);
        let (pa, pb) = (plaats(a)?, plaats(b)?);
        let (oud, nieuw) = if pa <= pb { (a, b) } else { (b, a) };
        Zetelstand::tegen(volgorde, cijfers, nieuw, oud)
    }

    /// De kopie van set `id` met set `vorige` ernaast (Winst en verlies, Twee sets naast elkaar):
    /// de Partijen met Zetels in een van beide. `None` als een van beide er niet is.
    pub fn tegen(volgorde: &Volgorde, cijfers: &Cijfers, id: &str, vorige: &str) -> Option<Zetelstand> {
        let nieuw = cijfers.set(id)?;
        let oud = cijfers.controleer_onderdeel(vorige, nieuw.onderdeel).ok()?;
        let partijen = volgorde
            .partijen
            .iter()
            .filter(|s| {
                oud.zetels_van(s) > 0 || nieuw.zetels_van(s) > 0
                    || cijfers.partij(s).is_some_and(|p| {
                        p.voorgangers_in(nieuw.onderdeel).iter().any(|v| oud.zetels_van(v) > 0)
                    })
            })
            .filter_map(|s| cijfers.partij(s).cloned())
            .collect();
        Some(Zetelstand {
            set: nieuw.clone(),
            zetelaantal: cijfers.zetelaantal_van_set(nieuw),
            partijen,
            stoelen: None,
            vorige: Some(oud.clone()),
            coalitiecontext: None,
            historie: Vec::new(),
            kabinet: None,
        }.gesorteerd(cijfers))
    }

    fn gesorteerd(self, cijfers: &Cijfers) -> Self {
        if cijfers.sortering(self.set.onderdeel) == Some(crate::cijfers::Uitslagsortering::Grootte) {
            self.op_grootte()
        } else {
            self
        }
    }

    /// De Kamer die zit in het Stoelenplan: per Stoel de Partij van wie er zit, en een set met
    /// het aantal Stoelen per Partij voor de labels.
    pub fn van_zaal(volgorde: &Volgorde, cijfers: &Cijfers, kamer: &Kamer, zaal: &Stoelenplan) -> Zetelstand {
        let stoelen: Vec<Option<String>> = zaal
            .kamerleden(kamer)
            .into_iter()
            .map(|k| k.and_then(|k| kamer.partij_van(k)).map(str::to_owned))
            .collect();
        let mut zetels = BTreeMap::new();
        for p in stoelen.iter().flatten() {
            *zetels.entry(p.clone()).or_insert(0u16) += 1;
        }
        let partijen = volgorde
            .partijen
            .iter()
            .filter(|s| zetels.contains_key(*s))
            .filter_map(|s| cijfers.partij(s).cloned())
            .collect();
        Zetelstand {
            set: Cijferset {
                id: STOELENPLAN.into(),
                soort: Soort::Uitslag,
                label: "Huidige Kamer".into(),
                tijd: kamer.peildatum.clone(),
                bron: Some(zaal.bron.clone()),
                zetels,
                stemmen: None,
                vergrendeld: false,
                versie: 0,
                ..Cijferset::default()
            },
            partijen,
            zetelaantal: None,
            stoelen: Some(stoelen),
            vorige: None,
            coalitiecontext: None,
            historie: Vec::new(),
            kabinet: None,
        }
    }

    /// De kopie van de Zetels van de huidige Kamer: per Fractie haar Zetels uit de open data, bij
    /// de Partij waar ze bij hoort. Fracties van dezelfde Partij tellen samen.
    pub fn van_kamer(volgorde: &Volgorde, cijfers: &Cijfers, kamer: &Kamer) -> Zetelstand {
        let mut zetels: BTreeMap<String, u16> = BTreeMap::new();
        for f in &kamer.fracties {
            if let Some(p) = kamer.partij_van.get(&f.id) {
                *zetels.entry(p.clone()).or_insert(0) += f.zetels;
            }
        }
        let set = Cijferset {
            id: HUIDIGE_KAMER.into(),
            soort: Soort::Uitslag,
            label: "Huidige Kamer".into(),
            tijd: kamer.peildatum.clone(),
            bron: Some("open data Tweede Kamer".into()),
            zetels,
            stemmen: None,
            vergrendeld: false,
            versie: 0,
            ..Cijferset::default()
        };
        Zetelstand {
            partijen: delen(volgorde, cijfers, &set).map(|(p, _)| p.clone()).collect(),
            set,
            zetelaantal: None,
            stoelen: None,
            vorige: None,
            coalitiecontext: None,
            historie: Vec::new(),
            kabinet: None,
        }
    }

    /// De kleur per Stoel in de Coalitiebouwer: de `gekozen` Partijen samen als één blok links,
    /// elk in de volgorde van de Uitslagindeling (besluit #7), en de rest grijs: in de Zaal
    /// hetzelfde donkere neutraal als bij Partij uitgelicht. Altijd in de Uitslagindeling, ook
    /// als de kopie uit het Stoelenplan komt.
    pub fn coalitiekleuren_in(&self, oorspronkelijk: &[String], profiel: &Zaalprofiel) -> Vec<Kleur> {
        let volgorde: Vec<String> = self.partijen.iter().map(|p| p.sleutel.clone()).collect();
        let kleur = |s: &str| {
            self.partijen.iter().find(|p| p.sleutel == s).and_then(|p| p.kleur.parse().ok()).unwrap_or(GRIJS)
        };
        let gekozen = self.coalitiecontext.as_ref()
            .map(|context| context.partijen_in(&self.set, oorspronkelijk));
        profiel.verdeel(crate::coalitie::blokken(&volgorde, gekozen.as_deref().unwrap_or(oorspronkelijk)).into_iter().map(|(p, in_coalitie)| {
            (if in_coalitie { kleur(&p) } else { GRIJS }, self.set.zetels_van(&p))
        }))
    }

    /// De kopie als cijfers, zodat een Sjabloon er zijn bronnen in opzoekt.
    pub fn als_cijfers(&self) -> Cijfers {
        Cijfers {
            partijen: self.partijen.clone(),
            sets: self.vorige.iter().chain([&self.set]).cloned().collect(),
            onderdelen: self.zetelaantal
                .map(|zetels| (self.set.onderdeel, crate::cijfers::OnderdeelInstellingen {
                    zetelaantal: Some(zetels),
                    ..Default::default()
                }))
                .into_iter().collect(),
            ..Cijfers::default()
        }
    }

    /// De kleur per Stoel, in de volgorde van [`crate::Stoel::alle`].
    pub fn stoelkleuren(&self) -> Vec<Kleur> {
        self.stoelkleuren_in(&STANDAARD)
    }

    pub fn stoelkleuren_in(&self, profiel: &Zaalprofiel) -> Vec<Kleur> {
        if let Some(stoelen) = &self.stoelen {
            let kleur = |s: &str| {
                self.partijen.iter().find(|p| p.sleutel == s).and_then(|p| p.kleur.parse().ok())
            };
            return stoelen.iter().map(|p| p.as_deref().and_then(kleur).unwrap_or(GRIJS)).collect();
        }
        profiel.verdeel(self.partijen.iter().map(|p| {
            (p.kleur.parse().unwrap_or(GRIJS), self.set.zetels_van(&p.sleutel))
        }))
    }

    /// De plaatsen van links naar rechts ([`stoelen_van_links_naar_rechts`]) van de eerste en de
    /// laatste Stoel van `partij`, tot en met. In de Uitslagindeling is dat haar blok; in de
    /// Stoelenplan alles van haar meest linkse tot haar meest rechtse Kamerlid. `None` zonder
    /// Zetels.
    pub fn plaatsen_van(&self, partij: &str) -> Option<(usize, usize)> {
        if let Some(stoelen) = &self.stoelen {
            // Het Stoelenplan bestaat alleen in de Tweede Kamerzaal ([`crate::Stoel::alle`]); de
            // server weigert het in Provinciale Staten (`Stand::alleen_tweede_kamer`, ADR 0006).
            let volgorde = stoelen_van_links_naar_rechts();
            let van_haar: Vec<usize> = (0..volgorde.len())
                .filter(|&r| stoelen.get(volgorde[r]).and_then(|p| p.as_deref()) == Some(partij))
                .collect();
            return Some((*van_haar.first()?, *van_haar.last()?));
        }
        let mut begin = 0;
        for p in &self.partijen {
            let zetels = self.set.zetels_van(&p.sleutel) as usize;
            if p.sleutel == partij {
                return (zetels > 0).then(|| (begin, begin + zetels - 1));
            }
            begin += zetels;
        }
        None
    }

    /// De kleur per Stoel bij Partij uitgelicht: de Stoelen van `partij` op hun plek in de
    /// Uitslagindeling en in haar kleur, alle andere grijs.
    pub fn stoelkleuren_van_in(&self, partij: &str, profiel: &Zaalprofiel) -> Vec<Kleur> {
        profiel.verdeel(self.partijen.iter().map(|p| {
            let kleur = if p.sleutel == partij { p.kleur.parse().unwrap_or(GRIJS) } else { GRIJS };
            (kleur, self.set.zetels_van(&p.sleutel))
        }))
    }

    /// De kleur per Stoel voor één of meer uitgelichte Partijen; alle andere Stoelen grijs.
    pub fn stoelkleuren_van_partijen_in(&self, gekozen: &[String], profiel: &Zaalprofiel) -> Vec<Kleur> {
        profiel.verdeel(self.partijen.iter().map(|p| {
            let kleur = if gekozen.iter().any(|g| g == &p.sleutel) {
                p.kleur.parse().unwrap_or(GRIJS)
            } else {
                GRIJS
            };
            (kleur, self.set.zetels_van(&p.sleutel))
        }))
    }
}

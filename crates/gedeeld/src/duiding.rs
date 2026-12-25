//! Duiding: Graphics die de Doorrekening van de Eerste Kamer uitleggen. Elke Duiding is een lijst
//! rijen met een balk; het Blok [`crate::sjabloon::Bloksoort::Duidingsgrafiek`] tekent ze.
//!
//! De server rekent de rijen uit bij klaarzetten en de Graphic houdt ze vast, zoals bij een
//! [`crate::uitslagindeling::Zetelstand`]. Alles komt uit cijfers die er al zijn: niemand typt iets.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::cijfers::Soort;
use crate::doorrekening::{DOORREKENING, EK_ZETELS};
use crate::onderdeel::Onderdeel;
use crate::{Stand, Weigering};

/// Hoeveel Partijen er hooguit onder elkaar staan.
const RIJEN: usize = 8;
/// Hoeveel Partijen er om de laatste zetel strijden.
const KANSHEBBERS: usize = 5;

#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, PartialEq, Eq)]
#[ts(export)]
pub enum Duidingsoort {
    /// Wie de laatste restzetel krijgt, en hoeveel de anderen tekortkomen.
    LaatsteZetel,
    /// Het Kabinet met telkens één Partij erbij, tegen de Meerderheid.
    KabinetPlusEen,
    /// Hoe zwaar elke Provincie meetelt voor de Eerste Kamer.
    Provinciegewicht,
    /// Per Provincie waar de Doorrekening op steunt: exitpoll, tussenstand of uitslag.
    Zekerheid,
}

impl Duidingsoort {
    pub const ALLE: [Duidingsoort; 4] =
        [Self::LaatsteZetel, Self::KabinetPlusEen, Self::Provinciegewicht, Self::Zekerheid];

    /// Het `id` van het vaste Sjabloon.
    pub fn sjabloon_id(self) -> &'static str {
        match self {
            Self::LaatsteZetel => "laatste-zetel",
            Self::KabinetPlusEen => "kabinet-plus-een",
            Self::Provinciegewicht => "provinciegewicht",
            Self::Zekerheid => "zekerheid",
        }
    }

    /// De naam van het vaste Sjabloon, ook de kop in beeld.
    pub fn naam(self) -> &'static str {
        match self {
            Self::LaatsteZetel => "De laatste zetel",
            Self::KabinetPlusEen => "Kabinet plus één partij",
            Self::Provinciegewicht => "Zo zwaar telt elke provincie",
            Self::Zekerheid => "Waar de prognose op steunt",
        }
    }
}

/// Eén rij: links de naam, dan de balk en rechts het getal.
#[derive(Serialize, Deserialize, TS, Clone, Debug, Default, PartialEq, Eq)]
#[ts(export)]
pub struct Duidingsrij {
    pub naam: String,
    /// De partijkleur; zonder: de kleur van het Blok.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub kleur: Option<String>,
    /// Het neutrale begin van de balk, in duizendsten van de breedte (bij [`Duidingsoort::KabinetPlusEen`]
    /// het Kabinet).
    pub basis: u16,
    /// Waar de balk eindigt, in duizendsten van de breedte.
    pub tot: u16,
    pub getal: String,
    /// Klein achter het getal.
    pub noot: String,
    /// Springt eruit: haalt het, of staat vast.
    pub nadruk: bool,
}

/// De inhoud van een Duiding op het moment van klaarzetten.
#[derive(Serialize, Deserialize, TS, Clone, Debug, Default, PartialEq, Eq)]
#[ts(export)]
pub struct Duiding {
    /// De regel onder de kop.
    pub regel: String,
    pub rijen: Vec<Duidingsrij>,
    /// Een streep door alle rijen, in duizendsten van de breedte, met zijn getal erboven.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub streep: Option<(u16, String)>,
    /// De set waaruit de rijen komen, als dat er één is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub set: Option<String>,
    /// Waar de rijen van afhangen ([`Stand::duidingstempel`]): verandert dit, dan zijn er nieuwere
    /// cijfers.
    #[serde(default)]
    pub stempel: String,
}

fn duizendsten(deel: u64, geheel: u64) -> u16 {
    (deel * 1000).checked_div(geheel).unwrap_or(0).min(1000) as u16
}

/// Een percentage met één cijfer achter de komma: "0,4%".
fn procent(duizendsten: u64) -> String {
    format!("{},{}%", duizendsten / 10, duizendsten % 10)
}

impl Stand {
    /// De Duiding met de cijfers van nu.
    pub fn duiding(&self, soort: Duidingsoort) -> Result<Duiding, Weigering> {
        self.alleen_provinciale_staten()?;
        let mut duiding = match soort {
            Duidingsoort::LaatsteZetel => self.laatste_zetel()?,
            Duidingsoort::KabinetPlusEen => self.kabinet_plus_een()?,
            Duidingsoort::Provinciegewicht => self.provinciegewicht(),
            Duidingsoort::Zekerheid => self.zekerheid(),
        };
        duiding.stempel = self.duidingstempel(soort);
        Ok(duiding)
    }

    /// Alles waar de rijen van afhangen, kort (gelijk aan `duidingstempel` in het dashboard): de set
    /// met haar versie en het Kabinet, of per Provincie de Stemwaarde of de soort cijfers.
    pub fn duidingstempel(&self, soort: Duidingsoort) -> String {
        let status = self.cijfers.doorrekening.as_ref();
        let per_provincie = |waarde: &dyn Fn(Onderdeel) -> String| {
            Onderdeel::PROVINCIES.map(|p| format!("{p:?}:{}", waarde(p))).join(" ")
        };
        match soort {
            Duidingsoort::LaatsteZetel | Duidingsoort::KabinetPlusEen => {
                let set = self.cijfers.hoogste_set(Onderdeel::EersteKamer);
                let mut delen = vec![set.map(|s| s.id.clone()).unwrap_or_default(), set.map_or(0, |s| s.versie).to_string()];
                if soort == Duidingsoort::KabinetPlusEen {
                    delen.extend(self.kabinet.iter().cloned());
                }
                delen.join(" ")
            }
            Duidingsoort::Provinciegewicht => {
                per_provincie(&|p| status.and_then(|d| d.stemwaarden.get(&p)).copied().unwrap_or(0).to_string())
            }
            Duidingsoort::Zekerheid => per_provincie(&|p| {
                let soort = status.and_then(|d| d.bronnen.get(&p)).map(|b| b.soort);
                // de naam zoals het dashboard hem kent
                soort.and_then(|s| serde_json::to_value(s).ok()).and_then(|v| v.as_str().map(str::to_owned)).unwrap_or_default()
            }),
        }
    }

    /// De set van de Eerste Kamer die nu telt: de betrouwbaarste, en dat is ook de Doorrekening.
    pub fn eerste_kamer_set(&self) -> Result<&crate::cijfers::Cijferset, Weigering> {
        self.cijfers.hoogste_set(Onderdeel::EersteKamer).ok_or(Weigering::GeenEersteKamercijfers)
    }

    /// De volgorde bij de laatste restzetel. Elke Partij deelt haar gewogen stemmen door de zetels
    /// die ze dan zou hebben; het hoogste gemiddelde krijgt hem.
    fn laatste_zetel(&self) -> Result<Duiding, Weigering> {
        let set = self.cijfers.beschikbare_doorrekening()?;
        let (Some(stemmen), Some(details)) = (&set.stemmen, &set.doorrekening) else {
            return Err(Weigering::GeenLaatsteZetel);
        };
        let gelijk = details.onbeslist.as_ref();
        let winnaar = details.laatste_restzetel.as_ref().map(|l| l.winnaar.as_str());
        if winnaar.is_none() && gelijk.is_none() {
            return Err(Weigering::GeenLaatsteZetel);
        }
        // de zetels die een Partij met de laatste erbij zou hebben
        let mut kans: Vec<(&str, u64, u64)> = stemmen
            .iter()
            .filter(|(_, s)| **s > 0)
            .map(|(p, s)| (p.as_str(), *s, u64::from(set.zetels_van(p)) + u64::from(winnaar != Some(p.as_str()))))
            .collect();
        kans.sort_by(|a, b| (u128::from(b.1) * u128::from(a.2)).cmp(&(u128::from(a.1) * u128::from(b.2))).then(a.0.cmp(b.0)));
        // bij een gelijke stand staat de winnaar toch bovenaan
        if let Some(i) = winnaar.and_then(|w| kans.iter().position(|k| k.0 == w)) {
            kans[..=i].rotate_right(1);
        }
        let Some(&(_, s1, z1)) = kans.first() else { return Err(Weigering::GeenLaatsteZetel) };
        // de gemiddelden liggen vlak bij elkaar: laat alleen het laatste stuk tot de zetel zien, en zeg dat erbij
        let dichtbij = |s: u64, z: u64| (u128::from(s) * u128::from(z1) * 1000 / (u128::from(s1) * u128::from(z)).max(1)).min(1000) as u64;
        let aantal = KANSHEBBERS.max(gelijk.map_or(0, |g| g.partijen.len()));
        let verst = kans.iter().take(aantal).map(|&(_, s, z)| 1000 - dichtbij(s, z)).max().unwrap_or(0);
        // in stappen van 5 procent, met ruimte zodat ook de laatste nog een balk heeft
        let stuk = (verst * 5 / 4).div_ceil(50).clamp(1, 20) * 50;
        let gelijk_met = |p: &str| gelijk.is_some_and(|g| g.partijen.iter().any(|q| q == p));
        let rijen = kans
            .iter()
            .take(aantal)
            .map(|&(p, s, z)| {
                let tekort = 1000 - dichtbij(s, z);
                let (getal, nadruk) = if winnaar == Some(p) {
                    ("Net wel".into(), true)
                } else if gelijk_met(p) {
                    ("Gelijk".into(), true)
                } else {
                    (format!("{} tekort", procent(tekort.max(1))), false)
                };
                let partij = self.cijfers.partij(p);
                Duidingsrij {
                    naam: partij.map_or(p, |q| q.kort.as_str()).into(),
                    kleur: partij.map(|q| q.kleur.clone()),
                    basis: 0,
                    tot: ((stuk - tekort) * 1000 / stuk) as u16,
                    getal,
                    noot: format!("voor zetel {z}"),
                    nadruk,
                }
            })
            .collect();
        Ok(Duiding {
            regel: format!("{}: de laatste {}% tot de restzetel", set.label, stuk / 10),
            rijen,
            streep: Some((1000, "zetel".into())),
            set: Some(set.id.clone()),
            ..Duiding::default()
        })
    }

    fn kabinet_plus_een(&self) -> Result<Duiding, Weigering> {
        let set = self.eerste_kamer_set()?;
        if self.kabinet.is_empty() {
            return Err(Weigering::GeenKabinet);
        }
        let context = self.coalitiecontext.clone().unwrap_or_default();
        let kabinet = context.partijen_in(set, &self.kabinet);
        let nu: u32 = kabinet.iter().map(|p| set.zetels_van(p)).sum();
        let drempel = u32::from(EK_ZETELS / 2 + 1);
        let alle = u64::from(EK_ZETELS);
        let mut anderen: Vec<(&crate::cijfers::Partij, u32)> = set
            .zetels
            .iter()
            .filter(|(p, z)| **z > 0 && !kabinet.contains(p))
            .filter_map(|(p, z)| Some((self.cijfers.partij(p)?, u32::from(*z))))
            .collect();
        anderen.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.sleutel.cmp(&b.0.sleutel)));
        anderen.truncate(RIJEN);
        Ok(Duiding {
            regel: format!("Kabinet nu {nu} zetels, voor een meerderheid zijn er {drempel} nodig"),
            rijen: anderen
                .into_iter()
                .map(|(p, z)| Duidingsrij {
                    naam: p.kort.clone(),
                    kleur: Some(p.kleur.clone()),
                    basis: duizendsten(nu.into(), alle),
                    tot: duizendsten((nu + z).into(), alle),
                    getal: (nu + z).to_string(),
                    noot: if nu + z >= drempel { "meerderheid".into() } else { format!("{} tekort", drempel - nu - z) },
                    nadruk: nu + z >= drempel,
                })
                .collect(),
            streep: Some((duizendsten(drempel.into(), alle), drempel.to_string())),
            set: Some(set.id.clone()),
            ..Duiding::default()
        })
    }

    /// Per Provincie haar zetels maal hun Stemwaarde, van zwaar naar licht.
    fn provinciegewicht(&self) -> Duiding {
        let waarden = self.cijfers.doorrekening.as_ref().map(|d| d.stemwaarden.clone()).unwrap_or_default();
        let mut gewicht: Vec<(Onderdeel, u64, u16)> = Onderdeel::PROVINCIES
            .into_iter()
            .map(|p| {
                let waarde = waarden.get(&p).copied().unwrap_or(0);
                (p, u64::from(waarde) * u64::from(self.cijfers.zetelaantal(p)), waarde)
            })
            .collect();
        gewicht.sort_by_key(|g| std::cmp::Reverse(g.1));
        let totaal: u64 = gewicht.iter().map(|g| g.1).sum();
        let zwaarste = gewicht.first().map_or(1, |g| g.1);
        Duiding {
            regel: "Aandeel in de stemmen voor de Eerste Kamer".into(),
            rijen: gewicht
                .into_iter()
                .map(|(p, g, waarde)| Duidingsrij {
                    naam: naam(p),
                    basis: 0,
                    tot: duizendsten(g, zwaarste),
                    getal: procent(u64::from(duizendsten(g, totaal))),
                    noot: format!("1 lid telt voor {waarde}"),
                    ..Duidingsrij::default()
                })
                .collect(),
            ..Duiding::default()
        }
    }

    /// Per Provincie, van noord naar zuid, hoe ver de cijfers zijn.
    fn zekerheid(&self) -> Duiding {
        let bronnen = self.cijfers.doorrekening.as_ref().map(|d| d.bronnen.clone()).unwrap_or_default();
        let mut klaar = 0;
        let rijen = Onderdeel::PROVINCIES
            .into_iter()
            .map(|p| {
                let (tot, getal) = match bronnen.get(&p).map(|b| b.soort) {
                    None | Some(Soort::Peiling | Soort::Doorrekening) => (0, "Nog niets"),
                    Some(Soort::Exitpoll) => (333, "Exitpoll"),
                    Some(Soort::Prognose) => (333, "Prognose"),
                    Some(Soort::Tussenstand) => (667, "Tussenstand"),
                    Some(Soort::VoorlopigeUitslag) => (1000, "Voorlopige uitslag"),
                    Some(Soort::Uitslag) => (1000, "Uitslag"),
                };
                klaar += usize::from(tot == 1000);
                Duidingsrij { naam: naam(p), tot, getal: getal.into(), nadruk: tot == 1000, ..Duidingsrij::default() }
            })
            .collect();
        Duiding {
            regel: format!("{klaar} van {} provincies met een uitslag", Onderdeel::PROVINCIES.len()),
            rijen,
            ..Duiding::default()
        }
    }
}

fn naam(p: Onderdeel) -> String {
    crate::kaart::indeling().provincies.iter().find(|k| k.code == p).map(|k| k.naam.clone()).unwrap_or_default()
}

/// Of deze Duiding op de Doorrekening steunt.
pub(crate) fn uit_doorrekening(soort: Duidingsoort, inhoud: Option<&Duiding>) -> bool {
    soort == Duidingsoort::LaatsteZetel || inhoud.is_some_and(|d| d.set.as_deref() == Some(DOORREKENING))
}

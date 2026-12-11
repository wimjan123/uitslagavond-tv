//! Kaartbeeld: een losse kleuring van de Provincies en gemeenten op de Kaart, de tegenhanger van
//! het Stoelbeeld (ADR 0005). Het staat los klaar in het Voorbeeld, in de Ether en in Presets, en
//! blijft bewaard bij een wissel tussen Zaal en Kaart.
//!
//! De Renderer rekent de kleuren, de labels en de legenda zelf uit de Stand
//! ([`Kaartbeeld::kleuren`], [`Kaartbeeld::legenda`]), zodat een nieuwe uitslag of gemeente meteen
//! op de Kaart komt en Ether en Reserve dezelfde Kaart tonen.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::Kleur;
use crate::cijfers::{Cijfers, Cijferset, Partij, Soort};
use crate::onderdeel::Onderdeel;
use crate::sjabloon::{Kaartstijl, Plek};

/// Hoe de Kaart kleurt.
#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[ts(export)]
pub enum Kaartmodus {
    /// Elke Provincie in de kleur van de Partij met de meeste Zetels, en de gemeenten van de
    /// opgetilde Provincie in de kleur van de Partij met de meeste stemmen.
    #[default]
    GrootstePartij,
    /// Hoe sterk één Partij is: haar aandeel in de Zetels (per Provincie) of in de stemmen (per
    /// gemeente), van licht naar haar volle kleur.
    Partijsterkte,
    /// Winst en verlies van één Partij tegen de Vergelijkingsset: in Zetels per Provincie en in
    /// procentpunten per gemeente, van rood (verlies) via licht naar groen (winst).
    WinstEnVerlies,
    /// Licht waar de uitslag binnen is, neutraal waar nog niet.
    Binnen,
}

impl Kaartmodus {
    pub const ALLE: [Kaartmodus; 4] =
        [Kaartmodus::GrootstePartij, Kaartmodus::Partijsterkte, Kaartmodus::WinstEnVerlies, Kaartmodus::Binnen];

    /// Of deze modus een gekozen Partij nodig heeft.
    pub fn met_partij(self) -> bool {
        matches!(self, Kaartmodus::Partijsterkte | Kaartmodus::WinstEnVerlies)
    }
}

/// Een losse kleuring van de Kaart voor Voorbeeld (Preview) of Ether (Live).
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq, Eq)]
#[ts(export)]
pub struct Kaartbeeld {
    pub modus: Kaartmodus,
    /// De Partij (sleutel) bij [`Kaartmodus::Partijsterkte`] en [`Kaartmodus::WinstEnVerlies`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub partij: Option<String>,
    /// Bij [`Kaartmodus::WinstEnVerlies`]: vergelijk met de uitslag van dit jaar in elk onderdeel.
    /// Zonder: de Vergelijkingsset van elk onderdeel.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub vergelijk_jaar: Option<u16>,
    /// De kaartlegenda bovenin.
    #[serde(default = "aan")]
    pub legenda: bool,
    /// De labels met naam en waarde per Provincie.
    #[serde(default = "aan")]
    pub labels: bool,
    /// Korte naam voor de laag-chip.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub label: Option<String>,
}

fn aan() -> bool {
    true
}

impl Default for Kaartbeeld {
    fn default() -> Self {
        Kaartbeeld {
            modus: Kaartmodus::default(),
            partij: None,
            vergelijk_jaar: None,
            legenda: true,
            labels: true,
            label: None,
        }
    }
}

/// Hoeveel Partijen de legenda bij Grootste Partij hoogstens noemt.
const LEGENDA_PARTIJEN: usize = 8;

/// De kleuren en labelwaarden van de Kaart. Een gebied dat ontbreekt heeft nog geen cijfers:
/// neutraal, en een label zonder waarde.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Kaartkleuren {
    pub provincies: BTreeMap<Onderdeel, Kleur>,
    /// Per CBS-gemeentecode, alleen waar gemeentecijfers zijn.
    pub gemeenten: BTreeMap<String, Kleur>,
    /// De waarde in het label van elke Provincie met cijfers, zoals "BBB 15" of "+3".
    pub waarden: BTreeMap<Onderdeel, String>,
    /// De soort van de cijfers van elke Provincie met cijfers.
    pub soorten: BTreeMap<Onderdeel, Soort>,
    /// Of wat nog niet [`zeker`] is een sluier krijgt: alleen bij Grootste Partij, waar een kleur
    /// een Partij is. Bij Partijsterkte en Winst en verlies is lichter al een waarde (minder
    /// aandeel, minder winst); daar staat de soort in elk label.
    pub sluier: bool,
}

/// Of cijfers van deze soort op de Kaart als zeker gelden, zonder sluier: een voorlopige
/// uitslag, een uitslag of een Doorrekening. Een peiling, exitpoll, prognose of tussenstand kan
/// nog verschuiven (`docs/kaart-herontwerp.md`).
pub fn zeker(soort: Soort) -> bool {
    matches!(soort, Soort::VoorlopigeUitslag | Soort::Uitslag | Soort::Doorrekening)
}

/// Hoe een soort cijfers op de Kaart heet, in een label of de legenda.
pub fn soortnaam(soort: Soort) -> &'static str {
    match soort {
        Soort::Peiling => "peiling",
        Soort::Exitpoll => "exitpoll",
        Soort::Prognose => "prognose",
        Soort::Tussenstand => "tussenstand",
        Soort::VoorlopigeUitslag => "voorlopige uitslag",
        Soort::Uitslag => "uitslag",
        Soort::Doorrekening => "doorrekening",
    }
}

/// De kaartlegenda: een titel en een rij kleurvakken met tekst.
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq, Eq)]
#[ts(export)]
pub struct Legenda {
    pub titel: String,
    pub vakken: Vec<Legendavak>,
}

#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq, Eq)]
#[ts(export)]
pub struct Legendavak {
    /// Zonder kleur: de neutrale kleur van de Kaart (nog geen cijfers).
    #[ts(type = "string | null")]
    pub kleur: Option<Kleur>,
    /// Mag leeg zijn: een vak in een schaal zonder eigen getal.
    pub tekst: String,
}

/// Wat een gebied in een modus heeft.
#[derive(Clone, Debug, PartialEq)]
enum Meting {
    Grootste { partij: String, getal: u64 },
    /// Aandeel van 0 tot 1 en het getal zelf (Zetels of stemmen).
    Sterkte { aandeel: f64, getal: u64 },
    /// Zetels (Provincie) of procentpunten (gemeente).
    Verschil(f64),
    Binnen,
}

/// Een schaal bij Partijsterkte (hoogste aandeel) of Winst en verlies (grootste verschil), mooi
/// afgerond zodat de legenda ronde getallen heeft.
fn schaal(modus: Kaartmodus, metingen: impl Iterator<Item = f64>) -> f64 {
    // een fractie eraf, zodat 90,000000001% niet naar 95% gaat
    let max = metingen.fold(0.0_f64, f64::max) - 1e-9;
    match modus {
        // in procenten, op 5 afgerond naar boven
        Kaartmodus::Partijsterkte => ((max * 100.0 / 5.0).ceil() * 5.0).max(5.0) / 100.0,
        // in Zetels of hele procentpunten
        Kaartmodus::WinstEnVerlies => max.ceil().max(1.0),
        _ => 1.0,
    }
}

fn meng(a: Kleur, b: Kleur, t: f32) -> Kleur {
    let t = t.clamp(0.0, 1.0);
    let m = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t).round() as u8;
    Kleur { r: m(a.r, b.r), g: m(a.g, b.g), b: m(a.b, b.b) }
}

fn partijkleur(cijfers: &Cijfers, sleutel: &str) -> Option<Kleur> {
    cijfers.partij(sleutel)?.kleur.parse().ok()
}

fn sterktekleur(stijl: &Kaartstijl, kleur: Kleur, t: f64) -> Kleur {
    let vanaf = f32::from(stijl.sterkte_vanaf.min(100)) / 100.0;
    meng(stijl.binnen, kleur, vanaf + (1.0 - vanaf) * t as f32)
}

fn verschilkleur(stijl: &Kaartstijl, t: f64) -> Kleur {
    if t >= 0.0 { meng(stijl.binnen, stijl.winst, t as f32) } else { meng(stijl.binnen, stijl.verlies, -t as f32) }
}

/// Een heel getal met "+" ervoor, of een echt minteken (`docs/vormgeving.md`).
fn met_teken(v: f64) -> String {
    let n = v.round() as i64;
    match n {
        1.. => format!("+{n}"),
        0 => "0".into(),
        _ => format!("−{}", n.unsigned_abs()),
    }
}

fn procent(aandeel: f64) -> String {
    format!("{}%", (aandeel * 100.0).round() as i64)
}

fn zetels_tekst(n: u64) -> String {
    if n == 1 { "1 zetel".into() } else { format!("{n} zetels") }
}

impl Kaartbeeld {
    /// De gekozen Partij, als de modus er een nodig heeft en ze bestaat.
    fn gekozen<'a>(&self, cijfers: &'a Cijfers) -> Option<&'a Partij> {
        cijfers.partij(self.partij.as_deref()?)
    }

    /// Of de Partij in dit onderdeel meedoet: ze staat in de set, of doet er volgens de
    /// partijlijst aan mee.
    fn doet_mee(partij: &Partij, onderdeel: Onderdeel, getallen: &BTreeMap<String, impl Copy>) -> bool {
        getallen.contains_key(&partij.sleutel) || partij.doet_mee_in(onderdeel)
    }

    /// De set waartegen Winst en verlies in dit onderdeel rekent.
    fn vorige<'a>(&self, cijfers: &'a Cijfers, onderdeel: Onderdeel) -> Option<&'a Cijferset> {
        match self.vergelijk_jaar {
            Some(jaar) => cijfers.sets_in(onderdeel).rfind(|s| s.jaar == Some(jaar) && s.soort == Soort::Uitslag),
            None => cijfers.vergelijkingsset(onderdeel),
        }
    }

    /// De stemmen of Zetels van de Partij plus haar Voorgangers in een eerdere uitslag.
    fn eerder<T: Copy + Into<u64>>(partij: &Partij, onderdeel: Onderdeel, getallen: &BTreeMap<String, T>) -> u64 {
        std::iter::once(&partij.sleutel)
            .chain(partij.voorgangers_in(onderdeel))
            .filter_map(|s| getallen.get(s).copied())
            .map(Into::into)
            .sum()
    }

    fn meet_provincie(&self, cijfers: &Cijfers, provincie: Onderdeel, set: &Cijferset) -> Option<Meting> {
        let totaal = u64::from(set.totaal());
        match self.modus {
            Kaartmodus::GrootstePartij => {
                grootste(cijfers, set.zetels.iter().map(|(p, z)| (p, u64::from(*z))))
                    .map(|(partij, getal)| Meting::Grootste { partij, getal })
            }
            Kaartmodus::Binnen => (totaal > 0).then_some(Meting::Binnen),
            Kaartmodus::Partijsterkte => {
                let p = self.gekozen(cijfers)?;
                if totaal == 0 || !Self::doet_mee(p, provincie, &set.zetels) {
                    return None;
                }
                let getal = u64::from(set.zetels_van(&p.sleutel));
                Some(Meting::Sterkte { aandeel: getal as f64 / totaal as f64, getal })
            }
            Kaartmodus::WinstEnVerlies => {
                let p = self.gekozen(cijfers)?;
                let vorige = self.vorige(cijfers, provincie)?;
                if totaal == 0 || !Self::doet_mee(p, provincie, &set.zetels) {
                    return None;
                }
                let nu = u64::from(set.zetels_van(&p.sleutel));
                Some(Meting::Verschil(nu as f64 - Self::eerder(p, provincie, &vorige.zetels) as f64))
            }
        }
    }

    fn meet_gemeente(
        &self,
        cijfers: &Cijfers,
        provincie: Onderdeel,
        gemeente: &str,
        stemmen: &BTreeMap<String, u64>,
    ) -> Option<Meting> {
        let totaal: u64 = stemmen.values().sum();
        match self.modus {
            Kaartmodus::GrootstePartij => grootste(cijfers, stemmen.iter().map(|(p, s)| (p, *s)))
                .map(|(partij, getal)| Meting::Grootste { partij, getal }),
            Kaartmodus::Binnen => (totaal > 0).then_some(Meting::Binnen),
            Kaartmodus::Partijsterkte => {
                let p = self.gekozen(cijfers)?;
                if totaal == 0 || !Self::doet_mee(p, provincie, stemmen) {
                    return None;
                }
                let getal = stemmen.get(&p.sleutel).copied().unwrap_or(0);
                Some(Meting::Sterkte { aandeel: getal as f64 / totaal as f64, getal })
            }
            Kaartmodus::WinstEnVerlies => {
                let p = self.gekozen(cijfers)?;
                let vorige = self.vorige(cijfers, provincie)?.gemeenten.get(gemeente)?;
                let vorig_totaal: u64 = vorige.values().sum();
                if totaal == 0 || vorig_totaal == 0 || !Self::doet_mee(p, provincie, stemmen) {
                    return None;
                }
                let nu = stemmen.get(&p.sleutel).copied().unwrap_or(0) as f64 / totaal as f64;
                let toen = Self::eerder(p, provincie, vorige) as f64 / vorig_totaal as f64;
                Some(Meting::Verschil((nu - toen) * 100.0))
            }
        }
    }

    fn provinciemetingen(&self, cijfers: &Cijfers) -> BTreeMap<Onderdeel, Meting> {
        Onderdeel::PROVINCIES
            .into_iter()
            .filter_map(|p| Some((p, self.meet_provincie(cijfers, p, cijfers.hoogste_set(p)?)?)))
            .collect()
    }

    fn gemeentemetingen(&self, cijfers: &Cijfers, provincie: Onderdeel) -> BTreeMap<String, Meting> {
        let Some(set) = cijfers.hoogste_set(provincie) else { return BTreeMap::new() };
        set.gemeenten
            .iter()
            .filter_map(|(g, stemmen)| Some((g.clone(), self.meet_gemeente(cijfers, provincie, g, stemmen)?)))
            .collect()
    }

    fn kleur(&self, cijfers: &Cijfers, stijl: &Kaartstijl, meting: &Meting, schaal: f64) -> Option<Kleur> {
        match meting {
            Meting::Grootste { partij, .. } => partijkleur(cijfers, partij),
            Meting::Binnen => Some(stijl.binnen),
            Meting::Sterkte { aandeel, .. } => {
                Some(sterktekleur(stijl, partijkleur(cijfers, &self.gekozen(cijfers)?.sleutel)?, (aandeel / schaal).min(1.0)))
            }
            Meting::Verschil(v) => Some(verschilkleur(stijl, (v / schaal).clamp(-1.0, 1.0))),
        }
    }

    fn waarde(cijfers: &Cijfers, meting: &Meting) -> String {
        match meting {
            Meting::Grootste { partij, getal } => {
                let kort = cijfers.partij(partij).map_or(partij.as_str(), |p| p.kort.as_str());
                format!("{kort} {getal}")
            }
            Meting::Sterkte { getal, .. } => zetels_tekst(*getal),
            Meting::Verschil(v) => met_teken(*v),
            Meting::Binnen => "binnen".into(),
        }
    }

    /// De kleuren uit de beste actuele set van elke Provincie ([`Cijfers::hoogste_set`]) en de
    /// gemeentecijfers in die set. Bij Partijsterkte en Winst en verlies hebben de Provincies
    /// samen één schaal, en de gemeenten van elke Provincie een eigen. De schaalkleuren komen uit
    /// de Stijl.
    pub fn kleuren(&self, cijfers: &Cijfers, stijl: &Kaartstijl) -> Kaartkleuren {
        let mut uit = Kaartkleuren { sluier: self.modus == Kaartmodus::GrootstePartij, ..Default::default() };
        let provincies = self.provinciemetingen(cijfers);
        let s = schaal(self.modus, provincies.values().filter_map(grootte));
        for (p, m) in &provincies {
            if let Some(k) = self.kleur(cijfers, stijl, m, s) {
                uit.provincies.insert(*p, k);
            }
            uit.waarden.insert(*p, Self::waarde(cijfers, m));
            if let Some(set) = cijfers.hoogste_set(*p) {
                uit.soorten.insert(*p, set.soort);
            }
        }
        for p in Onderdeel::PROVINCIES {
            let gemeenten = self.gemeentemetingen(cijfers, p);
            let s = schaal(self.modus, gemeenten.values().filter_map(grootte));
            for (g, m) in gemeenten {
                if let Some(k) = self.kleur(cijfers, stijl, &m, s) {
                    uit.gemeenten.insert(g, k);
                }
            }
        }
        uit
    }

    /// De legenda bij heel Nederland (`focus` leeg), of bij de opgetilde Provincie: met
    /// gemeentecijfers gaat die over de gemeenten. `None` als er niets te tonen is.
    pub fn legenda(&self, cijfers: &Cijfers, focus: Option<Onderdeel>, stijl: &Kaartstijl) -> Option<Legenda> {
        let per_gemeente = focus.and_then(|p| {
            let m = self.gemeentemetingen(cijfers, p);
            (!m.is_empty()).then_some(m)
        });
        let metingen: Vec<Meting> = match &per_gemeente {
            Some(m) => m.values().cloned().collect(),
            None => self.provinciemetingen(cijfers).into_values().collect(),
        };
        let gemeenten = per_gemeente.is_some();
        let gebieden = if gemeenten { "Gemeenten" } else { "Provincies" };
        let s = schaal(self.modus, metingen.iter().filter_map(grootte));
        match self.modus {
            Kaartmodus::GrootstePartij => {
                let mut tel: Vec<(String, usize)> = Vec::new();
                for m in &metingen {
                    if let Meting::Grootste { partij, .. } = m {
                        match tel.iter_mut().find(|(p, _)| p == partij) {
                            Some((_, n)) => *n += 1,
                            None => tel.push((partij.clone(), 1)),
                        }
                    }
                }
                if tel.is_empty() {
                    return None;
                }
                let plek = |s: &str| cijfers.partijen.iter().position(|p| p.sleutel == s).unwrap_or(usize::MAX);
                tel.sort_by(|(a, x), (b, y)| y.cmp(x).then_with(|| plek(a).cmp(&plek(b))));
                let vakken = tel
                    .iter()
                    .take(LEGENDA_PARTIJEN)
                    .map(|(p, _)| Legendavak {
                        kleur: partijkleur(cijfers, p),
                        tekst: cijfers.partij(p).map_or(p.clone(), |p| p.kort.clone()),
                    })
                    .collect();
                Some(Legenda { titel: "Grootste partij".into(), vakken })
            }
            Kaartmodus::Binnen => Some(Legenda {
                titel: format!("{gebieden} binnen"),
                vakken: vec![
                    Legendavak { kleur: Some(stijl.binnen), tekst: "Binnen".into() },
                    Legendavak { kleur: None, tekst: "Nog niet binnen".into() },
                ],
            }),
            Kaartmodus::Partijsterkte => {
                let p = self.gekozen(cijfers)?;
                let kleur = partijkleur(cijfers, &p.sleutel)?;
                let wat = if gemeenten { "stemmen" } else { "zetels" };
                let vakken = [0.0, 0.25, 0.5, 0.75, 1.0]
                    .into_iter()
                    .map(|t| Legendavak {
                        kleur: Some(sterktekleur(stijl, kleur, t)),
                        tekst: if t == 0.0 || t == 1.0 { procent(t * s) } else { String::new() },
                    })
                    .collect();
                Some(Legenda { titel: format!("{}: aandeel {wat}", p.kort), vakken })
            }
            Kaartmodus::WinstEnVerlies => {
                let p = self.gekozen(cijfers)?;
                let jaar = self
                    .vergelijk_jaar
                    .or_else(|| Onderdeel::PROVINCIES.into_iter().find_map(|o| cijfers.vergelijkingsset(o)?.jaar));
                let eenheid = if gemeenten { " pp" } else { "" };
                let vakken = [-1.0, -0.5, 0.0, 0.5, 1.0]
                    .into_iter()
                    .map(|t: f64| Legendavak {
                        kleur: Some(verschilkleur(stijl, t)),
                        tekst: if t.abs() == 0.5 { String::new() } else { format!("{}{eenheid}", met_teken(t * s)) },
                    })
                    .collect();
                let sinds = jaar.map_or(String::new(), |j| format!(" sinds {j}"));
                Some(Legenda { titel: format!("{}: winst en verlies{sinds}", p.kort), vakken })
            }
        }
    }
}

fn grootte(m: &Meting) -> Option<f64> {
    match m {
        Meting::Sterkte { aandeel, .. } => Some(*aandeel),
        Meting::Verschil(v) => Some(v.abs()),
        _ => None,
    }
}

/// De Partij met het hoogste getal; bij gelijke stand de eerste in de partijlijst. Niemand als
/// niemand iets heeft.
fn grootste<'a>(cijfers: &Cijfers, getallen: impl Iterator<Item = (&'a String, u64)>) -> Option<(String, u64)> {
    let plek = |sleutel: &str| cijfers.partijen.iter().position(|p| p.sleutel == sleutel).unwrap_or(usize::MAX);
    let (sleutel, n) = getallen
        .filter(|(_, n)| *n > 0)
        .max_by(|(a, x), (b, y)| x.cmp(y).then_with(|| plek(b).cmp(&plek(a))))?;
    Some((sleutel.clone(), n))
}

// ======================= de legenda in beeld =======================

/// De legenda staat bovenin, in het midden van het 1920 × 1080-beeld.
pub const LEGENDA_BOVEN: i32 = 40;
pub const LEGENDA_HOOGTE: u32 = 64;
/// Hoe ver de legenda van een Blok van de Graphic wegblijft.
pub const LEGENDA_MARGE: i32 = 16;
/// Lager dan dit (de bovenkant van de onderste 55%) wijkt de legenda niet uit: daar staat de
/// Kaart zelf. Dan verdwijnt hij liever.
pub const LEGENDA_LAAGST: i32 = 486;

impl Legenda {
    /// Een ruime schatting van de breedte in beeld (pixels bij 1080p): de titel en per vak een
    /// kleurvak met tekst.
    pub fn breedte(&self) -> u32 {
        let letters = |t: &str| t.chars().count() as u32;
        let vakken: u32 = self.vakken.iter().map(|v| 44 + letters(&v.tekst) * 13).sum();
        (48 + letters(&self.titel) * 14 + 24 + vakken).min(1800)
    }
}

fn overlapt(a: &Plek, b: &Plek, marge: i32) -> bool {
    a.raakt(b, marge)
}

/// Bij een opgetilde Provincie: bovenin als dat vrij is, anders rechtsonder of linksonder in
/// de titelveilige rand, onder het vak van de Provincie ([`crate::kaart::VAK_PROVINCIE`]). Nooit
/// eronder geschoven, want daar ligt de Provincie met haar label; dan liever geen legenda.
pub fn legendaplek_bij_provincie(breedte: u32, bezet: &[Plek]) -> Option<Plek> {
    let breedte = breedte.min(1920 - 2 * TITELVEILIG_OPZIJ as u32);
    let y = 1080 - TITELVEILIG_ONDER - LEGENDA_HOOGTE as i32;
    let boven = Plek { x: (1920 - breedte as i32) / 2, y: LEGENDA_BOVEN, breedte, hoogte: LEGENDA_HOOGTE };
    let rechts = Plek { x: 1920 - TITELVEILIG_OPZIJ - breedte as i32, y, breedte, hoogte: LEGENDA_HOOGTE };
    let links = Plek { x: TITELVEILIG_OPZIJ, ..rechts };
    [boven, rechts, links].into_iter().find(|p| !bezet.iter().any(|b| overlapt(p, b, LEGENDA_MARGE)))
}

/// De titelveilige rand opzij en onderin (pixels bij 1080p), zoals de Blokken van de Sjablonen.
const TITELVEILIG_OPZIJ: i32 = 96;
const TITELVEILIG_ONDER: i32 = 54;

/// Waar de legenda (zo breed) komt als de Blokken van een actieve Graphic op `bezet` staan:
/// bovenin in het midden, en anders net onder de Blokken die hem daar raken. `None` als hij zo
/// over de Kaart zou vallen.
pub fn legendaplek(breedte: u32, bezet: &[Plek]) -> Option<Plek> {
    let breedte = breedte.min(1920);
    let mut plek = Plek { x: (1920 - breedte as i32) / 2, y: LEGENDA_BOVEN, breedte, hoogte: LEGENDA_HOOGTE };
    // elke stap gaat onder minstens één Blok: na zoveel stappen kan niets meer in de weg staan
    for _ in 0..=bezet.len() {
        let onder = bezet
            .iter()
            .filter(|b| overlapt(&plek, b, LEGENDA_MARGE))
            .map(|b| b.y + b.hoogte as i32 + LEGENDA_MARGE)
            .max();
        match onder {
            None => return (plek.y <= LEGENDA_LAAGST).then_some(plek),
            Some(y) => plek.y = y,
        }
        if plek.y > LEGENDA_LAAGST {
            return None;
        }
    }
    None
}

/// Eén label op de Kaart: waar zijn midden hoort (het labelpunt in beeld) en hoe groot het is,
/// in pixels bij 1080p.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Labelvak {
    pub anker: [f32; 2],
    pub maat: [f32; 2],
}

/// Hoeveel ruimte er minstens tussen twee labels blijft, in pixels bij 1080p.
pub const LABEL_TUSSENRUIMTE: f32 = 6.0;
/// Zo vaak schuift [`schik_labels`] hooguit; twaalf labels liggen na een paar rondes los.
const SCHIK_RONDES: usize = 200;

/// Waar de middens van de labels komen zodat ze elkaar niet raken: labels die vrij staan blijven
/// op hun anker; twee die elkaar raken schuiven elk de helft uit elkaar, langs de as waarlangs
/// dat het minst hoeft (meestal boven elkaar). Dezelfde ankers geven altijd dezelfde plekken.
pub fn schik_labels(labels: &[Labelvak]) -> Vec<[f32; 2]> {
    let mut plek: Vec<[f32; 2]> = labels.iter().map(|l| l.anker).collect();
    for _ in 0..SCHIK_RONDES {
        let mut geschoven = false;
        for i in 0..labels.len() {
            for j in i + 1..labels.len() {
                let (a, b) = (labels[i].maat, labels[j].maat);
                let d = [plek[j][0] - plek[i][0], plek[j][1] - plek[i][1]];
                let te_dicht = [0, 1].map(|as_i| (a[as_i] + b[as_i]) / 2.0 + LABEL_TUSSENRUIMTE - d[as_i].abs());
                if te_dicht[0] <= 0.0 || te_dicht[1] <= 0.0 {
                    continue;
                }
                let as_i = usize::from(te_dicht[1] <= te_dicht[0]);
                // j schuift weg van i; liggen ze gelijk, dan gaat i omhoog of naar links
                let richting = if d[as_i] < 0.0 { -1.0 } else { 1.0 };
                let stap = te_dicht[as_i] / 2.0 * richting;
                plek[i][as_i] -= stap;
                plek[j][as_i] += stap;
                geschoven = true;
            }
        }
        if !geschoven {
            break;
        }
    }
    plek
}

#[cfg(test)]
mod tests {
    use super::*;

    const STIJL: Kaartstijl = Kaartstijl::STANDAARD;
    use crate::cijfers::{Cijferset, Partij, Soort};

    fn partij(sleutel: &str, kleur: &str) -> Partij {
        Partij { sleutel: sleutel.into(), naam: sleutel.into(), kort: sleutel.to_uppercase(), kleur: kleur.into(), ..Default::default() }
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

    fn stemmen(s: &[(&str, u64)]) -> BTreeMap<String, u64> {
        s.iter().map(|(p, n)| (p.to_string(), *n)).collect()
    }

    fn cijfers() -> Cijfers {
        let mut utrecht = set("ps2027-PV26", Onderdeel::PV26, Soort::Uitslag, &[("gl", 10), ("bbb", 12)]);
        utrecht.gemeenten.insert("GM0344".into(), stemmen(&[("gl", 900), ("bbb", 100)]));
        utrecht.gemeenten.insert("GM0307".into(), stemmen(&[("gl", 50), ("bbb", 50)]));
        let mut utrecht_2023 = set("ps2023-PV26", Onderdeel::PV26, Soort::Uitslag, &[("gl", 6), ("bbb", 14)]);
        utrecht_2023.jaar = Some(2023);
        utrecht_2023.gemeenten.insert("GM0344".into(), stemmen(&[("gl", 500), ("bbb", 500)]));
        let mut nh_2023 = set("ps2023-PV27", Onderdeel::PV27, Soort::Uitslag, &[("vvd", 40), ("gl", 2)]);
        nh_2023.jaar = Some(2023);
        let mut nh_2019 = set("ps2019-PV27", Onderdeel::PV27, Soort::Uitslag, &[("vvd", 30), ("gl", 9)]);
        nh_2019.jaar = Some(2019);
        Cijfers {
            partijen: vec![partij("bbb", "#94c11f"), partij("gl", "#c4122f"), partij("vvd", "#1f4e9c")],
            sets: vec![
                utrecht,
                utrecht_2023,
                nh_2023,
                nh_2019,
                // een peiling telt minder dan de uitslag; historisch telt niet
                set("peil-PV26", Onderdeel::PV26, Soort::Peiling, &[("vvd", 40)]),
                set("ps2027-PV27", Onderdeel::PV27, Soort::Uitslag, &[("vvd", 20), ("gl", 7), ("bbb", 2)]),
                set("ps2027-PV31", Onderdeel::PV31, Soort::Tussenstand, &[("gl", 0)]),
            ]
            .into_iter()
            .map(|mut s| {
                s.historisch = s.jaar.is_some();
                s
            })
            .collect(),
            ..Default::default()
        }
    }

    fn kaartbeeld(modus: Kaartmodus, partij: Option<&str>) -> Kaartbeeld {
        Kaartbeeld { modus, partij: partij.map(Into::into), ..Default::default() }
    }

    fn k(hex: &str) -> Kleur {
        hex.parse().unwrap()
    }

    #[test]
    fn grootste_partij_kleurt_elke_provincie_en_de_gemeenten_met_cijfers() {
        let kk = Kaartbeeld::default().kleuren(&cijfers(), &STIJL);
        assert_eq!(kk.provincies.keys().copied().collect::<Vec<_>>(), [Onderdeel::PV26, Onderdeel::PV27]);
        assert_eq!(kk.provincies[&Onderdeel::PV26], k("#94c11f"));
        assert_eq!(kk.provincies[&Onderdeel::PV27], k("#1f4e9c"));
        assert_eq!(kk.gemeenten["GM0344"], k("#c4122f"));
        // gelijk: de eerste in de partijlijst
        assert_eq!(kk.gemeenten["GM0307"], k("#94c11f"));
        assert_eq!(kk.waarden[&Onderdeel::PV26], "BBB 12");
    }

    #[test]
    fn binnen_kleurt_licht_waar_cijfers_zijn_en_laat_de_rest_neutraal() {
        let kk = kaartbeeld(Kaartmodus::Binnen, None).kleuren(&cijfers(), &STIJL);
        assert_eq!(kk.provincies.keys().copied().collect::<Vec<_>>(), [Onderdeel::PV26, Onderdeel::PV27]);
        assert_eq!(kk.provincies[&Onderdeel::PV26], STIJL.binnen);
        assert_eq!(kk.gemeenten.len(), 2);
        assert!(kk.gemeenten.values().all(|&g| g == STIJL.binnen));
        assert_eq!(kk.waarden[&Onderdeel::PV27], "binnen");
        assert!(!kk.waarden.contains_key(&Onderdeel::PV31), "nog niet binnen: geen waarde");
    }

    #[test]
    fn partijsterkte_kleurt_naar_het_aandeel_van_een_partij() {
        let kk = kaartbeeld(Kaartmodus::Partijsterkte, Some("gl")).kleuren(&cijfers(), &STIJL);
        // Utrecht 10 van 22 (45%), Noord-Holland 7 van 29 (24%): schaal tot 50%
        let utrecht = kk.provincies[&Onderdeel::PV26];
        let nh = kk.provincies[&Onderdeel::PV27];
        let afstand = |a: Kleur, b: Kleur| (i32::from(a.r) - i32::from(b.r)).abs() + (i32::from(a.g) - i32::from(b.g)).abs() + (i32::from(a.b) - i32::from(b.b)).abs();
        assert!(afstand(utrecht, k("#c4122f")) < afstand(nh, k("#c4122f")), "Utrecht sterker: {utrecht:?} {nh:?}");
        assert!(afstand(nh, STIJL.binnen) > 30, "ook Noord-Holland heeft kleur");
        assert_eq!(kk.waarden[&Onderdeel::PV26], "10 zetels");
        // gemeenten met een eigen schaal tot 90%: Utrecht-stad 90%, Amersfoort 50%
        assert_eq!(kk.gemeenten["GM0344"], sterktekleur(&STIJL, k("#c4122f"), 1.0));
        assert_eq!(kk.gemeenten["GM0307"], sterktekleur(&STIJL, k("#c4122f"), 0.5 / 0.9));
        // een Partij die nergens meedoet laat de Provincie neutraal
        let kk = kaartbeeld(Kaartmodus::Partijsterkte, Some("vvd")).kleuren(&cijfers(), &STIJL);
        assert!(!kk.provincies.contains_key(&Onderdeel::PV26), "vvd staat niet in Utrecht");
        assert!(kk.provincies.contains_key(&Onderdeel::PV27));
    }

    #[test]
    fn winst_en_verlies_kleurt_groen_en_rood_tegen_de_vergelijkingsset() {
        let kb = kaartbeeld(Kaartmodus::WinstEnVerlies, Some("gl"));
        let kk = kb.kleuren(&cijfers(), &STIJL);
        // Utrecht +4 (6 -> 10), Noord-Holland +5 (2 -> 7): schaal 5
        assert_eq!(kk.waarden[&Onderdeel::PV26], "+4");
        assert_eq!(kk.waarden[&Onderdeel::PV27], "+5");
        assert_eq!(kk.provincies[&Onderdeel::PV27], STIJL.winst);
        assert_eq!(kk.provincies[&Onderdeel::PV26], verschilkleur(&STIJL, 0.8));
        // Utrecht-stad: 90% tegen 50% is +40 pp; Amersfoort heeft geen cijfers van toen
        assert_eq!(kk.gemeenten["GM0344"], STIJL.winst);
        assert!(!kk.gemeenten.contains_key("GM0307"));
        // BBB verloor in Utrecht 2 Zetels
        let kk = kaartbeeld(Kaartmodus::WinstEnVerlies, Some("bbb")).kleuren(&cijfers(), &STIJL);
        assert_eq!(kk.waarden[&Onderdeel::PV26], "−2", "een echt minteken");
        assert_eq!(kk.provincies[&Onderdeel::PV26], STIJL.verlies);
        // tegen 2019: in Noord-Holland -2 voor GL, en Utrecht heeft geen uitslag van 2019
        let kk = Kaartbeeld { vergelijk_jaar: Some(2019), ..kb }.kleuren(&cijfers(), &STIJL);
        assert_eq!(kk.waarden[&Onderdeel::PV27], "−2");
        assert!(!kk.provincies.contains_key(&Onderdeel::PV26));
    }

    #[test]
    fn de_kleuren_van_winst_verlies_binnen_en_de_sterkteschaal_komen_uit_de_stijl() {
        let eigen = Kaartstijl { winst: k("#00ff00"), verlies: k("#ff0000"), binnen: k("#ffffff"), sterkte_vanaf: 0, ..STIJL };
        let kk = kaartbeeld(Kaartmodus::WinstEnVerlies, Some("gl")).kleuren(&cijfers(), &eigen);
        assert_eq!(kk.provincies[&Onderdeel::PV27], k("#00ff00"));
        let kk = kaartbeeld(Kaartmodus::Binnen, None).kleuren(&cijfers(), &eigen);
        assert_eq!(kk.provincies[&Onderdeel::PV26], k("#ffffff"));
        // met sterkte vanaf 0% is een aandeel van nul precies Binnen
        assert_eq!(sterktekleur(&eigen, k("#c4122f"), 0.0), k("#ffffff"));
        // een Stijl van vóór deze velden krijgt de standaard
        let oud: Kaartstijl = serde_json::from_str(r##"{"zee":"#0a1a33","grens":"#96dcfc","neutraal":"#33496b"}"##).unwrap();
        assert_eq!((oud.winst, oud.verlies, oud.binnen, oud.sterkte_vanaf), (STIJL.winst, STIJL.verlies, STIJL.binnen, 12));
    }

    #[test]
    fn winst_en_verlies_telt_de_voorgangers_mee() {
        let mut c = cijfers();
        c.partijen.push(Partij { voorgangers: vec!["gl".into()], doet_mee_in: Some(vec![Onderdeel::PV27]), ..partij("pro", "#e3001b") });
        let nh = c.sets.iter_mut().find(|s| s.id == "ps2027-PV27").unwrap();
        nh.zetels.remove("gl");
        nh.zetels.insert("pro".into(), 6);
        let kk = kaartbeeld(Kaartmodus::WinstEnVerlies, Some("pro")).kleuren(&c, &STIJL);
        assert_eq!(kk.waarden[&Onderdeel::PV27], "+4");
    }

    #[test]
    fn zonder_partij_of_cijfers_blijft_de_kaart_neutraal() {
        // Grootste Partij: geen kleuren, wel de sluier voor wat straks binnenkomt
        assert_eq!(Kaartbeeld::default().kleuren(&Cijfers::default(), &STIJL), Kaartkleuren { sluier: true, ..Default::default() });
        let kk = kaartbeeld(Kaartmodus::Partijsterkte, None).kleuren(&cijfers(), &STIJL);
        assert!(kk.provincies.is_empty() && kk.gemeenten.is_empty());
        assert_eq!(kaartbeeld(Kaartmodus::WinstEnVerlies, Some("onbekend")).legenda(&cijfers(), None, &STIJL), None);
    }

    #[test]
    fn de_legenda_volgt_de_modus_en_bij_een_zoom_de_gemeenten() {
        let c = cijfers();
        let l = Kaartbeeld::default().legenda(&c, None, &STIJL).unwrap();
        assert_eq!(l.titel, "Grootste partij");
        assert_eq!(l.vakken.iter().map(|v| v.tekst.as_str()).collect::<Vec<_>>(), ["BBB", "VVD"]);
        // ingezoomd op Utrecht met gemeentecijfers: de gemeenten
        let l = Kaartbeeld::default().legenda(&c, Some(Onderdeel::PV26), &STIJL).unwrap();
        assert_eq!(l.vakken.iter().map(|v| v.tekst.as_str()).collect::<Vec<_>>(), ["BBB", "GL"]);

        let l = kaartbeeld(Kaartmodus::Binnen, None).legenda(&c, Some(Onderdeel::PV27), &STIJL).unwrap();
        assert_eq!(l.titel, "Provincies binnen", "Noord-Holland heeft geen gemeentecijfers");
        assert_eq!(l.vakken[1].kleur, None, "nog niet binnen: neutraal");

        let l = kaartbeeld(Kaartmodus::Partijsterkte, Some("gl")).legenda(&c, None, &STIJL).unwrap();
        assert_eq!(l.titel, "GL: aandeel zetels");
        assert_eq!(l.vakken.iter().map(|v| v.tekst.as_str()).collect::<Vec<_>>(), ["0%", "", "", "", "50%"]);

        let l = kaartbeeld(Kaartmodus::WinstEnVerlies, Some("gl")).legenda(&c, None, &STIJL).unwrap();
        assert_eq!(l.titel, "GL: winst en verlies sinds 2023");
        assert_eq!(l.vakken.iter().map(|v| v.tekst.as_str()).collect::<Vec<_>>(), ["−5", "", "0", "", "+5"]);
        assert_eq!(l.vakken[0].kleur, Some(STIJL.verlies));
        assert_eq!(l.vakken[4].kleur, Some(STIJL.winst));
        let l = kaartbeeld(Kaartmodus::WinstEnVerlies, Some("gl")).legenda(&c, Some(Onderdeel::PV26), &STIJL).unwrap();
        assert_eq!(l.vakken[4].tekst, "+40 pp");
    }

    #[test]
    fn een_oud_kaartbeeld_heeft_legenda_en_labels_aan() {
        let kb: Kaartbeeld = serde_json::from_str(r#"{"modus":"Binnen"}"#).unwrap();
        assert!(kb.legenda && kb.labels);
        assert_eq!(kb.partij, None);
    }

    fn plek(x: i32, y: i32, breedte: u32, hoogte: u32) -> Plek {
        Plek { x, y, breedte, hoogte }
    }

    #[test]
    fn de_legenda_staat_bovenin_en_wijkt_uit_voor_een_graphic() {
        let vrij = legendaplek(800, &[]).unwrap();
        assert_eq!((vrij.x, vrij.y, vrij.breedte), (560, LEGENDA_BOVEN, 800));
        // een Zetelbalk onderin en een logo in de hoek raken hem niet
        let elders = [plek(120, 860, 1680, 160), plek(1700, 40, 160, 80)];
        assert_eq!(legendaplek(800, &elders), Some(vrij));
        // een titel bovenin: de legenda gaat eronder
        let titel = [plek(300, 30, 1320, 110), plek(120, 860, 1680, 160)];
        let onder = legendaplek(800, &titel).unwrap();
        assert_eq!(onder.y, 30 + 110 + LEGENDA_MARGE);
        // twee Blokken onder elkaar
        let twee = [plek(300, 30, 1320, 110), plek(500, 150, 900, 60)];
        assert_eq!(legendaplek(800, &twee).unwrap().y, 150 + 60 + LEGENDA_MARGE);
        // een paneel van boven tot onder: geen plek meer boven de Kaart
        assert_eq!(legendaplek(800, &[plek(400, 0, 1100, 1080)]), None);
    }

    #[test]
    fn bij_een_opgetilde_provincie_gaat_de_legenda_niet_over_de_provincie() {
        // bovenin vrij: daar, net als bij heel Nederland
        assert_eq!(legendaplek_bij_provincie(800, &[]), legendaplek(800, &[]));
        // een naambalk bovenin (Partij uitgelicht): niet eronder over de Provincie, maar
        // rechtsonder, waar de Kaart naast het vak van de Provincie vrij is
        let naambalk = [plek(0, 0, 1920, 380), plek(96, 724, 520, 292)];
        let p = legendaplek_bij_provincie(800, &naambalk).unwrap();
        assert_eq!((p.x + p.breedte as i32, p.y + p.hoogte as i32), (1920 - 96, 1080 - 54));
        assert!(p.y >= 700, "onder het vak van de Provincie: {p:?}");
        // rechtsonder bezet: linksonder
        let rechts = [plek(0, 0, 1920, 380), plek(1200, 724, 624, 292)];
        assert_eq!(legendaplek_bij_provincie(800, &rechts).unwrap().x, 96);
        // nergens plek: liever geen legenda dan een over de Provincie
        let vol = [plek(0, 0, 1920, 380), plek(0, 700, 1920, 380)];
        assert_eq!(legendaplek_bij_provincie(800, &vol), None);
    }

    /// Een ruime schatting van een label met naam en waarde, zoals de Renderer het tekent.
    fn labelvak(anker: [f32; 2], naam: &str, waarde: Option<&str>, letter: f32) -> Labelvak {
        let breed = |t: &str| t.chars().count() as f32 * letter * 0.6;
        let regels = if waarde.is_some() { 2.0 } else { 1.0 };
        let tekst = breed(naam).max(waarde.map_or(0.0, breed));
        Labelvak { anker, maat: [tekst + 24.0, regels * letter * 1.25 + 8.0] }
    }

    fn raken(a: &Labelvak, pa: [f32; 2], b: &Labelvak, pb: [f32; 2]) -> bool {
        (pa[0] - pb[0]).abs() < (a.maat[0] + b.maat[0]) / 2.0 && (pa[1] - pb[1]).abs() < (a.maat[1] + b.maat[1]) / 2.0
    }

    fn geen_overlap(labels: &[Labelvak], plekken: &[[f32; 2]]) {
        for i in 0..labels.len() {
            for j in i + 1..labels.len() {
                assert!(!raken(&labels[i], plekken[i], &labels[j], plekken[j]), "label {i} {:?} raakt {j} {:?}", plekken[i], plekken[j]);
            }
        }
    }

    /// De twaalf labels op heel Nederland, met waarde, bij deze lettergrootte.
    fn labels_op_nederland(letter: f32) -> Vec<Labelvak> {
        let nl = &crate::kaart::standpunten()[0].stand;
        crate::kaart::indeling()
            .provincies
            .iter()
            .map(|p| {
                let [x, z] = crate::kaart::naar_kaart(p.labelpunt);
                let [nx, ny] = nl.in_beeld([x, crate::kaart::DIKTE, z]).unwrap();
                let anker = [(nx + 1.0) / 2.0 * 1920.0, (1.0 - ny) / 2.0 * 1080.0];
                labelvak(anker, &p.naam, Some("binnen"), letter)
            })
            .collect()
    }

    #[test]
    fn labels_die_vrij_staan_blijven_op_hun_labelpunt() {
        let labels = [labelvak([400.0, 300.0], "Zeeland", None, 24.0), labelvak([900.0, 300.0], "Limburg", None, 24.0)];
        assert_eq!(schik_labels(&labels), [[400.0, 300.0], [900.0, 300.0]]);
    }

    #[test]
    fn op_heel_nederland_raken_de_labels_elkaar_niet() {
        for letter in [24.0, 30.0, 36.0] {
            let labels = labels_op_nederland(letter);
            let plekken = schik_labels(&labels);
            geen_overlap(&labels, &plekken);
            // ze blijven bij hun Provincie
            for (l, p) in labels.iter().zip(&plekken) {
                let weg = ((p[0] - l.anker[0]).powi(2) + (p[1] - l.anker[1]).powi(2)).sqrt();
                assert!(weg < 1.5 * l.maat[1].max(l.maat[0] / 2.0), "{letter}: {weg} px van {:?}", l.anker);
            }
        }
        // zonder schikken raken Groningen en Drenthe elkaar bij letter 30
        let labels = labels_op_nederland(30.0);
        let (gr, dr) = (&labels[0], &labels[2]);
        assert!(raken(gr, gr.anker, dr, dr.anker));
    }

    #[test]
    fn ook_twaalf_labels_op_een_punt_komen_los_van_elkaar() {
        let labels: Vec<_> = (0..12).map(|_| labelvak([960.0, 540.0], "Noord-Holland", Some("binnen"), 30.0)).collect();
        geen_overlap(&labels, &schik_labels(&labels));
    }
}

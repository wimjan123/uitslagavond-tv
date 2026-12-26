//! Het Podiumbeeld: wat een [`Arbeeld`] op een podiumcamera met de hele studio doet.
//!
//! Een kijker heeft één seconde. Daarom heeft elk beeld één boodschap: de titel op de ledwand spreekt die uit, en het
//! glas voor de tafel laat haar zien. De poster (op de zijpanelen, of op het grote scherm vooraan) noemt de partij
//! waar het om gaat, en de streepjes op de vloer tellen de Zetels of de Provincies. Elk getal heeft zijn woord, logo
//! of plek erbij. De vormen komen uit de grafieken van het programma zelf (`docs/vormgeving.md`).

use crate::Kleur;
use crate::Stand;
use crate::ar::{Arbeeld, Paneelregel, provincienaam};
use crate::cijfers::{Cijferset, Partij, Soort};
use crate::onderdeel::Onderdeel;
use crate::sjabloon::GRIJS;

/// Hoeveel staven er hooguit op het glas staan. Bij een Provincie hebben alleen de grootste een staaf en staan de
/// andere ernaast.
pub const STAVEN: usize = 16;
const GROOTSTE: usize = 5;
/// Hoeveel Partijen er hooguit aan elke kant van winst en verlies staan.
pub const PER_KANT: usize = 5;
/// Hoeveel Partijen er bij "Grootste partij" passen.
pub const TEGELS: usize = 4;
/// Vanaf zoveel Zetels past het logo van een Partij in de halve cirkel; de rest is samen "Overig".
const EIGEN_WIG: u16 = 5;
/// Hoeveel Provincies je hooguit tegelijk kunt aanwijzen, en hoeveel namen er in een lijst passen.
const AANWIJZEN: usize = 3;
const NAMEN: usize = 6;

/// Op de kaart: hier gebeurt niets.
pub const STIL: Kleur = Kleur { r: 0x6a, g: 0x69, b: 0x92 };
/// En hier wachten we nog op.
pub const WACHT: Kleur = Kleur { r: 0x35, g: 0x34, b: 0x5c };
/// Winst en verlies, zo licht dat je ze op het donkere glas ziet.
pub const WINST: Kleur = Kleur { r: 0x3d, g: 0xdc, b: 0x84 };
pub const VERLIES: Kleur = Kleur { r: 0xfa, g: 0x43, b: 0x58 };

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Podiumbeeld {
    /// De boodschap, in een paar woorden.
    pub titel: String,
    /// Eronder, hoe zeker de cijfers zijn; leeg bij een uitslag.
    pub zeker: String,
    pub poster: Option<Poster>,
    pub bord: Bord,
    /// De streepjes op de vloer, van links naar rechts. Zonder kleur is het streepje uit.
    pub ring: Vec<Option<Kleur>>,
    /// Op alle wanden staat de zaal van de Eerste Kamer, als het Studiopakket daar een beeld van heeft.
    pub in_de_kamer: bool,
}

/// Een vlak in de kleur van een Partij, met haar logo, een getal en een woord erbij. Zonder Partij is het vlak donker.
#[derive(Clone, Debug, PartialEq)]
pub struct Poster {
    pub partij: Option<Partij>,
    pub inhoud: Posterinhoud,
    /// Een regel extra, zoals "+3 sinds 2023". Alleen op het grote scherm is daar ruimte voor.
    pub bij: String,
    /// Of hij ook op de zijpanelen staat; anders alleen op het grote scherm.
    pub opzij: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Posterinhoud {
    Getal(u16, String),
    /// Van hoeveel naar hoeveel Zetels.
    VanNaar(u16, u16),
    /// Een paar Partijen met hun Zetels onder elkaar.
    Lijst(Vec<Paneelregel>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Staaf {
    pub partij: Partij,
    pub zetels: u16,
    pub verschil: Option<i32>,
}

/// Wat er op het glas staat.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Bord {
    #[default]
    Leeg,
    /// De grootste Partijen als staven, met de kleinere als logo met getal ernaast.
    Staven { staven: Vec<Staaf>, rest: Vec<Staaf> },
    /// Links wie er Zetels verliest, rechts wie er wint; wie het meest verandert eerst.
    Verschil { verlies: Vec<Staaf>, winst: Vec<Staaf> },
    /// De Eerste Kamer als halve cirkel. Zonder Partij is het vak van alle kleinere Partijen samen.
    Wiggen(Vec<(Option<Partij>, u16)>),
    /// Hoe ver het Kabinet is op weg naar de Meerderheid.
    Balk { partijen: Vec<Paneelregel>, zetels: u16, drempel: u16 },
    /// De kaart met per Partij in hoeveel Provincies zij de grootste is.
    Winnaars { land: Land, partijen: Vec<(Partij, u16)> },
    /// De kaart met ernaast wat er te zien is.
    Kaart { land: Land, tekst: Kaarttekst },
}

/// Elke Provincie met haar kleur op de kaart.
pub type Land = Vec<(Onderdeel, Kleur)>;

#[derive(Clone, Debug, PartialEq)]
pub enum Kaarttekst {
    /// Een lijn van de Provincie naar haar naam en haar Zetels, in deze kleur.
    Aanwijzen(Vec<(Onderdeel, u16)>, Kleur),
    /// Zetels erbij (boven nul) of kwijt, en sinds wanneer.
    Som(i32, String),
    Totaal(u16),
    Namen { kop: String, namen: Vec<String> },
}

fn partijkleur(p: &Partij) -> Kleur {
    p.kleur.parse().unwrap_or(GRIJS)
}

/// "+3", "−2" of "0", met een echt minteken.
pub fn met_teken(n: i32) -> String {
    match n {
        0 => "0".into(),
        n if n > 0 => format!("+{n}"),
        n => format!("−{}", n.unsigned_abs()),
    }
}

/// Hoe zeker een set is; een uitslag heeft geen voorbehoud.
fn zekerheid(set: &Cijferset) -> &'static str {
    match set.soort {
        Soort::Peiling => "Peiling",
        Soort::Exitpoll => "Exitpoll",
        Soort::Prognose | Soort::Doorrekening => "Prognose",
        Soort::Tussenstand => "Tussenstand",
        Soort::VoorlopigeUitslag => "Voorlopige uitslag",
        Soort::Uitslag => "",
    }
}

fn zetelwoord(n: u16) -> String {
    if n == 1 { "zetel" } else { "zetels" }.into()
}

fn provinciewoord(n: usize) -> &'static str {
    if n == 1 { "provincie" } else { "provincies" }
}

fn ring(staven: &[Staaf]) -> Vec<Option<Kleur>> {
    staven.iter().flat_map(|s| std::iter::repeat_n(Some(partijkleur(&s.partij)), s.zetels.into())).collect()
}

/// De titel bij een uitslag: wie de grootste is, of dat het gelijk staat. `waar` is "in Noord-Holland".
fn grootste_titel(staven: &[Staaf], waar: &str) -> String {
    match staven {
        [a, b, ..] if a.zetels == b.zetels => format!("Nek aan nek in {waar}"),
        [a, ..] => format!("{} grootste in {waar}", a.partij.kort),
        [] => waar.into(),
    }
}

/// Wie een staaf krijgt en wie ernaast staat: gelijke Partijen blijven bij elkaar.
fn verdeel(mut staven: Vec<Staaf>) -> Bord {
    if staven.len() <= GROOTSTE + 1 {
        return Bord::Staven { staven, rest: Vec::new() };
    }
    let past = |n: usize| staven[n - 1].zetels > staven[n].zetels;
    let n = [GROOTSTE, GROOTSTE - 1, GROOTSTE + 1].into_iter().find(|n| *n < staven.len() && past(*n)).unwrap_or(GROOTSTE);
    let rest = staven.split_off(n);
    Bord::Staven { staven, rest }
}

impl Stand {
    /// Alle Partijen met Zetels in deze set, de grootste eerst, met winst en verlies als dat bekend is.
    fn staven_van(&self, set: &Cijferset) -> Vec<Staaf> {
        let c = &self.cijfers;
        let verschil = c.winst_en_verlies(&set.id);
        let mut staven: Vec<Staaf> = set
            .zetels
            .iter()
            .filter_map(|(p, &zetels)| Some((c.partij(p)?.clone(), zetels)))
            .map(|(partij, zetels)| {
                let verschil = verschil.as_ref().map(|v| v.iter().find(|r| r.partij == partij.sleutel).map_or(0, |r| r.verschil));
                Staaf { partij, zetels, verschil }
            })
            .collect();
        // een Partij die alles verloor staat niet in de set, maar wel in het verlies
        for r in verschil.iter().flatten().filter(|r| !set.zetels.contains_key(&r.partij)) {
            if let Some(p) = c.partij(&r.partij) {
                staven.push(Staaf { partij: p.clone(), zetels: 0, verschil: Some(r.verschil) });
            }
        }
        staven.sort_by_key(|s| std::cmp::Reverse(s.zetels));
        staven
    }

    /// Per Provincie die binnen is de Zetels van één Partij, en haar winst of verlies.
    fn per_provincie(&self, partij: &str) -> Vec<(Onderdeel, u16, Option<i32>)> {
        let c = &self.cijfers;
        Onderdeel::PROVINCIES
            .into_iter()
            .filter_map(|o| {
                let set = c.hoogste_set(o)?;
                let verschil = c.winst_en_verlies(&set.id).map(|v| v.iter().find(|r| r.partij == partij).map_or(0, |r| r.verschil));
                Some((o, set.zetels_van(partij) as u16, verschil))
            })
            .collect()
    }

    /// "Voorlopig" zolang één van de Provincies nog geen uitslag heeft.
    fn landelijk_zeker(&self) -> String {
        let alles = Onderdeel::PROVINCIES.into_iter().filter_map(|o| self.cijfers.hoogste_set(o)).all(|s| s.soort == Soort::Uitslag);
        if alles { "" } else { "Voorlopig" }.into()
    }

    /// Tegen welk jaar de winst en het verlies van deze set zijn.
    fn sinds(&self, set: &Cijferset) -> String {
        self.cijfers.vergelijkingsset_voor(&set.id).and_then(|v| v.jaar).map(|j| format!("sinds {j}")).unwrap_or_default()
    }

    /// De poster van de grootste Partij.
    fn grootste_poster(&self, set: &Cijferset, staven: &[Staaf]) -> Option<Poster> {
        let s = staven.first()?;
        let sinds = self.sinds(set);
        Some(Poster {
            partij: Some(s.partij.clone()),
            inhoud: Posterinhoud::Getal(s.zetels, zetelwoord(s.zetels)),
            bij: s.verschil.filter(|v| *v != 0 && !sinds.is_empty()).map(|v| format!("{} {sinds}", met_teken(v))).unwrap_or_default(),
            opzij: true,
        })
    }

    /// Wat dit AR-beeld met de studio doet, met de laatste cijfers.
    pub fn podiumbeeld(&self, ar: &Arbeeld) -> Podiumbeeld {
        let mut uit = Podiumbeeld::default();
        let c = &self.cijfers;
        let alle_provincies = Onderdeel::PROVINCIES;
        let land = |kleur: &dyn Fn(Onderdeel) -> Kleur| -> Land { alle_provincies.into_iter().map(|o| (o, kleur(o))).collect() };
        match ar {
            Arbeeld::Leeg => {}
            Arbeeld::Nederland => {
                let gewonnen = ar.kaartbeeld().map(|k| k.kleuren(c, &self.stijl.kaart).winnaars).unwrap_or_default();
                let partij = |sleutel: &str| c.partijen.iter().find(|p| p.sleutel == sleutel || p.kort == sleutel);
                let mut partijen: Vec<(Partij, u16)> = Vec::new();
                for p in gewonnen.values().filter_map(|(p, _)| partij(p)) {
                    match partijen.iter_mut().find(|w| w.0.sleutel == p.sleutel) {
                        Some(w) => w.1 += 1,
                        None => partijen.push((p.clone(), 1)),
                    }
                }
                partijen.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.sleutel.cmp(&b.0.sleutel)));
                uit.titel = match &partijen[..] {
                    [a] if a.1 == 12 => format!("{} overal de grootste", a.0.kort),
                    [a, b, ..] if a.1 > b.1 => format!("{} het vaakst de grootste", a.0.kort),
                    _ => "Grootste partij per provincie".into(),
                };
                uit.ring = partijen.iter().flat_map(|(p, n)| std::iter::repeat_n(Some(partijkleur(p)), (*n).into())).collect();
                uit.ring.resize(alle_provincies.len(), None);
                if !partijen.is_empty() {
                    uit.zeker = self.landelijk_zeker();
                    // de tegels op het glas zeggen het al; het grote scherm herhaalt alleen de winnaar
                    let (p, n) = &partijen[0];
                    uit.poster = Some(Poster {
                        partij: Some(p.clone()),
                        inhoud: Posterinhoud::Getal(*n, provinciewoord((*n).into()).into()),
                        bij: String::new(),
                        opzij: false,
                    });
                    partijen.truncate(TEGELS);
                    let kleur = |o: Onderdeel| gewonnen.get(&o).and_then(|(p, _)| partij(p)).map_or(WACHT, partijkleur);
                    uit.bord = Bord::Winnaars { land: land(&kleur), partijen };
                }
            }
            Arbeeld::Provincie { provincie } | Arbeeld::ProvincieVerschil { provincie } => {
                let naam = provincienaam(*provincie);
                let Some(set) = c.hoogste_set(*provincie) else {
                    uit.titel = naam;
                    return uit;
                };
                let alle = self.staven_van(set);
                uit.ring = ring(&alle);
                if matches!(ar, Arbeeld::Provincie { .. }) {
                    let staven: Vec<Staaf> = alle.into_iter().filter(|s| s.zetels > 0).collect();
                    (uit.titel, uit.zeker) = (grootste_titel(&staven, &naam), zekerheid(set).into());
                    uit.poster = self.grootste_poster(set, &staven);
                    uit.bord = verdeel(staven);
                    return uit;
                }
                let mut anders: Vec<Staaf> = alle.into_iter().filter(|s| s.verschil.is_some_and(|v| v != 0)).collect();
                let hoeveel = |s: &Staaf| s.verschil.unwrap_or(0).unsigned_abs();
                anders.sort_by_key(|s| std::cmp::Reverse((hoeveel(s), s.zetels)));
                uit.zeker = match zekerheid(set) {
                    "" => naam,
                    z => format!("{naam}, {}", z.to_lowercase()),
                };
                uit.titel = match &anders[..] {
                    [a, rest @ ..] if rest.first().is_none_or(|b| hoeveel(b) < hoeveel(a)) => {
                        let nu = a.zetels;
                        uit.poster = Some(Poster {
                            partij: Some(a.partij.clone()),
                            inhoud: Posterinhoud::VanNaar((i32::from(nu) - a.verschil.unwrap_or(0)).max(0) as u16, nu),
                            bij: self.sinds(set),
                            opzij: true,
                        });
                        format!("{} {} het meest", a.partij.kort, if a.verschil < Some(0) { "verliest" } else { "groeit" })
                    }
                    [] => "Niemand wint of verliest".into(),
                    _ => "Winst en verlies".into(),
                };
                let (mut winst, mut verlies): (Vec<_>, Vec<_>) = anders.into_iter().partition(|s| s.verschil > Some(0));
                winst.truncate(PER_KANT);
                verlies.truncate(PER_KANT);
                if !winst.is_empty() || !verlies.is_empty() {
                    uit.bord = Bord::Verschil { verlies, winst };
                }
            }
            Arbeeld::Partijsterkte { partij } => {
                let Some(p) = c.partij(partij) else { return uit };
                let kleur = partijkleur(p);
                let per = self.per_provincie(partij);
                let totaal = per.iter().map(|r| r.1).sum::<u16>();
                let meeste = per.iter().map(|r| r.1).max().unwrap_or(0);
                let top: Vec<(Onderdeel, u16)> = per.iter().filter(|r| r.1 == meeste && meeste > 0).map(|r| (r.0, r.1)).collect();
                let sterkst = !top.is_empty() && top.len() <= AANWIJZEN && top.len() < per.len();
                uit.titel = if sterkst { format!("Hier is {} het sterkst", p.kort) } else { format!("{} in de provincies", p.kort) };
                uit.zeker = self.landelijk_zeker();
                uit.poster = Some(Poster {
                    partij: Some(p.clone()),
                    inhoud: Posterinhoud::Getal(totaal, zetelwoord(totaal)),
                    bij: "alle provincies".into(),
                    opzij: true,
                });
                uit.ring = std::iter::repeat_n(Some(kleur), totaal.min(75).into()).collect();
                let met = |o: Onderdeel| if sterkst { top.iter().any(|t| t.0 == o) } else { per.iter().any(|r| r.0 == o && r.1 > 0) };
                uit.bord = Bord::Kaart {
                    land: land(&|o| if met(o) { kleur } else { STIL }),
                    tekst: if sterkst { Kaarttekst::Aanwijzen(top, kleur) } else { Kaarttekst::Totaal(totaal) },
                };
            }
            Arbeeld::Partijverschil { partij } => {
                let Some(p) = c.partij(partij) else { return uit };
                let per = self.per_provincie(partij);
                let som = per.iter().filter_map(|r| r.2).sum::<i32>();
                let (erbij, eraf) = (per.iter().filter(|r| r.2 > Some(0)).count(), per.iter().filter(|r| r.2 < Some(0)).count());
                let overal = |n: usize| n == alle_provincies.len();
                uit.titel = match (som, erbij, eraf) {
                    (_, n, _) if overal(n) => format!("{} groeit overal", p.kort),
                    (_, _, n) if overal(n) => format!("{} verliest overal", p.kort),
                    (s, n, _) if s > 0 => format!("{} groeit in {n} {}", p.kort, provinciewoord(n)),
                    (s, _, n) if s < 0 => format!("{} verliest in {n} {}", p.kort, provinciewoord(n)),
                    _ => format!("{} blijft gelijk", p.kort),
                };
                uit.zeker = self.landelijk_zeker();
                let nu = per.iter().map(|r| r.1).sum::<u16>();
                let sinds = Onderdeel::PROVINCIES.into_iter().filter_map(|o| c.hoogste_set(o)).map(|s| self.sinds(s)).find(|s| !s.is_empty()).unwrap_or_default();
                uit.poster = Some(Poster {
                    partij: Some(p.clone()),
                    inhoud: Posterinhoud::VanNaar((i32::from(nu) - som).max(0) as u16, nu),
                    bij: sinds.clone(),
                    opzij: true,
                });
                let kleur = |v: i32| match v {
                    0 => STIL,
                    1.. => WINST,
                    _ => VERLIES,
                };
                uit.ring = std::iter::repeat_n(Some(kleur(som)), som.unsigned_abs().min(75) as usize).collect();
                uit.bord = Bord::Kaart {
                    land: land(&|o| per.iter().find(|r| r.0 == o).map_or(WACHT, |r| kleur(r.2.unwrap_or(0)))),
                    tekst: Kaarttekst::Som(som, sinds),
                };
            }
            Arbeeld::Binnen => {
                let is_binnen = |o: Onderdeel| c.hoogste_set(o).is_some();
                let (binnen, wacht): (Vec<Onderdeel>, Vec<Onderdeel>) = alle_provincies.into_iter().partition(|o| is_binnen(*o));
                let (n, alle) = (binnen.len(), alle_provincies.len());
                let licht = self.stijl.kleuren.hoofd;
                uit.titel = match n {
                    0 => "Nog geen provincie binnen".into(),
                    n if n == alle => "Alle provincies binnen".into(),
                    n => format!("{n} van {alle} provincies binnen"),
                };
                uit.ring = (0..alle).map(|i| (i < n).then_some(licht)).collect();
                uit.poster = Some(Poster {
                    partij: None,
                    inhoud: Posterinhoud::Getal(n as u16, "binnen".into()),
                    bij: format!("van de {alle}"),
                    opzij: false,
                });
                // de kortste lijst: eerst wie er al is, later op wie we nog wachten
                let (kop, lijst) = if wacht.len() <= NAMEN { ("Nog wachten op", wacht) } else { ("Al binnen", binnen) };
                let namen: Vec<String> = lijst.into_iter().map(provincienaam).collect();
                uit.bord = Bord::Kaart {
                    land: land(&|o| if is_binnen(o) { licht } else { WACHT }),
                    tekst: Kaarttekst::Namen { kop: if namen.is_empty() { String::new() } else { kop.into() }, namen },
                };
            }
            Arbeeld::EersteKamerZaal | Arbeeld::EersteKamerStaven | Arbeeld::Kabinet => {
                let Ok(set) = self.eerste_kamer_set() else { return uit };
                let tekst = self.paneeltekst(ar);
                let alle = crate::doorrekening::EK_ZETELS;
                uit.zeker = zekerheid(set).into();
                uit.in_de_kamer = true;
                let staven: Vec<Staaf> = self.staven_van(set).into_iter().filter(|s| s.zetels > 0).collect();
                if let Some(balk) = tekst.balk {
                    uit.ring = tekst.regels.iter().flat_map(|r| std::iter::repeat_n(Some(partijkleur(&r.partij)), r.getal.into())).collect();
                    uit.titel = match balk.drempel.saturating_sub(balk.zetels) {
                        0 => "Kabinet heeft meerderheid".into(),
                        n => format!("Kabinet mist {n} {}", zetelwoord(n)),
                    };
                    // de balk toont alleen logo's; op het grote scherm staan de Zetels erbij
                    uit.poster = Some(Poster { partij: None, inhoud: Posterinhoud::Lijst(tekst.regels.clone()), bij: String::new(), opzij: false });
                    uit.bord = Bord::Balk { partijen: tekst.regels, zetels: balk.zetels, drempel: balk.drempel };
                } else {
                    uit.titel = grootste_titel(&staven, "Eerste Kamer");
                    uit.ring = ring(&staven);
                    uit.poster = self.grootste_poster(set, &staven);
                    uit.bord = if *ar == Arbeeld::EersteKamerStaven {
                        Bord::Staven { staven: staven.into_iter().take(STAVEN).collect(), rest: Vec::new() }
                    } else {
                        let mut wiggen: Vec<(Option<Partij>, u16)> =
                            staven.into_iter().filter(|s| s.zetels >= EIGEN_WIG).map(|s| (Some(s.partij), s.zetels)).collect();
                        // de kleine Partijen, en een Zetel die nog bij niemand hoort
                        let rest = alle.saturating_sub(wiggen.iter().map(|w| w.1).sum());
                        if rest > 0 {
                            wiggen.push((None, rest));
                        }
                        Bord::Wiggen(wiggen)
                    };
                }
                uit.ring.resize(alle.into(), None);
            }
        }
        uit
    }
}

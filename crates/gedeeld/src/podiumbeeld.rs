//! Het Podiumbeeld: wat een [`Arbeeld`] op een podiumcamera met de hele studio doet.
//!
//! De ledwand achter de tafel zegt waar het over gaat, de zijpanelen zijn een poster van wie er bovenaan staat, het
//! glas op het podium toont de cijfers, de streepjes op de vloer eromheen tellen de Zetels of de Provincies, en het
//! grote scherm vooraan heeft de hele lijst. De vormen komen uit de grafieken van het programma zelf
//! (`docs/vormgeving.md`).

use crate::Kleur;
use crate::Stand;
use crate::ar::{Arbeeld, Paneelbalk, Paneelregel, provincienaam};
use crate::cijfers::{Cijferset, OVERIG, Partij};
use crate::onderdeel::Onderdeel;
use crate::sjabloon::GRIJS;

/// Hoeveel staven er hooguit op het glas staan, en hoeveel regels op het grote scherm.
pub const STAVEN: usize = 14;
pub const REGELS: usize = 12;
/// Hoeveel Partijen er bij "Grootste partij" naast elkaar passen, en hoeveel ruiten bij het Kabinet.
pub const KOLOMMEN: usize = 4;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Podiumbeeld {
    /// Groot op de ledwand, met een regel eronder.
    pub titel: String,
    pub onder: String,
    /// Op het glas zelf: wat de getallen zijn, en hoe zeker ze zijn.
    pub kop: String,
    pub regel: String,
    pub poster: Option<Poster>,
    pub bord: Bord,
    /// De streepjes op de vloer, van links naar rechts. Zonder kleur is het streepje uit.
    pub ring: Vec<Option<Kleur>>,
    /// Na zoveel streepjes begint de Meerderheid.
    pub grens: Option<u16>,
    pub lijst: Vec<Lijstregel>,
}

/// Een zijpaneel in de kleur van een Partij, met een groot getal. Zonder Partij alleen het getal.
#[derive(Clone, Debug, PartialEq)]
pub struct Poster {
    pub partij: Option<Partij>,
    pub getal: String,
    pub onder: String,
}

/// Van wie een staaf of een regel is.
#[derive(Clone, Debug, PartialEq)]
pub enum Wie {
    Partij(Partij),
    Provincie { onderdeel: Onderdeel, kleur: Kleur },
}

impl Wie {
    pub fn kleur(&self) -> Kleur {
        match self {
            Wie::Partij(p) => partijkleur(p),
            Wie::Provincie { kleur, .. } => *kleur,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Staaf {
    pub wie: Wie,
    pub zetels: u16,
    pub verschil: Option<i32>,
}

/// Wat er op het glas staat.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Bord {
    #[default]
    Leeg,
    /// De zetelpeiling: hoe hoger de staaf, hoe meer Zetels.
    Staven(Vec<Staaf>),
    /// Winst omhoog en verlies omlaag vanaf de nullijn.
    Verschil(Vec<Staaf>),
    /// Alle Zetels van de Eerste Kamer in een halve cirkel, van links naar rechts.
    Boog { stoelen: Vec<Kleur>, partijen: Vec<Paneelregel> },
    /// De Partijen van het Kabinet als ruiten, met hun som en wat er nog ontbreekt.
    Ruiten { partijen: Vec<Paneelregel>, balk: Paneelbalk },
    /// Per Partij in welke Provincies zij de grootste is.
    Winnaars(Vec<(Partij, Vec<Onderdeel>)>),
    /// Welke Provincies binnen zijn.
    Binnen(Vec<(Onderdeel, bool)>),
}

/// Een regel op het grote scherm vooraan.
#[derive(Clone, Debug, PartialEq)]
pub struct Lijstregel {
    pub wie: Wie,
    /// Bij een Provincie: haar grootste Partij.
    pub partij: Option<Partij>,
    pub getal: String,
    /// Hoe lang de balk is, van 0 tot 1. Zonder balk staat alleen het getal er.
    pub balk: Option<f32>,
    pub verschil: Option<i32>,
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

/// De letters van een Provincie onder een smalle staaf.
pub fn afkorting(o: Onderdeel) -> &'static str {
    match o {
        Onderdeel::PV20 => "GR",
        Onderdeel::PV21 => "FR",
        Onderdeel::PV22 => "DR",
        Onderdeel::PV23 => "OV",
        Onderdeel::PV24 => "FL",
        Onderdeel::PV25 => "GE",
        Onderdeel::PV26 => "UT",
        Onderdeel::PV27 => "NH",
        Onderdeel::PV28 => "ZH",
        Onderdeel::PV29 => "ZE",
        Onderdeel::PV30 => "NB",
        Onderdeel::PV31 => "LI",
        _ => "",
    }
}

fn zetelwoord(n: u16) -> String {
    if n == 1 { "zetel" } else { "zetels" }.into()
}

impl Staaf {
    fn regel(&self, meeste: u16) -> Lijstregel {
        Lijstregel {
            wie: self.wie.clone(),
            partij: None,
            getal: self.zetels.to_string(),
            balk: Some(f32::from(self.zetels) / f32::from(meeste.max(1))),
            verschil: self.verschil,
        }
    }
}

fn lijst(staven: &[Staaf]) -> Vec<Lijstregel> {
    let meeste = staven.iter().map(|s| s.zetels).max().unwrap_or(1);
    staven.iter().take(REGELS).map(|s| s.regel(meeste)).collect()
}

/// De meeste Zetels eerst.
fn op_zetels(mut staven: Vec<Staaf>) -> Vec<Staaf> {
    staven.sort_by_key(|s| std::cmp::Reverse(s.zetels));
    staven
}

/// Wie won eerst en wie verloor laatst; wie gelijk bleef, hoort hier niet bij. Zijn het er te veel, dan
/// blijven de grootste verschillen over.
fn op_verschil(mut staven: Vec<Staaf>) -> Vec<Staaf> {
    staven.retain(|s| s.verschil.is_some_and(|v| v != 0));
    staven.sort_by_key(|s| std::cmp::Reverse((s.verschil.unwrap_or(0).unsigned_abs(), s.zetels)));
    staven.truncate(REGELS);
    staven.sort_by_key(|s| std::cmp::Reverse((s.verschil, s.zetels)));
    staven
}

fn ring(staven: &[Staaf]) -> Vec<Option<Kleur>> {
    staven.iter().flat_map(|s| std::iter::repeat_n(Some(s.wie.kleur()), s.zetels.into())).collect()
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
            .map(|(p, zetels)| {
                let verschil = verschil.as_ref().map(|v| v.iter().find(|r| r.partij == p.sleutel).map_or(0, |r| r.verschil));
                Staaf { wie: Wie::Partij(p), zetels, verschil }
            })
            .collect();
        // een Partij die alles verloor staat niet in de set, maar wel in het verlies
        for r in verschil.iter().flatten().filter(|r| !set.zetels.contains_key(&r.partij)) {
            if let Some(p) = c.partij(&r.partij) {
                staven.push(Staaf { wie: Wie::Partij(p.clone()), zetels: 0, verschil: Some(r.verschil) });
            }
        }
        op_zetels(staven)
    }

    /// Per Provincie die binnen is hoe één Partij het doet, in de kleur van de Kaart.
    fn staven_per_provincie(&self, ar: &Arbeeld, partij: &str) -> Vec<Staaf> {
        let c = &self.cijfers;
        let kleuren = ar.kaartbeeld().map(|k| k.kleuren(c, &self.stijl.kaart).provincies).unwrap_or_default();
        Onderdeel::PROVINCIES
            .into_iter()
            .filter_map(|o| {
                let set = c.hoogste_set(o)?;
                let verschil = c.winst_en_verlies(&set.id).map(|v| v.iter().find(|r| r.partij == partij).map_or(0, |r| r.verschil));
                let kleur = kleuren.get(&o).copied().unwrap_or(GRIJS);
                Some(Staaf { wie: Wie::Provincie { onderdeel: o, kleur }, zetels: set.zetels_van(partij) as u16, verschil })
            })
            .collect()
    }

    /// Wat dit AR-beeld met de studio doet, met de laatste cijfers.
    pub fn podiumbeeld(&self, ar: &Arbeeld) -> Podiumbeeld {
        let mut uit = Podiumbeeld::default();
        let c = &self.cijfers;
        let poster = |s: &Staaf, getal: String, onder: String| match &s.wie {
            Wie::Partij(p) => Some(Poster { partij: Some(p.clone()), getal, onder }),
            Wie::Provincie { .. } => None,
        };
        match ar {
            Arbeeld::Leeg => {}
            Arbeeld::Nederland => {
                (uit.titel, uit.onder) = ("Grootste partij".into(), "per provincie".into());
                let mut winnaars: Vec<(Partij, Vec<Onderdeel>)> = Vec::new();
                for (o, (partij, _)) in ar.kaartbeeld().map(|k| k.kleuren(c, &self.stijl.kaart).winnaars).unwrap_or_default() {
                    if let Some(w) = winnaars.iter_mut().find(|w| w.0.sleutel == partij || w.0.kort == partij) {
                        w.1.push(o);
                    } else if let Some(p) = c.partijen.iter().find(|p| p.sleutel == partij || p.kort == partij) {
                        winnaars.push((p.clone(), vec![o]));
                    }
                }
                winnaars.sort_by(|a, b| b.1.len().cmp(&a.1.len()).then_with(|| a.0.sleutel.cmp(&b.0.sleutel)));
                uit.ring = winnaars.iter().flat_map(|(p, l)| std::iter::repeat_n(Some(partijkleur(p)), l.len())).collect();
                uit.ring.resize(Onderdeel::PROVINCIES.len(), None);
                uit.poster = winnaars.first().map(|(p, l)| Poster {
                    partij: Some(p.clone()),
                    getal: l.len().to_string(),
                    onder: if l.len() == 1 { "provincie" } else { "provincies" }.into(),
                });
                uit.lijst = winnaars
                    .iter()
                    .flat_map(|(p, l)| l.iter().map(move |o| (p, *o)))
                    .map(|(p, onderdeel)| Lijstregel {
                        wie: Wie::Provincie { onderdeel, kleur: partijkleur(p) },
                        partij: Some(p.clone()),
                        getal: c.hoogste_set(onderdeel).map_or(0, |s| s.zetels_van(&p.sleutel)).to_string(),
                        balk: None,
                        verschil: None,
                    })
                    .collect();
                winnaars.truncate(KOLOMMEN);
                uit.bord = if winnaars.is_empty() { Bord::Leeg } else { Bord::Winnaars(winnaars) };
            }
            Arbeeld::Provincie { provincie } | Arbeeld::ProvincieVerschil { provincie } => {
                uit.titel = provincienaam(*provincie);
                let Some(set) = c.hoogste_set(*provincie) else { return uit };
                let alle = self.staven_van(set);
                uit.ring = ring(&alle);
                uit.regel = self.setregel(set);
                if matches!(ar, Arbeeld::Provincie { .. }) {
                    uit.kop = "Zetels in Provinciale Staten".into();
                    uit.poster = alle.first().and_then(|s| poster(s, s.zetels.to_string(), zetelwoord(s.zetels)));
                    let met_zetels: Vec<Staaf> = alle.into_iter().filter(|s| s.zetels > 0).collect();
                    uit.lijst = lijst(&met_zetels);
                    uit.bord = Bord::Staven(met_zetels.into_iter().take(STAVEN).collect());
                } else {
                    uit.kop = "Winst en verlies".into();
                    let anders = op_verschil(alle);
                    let eerste = anders.first().filter(|s| s.verschil > Some(0)).or(anders.last());
                    uit.poster = eerste.and_then(|s| {
                        let v = s.verschil.unwrap_or(0);
                        poster(s, met_teken(v), if v > 0 { "winst" } else { "verlies" }.into())
                    });
                    uit.lijst = lijst(&anders);
                    uit.bord = Bord::Verschil(anders);
                }
            }
            Arbeeld::Partijsterkte { partij } | Arbeeld::Partijverschil { partij } => {
                let Some(p) = c.partij(partij) else { return uit };
                let staven = self.staven_per_provincie(ar, partij);
                (uit.titel, uit.onder) = (p.kort.clone(), "per provincie".into());
                uit.ring = staven.iter().map(|s| Some(s.wie.kleur())).collect();
                uit.ring.resize(Onderdeel::PROVINCIES.len(), None);
                let (getal, onder);
                if matches!(ar, Arbeeld::Partijsterkte { .. }) {
                    uit.kop = "Zetels per provincie".into();
                    let som = staven.iter().map(|s| s.zetels).sum::<u16>();
                    (getal, onder) = (som.to_string(), zetelwoord(som));
                    let staven = op_zetels(staven);
                    uit.lijst = lijst(&staven);
                    uit.bord = Bord::Staven(staven);
                } else {
                    uit.kop = "Winst en verlies per provincie".into();
                    let som = staven.iter().filter_map(|s| s.verschil).sum::<i32>();
                    (getal, onder) = (met_teken(som), match som { 0 => "gelijk", 1.. => "winst", _ => "verlies" }.into());
                    let staven = op_verschil(staven);
                    uit.lijst = lijst(&staven);
                    uit.bord = Bord::Verschil(staven);
                }
                uit.poster = Some(Poster { partij: Some(p.clone()), getal, onder });
            }
            Arbeeld::Binnen => {
                let binnen: Vec<(Onderdeel, bool)> = Onderdeel::PROVINCIES.into_iter().map(|o| (o, c.hoogste_set(o).is_some())).collect();
                let n = binnen.iter().filter(|b| b.1).count();
                let licht = self.stijl.kleuren.hoofd;
                (uit.titel, uit.onder) = ("Provincies binnen".into(), format!("{n} van de {}", binnen.len()));
                uit.ring = (0..binnen.len()).map(|i| (i < n).then_some(licht)).collect();
                uit.poster = Some(Poster { partij: None, getal: n.to_string(), onder: format!("van de {}", binnen.len()) });
                uit.lijst = binnen
                    .iter()
                    .map(|&(onderdeel, er)| Lijstregel {
                        wie: Wie::Provincie { onderdeel, kleur: if er { licht } else { GRIJS } },
                        partij: None,
                        getal: if er { "binnen" } else { "wacht" }.into(),
                        balk: None,
                        verschil: None,
                    })
                    .collect();
                uit.bord = Bord::Binnen(binnen);
            }
            Arbeeld::EersteKamerZaal | Arbeeld::EersteKamerStaven | Arbeeld::Kabinet => {
                let Ok(set) = self.eerste_kamer_set() else { return uit };
                let tekst = self.paneeltekst(ar);
                let alle = crate::doorrekening::EK_ZETELS;
                (uit.titel, uit.onder) = (tekst.kop.clone(), self.setregel(set));
                uit.kop = "Zetels in de Eerste Kamer".into();
                uit.regel = self.setregel(set);
                uit.grens = Some(alle / 2 + 1);
                let staven: Vec<Staaf> = self.staven_van(set).into_iter().filter(|s| s.zetels > 0).collect();
                if let Some(balk) = tekst.balk {
                    uit.onder = "in de Eerste Kamer".into();
                    uit.ring = tekst.regels.iter().flat_map(|r| std::iter::repeat_n(Some(partijkleur(&r.partij)), r.getal.into())).collect();
                    uit.poster = Some(Poster { partij: None, getal: balk.zetels.to_string(), onder: format!("van de {}", balk.alle) });
                    let kabinet: Vec<Staaf> = staven.into_iter()
                        .filter(|s| matches!(&s.wie, Wie::Partij(p) if tekst.regels.iter().any(|r| r.partij.sleutel == p.sleutel))).collect();
                    uit.lijst = lijst(&kabinet);
                    uit.bord = Bord::Ruiten { partijen: tekst.regels, balk };
                } else {
                    uit.ring = ring(&staven);
                    uit.poster = staven.first().and_then(|s| poster(s, s.zetels.to_string(), zetelwoord(s.zetels)));
                    uit.lijst = lijst(&staven);
                    if *ar == Arbeeld::EersteKamerStaven {
                        uit.bord = Bord::Staven(staven.into_iter().take(STAVEN).collect());
                    } else {
                        // een onbesliste Zetel hoort nog bij niemand
                        let mut stoelen: Vec<Kleur> = uit.ring.iter().flatten().copied().collect();
                        stoelen.resize(alle.into(), GRIJS);
                        let partijen = self.boogregels(&staven, alle);
                        uit.bord = Bord::Boog { stoelen, partijen };
                    }
                }
                uit.ring.resize(alle.into(), None);
            }
        }
        uit
    }

    /// De Partijen naast de halve cirkel; wie er niet meer bij past, telt samen als "overig".
    fn boogregels(&self, staven: &[Staaf], alle: u16) -> Vec<Paneelregel> {
        let genoeg = if staven.len() > STAVEN { STAVEN - 1 } else { staven.len() };
        let mut regels: Vec<Paneelregel> = staven
            .iter()
            .take(genoeg)
            .filter_map(|s| match &s.wie {
                Wie::Partij(p) => Some(Paneelregel::zetels(p.clone(), s.zetels)),
                Wie::Provincie { .. } => None,
            })
            .collect();
        let rest = alle.saturating_sub(regels.iter().map(|r| r.getal).sum());
        if rest > 0 {
            regels.push(Paneelregel::overig(rest));
        }
        debug_assert!(regels.iter().filter(|r| r.partij.sleutel == OVERIG).count() <= 1);
        regels
    }
}

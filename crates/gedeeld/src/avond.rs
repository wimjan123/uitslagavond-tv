//! De cijfers en de keuze die bij een duiding horen blijven bij elkaar, ook na een Take.
use crate::{
    Graphic, Herkomst, Onderdeel, Stand, Weigering,
    cijfers::{Cijferset, OVERIG, Soort},
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use ts_rs::TS;

#[derive(Default, Serialize, Deserialize, TS, Clone, Debug, PartialEq, Eq)]
#[ts(export)]
#[serde(default)]
pub struct Broninfo {
    pub vastgesteld: bool,
    pub volledig: bool,
    pub onbeslist: bool,
    pub geteld_promille: Option<u16>,
    pub opkomst_promille: Option<u16>,
    pub gemeenten_binnen: Option<(u16, u16)>,
    pub marges: BTreeMap<String, u16>,
    /// Twintig geordende kwantielen (2,5%, 7,5%, ... 97,5%) in zetels.
    pub kwantielen: BTreeMap<String, Vec<u16>>,
    pub herkomst: Option<Onderdeel>,
    pub vergelijkbare_gemeenten: Vec<String>,
}

impl Broninfo {
    pub fn geldig(&self) -> bool {
        self.geteld_promille.is_none_or(|n| n <= 1000)
            && self.opkomst_promille.is_none_or(|n| n <= 1000)
            && self.gemeenten_binnen.is_none_or(|(a, b)| b > 0 && a <= b)
            && self.kwantielen.values().all(|v| v.len() == 20 && v.is_sorted())
            && self.herkomst.is_none_or(|p| p.is_provincie())
    }
}
impl Cijferset {
    pub fn verwacht(&self) -> bool {
        matches!(
            self.soort,
            Soort::Peiling | Soort::Exitpoll | Soort::Prognose | Soort::Doorrekening
        )
    }
    pub fn status(&self) -> &'static str {
        match self.soort {
            Soort::Doorrekening => "Prognose Eerste Kamer",
            Soort::Peiling => "Peiling",
            Soort::Exitpoll => "Exitpoll",
            Soort::Prognose => "Prognose",
            Soort::Tussenstand => "Tussenstand",
            Soort::VoorlopigeUitslag => "Voorlopige uitslag",
            Soort::Uitslag
                if self.info.as_ref().is_some_and(|i| i.vastgesteld)
                    && self.bron.as_ref().is_some_and(|b| !b.trim().is_empty()) =>
            {
                "Vastgesteld"
            }
            Soort::Uitslag => "Uitslag",
        }
    }
    pub fn bronregel(&self) -> String {
        let groep = if self.verwacht() {
            "Verwacht · "
        } else if self.status() == "Vastgesteld" {
            ""
        } else {
            "Geteld · "
        };
        let mut delen = vec![format!("{groep}{}", self.status())];
        if self.historisch
            && let Some(j) = self.jaar
        {
            delen.push(j.to_string())
        }
        if let Some(i) = &self.info {
            if i.onbeslist {
                delen.push("Koppositie onbeslist".into());
            }
            let pct = |n: u16| format!("{},{}%", n / 10, n % 10);
            if let Some(n) = i.geteld_promille {
                delen.push(format!("{} stemmen geteld", pct(n)))
            } else if let Some((a, b)) = i.gemeenten_binnen {
                delen.push(format!("{a} van {b} gemeenten binnen"))
            } else if let Some(n) = i.opkomst_promille {
                delen.push(format!("Opkomst {}", pct(n)))
            }
        }
        for tekst in [self.bron.as_deref(), self.tijd.as_deref()].into_iter().flatten() {
            if !tekst.trim().is_empty() {
                delen.push(tekst.chars().take(42).collect())
            }
        }
        delen.join(" · ")
    }
}

#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq, Eq, Default)]
#[ts(export)]
pub struct Onderzoek {
    pub van: String,
    pub naar: String,
    pub datum: String,
    pub bron: String,
    pub methode: String,
    pub eenheid: String,
    pub volledig: bool,
    pub stromen: Vec<(String, String, u32)>,
    #[serde(default)]
    pub assen: Option<(String, String)>,
    #[serde(default)]
    pub posities: BTreeMap<String, [i16; 2]>,
}

#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq, Eq)]
#[serde(tag = "beeld")]
#[ts(export)]
pub enum Analysekeuze {
    Stromen {
        partij: String,
    },
    Coalitiekaart {
        partijen: Vec<String>,
    },
    Sleutelpartij {
        set: String,
        partij: String,
        partijen: Vec<String>,
    },
    Blok {
        set: String,
        naam: String,
        partijen: Vec<String>,
    },
    Restzetel {
        set: String,
    },
    Marge {
        set: String,
        partij: String,
    },
    Vergelijk {
        set: String,
        tegen: String,
        partij: String,
    },
    Gemeenten {
        codes: Vec<String>,
    },
    Open,
    Oppervlak,
    Hoogte,
    Terugblik {
        nummer: u32,
    },
}

#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq, Eq, Default)]
#[ts(export)]
pub struct Analyseregel {
    pub naam: String,
    pub waarde: String,
    pub kleur: String,
    pub getal: i32,
    pub plaats: Option<[i16; 2]>,
}
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq, Eq, Default)]
#[ts(export)]
pub struct Analysebeeld {
    pub kop: String,
    pub regel: String,
    pub rijen: Vec<Analyseregel>,
    pub stippen: Vec<u16>,
    pub assen: Option<(String, String)>,
    pub referentie: Option<u16>,
    pub contour: bool,
    #[ts(type = "Array<string>")]
    pub stoelen: Vec<crate::Kleur>,
}

fn fout(s: &str) -> Weigering {
    Weigering::Analyse(s.to_string())
}
fn rij(naam: &str, waarde: String, getal: i32) -> Analyseregel {
    Analyseregel {
        naam: naam.to_string(),
        waarde,
        getal,
        ..Default::default()
    }
}

impl Onderzoek {
    pub fn controleer(&self) -> Result<(), Weigering> {
        if [
            &self.van,
            &self.naar,
            &self.datum,
            &self.bron,
            &self.methode,
            &self.eenheid,
        ]
        .iter()
        .any(|s| s.trim().is_empty() || s.chars().count() > 120)
            || self.van == self.naar
            || self.stromen.len() > 4096
            || self.posities.len() > 100
            || self.posities.values().flatten().any(|v| !(-100..=100).contains(v))
        {
            return Err(fout(
                "Controleer verkiezingen, datum, bron, eenheid, methode en coördinaten",
            ));
        }
        let mut gezien = BTreeSet::new();
        for (a, b, _) in &self.stromen {
            if a.is_empty() || b.is_empty() || a == b || !gezien.insert((a, b)) {
                return Err(fout(
                    "Elke stroom heeft twee verschillende groepen en komt één keer voor",
                ));
            }
        }
        Ok(())
    }

    fn netto(&self, partij: &str) -> BTreeMap<&str, i64> {
        let mut saldo = BTreeMap::new();
        for (van, naar, aantal) in &self.stromen {
            if naar == partij {
                *saldo.entry(van.as_str()).or_default() += i64::from(*aantal);
            }
            if van == partij {
                *saldo.entry(naar.as_str()).or_default() -= i64::from(*aantal);
            }
        }
        saldo
    }
}

// Sorteer aflopend. De deelnemer die een combinatie over de drempel tilt is de
// kleinste. Zonder die deelnemer is er dus ook na weglaten van elke grotere geen meerderheid.
// Per som tellen we alle combinaties en die met de gevraagde Partij.
pub fn minimaal(mut zetels: Vec<(&str, u16)>, drempel: u16, partij: &str) -> Option<(u64, u64)> {
    zetels.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    let grens = drempel as usize;
    if grens == 0 {
        return None;
    }
    let mut dp = vec![(0u64, 0u64); grens];
    dp[0].0 = 1;
    let (mut totaal, mut nodig) = (0u64, 0u64);
    for (p, n) in zetels {
        if n == 0 {
            continue;
        }
        for i in (0..grens).rev() {
            let (a, b) = dp[i];
            let met = if p == partij { a } else { b };
            let j = i + n as usize;
            if j >= grens {
                totaal = totaal.checked_add(a)?;
                nodig = nodig.checked_add(met)?;
            } else {
                dp[j].0 = dp[j].0.checked_add(a)?;
                dp[j].1 = dp[j].1.checked_add(met)?;
            }
        }
    }
    Some((nodig, totaal))
}

fn restzetel(set: &Cijferset, aantal: u16, naam: impl Fn(&str) -> String) -> Result<Analysebeeld, Weigering> {
    let onvoldoende = || fout("Gebruik een volledige Tweede Kamertelling met stemmen per lijst en bron");
    let stemmen = set.stemmen.as_ref().ok_or_else(onvoldoende)?;
    let totaal: u128 = stemmen.values().map(|n| u128::from(*n)).sum();
    if set.onderdeel != Onderdeel::TweedeKamer
        || aantal != 150
        || !set.info.as_ref().is_some_and(|i| i.volledig)
        || set.verwacht()
        || set.bron.as_ref().is_none_or(|s| s.trim().is_empty())
        || stemmen.contains_key(OVERIG)
        || totaal == 0
        || aantal == 0
    {
        return Err(onvoldoende());
    }
    let mut partijen: Vec<_> = stemmen
        .iter()
        .filter_map(|(p, n)| {
            let n = u128::from(*n);
            let volle = n * u128::from(aantal) / totaal;
            (volle > 0).then_some((p, n, volle))
        })
        .collect();
    let mut over = u128::from(aantal) - partijen.iter().map(|p| p.2).sum::<u128>();
    let mut uit = Analysebeeld {
        kop: "Kiesdeler en laatste restzetel".into(),
        regel: format!(
            "Kiesdeler {} · {}",
            format!("{:.2}", totaal as f64 / f64::from(aantal)).replace('.', ","),
            set.bronregel()
        ),
        ..Default::default()
    };
    if over == 0 {
        uit.kop = "Alle zetels direct verdeeld".into();
    }
    if partijen.is_empty() {
        return Err(onvoldoende());
    }
    while over > 0 {
        partijen.sort_by(|a, b| (b.1 * (a.2 + 1)).cmp(&(a.1 * (b.2 + 1))));
        let (_, n, z) = partijen[0];
        let gelijk = partijen
            .iter()
            .take_while(|(_, s, k)| s * (z + 1) == n * (k + 1))
            .count();
        if gelijk as u128 >= over {
            uit.kop = if gelijk as u128 > over {
                "Restzetel onbeslist".into()
            } else if gelijk > 1 {
                "Laatste restzetels".into()
            } else {
                format!("Laatste restzetel voor {}", naam(partijen[0].0))
            };
            for (p, s, k) in partijen.iter().take(5) {
                uit.rijen.push(rij(
                    &naam(p),
                    format!("{:.2} stemmen per zetel", *s as f64 / (k + 1) as f64).replace('.', ","),
                    0,
                ));
            }
            if gelijk as u128 > over {
                return Ok(uit);
            }
        }
        for p in &mut partijen[..gelijk] {
            p.2 += 1;
            over -= 1;
        }
    }
    if partijen.iter().any(|(p, _, z)| *z != u128::from(set.zetels_van(p))) || set.totaal() != u32::from(aantal) {
        return Err(fout("Berekende verdeling wijkt af van de aangeleverde zetels"));
    }
    Ok(uit)
}

#[derive(Default, Serialize, Deserialize, TS, Clone, Debug, PartialEq, Eq)]
#[ts(export)]
pub struct Geluid {
    pub uitgang: Option<crate::Rol>,
    pub poort: u16,
    pub vertraging_ms: u16,
    pub stappen: bool,
    pub zetels: bool,
    pub meerderheid: bool,
    pub paneel: bool,
}
#[derive(Default, Serialize, Deserialize, TS, Clone, Debug, PartialEq, Eq)]
#[ts(export)]
#[serde(default)]
pub struct Avond {
    pub klaar: Option<Compact>,
    pub ether: Option<Compact>,
    pub onderzoek: Option<Onderzoek>,
    pub geluid: Geluid,
    pub geluidsstoring: bool,
    pub aanwijzing: String,
    pub momenten: Vec<Terugblik>,
    pub wand: Option<u32>,
    #[ts(type = "number | null")]
    pub speelt_sinds: Option<u64>,
    pub wandkaart: Option<(bool, Analysebeeld)>,
    #[ts(type = "number")]
    pub kaart_sinds: u64,
    pub gemeente: Option<Analyseregel>,
    pub wijzer: Option<[u16; 2]>,
    #[ts(type = "number")]
    pub gewezen: u64,
    #[ts(type = "number | null")]
    pub bijgewerkt: Option<u64>,
    #[ts(type = "number | null")]
    pub correctie: Option<u64>,
}
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq, Eq)]
#[ts(export)]
pub struct Compact {
    pub standpunt: String,
    pub ar: crate::ar::Arbeeld,
    pub inhoud: crate::ar::Paneeltekst,
    pub kleuren: BTreeMap<Onderdeel, String>,
}

#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq, Eq)]
#[ts(export)]
pub struct Terugblik {
    pub nummer: u32,
    #[ts(type = "number")]
    pub tijd_ms: u64,
    pub wand: bool,
    #[serde(default)]
    pub set: String,
    #[serde(default)]
    #[ts(type = "number")]
    pub versie: u64,
    /// De hele vrijgegeven verdeling, ook als het beeld de kleine partijen groepeert.
    #[serde(default)]
    pub zetels: BTreeMap<String, u16>,
    pub inhoud: Analysebeeld,
}

impl Stand {
    pub(crate) fn wand_naar_voorbeeld(
        &mut self,
        standpunt: &str,
        partij: Option<&str>,
        balk: bool,
        sinds: u64,
        h: &Herkomst,
    ) -> Result<(), Weigering> {
        use crate::ar::Arbeeld;
        self.alleen_provinciale_staten()?;
        if self.videowand.sinds != sinds || self.avond.wand.is_some() {
            return Err(fout("De wand is gewijzigd. Kies het actuele onderwerp opnieuw"));
        }
        let provincie = self.wand_provincie();
        let g = self.videowand.zetelbalk.as_ref();
        if balk {
            let g = g.ok_or_else(|| fout("Geen zetelbalk op de wand"))?.clone();
            self.controleer_doorrekening_graphic(&g)?;
            self.wis_klaar();
            self.zet_klaar(g, None, h);
            return Ok(());
        }
        let ar = if let Some(partij) = partij {
            if !self.wand_keuze().iter().any(|k| k == partij) {
                return Err(fout("Kies een geselecteerde partij op de wand"));
            }
            Arbeeld::Partijsterkte { partij: partij.into() }
        } else {
            Arbeeld::Provincie {
                provincie: provincie.ok_or_else(|| fout("Kies een provincie op de wand"))?,
            }
        };
        let mut bron = self.cijfers.clone();
        let inhoud = if let Arbeeld::Provincie { provincie } = ar {
            let z = g
                .and_then(Graphic::zetelstand)
                .filter(|z| z.set.onderdeel == provincie)
                .ok_or_else(|| fout("Wacht op de uitslag van de provincie"))?;
            bron = z.als_cijfers();
            let bevroren = Stand {
                cijfers: bron.clone(),
                ..Stand::default()
            };
            bevroren.paneeltekst(&ar)
        } else {
            let mut inhoud = self.paneeltekst(&ar);
            let regels: BTreeSet<_> = Onderdeel::PROVINCIES
                .into_iter()
                .filter_map(|p| bron.hoogste_set(p))
                .map(|s| s.bronregel())
                .collect();
            inhoud.onder = if regels.len() == 1 {
                regels.into_iter().next().unwrap()
            } else {
                "Provincies · verschillende bronnen of tijden".into()
            };
            inhoud
        };
        let kleuren = ar
            .kaartbeeld()
            .unwrap_or_default()
            .kleuren(&bron, &self.stijl.kaart)
            .provincies
            .into_iter()
            .map(|(p, k)| (p, k.into()))
            .collect();
        self.zet_ar_klaar(ar.clone(), Some(standpunt))?;
        self.avond.klaar = Some(Compact {
            standpunt: standpunt.into(),
            ar,
            inhoud,
            kleuren,
        });
        Ok(())
    }

    pub(crate) fn leg_vast(&mut self, h: &Herkomst, wand: bool, correctie: bool) {
        let g = if wand {
            self.videowand.zetelbalk.as_ref()
        } else {
            self.ether.as_ref().map(|e| &e.graphic)
        };
        let Some(z) = g.and_then(Graphic::zetelstand) else {
            return;
        };
        if z.set.totaal() == 0 {
            return;
        }
        let mut rijen = Vec::new();
        for (p, n) in &z.set.zetels {
            if *n == 0 {
                continue;
            }
            let partij = z.partijen.iter().find(|q| q.sleutel == *p);
            let mut r = rij(partij.map_or(p, |q| &q.kort), n.to_string(), i32::from(*n));
            if let Some(q) = partij {
                r.kleur = q.kleur.clone();
            }
            rijen.push(r)
        }
        rijen.sort_by_key(|r| std::cmp::Reverse(r.getal));
        if rijen.len() > 7 {
            let som = rijen.drain(6..).map(|r| r.getal).sum::<i32>();
            rijen.push(rij("Overig", som.to_string(), som))
        }
        let tijd = (h.tijd_ms / 60000) % 1440;
        let kop = format!(
            "Terugblik · {:02}.{:02} UTC · {}{}",
            tijd / 60,
            tijd % 60,
            if correctie { "Correctie · " } else { "" },
            z.set.label
        );
        let inhoud = Analysebeeld {
            kop,
            regel: z.set.bronregel(),
            rijen,
            ..Default::default()
        };
        let Ok(nummer) = u32::try_from(h.volgnummer) else {
            return;
        };
        let m = &mut self.avond.momenten;
        if !correctie
            && m.iter().rev().find(|r| r.wand == wand).is_some_and(|r| {
                r.set == z.set.id
                    && r.versie == z.set.versie
                    && r.zetels == z.set.zetels
                    && r.inhoud.regel == inhoud.regel
            })
        {
            return;
        }
        let nummer = m.last().map_or(nummer, |r| nummer.max(r.nummer.saturating_add(1)));
        if m.len() >= 64 {
            let index = usize::from(self.avond.wand == Some(m[0].nummer));
            m.remove(index);
        }
        m.push(Terugblik {
            nummer,
            tijd_ms: h.tijd_ms,
            set: z.set.id.clone(),
            versie: z.set.versie,
            zetels: z.set.zetels.clone(),
            wand,
            inhoud,
        });
    }

    pub fn analyse(&self, k: &Analysekeuze) -> Result<Analysebeeld, Weigering> {
        use Analysekeuze::*;
        let set_van = |id: &str| self.cijfers.set(id).ok_or_else(|| fout("Kies een bestaande set"));
        let naam = |p: &str| self.cijfers.partij(p).map_or_else(|| p.to_string(), |q| q.kort.clone());
        let onderzoek = || {
            self.avond
                .onderzoek
                .as_ref()
                .ok_or_else(|| fout("Laad eerst kiezersonderzoek"))
        };
        let mut uit = Analysebeeld::default();
        match k {
            Terugblik { nummer } => {
                return self
                    .avond
                    .momenten
                    .iter()
                    .find(|m| m.nummer == *nummer)
                    .map(|m| m.inhoud.clone())
                    .ok_or_else(|| fout("Dit moment is niet meer beschikbaar"));
            }
            Restzetel { set } => {
                return restzetel(set_van(set)?, self.cijfers.zetelaantal(Onderdeel::TweedeKamer), naam);
            }
            Marge { set, partij } => {
                let s = set_van(set)?;
                let ontbreekt = || fout("De bron geeft geen verdeling of marge voor deze partij");
                let info = s.info.as_ref().ok_or_else(ontbreekt)?;
                if !s.zetels.contains_key(partij)
                    || !s.verwacht()
                    || s.bron.as_ref().is_none_or(|b| b.trim().is_empty())
                {
                    return Err(ontbreekt());
                }
                uit.kop = format!("{} · {} zetels", naam(partij), s.zetels_van(partij));
                uit.regel = s.bronregel();
                let zetels = self.cijfers.zetelaantal(s.onderdeel);
                if let Some(q) = info.kwantielen.get(partij) {
                    if q.len() != 20 || !q.is_sorted() || q[19] > zetels {
                        return Err(fout("Controleer de twintig waarden op de zetelschaal"));
                    }
                    uit.stippen = q.clone();
                    uit.regel.push_str(" · Elke stip staat voor 5% van de schattingen");
                } else if let Some(m) = info.marges.get(partij).filter(|m| **m <= zetels) {
                    uit.kop.push_str(&format!(" · marge ±{m}"));
                } else {
                    return Err(ontbreekt());
                }
            }
            Vergelijk { set, tegen, partij } => {
                let (s, v) = (set_van(set)?, set_van(tegen)?);
                let p = self.cijfers.partij(partij).ok_or_else(|| fout("Kies een partij"))?;
                if !s.zetels.contains_key(partij)
                    || set == tegen
                    || s.onderdeel != v.onderdeel
                    || !(v.historisch || v.verwacht())
                {
                    return Err(fout(
                        "Kies een eerdere verkiezing of verwachting van hetzelfde onderdeel",
                    ));
                }
                if v.historisch && v.jaar.is_none() {
                    return Err(fout("De vergelijkingsset heeft geen jaartal"));
                }
                let toen = v.zetels_van(partij)
                    + p.voorgangers_in(s.onderdeel)
                        .iter()
                        .map(|q| v.zetels_van(q))
                        .sum::<u32>();
                let nu = s.zetels_van(partij);
                uit.kop = format!("{} · {nu} zetels", naam(partij));
                uit.regel = format!(
                    "{} · streep bij {toen} ({})",
                    s.bronregel(),
                    v.jaar
                        .filter(|_| v.historisch)
                        .map_or_else(|| v.label.clone(), |j| j.to_string())
                );
                uit.contour = v.historisch;
                if v.historisch {
                    uit.regel = uit.regel.replace("streep bij", "contour bij");
                    let namen = p
                        .voorgangers_in(s.onderdeel)
                        .iter()
                        .map(|p| naam(p))
                        .collect::<Vec<_>>();
                    if !namen.is_empty() {
                        uit.regel.push_str(&format!(" · inclusief {}", namen.join(", ")))
                    }
                }
                uit.referentie = Some(toen.try_into().map_err(|_| fout("Vergelijkingsset klopt niet"))?);
                let mut r = rij(&naam(partij), nu.to_string(), nu as i32);
                r.kleur = p.kleur.clone();
                uit.rijen.push(r);
            }
            Stromen { partij } => {
                let o = onderzoek()?;
                let netto = o.netto(partij);
                if netto.is_empty() {
                    return Err(fout("Geen kiezersstromen voor deze partij"));
                }
                uit.kop = format!("{} · {} naar {}", naam(partij), o.van, o.naar);
                uit.regel = format!("Schatting · {} · {} · {}", o.bron, o.datum, o.eenheid);
                if o.volledig {
                    uit.regel
                        .push_str(&format!(" · saldo {:+}", netto.values().sum::<i64>()))
                }
                for teken in [1, -1] {
                    let mut groep: Vec<_> = netto.iter().filter(|(_, n)| n.signum() == teken).collect();
                    groep.sort_by_key(|(_, n)| std::cmp::Reverse(n.unsigned_abs()));
                    let rest = groep.iter().skip(3).map(|(_, n)| **n).sum::<i64>();
                    for (p, n) in groep
                        .into_iter()
                        .take(3)
                        .map(|(p, n)| (*p, *n))
                        .chain((rest != 0).then_some(("Overig", rest)))
                    {
                        let richting = if n > 0 { "Van" } else { "Naar" };
                        uit.rijen.push(rij(
                            &format!("{richting} {}", naam(p)),
                            format!("{n:+}"),
                            i32::try_from(n).map_err(|_| fout("Stroom te groot"))?,
                        ));
                    }
                }
                if uit.rijen.is_empty() {
                    uit.kop.push_str(" · geen nettoverschil")
                }
            }
            Coalitiekaart { partijen } => {
                let o = onderzoek()?;
                if o.assen
                    .as_ref()
                    .is_none_or(|(x, y)| x.trim().is_empty() || y.trim().is_empty())
                    || partijen.len() < 2
                    || partijen.len() > 12
                    || partijen.iter().collect::<BTreeSet<_>>().len() != partijen.len()
                {
                    return Err(fout("Kies twee tot twaalf partijen met bekende posities en assen"));
                }
                uit.kop = "Gekozen partijen".into();
                uit.regel = format!("{} · {} · {}", o.bron, o.datum, o.methode);
                uit.assen = o.assen.clone();
                for p in partijen {
                    let mut r = rij(&naam(p), String::new(), 0);
                    r.plaats = Some(*o.posities.get(p).ok_or_else(|| fout("Positie ontbreekt"))?);
                    r.kleur = self.cijfers.partij(p).map_or(String::new(), |q| q.kleur.clone());
                    uit.rijen.push(r);
                }
            }
            Sleutelpartij {
                set,
                partij: _,
                partijen,
            }
            | Blok { set, naam: _, partijen } => {
                let s = set_van(set)?;
                if s.onderdeel.is_provincie()
                    || (s.onderdeel == Onderdeel::TweedeKamer)
                        != (self.uitzendmodus == crate::Uitzendmodus::TweedeKamer)
                    || s.totaal() != self.zaalprofiel.stoelaantal as u32
                    || s.historisch
                    || partijen.is_empty()
                    || partijen.iter().collect::<BTreeSet<_>>().len() != partijen.len()
                    || partijen.iter().any(|p| p == OVERIG || s.zetels_van(p) == 0)
                {
                    return Err(fout(
                        "Kies verschillende partijen met zetels uit de actuele Kamerverdeling",
                    ));
                }
                let d = self.zaalprofiel.meerderheid as u16;
                let keuze: Vec<_> = partijen.iter().map(|p| (p.as_str(), s.zetels_van(p) as u16)).collect();
                uit.regel = format!(
                    "{} · {}",
                    s.bronregel(),
                    partijen.iter().map(|p| naam(p)).collect::<Vec<_>>().join(", ")
                );
                if let Sleutelpartij { partij, .. } = k {
                    if !partijen.contains(partij) {
                        return Err(fout("Neem de uitgelichte partij op in de selectie"));
                    }
                    let (met, alle) = minimaal(keuze, d, partij).ok_or_else(|| fout("Verklein de selectie"))?;
                    uit.kop = if alle == 0 {
                        format!("Geen meerderheid van {d}")
                    } else {
                        format!("{} in {met} van {alle} minimale meerderheden", naam(partij))
                    };
                    let volgorde = self.uitslagvolgorde.bepaal(&self.cijfers);
                    if let Some(z) = crate::uitslagindeling::Zetelstand::van(&volgorde, &self.cijfers, set) {
                        uit.stoelen = z.stoelkleuren_van_in(partij, &self.zaalprofiel);
                    }
                } else if let Blok { naam, .. } = k {
                    if naam.trim().is_empty() {
                        return Err(fout("Geef het blok een naam"));
                    }
                    let som = keuze.iter().map(|p| p.1).sum::<u16>();
                    uit.kop = format!("{naam} · {som} zetels · meerderheid bij {d}");
                }
            }
            Gemeenten { codes } => {
                self.alleen_provinciale_staten()?;
                if !(1..=2).contains(&codes.len()) || codes.first() == codes.get(1) {
                    return Err(fout("Kies één of twee gemeenten"));
                }
                uit.kop = "Uitslag per gemeente".into();
                uit.regel = "Aandeel van de grootste partij · verschil in procentpunten".into();
                for code in codes {
                    uit.rijen.push(self.gemeenteregel(code)?)
                }
            }
            Open => {
                self.alleen_provinciale_staten()?;
                uit.kop = "Nog geen zetelverdeling".into();
                for p in &crate::kaart::indeling().provincies {
                    if self.cijfers.hoogste_set(p.code).is_none() {
                        uit.rijen.push(rij(&p.naam, "Nog open".into(), 0));
                    }
                }
                uit.regel = format!("{} provincies zonder cijfers", uit.rijen.len());
                uit.rijen.truncate(5);
            }
            Oppervlak | Hoogte => {
                self.alleen_provinciale_staten()?;
                let mut bron = None;
                for o in Onderdeel::PROVINCIES {
                    let s = self
                        .cijfers
                        .hoogste_set(o)
                        .ok_or_else(|| fout("Wacht op de twaalf provincies"))?;
                    let kenmerk = (s.jaar, s.soort, &s.bron);
                    let n = s
                        .stemmen
                        .as_ref()
                        .and_then(|v| v.values().try_fold(0u64, |a, n| a.checked_add(*n)))
                        .unwrap_or(0);
                    if n == 0
                        || n > i32::MAX as u64
                        || s.verwacht()
                        || s.bron.as_ref().is_none_or(|b| b.trim().is_empty())
                        || !s.info.as_ref().is_some_and(|i| i.volledig)
                        || bron.is_some_and(|b| b != kenmerk)
                    {
                        return Err(fout(
                            "Gebruik twaalf volledige, vergelijkbare stemtotalen met dezelfde bron",
                        ));
                    }
                    bron = Some(kenmerk);
                    let naam = &crate::kaart::indeling()
                        .provincies
                        .iter()
                        .find(|p| p.code == o)
                        .unwrap()
                        .naam;
                    let km2 = crate::kaart::oppervlakte_km2(o);
                    let waarde = if matches!(k, Hoogte) {
                        (n as f64 / km2).round() as i32
                    } else {
                        n as i32
                    };
                    uit.rijen.push(rij(naam, waarde.to_string(), waarde));
                    uit.regel = format!(
                        "{} · {} · 12 provincies",
                        s.status(),
                        s.bron.as_deref().unwrap_or_default()
                    );
                }
                uit.kop = if matches!(k, Hoogte) {
                    "Hoogte naar stemmen per km²"
                } else {
                    "Oppervlak naar stemmen"
                }
                .into();
            }
        }
        Ok(uit)
    }
    pub fn gemeenteregel(&self, code: &str) -> Result<Analyseregel, Weigering> {
        let (o, naam) = crate::kaart::gemeente(code).ok_or_else(|| fout("Onbekende gemeentecode"))?;
        let ontbreekt = || fout("Geen stemmen voor deze gemeente");
        let s = self.cijfers.hoogste_set(o).ok_or_else(ontbreekt)?;
        let stemmen = s.gemeenten.get(code).ok_or_else(ontbreekt)?;
        let totaal = |m: &BTreeMap<String, u64>| m.values().map(|n| *n as f64).sum::<f64>();
        let (p, n) = stemmen.iter().max_by_key(|(_, n)| **n).ok_or_else(ontbreekt)?;
        if *n == 0 {
            return Err(ontbreekt());
        }
        if s.info.as_ref().is_some_and(|i| i.onbeslist)
            || stemmen.values().filter(|v| *v == n).count() > 1
            || p == OVERIG
        {
            return Ok(rij(
                &format!("{naam} · {}", s.bronregel()),
                "Geen unieke koploper".into(),
                0,
            ));
        }
        let fractie = self.cijfers.partij(p).ok_or_else(ontbreekt)?;
        let aandeel = 100.0 * *n as f64 / totaal(stemmen);
        let mut getal = format!("{} · {aandeel:.1}%", fractie.kort);
        if s.info
            .as_ref()
            .is_some_and(|i| i.vergelijkbare_gemeenten.iter().any(|c| c == code))
            && let Some(v) = self
                .cijfers
                .vergelijkingsset_voor(&s.id)
                .and_then(|set| set.gemeenten.get(code))
            && totaal(v) > 0.0
        {
            let toen = fractie
                .voorgangers_in(o)
                .iter()
                .chain([p])
                .filter_map(|p| v.get(p))
                .map(|n| *n as f64)
                .sum::<f64>();
            getal.push_str(&format!(" · {:+.1} pp", aandeel - 100.0 * toen / totaal(v)))
        }
        Ok(rij(&format!("{naam} · {}", s.bronregel()), getal.replace('.', ","), 0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Opdracht,
        cijfers::{Invoer, Partij},
    };

    fn doe(s: &mut Stand, o: Opdracht, n: u64) {
        s.voer_uit(
            &o,
            &Herkomst {
                door: "Regie",
                volgnummer: n,
                tijd_ms: 1000 * n,
            },
        )
        .unwrap();
    }
    fn oefening() -> Stand {
        let mut s = Stand::default();
        for (p, n, k) in [("a", "A", "#cc2222"), ("b", "B", "#0033ff"), ("c", "C", "#22cf22")] {
            s.cijfers.partijen.push(Partij {
                sleutel: p.into(),
                kort: n.into(),
                naam: n.into(),
                kleur: k.into(),
                ..Default::default()
            });
        }
        s.cijfers.sets.push(Cijferset {
            id: "nu".into(),
            label: "Tussenstand".into(),
            soort: Soort::Tussenstand,
            zetels: [("a".into(), 60), ("b".into(), 50), ("c".into(), 40)].into(),
            ..Default::default()
        });
        s
    }
    #[test]
    fn minimaal_telt_een_partij_per_combinatie() {
        for p in ["a", "b", "c"] {
            assert_eq!(minimaal(vec![("a", 60), ("b", 50), ("c", 40)], 76, p), Some((2, 3)))
        }
        assert_eq!(minimaal(vec![("a", 76), ("b", 50), ("c", 24)], 76, "a"), Some((1, 1)));
        assert_eq!(minimaal(vec![("b", 37)], 38, "b"), Some((0, 0)));
        assert_eq!(minimaal(vec![("b", 38)], 38, "b"), Some((1, 1)));
        for grens in 1..=15 {
            let v = vec![("a", 4), ("b", 3), ("c", 4), ("d", 2), ("e", 2)];
            let (mut met, mut alle) = (0, 0);
            for mask in 1..32 {
                let keuze: Vec<_> = v
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| mask & (1 << i) != 0)
                    .map(|(_, x)| x.1)
                    .collect();
                let som = keuze.iter().sum::<u16>();
                if som >= grens && keuze.iter().all(|n| som - n < grens) {
                    alle += 1;
                    met += u64::from(mask & 1 != 0)
                }
            }
            assert_eq!(minimaal(v, grens, "a"), Some((met, alle)));
        }
    }

    #[test]
    fn stromen_netto_en_geen_saldo_bij_een_deelonderzoek() {
        let mut s = oefening();
        let k = Analysekeuze::Stromen { partij: "b".into() };
        assert!(s.analyse(&k).is_err());
        let o = Onderzoek {
            van: "2023".into(),
            naar: "2025".into(),
            bron: "Oefening".into(),
            methode: "Panel".into(),
            datum: "2025".into(),
            eenheid: "kiezers".into(),
            stromen: vec![("a".into(), "b".into(), 100), ("b".into(), "a".into(), 70)],
            ..Default::default()
        };
        doe(&mut s, Opdracht::LeesOnderzoek { onderzoek: Box::new(o) }, 1);
        let b = s.analyse(&k).unwrap();
        assert_eq!(b.rijen[0].getal, 30);
        assert!(b.regel.contains("Schatting") && !b.regel.contains("saldo"));
    }

    #[test]
    fn marge_blijft_een_marge_en_een_onmogelijke_verdeling_komt_niet_in_beeld() {
        let mut s = oefening();
        let k = Analysekeuze::Marge {
            set: "nu".into(),
            partij: "a".into(),
        };
        let set = &mut s.cijfers.sets[0];
        set.soort = Soort::Exitpoll;
        set.bron = Some("Proef".into());
        set.info = Some(Broninfo {
            marges: [("a".into(), 3)].into(),
            ..Default::default()
        });
        let b = s.analyse(&k).unwrap();
        assert!(b.stippen.is_empty() && b.kop.ends_with("±3"));
        s.cijfers.sets[0]
            .info
            .as_mut()
            .unwrap()
            .kwantielen
            .insert("a".into(), vec![151; 20]);
        assert!(s.analyse(&k).is_err());
    }

    #[test]
    fn bron_nul_vaststelling_en_vergrendeling() {
        let mut s = Cijferset {
            soort: Soort::Uitslag,
            vergrendeld: true,
            bron: Some("Bron".into()),
            ..Default::default()
        };
        assert_ne!(s.status(), "Vastgesteld");
        s.info = Some(Broninfo {
            vastgesteld: true,
            geteld_promille: Some(0),
            ..Default::default()
        });
        assert_eq!(s.bronregel(), "Vastgesteld · 0,0% stemmen geteld · Bron");
        s.soort = Soort::Doorrekening;
        assert!(s.bronregel().starts_with("Verwacht · Prognose Eerste Kamer"));
        assert!(
            !Broninfo {
                geteld_promille: Some(1001),
                ..Default::default()
            }
            .geldig()
        );
        assert!(
            !Broninfo {
                kwantielen: [("a".into(), vec![1, 2])].into(),
                ..Default::default()
            }
            .geldig()
        );
    }

    #[test]
    fn kiesdeler_alleen_met_volledige_telling_en_zonder_afronding() {
        let mut s = Cijferset {
            soort: Soort::Uitslag,
            bron: Some("Telling".into()),
            stemmen: Some([("a".into(), 603), ("b".into(), 397)].into()),
            zetels: [("a".into(), 90), ("b".into(), 60)].into(),
            ..Default::default()
        };
        assert!(restzetel(&s, 150, str::to_string).is_err());
        s.info = Some(Broninfo {
            volledig: true,
            ..Default::default()
        });
        s.zetels = [("a".into(), 91), ("b".into(), 59)].into();
        assert_eq!(
            restzetel(&s, 150, str::to_string).unwrap().kop,
            "Laatste restzetel voor a"
        );
        s.stemmen = Some([("a".into(), 76), ("b".into(), 75)].into());
        assert_eq!(restzetel(&s, 150, str::to_string).unwrap().kop, "Restzetel onbeslist");
        s.stemmen = Some([("a".into(), 1200), ("b".into(), 298), ("c".into(), 2)].into());
        s.zetels = [("a".into(), 120), ("b".into(), 30)].into();
        assert_eq!(
            restzetel(&s, 150, str::to_string).unwrap().kop,
            "Laatste restzetel voor b"
        );
    }

    #[test]
    fn broninfo_van_het_invoerbestand_reist_mee() {
        let mut s = Stand::default();
        let invoer = Invoer::uit_json(
            r##"{"partijen":[{"sleutel":"a","naam":"A","kort":"A","kleur":"#123456"}],"sets":[{"id":"test","label":"Test","soort":"tussenstand","zetels":{"a":1},"info":{"gemeenten_binnen":[0,12]}}]}"##,
        );
        doe(
            &mut s,
            Opdracht::LeesInvoer {
                bestand: "test".into(),
                ontvangen: "nu".into(),
                invoer,
            },
            1,
        );
        assert!(
            s.cijfers
                .set("test")
                .unwrap()
                .bronregel()
                .contains("0 van 12 gemeenten binnen")
        );
    }

    #[test]
    fn terugblik_is_begrensd_en_houdt_de_vrijgegeven_versie() {
        let mut s = oefening();
        let graphic: Graphic = serde_json::from_value(serde_json::json!({"sjabloon":"Zetelbalk","set":"nu"})).unwrap();
        doe(
            &mut s,
            Opdracht::ZetKlaar {
                graphic,
                standpunt: None,
            },
            1,
        );
        assert!(s.avond.momenten.is_empty());
        doe(&mut s, Opdracht::Toon { versie: Some(1) }, 2);
        let oud = s.avond.momenten[0].clone();
        s.cijfers.sets[0].zetels.insert("a".into(), 59);
        s.cijfers.sets[0].zetels.insert("b".into(), 51);
        s.cijfers.sets[0].versie += 1;
        doe(&mut s, Opdracht::Corrigeer, 3);
        assert_eq!(s.avond.momenten.len(), 2);
        assert!(s.avond.momenten[1].inhoud.kop.contains("Correctie"));
        let live = s.ether.clone();
        doe(&mut s, Opdracht::WandTerugblik { nummer: Some(2) }, 4);
        assert_eq!(s.ether, live);
        for n in 5..80 {
            if let Some(Graphic::Zetelbalk { cijfers: Some(z), .. }) = s.ether.as_mut().map(|e| &mut e.graphic) {
                z.set.tijd = Some(n.to_string())
            }
            s.leg_vast(
                &Herkomst {
                    door: "Regie",
                    volgnummer: n,
                    tijd_ms: n,
                },
                false,
                false,
            );
        }
        assert_eq!(s.avond.momenten.len(), 64);
        assert_eq!(s.avond.momenten[0], oud);
        let mut herstel: Stand = serde_json::from_slice(&serde_json::to_vec(&s).unwrap()).unwrap();
        assert_eq!(herstel.avond.wand, Some(2));
        doe(&mut herstel, Opdracht::WandTerugblik { nummer: None }, 81);
        assert_eq!(herstel.avond.wand, None);
        doe(&mut herstel, Opdracht::SpeelTerugblik { vanaf: Some(2) }, 82);
        doe(&mut herstel, Opdracht::VolgendeTerugblik { sinds: 82_000 }, 85);
        assert_eq!(herstel.avond.wand, Some(2));
        doe(&mut herstel, Opdracht::VolgendeTerugblik { sinds: 82_000 }, 86);
        let tweede = herstel.avond.momenten[1].nummer;
        assert_eq!(herstel.avond.wand, Some(tweede));
        doe(&mut herstel, Opdracht::SpeelTerugblik { vanaf: None }, 87);
        doe(&mut herstel, Opdracht::VolgendeTerugblik { sinds: 86_000 }, 91);
        assert_eq!(herstel.avond.wand, Some(tweede));
        assert_eq!(herstel.avond.momenten[0].zetels["a"], 60);
        assert_eq!(herstel.avond.momenten[1].zetels["a"], 59);
    }

    #[test]
    fn zonder_twaalf_vergelijkbare_tellingen_geen_kaart() {
        let mut s = Stand::default();
        doe(
            &mut s,
            Opdracht::ZetUitzendmodus {
                modus: crate::Uitzendmodus::ProvincialeStaten,
            },
            1,
        );
        assert!(s.analyse(&Analysekeuze::Hoogte).is_err());
        for (i, p) in Onderdeel::PROVINCIES.into_iter().enumerate() {
            s.cijfers.sets.push(Cijferset {
                id: format!("{p:?}"),
                onderdeel: p,
                soort: Soort::Uitslag,
                info: Some(Broninfo {
                    volledig: true,
                    ..Default::default()
                }),
                bron: Some("Bron".into()),
                zetels: [("a".into(), 1)].into(),
                stemmen: Some([("a".into(), 100000 * (i + 1) as u64)].into()),
                ..Default::default()
            });
        }
        let b = s.analyse(&Analysekeuze::Oppervlak).unwrap();
        assert_eq!(b.rijen[1].getal, b.rijen[0].getal * 2);
        assert!(
            s.analyse(&Analysekeuze::Hoogte)
                .unwrap()
                .rijen
                .iter()
                .all(|r| r.getal > 0)
        );
        s.cijfers.sets.last_mut().unwrap().bron = None;
        assert!(s.analyse(&Analysekeuze::Oppervlak).is_err());
    }
}

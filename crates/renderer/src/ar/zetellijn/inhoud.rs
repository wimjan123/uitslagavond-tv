//! De Staten gebruiken uitsluitend provinciegegevens. Alleen het landelijke beeld
//! leest de zetels van de Eerste Kamer en de keuze van het kabinet.
use gedeeld::ar::{Arbeeld, provincienaam};
use gedeeld::cijfers::{Cijferset, Regel, Soort};
use gedeeld::onderdeel::Onderdeel;
use gedeeld::podiumbeeld::{GELIJK, WACHT};
use gedeeld::sjabloon::GRIJS;
use gedeeld::{Kleur, Stand};
use std::cmp::Reverse;

use super::{AANTAL, DREMPEL};

#[derive(Clone, Debug, PartialEq)]
pub struct Zetel {
    pub partij: String,
    pub kleur: Kleur,
    pub open: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Fractie {
    pub naam: String,
    pub zetels: u16,
    pub kleur: Kleur,
    pub verschil: Option<i32>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Provincie {
    pub code: Onderdeel,
    pub kop: Vec<Fractie>,
}

impl Provincie {
    pub fn kleur(&self) -> Kleur {
        match self.kop.as_slice() {
            [] => WACHT,
            [p] => p.kleur,
            _ => GELIJK,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Beeld {
    Overzicht(Vec<Provincie>),
    Staten { provincie: Onderdeel, sinds: Option<u16> },
    Kamer(Vec<Fractie>),
    Kabinet(usize),
    Onvolledig(u32),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Inhoud {
    pub beeld: Beeld,
    pub label: String,
    pub kop: String,
    pub cijfers: Vec<Fractie>,
    pub zetels: Vec<Zetel>,
}

fn status(soort: Soort) -> &'static str {
    match soort {
        Soort::Uitslag => "UITSLAG",
        Soort::VoorlopigeUitslag => "VOORLOPIG",
        Soort::Peiling => "PEILING",
        Soort::Exitpoll => "EXITPOLL",
        Soort::Tussenstand => "TUSSENSTAND",
        Soort::Prognose | Soort::Doorrekening => "PROGNOSE",
    }
}

fn fractie(s: &Stand, sleutel: &str, zetels: u16, verschil: Option<i32>) -> Fractie {
    let partij = s.cijfers.partij(sleutel);
    Fractie {
        naam: partij.map_or_else(|| sleutel.to_owned(), |p| p.kort.clone()),
        kleur: partij.and_then(|p| p.kleur.parse().ok()).unwrap_or(GRIJS),
        zetels,
        verschil,
    }
}

fn fracties(s: &Stand, set: &Cijferset, regels: &[Regel]) -> Vec<Fractie> {
    let mut rijen = set
        .zetels
        .iter()
        .filter(|(_, z)| **z > 0)
        .map(|(sleutel, &zetels)| {
            let verschil = regels.iter().find(|r| r.partij == *sleutel).map(|r| r.verschil);
            fractie(s, sleutel, zetels, verschil)
        })
        .collect::<Vec<_>>();
    rijen.sort_by_key(|r| Reverse(r.zetels));
    // Wie de laatste zetel verliest staat alleen in de vergelijking.
    rijen.extend(regels.iter().filter(|r| r.zetels == 0 && r.verschil < 0).map(|r| fractie(s, &r.partij, 0, Some(r.verschil))));
    rijen
}

/// Respecteer de keuze van de regie. Een ontbrekende vergelijkingsset,
/// een peiling of een set zonder zetels mag geen winst suggereren.
fn vergelijking<'a>(s: &'a Stand, nu: &Cijferset) -> Option<&'a Cijferset> {
    let c = &s.cijfers;
    let geldig = |set: &&Cijferset| {
        set.soort == Soort::Uitslag
            && set.jaar.is_some_and(|jaar| nu.jaar.is_none_or(|j| jaar < j))
            && set.totaal() > 0
            && set.id != nu.id
    };
    if c.onderdelen.get(&nu.onderdeel).is_some_and(|i| i.vergelijk_met.is_some()) {
        return c.vergelijkingsset_voor(&nu.id).filter(geldig);
    }
    c.sets_in(nu.onderdeel).filter(|set| set.historisch).filter(geldig).max_by_key(|set| set.jaar)
}

impl Inhoud {
    pub fn provincie(&self) -> Option<Onderdeel> {
        match self.beeld {
            Beeld::Staten { provincie, .. } => Some(provincie),
            _ => None,
        }
    }

    pub fn kaartkleur(&self, code: Onderdeel, land: Kleur) -> Kleur {
        match &self.beeld {
            Beeld::Overzicht(alle) => alle.iter().find(|r| r.code == code).map_or(WACHT, Provincie::kleur),
            Beeld::Staten { provincie, .. } if *provincie == code => match self.cijfers.as_slice() {
                [] => WACHT,
                [a, b, ..] if a.zetels == b.zetels => GELIJK,
                [a, ..] => a.kleur,
            },
            _ => land,
        }
    }

    fn overzicht(s: &Stand) -> Self {
        let mut voorlopig = false;
        let alle = Onderdeel::PROVINCIES
            .into_iter()
            .map(|code| {
                let mut kop = s
                    .cijfers
                    .hoogste_set(code)
                    .map(|set| {
                        voorlopig |= set.soort != Soort::Uitslag;
                        fracties(s, set, &[])
                    })
                    .unwrap_or_default();
                if let Some(eerste) = kop.first() {
                    let max = eerste.zetels;
                    kop.retain(|p| p.zetels == max);
                }
                Provincie { code, kop }
            })
            .collect::<Vec<_>>();
        let binnen = alle.iter().filter(|r| !r.kop.is_empty()).count();
        let gelijk = alle.iter().filter(|r| r.kop.len() > 1).count();
        let mut aantallen: Vec<Fractie> = vec![];
        for rij in &alle {
            if let [p] = rij.kop.as_slice() {
                if let Some(regel) = aantallen.iter_mut().find(|r| r.naam == p.naam) {
                    regel.zetels += 1;
                } else {
                    aantallen.push(Fractie { zetels: 1, ..p.clone() });
                }
            }
        }
        aantallen.sort_by(|a, b| b.zetels.cmp(&a.zetels).then(a.naam.cmp(&b.naam)));
        aantallen.truncate(3);
        if gelijk > 0 {
            aantallen.push(Fractie { naam: "Gelijk".into(), kleur: GELIJK, zetels: gelijk as u16, verschil: None });
        }
        let mut label =
            if binnen == alle.len() { "PROVINCIES".to_owned() } else { format!("{binnen}/{} PROVINCIES", alle.len()) };
        if voorlopig {
            label.push_str("  ·  VOORLOPIG");
        }
        Self { beeld: Beeld::Overzicht(alle), label, kop: "Koplopers".into(), cijfers: aantallen, zetels: vec![] }
    }

    fn staten(s: &Stand, o: Onderdeel) -> Self {
        let set = s.cijfers.hoogste_set(o);
        let label = match set.map(|set| set.soort) {
            None => "Nog open".into(),
            Some(Soort::Uitslag) => "Zetels".into(),
            Some(soort) => format!("Zetels · {}", status(soort).to_lowercase()),
        };
        let vorig = set.and_then(|nu| vergelijking(s, nu));
        let regels = set.zip(vorig).and_then(|(nu, toen)| s.cijfers.winst_en_verlies_tegen(&nu.id, &toen.id));
        let cijfers = set.map(|nu| fracties(s, nu, regels.as_deref().unwrap_or_default())).unwrap_or_default();
        let beeld = Beeld::Staten { provincie: o, sinds: vorig.and_then(|v| v.jaar) };
        Self { beeld, label, kop: provincienaam(o), cijfers, zetels: vec![] }
    }

    pub fn van(stand: &Stand, ar: &Arbeeld) -> Option<Self> {
        match ar {
            Arbeeld::Zetellijn => return Some(Self::overzicht(stand)),
            Arbeeld::ZetellijnProvincie { provincie } => return Some(Self::staten(stand, *provincie)),
            Arbeeld::ZetellijnEersteKamer | Arbeeld::ZetellijnKabinet | Arbeeld::ZetellijnMet { .. } => {}
            _ => return None,
        }
        let c = &stand.cijfers;
        let set = stand.eerste_kamer_set().ok()?;
        if set.totaal() > AANTAL as u32 {
            return None;
        }
        let stijl = &stand.stijl.kleuren;
        let context = stand.coalitiecontext.clone().unwrap_or_default();
        let kabinet = context.partijen_in(set, &stand.kabinet);
        let lid = |p: &str| kabinet.iter().any(|k| k == p);
        let extra = match ar {
            Arbeeld::ZetellijnMet { partij } if !lid(partij) => c.partij(partij),
            _ => None,
        };
        let groep = |p: &str| {
            if lid(p) {
                0
            } else if extra.is_some_and(|e| e.sleutel == p) {
                1
            } else {
                2
            }
        };
        let mut partijen = set.zetels.iter().filter(|(_, z)| **z > 0).collect::<Vec<_>>();
        let landelijk = *ar == Arbeeld::ZetellijnEersteKamer;
        partijen.sort_by_key(|(p, z)| (if landelijk { 0 } else { groep(p) }, Reverse(**z)));
        let alleen = partijen.iter().filter(|(p, _)| lid(p)).map(|(_, z)| usize::from(**z)).sum::<usize>();
        let erbij = extra.map_or(0, |p| set.zetels_van(&p.sleutel) as usize);
        let samen = alleen + erbij;

        let volledig = set.totaal() == AANTAL as u32;
        if !landelijk && stand.kabinet.is_empty() {
            return None;
        }
        let (beeld, kop, label) = if !volledig {
            (Beeld::Onvolledig(set.totaal()), "Eerste Kamer".into(), format!("{}  ·  TOEGEWEZEN", status(set.soort)))
        } else if landelijk {
            let rijen = fracties(stand, set, &[]);
            (Beeld::Kamer(rijen), "Eerste Kamer".into(), format!("{AANTAL} ZETELS  ·  {}", status(set.soort)))
        } else {
            let (naam, bron) = match extra {
                Some(p) => (format!("Kabinet + {}", p.kort), "SCENARIO"),
                None => ("Kabinet".into(), status(set.soort)),
            };
            (Beeld::Kabinet(samen), naam, format!("EERSTE KAMER  ·  {bron}"))
        };
        let cijfers = match &beeld {
            Beeld::Kamer(rijen) => rijen.iter().take(3).cloned().collect(),
            _ => vec![],
        };
        let mut uit = Self { beeld, kop, label, cijfers, zetels: Vec::with_capacity(AANTAL) };
        for (p, n) in partijen {
            let partij = c.partij(p).and_then(|p| p.kleur.parse().ok()).unwrap_or(GRIJS);
            for _ in 0..*n {
                let plaats = uit.zetels.len();
                let open = volledig && !landelijk && plaats >= samen && plaats < DREMPEL;
                let kleur = if landelijk || !volledig || groep(p) == 1 || stand.kabinet.is_empty() {
                    partij
                } else if groep(p) == 0 {
                    stijl.hoofd
                } else if open {
                    stijl.accent
                } else {
                    stand.stijl.zetellijnstijl().overige_zetels
                };
                uit.zetels.push(Zetel { partij: p.clone(), kleur, open });
            }
        }
        while uit.zetels.len() < AANTAL {
            uit.zetels.push(Zetel { partij: String::new(), kleur: GELIJK, open: true });
        }
        Some(uit)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gedeeld::{Herkomst, Opdracht, Uitzendmodus};

    fn repetitie() -> Stand {
        let mut stand = Stand::default();
        let herkomst = Herkomst { door: "test", volgnummer: 1, tijd_ms: 0 };
        stand.voer_uit(&Opdracht::ZetUitzendmodus { modus: Uitzendmodus::ProvincialeStaten }, &herkomst).unwrap();
        for json in [
            include_str!("../../../../../cijfers/repetitie-ps-2027/00-historie.json"),
            include_str!("../../../../../cijfers/repetitie-ps-2027/10-partijen.json"),
            include_str!("../../../../../cijfers/repetitie-ps-2027/15-stemwaarden.json"),
            include_str!("../../../../../cijfers/repetitie-ps-2027/04-00-volledig/20-stand.json"),
        ] {
            stand.cijfers.lees_invoer("proef", "04:00", &serde_json::from_str(json).unwrap());
        }
        stand.herbereken_doorrekening(1);
        stand.kabinet = ["vvd", "d66", "cda"].map(String::from).to_vec();
        stand
    }

    #[test]
    fn precies_75_zetels_en_alleen_het_tekort_is_open() {
        let stand = repetitie();
        let land = Inhoud::van(&stand, &Arbeeld::Zetellijn).unwrap();
        assert!(land.zetels.is_empty());
        assert_eq!(
            land.cijfers.iter().map(|r| (r.naam.as_str(), r.zetels)).collect::<Vec<_>>(),
            [("BBB", 5), ("PRO", 5), ("Gelijk", 2)]
        );
        let controle = |ar, open: usize| {
            let inhoud = Inhoud::van(&stand, &ar).unwrap();
            assert_eq!(inhoud.zetels.len(), 75);
            for (i, z) in inhoud.zetels.iter().enumerate() {
                assert_eq!(z.open, (38 - open..38).contains(&i));
            }
            inhoud
        };
        let kabinet = controle(Arbeeld::ZetellijnKabinet, 17);
        let pro = controle(Arbeeld::ZetellijnMet { partij: "pro".into() }, 0);
        assert_eq!(&kabinet.zetels[..21], &pro.zetels[..21]);
        assert!(pro.zetels[21..38].iter().all(|z| z.partij == "pro"));
        let bbb = controle(Arbeeld::ZetellijnMet { partij: "bbb".into() }, 4);
        for (inhoud, naam, aantal) in [(&kabinet, "Kabinet", 21), (&pro, "Kabinet + PRO", 38), (&bbb, "Kabinet + BBB", 34)] {
            assert_eq!(inhoud.kop, naam);
            assert_eq!(inhoud.beeld, Beeld::Kabinet(aantal));
            assert!(inhoud.cijfers.is_empty());
        }
        assert_eq!(controle(Arbeeld::ZetellijnMet { partij: "d66".into() }, 17), kabinet);
    }

    #[test]
    fn alle_provincies_zonder_eerste_kamer_of_kabinet() {
        let mut stand = repetitie();
        stand.cijfers.sets.retain(|s| s.onderdeel != Onderdeel::EersteKamer);
        stand.kabinet.clear();
        assert!(Inhoud::van(&stand, &Arbeeld::ZetellijnEersteKamer).is_none());
        for provincie in Onderdeel::PROVINCIES {
            let ps = Inhoud::van(&stand, &Arbeeld::ZetellijnProvincie { provincie }).unwrap();
            assert!(ps.zetels.is_empty());
            assert_eq!(ps.kop, provincienaam(provincie));
            assert_eq!(
                ps.kaartkleur(provincie, stand.stijl.zetellijnstijl().land) == GELIJK,
                matches!(provincie, Onderdeel::PV29 | Onderdeel::PV31)
            );
            assert_eq!(ps.beeld, Beeld::Staten { provincie, sinds: Some(2023) });
            let rijen = &ps.cijfers;
            let actueel = stand.cijfers.hoogste_set(provincie).unwrap();
            let aantal = actueel.zetels.values().filter(|&&n| n > 0).count();
            assert_eq!(rijen.iter().filter(|p| p.zetels > 0).count(), aantal);
            assert_eq!(rijen.iter().map(|r| r.zetels).sum::<u16>(), stand.cijfers.zetelaantal(provincie));
            assert!(rijen.windows(2).all(|p| p[0].zetels >= p[1].zetels));
            assert_eq!(rijen.iter().map(|p| p.verschil.unwrap()).sum::<i32>(), 0);
        }
        let Beeld::Overzicht(alle) = Inhoud::overzicht(&stand).beeld else { panic!() };
        assert_eq!(alle.len(), 12);
        assert_eq!(alle.iter().filter(|p| p.kop.len() == 2).count(), 2);
    }

    #[test]
    fn bij_vier_gedeelde_koplopers_bevat_de_lijst_alle_partijen() {
        let mut stand = repetitie();
        let provincie = Onderdeel::PV20;
        let id = stand.cijfers.hoogste_set(provincie).unwrap().id.clone();
        let set = stand.cijfers.sets.iter_mut().find(|set| set.id == id).unwrap();
        set.zetels = [("pro", 10), ("bbb", 10), ("vvd", 10), ("d66", 10), ("cda", 3)]
            .into_iter()
            .map(|(p, z)| (p.to_owned(), z))
            .collect();
        let ps = Inhoud::staten(&stand, provincie);
        assert_eq!(ps.kaartkleur(provincie, stand.stijl.zetellijnstijl().land), GELIJK);
        assert_eq!(ps.cijfers.iter().filter(|p| p.zetels == 10).count(), 4);
        assert_eq!(ps.cijfers.iter().filter(|p| p.zetels > 0).count(), 5);
        assert_eq!(ps.cijfers.iter().map(|r| r.zetels).sum::<u16>(), 43);
        assert!(ps.cijfers.iter().any(|r| r.naam == "CU" && r.zetels == 0 && r.verschil == Some(-3)));
    }

    #[test]
    fn vergelijk_per_provincie_met_de_voorgangers_en_het_gekozen_jaar() {
        let mut stand = repetitie();
        let o = Onderdeel::PV20;
        let ps = Inhoud::staten(&stand, o);
        let cijfers = |ps: &Inhoud, naam: &str| ps.cijfers.iter().find(|p| p.naam == naam).map(|p| (p.zetels, p.verschil));
        assert_eq!(ps.cijfers.len(), 13);
        assert_eq!(cijfers(&ps, "PRO"), Some((11, Some(1))));
        assert_eq!(cijfers(&ps, "BBB"), Some((10, Some(-2))));
        assert_eq!(cijfers(&ps, "CU"), Some((3, Some(0))));
        stand.cijfers.onderdelen.entry(o).or_default().vergelijk_met = Some("ps2019-PV20".into());
        let ps = Inhoud::staten(&stand, o);
        assert_eq!(ps.beeld, Beeld::Staten { provincie: o, sinds: Some(2019) });
        assert_eq!(cijfers(&ps, "PRO"), Some((11, Some(0))));
        assert_eq!(cijfers(&ps, "50PLUS"), Some((0, Some(-1))));
    }

    #[test]
    fn zonder_passende_vergelijking_blijven_de_zetels_staan() {
        let mut stand = repetitie();
        let o = Onderdeel::PV20;
        let controle = |s: &Stand| {
            let ps = Inhoud::staten(s, o);
            assert_eq!(ps.beeld, Beeld::Staten { provincie: o, sinds: None });
            assert_eq!(ps.cijfers.len(), 13);
            assert!(ps.cijfers.iter().all(|p| p.verschil.is_none()));
        };
        stand.cijfers.onderdelen.entry(o).or_default().vergelijk_met = Some("ps2023-PV21".into());
        controle(&stand);
        stand.cijfers.onderdelen.entry(o).or_default().vergelijk_met = None;
        stand.cijfers.sets.retain(|s| !s.historisch);
        controle(&stand);
    }

    #[test]
    fn landelijke_zetels_ook_zonder_kabinet() {
        let mut stand = repetitie();
        stand.kabinet.clear();
        let ek = Inhoud::van(&stand, &Arbeeld::ZetellijnEersteKamer).unwrap();
        assert_eq!(ek.zetels.len(), 75);
        let Beeld::Kamer(rijen) = ek.beeld else { panic!() };
        assert_eq!(rijen.iter().map(|r| r.zetels).sum::<u16>(), 75);
        assert_eq!((rijen[0].naam.as_str(), rijen[0].zetels), ("PRO", 17));
    }

    #[test]
    fn bij_een_onvolledige_verdeling_alleen_het_aantal_toegewezen_zetels() {
        let mut stand = repetitie();
        let id = stand.eerste_kamer_set().unwrap().id.clone();
        let set = stand.cijfers.sets.iter_mut().find(|set| set.id == id).unwrap();
        *set.zetels.get_mut("pro").unwrap() -= 1;
        for ar in [Arbeeld::ZetellijnEersteKamer, Arbeeld::ZetellijnKabinet, Arbeeld::ZetellijnMet { partij: "pro".into() }] {
            let inhoud = Inhoud::van(&stand, &ar).unwrap();
            assert_eq!(inhoud.beeld, Beeld::Onvolledig(74));
            assert_eq!(inhoud.kop, "Eerste Kamer");
            assert!(inhoud.cijfers.is_empty());
            assert_eq!(inhoud.zetels.iter().filter(|z| z.open).count(), 1);
        }
    }

    #[test]
    fn een_provincie_zonder_uitslag_krijgt_geen_score() {
        let stand = Stand::default();
        let inhoud = Inhoud::staten(&stand, Onderdeel::PV29);
        assert_eq!(inhoud.label, "Nog open");
        assert_eq!(inhoud.kop, "Zeeland");
        assert!(inhoud.cijfers.is_empty());
    }
}

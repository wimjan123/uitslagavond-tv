//! De proeven van de Kaart en de Videowand. De meeste rekenen op de processor; die in [`gpu`] tekenen echte beelden.

mod gpu;
mod kaart;
mod provincie;

use std::time::Duration;

use gedeeld::camera::Camerapunt;
use gedeeld::cijfers::{Cijfers, Cijferset, Invoer, Partij, Soort};
use gedeeld::kaart::{self as land, Wereld};
use gedeeld::onderdeel::Onderdeel;
use gedeeld::zaalprofiel::standaard;
use gedeeld::{Graphic, Herkomst, Kaartbeeld, Kaartmodus, Opdracht, Rol, Stand, Uitzendmodus};

use super::{Bijschriften, Kaart, Kaartmoment, Label, Overvloei};
use crate::klok::Beeldklok;
use crate::layout2d::Letterkast;

const BEELD: Duration = Duration::from_millis(20);
const BBB: &str = "#94c11f";
const GL: &str = "#c4122f";
const VVD: &str = "#1f4e9c";
const GLPVDA: &str = "#d0302b";

/// VOORBEELDGEGEVENS: vier verzonnen uitslagen met een vergelijking uit 2023, en gemeentecijfers
/// in Utrecht.
fn cijfers() -> Cijfers {
    let partij = |s: &str, k: &str| Partij {
        sleutel: s.into(),
        naam: s.into(),
        kort: s.to_uppercase(),
        kleur: k.into(),
        doet_mee_in: Some(Onderdeel::PROVINCIES.into()),
        ..Default::default()
    };
    let set = |o: Onderdeel, zetels: &[(&str, u16)]| Cijferset {
        id: format!("ps2027-{o:?}"),
        onderdeel: o,
        soort: Soort::Uitslag,
        zetels: zetels.iter().map(|(p, z)| (p.to_string(), *z)).collect(),
        ..Default::default()
    };
    let in_2023 = |o: Onderdeel, zetels: &[(&str, u16)]| Cijferset {
        id: format!("ps2023-{o:?}"),
        jaar: Some(2023),
        historisch: true,
        ..set(o, zetels)
    };
    let mut utrecht = set(Onderdeel::PV26, &[("gl", 12), ("bbb", 8)]);
    for (gm, p) in [("GM0344", "gl"), ("GM0307", "vvd"), ("GM0345", "bbb"), ("GM0353", "gl")] {
        utrecht.gemeenten.insert(gm.into(), [(p.to_string(), 1000)].into());
    }
    let mut utrecht_2023 = in_2023(Onderdeel::PV26, &[("gl", 12), ("bbb", 6)]);
    for (gm, gl) in [("GM0344", 500), ("GM0307", 0), ("GM0345", 0), ("GM0353", 1000)] {
        utrecht_2023.gemeenten.insert(gm.into(), [("gl".to_string(), gl), ("vvd".to_string(), 1000 - gl)].into());
    }
    Cijfers {
        partijen: vec![partij("bbb", BBB), partij("gl", GL), partij("vvd", VVD)],
        sets: vec![
            set(Onderdeel::PV20, &[("bbb", 15), ("gl", 9)]),
            set(Onderdeel::PV25, &[("bbb", 14), ("vvd", 9)]),
            set(Onderdeel::PV27, &[("vvd", 12), ("gl", 11)]),
            utrecht,
            in_2023(Onderdeel::PV20, &[("bbb", 10), ("gl", 12)]),
            in_2023(Onderdeel::PV27, &[("vvd", 15), ("gl", 6)]),
            utrecht_2023,
        ],
        ..Default::default()
    }
}

/// Een Stand in Provinciale Staten met [`cijfers`] en dit Kaartbeeld in de Ether.
fn ps_stand(kaartbeeld: Kaartbeeld) -> Stand {
    let mut s = Stand::default();
    let h = Herkomst { door: "Proef", volgnummer: 1, tijd_ms: 0 };
    s.voer_uit(&Opdracht::ZetUitzendmodus { modus: Uitzendmodus::ProvincialeStaten }, &h).unwrap();
    s.cijfers = cijfers();
    s.ether_kaartbeeld = Some(kaartbeeld);
    s
}

fn in_modus(modus: Kaartmodus, partij: Option<&str>) -> Kaartbeeld {
    Kaartbeeld { modus, partij: partij.map(Into::into), ..Default::default() }
}

/// VOORBEELDGEGEVENS: verzonnen uitslagen voor Utrecht (49 Zetels) van 2015 tot en met 2023 en
/// een verzonnen prognose voor 2027, waarin GL-PvdA de opvolger is van GL en PvdA; en een
/// verzonnen prognose voor de Eerste Kamer.
const UTRECHT: &str = r##"{
  "partijen": [
    {"sleutel":"bbb","naam":"BBB","kort":"BBB","kleur":"#94c11f","doet_mee_in":["PV26","EersteKamer"]},
    {"sleutel":"gl","naam":"GroenLinks","kort":"GL","kleur":"#39a935","doet_mee_in":[]},
    {"sleutel":"pvda","naam":"PvdA","kort":"PvdA","kleur":"#e3101c","doet_mee_in":[]},
    {"sleutel":"glpvda","naam":"GroenLinks-PvdA","kort":"GL-PvdA","kleur":"#d0302b","doet_mee_in":["PV26","EersteKamer"],"voorgangers":["gl","pvda"]},
    {"sleutel":"vvd","naam":"VVD","kort":"VVD","kleur":"#1f4e9c","doet_mee_in":["PV26","EersteKamer"]},
    {"sleutel":"d66","naam":"D66","kort":"D66","kleur":"#2bb673","doet_mee_in":["PV26","EersteKamer"]},
    {"sleutel":"cda","naam":"CDA","kort":"CDA","kleur":"#2a8b3c","doet_mee_in":["PV26","EersteKamer"]},
    {"sleutel":"pvv","naam":"PVV","kort":"PVV","kleur":"#1c2f5a","doet_mee_in":["PV26","EersteKamer"]},
    {"sleutel":"sp","naam":"SP","kort":"SP","kleur":"#e30613","doet_mee_in":["PV26","EersteKamer"]},
    {"sleutel":"pvdd","naam":"Partij voor de Dieren","kort":"PvdD","kleur":"#006b39","doet_mee_in":["PV26","EersteKamer"]},
    {"sleutel":"cu","naam":"ChristenUnie","kort":"CU","kleur":"#00a7eb","doet_mee_in":["PV26","EersteKamer"]},
    {"sleutel":"volt","naam":"Volt","kort":"Volt","kleur":"#502379","doet_mee_in":["PV26","EersteKamer"]}
  ],
  "sets": [
    {"id":"ps2015-PV26","onderdeel":"PV26","jaar":2015,"historisch":true,"soort":"uitslag","label":"Utrecht 2015","zetels":{"vvd":9,"d66":9,"cda":6,"gl":5,"pvda":4,"sp":5,"pvv":4,"cu":3,"pvdd":2,"bbb":0}},
    {"id":"ps2019-PV26","onderdeel":"PV26","jaar":2019,"historisch":true,"soort":"uitslag","label":"Utrecht 2019","zetels":{"vvd":8,"gl":9,"d66":6,"cda":5,"pvda":3,"pvv":2,"sp":3,"cu":3,"pvdd":3}},
    {"id":"ps2023-PV26","onderdeel":"PV26","jaar":2023,"historisch":true,"soort":"uitslag","label":"Utrecht 2023","zetels":{"bbb":9,"gl":7,"vvd":7,"d66":5,"pvda":4,"cda":3,"pvdd":3,"volt":3,"cu":2,"sp":2,"pvv":2}},
    {"id":"ps2027-PV26","onderdeel":"PV26","jaar":2027,"soort":"prognose","label":"Utrecht prognose","zetels":{"glpvda":12,"bbb":6,"vvd":8,"d66":7,"cda":5,"pvv":3,"volt":3,"pvdd":2,"cu":2,"sp":1}},
    {"id":"ek2023","onderdeel":"EersteKamer","jaar":2023,"historisch":true,"soort":"uitslag","label":"Eerste Kamer 2023","zetels":{"bbb":16,"vvd":10,"gl":7,"pvda":7,"cda":6,"d66":5,"pvv":4,"sp":3,"pvdd":3,"cu":3,"volt":2}},
    {"id":"ek2027","onderdeel":"EersteKamer","jaar":2027,"soort":"prognose","label":"Eerste Kamer prognose","zetels":{"glpvda":15,"bbb":10,"vvd":11,"d66":8,"cda":9,"pvv":6,"sp":3,"pvdd":3,"cu":3,"volt":3}}
  ]
}"##;

fn doe(s: &mut Stand, volgnummer: &mut u64, o: Opdracht) {
    *volgnummer += 1;
    let h = Herkomst { door: "Proef", volgnummer: *volgnummer, tijd_ms: *volgnummer * 1000 };
    s.voer_uit(&o, &h).unwrap_or_else(|w| panic!("{o:?}: {w}"));
}

/// Een Stand in Provinciale Staten met [`UTRECHT`] en gemeentecijfers voor GL-PvdA en VVD in de gemeenten van Utrecht.
fn utrecht_stand() -> Stand {
    let mut s = Stand::default();
    let mut nr = 0;
    doe(&mut s, &mut nr, Opdracht::ZetUitzendmodus { modus: Uitzendmodus::ProvincialeStaten });
    let invoer = Invoer::uit_json(UTRECHT);
    doe(&mut s, &mut nr, Opdracht::LeesInvoer { bestand: "proef.json".into(), ontvangen: "21.00".into(), invoer });
    let utrecht = s.cijfers.sets.iter_mut().find(|s| s.id == "ps2027-PV26").unwrap();
    let in_utrecht = super::gemeenten().iter().filter(|(_, p)| *p == Onderdeel::PV26);
    for (i, (code, _)) in in_utrecht.enumerate() {
        let gl = 2000 + (i as u64 * 1733) % 5000;
        utrecht.gemeenten.insert(code.clone(), [("glpvda".to_string(), gl), ("vvd".to_string(), 4000)].into());
    }
    s
}

/// Zet een Graphic in de Ether op haar eigen Standpunt, en geeft waar de camera dan staat: vrij van de Graphic, zoals de
/// server rekent.
fn toon(s: &mut Stand, graphic: Graphic) -> Camerapunt {
    let mut nr = 100 + s.ether.as_ref().map_or(0, |e| e.getoond);
    doe(s, &mut nr, Opdracht::ZetKlaar { graphic, standpunt: None });
    doe(s, &mut nr, Opdracht::Toon { versie: None });
    let vast = land::standpunten().iter().find(|p| p.letter == s.camera.standpunt).expect("een Standpunt op de Kaart");
    let p = s.vrij_kaartstandpunt(vast.clone(), false);
    Camerapunt { stand: p.stand, snede: nr as u32, wereld: Wereld::Kaart, provincie: p.provincie, feed: None }
}

fn kaartpunt(letter: &str, snede: u32) -> Camerapunt {
    let s = land::standpunten().iter().find(|s| s.letter == letter).unwrap();
    Camerapunt { stand: s.stand, snede, wereld: Wereld::Kaart, provincie: s.provincie, feed: None }
}

fn zaalpunt(snede: u32) -> Camerapunt {
    let stand = gedeeld::camera::Standpunt::vaste()[0].stand;
    Camerapunt { stand, snede, wereld: Wereld::Zaal, provincie: None, feed: None }
}

/// Eén uitgang met een Kaart, op een klok van 50 beelden per seconde.
struct Proef {
    kaart: Kaart,
    overvloei: Overvloei,
    klok: Beeldklok,
    punt: Camerapunt,
    letters: Letterkast,
}

impl Proef {
    fn nieuw(rol: Rol, stand: &Stand, punt: Camerapunt) -> Self {
        let mut p = Proef {
            kaart: Kaart::nieuw(rol),
            overvloei: Overvloei::default(),
            klok: Beeldklok::default(),
            punt,
            letters: Letterkast::ingebouwd(),
        };
        p.volg(stand);
        p.stappen(1);
        p
    }

    /// Eén beeld van de Ether, met alles op zijn plaats.
    fn ether(stand: &Stand, letter: &str) -> Self {
        Self::nieuw(Rol::Ether, stand, kaartpunt(letter, 0))
    }

    fn volg(&mut self, stand: &Stand) {
        self.overvloei.volg(stand, self.punt.wereld, &self.klok);
        self.kaart.volg(stand, &standaard());
    }

    /// De camera op een nieuwe plek; de volgende stap ziet hem.
    fn camera(&mut self, punt: Camerapunt) {
        self.punt = punt;
    }

    fn stappen(&mut self, n: usize) {
        for _ in 0..n {
            self.klok.stap(BEELD);
            let wissel = self.overvloei.nu(&self.klok);
            self.kaart.stap(&Kaartmoment { klok: &self.klok, uitzendtijd: 0.0, punt: self.punt, wissel });
        }
    }

    fn tekst(&mut self) -> Bijschriften {
        self.kaart.bijschriften(&mut self.letters)
    }

    fn label(&mut self, p: Onderdeel) -> Label {
        self.tekst().labels.into_iter().find(|l| l.provincie == p).unwrap_or_else(|| panic!("geen label van {p:?}"))
    }

    fn staat(&self) -> super::Landstaat {
        self.kaart.landstaat(&self.kaart.gegevens.as_ref().unwrap().stijl.kaart)
    }
}

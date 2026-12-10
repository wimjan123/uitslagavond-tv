//! De Kabinetsteller (#71): de Zetels van het Kabinet in de Eerste en de Tweede Kamer, klein
//! rechtsboven op de Zetelverdeling en de Zetelbalk en groot onderin de Kabinetsstand.

use gedeeld::cijfers::Invoer;
use gedeeld::kamer::Fractie;
use gedeeld::sjabloon::{Inhoud, Kamerteller, Tellerformaat};
use gedeeld::{Graphic, Herkomst, Opdracht, Stand};

fn doe(stand: &mut Stand, opdracht: Opdracht, volgnummer: u64) {
    stand.voer_uit(&opdracht, &Herkomst { door: "test", volgnummer, tijd_ms: 1000 }).unwrap();
}

fn opdracht(json: &str) -> Opdracht {
    serde_json::from_str(json).unwrap()
}

/// Uitzendmodus Provinciale Staten met een EK-prognose, de EK-uitslag van 2023, een Kabinet van
/// PRO en VVD, en de Tweede Kamer uit Open Data. PRO is de opvolger van GL-PvdA.
fn proef() -> Stand {
    let mut stand = Stand::default();
    doe(&mut stand, opdracht(r#"{"soort":"ZetUitzendmodus","modus":"ProvincialeStaten"}"#), 1);
    let invoer = Invoer::uit_json(r##"{
        "partijen": [
            {"sleutel":"gl-pvda","naam":"GroenLinks-PvdA","kort":"GL-PvdA","kleur":"#d4202c","doet_mee_in":["EersteKamer"]},
            {"sleutel":"pro","naam":"Progressief Nederland","kort":"PRO","kleur":"#d4202c","voorgangers":["gl-pvda"]},
            {"sleutel":"opnl","naam":"OPNL","kort":"OPNL","kleur":"#6b2c91","doet_mee_in":["EersteKamer"]},
            {"sleutel":"vvd","naam":"VVD","kort":"VVD","kleur":"#ff7709","doet_mee_in":["EersteKamer","TweedeKamer"]},
            {"sleutel":"bbb","naam":"BBB","kort":"BBB","kleur":"#95c11f","doet_mee_in":["EersteKamer","TweedeKamer"]}
        ],
        "sets":[
            {"id":"ek2023","onderdeel":"EersteKamer","soort":"uitslag","label":"Eerste Kamer 2023","jaar":2023,"vergrendeld":true,
             "zetels":{"gl-pvda":14,"vvd":10,"bbb":16,"opnl":1}},
            {"id":"ek","onderdeel":"EersteKamer","soort":"prognose","label":"Prognose","zetels":{"gl-pvda":15,"vvd":12,"bbb":13,"opnl":1}}
        ],
        "kabinet":["pro","vvd"]
    }"##);
    doe(&mut stand, Opdracht::LeesInvoer { bestand: "proef.json".into(), ontvangen: "nu".into(), invoer }, 2);
    doe(&mut stand, Opdracht::LeesKamer {
        opgehaald: "nu".into(), peildatum: "2027-03-17".into(), kamerleden: vec![],
        fracties: [("p", "PRO", 32), ("v", "VVD", 30), ("b", "BBB", 4)].into_iter().map(|(id, naam, zetels)| Fractie {
            id: id.into(), naam: naam.into(), afkorting: naam.into(), zetels,
        }).collect(),
    }, 3);
    stand
}

/// De Kabinetstellers van de klaargezette Graphic, ingevuld met haar eigen cijfers.
fn tellers(stand: &Stand) -> Vec<(Tellerformaat, Vec<Kamerteller>)> {
    let g = &stand.klaar.as_ref().unwrap().graphic;
    let i = g.invulling();
    stand.sjabloon(&i.sjabloon).unwrap()
        .vul_in_voor(&i, &g.cijfers().unwrap(), &stand.stijl, &stand.zaalprofiel)
        .into_iter()
        .filter_map(|b| match b.inhoud {
            Inhoud::Kabinetsteller { formaat, kamers, .. } => Some((formaat, kamers)),
            _ => None,
        })
        .collect()
}

fn kamer(naam: &str, zetels: u32, drempel: u32) -> (String, u32, u32) {
    (naam.into(), zetels, drempel)
}

fn kort(kamers: &[Kamerteller]) -> Vec<(String, u32, u32)> {
    kamers.iter().map(|k| kamer(&k.naam, k.zetels, k.drempel)).collect()
}

#[test]
fn de_kleine_kabinetsteller_op_de_zetelbalk_telt_het_kabinet_in_beide_kamers() {
    let mut s = proef();
    doe(&mut s, opdracht(r#"{"soort":"ZetKlaar","graphic":{"sjabloon":"Zetelbalk","set":"ek","kabinetsteller":true}}"#), 4);
    let t = tellers(&s);
    assert_eq!(t.len(), 1);
    assert_eq!(t[0].0, Tellerformaat::Klein);
    // EK: GL-PvdA (Voorganger van PRO) 15 + VVD 12; TK: PRO 32 + VVD 30
    assert_eq!(kort(&t[0].1), [kamer("Eerste Kamer", 27, 38), kamer("Tweede Kamer", 62, 76)]);
}

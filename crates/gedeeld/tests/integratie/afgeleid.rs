//! De afgeleide velden van de Stand: na elke Opdracht staan ze zoals ze vers berekend zouden zijn. Welke
//! Opdracht welk veld ververst, staat met de hand in `pas_opdracht_toe`; een vergeten Opdracht valt hier op.

use gedeeld::cijfers::Invoer;
use gedeeld::doorrekening::DOORREKENING;
use gedeeld::stoelenplan::Stoelenplan;
use gedeeld::{Herkomst, Opdracht, Stand};
use serde_json::{Value, json};

const PARTIJEN: &str = include_str!("../../../../cijfers/repetitie-ps-2027/10-partijen.json");
const STEMWAARDEN: &str = include_str!("../../../../cijfers/repetitie-ps-2027/15-stemwaarden.json");
const VOLLEDIG: &str = include_str!("../../../../cijfers/repetitie-ps-2027/04-00-volledig/20-stand.json");
const TK2025: &str = include_str!("../../../../stoelenplan/tk2025.json");

struct Proef(Stand, u64);

impl Proef {
    fn doe(&mut self, o: &Opdracht) {
        self.1 += 1;
        let h = Herkomst { door: "Regie", volgnummer: self.1, tijd_ms: self.1 * 1000 };
        self.0.voer_uit(o, &h).unwrap_or_else(|w| panic!("{}: {w}", naam(o)));
    }
}

fn naam(o: &Opdracht) -> String {
    serde_json::to_value(o).unwrap()["soort"].as_str().unwrap().into()
}

fn opdracht(v: Value) -> Opdracht {
    serde_json::from_value(v.clone()).unwrap_or_else(|e| panic!("{v}: {e}"))
}

fn invoer(json: &str) -> Opdracht {
    Opdracht::LeesInvoer {
        bestand: "proef.json".into(),
        ontvangen: "20:00".into(),
        invoer: serde_json::from_str::<Invoer>(json).unwrap(),
    }
}

/// De afgeleide velden, met hun naam.
fn afgeleid(s: &Stand) -> [(&'static str, Value); 6] {
    let v = |v: Result<Value, _>| -> Value { v.unwrap() };
    let doorgerekend = s.cijfers.sets.iter().find(|set| set.id == DOORREKENING);
    [
        ("doorrekening", v(serde_json::to_value(&s.cijfers.doorrekening))),
        ("set van de Doorrekening", v(serde_json::to_value(doorgerekend))),
        ("uitslagindeling", v(serde_json::to_value(&s.uitslagindeling))),
        ("coalitiecontext", v(serde_json::to_value(&s.coalitiecontext))),
        ("zaalmelding", v(serde_json::to_value(&s.zaalmelding))),
        ("stemmingen", v(serde_json::to_value(&s.stemmingen))),
    ]
}

fn vers(s: &Stand) -> Stand {
    let mut s = s.clone();
    s.herbereken_doorrekening(u64::MAX);
    s.uitslagindeling = s.uitslagvolgorde.bepaal(&s.cijfers);
    s.herbereken_coalitiecontext();
    s.zaalmelding = s.stoelenplan.melding(&s.kamer);
    s.stemmingen.reken_controle(&s.kamer);
    s
}

fn verouderd(s: &Stand) -> Vec<&'static str> {
    afgeleid(s).into_iter().zip(afgeleid(&vers(s))).filter(|(nu, vers)| nu != vers).map(|(nu, _)| nu.0).collect()
}

/// Alles wat Partijen, cijfers, de Kamer of het Stoelenplan verandert.
fn wijzigingen(s: &Stand) -> Vec<Opdracht> {
    let mut uit: Vec<Opdracht> = [
        json!({"soort": "ZetStemwaarde", "provincie": "PV27", "stemwaarde": 512}),
        json!({"soort": "ZetKcniUitslag", "uitslag": {"stemwaarde": 80, "zetels": {"vvd": 4, "d66": 6}}}),
        json!({"soort": "VoegPartijToe", "naam": "Nieuw", "kort": "NW", "fractie_zonder_lijst": false, "doet_mee_in": ["EersteKamer", "PV27"]}),
        json!({"soort": "VulPartijAan", "partij": "vvd", "aanvulling": {"kort": "V", "kleur": "#112233"}}),
        json!({"soort": "KoppelVoorganger", "partij": "vvd", "voorganger": "awp"}),
        json!({"soort": "MaakSet", "setsoort": "uitslag", "label": "Met de hand", "onderdeel": "PV27"}),
        json!({"soort": "MaakSet", "setsoort": "prognose", "label": "Met de hand", "onderdeel": "EersteKamer"}),
        json!({"soort": "ZetCijfersSortering", "onderdeel": "EersteKamer", "sortering": "vast"}),
        json!({"soort": "ZetUitslagvolgorde", "volgorde": {"lijst": ["vvd", "sp", "d66"], "herkomst": {}}}),
        json!({"soort": "ZetKabinet", "partijen": ["vvd", "d66"]}),
        json!({"soort": "LeesKamer", "opgehaald": "nu", "peildatum": "2027-03-17", "kamerleden": [{
            "id": "k1", "roepnaam": "Sanne", "initialen": "S.", "tussenvoegsel": null, "achternaam": "Proef", "fractie": "f1",
            "zetel": "z1", "fractievoorzitter": false, "van": "2025-11-12", "geboortedatum": null, "geboorteplaats": null,
            "woonplaats": null, "foto": "Geen"}], "fracties": [{"id": "f1", "naam": "VVD", "afkorting": "VVD", "zetels": 22}]}),
        json!({"soort": "ZetUitzendmodus", "modus": "TweedeKamer"}),
        json!({"soort": "ZetUitzendmodus", "modus": "ProvincialeStaten"}),
    ]
    .map(opdracht)
    .into();
    uit.push(Opdracht::LeesStoelenplan { bestand: "tk2025.json".into(), stoelenplan: Stoelenplan::uit_json(TK2025).unwrap() });
    uit.push(invoer(VOLLEDIG));
    if let Some(set) = s.cijfers.sets.iter().find(|x| x.onderdeel.is_provincie() && !x.vergrendeld) {
        let set = set.id.clone();
        uit.push(Opdracht::ZetZetels { set: set.clone(), partij: "vvd".into(), zetels: 30 });
        uit.push(Opdracht::VergrendelSet { set });
    }
    uit
}

#[test]
fn na_elke_opdracht_zijn_de_afgeleide_velden_vers() {
    let ps = opdracht(json!({"soort": "ZetUitzendmodus", "modus": "ProvincialeStaten"}));
    let begin: [(&str, Vec<Opdracht>); 3] = [
        ("Tweede Kamer met Partijen", vec![invoer(PARTIJEN)]),
        ("Provinciale Staten zonder uitslagen", vec![ps.clone(), invoer(PARTIJEN), invoer(STEMWAARDEN)]),
        ("Provinciale Staten met alle uitslagen", vec![ps, invoer(PARTIJEN), invoer(STEMWAARDEN), invoer(VOLLEDIG)]),
    ];
    let mut fout = Vec::new();
    for (stand, opdrachten) in begin {
        let mut p = Proef(Stand::default(), 0);
        opdrachten.iter().for_each(|o| p.doe(o));
        assert_eq!(verouderd(&p.0), [""; 0], "{stand}");
        for o in wijzigingen(&p.0) {
            let mut p = Proef(p.0.clone(), p.1);
            p.doe(&o);
            fout.extend(verouderd(&p.0).into_iter().map(|veld| format!("{stand}: {veld} na {}", naam(&o))));
        }
    }
    assert!(fout.is_empty(), "verouderd:\n{}", fout.join("\n"));
}

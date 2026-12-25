use gedeeld::cijfers::Invoer;
use gedeeld::kamer::Fractie;
use gedeeld::sjabloon::{Inhoud, vast_sjabloon};
use gedeeld::{Graphic, Herkomst, Opdracht, Stand};

fn doe(stand: &mut Stand, opdracht: Opdracht, volgnummer: u64) {
    stand.voer_uit(&opdracht, &Herkomst { door: "test", volgnummer, tijd_ms: 1000 })
        .unwrap();
}

fn proef() -> Stand {
    let mut stand = Stand::default();
    doe(&mut stand, serde_json::from_str(r#"{"soort":"ZetUitzendmodus","modus":"ProvincialeStaten"}"#).unwrap(), 1);
    let invoer = Invoer::uit_json(r#"{
        "partijen": [
            {"sleutel":"gl-pvda","naam":"GroenLinks-PvdA","kort":"GL-PvdA","doet_mee_in":["EersteKamer"]},
            {"sleutel":"pro","naam":"Progressief Nederland","kort":"PRO","voorgangers":["gl-pvda"]},
            {"sleutel":"opnl","naam":"OPNL","kort":"OPNL","doet_mee_in":["EersteKamer"]},
            {"sleutel":"vvd","naam":"VVD","kort":"VVD","doet_mee_in":["EersteKamer","TweedeKamer"]}
        ],
        "sets":[{"id":"ek","onderdeel":"EersteKamer","soort":"prognose","label":"Prognose","zetels":{"gl-pvda":15,"vvd":58,"opnl":1}}],
        "kabinet":["vvd","vvd"]
    }"#);
    doe(&mut stand, Opdracht::LeesInvoer { bestand: "proef.json".into(), ontvangen: "nu".into(), invoer }, 2);
    doe(&mut stand, Opdracht::LeesKamer {
        opgehaald: "nu".into(), peildatum: "2027-03-17".into(), kamerleden: vec![],
        fracties: [("p","PRO",32), ("v","VVD",50), ("a","Afsplitsing",1)].into_iter().map(|(id, naam, zetels)| Fractie {
            id: id.into(), naam: naam.into(), afkorting: naam.into(), zetels,
        }).collect(),
    }, 3);
    stand
}

fn opdracht(json: &str) -> Opdracht {
    serde_json::from_str(json).unwrap()
}

fn balken(graphic: &Graphic) -> Vec<(u32, u32, u32)> {
    let invulling = graphic.invulling();
    vast_sjabloon(&invulling.sjabloon).unwrap()
        .vul_in_voor(&invulling, &graphic.cijfers().unwrap(), &Default::default(), &gedeeld::uitzendmodus::Zaalprofielen::default().eerste_kamer)
        .into_iter().filter_map(|b| match b.inhoud {
            Inhoud::Zetelbalk { delen, meerderheidslijn: Some(grens), totaal_zetels, .. } => Some((
                totaal_zetels, grens, delen.iter().filter(|d| d.dekking == 100).map(|d| u32::from(d.zetels)).sum(),
            )),
            _ => None,
        }).collect()
}

#[test]
fn kabinet_uit_invoer_en_herstel_werken_in_voorbeeld_en_ether() {
    let mut s = proef();
    assert_eq!(serde_json::to_value(&s).unwrap()["kabinet"], serde_json::json!(["vvd"]));
    doe(&mut s, opdracht(r#"{"soort":"ZetKlaar","graphic":{"sjabloon":"Coalitiebalk","set":"ek","partijen":["opnl"]}}"#), 4);
    doe(&mut s, Opdracht::Toon { versie: None }, 5);
    doe(&mut s, opdracht(r#"{"soort":"HerstelKabinet"}"#), 6);
    for g in [&s.ether.as_ref().unwrap().graphic, &s.klaar.as_ref().unwrap().graphic] {
        assert_eq!(balken(g), [(75,38,58), (150,76,50)]);
    }
}

#[test]
fn voorganger_en_opvolger_delen_een_vinkje_en_kamergebonden_partijen_tellen_correct() {
    let mut s = proef();
    let afsplitsing = s.kamer.partij_van["a"].clone();
    doe(&mut s, opdracht(r#"{"soort":"ZetKlaar","graphic":{"sjabloon":"Coalitiebalk","set":"ek","partijen":["gl-pvda"]}}"#), 4);
    doe(&mut s, Opdracht::Toon { versie: None }, 5);
    assert_eq!(balken(&s.ether.as_ref().unwrap().graphic), [(75,38,15), (150,76,32)]);
    doe(&mut s, Opdracht::ZetCoalitie { partijen: vec!["gl-pvda".into(), "pro".into(), "opnl".into(), afsplitsing] }, 6);
    assert_eq!(balken(&s.ether.as_ref().unwrap().graphic), [(75,38,16), (150,76,33)]);
    doe(&mut s, opdracht(r#"{"soort":"ZetCoalitieTkContext","id":4,"aan":false}"#), 7);
    assert_eq!(balken(&s.ether.as_ref().unwrap().graphic), [(75,38,16)]);
}

#[test]
fn huidige_tweede_kamer_is_geen_bron_voor_de_ps_meerderheidsgraphic() {
    let mut s = proef();
    let op = opdracht(r#"{"soort":"ZetKlaar","graphic":{"sjabloon":"Coalitie","set":"huidige-kamer","partijen":["vvd"]}}"#);
    assert!(s.voer_uit(&op, &Herkomst { door: "test", volgnummer: 4, tijd_ms: 1000 }).is_err());
}

#[test]
fn doorrekening_telt_alleen_toegewezen_zetels_en_zaalteller_is_schakelbaar() {
    use gedeeld::cijfers::Onderdeel;
    use gedeeld::doorrekening::DOORREKENING;

    let mut s = proef();
    let provincies = Onderdeel::PROVINCIES;
    let onderdelen: std::collections::BTreeMap<_, _> = provincies.into_iter()
        .map(|p| (p, serde_json::json!({"zetelaantal":2}))).collect();
    let sets: Vec<_> = provincies.into_iter().map(|p| serde_json::json!({
        "id": format!("{p:?}"), "onderdeel": p, "label": "Proef",
        "soort": "uitslag", "zetels": {"vvd": 1, "opnl": 1}
    })).collect();
    let deelname: Vec<_> = provincies.into_iter().chain([Onderdeel::EersteKamer]).collect();
    let invoer = Invoer::uit_json(&serde_json::json!({
        "partijen": [
            {"sleutel":"vvd","naam":"VVD","doet_mee_in": deelname},
            {"sleutel":"opnl","naam":"OPNL","doet_mee_in": deelname}
        ],
        "sets": sets, "onderdelen": onderdelen,
    }).to_string());
    doe(&mut s, Opdracht::LeesInvoer { bestand: "proef.json".into(), ontvangen: "nu".into(), invoer }, 4);
    let uitslag = s.cijfers.beschikbare_doorrekening().unwrap();
    assert_eq!(uitslag.id, DOORREKENING);
    assert_eq!(uitslag.totaal(), 74);
    doe(&mut s, opdracht(r#"{"soort":"ZetKlaar","graphic":{"sjabloon":"Coalitie","set":"doorrekening","partijen":["vvd","opnl"]}}"#), 5);
    let inhoud = |s: &Stand| {
        let g = &s.klaar.as_ref().unwrap().graphic;
        let i = g.invulling();
        vast_sjabloon(&i.sjabloon).unwrap().vul_in_voor(&i, &g.cijfers().unwrap(), &s.stijl, &s.zaalprofiel)
            .into_iter().map(|b| b.inhoud).collect::<Vec<_>>()
    };
    let met = inhoud(&s);
    assert!(met.iter().any(|b| matches!(b, Inhoud::Getal { waarde, .. } if waarde.getal() == Some(74))));
    assert!(met.iter().any(|b| matches!(b, Inhoud::Tekst { tekst, .. } if tekst == "Tweede Kamer · 50 / 76")));
    doe(&mut s, Opdracht::ZetCoalitieTkContext { id: 5, aan: false }, 6);
    let zonder = inhoud(&s);
    assert!(zonder.iter().any(|b| matches!(b, Inhoud::Getal { waarde, .. } if waarde.getal() == Some(74))));
    assert!(!zonder.iter().any(|b| matches!(b, Inhoud::Tekst { tekst, .. } if tekst.starts_with("Tweede Kamer"))));
    let laatste = *s.zaalprofiel.stoelvolgorde.last().unwrap();
    assert_eq!(s.klaar.as_ref().unwrap().graphic.stoelkleuren_voor(&s.zaalprofiel).unwrap()[laatste], gedeeld::sjabloon::GRIJS);
}

#[test]
fn kabinet_bewerken_en_herstellen_zonder_graphic_en_met_een_bewust_lege_keuze() {
    let mut s = proef();
    doe(&mut s, Opdracht::WisselCoalitiePartij { partij: "vvd".into() }, 4);
    assert_eq!(s.coalitie_keuze, Some(vec![]));
    doe(&mut s, Opdracht::ZetKabinet { partijen: vec!["opnl".into()] }, 5);
    assert_eq!(s.coalitie_keuze, Some(vec![]));
    doe(&mut s, Opdracht::HerstelKabinet, 6);
    assert_eq!(s.coalitie_keuze, None);
    assert_eq!(s.kabinet, ["opnl"]);
    let kopie: Stand = serde_json::from_slice(&serde_json::to_vec(&s).unwrap()).unwrap();
    assert_eq!(kopie.kabinet, ["opnl"]);
}

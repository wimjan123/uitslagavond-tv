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

/// De ingevulde Blokken van de klaargezette Graphic.
fn ingevuld(stand: &Stand) -> Vec<gedeeld::sjabloon::IngevuldBlok> {
    let g = &stand.klaar.as_ref().unwrap().graphic;
    let i = g.invulling();
    stand.sjabloon(&i.sjabloon).unwrap().vul_in_voor(&i, &g.cijfers().unwrap(), &stand.stijl, &stand.zaalprofiel)
}

/// De dekking van de waas achter de kleine Kabinetsteller (het Vlak bovenin dat bij de teller hoort).
fn waas_bij_teller(blokken: &[gedeeld::sjabloon::IngevuldBlok]) -> u8 {
    let teller = blokken.iter().position(|b| matches!(b.inhoud, Inhoud::Kabinetsteller { .. })).unwrap();
    blokken[..teller].iter().rev().find_map(|b| match &b.inhoud {
        Inhoud::Vlak { dekking, .. } if b.plek.y == 0 => Some(*dekking),
        _ => None,
    }).unwrap()
}

#[test]
fn zonder_schakelaar_blijven_teller_en_waas_uit_beeld() {
    let mut s = proef();
    for (n, sjabloon) in ["Zetelbalk", "Zetelverdeling"].into_iter().enumerate() {
        let json = format!(r#"{{"soort":"ZetKlaar","graphic":{{"sjabloon":"{sjabloon}","set":"ek","namen":true,"zetels":true}}}}"#);
        doe(&mut s, opdracht(&json), 4 + n as u64 * 2);
        assert_eq!(tellers(&s), [(Tellerformaat::Klein, vec![])], "{sjabloon}");
        assert_eq!(waas_bij_teller(&ingevuld(&s)), 0, "{sjabloon}");
        let json = format!(r#"{{"soort":"ZetKlaar","graphic":{{"sjabloon":"{sjabloon}","set":"ek","namen":true,"zetels":true,"kabinetsteller":true}}}}"#);
        doe(&mut s, opdracht(&json), 5 + n as u64 * 2);
        assert_eq!(kort(&tellers(&s)[0].1), [kamer("Eerste Kamer", 27, 38), kamer("Tweede Kamer", 62, 76)], "{sjabloon}");
        assert!(waas_bij_teller(&ingevuld(&s)) > 0, "{sjabloon}");
    }
}

#[test]
fn de_kabinetsteller_weigert_een_set_buiten_de_eerste_kamer_en_laat_de_tweede_kamer_ongemoeid() {
    let mut tk = Stand::default();
    let invoer = Invoer::uit_json(r#"{"partijen":[{"sleutel":"a","naam":"Alfa"}],
        "sets":[{"id":"tk","soort":"uitslag","label":"Uitslag","zetels":{"a":150}}]}"#);
    doe(&mut tk, Opdracht::LeesInvoer { bestand: "tk.json".into(), ontvangen: "nu".into(), invoer }, 1);
    let aan = opdracht(r#"{"soort":"ZetKlaar","graphic":{"sjabloon":"Zetelbalk","set":"tk","kabinetsteller":true}}"#);
    let fout = tk.voer_uit(&aan, &Herkomst { door: "test", volgnummer: 2, tijd_ms: 0 }).unwrap_err();
    assert!(matches!(fout, gedeeld::Weigering::KabinetAlleenEersteKamer));
    // zonder schakelaar is de Zetelbalk van de Tweede Kamer zoals hij was
    doe(&mut tk, opdracht(r#"{"soort":"ZetKlaar","graphic":{"sjabloon":"Zetelbalk","set":"tk"}}"#), 3);
    assert_eq!(tellers(&tk), [(Tellerformaat::Klein, vec![])]);
    let json = serde_json::to_value(&tk.klaar.as_ref().unwrap().graphic).unwrap();
    assert!(json.get("kabinetsteller").is_none(), "uit wordt niet opgeslagen: {json}");
}

#[test]
fn de_kabinetsstand_toont_de_eerste_kamer_met_verschil_tegen_2023_en_de_tweede_kamer() {
    let mut s = proef();
    doe(&mut s, opdracht(r#"{"soort":"ZetKlaar","graphic":{"sjabloon":"Kabinetsstand","set":"ek"}}"#), 4);
    let t = tellers(&s);
    assert_eq!(t.len(), 1);
    assert_eq!(t[0].0, Tellerformaat::Groot);
    let [ek, tk] = &t[0].1[..] else { panic!("twee Kamers: {:?}", t[0].1) };
    // nu GL-PvdA 15 + VVD 12, in 2023 GL-PvdA 14 + VVD 10
    assert_eq!((ek.zetels, ek.totaal, ek.drempel), (27, 75, 38));
    assert_eq!(ek.verschilregel().as_deref(), Some("+3 tegenover 2023"));
    assert_eq!(ek.regel(), "11 tekort voor 38");
    assert_eq!((tk.zetels, tk.totaal, tk.drempel, tk.verschil.clone()), (62, 150, 76, None));
    let regels: Vec<String> = ingevuld(&s).into_iter().filter_map(|b| match b.inhoud {
        Inhoud::Tekst { tekst, .. } => Some(tekst),
        _ => None,
    }).collect();
    assert_eq!(regels, ["Kabinet", "PRO en VVD"]);
}

#[test]
fn in_de_kabinetsstand_staat_het_kabinet_als_een_blok_links_in_de_zaal() {
    let mut s = proef();
    doe(&mut s, opdracht(r#"{"soort":"ZetKlaar","graphic":{"sjabloon":"Kabinetsstand","set":"ek"}}"#), 4);
    let kleuren = s.klaar.as_ref().unwrap().graphic.stoelkleuren_voor(&s.zaalprofiel).unwrap();
    let rood: gedeeld::Kleur = "#d4202c".parse().unwrap();
    let oranje: gedeeld::Kleur = "#ff7709".parse().unwrap();
    // van links naar rechts: eerst de 27 Zetels van het Kabinet, dan de rest grijs
    let op_volgorde: Vec<gedeeld::Kleur> = s.zaalprofiel.stoelvolgorde.iter().map(|&i| kleuren[i]).collect();
    assert_eq!(op_volgorde[..27].iter().filter(|k| **k == rood || **k == oranje).count(), 27);
    assert!(op_volgorde[27..].iter().all(|k| *k == gedeeld::sjabloon::GRIJS));
}

#[test]
fn de_kabinetsstand_vraagt_een_eerste_kamer_set_en_een_kabinet() {
    let mut s = proef();
    let doe_mis = |s: &mut Stand, json: &str| s.voer_uit(&opdracht(json), &Herkomst { door: "test", volgnummer: 9, tijd_ms: 0 }).unwrap_err();
    doe(&mut s, Opdracht::ZetKabinet { partijen: vec![] }, 4);
    assert!(matches!(doe_mis(&mut s, r#"{"soort":"ZetKlaar","graphic":{"sjabloon":"Kabinetsstand","set":"ek"}}"#), gedeeld::Weigering::GeenKabinet));
    doe(&mut s, Opdracht::ZetKabinet { partijen: vec!["vvd".into()] }, 5);
    assert!(doe_mis(&mut s, r#"{"soort":"ZetKlaar","graphic":{"sjabloon":"Kabinetsstand","set":"huidige-kamer"}}"#).to_string().contains("Eerste Kamer"));
}

#[test]
fn een_ander_kabinet_geldt_in_de_ether_pas_na_bijwerken() {
    let mut s = proef();
    doe(&mut s, opdracht(r#"{"soort":"ZetKlaar","graphic":{"sjabloon":"Zetelbalk","set":"ek","kabinetsteller":true}}"#), 4);
    doe(&mut s, Opdracht::Toon { versie: None }, 5);
    doe(&mut s, Opdracht::ZetKabinet { partijen: vec!["vvd".into(), "bbb".into()] }, 6);
    let ether = &s.ether.as_ref().unwrap().graphic;
    assert!(s.nieuwere_cijfers(ether), "het dashboard meldt dat er nieuwere cijfers zijn");
    assert_eq!(ether.zetelstand().unwrap().kabinet.as_deref(), Some(&["pro".to_string(), "vvd".to_string()][..]));
    doe(&mut s, Opdracht::Bijwerken, 7);
    assert_eq!(kort(&tellers(&s)[0].1), [kamer("Eerste Kamer", 25, 38), kamer("Tweede Kamer", 34, 76)]);
    assert_eq!(s.ether.as_ref().unwrap().graphic, s.klaar.as_ref().unwrap().graphic);
}

#[test]
fn de_meldingen_van_de_doorrekening_schuiven_onder_de_kleine_kabinetsteller() {
    use gedeeld::doorrekening::{DoorrekeningDetails, OnbeslisteZetels};

    let mut s = proef();
    doe(&mut s, opdracht(r#"{"soort":"ZetKlaar","graphic":{"sjabloon":"Zetelverdeling","set":"ek","namen":true,"zetels":true,"kabinetsteller":true}}"#), 4);
    let g = &s.klaar.as_ref().unwrap().graphic;
    let i = g.invulling();
    let mut cijfers = g.cijfers().unwrap();
    for set in &mut cijfers.sets {
        set.doorrekening = Some(DoorrekeningDetails {
            onbeslist: Some(OnbeslisteZetels { aantal: 1, partijen: vec!["vvd".into(), "bbb".into()] }),
            ..Default::default()
        });
    }
    let blokken = s.sjabloon(&i.sjabloon).unwrap().vul_in_voor(&i, &cijfers, &s.stijl, &s.zaalprofiel);
    let teller = blokken.iter().find(|b| matches!(b.inhoud, Inhoud::Kabinetsteller { .. })).unwrap().plek;
    let meldingen: Vec<_> = blokken.iter().filter(|b| matches!(&b.inhoud, Inhoud::Tekst { tekst, .. } if !tekst.is_empty())).collect();
    assert!(!meldingen.is_empty());
    for m in meldingen {
        assert!(m.plek.y >= teller.y + teller.hoogte as i32, "{:?} staat in de teller {:?}", m.plek, teller);
    }
}

#[test]
fn een_los_geplaatste_kabinetsteller_werkt_ook_in_een_eigen_sjabloon() {
    use gedeeld::sjabloon::{Achtergrond, Blok, Bloksoort, Kleurkeuze, Letterkeuze, Sjabloon, Stijlkleur, Stijlletter, Stoelen, plek};

    let mut s = proef();
    let teller = |formaat| Blok {
        plek: plek(96, 700, 1728, 226),
        soort: Bloksoort::Kabinetsteller {
            formaat,
            letter: Letterkeuze::Stijl(Stijlletter::Cijfers),
            naamletter: Letterkeuze::Stijl(Stijlletter::Tekst),
            tweede_kamer: false,
            verschil: true,
        },
        kleur: Kleurkeuze::Stijl(Stijlkleur::Hoofd),
        animatie: gedeeld::sjabloon::animatie(gedeeld::sjabloon::Erin::Optellen, gedeeld::sjabloon::Eruit::Vervagen, 0),
    };
    let sjabloon = Sjabloon {
        id: "eigen-1".into(), naam: "Eigen teller".into(), groep: "Eigen".into(), snelheid: 100,
        blokken: vec![teller(Tellerformaat::Groot)], achtergrond: Achtergrond::Zaal, stoelen: Stoelen::Gegevens,
        standpunt: None, kleurovergang: None,
    };
    doe(&mut s, Opdracht::ZetSjabloon { sjabloon }, 4);
    doe(&mut s, opdracht(r#"{"soort":"ZetKlaar","graphic":{"sjabloon":"Eigen","id":"eigen-1","set":"ek"}}"#), 5);
    let t = tellers(&s);
    // zonder Tweede Kamer, met het verschil tegen 2023
    assert_eq!(kort(&t[0].1), [kamer("Eerste Kamer", 27, 38)]);
    assert_eq!(t[0].1[0].verschilregel().as_deref(), Some("+3 tegenover 2023"));
}

#[test]
fn de_meldingen_van_de_doorrekening_schuiven_onder_een_logo_rechtsboven() {
    use gedeeld::doorrekening::{DoorrekeningDetails, OnbeslisteZetels};
    use gedeeld::sjabloon::{Blok, Bloksoort, Kleurkeuze, Letterkeuze, Stijlkleur, Stijlletter, plek};

    // een omroep zet zijn logo rechtsboven in de Zetelverdeling, de Kabinetsteller staat uit
    let mut s = proef();
    let mut sjabloon = s.sjabloon("zetelverdeling").unwrap().into_owned();
    let logo = plek(1448, 46, 400, 131);
    sjabloon.blokken.push(Blok {
        plek: logo,
        soort: Bloksoort::Programmalogo { letter: Letterkeuze::Stijl(Stijlletter::Kop), dekking: 100 },
        kleur: Kleurkeuze::Stijl(Stijlkleur::Hoofd),
        animatie: gedeeld::sjabloon::animatie(gedeeld::sjabloon::Erin::Vervagen, gedeeld::sjabloon::Eruit::Vervagen, 0),
    });
    doe(&mut s, Opdracht::ZetSjabloon { sjabloon }, 4);
    doe(&mut s, opdracht(r#"{"soort":"ZetKlaar","graphic":{"sjabloon":"Zetelverdeling","set":"ek","namen":true,"zetels":true}}"#), 5);
    let g = &s.klaar.as_ref().unwrap().graphic;
    let i = g.invulling();
    let mut cijfers = g.cijfers().unwrap();
    for set in &mut cijfers.sets {
        set.doorrekening = Some(DoorrekeningDetails {
            onbeslist: Some(OnbeslisteZetels { aantal: 1, partijen: vec!["vvd".into(), "bbb".into()] }),
            ..Default::default()
        });
    }
    let blokken = s.sjabloon(&i.sjabloon).unwrap().vul_in_voor(&i, &cijfers, &s.stijl, &s.zaalprofiel);
    let meldingen: Vec<_> = blokken.iter()
        .filter(|b| b.plek.x >= 1000 && matches!(&b.inhoud, Inhoud::Tekst { tekst, .. } if !tekst.is_empty()))
        .collect();
    assert!(!meldingen.is_empty());
    for m in meldingen {
        assert!(m.plek.y >= logo.y + logo.hoogte as i32, "{:?} staat over het logo {logo:?}", m.plek);
    }
}

#[test]
fn de_kleinste_letter_van_teller_en_verloopgrafiek_komt_uit_de_stijl() {
    let mut s = proef();
    // een Stijl van vóór dit veld houdt de letters van Inkt
    let oud: gedeeld::sjabloon::Stijl = serde_json::from_value({
        let mut v = serde_json::to_value(&s.stijl).unwrap();
        v.as_object_mut().unwrap().remove("kleinste_letter");
        v
    })
    .unwrap();
    assert_eq!(oud.kleinste_letter, gedeeld::sjabloon::KLEINSTE_LETTER);

    let mut stijl = s.stijl.clone();
    stijl.kleinste_letter = 30;
    doe(&mut s, Opdracht::ZetStijl { stijl }, 4);
    doe(&mut s, opdracht(r#"{"soort":"ZetKlaar","graphic":{"sjabloon":"Zetelbalk","set":"ek","kabinetsteller":true}}"#), 5);
    let letters: Vec<u16> = ingevuld(&s)
        .into_iter()
        .filter_map(|b| match b.inhoud {
            Inhoud::Kabinetsteller { kleinste_letter, .. } => Some(kleinste_letter),
            _ => None,
        })
        .collect();
    assert_eq!(letters, [30]);
}

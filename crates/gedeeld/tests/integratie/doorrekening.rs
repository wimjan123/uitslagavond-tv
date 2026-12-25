use std::collections::BTreeMap;

use gedeeld::doorrekening::verdeel_ek_zetels;

#[test]
fn een_lijst_onder_de_kiesdeler_kan_een_restzetel_krijgen() {
    let resultaat =
        verdeel_ek_zetels(&BTreeMap::from([("a".into(), 744), ("b".into(), 10)])).unwrap();
    assert_eq!(
        resultaat.zetels,
        BTreeMap::from([("a".into(), 74), ("b".into(), 1)])
    );
    let laatste = resultaat.details.laatste_restzetel.unwrap();
    assert_eq!(
        (laatste.winnaar.as_str(), laatste.verliezer.as_str()),
        ("b", "a")
    );
}

#[test]
fn een_exact_gelijke_75e_zetel_blijft_onbeslist() {
    let resultaat =
        verdeel_ek_zetels(&BTreeMap::from([("a".into(), 75), ("b".into(), 75)])).unwrap();
    assert_eq!(
        resultaat.zetels,
        BTreeMap::from([("a".into(), 37), ("b".into(), 37)])
    );
    let gelijk = resultaat.details.onbeslist.unwrap();
    assert_eq!(gelijk.aantal, 1);
    assert_eq!(gelijk.partijen, ["a", "b"]);
    assert!(resultaat.details.laatste_restzetel.is_none());
}

#[derive(serde::Deserialize)]
struct OfficieleUitslag {
    stemmen: BTreeMap<String, u64>,
    zetels: BTreeMap<String, u16>,
}

#[test]
fn reproduceert_de_officiele_ek_uitslagen_2011_tot_en_met_2023() {
    // Kiesraad, de EML 510c per kieskring x de officiële stemwaarden en EML 520:
    // https://data.overheid.nl/dataset/verkiezingsuitslagen-van-de-eerste-kamer
    // https://data.overheid.nl/dataset/verkiezingsuitslag-eerste-kamer-2019
    // https://www.kiesraad.nl/actueel/nieuws/2015/02/27/stemwaarden-eerste-kamerverkiezing-2015
    // https://zoek.officielebekendmakingen.nl/stcrt-2019-17854.html
    // Voor 2023: LijstAantalGewogenStemmen en LijstAantalZetels, regio Nederland:
    // https://data.overheid.nl/dataset/verkiezingsuitslag-eerste-kamer-20233
    for (jaar, totaal, bestand) in [
        (2011, 166_072, include_str!("../data/ek/2011.json")),
        (2015, 169_056, include_str!("../data/ek/2015.json")),
        (2019, 173_121, include_str!("../data/ek/2019.json")),
        (2023, 178_970, include_str!("../data/ek/2023.json")),
    ] {
        let verwacht: OfficieleUitslag = serde_json::from_str(bestand).unwrap();
        assert_eq!(verwacht.stemmen.values().sum::<u64>(), totaal, "{jaar}");
        let resultaat = verdeel_ek_zetels(&verwacht.stemmen).unwrap();
        assert_eq!(resultaat.zetels, verwacht.zetels, "{jaar}");
        assert!(resultaat.details.onbeslist.is_none(), "{jaar}");
        if jaar == 2023 {
            let laatste = resultaat.details.laatste_restzetel.unwrap();
            assert_eq!(laatste.winnaar, "CDA");
            assert!(laatste.verliezer.starts_with("PVV"));
            assert_eq!(laatste.marge_honderdsten, 493);
        }
    }
}

use gedeeld::doorrekening::DOORREKENING;
use gedeeld::{Herkomst, Opdracht, Stand, Uitzendmodus, cijfers::Invoer};

fn herkomst(volgnummer: u64) -> Herkomst<'static> {
    Herkomst {
        volgnummer,
        door: "test",
        tijd_ms: 0,
    }
}

#[test]
fn rekent_de_echte_ps_zetels_van_2023_door_met_de_officiele_stemwaarden() {
    // Provinciale EML 520 (gekozen leden per lijst) en Staatscourant 2023-12834:
    // https://data.overheid.nl/dataset/verkiezingsuitslag-provinciale-staten-2023
    // https://zoek.officielebekendmakingen.nl/stcrt-2023-12834.html
    // Voorspelling bij stemmen op de eigen EK-Partij, zonder Kiescolleges. Zie onderzoek #46
    // voor overstappers en stemafspraken tussen de PS-verkiezingen en de EK-stemming in mei.
    let mut stand = Stand::default();
    let invoer = Invoer::uit_json(include_str!("../data/ek/ps-2023.json"));
    stand
        .voer_uit(
            &Opdracht::LeesInvoer {
                bestand: "ps-2023.json".into(),
                ontvangen: "nu".into(),
                invoer,
            },
            &herkomst(1),
        )
        .unwrap();
    let set = stand.cijfers.set(DOORREKENING).unwrap();
    assert_eq!(set.totaal(), 75);
    let uitslag = BTreeMap::from([
        ("BBB", 17),
        ("VVD", 10),
        ("GROENLINKS", 8),
        ("PvdA", 7),
        ("CDA", 5),
        ("D66", 5),
        ("PVV", 5),
        ("SP", 3),
        ("Partij voor de Dieren", 3),
        ("JA21", 3),
        ("Forum voor Democratie", 2),
        ("ChristenUnie", 2),
        ("SGP", 2),
        ("opnl", 1),
        ("Volt", 1),
        ("50PLUS", 1),
    ]);
    assert_eq!(
        set.zetels,
        uitslag.into_iter().map(|(p, z)| (p.into(), z)).collect()
    );
    let stemmen = set.stemmen.as_ref().unwrap();
    assert_eq!(stemmen["opnl"], 3183);
    assert_eq!(stemmen["ChristenUnie"], 6443);
}

#[test]
fn een_onvolledige_of_verouderde_bron_kan_de_doorrekening_niet_vullen() {
    let mut stand = Stand {
        uitzendmodus: Uitzendmodus::ProvincialeStaten,
        ..Stand::default()
    };
    let mut invoer = Invoer::uit_json(include_str!("../data/ek/ps-2023.json"));
    let mut hoger = invoer.sets[0].clone();
    invoer.sets[0].soort = gedeeld::cijfers::Soort::Exitpoll;
    hoger.id = "onvolledig".into();
    hoger.zetels.clear();
    invoer.sets.push(hoger);
    invoer.sets[1].historisch = true;
    stand
        .voer_uit(
            &Opdracht::LeesInvoer {
                bestand: "ps-2023.json".into(),
                ontvangen: "nu".into(),
                invoer,
            },
            &herkomst(1),
        )
        .unwrap();
    let status = stand.cijfers.doorrekening.as_ref().unwrap();
    use gedeeld::cijfers::{Onderdeel, Soort};
    assert_eq!(status.bronnen[&Onderdeel::PV20].soort, Soort::Exitpoll);
    assert_eq!(
        status.ontbrekend,
        BTreeMap::from([(Onderdeel::PV21, "Geen actuele bron".into())])
    );
    assert!(stand.cijfers.set(DOORREKENING).is_none());
}

#[test]
fn de_onbesliste_zetel_staat_achteraan_en_de_melding_staat_in_beeld() {
    use gedeeld::cijfers::{Cijfers, Cijferset, Onderdeel, Partij, Soort};
    use gedeeld::sjabloon::{Inhoud, Invulling, Stijl, ZETELBALK, ZETELVERDELING, vast_sjabloon};

    let resultaat =
        verdeel_ek_zetels(&BTreeMap::from([("a".into(), 75), ("b".into(), 75)])).unwrap();
    let cijfers = Cijfers {
        partijen: ["a", "b"]
            .map(|p| Partij {
                sleutel: p.into(),
                naam: p.into(),
                ..Partij::default()
            })
            .into(),
        sets: vec![Cijferset {
            id: DOORREKENING.into(),
            onderdeel: Onderdeel::EersteKamer,
            soort: Soort::Doorrekening,
            zetels: resultaat.zetels,
            doorrekening: Some(resultaat.details),
            ..Cijferset::default()
        }],
        ..Cijfers::default()
    };
    for id in [ZETELVERDELING, ZETELBALK] {
        let invulling = Invulling {
            sjabloon: id.into(),
            set: Some(DOORREKENING.into()),
            ..Default::default()
        };
        let blokken = vast_sjabloon(id)
            .unwrap()
            .vul_in_voor(&invulling, &cijfers, &Stijl::default(), &gedeeld::zaalprofiel::eerste_kamer_proef());
        let delen = blokken
            .iter()
            .find_map(|b| match &b.inhoud {
                Inhoud::Zetelstrook {
                    delen,
                    totaal_zetels: 75,
                    meerderheid: 38,
                    ..
                }
                | Inhoud::Zetelbalk {
                    delen,
                    totaal_zetels: 75,
                    meerderheidslijn: Some(38),
                    ..
                } => Some(delen),
                _ => None,
            })
            .expect("balk van 75 zetels");
        let laatste = delen.last().unwrap();
        assert_eq!(laatste.zetels, 1);
        assert!(laatste.partij.is_none());
        assert!(
            blokken
                .iter()
                .any(|b| matches!(&b.inhoud, Inhoud::Tekst { tekst, .. }
            if tekst == "1 zetel onbeslist: gelijk tussen a en b"))
        );
    }
}

#[test]
fn de_restzetelvoetnoot_volgt_de_keuze_per_graphic() {
    use gedeeld::Graphic;
    use gedeeld::cijfers::{Cijfers, Cijferset, Onderdeel, Soort};
    use gedeeld::sjabloon::{Inhoud, Stijl, vast_sjabloon};

    let resultaat =
        verdeel_ek_zetels(&BTreeMap::from([("Alfa".into(), 744), ("Beta".into(), 10)])).unwrap();
    let cijfers = Cijfers {
        sets: vec![Cijferset {
            id: DOORREKENING.into(),
            onderdeel: Onderdeel::EersteKamer,
            soort: Soort::Doorrekening,
            zetels: resultaat.zetels,
            doorrekening: Some(resultaat.details),
            ..Cijferset::default()
        }],
        ..Cijfers::default()
    };
    for sjabloon in ["Zetelverdeling", "Zetelbalk", "UitslagPerPartij"] {
        for aan in [false, true] {
            let g: Graphic = serde_json::from_value(serde_json::json!({
                "sjabloon": sjabloon, "set": DOORREKENING, "namen": true, "zetels": true, "restzetel_voetnoot": aan
            })).unwrap();
            let blokken = vast_sjabloon(&g.sjabloon_id()).unwrap().vul_in_voor(
                &g.invulling(),
                &cijfers,
                &Stijl::default(),
                &gedeeld::zaalprofiel::eerste_kamer_proef(),
            );
            assert_eq!(
                blokken
                    .iter()
                    .any(|b| matches!(&b.inhoud, Inhoud::Tekst { tekst, .. }
                if tekst == "Laatste restzetel: Beta net wel, Alfa net niet")),
                aan,
                "{sjabloon}"
            );
        }
    }
}

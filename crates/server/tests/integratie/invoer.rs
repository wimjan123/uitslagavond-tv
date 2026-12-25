//! Het invoerbestand: de server let erop en leest het bij elke wijziging in, behalve in een
//! vergrendelde set. Het slot blijft na een herstart. Alle cijfers zijn voorbeeldgegevens.

use std::path::Path;
use std::time::Duration;

use gedeeld::{BerichtVanServer, GenummerdeStand, Opdracht};
use server::{Instellingen, Server};

const SLEUTEL: &str = "proefsleutel";
/// Ruim langer dan de server nodig heeft om de bestanden te bekijken en in te lezen.
const RUIM_GEKEKEN: Duration = Duration::from_millis(1500);

async fn start(map: &Path, invoer: &Path) -> Server {
    Server::start(Instellingen {
        adres: "127.0.0.1:0".parse().unwrap(),
        map: map.to_owned(),
        sleutel: SLEUTEL.into(),
        dashboard: None,
        invoer: Some(invoer.to_owned()),
        stoelenplan: None,
        open_data: None,
    })
    .await
    .expect("server start")
}

async fn stand(server: &Server) -> GenummerdeStand {
    reqwest::Client::new()
        .get(format!("http://{}/api/stand", server.adres()))
        .bearer_auth(SLEUTEL)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap()
}

/// Wacht tot de Stand op de server aan `past` voldoet.
async fn wacht_op(server: &Server, past: impl Fn(&GenummerdeStand) -> bool) -> GenummerdeStand {
    let tot = tokio::time::Instant::now() + Duration::from_secs(10);
    loop {
        let s = stand(server).await;
        if past(&s) {
            return s;
        }
        assert!(
            tokio::time::Instant::now() < tot,
            "Stand niet binnen 10 s. Laatste invoer: {:?}", s.stand.cijfers.laatste_invoer
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

async fn opdracht(server: &Server, o: &Opdracht) -> BerichtVanServer {
    reqwest::Client::new()
        .post(format!("http://{}/api/opdracht", server.adres()))
        .bearer_auth(SLEUTEL)
        .json(o)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap()
}

fn bestand(alfa: u16, beta: u16) -> String {
    format!(
        r#"{{ "partijen": [ {{ "sleutel": "alfa", "naam": "Alfa" }}, {{ "sleutel": "beta", "naam": "Beta" }} ],
            "sets": [ {{ "id": "exit", "soort": "exitpoll", "label": "Exitpoll", "zetels": {{ "alfa": {alfa}, "beta": {beta} }} }} ] }}"#
    )
}

fn alfa(s: &GenummerdeStand) -> Option<u32> {
    s.stand.cijfers.set("exit").map(|e| e.zetels_van("alfa"))
}

#[tokio::test]
async fn een_gewijzigd_invoerbestand_komt_binnen_en_een_vergrendelde_set_blijft_gelijk_ook_na_een_herstart()
 {
    let map = tempfile::tempdir().unwrap();
    let invoer = map.path().join("cijfers.json");
    std::fs::write(&invoer, bestand(80, 70)).unwrap();
    let server = start(&map.path().join("server"), &invoer).await;

    wacht_op(&server, |s| alfa(s) == Some(80)).await;
    std::fs::write(&invoer, bestand(81, 69)).unwrap();
    let s = wacht_op(&server, |s| alfa(s) == Some(81)).await;
    let m = s.stand.cijfers.laatste_invoer.as_ref().unwrap();
    assert_eq!(m.bestand, invoer.display().to_string());
    assert_eq!(m.sets_binnen, ["exit"]);

    let o = Opdracht::VergrendelSet { set: "exit".into() };
    assert!(matches!(
        opdracht(&server, &o).await,
        BerichtVanServer::Uitgevoerd { .. }
    ));
    std::fs::write(&invoer, bestand(90, 60)).unwrap();
    let s = wacht_op(&server, |s| {
        s.stand
            .cijfers
            .laatste_invoer
            .as_ref()
            .is_some_and(|m| !m.overgeslagen.is_empty())
    })
    .await;
    assert_eq!(alfa(&s), Some(81));
    assert_eq!(
        s.stand.cijfers.laatste_invoer.unwrap().overgeslagen[0].reden,
        "de set is vergrendeld"
    );

    // Na een herstart staat het slot er nog, en een gewijzigd bestand komt er nog steeds niet in.
    server.stop().await;
    std::fs::write(&invoer, bestand(89, 61)).unwrap();
    let server = start(&map.path().join("server"), &invoer).await;
    let s = wacht_op(&server, |n| n.volgnummer > s.volgnummer).await;
    assert_eq!(
        s.stand
            .cijfers
            .laatste_invoer
            .as_ref()
            .unwrap()
            .overgeslagen[0]
            .reden,
        "de set is vergrendeld"
    );
    assert!(s.stand.cijfers.set("exit").unwrap().vergrendeld);
    assert_eq!(alfa(&s), Some(81));

    let o = Opdracht::OntgrendelSet { set: "exit".into() };
    assert!(matches!(
        opdracht(&server, &o).await,
        BerichtVanServer::Uitgevoerd { .. }
    ));
    std::fs::write(&invoer, bestand(91, 59)).unwrap();
    wacht_op(&server, |s| alfa(s) == Some(91)).await;
    server.stop().await;
}

#[tokio::test]
async fn een_herstart_laat_de_invoer_van_de_regie_staan_tot_het_bestand_verandert() {
    let met_kabinet = |alfa, beta, kabinet: &str| {
        bestand(alfa, beta).replacen('{', &format!(r#"{{ "kabinet": [{kabinet}],"#), 1)
    };
    let map = tempfile::tempdir().unwrap();
    let invoer = map.path().join("cijfers.json");
    let opslag = map.path().join("server");
    std::fs::write(&invoer, met_kabinet(80, 70, r#""alfa", "beta""#)).unwrap();
    let server = start(&opslag, &invoer).await;
    wacht_op(&server, |s| alfa(s) == Some(80)).await;
    opdracht(&server, &Opdracht::ZetZetels { set: "exit".into(), partij: "alfa".into(), zetels: 79 }).await;
    opdracht(&server, &Opdracht::ZetKabinet { partijen: vec!["beta".into()] }).await;
    server.stop().await;

    let server = start(&opslag, &invoer).await;
    tokio::time::sleep(RUIM_GEKEKEN).await;
    let s = stand(&server).await;
    assert_eq!(alfa(&s), Some(79), "het oude bestand overschrijft de zetels niet");
    assert_eq!(s.stand.kabinet, ["beta"], "het oude bestand overschrijft het Kabinet niet");
    server.stop().await;

    // Een bestand dat veranderde terwijl de server uit stond, komt wel binnen.
    std::fs::write(&invoer, met_kabinet(82, 68, r#""alfa""#)).unwrap();
    let server = start(&opslag, &invoer).await;
    let s = wacht_op(&server, |s| alfa(s) == Some(82)).await;
    assert_eq!(s.stand.kabinet, ["alfa"]);
    server.stop().await;
}

#[tokio::test]
async fn een_tweede_koppeling_van_een_voorganger_weigert_de_server_met_een_reden() {
    let map = tempfile::tempdir().unwrap();
    let invoer = map.path().join("cijfers.json");
    std::fs::write(
        &invoer,
        r#"{ "partijen": [ { "sleutel": "oud", "naam": "Oud" }, { "sleutel": "nieuw", "naam": "Nieuw", "voorgangers": ["oud"] },
                           { "sleutel": "ander", "naam": "Ander" } ] }"#,
    )
    .unwrap();
    let server = start(&map.path().join("server"), &invoer).await;
    wacht_op(&server, |s| s.stand.cijfers.partijen.len() == 3).await;
    let o = Opdracht::KoppelVoorganger {
        partij: "ander".into(),
        voorganger: "oud".into(),
    };
    let BerichtVanServer::Geweigerd { reden } = opdracht(&server, &o).await else {
        panic!("tweede koppeling niet geweigerd");
    };
    assert_eq!(
        reden,
        "\"oud\" is al Voorganger van Nieuw: een Voorganger hoort bij hooguit één Partij"
    );
    server.stop().await;
}

#[tokio::test]
async fn invoermap_verwerkt_alleen_gewijzigde_bestanden_en_bewaart_sets_en_slotjes() {
    let map = tempfile::tempdir().unwrap();
    let invoer = map.path().join("invoer");
    let opslag = map.path().join("server");
    std::fs::create_dir(&invoer).unwrap();
    let laatste = invoer.join("20-live.json");
    let eerste = invoer.join("10-partijen.json");
    std::fs::write(&laatste, r#"{"sets":[
        {"id":"exit","label":"Exitpoll","soort":"exitpoll","vergrendeld":true,"zetels":{"alfa":81,"beta":69}},
        {"id":"open","label":"Open","soort":"prognose","zetels":{"alfa":85}}
    ]}"#).unwrap();
    std::fs::write(&eerste, bestand(80, 70).replace(r#""id": "exit""#, r#""id": "archief""#)).unwrap();
    let server = start(&opslag, &invoer).await;
    let s = wacht_op(&server, |s| alfa(s) == Some(81)).await;
    assert_eq!(s.stand.cijfers.set("archief").unwrap().zetels_van("alfa"), 80);
    assert!(s.stand.cijfers.set("exit").unwrap().vergrendeld);

    opdracht(&server, &Opdracht::ZetZetels {
        set: "archief".into(), partij: "alfa".into(), zetels: 78,
    }).await;
    std::fs::write(&laatste, bestand(90, 60)).unwrap();
    let s = wacht_op(&server, |s| s.stand.cijfers.laatste_invoer.as_ref()
        .is_some_and(|m| !m.overgeslagen.is_empty())).await;
    assert_eq!(alfa(&s), Some(81));
    assert_eq!(s.stand.cijfers.set("archief").unwrap().zetels_van("alfa"), 78);
    assert!(s.stand.cijfers.set("open").is_some());
    std::fs::remove_file(&eerste).unwrap();
    server.stop().await;

    let server = start(&opslag, &invoer).await;
    tokio::time::sleep(RUIM_GEKEKEN).await;
    let s = stand(&server).await;
    assert_eq!(alfa(&s), Some(81));
    assert!(s.stand.cijfers.set("exit").unwrap().vergrendeld);
    assert_eq!(s.stand.cijfers.set("archief").unwrap().zetels_van("alfa"), 78);
    assert!(s.stand.cijfers.set("open").is_some());
    server.stop().await;
}

#[tokio::test]
async fn doorrekening_weigert_voorbereiding_en_take_bij_ontbrekende_provincie() {
    use gedeeld::cijfers::{Onderdeel, Soort};
    use gedeeld::doorrekening::{DOORREKENING, KcniUitslag};

    let map = tempfile::tempdir().unwrap();
    let bestand = map.path().join("ps.json");
    let mut invoer: serde_json::Value = serde_json::from_str(include_str!(
        "../../../gedeeld/tests/data/ek/ps-2023.json"
    )).unwrap();
    let laatste_provincie = invoer["sets"].as_array_mut().unwrap().pop().unwrap();
    std::fs::write(&bestand, invoer.to_string()).unwrap();
    let server = start(&map.path().join("server"), &bestand).await;
    wacht_op(&server, |s| s.stand.cijfers.sets.len() == 11).await;
    opdracht(&server, &Opdracht::ZetUitzendmodus { modus: gedeeld::Uitzendmodus::ProvincialeStaten }).await;
    let klaar: Opdracht = serde_json::from_value(serde_json::json!({
        "soort": "ZetKlaar", "graphic": {"sjabloon": "Zetelbalk", "set": DOORREKENING}
    })).unwrap();
    let blokkade = |antwoord| {
        let BerichtVanServer::Geweigerd { reden } = antwoord else { panic!("Doorrekening toegestaan") };
        assert_eq!(reden, "Nog 1 provincie zonder cijfers");
    };
    blokkade(opdracht(&server, &klaar).await);

    invoer["sets"].as_array_mut().unwrap().push(laatste_provincie);
    std::fs::write(&bestand, invoer.to_string()).unwrap();
    let s = wacht_op(&server, |s| s.stand.cijfers.set(DOORREKENING).is_some()).await;
    let set = s.stand.cijfers.set(DOORREKENING).unwrap();
    assert_eq!(set.soort, Soort::Doorrekening);
    assert!(matches!(opdracht(&server, &Opdracht::OntgrendelSet {
        set: DOORREKENING.into(),
    }).await, BerichtVanServer::Geweigerd { .. }));
    let gewogen = set.stemmen.as_ref().unwrap()["VVD"];
    let kcni = KcniUitslag { stemwaarde: 20, zetels: [("VVD".into(), 25)].into() };
    assert!(matches!(opdracht(&server, &Opdracht::ZetKcniUitslag { uitslag: Some(kcni) }).await,
        BerichtVanServer::Uitgevoerd { .. }));
    let s = stand(&server).await;
    assert_eq!(s.stand.cijfers.set(DOORREKENING).unwrap().stemmen.as_ref().unwrap()["VVD"], gewogen + 500);
    let oud = s.stand.cijfers.set(DOORREKENING).unwrap().stemmen.as_ref().unwrap()["BBB"];
    let correctie = Opdracht::ZetStemwaarde { provincie: Onderdeel::PV20, stemwaarde: 140 };
    assert!(matches!(opdracht(&server, &correctie).await, BerichtVanServer::Uitgevoerd { .. }));
    let s = stand(&server).await;
    assert!(s.stand.cijfers.set(DOORREKENING).unwrap().stemmen.as_ref().unwrap()["BBB"] > oud);
    assert!(matches!(opdracht(&server, &klaar).await, BerichtVanServer::Uitgevoerd { .. }));

    let correctie = Opdracht::ZetZetels { set: "PV31".into(), partij: "BBB".into(), zetels: 0 };
    assert!(matches!(opdracht(&server, &correctie).await, BerichtVanServer::Uitgevoerd { .. }));
    blokkade(opdracht(&server, &Opdracht::Toon { versie: None }).await);
    let s = stand(&server).await;
    assert!(s.stand.ether.is_none());
    assert!(s.stand.graphic_voor_voorbeeld().is_none());
    server.stop().await;
}

fn repetitiemap() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../cijfers/repetitie-ps-2027")
}

fn lees_repetitie_json(pad: &Path) -> String {
    std::fs::read_to_string(pad).unwrap_or_else(|e| panic!("{}: {e}", pad.display()))
}

async fn start_ps_repetitie(map: &Path, moment: &str) -> (Server, std::path::PathBuf) {
    use gedeeld::cijfers::Invoer;

    let bron = repetitiemap();
    let invoer = map.join("invoer");
    std::fs::create_dir(&invoer).unwrap();
    let mut cijfers = gedeeld::cijfers::Cijfers::default();
    for (pad, naam) in [
        (bron.join("00-historie.json"), "00-historie.json"),
        (bron.join("10-partijen.json"), "10-partijen.json"),
        (bron.join("15-stemwaarden.json"), "15-stemwaarden.json"),
        (bron.join(moment).join("20-stand.json"), "20-stand.json"),
    ] {
        let inhoud = lees_repetitie_json(&pad);
        let document = Invoer::uit_json(&inhoud);
        assert!(
            document.onleesbaar.is_empty(),
            "{}: {:?}",
            pad.display(),
            document.onleesbaar
        );
        cijfers.lees_invoer(naam, "nu", &document);
        let melding = cijfers.laatste_invoer.as_ref().unwrap();
        assert!(
            melding.overgeslagen.is_empty(),
            "{}: {:?}",
            pad.display(),
            melding.overgeslagen
        );
        if naam == "00-historie.json" {
            assert_eq!(
                melding.waarschuwingen,
                [
                    "ps2015-PV22: telt op tot 41 Zetels, niet 43",
                    "ps2019-PV22: telt op tot 41 Zetels, niet 43",
                ]
            );
        } else {
            assert!(
                melding.waarschuwingen.is_empty(),
                "{}: {:?}",
                pad.display(),
                melding.waarschuwingen
            );
        }
        std::fs::write(invoer.join(naam), inhoud).unwrap();
    }
    let server = start(&map.join("server"), &invoer).await;
    wacht_op(&server, |s| {
        s.stand
            .cijfers
            .laatste_invoer
            .as_ref()
            .is_some_and(|m| m.bestand.ends_with("20-stand.json"))
    })
    .await;
    assert!(matches!(
        opdracht(
            &server,
            &Opdracht::ZetUitzendmodus {
                modus: gedeeld::Uitzendmodus::ProvincialeStaten,
            }
        )
        .await,
        BerichtVanServer::Uitgevoerd { .. }
    ));
    (server, invoer)
}

#[tokio::test]
async fn ps_repetitie_laad_historie_en_drie_momenten_met_de_echte_kaart() {
    use gedeeld::cijfers::{Onderdeel, Soort};
    use std::collections::BTreeMap;

    let kaart: serde_json::Value = serde_json::from_str(&lees_repetitie_json(
        &repetitiemap().join("../../assets/kaart-2027.json"),
    ))
    .unwrap();
    let kaartgemeenten: BTreeMap<_, _> = kaart["gemeenten"]
        .as_array()
        .unwrap()
        .iter()
        .map(|g| {
            let provincie: Onderdeel = serde_json::from_value(g["provincie"].clone()).unwrap();
            (g["code"].as_str().unwrap(), provincie)
        })
        .collect();
    assert_eq!(kaartgemeenten.len(), 341);

    for (moment, ontbrekend, bron) in [
        ("21-00-exitpolls", 9, Soort::Exitpoll),
        ("02-00-tussenstand", 4, Soort::Tussenstand),
        ("04-00-volledig", 0, Soort::VoorlopigeUitslag),
    ] {
        let map = tempfile::tempdir().unwrap();
        let (server, _) = start_ps_repetitie(map.path(), moment).await;
        let s = stand(&server).await;
        let cijfers = &s.stand.cijfers;
        let melding = cijfers.laatste_invoer.as_ref().unwrap();
        assert!(
            melding.overgeslagen.is_empty(),
            "{moment}: {:?}",
            melding.overgeslagen
        );
        assert_eq!(cijfers.sets.iter().filter(|s| s.historisch).count(), 39);
        for onderdeel in [Onderdeel::EersteKamer]
            .into_iter()
            .chain(Onderdeel::PROVINCIES)
        {
            for jaar in [2015, 2019, 2023] {
                let set = cijfers
                    .sets_in(onderdeel)
                    .find(|s| s.jaar == Some(jaar))
                    .unwrap();
                assert!(set.historisch && set.vergrendeld);
                assert_eq!(set.soort, Soort::Uitslag);
                let zetels = match (onderdeel, jaar) {
                    (Onderdeel::PV22, 2015 | 2019) => 41,
                    _ => onderdeel.standaard_zetelaantal(),
                };
                assert_eq!(set.totaal(), u32::from(zetels));
            }
            assert_eq!(
                cijfers.vergelijkingsset(onderdeel).unwrap().jaar,
                Some(2023)
            );
        }
        assert_eq!(cijfers.set("ps2023-PV30").unwrap().zetels_van("cu-sgp"), 1);
        assert_eq!(cijfers.set("ek2023").unwrap().zetels_van("opnl"), 1);
        let doorrekening = cijfers.doorrekening.as_ref().unwrap();
        assert_eq!(doorrekening.ontbrekend.len(), ontbrekend);
        assert_eq!(doorrekening.bronnen.len(), 12 - ontbrekend);
        assert!(doorrekening.bronnen.values().all(|b| b.soort == bron));
        assert_eq!(doorrekening.stemwaarden[&Onderdeel::PV20], 140);
        if moment == "21-00-exitpolls" {
            let ek = cijfers.hoogste_set(Onderdeel::EersteKamer).unwrap();
            assert_eq!(ek.soort, Soort::Exitpoll);
            assert_eq!(ek.totaal(), 75);
        }
        if ontbrekend == 0 {
            let aantal_gemeenten: usize = Onderdeel::PROVINCIES
                .iter()
                .map(|&p| cijfers.hoogste_set(p).unwrap().gemeenten.len())
                .sum();
            assert_eq!(aantal_gemeenten, kaartgemeenten.len());
            let gemeenten: BTreeMap<_, _> =
                Onderdeel::PROVINCIES
                    .iter()
                    .flat_map(|&p| {
                        cijfers.hoogste_set(p).unwrap().gemeenten.iter().map(
                            move |(code, stemmen)| {
                                assert!(stemmen.values().any(|&aantal| aantal > 0));
                                (code.as_str(), p)
                            },
                        )
                    })
                    .collect();
            assert_eq!(gemeenten, kaartgemeenten);
            assert_eq!(cijfers.beschikbare_doorrekening().unwrap().totaal(), 75);
        } else {
            assert!(cijfers.beschikbare_doorrekening().is_err());
        }
        server.stop().await;
    }
}

#[tokio::test]
async fn ps_repetitie_randgevallen_telt_kabinet_en_wijst_de_75e_zetel_pas_bij_voorsprong_toe() {
    use gedeeld::Graphic;
    use gedeeld::doorrekening::DOORREKENING;

    let map = tempfile::tempdir().unwrap();
    let (server, invoer) = start_ps_repetitie(map.path(), "randgevallen").await;
    let randgevallen = repetitiemap().join("randgevallen");
    let lees_kamer = serde_json::from_str(&lees_repetitie_json(
        &randgevallen.join("tweede-kamer.opdracht.json"),
    ))
    .unwrap();
    assert!(matches!(
        opdracht(&server, &lees_kamer).await,
        BerichtVanServer::Uitgevoerd { .. }
    ));

    let s = stand(&server).await;
    let s = &s.stand;
    let set = s.cijfers.beschikbare_doorrekening().unwrap();
    assert_eq!(set.totaal(), 74);
    let details = set.doorrekening.as_ref().unwrap();
    let onbeslist = details.onbeslist.as_ref().unwrap();
    assert_eq!(
        (onbeslist.aantal, onbeslist.partijen.as_slice()),
        (1, &["pro".into(), "vvd".into()][..])
    );
    assert!(details.laatste_restzetel.is_none());
    let stemmen = set.stemmen.as_ref().unwrap();
    assert_eq!((stemmen["opnl"], stemmen["cu"]), (800, 900));
    assert_eq!((set.zetels_van("opnl"), set.zetels_van("cu")), (1, 1));
    assert!(
        !stemmen.contains_key("fnp")
            && !stemmen.contains_key("cu-sgp")
            && !stemmen.contains_key("sgp")
    );

    let context = s.coalitiecontext.as_ref().unwrap();
    let tk = &context.tweede_kamer.as_ref().unwrap().set;
    assert_eq!(context.sleutel("gl-pvda"), "pro");
    assert_eq!(tk.zetels_van("gl-pvda"), 20);
    assert_eq!(s.kabinet, ["pro", "vvd", "d66", "cda"]);
    assert_eq!(context.telling(set, &s.kabinet, 38).zetels, 72);
    assert_eq!(context.telling(tk, &s.kabinet, 76).zetels, 86);
    let gekozen = ["pro".to_owned(), "gl-pvda".to_owned(), "opnl".to_owned()];
    assert_eq!(context.telling(tk, &gekozen, 76).zetels, 20);
    assert!(!context.telling(set, &gekozen, 38).meerderheid());

    std::fs::copy(
        randgevallen.join("30-krap.json"),
        invoer.join("30-krap.json"),
    )
    .unwrap();
    let s = wacht_op(&server, |s| {
        s.stand
            .cijfers
            .set(DOORREKENING)
            .is_some_and(|d| d.totaal() == 75)
    })
    .await;
    let s = &s.stand;
    assert!(
        s.cijfers
            .laatste_invoer
            .as_ref()
            .unwrap()
            .overgeslagen
            .is_empty()
    );
    assert!(
        s.cijfers
            .laatste_invoer
            .as_ref()
            .unwrap()
            .waarschuwingen
            .is_empty()
    );
    let set = s.cijfers.beschikbare_doorrekening().unwrap();
    let details = set.doorrekening.as_ref().unwrap();
    assert!(details.onbeslist.is_none());
    let laatste = details.laatste_restzetel.as_ref().unwrap();
    assert_eq!(
        (
            laatste.winnaar.as_str(),
            laatste.verliezer.as_str(),
            laatste.marge_honderdsten
        ),
        ("pro", "vvd", 3)
    );
    let context = s.coalitiecontext.as_ref().unwrap();
    assert_eq!(context.telling(set, &s.kabinet, 38).zetels, 73);
    assert!(context.telling(set, &gekozen, 38).meerderheid());

    let klaar: Opdracht = serde_json::from_value(serde_json::json!({
        "soort": "ZetKlaar",
        "graphic": {"sjabloon": "Coalitiebalk", "set": DOORREKENING, "partijen": gekozen}
    }))
    .unwrap();
    assert!(matches!(
        opdracht(&server, &klaar).await,
        BerichtVanServer::Uitgevoerd { .. }
    ));
    assert!(matches!(
        opdracht(&server, &Opdracht::HerstelKabinet).await,
        BerichtVanServer::Uitgevoerd { .. }
    ));
    let s = stand(&server).await;
    let graphic = s.stand.graphic_voor_voorbeeld().unwrap();
    let Graphic::Coalitiebalk { partijen, .. } = &graphic.graphic else {
        panic!("Herstel Kabinet hoort de klaargezette Coalitiebalk bij te werken");
    };
    assert_eq!(partijen, &s.stand.kabinet);
    server.stop().await;
}

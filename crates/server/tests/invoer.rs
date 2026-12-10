//! Het invoerbestand: de server let erop en leest het bij elke wijziging in, behalve in een
//! vergrendelde set. Het slot blijft na een herstart. Alle cijfers zijn voorbeeldgegevens.

use std::path::Path;
use std::time::Duration;

use gedeeld::{BerichtVanServer, GenummerdeStand, Opdracht};
use server::{Instellingen, Server};

const SLEUTEL: &str = "proefsleutel";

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

    // Na een herstart staat het slot er nog, en het gewijzigde bestand komt er nog steeds niet in.
    let voor_herstart = s.volgnummer;
    server.stop().await;
    let server = start(&map.path().join("server"), &invoer).await;
    let s = wacht_op(&server, |s| s.volgnummer > voor_herstart).await;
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
    let voor_herstart = s.volgnummer;
    server.stop().await;

    let server = start(&opslag, &invoer).await;
    let s = wacht_op(&server, |s| s.volgnummer > voor_herstart).await;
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
        "../../gedeeld/tests/data/ek/ps-2023.json"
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
        assert_eq!(reden, "Nog 1 provincies zonder cijfers");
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

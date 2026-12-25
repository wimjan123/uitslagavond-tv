//! Het bestand met het Stoelenplan: de server leest het bij elke wijziging in, en schrijft het
//! terug als de Regie een Stoel geeft. Alle Kamerleden zijn voorbeeldgegevens.

use std::path::Path;
use std::time::Duration;

use gedeeld::kamer::{Foto, Fractie, Kamerlid};
use gedeeld::stoelenplan::Stoelenplan;
use gedeeld::{BerichtVanServer, GenummerdeStand, Opdracht, Stoel};
use server::{Instellingen, Server};

const SLEUTEL: &str = "proefsleutel";

async fn start(map: &Path, stoelenplan: Option<&Path>) -> Server {
    Server::start(Instellingen {
        adres: "127.0.0.1:0".parse().unwrap(),
        map: map.to_owned(),
        sleutel: SLEUTEL.into(),
        dashboard: None,
        invoer: None,
        stoelenplan: stoelenplan.map(Path::to_owned),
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

async fn wacht_op(server: &Server, past: impl Fn(&GenummerdeStand) -> bool) -> GenummerdeStand {
    let tot = tokio::time::Instant::now() + Duration::from_secs(10);
    loop {
        let s = stand(server).await;
        if past(&s) {
            return s;
        }
        assert!(tokio::time::Instant::now() < tot, "Stand niet binnen 10 s: {s:?}");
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

fn lid(id: &str, achternaam: &str) -> Kamerlid {
    Kamerlid {
        id: id.into(),
        roepnaam: "Proef".into(),
        initialen: "P.".into(),
        tussenvoegsel: None,
        achternaam: achternaam.into(),
        fractie: "rood".into(),
        zetel: format!("z-{id}"),
        fractievoorzitter: false,
        van: "2025-11-12".into(),
        geboortedatum: None,
        geboorteplaats: None,
        woonplaats: None,
        foto: Foto::Geen,
        in_de_kamer_sinds: None,
        kieslijst: None,
    }
}

fn bestand(wie: &str) -> String {
    format!(
        r#"{{ "kamerperiode": "2025", "bron": "proef", "stoelen": [
            {{ "vak": 1, "rij": 1, "nummer": 1, "kamerlid": "{wie}", "naam": "" }} ] }}"#
    )
}

fn op_1_1_1(s: &GenummerdeStand) -> Option<&str> {
    s.stand.stoelenplan.op(Stoel { vak: 1, rij: 1, nummer: 1 })
}

#[tokio::test]
async fn de_server_leest_het_stoelenplan_in_en_schrijft_een_gegeven_stoel_terug() {
    let map = tempfile::tempdir().unwrap();
    let pad = map.path().join("stoelenplan.json");
    std::fs::write(&pad, bestand("a")).unwrap();
    let server = start(map.path(), Some(&pad)).await;
    wacht_op(&server, |s| op_1_1_1(s) == Some("a")).await;

    // de Regie past het bestand aan: de Stand volgt
    std::fs::write(&pad, bestand("b")).unwrap();
    wacht_op(&server, |s| op_1_1_1(s) == Some("b")).await;

    // een Stoel geven komt in het bestand, zodat een volgende aanpassing hem niet kwijtraakt
    let kamer = Opdracht::LeesKamer {
        opgehaald: "nu".into(),
        peildatum: "2026-11-22".into(),
        kamerleden: vec![lid("a", "Aal"), lid("b", "Bes")],
        fracties: vec![Fractie { id: "rood".into(), afkorting: "ROOD".into(), naam: "Rood".into(), zetels: 2 }],
    };
    assert!(matches!(opdracht(&server, &kamer).await, BerichtVanServer::Uitgevoerd { .. }));
    let geef = Opdracht::GeefStoel { kamerlid: "a".into(), stoel: Stoel { vak: 2, rij: 1, nummer: 1 } };
    let antwoord = opdracht(&server, &geef).await;
    assert!(matches!(antwoord, BerichtVanServer::Uitgevoerd { .. }), "{antwoord:?}");
    let terug = Stoelenplan::uit_json(&std::fs::read_to_string(&pad).unwrap()).unwrap();
    assert_eq!(terug.stoel_van("a"), Some(Stoel { vak: 2, rij: 1, nummer: 1 }));
    assert_eq!(terug.stoel_van("b"), Some(Stoel { vak: 1, rij: 1, nummer: 1 }));
    server.stop().await;
}

#[tokio::test]
async fn een_oude_stand_behoudt_het_stoelenplan_en_slaat_het_op_onder_de_nieuwe_naam() {
    let map = tempfile::tempdir().unwrap();
    let pad = map.path().join("stand.json");
    let oud_plan: serde_json::Value = serde_json::from_str(&bestand("a")).unwrap();
    let oud = serde_json::json!({
        "volgnummer": 42,
        "stand": {
            "zaalindeling": oud_plan,
            "stemmingen": { "indeling": "Zaalindeling", "lijst": [] },
            "klaar": {
                "id": 42,
                "versie": 42,
                "klaargezet_door": "Regie",
                "gewijzigd_door": "Regie",
                "graphic": {
                    "sjabloon": "Zetelverdeling",
                    "set": "",
                    "namen": true,
                    "zetels": true,
                    "indeling": "Zaalindeling",
                    "cijfers": {
                        "partijen": [],
                        "set": {
                            "id": "zaalindeling",
                            "soort": "uitslag",
                            "label": "Huidige Kamer",
                            "zetels": { "rood": 1 },
                            "vergrendeld": false,
                            "versie": 0
                        }
                    }
                }
            }
        }
    });
    std::fs::write(&pad, oud.to_string()).unwrap();

    let server = start(map.path(), None).await;
    let geladen = stand(&server).await;
    assert_eq!(op_1_1_1(&geladen), Some("a"));
    let graphic = geladen.stand.klaar.unwrap().graphic;
    let set = graphic.invulling().set.unwrap();
    assert_eq!(graphic.cijfers().unwrap().set(&set).unwrap().zetels_van("rood"), 1);

    let antwoord = opdracht(&server, &Opdracht::VoegStemmingToe { titel: "Proef".into() }).await;
    assert!(matches!(antwoord, BerichtVanServer::Uitgevoerd { .. }), "{antwoord:?}");

    let nieuw: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(pad).unwrap()).unwrap();
    assert_eq!(nieuw["stand"]["stoelenplan"], oud_plan);
    assert!(nieuw["stand"].get("zaalindeling").is_none());
    assert_eq!(nieuw["stand"]["stemmingen"]["indeling"], "Stoelenplan");
    server.stop().await;
}

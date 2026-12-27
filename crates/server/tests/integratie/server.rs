//! De server van buiten bekeken: via WebSocket en HTTP, zoals dashboard, knoppen en Renderers hem gebruiken.

use std::path::Path;
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use gedeeld::cijfers::{Bewerking, Soort};
use gedeeld::volger::{Gebeurtenis, Volger, volg, volg_als};
use gedeeld::{
    Afzender, BerichtAanServer, BerichtVanServer, GenummerdeStand, Graphic, Kaartbeeld, Kaartmodus, Opdracht,
    RendererOpMachine, Rol, Stand, Uitzendmodus,
};
use server::{Instellingen, Server};
use tokio_tungstenite::tungstenite::{self, Message};

const SLEUTEL: &str = "proefsleutel";

async fn start(map: &Path) -> Server {
    Server::start(Instellingen {
        adres: "127.0.0.1:0".parse().unwrap(),
        map: map.to_owned(),
        sleutel: SLEUTEL.into(),
        dashboard: None,
        invoer: None,
        stoelenplan: None,
        open_data: None,
    })
    .await
    .expect("server start")
}

/// Wacht (zonder de runtime te blokkeren) op de eerste Stand van de volger die aan `past` voldoet.
async fn wacht_op_stand(volger: &Volger, past: impl Fn(&GenummerdeStand) -> bool) -> GenummerdeStand {
    let tot = tokio::time::Instant::now() + Duration::from_secs(10);
    loop {
        while let Ok(g) = volger.gebeurtenissen.try_recv() {
            if let Gebeurtenis::Stand(s) = g {
                if past(&s) {
                    return s;
                }
            }
        }
        assert!(tokio::time::Instant::now() < tot, "geen passende Stand binnen 10 s");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

type Ws = tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

/// Verbindt zoals het dashboard: sleutel in de URL, dan Hallo als Werkplek.
async fn dashboard(server: &Server, naam: &str) -> Ws {
    let url = format!("ws://{}/ws?sleutel={SLEUTEL}", server.adres());
    let (mut ws, _) = tokio_tungstenite::connect_async(url).await.expect("verbinden");
    stuur(&mut ws, &BerichtAanServer::Hallo {
        afzender: Afzender::Werkplek { naam: naam.into() },
    })
    .await;
    ws
}

async fn stuur(ws: &mut Ws, b: &BerichtAanServer) {
    ws.send(Message::text(serde_json::to_string(b).unwrap())).await.unwrap();
}

/// Het volgende tekstbericht, zonder de camera.
async fn ontvang(ws: &mut Ws) -> BerichtVanServer {
    loop {
        let m = tokio::time::timeout(Duration::from_secs(10), ws.next())
            .await
            .expect("bericht binnen 10 s")
            .expect("verbinding open")
            .expect("geldig bericht");
        if let Message::Text(t) = m {
            // de camera komt 10 keer per seconde; deze proeven kijken naar de rest
            match serde_json::from_str(&t).expect("bekend bericht") {
                BerichtVanServer::Camera(_) => continue,
                b => return b,
            }
        }
    }
}

/// Een Titelkaart klaarzetten (voorbeeldgegevens).
fn zet_klaar(kop: &str) -> Opdracht {
    Opdracht::ZetKlaar {
        graphic: Graphic::Titelkaart { kop: kop.into(), regel: "Voorbeeldgegevens".into() },
        standpunt: None,
    }
}

/// Het volgende tekstbericht dat geen Stand of Renderers-melding is: het antwoord op een Opdracht.
async fn antwoord(ws: &mut Ws) -> BerichtVanServer {
    loop {
        match ontvang(ws).await {
            BerichtVanServer::Stand(_)
            | BerichtVanServer::Renderers { .. }
            | BerichtVanServer::Bewerkingen { .. } => {}
            b => return b,
        }
    }
}

/// De volgende Stand met minstens dit volgnummer.
async fn stand_vanaf(ws: &mut Ws, volgnummer: u64) -> GenummerdeStand {
    loop {
        if let BerichtVanServer::Stand(s) = ontvang(ws).await {
            if s.volgnummer >= volgnummer {
                return s;
            }
        }
    }
}

fn http() -> reqwest::Client {
    reqwest::Client::new()
}

#[tokio::test]
async fn opdracht_uit_dashboard_geeft_renderer_nieuwe_stand_met_hoger_volgnummer() {
    let map = tempfile::tempdir().unwrap();
    let server = start(map.path()).await;
    let renderer = volg(&server.adres().to_string(), SLEUTEL, Rol::Ether);
    let eerste = wacht_op_stand(&renderer, |_| true).await;

    let mut ws = dashboard(&server, "Regie links").await;
    assert!(matches!(ontvang(&mut ws).await, BerichtVanServer::Stand(_)));
    stuur(&mut ws, &BerichtAanServer::Opdracht { opdracht: zet_klaar("Goedenavond, Den Haag") })
        .await;
    let BerichtVanServer::Uitgevoerd { volgnummer } = antwoord(&mut ws).await else {
        panic!("Opdracht niet uitgevoerd");
    };

    let nieuw = wacht_op_stand(&renderer, |s| s.volgnummer > eerste.volgnummer).await;
    let klaar = nieuw.stand.klaar.expect("Graphic klaar");
    assert_eq!(klaar.klaargezet_door, "Regie links");
    assert_eq!(nieuw.volgnummer, volgnummer);
}

#[tokio::test]
async fn server_weigert_verbinding_zonder_of_met_verkeerde_sleutel() {
    let map = tempfile::tempdir().unwrap();
    let server = start(map.path()).await;
    let a = server.adres();

    for url in [format!("ws://{a}/ws"), format!("ws://{a}/ws?sleutel=fout")] {
        match tokio_tungstenite::connect_async(&url).await {
            Err(tungstenite::Error::Http(r)) => assert_eq!(r.status(), 401, "{url}"),
            anders => panic!("{url} niet geweigerd: {anders:?}"),
        }
    }

    let opdracht = zet_klaar("zonder sleutel");
    let r = http().post(format!("http://{a}/api/opdracht")).json(&opdracht).send().await.unwrap();
    assert_eq!(r.status(), 401);
    let r = http().get(format!("http://{a}/api/stand")).bearer_auth("fout").send().await.unwrap();
    assert_eq!(r.status(), 401);

    let stand: GenummerdeStand = http()
        .get(format!("http://{a}/api/stand"))
        .bearer_auth(SLEUTEL)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(stand.stand, Stand::default());
}

#[tokio::test]
async fn de_svg_kaart_van_de_provincies_staat_achter_de_sleutel() {
    let map = tempfile::tempdir().unwrap();
    let server = start(map.path()).await;
    let a = server.adres();
    let r = http().get(format!("http://{a}/api/kaart")).send().await.unwrap();
    assert_eq!(r.status(), 401);
    let kaart: gedeeld::kaart::Svgkaart =
        http().get(format!("http://{a}/api/kaart")).bearer_auth(SLEUTEL).send().await.unwrap().json().await.unwrap();
    assert_eq!(kaart.provincies.len(), 12);
    assert_eq!(&kaart, gedeeld::kaart::svgkaart());
}

#[tokio::test]
async fn server_start_niet_zonder_sleutel() {
    let map = tempfile::tempdir().unwrap();
    let r = Server::start(Instellingen {
        adres: "127.0.0.1:0".parse().unwrap(),
        map: map.path().to_owned(),
        sleutel: String::new(),
        dashboard: None,
        invoer: None,
        stoelenplan: None,
        open_data: None,
    })
    .await;
    assert!(r.is_err());
}

#[tokio::test]
async fn stand_is_er_nog_na_herstart() {
    let map = tempfile::tempdir().unwrap();
    let server = start(map.path()).await;
    let opdracht = zet_klaar("Na de herstart");
    let r = http()
        .post(format!("http://{}/api/opdracht", server.adres()))
        .bearer_auth(SLEUTEL)
        .json(&opdracht)
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200);
    server.stop().await;

    let server = start(map.path()).await;
    let stand: GenummerdeStand = http()
        .get(format!("http://{}/api/stand", server.adres()))
        .bearer_auth(SLEUTEL)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let klaar = stand.stand.klaar.expect("Graphic klaar na herstart");
    assert_eq!(klaar.graphic, Graphic::Titelkaart { kop: "Na de herstart".into(), regel: "Voorbeeldgegevens".into() });
    assert_eq!(stand.volgnummer, 1);
}

#[tokio::test]
async fn logboek_bewaart_tijd_afzender_en_opdracht() {
    let map = tempfile::tempdir().unwrap();
    let server = start(map.path()).await;
    let opdracht = zet_klaar("Uit de Stream Deck");
    http()
        .post(format!("http://{}/api/opdracht", server.adres()))
        .bearer_auth(SLEUTEL)
        .header("x-afzender", "Stream Deck")
        .json(&opdracht)
        .send()
        .await
        .unwrap();
    let mut ws = dashboard(&server, "Regie rechts").await;
    ontvang(&mut ws).await;
    stuur(&mut ws, &BerichtAanServer::Opdracht { opdracht: zet_klaar(&"x".repeat(gedeeld::MAX_KOP + 1)) })
        .await;
    assert!(matches!(antwoord(&mut ws).await, BerichtVanServer::Geweigerd { .. }));
    server.stop().await;

    let logboek = std::fs::read_to_string(map.path().join("logboek.jsonl")).unwrap();
    let regels: Vec<serde_json::Value> =
        logboek.lines().map(|r| serde_json::from_str(r).unwrap()).collect();
    assert_eq!(regels.len(), 2);

    let knop = &regels[0];
    assert_eq!(knop["afzender"], serde_json::json!({ "soort": "Knop", "naam": "Stream Deck" }));
    assert_eq!(knop["opdracht"], serde_json::to_value(&opdracht).unwrap());
    assert_eq!(knop["volgnummer"], 1);
    let tijd: jiff::Timestamp = knop["tijd"].as_str().unwrap().parse().unwrap();
    assert!(jiff::Timestamp::now().duration_since(tijd).as_secs().abs() < 60);

    let geweigerd = &regels[1];
    assert_eq!(geweigerd["afzender"], serde_json::json!({ "soort": "Werkplek", "naam": "Regie rechts" }));
    assert!(geweigerd["geweigerd"].is_string());
}

#[tokio::test]
async fn server_weigert_renderer_met_andere_versie() {
    let map = tempfile::tempdir().unwrap();
    let server = start(map.path()).await;
    let url = format!("ws://{}/ws?sleutel={SLEUTEL}", server.adres());
    let (mut ws, _) = tokio_tungstenite::connect_async(url).await.unwrap();
    stuur(&mut ws, &BerichtAanServer::Hallo {
        afzender: Afzender::Renderer {
            rol: Rol::Reserve,
            versie: "0.0.0-anders".into(),
            machine: "studio-reserve".into(),
        },
    })
    .await;
    assert!(matches!(ontvang(&mut ws).await, BerichtVanServer::Geweigerd { .. }));
}

#[tokio::test]
async fn toon_weigert_na_wijziging_door_een_andere_werkplek_en_slaagt_daarna() {
    let map = tempfile::tempdir().unwrap();
    let server = start(map.path()).await;
    let ether = volg(&server.adres().to_string(), SLEUTEL, Rol::Ether);
    let mut regie = dashboard(&server, "Regie").await;
    let mut rechts = dashboard(&server, "Regie rechts").await;

    stuur(&mut regie, &BerichtAanServer::Opdracht { opdracht: zet_klaar("De Uitslagavond") }).await;
    let BerichtVanServer::Uitgevoerd { volgnummer } = antwoord(&mut regie).await else {
        panic!("klaarzetten mislukt");
    };
    let gezien = stand_vanaf(&mut regie, volgnummer).await.stand.klaar.unwrap();

    let wijziging = Opdracht::WijzigKlaar {
        id: gezien.id,
        graphic: Graphic::Titelkaart { kop: "Uitslagavond 2025".into(), regel: "Voorbeeldgegevens".into() },
        standpunt: None,
    };
    stuur(&mut rechts, &BerichtAanServer::Opdracht { opdracht: wijziging }).await;
    let BerichtVanServer::Uitgevoerd { volgnummer: _ } = antwoord(&mut rechts).await else {
        panic!("wijzigen mislukt");
    };

    // De Regie drukt op Toon met de versie die zijn scherm liet zien: die is al veranderd.
    stuur(&mut regie, &BerichtAanServer::Opdracht { opdracht: Opdracht::Toon { versie: Some(gezien.versie) } })
        .await;
    assert_eq!(antwoord(&mut regie).await, BerichtVanServer::Geweigerd { reden: "gewijzigd door Regie rechts".into() });

    // Zijn scherm toont nu de nieuwe versie; daarmee slaagt Toon.
    let nu: GenummerdeStand = http()
        .get(format!("http://{}/api/stand", server.adres()))
        .bearer_auth(SLEUTEL)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let nu = nu.stand.klaar.unwrap();
    assert_eq!(nu.gewijzigd_door, "Regie rechts");
    stuur(&mut regie, &BerichtAanServer::Opdracht { opdracht: Opdracht::Toon { versie: Some(nu.versie) } })
        .await;
    let BerichtVanServer::Uitgevoerd { volgnummer } = antwoord(&mut regie).await else {
        panic!("Toon mislukt na de nieuwe versie");
    };

    let in_de_ether = wacht_op_stand(&ether, |s| s.volgnummer >= volgnummer).await;
    let graphic = in_de_ether.stand.ether.expect("Graphic in de Ether");
    assert_eq!(graphic.graphic, nu.graphic);
    assert_eq!(graphic.getoond_door, "Regie");
}

/// De Stand zoals de server hem nu heeft, via HTTP.
async fn huidige_stand(server: &Server) -> Stand {
    let s: GenummerdeStand = http()
        .get(format!("http://{}/api/stand", server.adres()))
        .bearer_auth(SLEUTEL)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    s.stand
}

/// Verbindt zoals de tablet van de Presentator op /tablet.
async fn tablet(server: &Server) -> Ws {
    let url = format!("ws://{}/ws?sleutel={SLEUTEL}", server.adres());
    let (mut ws, _) = tokio_tungstenite::connect_async(url).await.expect("verbinden");
    stuur(&mut ws, &BerichtAanServer::Hallo { afzender: Afzender::Tablet { naam: "Tablet".into() } }).await;
    ws
}

#[tokio::test]
async fn de_tablet_zet_alleen_klaar_en_toon_van_de_regie_weigert_daarna_met_gewijzigd_door_tablet() {
    let map = tempfile::tempdir().unwrap();
    let server = start(map.path()).await;
    let mut regie = dashboard(&server, "Regie").await;
    let mut tablet = tablet(&server).await;

    // De Regie bewaart een Preset, zet hem op de tablet en zet zelf iets anders klaar (voorbeeldgegevens).
    let preset = Opdracht::BewaarPreset {
        graphic: Graphic::Titelkaart { kop: "Van de tablet".into(), regel: "Voorbeeldgegevens".into() },
        standpunt: None,
    };
    for opdracht in [preset, Opdracht::ZetPresetOpTablet { nummer: 1, aan: true }, zet_klaar("De Uitslagavond")] {
        stuur(&mut regie, &BerichtAanServer::Opdracht { opdracht }).await;
        assert!(matches!(antwoord(&mut regie).await, BerichtVanServer::Uitgevoerd { .. }), "Regie geweigerd");
    }
    let gezien = huidige_stand(&server).await.klaar.unwrap();

    // De tablet kan niet tonen, alleen klaarzetten.
    stuur(&mut tablet, &BerichtAanServer::Opdracht { opdracht: Opdracht::Toon { versie: Some(gezien.versie) } }).await;
    assert_eq!(
        antwoord(&mut tablet).await,
        BerichtVanServer::Geweigerd { reden: "de tablet zet alleen klaar: de Regie zet het in de Ether".into() }
    );
    stuur(&mut tablet, &BerichtAanServer::Opdracht { opdracht: Opdracht::ZetPresetKlaar { nummer: 1 } }).await;
    assert!(matches!(antwoord(&mut tablet).await, BerichtVanServer::Uitgevoerd { .. }), "tablet kon niet klaarzetten");

    // De Regie drukt op Toon met wat zijn scherm liet zien: dat is niet meer wat klaarstaat.
    stuur(&mut regie, &BerichtAanServer::Opdracht { opdracht: Opdracht::Toon { versie: Some(gezien.versie) } }).await;
    assert_eq!(antwoord(&mut regie).await, BerichtVanServer::Geweigerd { reden: "gewijzigd door Tablet".into() });

    let nu = huidige_stand(&server).await;
    assert!(nu.ether.is_none(), "niets in de Ether");
    let klaar = nu.klaar.unwrap();
    assert_eq!(klaar.klaargezet_door, "Tablet");
    stuur(&mut regie, &BerichtAanServer::Opdracht { opdracht: Opdracht::Toon { versie: Some(klaar.versie) } }).await;
    assert!(matches!(antwoord(&mut regie).await, BerichtVanServer::Uitgevoerd { .. }), "met de nieuwe versie toont de Regie");

    // Het logboek noemt de tablet als afzender, ook van de weigering.
    let logboek = std::fs::read_to_string(map.path().join("logboek.jsonl")).unwrap();
    assert!(logboek.lines().any(|r| r.contains(r#""soort":"Tablet""#) && r.contains("de tablet zet alleen klaar")), "{logboek}");
}

#[tokio::test]
async fn de_tablet_zet_in_provinciale_staten_de_kaart_klaar_maar_toont_niets() {
    let map = tempfile::tempdir().unwrap();
    let server = start(map.path()).await;
    let mut regie = dashboard(&server, "Regie").await;
    let mut tablet = tablet(&server).await;
    stuur(&mut regie, &BerichtAanServer::Opdracht {
        opdracht: Opdracht::ZetUitzendmodus { modus: Uitzendmodus::ProvincialeStaten },
    })
    .await;
    assert!(matches!(antwoord(&mut regie).await, BerichtVanServer::Uitgevoerd { .. }), "Regie geweigerd");
    let voor = huidige_stand(&server).await;

    // Utrecht met de Provincies die binnen zijn: alleen het Voorbeeld verandert.
    let binnen = Kaartbeeld { modus: Kaartmodus::Binnen, ..Default::default() };
    let kaart = Opdracht::ZetKaartKlaar { standpunt: "kaart-PV26".into(), kaartbeeld: binnen.clone() };
    stuur(&mut tablet, &BerichtAanServer::Opdracht { opdracht: kaart }).await;
    assert!(matches!(antwoord(&mut tablet).await, BerichtVanServer::Uitgevoerd { .. }), "tablet kon de Kaart niet klaarzetten");
    let nu = huidige_stand(&server).await;
    assert_eq!(nu.camera.klaar_standpunt.as_deref(), Some("kaart-PV26"));
    assert_eq!(nu.klaar_kaartbeeld, Some(binnen.clone()));
    assert_eq!((nu.ether, nu.ether_kaartbeeld, nu.camera.standpunt), (voor.ether, voor.ether_kaartbeeld, voor.camera.standpunt));

    // Take en de losse opdrachten van de Regie blijven geweigerd.
    for opdracht in [
        Opdracht::Toon { versie: None },
        Opdracht::ZetCameraKlaar { letter: Some("kaart-NL".into()) },
        Opdracht::ZetKaartbeeldDirect { kaartbeeld: Some(binnen.clone()) },
    ] {
        stuur(&mut tablet, &BerichtAanServer::Opdracht { opdracht }).await;
        assert_eq!(
            antwoord(&mut tablet).await,
            BerichtVanServer::Geweigerd { reden: "de tablet zet alleen klaar: de Regie zet het in de Ether".into() }
        );
    }
    // Herstel Kabinet in de Meerderheidsbouwer mag wel.
    stuur(&mut tablet, &BerichtAanServer::Opdracht { opdracht: Opdracht::HerstelKabinet }).await;
    assert!(matches!(antwoord(&mut tablet).await, BerichtVanServer::Uitgevoerd { .. }), "Herstel Kabinet geweigerd");

    // De Regie drukt op Take: de Kaart gaat de Ether in.
    stuur(&mut regie, &BerichtAanServer::Opdracht { opdracht: Opdracht::Toon { versie: None } }).await;
    assert!(matches!(antwoord(&mut regie).await, BerichtVanServer::Uitgevoerd { .. }), "Take van de Regie geweigerd");
    let na = huidige_stand(&server).await;
    assert_eq!(na.ether_kaartbeeld, Some(binnen));
    assert_eq!(na.camera.standpunt, "kaart-PV26");
}

/// Verbindt zoals de Renderer met rol Voorbeeld.
async fn voorbeeld_renderer(server: &Server) -> Ws {
    let url = format!("ws://{}/ws?sleutel={SLEUTEL}", server.adres());
    let (mut ws, _) = tokio_tungstenite::connect_async(url).await.unwrap();
    stuur(&mut ws, &BerichtAanServer::Hallo {
        afzender: Afzender::Renderer {
            rol: Rol::Voorbeeld,
            versie: gedeeld::VERSIE.into(),
            machine: "regie-pc".into(),
        },
    })
    .await;
    ws
}

/// Het volgende binaire bericht: een klein beeld.
async fn beeld(ws: &mut Ws) -> Vec<u8> {
    loop {
        let m = tokio::time::timeout(Duration::from_secs(10), ws.next())
            .await
            .expect("beeld binnen 10 s")
            .expect("verbinding open")
            .expect("geldig bericht");
        if let Message::Binary(b) = m {
            return b.to_vec();
        }
    }
}

#[tokio::test]
async fn kleine_beelden_van_het_voorbeeld_gaan_naar_elke_werkplek() {
    use gedeeld::Monitor;
    let map = tempfile::tempdir().unwrap();
    let server = start(map.path()).await;
    let mut regie = dashboard(&server, "Regie").await;
    let mut voorbeeld = voorbeeld_renderer(&server).await;
    ontvang(&mut voorbeeld).await;

    let mut ether_beeld = vec![Monitor::Ether.byte()];
    ether_beeld.extend_from_slice(b"\xff\xd8 een JPEG");
    voorbeeld.send(Message::binary(ether_beeld.clone())).await.unwrap();
    assert_eq!(beeld(&mut regie).await, ether_beeld);

    // Een Werkplek die later opent, krijgt meteen het laatste beeld.
    let mut later = dashboard(&server, "Invoer").await;
    assert_eq!(beeld(&mut later).await, ether_beeld);

    // Een Werkplek kan geen beelden sturen.
    regie.send(Message::binary(vec![Monitor::Voorbeeld.byte(), 1, 2, 3])).await.unwrap();
    assert!(matches!(antwoord(&mut regie).await, BerichtVanServer::Geweigerd { .. }));

    // Het beeld van de Videowand gaat mee voor de Videowand-lade.
    let mut wand_beeld = vec![Monitor::Videowand.byte()];
    wand_beeld.extend_from_slice(b"\xff\xd8 de wand");
    voorbeeld.send(Message::binary(wand_beeld.clone())).await.unwrap();
    assert_eq!(beeld(&mut regie).await, wand_beeld);

    // Valt het Voorbeeld weg, dan krijgt elke Werkplek "geen beeld" (alleen de byte).
    drop(voorbeeld);
    let mut leeg = Vec::new();
    while leeg.len() < 3 {
        let b = beeld(&mut later).await;
        if b.len() == 1 {
            leeg.push(b);
        }
    }
    leeg.sort();
    assert_eq!(leeg, vec![vec![Monitor::Voorbeeld.byte()], vec![Monitor::Ether.byte()], vec![Monitor::Videowand.byte()]]);
}

/// De volgende melding over de Renderers die aan `past` voldoet.
async fn renderers(
    ws: &mut Ws,
    past: impl Fn(&[RendererOpMachine], &[RendererOpMachine]) -> bool,
) -> (Vec<RendererOpMachine>, Vec<RendererOpMachine>) {
    loop {
        if let BerichtVanServer::Renderers { verbonden, geweigerd, .. } = ontvang(ws).await {
            if past(&verbonden, &geweigerd) {
                return (verbonden, geweigerd);
            }
        }
    }
}

#[tokio::test]
async fn werkplek_ziet_welke_renderers_verbonden_zijn_met_machine_en_versie() {
    let map = tempfile::tempdir().unwrap();
    let server = start(map.path()).await;
    let mut regie = dashboard(&server, "Regie").await;

    renderers(&mut regie, |v, _| v.is_empty()).await;
    let ether = volg_als(&server.adres().to_string(), SLEUTEL, Rol::Ether, gedeeld::VERSIE, "studio-ether");
    let (verbonden, _) = renderers(&mut regie, |v, _| !v.is_empty()).await;
    assert_eq!(
        verbonden,
        vec![RendererOpMachine { rol: Rol::Ether, machine: "studio-ether".into(), versie: gedeeld::VERSIE.into(), tracking: None }]
    );
    drop(ether);
    renderers(&mut regie, |v, _| v.is_empty()).await;
}

#[tokio::test]
async fn werkplek_ziet_welke_machine_met_een_andere_versie_geweigerd_is() {
    let map = tempfile::tempdir().unwrap();
    let server = start(map.path()).await;
    let mut regie = dashboard(&server, "Regie").await;
    let BerichtVanServer::Renderers { versie, .. } = antwoord_of_renderers(&mut regie).await else {
        unreachable!()
    };
    assert_eq!(versie, gedeeld::VERSIE);

    let oud = volg_als(&server.adres().to_string(), SLEUTEL, Rol::Reserve, "0.0.9+oud", "studio-reserve");
    let reden = wacht_op(&oud, |g| match g {
        Gebeurtenis::Geweigerd(r) => Some(r.clone()),
        _ => None,
    })
    .await;
    assert!(reden.contains("0.0.9+oud") && reden.contains(gedeeld::VERSIE), "{reden}");
    let (verbonden, geweigerd) = renderers(&mut regie, |_, g| !g.is_empty()).await;
    assert!(verbonden.is_empty(), "een geweigerde Renderer telt niet als verbonden");
    assert_eq!(
        geweigerd,
        vec![RendererOpMachine { rol: Rol::Reserve, machine: "studio-reserve".into(), versie: "0.0.9+oud".into(), tracking: None }]
    );
    // de Renderer blijft het proberen; zolang hij dat doet blijft hij in de lijst, ook na de
    // bewaartijd van een weigering
    tokio::time::sleep(server::WEIGERING_BLIJFT + Duration::from_secs(1)).await;
    let mut later = dashboard(&server, "Later").await;
    let (_, geweigerd) = renderers(&mut later, |_, _| true).await;
    assert_eq!(geweigerd.len(), 1, "een Renderer die het blijft proberen staat er nog");

    // Staat hij uit, dan verdwijnt hij na de bewaartijd uit de lijst.
    drop(oud);
    renderers(&mut regie, |_, g| g.is_empty()).await;
}

/// De eerste melding over de Renderers.
async fn antwoord_of_renderers(ws: &mut Ws) -> BerichtVanServer {
    loop {
        if let b @ BerichtVanServer::Renderers { .. } = ontvang(ws).await {
            return b;
        }
    }
}

/// Wacht (zonder de runtime te blokkeren) op een gebeurtenis van de volger waar `past` iets uit haalt.
async fn wacht_op<T>(volger: &Volger, past: impl Fn(&Gebeurtenis) -> Option<T>) -> T {
    let tot = tokio::time::Instant::now() + Duration::from_secs(10);
    loop {
        while let Ok(g) = volger.gebeurtenissen.try_recv() {
            if let Some(t) = past(&g) {
                return t;
            }
        }
        assert!(tokio::time::Instant::now() < tot, "geen passende gebeurtenis binnen 10 s");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

async fn start_op(map: &Path, adres: std::net::SocketAddr) -> Server {
    Server::start(Instellingen {
        adres,
        map: map.to_owned(),
        sleutel: SLEUTEL.into(),
        dashboard: None,
        invoer: None,
        stoelenplan: None,
        open_data: None,
    })
    .await
    .expect("server start")
}

/// Zet een Titelkaart in de Ether (voorbeeldgegevens) en geeft het volgnummer.
async fn toon_titelkaart(server: &Server, kop: &str) -> u64 {
    let mut regie = dashboard(server, "Regie").await;
    voer_uit(&mut regie, zet_klaar(kop)).await;
    voer_uit(&mut regie, Opdracht::Toon { versie: None }).await
}

#[tokio::test]
async fn renderer_houdt_de_stand_vast_als_de_server_wegvalt_en_verbindt_weer_als_hij_terugkomt() {
    let map = tempfile::tempdir().unwrap();
    let server = start(map.path()).await;
    let adres = server.adres();
    let ether = volg(&adres.to_string(), SLEUTEL, Rol::Ether);
    let volgnummer = toon_titelkaart(&server, "Voor de storing").await;
    let voor = wacht_op_stand(&ether, |s| s.volgnummer >= volgnummer).await;

    server.stop().await;
    wacht_op(&ether, |g| matches!(g, Gebeurtenis::Verbroken(_)).then_some(())).await;

    // De server komt terug op hetzelfde adres en leest de Stand van schijf; de Renderer verbindt
    // uit zichzelf opnieuw en krijgt dezelfde Stand, dus er verandert niets in beeld.
    let server = start_op(map.path(), adres).await;
    wacht_op(&ether, |g| matches!(g, Gebeurtenis::Verbonden).then_some(())).await;
    let na = wacht_op_stand(&ether, |_| true).await;
    assert_eq!(na, voor);
    assert!(na.stand.ether.is_some());

    // En hij volgt weer: een nieuwe wijziging komt binnen.
    let mut regie = dashboard(&server, "Regie").await;
    let nieuw = voer_uit(&mut regie, Opdracht::UitBeeld).await;
    let s = wacht_op_stand(&ether, |s| s.volgnummer >= nieuw).await;
    assert!(s.stand.ether.is_none());
}

#[tokio::test]
async fn een_herstarte_renderer_krijgt_meteen_de_hele_stand_met_de_graphic_in_de_ether() {
    let map = tempfile::tempdir().unwrap();
    let server = start(map.path()).await;
    let adres = server.adres().to_string();
    let ether = volg(&adres, SLEUTEL, Rol::Ether);
    let volgnummer = toon_titelkaart(&server, "Al in beeld").await;
    let bij_de_ether = wacht_op_stand(&ether, |s| s.volgnummer >= volgnummer).await;

    // De Reserve start halverwege: de eerste Stand die hij krijgt is meteen de hele Stand.
    let reserve = volg(&adres, SLEUTEL, Rol::Reserve);
    let eerste = wacht_op(&reserve, |g| match g {
        Gebeurtenis::Stand(s) => Some(s.clone()),
        _ => None,
    })
    .await;
    assert_eq!(eerste, bij_de_ether);
    assert!(eerste.stand.ether.is_some());
}

/// Verzamelt een tijd lang de camerabeelden van een volger, op tiknummer.
fn camerabeelden(volger: &Volger, in_: &mut std::collections::BTreeMap<u64, gedeeld::camera::Camerabeeld>) {
    while let Ok(g) = volger.gebeurtenissen.try_recv() {
        if let Gebeurtenis::Camera { beeld: c, .. } = g {
            in_.insert(c.tik, c);
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn twee_renderers_krijgen_dezelfde_reeks_camerastanden() {
    use std::collections::BTreeMap;
    let map = tempfile::tempdir().unwrap();
    let server = start(map.path()).await;
    let adres = server.adres().to_string();
    let ether = volg(&adres, SLEUTEL, Rol::Ether);
    let reserve = volg(&adres, SLEUTEL, Rol::Reserve);
    let begin = wacht_op_stand(&ether, |_| true).await;
    wacht_op_stand(&reserve, |_| true).await;

    // de Regie stuurt de camera van Totaal (A) naar Bovenaf (G): een overgang van 2 s
    let antwoord = http()
        .post(format!("http://{adres}/api/opdracht"))
        .bearer_auth(SLEUTEL)
        .json(&Opdracht::KiesStandpunt { letter: "G".into(), knip: false })
        .send()
        .await
        .unwrap();
    assert!(antwoord.status().is_success());

    let (mut e, mut r) = (BTreeMap::new(), BTreeMap::new());
    let tot = tokio::time::Instant::now() + Duration::from_secs(3);
    while tokio::time::Instant::now() < tot {
        camerabeelden(&ether, &mut e);
        camerabeelden(&reserve, &mut r);
        tokio::time::sleep(Duration::from_millis(20)).await;
    }

    for (naam, reeks) in [("Ether", &e), ("Reserve", &r)] {
        let (eerste, laatste) = (*reeks.keys().next().unwrap(), *reeks.keys().last().unwrap());
        assert_eq!(laatste - eerste + 1, reeks.len() as u64, "{naam} mist tikken");
        assert!(reeks.len() >= 250, "{naam}: {} beelden in 3 s", reeks.len());
    }
    let samen: Vec<u64> = e.keys().filter(|t| r.contains_key(t)).copied().collect();
    assert!(samen.len() >= 250, "{} gedeelde tikken", samen.len());
    for t in &samen {
        assert_eq!(e[t], r[t], "tik {t} verschilt tussen Ether en Reserve");
    }
    // de reeks laat de overgang zien: van A naar G
    let a = begin.stand.standpunt("A").unwrap().stand;
    let g = begin.stand.standpunt("G").unwrap().stand;
    let posities: Vec<[f32; 3]> = samen.iter().map(|t| e[t].ether.stand.positie).collect();
    assert_eq!(posities.first(), Some(&a.positie));
    assert_eq!(e[samen.last().unwrap()].ether.stand, g);
    let tussen = posities.iter().filter(|p| **p != a.positie && **p != g.positie).count();
    assert!((150..=210).contains(&tussen), "{tussen} tikken onderweg, verwacht ongeveer 200");
}

/// Voert een Opdracht uit vanaf deze Werkplek en geeft het volgnummer.
async fn voer_uit(ws: &mut Ws, opdracht: Opdracht) -> u64 {
    stuur(ws, &BerichtAanServer::Opdracht { opdracht }).await;
    match antwoord(ws).await {
        BerichtVanServer::Uitgevoerd { volgnummer } => volgnummer,
        b => panic!("niet uitgevoerd: {b:?}"),
    }
}

/// De volgende melding over welke sets de andere Werkplekken open hebben, die aan `past` voldoet.
async fn bewerkingen(ws: &mut Ws, past: impl Fn(&[Bewerking]) -> bool) -> Vec<Bewerking> {
    loop {
        if let BerichtVanServer::Bewerkingen { open } = ontvang(ws).await {
            if past(&open) {
                return open;
            }
        }
    }
}

fn zetels(ws_stand: &GenummerdeStand, partij: &str) -> u32 {
    ws_stand.stand.cijfers.set("exitpoll").unwrap().zetels_van(partij)
}

#[tokio::test]
async fn twee_werkplekken_bewerken_dezelfde_set_per_vakje_telt_de_laatste_wijziging() {
    let map = tempfile::tempdir().unwrap();
    let server = start(map.path()).await;
    let mut regie = dashboard(&server, "Regie").await;
    let mut invoer = dashboard(&server, "Invoer").await;

    // Voorbeeldgegevens: drie Partijen en een lege Exitpoll.
    for (naam, kort) in [("Alfa Partij", "ALFA"), ("Beta Unie", "BETA"), ("Gamma Lijst", "GAM")] {
        let o = Opdracht::VoegPartijToe { naam: naam.into(), kort: kort.into(), kleur: None, logo: None, fractie_zonder_lijst: false, doet_mee_in: None };
        voer_uit(&mut regie, o).await;
    }
    voer_uit(&mut regie, Opdracht::MaakSet { setsoort: Soort::Exitpoll, label: "Exitpoll".into(), onderdeel: None }).await;

    // Allebei openen ze de Exitpoll. Elk scherm ziet dat de ander hem open heeft; niets gaat op slot.
    stuur(&mut regie, &BerichtAanServer::Bewerk { set: Some("exitpoll".into()) }).await;
    stuur(&mut invoer, &BerichtAanServer::Bewerk { set: Some("exitpoll".into()) }).await;
    let bij_regie = bewerkingen(&mut regie, |b| !b.is_empty()).await;
    assert_eq!(bij_regie, [Bewerking { werkplek: "Invoer".into(), set: "exitpoll".into() }]);
    let bij_invoer = bewerkingen(&mut invoer, |b| !b.is_empty()).await;
    assert_eq!(bij_invoer, [Bewerking { werkplek: "Regie".into(), set: "exitpoll".into() }]);

    // Verschillende vakjes: allebei gaan door.
    let zet = |partij: &str, zetels: u16| Opdracht::ZetZetels { set: "exitpoll".into(), partij: partij.into(), zetels };
    voer_uit(&mut regie, zet("alfa", 30)).await;
    voer_uit(&mut invoer, zet("beta", 20)).await;
    // Hetzelfde vakje: de laatste wijziging telt.
    voer_uit(&mut regie, zet("gam", 10)).await;
    let laatste = voer_uit(&mut invoer, zet("gam", 12)).await;

    for ws in [&mut regie, &mut invoer] {
        let s = stand_vanaf(ws, laatste).await;
        assert_eq!((zetels(&s, "alfa"), zetels(&s, "beta"), zetels(&s, "gam")), (30, 20, 12));
    }

    // Invoer sluit de set (of valt weg): de Regie ziet niemand meer bewerken.
    stuur(&mut invoer, &BerichtAanServer::Bewerk { set: None }).await;
    bewerkingen(&mut regie, |b| b.is_empty()).await;
    stuur(&mut invoer, &BerichtAanServer::Bewerk { set: Some("exitpoll".into()) }).await;
    bewerkingen(&mut regie, |b| !b.is_empty()).await;
    drop(invoer);
    bewerkingen(&mut regie, |b| b.is_empty()).await;
}

#[tokio::test]
async fn uitzendmodus_wordt_geblokkeerd_in_de_ether_en_herstelt_na_herstart() {
    let map = tempfile::tempdir().unwrap();
    let server = start(map.path()).await;
    let url = format!("http://{}/api/opdracht", server.adres());
    let client = http();
    for opdracht in [zet_klaar("Uitslagavond"), Opdracht::Toon { versie: None }] {
        client.post(&url).bearer_auth(SLEUTEL).json(&opdracht).send().await.unwrap().error_for_status().unwrap();
    }
    let ps = Opdracht::ZetUitzendmodus { modus: gedeeld::Uitzendmodus::ProvincialeStaten };
    let geweigerd = client.post(&url).bearer_auth(SLEUTEL).json(&ps).send().await.unwrap();
    assert_eq!(geweigerd.status().as_u16(), 422);
    assert!(matches!(geweigerd.json::<BerichtVanServer>().await.unwrap(),
        BerichtVanServer::Geweigerd { reden } if reden.contains("Ether")));
    for opdracht in [Opdracht::UitBeeld, ps] {
        client.post(&url).bearer_auth(SLEUTEL).json(&opdracht).send().await.unwrap().error_for_status().unwrap();
    }
    server.stop().await;

    let server = start(map.path()).await;
    let stand = client.get(format!("http://{}/api/stand", server.adres()))
        .bearer_auth(SLEUTEL).send().await.unwrap().json::<GenummerdeStand>().await.unwrap().stand;
    assert_eq!(stand.uitzendmodus, gedeeld::Uitzendmodus::ProvincialeStaten);
    assert_eq!(stand.zaalplattegrond.unwrap().stoelen.len(), 75);
    assert_eq!(stand.standpunten[0], gedeeld::zaalprofiel::eerste_kamer_proef().standpunten[0]);
    server.stop().await;
}

// ======================= de Videowand (#74) =======================

/// Zet de server in Provinciale Staten via een Werkplek en geeft die Werkplek terug.
async fn regie_in_ps(server: &Server) -> Ws {
    let mut regie = dashboard(server, "Regie").await;
    voer_uit(&mut regie, Opdracht::ZetUitzendmodus { modus: Uitzendmodus::ProvincialeStaten }).await;
    regie
}

fn videowand(server: &Server) -> Volger {
    volg_als(&server.adres().to_string(), SLEUTEL, Rol::Videowand, gedeeld::VERSIE, "wand-pc")
}

fn tik(provincie: Option<gedeeld::onderdeel::Onderdeel>) -> Opdracht {
    Opdracht::TikVideowandProvincie { provincie }
}

#[tokio::test]
async fn de_videowand_meldt_zich_als_eigen_rol_en_stuurt_elke_tik_als_opdracht() {
    let map = tempfile::tempdir().unwrap();
    let server = start(map.path()).await;
    let mut regie = regie_in_ps(&server).await;
    let voor = huidige_stand(&server).await;

    let wand = videowand(&server);
    let (verbonden, _) = renderers(&mut regie, |v, _| v.iter().any(|r| r.rol == Rol::Videowand)).await;
    assert_eq!(
        verbonden,
        vec![RendererOpMachine { rol: Rol::Videowand, machine: "wand-pc".into(), versie: gedeeld::VERSIE.into(), tracking: None }]
    );
    wacht_op(&wand, |g| matches!(g, Gebeurtenis::Verbonden).then_some(())).await;

    wand.opdrachtzender().stuur(tik(Some(gedeeld::onderdeel::Onderdeel::PV26)));
    let volgnummer = wacht_op(&wand, |g| match g {
        Gebeurtenis::Uitgevoerd(v) => Some(*v),
        Gebeurtenis::Weigering(r) => panic!("geweigerd: {r}"),
        _ => None,
    })
    .await;
    let s = wacht_op_stand(&wand, |s| s.volgnummer >= volgnummer).await;
    assert_eq!(s.stand.videowand.standpunt, "kaart-PV26");
    assert_eq!(s.stand.videowand.sinds, volgnummer);
    // de hoofd-Ether en het Voorbeeld blijven zoals ze waren
    assert_eq!((&s.stand.ether, &s.stand.klaar, &s.stand.camera.standpunt), (&voor.ether, &voor.klaar, &voor.camera.standpunt));

    // De wand stuurt alleen aanraking.
    wand.opdrachtzender().stuur(Opdracht::VergrendelVideowand { aan: false });
    let reden = wacht_op(&wand, |g| match g {
        Gebeurtenis::Weigering(r) => Some(r.clone()),
        _ => None,
    })
    .await;
    assert_eq!(reden, "de Videowand stuurt alleen aanraking");

    // Het logboek noemt de Videowand als afzender.
    let logboek = std::fs::read_to_string(map.path().join("logboek.jsonl")).unwrap();
    assert!(
        logboek.lines().any(|r| r.contains(r#""rol":"Videowand""#) && r.contains("TikVideowandProvincie")),
        "{logboek}"
    );
}

#[tokio::test]
async fn een_vergrendelde_videowand_weigert_tikken_terwijl_de_regie_doorgaat() {
    let map = tempfile::tempdir().unwrap();
    let server = start(map.path()).await;
    let mut regie = regie_in_ps(&server).await;
    let wand = videowand(&server);
    wacht_op(&wand, |g| matches!(g, Gebeurtenis::Verbonden).then_some(())).await;

    voer_uit(&mut regie, Opdracht::VergrendelVideowand { aan: true }).await;
    wand.opdrachtzender().stuur(tik(Some(gedeeld::onderdeel::Onderdeel::PV20)));
    let reden = wacht_op(&wand, |g| match g {
        Gebeurtenis::Weigering(r) => Some(r.clone()),
        Gebeurtenis::Uitgevoerd(_) => panic!("een vergrendelde wand mag niet tikken"),
        _ => None,
    })
    .await;
    assert_eq!(reden, "de Regie heeft de aanraking van de Videowand vergrendeld");
    assert_eq!(huidige_stand(&server).await.videowand.standpunt, "kaart-NL");

    // De Regie stuurt de wand gewoon aan: een Provincie, en dan Meerderheid.
    voer_uit(&mut regie, tik(Some(gedeeld::onderdeel::Onderdeel::PV20))).await;
    voer_uit(&mut regie, Opdracht::ZetVideowandStand { stand: gedeeld::videowand::Wandstand::Meerderheid }).await;
    let nu = huidige_stand(&server).await.videowand;
    assert_eq!((nu.standpunt.as_str(), nu.stand), ("kaart-PV20", gedeeld::videowand::Wandstand::Meerderheid));
    assert!(nu.aanraking_vergrendeld);

    // Vrijgegeven tikt de wand weer.
    voer_uit(&mut regie, Opdracht::VergrendelVideowand { aan: false }).await;
    wand.opdrachtzender().stuur(Opdracht::TikVideowandHerstelKabinet);
    wacht_op(&wand, |g| match g {
        Gebeurtenis::Uitgevoerd(v) => Some(*v),
        Gebeurtenis::Weigering(r) => panic!("geweigerd: {r}"),
        _ => None,
    })
    .await;
}

#[tokio::test]
async fn de_videowand_herstelt_na_een_herstart_meteen_naar_de_laatste_stand() {
    let map = tempfile::tempdir().unwrap();
    let server = start(map.path()).await;
    let adres = server.adres();
    let mut regie = regie_in_ps(&server).await;
    voer_uit(&mut regie, tik(Some(gedeeld::onderdeel::Onderdeel::PV26))).await;
    voer_uit(
        &mut regie,
        Opdracht::TikVideowandKaartmodus { modus: Kaartmodus::Binnen },
    )
    .await;
    let laatste = voer_uit(&mut regie, Opdracht::VergrendelVideowand { aan: true }).await;
    let wand = huidige_stand(&server).await.videowand;
    drop(regie);

    // De server start opnieuw en leest de Stand van schijf.
    server.stop().await;
    let server = start_op(map.path(), adres).await;
    assert_eq!(huidige_stand(&server).await.videowand, wand);

    // Een (her)startende Videowand-Renderer krijgt als eerste Stand meteen het beeld van de wand.
    let renderer = videowand(&server);
    let eerste = wacht_op(&renderer, |g| match g {
        Gebeurtenis::Stand(s) => Some(s.clone()),
        _ => None,
    })
    .await;
    assert_eq!(eerste.volgnummer, laatste);
    assert_eq!(eerste.stand.videowand, wand);
    assert_eq!(eerste.stand.videowand.kaartbeeld.modus, Kaartmodus::Binnen);
}

async fn conceptbeeld(server: &Server, vraag: serde_json::Value) -> (u16, serde_json::Value) {
    let antwoord = http()
        .post(format!("http://{}/api/conceptbeeld", server.adres()))
        .bearer_auth(SLEUTEL)
        .json(&vraag)
        .send()
        .await
        .unwrap();
    (antwoord.status().as_u16(), antwoord.json().await.unwrap())
}

/// Het Conceptbeeld gebruikt de Uitzendmodus en de gegevens van nu, weigert met dezelfde tekst als Zet
/// klaar en raakt de Stand niet.
#[tokio::test]
async fn het_conceptbeeld_weigert_zoals_zet_klaar_en_laat_de_stand_staan() {
    let map = tempfile::tempdir().unwrap();
    let server = start(map.path()).await;
    let mut regie = dashboard(&server, "Regie").await;
    voer_uit(&mut regie, Opdracht::ZetUitzendmodus { modus: Uitzendmodus::ProvincialeStaten }).await;
    let voor = huidige_stand(&server).await;

    for graphic in [
        serde_json::json!({"sjabloon": "Titelkaart", "kop": "", "regel": ""}),
        serde_json::json!({"sjabloon": "Kabinetsstand", "set": "bestaat-niet"}),
        serde_json::json!({"sjabloon": "Persoonskaart", "wie": {"soort": "Eigen", "id": "weg"}, "regel": "", "extra": gedeeld::persoonskaart::Extra::default()}),
        serde_json::json!({"sjabloon": "Eigen", "id": "eigen-weg"}),
    ] {
        let opdracht = Opdracht::ZetKlaar { graphic: serde_json::from_value(graphic.clone()).unwrap(), standpunt: None };
        stuur(&mut regie, &BerichtAanServer::Opdracht { opdracht }).await;
        let BerichtVanServer::Geweigerd { reden } = antwoord(&mut regie).await else { panic!("{graphic} hoort niet te kunnen") };
        let (status, concept) = conceptbeeld(&server, serde_json::json!({ "graphic": graphic })).await;
        assert_eq!((status, &concept), (422, &serde_json::json!({ "fout": reden })), "{graphic}");
    }

    let stoelbeeld = serde_json::json!({"bron": {"soort": "Los", "kleuren": vec!["#d4202c"; 75]}});
    let (status, concept) = conceptbeeld(&server, serde_json::json!({
        "graphic": {"sjabloon": "Titelkaart", "kop": "Concept", "regel": ""}, "stoelbeeld": stoelbeeld,
    })).await;
    let verwacht = serde_json::json!({ "stoelkleuren": vec!["#d4202c"; 75] });
    assert_eq!((status, &concept), (200, &verwacht));
    assert_eq!(huidige_stand(&server).await, voor);
}

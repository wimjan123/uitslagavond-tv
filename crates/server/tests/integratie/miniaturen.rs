//! Miniaturen van begin tot eind: een Werkplek meldt haar keuzes, de Renderer met rol Voorbeeld tekent wat er mist, en de
//! server geeft het beeld alleen zolang het bij de cijfers van nu hoort.

use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use gedeeld::miniatuur::{BYTE, Miniatuurstatus, Miniatuurvraag, Miniatuurwens};
use gedeeld::volger::{Gebeurtenis, Volger, volg};
use gedeeld::{Afzender, BerichtAanServer, BerichtVanServer, Graphic, Opdracht, Rol};
use server::{Instellingen, Server};
use tokio_tungstenite::tungstenite::Message;

const SLEUTEL: &str = "proefsleutel";
const JPEG: [u8; 5] = [0xff, 0xd8, 0xff, 1, 2];

type Ws = tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

async fn start(map: &std::path::Path) -> Server {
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

async fn verbind(server: &Server, afzender: Afzender) -> Ws {
    let url = format!("ws://{}/ws?sleutel={SLEUTEL}", server.adres());
    let (mut ws, _) = tokio_tungstenite::connect_async(url).await.expect("verbinden");
    stuur(&mut ws, &BerichtAanServer::Hallo { afzender }).await;
    ws
}

async fn werkplek(server: &Server) -> Ws {
    verbind(server, Afzender::Werkplek { naam: "Regie".into() }).await
}

async fn stuur(ws: &mut Ws, b: &BerichtAanServer) {
    ws.send(Message::text(serde_json::to_string(b).unwrap())).await.unwrap();
}

fn bewaar(kop: &str) -> Opdracht {
    Opdracht::BewaarPreset { graphic: Graphic::Titelkaart { kop: kop.into(), regel: "Voorbeeldgegevens".into() }, standpunt: None }
}

async fn wens(ws: &mut Ws, nummers: &[u16]) {
    let wensen = nummers.iter().map(|&nummer| Miniatuurwens { id: format!("p{nummer}"), opdracht: Opdracht::ZetPresetKlaar { nummer } });
    stuur(ws, &BerichtAanServer::Miniaturen { wensen: wensen.collect() }).await;
}

/// De eerste lijst beelden die aan `past` voldoet.
async fn beelden(ws: &mut Ws, past: impl Fn(&[Miniatuurstatus]) -> bool) -> Vec<Miniatuurstatus> {
    tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            if let Message::Text(t) = ws.next().await.expect("verbinding open").expect("geldig bericht")
                && let BerichtVanServer::Miniaturen { beelden } = serde_json::from_str(&t).expect("bekend bericht")
                && past(&beelden)
            {
                return beelden;
            }
        }
    })
    .await
    .expect("passende Miniaturen binnen 10 s")
}

async fn vragen(volger: &Volger, past: impl Fn(&[Miniatuurvraag]) -> bool) -> Vec<Miniatuurvraag> {
    let tot = tokio::time::Instant::now() + Duration::from_secs(10);
    loop {
        while let Ok(g) = volger.gebeurtenissen.try_recv() {
            if let Gebeurtenis::Miniatuurvragen(v) = g
                && past(&v)
            {
                return v;
            }
        }
        assert!(tokio::time::Instant::now() < tot, "geen passende vragen binnen 10 s");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

async fn haal(server: &Server, sleutel: &str) -> (u16, Vec<u8>) {
    let url = format!("http://{}/api/miniatuur/{sleutel}", server.adres());
    let r = reqwest::Client::new().get(url).bearer_auth(SLEUTEL).send().await.unwrap();
    (r.status().as_u16(), r.bytes().await.unwrap().to_vec())
}

#[tokio::test]
async fn het_voorbeeld_tekent_wat_een_werkplek_toont_en_de_werkplek_krijgt_het() {
    let map = tempfile::tempdir().unwrap();
    let server = start(map.path()).await;
    let voorbeeld = volg(&server.adres().to_string(), SLEUTEL, Rol::Voorbeeld);
    let mut ws = werkplek(&server).await;
    stuur(&mut ws, &BerichtAanServer::Opdracht { opdracht: bewaar("Welkom") }).await;
    // Preset 2 is er niet: die staat er dan ook niet bij
    wens(&mut ws, &[1, 2]).await;
    let gevraagd = beelden(&mut ws, |b| !b.is_empty()).await;
    assert_eq!(gevraagd.len(), 1);
    assert_eq!((gevraagd[0].id.as_str(), gevraagd[0].klaar, gevraagd[0].beelden), ("p1", false, 1));
    let sleutel = gevraagd[0].sleutel.clone();
    assert_eq!(haal(&server, &sleutel).await.0, 404);

    let v = vragen(&voorbeeld, |v| !v.is_empty()).await;
    assert_eq!((v.len(), &v[0].sleutel), (1, &sleutel));
    voorbeeld.miniatuurzender().stuur(&sleutel, &JPEG);
    assert!(beelden(&mut ws, |b| b.iter().any(|b| b.klaar)).await[0].sleutel == sleutel);
    assert_eq!(haal(&server, &sleutel).await, (200, JPEG.to_vec()));
    vragen(&voorbeeld, |v| v.is_empty()).await;

    // hij staat op schijf: na een herstart hoeft niemand hem opnieuw te tekenen
    drop(voorbeeld);
    server.stop().await;
    let server = start(map.path()).await;
    let mut ws = werkplek(&server).await;
    wens(&mut ws, &[1]).await;
    let weer = beelden(&mut ws, |b| !b.is_empty()).await;
    assert_eq!((&weer[0].sleutel, weer[0].klaar), (&sleutel, true));
}

#[tokio::test]
async fn na_een_andere_inhoud_geldt_het_oude_beeld_niet_meer() {
    let map = tempfile::tempdir().unwrap();
    let server = start(map.path()).await;
    let voorbeeld = volg(&server.adres().to_string(), SLEUTEL, Rol::Voorbeeld);
    let mut ws = werkplek(&server).await;
    stuur(&mut ws, &BerichtAanServer::Opdracht { opdracht: bewaar("Eerst") }).await;
    wens(&mut ws, &[1]).await;
    let v = vragen(&voorbeeld, |v| !v.is_empty()).await;
    voorbeeld.miniatuurzender().stuur(&v[0].sleutel, &JPEG);
    beelden(&mut ws, |b| b.iter().any(|b| b.klaar)).await;
    // dezelfde plek, andere tekst
    stuur(&mut ws, &BerichtAanServer::Opdracht { opdracht: Opdracht::WisPreset { nummer: 1 } }).await;
    stuur(&mut ws, &BerichtAanServer::Opdracht { opdracht: bewaar("Daarna") }).await;
    let nieuw = beelden(&mut ws, |b| b.iter().any(|b| b.sleutel != v[0].sleutel)).await;
    assert!(!nieuw[0].klaar);
    assert_eq!(vragen(&voorbeeld, |w| !w.is_empty() && w[0].sleutel != v[0].sleutel).await[0].sleutel, nieuw[0].sleutel);
}

#[tokio::test]
async fn zonder_kijkers_is_er_niets_te_tekenen() {
    let map = tempfile::tempdir().unwrap();
    let server = start(map.path()).await;
    let voorbeeld = volg(&server.adres().to_string(), SLEUTEL, Rol::Voorbeeld);
    let mut ws = werkplek(&server).await;
    stuur(&mut ws, &BerichtAanServer::Opdracht { opdracht: bewaar("Welkom") }).await;
    wens(&mut ws, &[1]).await;
    vragen(&voorbeeld, |v| v.len() == 1).await;
    drop(ws);
    vragen(&voorbeeld, |v| v.is_empty()).await;
}

#[tokio::test]
async fn alleen_het_voorbeeld_mag_een_miniatuur_sturen_en_alleen_een_jpeg_onder_een_goede_sleutel() {
    let map = tempfile::tempdir().unwrap();
    let server = start(map.path()).await;
    let sleutel = "0123456789abcdef";
    let bericht = |sleutel: &str, inhoud: &[u8]| Message::binary([&[BYTE], sleutel.as_bytes(), inhoud].concat());
    let geweigerd = async |ws: &mut Ws| {
        tokio::time::timeout(Duration::from_secs(10), async {
            loop {
                if let Message::Text(t) = ws.next().await.unwrap().unwrap()
                    && let BerichtVanServer::Geweigerd { reden } = serde_json::from_str(&t).unwrap()
                {
                    return reden;
                }
            }
        })
        .await
        .expect("een weigering binnen 10 s")
    };
    let mut regie = werkplek(&server).await;
    regie.send(bericht(sleutel, &JPEG)).await.unwrap();
    geweigerd(&mut regie).await;
    let renderer = Afzender::Renderer { rol: Rol::Voorbeeld, versie: gedeeld::VERSIE.into(), machine: "proef".into() };
    let mut voorbeeld = verbind(&server, renderer).await;
    for fout in [bericht("../../../../geheim", &JPEG), bericht(sleutel, b"geen beeld"), Message::binary(vec![BYTE])] {
        voorbeeld.send(fout).await.unwrap();
        geweigerd(&mut voorbeeld).await;
    }
    assert_eq!(haal(&server, sleutel).await.0, 404);
    assert_eq!(haal(&server, "..%2F..%2Fstand").await.0, 400);
}

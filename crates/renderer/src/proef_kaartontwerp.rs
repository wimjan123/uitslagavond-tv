//! Proefbank voor het herontwerp van de Kaart: een animatic van de uitslagavond uit de
//! repetitiecijfers van Provinciale Staten 2027 (21.00, 02.00 en 04.00 uur), losse beelden en de
//! tijd per beeld. Ze hebben een GPU nodig en schrijven naar `UITSLAGAVOND_ONTWERP`:
//!
//!     UITSLAGAVOND_ONTWERP=/tmp/ontwerp/na \
//!         cargo test -p renderer -- --ignored --test-threads=1 proef_kaartontwerp
//!
//! Met `UITSLAGAVOND_VARIANT` kiest de proef een variant van het ontwerp
//! ([`crate::kaart::Kaartontwerp::variant`]).

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use bevy::camera::RenderTarget;
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
use gedeeld::camera::{Camerapunt, zachte_voortgang};
use gedeeld::cijfers::{Cijfers, Invoer};
use gedeeld::kaart::{self, Wereld};
use gedeeld::onderdeel::Onderdeel;
use gedeeld::{Herkomst, Kaartbeeld, Kaartmodus, Opdracht, Stand, Uitzendmodus};

use crate::beeld::Doel;
use crate::camera::Camerabeelden;
use crate::proef_gpu::stap;
use crate::proef_kaart::{Proef, kaartpunt};

const MOMENTEN: [&str; 3] = ["21-00-exitpolls", "02-00-tussenstand", "04-00-volledig"];

fn uitvoer() -> PathBuf {
    let m = PathBuf::from(std::env::var_os("UITSLAGAVOND_ONTWERP").expect("zet UITSLAGAVOND_ONTWERP"));
    std::fs::create_dir_all(&m).unwrap();
    m
}

fn pakket() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../cijfers/repetitie-ps-2027")
}

/// De cijfers van de repetitie op een moment, zoals de server ze inleest.
fn repetitie(moment: &str) -> Cijfers {
    let mut c = Cijfers::default();
    for bestand in ["00-historie.json", "10-partijen.json", "15-stemwaarden.json"]
        .map(|b| pakket().join(b))
        .into_iter()
        .chain([pakket().join(moment).join("20-stand.json")])
    {
        let tekst = std::fs::read_to_string(&bestand).unwrap();
        c.lees_invoer(&bestand.to_string_lossy(), "2027-03-18T04:00:00+01:00", &Invoer::uit_json(&tekst));
    }
    c
}

/// Een gemengd moment: de tussenstand van 02.00 uur, en van Groningen, Utrecht en Zeeland al de
/// voorlopige uitslag van 04.00 uur.
fn gemengd() -> Cijfers {
    let mut c = repetitie(MOMENTEN[1]);
    let pad = pakket().join(MOMENTEN[2]).join("20-stand.json");
    let mut v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&pad).unwrap()).unwrap();
    v["sets"].as_array_mut().unwrap().retain(|s| ["PV20", "PV26", "PV29"].contains(&s["onderdeel"].as_str().unwrap_or("")));
    c.lees_invoer("gemengd.json", "2027-03-18T03:00:00+01:00", &Invoer::uit_json(&v.to_string()));
    c
}

fn stand_met(cijfers: Cijfers, kaartbeeld: Kaartbeeld) -> Stand {
    let mut s = Stand::default();
    let h = Herkomst { door: "Proef", volgnummer: 1, tijd_ms: 0 };
    s.voer_uit(&Opdracht::ZetUitzendmodus { modus: Uitzendmodus::ProvincialeStaten }, &h).unwrap();
    s.cijfers = cijfers;
    s.ether_kaartbeeld = Some(kaartbeeld);
    s
}

fn stand(moment: &str, kaartbeeld: Kaartbeeld) -> Stand {
    stand_met(repetitie(moment), kaartbeeld)
}

fn grootste() -> Kaartbeeld {
    Kaartbeeld::default()
}

fn winst(partij: &str) -> Kaartbeeld {
    Kaartbeeld { modus: Kaartmodus::WinstEnVerlies, partij: Some(partij.into()), ..Kaartbeeld::default() }
}

fn proef() -> Proef {
    let mut p = Proef::nieuw();
    crate::kaart::Kaartontwerp::variant_uit_omgeving(&mut p.app);
    p
}

/// Zet precies deze camerastand klaar: één stand in de reeks, zodat de Renderer niets bijschat.
fn zet_camera(p: &mut Proef, punt: Camerapunt) {
    *p.app.world_mut().resource_mut::<Camerabeelden>() = Camerabeelden::default();
    p.camera(punt);
}

/// Neemt de komende `stappen` (van 20 ms) op, elk `elke`-de beeld als PNG in `map`, genummerd
/// vanaf `begin`. `per_stap` mag voor elke stap de camera of de Stand zetten.
fn neem_op(
    p: &mut Proef,
    map: &Path,
    begin: usize,
    stappen: usize,
    elke: usize,
    mut per_stap: impl FnMut(&mut Proef, usize),
) -> usize {
    std::fs::create_dir_all(map).unwrap();
    let open = Arc::new(Mutex::new(0usize));
    let mut n = begin;
    for k in 0..stappen {
        per_stap(p, k);
        if k % elke == 0 {
            let RenderTarget::Image(doel) = p.app.world().resource::<Doel>().0.clone() else { unreachable!() };
            let pad = map.join(format!("{n:05}.png"));
            *open.lock().unwrap() += 1;
            let open = open.clone();
            p.app.world_mut().spawn(Screenshot::image(doel.handle.clone())).observe(move |v: On<ScreenshotCaptured>| {
                v.image.clone().try_into_dynamic().unwrap().to_rgb8().save(&pad).unwrap();
                *open.lock().unwrap() -= 1;
            });
            n += 1;
        }
        stap(&mut p.app);
    }
    for _ in 0..50 {
        if *open.lock().unwrap() == 0 {
            break;
        }
        stap(&mut p.app);
    }
    n
}

fn op_kaart(letter: &str) -> Camerapunt {
    kaartpunt(letter, 1)
}

/// De animatic: 21.00 uur, dan de tussenstand van 02.00 uur, de voorlopige uitslag van 04.00 uur,
/// inzoomen op Utrecht en terug naar heel Nederland met winst en verlies van PRO. 25 beelden per
/// seconde.
#[test]
#[ignore = "proefbank: heeft een GPU nodig en schrijft beelden"]
fn proef_kaartontwerp_animatic() {
    let map = uitvoer().join("animatic");
    let mut p = proef();
    let nl = op_kaart(kaart::NEDERLAND);
    p.stand(1, stand(MOMENTEN[0], grootste()));
    zet_camera(&mut p, nl);
    p.stappen(30);
    let mut n = neem_op(&mut p, &map, 0, 50, 2, |_, _| {});
    p.stand(2, stand(MOMENTEN[1], grootste()));
    n = neem_op(&mut p, &map, n, 150, 2, |_, _| {});
    p.stand(3, stand(MOMENTEN[2], grootste()));
    n = neem_op(&mut p, &map, n, 150, 2, |_, _| {});
    // inzoomen op Utrecht in de tijd van een Kaart-Standpunt, met zacht starten en stoppen
    let utrecht = op_kaart("kaart-PV26");
    let zoom = (kaart::ZOOM_S / 0.02).round() as usize;
    n = neem_op(&mut p, &map, n, zoom + 60, 2, |p, k| {
        let s = zachte_voortgang(k as f32 / zoom as f32, 1.0, 1.0);
        let stand = kaart::tussen(&nl.stand, &utrecht.stand, s);
        zet_camera(p, Camerapunt { stand, snede: 1, wereld: Wereld::Kaart, provincie: Some(Onderdeel::PV26) });
    });
    // terug, en dan winst en verlies van PRO
    n = neem_op(&mut p, &map, n, zoom + 20, 2, |p, k| {
        let s = zachte_voortgang(k as f32 / zoom as f32, 1.0, 1.0);
        let stand = kaart::tussen(&utrecht.stand, &nl.stand, s);
        zet_camera(p, Camerapunt { stand, snede: 1, wereld: Wereld::Kaart, provincie: None });
    });
    p.stand(4, stand(MOMENTEN[2], winst("pro")));
    neem_op(&mut p, &map, n, 150, 2, |_, _| {});
}

/// Losse beelden voor de experimenten, telkens als de Kaart stilstaat.
#[test]
#[ignore = "proefbank: heeft een GPU nodig en schrijft beelden"]
fn proef_kaartontwerp_beelden() {
    let map = uitvoer().join("beelden");
    std::fs::create_dir_all(&map).unwrap();
    let mut p = proef();
    let zonder_labels = Kaartbeeld { labels: false, legenda: false, ..grootste() };
    let beelden: [(&str, usize, Kaartbeeld, &str); 9] = [
        ("nl-2100", 0, grootste(), kaart::NEDERLAND),
        ("nl-0200", 1, grootste(), kaart::NEDERLAND),
        ("nl-0400", 2, grootste(), kaart::NEDERLAND),
        ("nl-0400-winst-pro", 2, winst("pro"), kaart::NEDERLAND),
        ("utrecht-0400", 2, grootste(), "kaart-PV26"),
        ("gelderland-0200", 1, grootste(), "kaart-PV25"),
        ("zeeland-0400", 2, grootste(), "kaart-PV29"),
        ("nl-0200-zonder-labels", 1, zonder_labels.clone(), kaart::NEDERLAND),
        ("utrecht-0400-zonder-labels", 2, zonder_labels, "kaart-PV26"),
    ];
    for (i, (naam, moment, kb, letter)) in beelden.into_iter().enumerate() {
        p.stand(10 + i as u64, stand(MOMENTEN[moment], kb));
        // een nieuwe snede: de Kaart springt meteen naar de nieuwe stand
        zet_camera(&mut p, kaartpunt(letter, 100 + i as u32));
        p.stappen(150);
        p.beeld().save(map.join(format!("{naam}.png"))).unwrap();
    }
    p.stand(30, stand_met(gemengd(), grootste()));
    zet_camera(&mut p, kaartpunt(kaart::NEDERLAND, 200));
    p.stappen(150);
    p.beeld().save(map.join("nl-gemengd.png")).unwrap();
}

/// De tijd per beeld (Kaart in beeld, CPU en GPU samen, wachtend op de GPU): stil op 04.00 uur
/// en tijdens de overgang van 02.00 naar 04.00 uur.
#[test]
#[ignore = "proefbank: heeft een GPU nodig en schrijft een meting"]
fn proef_kaartontwerp_tijd() {
    let mut p = proef();
    let nl = op_kaart(kaart::NEDERLAND);
    p.stand(1, stand(MOMENTEN[1], grootste()));
    zet_camera(&mut p, nl);
    p.stappen(120);
    let meet = |p: &mut Proef, n: usize| {
        let mut t: Vec<f64> = (0..n)
            .map(|_| {
                let b = Instant::now();
                stap(&mut p.app);
                b.elapsed().as_secs_f64() * 1000.0
            })
            .collect();
        t.sort_by(f64::total_cmp);
        let gem = t.iter().sum::<f64>() / t.len() as f64;
        serde_json::json!({ "beelden": n, "gemiddeld_ms": gem, "p50_ms": t[n / 2], "p99_ms": t[n * 99 / 100], "max_ms": t[n - 1] })
    };
    let stil = meet(&mut p, 300);
    p.stand(2, stand(MOMENTEN[2], grootste()));
    let overgang = meet(&mut p, 150);
    let rapport = serde_json::json!({ "stil": stil, "overgang": overgang });
    std::fs::write(uitvoer().join("tijd.json"), serde_json::to_string_pretty(&rapport).unwrap()).unwrap();
    println!("{rapport}");
}

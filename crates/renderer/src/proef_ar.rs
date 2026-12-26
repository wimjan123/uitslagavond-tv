//! Een beeldproef van het AR-paneel in een verzonnen studio van twee vlakken. Heeft Vulkan nodig:
//!
//!     cargo test -p renderer -- --ignored proef_ar

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use gedeeld::ar::{Arbeeld, Studio};
use gedeeld::camera::{Camerabeeld, Camerapunt};
use gedeeld::kaart::Wereld;
use gedeeld::{GenummerdeStand, Herkomst, Opdracht, Rol, Stand, Uitzendmodus};

use crate::ar::ArPlugin;
use crate::camera::{CameraPlugin, Camerabeelden};
use crate::proef_gpu::{BEELD, naar_eindbeeld_met_camera, neem, stap};
use crate::volging::Standen;
use crate::{Instelling, maak_app};

const ROOD: [u8; 3] = [200, 30, 30];
const BLAUW: [u8; 3] = [30, 60, 200];

/// De cijfers van de repetitie, met alle Provincies binnen.
const BESTANDEN: [&str; 4] = [
    include_str!("../../../cijfers/repetitie-ps-2027/00-historie.json"),
    include_str!("../../../cijfers/repetitie-ps-2027/10-partijen.json"),
    include_str!("../../../cijfers/repetitie-ps-2027/15-stemwaarden.json"),
    include_str!("../../../cijfers/repetitie-ps-2027/04-00-volledig/20-stand.json"),
];

/// Links een rood vlak op 2 meter, vóór het paneel; rechts een blauw vlak op 10 meter, erachter.
fn pakket(map: &std::path::Path) {
    let (b, h) = (184, 104);
    image::RgbImage::from_fn(b, h, |x, _| image::Rgb(if x < b / 2 { ROOD } else { BLAUW })).save(map.join("1.png")).unwrap();
    image::ImageBuffer::<image::Luma<u16>, _>::from_fn(b, h, |x, _| image::Luma([if x < b / 2 { 2000 } else { 10000 }]))
        .save(map.join("1-diepte.png"))
        .unwrap();
    let studio = serde_json::json!({
        "naam": "Proefstudio", "diepte_stap_m": 0.001,
        "plek": {"positie": [0.0, 1.0, 0.0], "breedte": 0.8},
        "standen": [{"nummer": 1, "naam": "Tafel", "beeld": "1.png", "diepte": "1-diepte.png", "overscan": 1.15,
            "stand": {"positie": [0.0, 1.45, 4.0], "draai": 0.0, "helling": 0.0, "beeldhoek": 0.4}}]
    });
    std::fs::write(map.join("studio.json"), studio.to_string()).unwrap();
}

/// Een camera schuin boven een podium, met alleen een achterwand op 10 meter.
fn podiumpakket(map: &std::path::Path) {
    let (b, h) = (184, 104);
    image::RgbImage::from_pixel(b, h, image::Rgb(BLAUW)).save(map.join("1.png")).unwrap();
    image::ImageBuffer::<image::Luma<u16>, _>::from_pixel(b, h, image::Luma([10000])).save(map.join("1-diepte.png")).unwrap();
    let studio = serde_json::json!({
        "naam": "Proefpodium", "diepte_stap_m": 0.001,
        "plek": {"positie": [0.0, 1.0, 0.0], "breedte": 0.8},
        "standen": [{"nummer": 1, "naam": "Podium", "beeld": "1.png", "diepte": "1-diepte.png", "overscan": 1.15, "podium": true,
            "stand": {"positie": [1.36, 1.56, 5.45], "draai": 0.273, "helling": -0.16, "beeldhoek": 0.61}}]
    });
    std::fs::write(map.join("studio.json"), studio.to_string()).unwrap();
}

fn opname(app: &mut App) -> image::RgbImage {
    let vak = Arc::new(Mutex::new(None));
    neem(app, &vak);
    for _ in 0..20 {
        stap(app);
        if let Some(b) = vak.lock().unwrap().take() {
            return b.try_into_dynamic().unwrap().to_rgb8();
        }
    }
    panic!("geen opname")
}

fn wacht_studio(app: &mut App, tik: &mut u64) {
    for _ in 0..200 {
        app.world_mut().resource_mut::<Camerabeelden>().proefstap(tik);
        stap(app);
        if crate::ar::studio_gereed(app.world_mut()) {
            // Eén extra beeld zodat de geladen plaat en zichtbaarheid landen.
            app.world_mut().resource_mut::<Camerabeelden>().proefstap(tik);
            stap(app);
            return;
        }
        // het Studiopakket komt van een andere draad
        std::thread::sleep(Duration::from_millis(1));
    }
    panic!("studiopakket niet op tijd geladen");
}

#[test]
#[ignore = "heeft Vulkan nodig (GPU of lavapipe)"]
fn wat_voor_het_paneel_staat_dekt_het_af() {
    let map = tempfile::tempdir().unwrap();
    pakket(map.path());
    let mut stand = Stand::default();
    let doe = |stand: &mut Stand, o: Opdracht, volgnummer| {
        stand.voer_uit(&o, &Herkomst { door: "Proef", volgnummer, tijd_ms: 0 }).unwrap();
    };
    doe(&mut stand, Opdracht::ZetUitzendmodus { modus: Uitzendmodus::ProvincialeStaten }, 1);
    stand.gebruik_studio(Some(Studio::laad(map.path()).unwrap()));
    doe(&mut stand, Opdracht::ZetArKlaar { ar: Arbeeld::Leeg, standpunt: None }, 2);
    doe(&mut stand, Opdracht::Toon { versie: None }, 3);
    let camera = stand.standpunt("studio-1").unwrap().stand;

    let mut app = maak_app(&Instelling {
        rol: Rol::Ether,
        zonder_venster: true,
        info: false,
        zaal: None,
        kopie: std::env::temp_dir().join("uitslagavond-proef-ar"),
        bron: None,
    });
    app.add_plugins((CameraPlugin, ArPlugin { studio: Some(map.path().into()) }));
    app.insert_resource(TimeUpdateStrategy::ManualDuration(BEELD));
    app.finish();
    app.cleanup();
    let zet = |app: &mut App, volgnummer, stand: &Stand| {
        let mut standen = app.world_mut().resource_mut::<Standen>();
        let vorige = standen.huidig.replace(GenummerdeStand { volgnummer, stand: stand.clone() });
        standen.vorige = vorige;
    };
    let punt = Camerapunt { stand: camera, snede: 0, wereld: Wereld::Studio, provincie: None, feed: None };
    let beeld = Camerabeeld { tik: 0, ether: punt, voorbeeld: punt, opname: None, voorbeeld_rit: None, videowand: None };
    app.world_mut().resource_mut::<Camerabeelden>().neem(beeld, Instant::now());
    let mut tik = 0;
    zet(&mut app, 1, &stand);
    wacht_studio(&mut app, &mut tik);
    let leeg = opname(&mut app);
    doe(&mut stand, Opdracht::ZetArKlaar { ar: Arbeeld::Nederland, standpunt: None }, 4);
    doe(&mut stand, Opdracht::Toon { versie: None }, 5);
    zet(&mut app, 2, &stand);
    naar_eindbeeld_met_camera(&mut app, &mut tik, 200);
    let vol = opname(&mut app);
    if let Ok(bewijs) = std::env::var("UITSLAGAVOND_BEWIJS") {
        vol.save(std::path::Path::new(&bewijs).join("ar-diepte.png")).unwrap();
    }

    // zonder paneel is het beeld precies dat van het pakket
    let dichtbij = |a: [u8; 3], b: [u8; 3]| a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 2);
    assert!(dichtbij(leeg.get_pixel(800, 540).0, ROOD), "{:?}", leeg.get_pixel(800, 540));
    assert!(dichtbij(leeg.get_pixel(1120, 540).0, BLAUW), "{:?}", leeg.get_pixel(1120, 540));
    // het paneel loopt over het midden: links zit het achter het rode vlak, rechts voor het blauwe
    let anders = |x0: u32, x1: u32| {
        (x0..x1).step_by(4).flat_map(|x| (100..980).step_by(4).map(move |y| (x, y)))
            .filter(|&(x, y)| !dichtbij(leeg.get_pixel(x, y).0, vol.get_pixel(x, y).0)).count()
    };
    assert_eq!(anders(0, 950), 0, "niets van het paneel over het voorste vlak");
    assert!(anders(970, 1920) > 5000, "het paneel staat voor de achterwand: {}", anders(970, 1920));
}

/// Bij de sprong neemt de Kaart het land over van het paneel. Vlak daarvoor en daarna staat het op
/// dezelfde plek in dezelfde kleur, dus je ziet geen wissel.
#[test]
#[ignore = "heeft Vulkan nodig (GPU of lavapipe)"]
fn het_land_van_het_paneel_landt_precies_op_dat_van_de_kaart() {
    let map = tempfile::tempdir().unwrap();
    pakket(map.path());
    landt(map.path(), "sprong", false);
}

/// Ook vanaf het podium, waar het land met de cijfers op het glas staat. En zolang het daar staat,
/// komt niets boven het tafelblad uit: iedereen aan tafel blijft in beeld.
#[test]
#[ignore = "heeft Vulkan nodig (GPU of lavapipe)"]
fn het_podium_laat_iedereen_aan_tafel_vrij_en_het_land_landt_op_de_kaart() {
    let map = tempfile::tempdir().unwrap();
    podiumpakket(map.path());
    let begin = landt(map.path(), "podium", true);
    // de rand van een tafelblad van 1,25 meter hoog en 0,83 meter naar voren
    let tafelrand = 378;
    let anders = |y0: u32, y1: u32| {
        (0..1920).step_by(4).flat_map(|x| (y0..y1).step_by(4).map(move |y| (x, y)))
            .filter(|&(x, y)| begin.get_pixel(x, y).0.iter().zip(BLAUW).any(|(a, b)| a.abs_diff(b) > 3)).count()
    };
    assert_eq!(anders(0, tafelrand), 0, "niets boven het tafelblad");
    assert!(anders(tafelrand, 1080) > 5000, "het Podiumbeeld staat eronder: {}", anders(tafelrand, 1080));
}

/// Laat het land van de studio naar de Kaart springen, en geeft het beeld van vlak daarvoor.
fn landt(map: &std::path::Path, naam: &str, met_cijfers: bool) -> image::RgbImage {
    let mut stand = Stand::default();
    let doe = |stand: &mut Stand, o: Opdracht, volgnummer| {
        stand.voer_uit(&o, &Herkomst { door: "Proef", volgnummer, tijd_ms: 0 }).unwrap();
    };
    doe(&mut stand, Opdracht::ZetUitzendmodus { modus: Uitzendmodus::ProvincialeStaten }, 1);
    stand.gebruik_studio(Some(Studio::laad(map).unwrap()));
    for json in BESTANDEN.into_iter().filter(|_| met_cijfers) {
        stand.cijfers.lees_invoer("proef.json", "20:00", &serde_json::from_str(json).unwrap());
    }
    doe(&mut stand, Opdracht::ZetArKlaar { ar: Arbeeld::Nederland, standpunt: None }, 2);
    doe(&mut stand, Opdracht::Toon { versie: None }, 3);
    let mut app = maak_app(&Instelling {
        rol: Rol::Ether,
        zonder_venster: true,
        info: false,
        zaal: None,
        kopie: std::env::temp_dir().join(format!("uitslagavond-proef-{naam}")),
        bron: None,
    });
    app.add_plugins((CameraPlugin, ArPlugin { studio: Some(map.into()) }));
    app.insert_resource(TimeUpdateStrategy::ManualDuration(BEELD));
    app.finish();
    app.cleanup();
    let mut tik = 0;
    let verder = |app: &mut App, tik: &mut u64, stappen: usize| {
        for _ in 0..stappen {
            app.world_mut().resource_mut::<Camerabeelden>().proefstap(tik);
            stap(app);
        }
    };
    let zet_stand = |app: &mut App, tik: &mut u64, volgnummer: u64, stand: &Stand| {
        let s = stand.standpunt(&stand.camera.standpunt).unwrap();
        let punt = Camerapunt { stand: s.stand, snede: volgnummer as u32, wereld: s.wereld, provincie: s.provincie, feed: None };
        // een camerastand met een tijdstip dat er al is, telt niet
        *tik += 2;
        let beeld = Camerabeeld { tik: *tik, ether: punt, voorbeeld: punt, opname: None, voorbeeld_rit: None, videowand: None };
        app.world_mut().resource_mut::<Camerabeelden>().neem(beeld, Instant::now());
        app.world_mut().resource_mut::<Standen>().huidig = Some(GenummerdeStand { volgnummer, stand: stand.clone() });
    };
    zet_stand(&mut app, &mut tik, 1, &stand);
    wacht_studio(&mut app, &mut tik);
    naar_eindbeeld_met_camera(&mut app, &mut tik, 175);
    doe(&mut stand, Opdracht::ZetArVolledig { aan: true }, 4);
    // elke vijf beelden van 20 ms een opname; tijdens de opname staat de uitzendklok stil
    let mut reeks = vec![opname(&mut app)];
    zet_stand(&mut app, &mut tik, 2, &stand);
    verder(&mut app, &mut tik, 1);
    while app.world().resource::<crate::beeld::OvervloeiStand>().sprong().is_some() {
        reeks.push(opname(&mut app));
        verder(&mut app, &mut tik, 5);
    }
    naar_eindbeeld_met_camera(&mut app, &mut tik, 50);
    let eind = opname(&mut app);
    if let Ok(bewijs) = std::env::var("UITSLAGAVOND_BEWIJS") {
        for (i, b) in reeks.iter().enumerate() {
            b.save(std::path::Path::new(&bewijs).join(format!("{naam}-{i:02}.png"))).unwrap();
        }
    }
    // het land zelf: alles wat op de Kaart duidelijk afwijkt van haar achtergrond links
    let verschil = |a: &image::RgbImage, b: &image::RgbImage| {
        let punten = (760..1240).step_by(6).flat_map(|x| (100..940).step_by(6).map(move |y| (x, y)));
        punten.filter(|&(x, y)| a.get_pixel(x, y).0.iter().zip(b.get_pixel(x, y).0).any(|(a, b)| a.abs_diff(b) > 40)).count()
    };
    assert!(reeks.len() > 4, "de sprong is te kort om te zien: {}", reeks.len());
    assert!(verschil(&reeks[0], &eind) > 1000, "hij begint op de tafel");
    // na 1,2 van de 1,5 seconde neemt de Kaart het over
    let geland = &reeks[reeks.len() - 4];
    assert!(verschil(geland, &eind) < 250, "geen verspringing bij het overnemen: {}", verschil(geland, &eind));
    reeks.swap_remove(0)
}

/// Alle AR-beelden op het podium: ze zetten iets neer in de partijkleuren, en niets komt boven het tafelblad.
#[test]
#[ignore = "heeft Vulkan nodig (GPU of lavapipe)"]
fn elk_ar_beeld_staat_op_het_podium_onder_het_tafelblad() {
    ar_beelden(true);
}

/// Dezelfde beelden op het glazen paneel, voor een camera zonder podium.
#[test]
#[ignore = "heeft Vulkan nodig (GPU of lavapipe)"]
fn de_eerste_kamer_en_het_kabinet_staan_in_blokken_op_het_paneel() {
    ar_beelden(false);
}

fn ar_beelden(podium: bool) {
    let eigen = std::env::var_os("UITSLAGAVOND_STUDIO").map(std::path::PathBuf::from);
    let tijdelijk = tempfile::tempdir().unwrap();
    podiumpakket(tijdelijk.path());
    if !podium {
        let pad = tijdelijk.path().join("studio.json");
        std::fs::write(&pad, std::fs::read_to_string(&pad).unwrap().replace("\"podium\":true,", "")).unwrap();
    }
    let plek = if podium { "podium" } else { "paneel" };
    let map = eigen.as_deref().unwrap_or(tijdelijk.path());
    let mut stand = Stand::default();
    let mut volgnummer = 0;
    let mut doe = |stand: &mut Stand, o: Opdracht| {
        volgnummer += 1;
        stand.voer_uit(&o, &Herkomst { door: "Proef", volgnummer, tijd_ms: 0 }).unwrap();
        volgnummer
    };
    doe(&mut stand, Opdracht::ZetUitzendmodus { modus: Uitzendmodus::ProvincialeStaten });
    stand.gebruik_studio(Some(Studio::laad(map).unwrap()));
    for json in BESTANDEN {
        stand.cijfers.lees_invoer("proef.json", "20:00", &serde_json::from_str(json).unwrap());
    }
    stand.herbereken_doorrekening(1);
    doe(&mut stand, Opdracht::ZetKabinet { partijen: vec!["vvd".into(), "cda".into(), "d66".into()] });
    let mut app = maak_app(&Instelling {
        rol: Rol::Ether,
        zonder_venster: true,
        info: false,
        zaal: None,
        kopie: std::env::temp_dir().join(format!("uitslagavond-proef-blokken-{plek}")),
        bron: None,
    });
    app.add_plugins((CameraPlugin, ArPlugin { studio: Some(map.into()) }));
    app.insert_resource(TimeUpdateStrategy::ManualDuration(BEELD));
    app.finish();
    app.cleanup();
    let vvd = || String::from("vvd");
    let provincie = gedeeld::onderdeel::Onderdeel::PV27;
    let beelden = [
        // van een beeld met land naar een zonder: die wissel liet de Renderer op een podiumcamera eens stoppen
        ("nederland", Arbeeld::Nederland, false),
        ("zaal", Arbeeld::EersteKamerZaal, true),
        ("staven", Arbeeld::EersteKamerStaven, true),
        ("kabinet", Arbeeld::Kabinet, true),
        ("verschil", Arbeeld::ProvincieVerschil { provincie }, false),
        ("sterkte", Arbeeld::Partijsterkte { partij: vvd() }, false),
        ("partijverschil", Arbeeld::Partijverschil { partij: vvd() }, false),
        ("binnen", Arbeeld::Binnen, false),
    ];
    let mut tik = 0;
    let mut gewacht = false;
    for (naam, ar, met_blokken) in beelden {
        doe(&mut stand, Opdracht::ZetArKlaar { ar, standpunt: None });
        let volgnummer = doe(&mut stand, Opdracht::Toon { versie: None });
        let s = stand.standpunt(&stand.camera.standpunt).unwrap();
        let punt = Camerapunt { stand: s.stand, snede: 1, wereld: s.wereld, provincie: None, feed: None };
        tik += 2;
        let beeld = Camerabeeld { tik, ether: punt, voorbeeld: punt, opname: None, voorbeeld_rit: None, videowand: None };
        app.world_mut().resource_mut::<Camerabeelden>().neem(beeld, Instant::now());
        app.world_mut().resource_mut::<Standen>().huidig = Some(GenummerdeStand { volgnummer, stand: stand.clone() });
        if !gewacht {
            wacht_studio(&mut app, &mut tik);
            gewacht = true;
        }
        naar_eindbeeld_met_camera(&mut app, &mut tik, 160);
        let b = opname(&mut app);
        if let Ok(bewijs) = std::env::var("UITSLAGAVOND_BEWIJS") {
            b.save(std::path::Path::new(&bewijs).join(format!("ar-{plek}-{naam}.png"))).unwrap();
        }
        if eigen.is_some() {
            continue;
        }
        // de voorkant van een blok is de partijkleur, iets donkerder naar onder
        let kleur = |sleutel: &str| -> gedeeld::Kleur { stand.cijfers.partij(sleutel).unwrap().kleur.parse().unwrap() };
        let telt = |k: gedeeld::Kleur| {
            b.pixels().filter(|p| p.0.iter().zip([k.r, k.g, k.b]).all(|(a, b)| a.abs_diff(b) <= 14)).count()
        };
        let blokken = [kleur("vvd"), kleur("cda")].map(telt);
        if met_blokken {
            assert!(blokken.iter().all(|n| *n > 60), "{plek} {naam}: VVD en CDA in blokken, {blokken:?}");
        }
        if podium {
            // dezelfde tafelrand als bij het podium met het land
            let te_hoog = (0..1920).step_by(4).flat_map(|x| (0..378).step_by(4).map(move |y| (x, y)))
                .filter(|&(x, y)| b.get_pixel(x, y).0.iter().zip(BLAUW).any(|(a, b)| a.abs_diff(b) > 3)).count();
            assert_eq!(te_hoog, 0, "{naam}: niets boven het tafelblad");
            let laag = (0..1920).step_by(4).flat_map(|x| (378..1080).step_by(4).map(move |y| (x, y)))
                .filter(|&(x, y)| b.get_pixel(x, y).0.iter().zip(BLAUW).any(|(a, b)| a.abs_diff(b) > 3)).count();
            assert!(laag > 2000, "{naam}: het Podiumbeeld staat er: {laag}");
        }
    }
}

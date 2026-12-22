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
use crate::proef_gpu::{neem, stap};
use crate::volging::Standen;
use crate::{Instelling, maak_app};

const ROOD: [u8; 3] = [200, 30, 30];
const BLAUW: [u8; 3] = [30, 60, 200];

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
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(20)));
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
    let mut stappen = |app: &mut App, n: usize| {
        for _ in 0..n {
            app.world_mut().resource_mut::<Camerabeelden>().proefstap(&mut tik);
            stap(app);
            // het Studiopakket komt van een andere draad
            std::thread::sleep(Duration::from_millis(1));
        }
    };
    zet(&mut app, 1, &stand);
    stappen(&mut app, 100);
    let leeg = opname(&mut app);
    doe(&mut stand, Opdracht::ZetArKlaar { ar: Arbeeld::Nederland, standpunt: None }, 4);
    doe(&mut stand, Opdracht::Toon { versie: None }, 5);
    zet(&mut app, 2, &stand);
    stappen(&mut app, 200);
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

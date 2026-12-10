//! Proeven met echte beelden van de Kaart (#67), zonder Zaal. Ze hebben Vulkan nodig (een GPU of
//! lavapipe) en staan daarom uit in `cargo test`:
//!
//!     cargo test -p renderer -- --ignored proef_kaart
//!
//! Met `UITSLAGAVOND_BEWIJS=<map>` slaan ze hun beelden op.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use gedeeld::camera::{Camerabeeld, Camerapunt, Camerastand};
use gedeeld::cijfers::{Cijfers, Cijferset, Partij, Soort};
use gedeeld::kaart::{self, DIKTE, LIFT, Wereld};
use gedeeld::onderdeel::Onderdeel;
use gedeeld::{GenummerdeStand, Herkomst, Kaartbeeld, Kleur, Opdracht, Rol, Stand, Uitzendmodus};

use crate::camera::{CameraPlugin, Camerabeelden};
use crate::proef_gpu::{neem, stap};
use crate::volging::Standen;
use crate::{BREEDTE, HOOGTE, Instelling, maak_app};

type Rgb = image::RgbImage;

const BBB: &str = "#94c11f";
const GL: &str = "#c4122f";
const VVD: &str = "#1f4e9c";

/// VOORBEELDGEGEVENS: drie verzonnen uitslagen en gemeentecijfers in Utrecht.
fn cijfers() -> Cijfers {
    let partij = |s: &str, k: &str| Partij { sleutel: s.into(), naam: s.into(), kort: s.into(), kleur: k.into(), ..Default::default() };
    let set = |o: Onderdeel, zetels: &[(&str, u16)]| Cijferset {
        id: format!("ps2027-{o:?}"),
        onderdeel: o,
        soort: Soort::Uitslag,
        zetels: zetels.iter().map(|(p, z)| (p.to_string(), *z)).collect(),
        ..Default::default()
    };
    let mut utrecht = set(Onderdeel::PV26, &[("gl", 12), ("bbb", 8)]);
    for (gm, p) in [("GM0344", "gl"), ("GM0307", "vvd"), ("GM0345", "bbb"), ("GM0353", "gl")] {
        utrecht.gemeenten.insert(gm.into(), [(p.to_string(), 1000)].into());
    }
    Cijfers {
        partijen: vec![partij("bbb", BBB), partij("gl", GL), partij("vvd", VVD)],
        sets: vec![
            set(Onderdeel::PV20, &[("bbb", 15), ("gl", 9)]),
            set(Onderdeel::PV25, &[("bbb", 14), ("vvd", 9)]),
            set(Onderdeel::PV27, &[("vvd", 12), ("gl", 11)]),
            utrecht,
        ],
        ..Default::default()
    }
}

fn ps_stand() -> Stand {
    let mut s = Stand::default();
    let h = Herkomst { door: "Proef", volgnummer: 1, tijd_ms: 0 };
    s.voer_uit(&Opdracht::ZetUitzendmodus { modus: Uitzendmodus::ProvincialeStaten }, &h).unwrap();
    s.cijfers = cijfers();
    s.ether_kaartbeeld = Some(Kaartbeeld::default());
    s
}

struct Proef {
    app: App,
    tik: u64,
}

impl Proef {
    fn nieuw() -> Self {
        Self::met_zaal(None)
    }

    fn met_zaal(zaal: Option<std::path::PathBuf>) -> Self {
        let mut app = maak_app(&Instelling {
            rol: Rol::Ether,
            zonder_venster: true,
            info: false,
            zaal,
            kopie: std::env::temp_dir().join("uitslagavond-proef-kaart"),
            bron: None,
        });
        app.add_plugins(CameraPlugin);
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(20)));
        app.finish();
        app.cleanup();
        Proef { app, tik: 0 }
    }

    fn stand(&mut self, volgnummer: u64, stand: Stand) {
        let mut standen = self.app.world_mut().resource_mut::<Standen>();
        let vorige = standen.huidig.replace(GenummerdeStand { volgnummer, stand });
        standen.vorige = vorige;
    }

    /// De camera van de Ether (en het Voorbeeld) op deze plek, met een nieuwe snede.
    fn camera(&mut self, punt: Camerapunt) {
        self.tik += 10;
        let beeld = Camerabeeld { tik: self.tik, ether: punt, voorbeeld: punt, opname: None, voorbeeld_rit: None };
        self.app.world_mut().resource_mut::<Camerabeelden>().neem(beeld, Instant::now());
    }

    fn stappen(&mut self, n: usize) {
        for _ in 0..n {
            stap(&mut self.app);
        }
    }

    fn beeld(&mut self) -> Rgb {
        let vak = Arc::new(Mutex::new(None));
        neem(&mut self.app, &vak);
        stap(&mut self.app);
        for _ in 0..20 {
            if let Some(b) = vak.lock().unwrap().take() {
                return b.try_into_dynamic().unwrap().to_rgb8();
            }
            stap(&mut self.app);
        }
        panic!("geen opname")
    }
}

fn kaartpunt(letter: &str, snede: u32) -> Camerapunt {
    let s = kaart::standpunten().iter().find(|s| s.letter == letter).unwrap();
    Camerapunt { stand: s.stand, snede, wereld: Wereld::Kaart, provincie: s.provincie }
}

fn zaalpunt(snede: u32) -> Camerapunt {
    let a = gedeeld::camera::Standpunt::vaste()[0].stand;
    Camerapunt { stand: a, snede, wereld: Wereld::Zaal, provincie: None }
}

/// Het labelpunt van een Provincie uit het kaartbestand, als `[x, z]` op de Kaart.
fn labelpunt(code: &str) -> [f32; 2] {
    let v: serde_json::Value = serde_json::from_str(kaart::KAARTBESTAND).unwrap();
    let p = v["provincies"].as_array().unwrap().iter().find(|p| p["code"] == code).unwrap();
    let l = &p["labelpunt"];
    kaart::naar_kaart([l[0].as_f64().unwrap(), l[1].as_f64().unwrap()])
}

/// De pixel waar een punt van de Kaart in beeld komt.
fn pixel(stand: &Camerastand, [x, z]: [f32; 2], y: f32) -> (u32, u32) {
    let [nx, ny] = stand.in_beeld([x, y, z]).expect("voor de camera");
    (((nx + 1.0) / 2.0 * BREEDTE as f32) as u32, ((1.0 - ny) / 2.0 * HOOGTE as f32) as u32)
}

/// De gemiddelde kleur in een vakje van 7 bij 7 pixels.
fn kleur_bij(b: &Rgb, (x, y): (u32, u32)) -> [f32; 3] {
    let mut som = [0.0; 3];
    for dy in 0..7 {
        for dx in 0..7 {
            let p = b.get_pixel(x + dx - 3, y + dy - 3);
            for i in 0..3 {
                som[i] += f32::from(p[i]) / 49.0;
            }
        }
    }
    som
}

fn hex(k: &str) -> [f32; 3] {
    let k: Kleur = k.parse().unwrap();
    [k.r, k.g, k.b].map(f32::from)
}

fn verschil(a: [f32; 3], b: [f32; 3]) -> f32 {
    (0..3).map(|i| (a[i] - b[i]).abs()).fold(0.0, f32::max)
}

fn helderheid(b: &Rgb) -> f32 {
    b.as_raw().iter().map(|&c| f32::from(c)).sum::<f32>() / b.as_raw().len() as f32
}

fn bewaar(b: &Rgb, naam: &str) {
    if let Some(m) = std::env::var_os("UITSLAGAVOND_BEWIJS") {
        let m = std::path::PathBuf::from(m);
        std::fs::create_dir_all(&m).unwrap();
        b.save(m.join(naam)).unwrap();
    }
}

#[test]
#[ignore = "heeft Vulkan nodig (GPU of lavapipe)"]
fn nederland_totaal_toont_de_kaart_in_variant_b_op_de_zee() {
    let mut p = Proef::nieuw();
    p.stand(1, ps_stand());
    let nl = kaartpunt(kaart::NEDERLAND, 0);
    p.camera(nl);
    p.stappen(5);
    let b = p.beeld();
    bewaar(&b, "kaart-nederland-totaal.png");

    let zee = hex("#0f2740");
    assert!(verschil(kleur_bij(&b, (40, 1040)), zee) < 4.0, "zee in de hoek: {:?}", kleur_bij(&b, (40, 1040)));
    // de grootste Partij per Provincie, op 100% kleurkracht
    for (code, kleur) in [("PV20", BBB), ("PV25", BBB), ("PV27", VVD), ("PV26", GL)] {
        let k = kleur_bij(&b, pixel(&nl.stand, labelpunt(code), DIKTE));
        assert!(verschil(k, hex(kleur)) < 6.0, "{code}: {k:?} tegen {kleur}");
    }
    // zonder cijfers: neutraal (Limburg), niet de zee
    let limburg = kleur_bij(&b, pixel(&nl.stand, labelpunt("PV31"), DIKTE));
    assert!(verschil(limburg, zee) > 15.0 && verschil(limburg, hex("#3d4654")) < 20.0, "Limburg {limburg:?}");
    // de witte provinciegrenzen
    let wit = b.pixels().filter(|p| p.0.iter().all(|&c| c > 225)).count();
    assert!(wit > 3000, "grenzen: {wit} witte pixels");
}

#[test]
#[ignore = "heeft Vulkan nodig (GPU of lavapipe)"]
fn een_provinciezoom_tilt_de_provincie_op_en_dimt_de_rest() {
    let mut p = Proef::nieuw();
    p.stand(1, ps_stand());
    let utrecht = kaartpunt("kaart-PV26", 0);
    p.camera(utrecht);
    p.stappen(5);
    let b = p.beeld();
    bewaar(&b, "kaart-provincie-utrecht.png");

    // Utrecht staat 7 km hoger, per gemeente gekleurd
    let stad = kaart::naar_kaart([136_000.0, 456_000.0]); // de stad Utrecht (GM0344)
    let k = kleur_bij(&b, pixel(&utrecht.stand, stad, DIKTE + LIFT));
    assert!(verschil(k, hex(GL)) < 6.0, "gemeente Utrecht {k:?}");
    let amersfoort = kaart::naar_kaart([155_000.0, 463_000.0]); // GM0307
    let k = kleur_bij(&b, pixel(&utrecht.stand, amersfoort, DIKTE + LIFT));
    assert!(verschil(k, hex(VVD)) < 6.0, "gemeente Amersfoort {k:?}");
    // Gelderland ernaast is gedimd: grijs en 80% naar de zee, zoals variant B rekent
    let gelderland = kleur_bij(&b, pixel(&utrecht.stand, labelpunt("PV25"), DIKTE));
    let gedimd = Color::from(crate::kaart::eindkleur(Some(BBB.parse().unwrap()), true, &Default::default())).to_srgba();
    let gedimd = [gedimd.red, gedimd.green, gedimd.blue].map(|c| c * 255.0);
    assert!(verschil(gelderland, gedimd) < 4.0, "Gelderland {gelderland:?} tegen {gedimd:?}");
    assert!(verschil(gelderland, hex(BBB)) > 80.0, "Gelderland {gelderland:?}");
    // het paneel onderin blijft vrij van Utrecht
    let onder = kleur_bij(&b, (960, 900));
    assert!(verschil(onder, hex(GL)) > 60.0);
}

#[test]
#[ignore = "heeft Vulkan nodig (GPU of lavapipe)"]
fn overvloeien_en_knippen_tussen_zaal_en_kaart() {
    let mut p = Proef::nieuw();
    let mut stand = ps_stand();
    p.stand(1, stand.clone());
    p.camera(zaalpunt(0));
    p.stappen(5);
    let zaal = p.beeld();
    bewaar(&zaal, "wissel-zaal.png");

    // Toon naar Nederland totaal op Bewegen: automatisch Overvloeien van 0,8 s
    stand.camera.overvloei_sinds = 2;
    stand.camera.overvloei_nu_ms = Some(kaart::WERELDWISSEL_OVERVLOEI_MS);
    p.stand(2, stand.clone());
    p.camera(kaartpunt(kaart::NEDERLAND, 1));
    p.stappen(19);
    let halverwege = p.beeld();
    bewaar(&halverwege, "wissel-overvloeien-halverwege.png");
    p.stappen(40);
    let kaart_beeld = p.beeld();
    bewaar(&kaart_beeld, "wissel-overvloeien-eind.png");

    let (z, h, k) = (helderheid(&zaal), helderheid(&halverwege), helderheid(&kaart_beeld));
    assert!(h > z && h < k * 0.95, "halverwege tussen de Zaal en de Kaart: {z} {h} {k}");
    let utrecht = pixel(&kaartpunt(kaart::NEDERLAND, 0).stand, labelpunt("PV26"), DIKTE);
    let (rh, rk) = (kleur_bij(&halverwege, utrecht)[0], kleur_bij(&kaart_beeld, utrecht)[0]);
    assert!(rh > rk * 0.3 && rh < rk * 0.9, "Utrecht halverwege {rh}, daarna {rk}");
    assert!(verschil(kleur_bij(&kaart_beeld, utrecht), hex(GL)) < 6.0, "en daarna voluit");
    let rood = |b: &Rgb| b.pixels().filter(|p| p[0] > 120 && p[1] < 60 && p[2] < 70).count();

    // Knippen terug naar de Zaal: meteen het beeld van de Zaal, zonder Kaart
    p.camera(zaalpunt(2));
    p.stappen(1);
    let terug = p.beeld();
    bewaar(&terug, "wissel-knippen-zaal.png");
    assert_eq!(rood(&terug), 0, "de Kaart is weg");
    assert!(verschil(kleur_bij(&terug, (960, 540)), kleur_bij(&zaal, (960, 540))) < 3.0);
    // en weer naar de Kaart: meteen voluit
    p.camera(kaartpunt(kaart::NEDERLAND, 3));
    p.stappen(1);
    let knip = p.beeld();
    assert!((helderheid(&knip) - k).abs() < k * 0.02, "knippen: meteen de hele Kaart");
}

#[test]
#[ignore = "heeft een GPU en de Eerste Kamerzaal uit zaal/maak.sh nodig (UITSLAGAVOND_ZAAL)"]
fn overvloeien_van_de_echte_eerste_kamerzaal_naar_de_kaart() {
    let map = std::env::var_os("UITSLAGAVOND_ZAAL").map(std::path::PathBuf::from).expect("zet UITSLAGAVOND_ZAAL");
    let mut p = Proef::met_zaal(Some(map));
    let stand = ps_stand();
    p.stand(1, stand.clone());
    let a = p.app.world().resource::<crate::zaal::Profiel>().0.standpunt("A").unwrap().stand;
    p.camera(Camerapunt { stand: a, snede: 0, wereld: Wereld::Zaal, provincie: None });
    let mut na_laden = 0;
    for _ in 0..3000 {
        stap(&mut p.app);
        if p.app.world().resource::<crate::zaal::ZaalKlaar>().0 {
            na_laden += 1;
            if na_laden == 60 {
                break;
            }
        }
    }
    assert_eq!(na_laden, 60, "de Zaal laadt niet");
    let zaal = p.beeld();
    bewaar(&zaal, "ek-zaal-a.png");

    let mut fade = stand;
    fade.camera.overvloei_sinds = 2;
    fade.camera.overvloei_nu_ms = Some(kaart::WERELDWISSEL_OVERVLOEI_MS);
    p.stand(2, fade);
    p.camera(kaartpunt(kaart::NEDERLAND, 1));
    p.stappen(19);
    let halverwege = p.beeld();
    bewaar(&halverwege, "ek-overvloeien-halverwege.png");
    p.stappen(40);
    let eind = p.beeld();
    bewaar(&eind, "ek-overvloeien-eind.png");
    let utrecht = pixel(&kaartpunt(kaart::NEDERLAND, 0).stand, labelpunt("PV26"), DIKTE);
    assert!(verschil(kleur_bij(&eind, utrecht), hex(GL)) < 6.0, "de Kaart in de Ether, niet de Zaal");
    assert!(verschil(kleur_bij(&eind, (40, 1040)), hex("#0f2740")) < 4.0);

    // terugknippen: de Zaal staat er meteen weer, zoals hij was
    p.camera(Camerapunt { stand: a, snede: 2, wereld: Wereld::Zaal, provincie: None });
    p.stappen(1);
    let terug = p.beeld();
    bewaar(&terug, "ek-knippen-terug.png");
    assert!(verschil(kleur_bij(&terug, (960, 700)), kleur_bij(&zaal, (960, 700))) < 6.0);
}

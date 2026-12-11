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
use gedeeld::sjabloon::Kaartstijl;

const BINNEN: gedeeld::Kleur = Kaartstijl::STANDAARD.binnen;
const WINST: gedeeld::Kleur = Kaartstijl::STANDAARD.winst;
use gedeeld::{GenummerdeStand, Herkomst, Kaartbeeld, Kaartmodus, Kleur, Opdracht, Rol, Stand, Uitzendmodus};

use crate::camera::{CameraPlugin, Camerabeelden};
use crate::proef_gpu::{neem, stap};
use crate::volging::Standen;
use crate::{BREEDTE, HOOGTE, Instelling, maak_app};

type Rgb = image::RgbImage;

const BBB: &str = "#94c11f";
const GL: &str = "#c4122f";
const VVD: &str = "#1f4e9c";

/// VOORBEELDGEGEVENS: vier verzonnen uitslagen met een vergelijking uit 2023, en gemeentecijfers
/// in Utrecht.
fn cijfers() -> Cijfers {
    let partij = |s: &str, k: &str| Partij {
        sleutel: s.into(),
        naam: s.into(),
        kort: s.to_uppercase(),
        kleur: k.into(),
        doet_mee_in: Some(Onderdeel::PROVINCIES.into()),
        ..Default::default()
    };
    let set = |o: Onderdeel, zetels: &[(&str, u16)]| Cijferset {
        id: format!("ps2027-{o:?}"),
        onderdeel: o,
        soort: Soort::Uitslag,
        zetels: zetels.iter().map(|(p, z)| (p.to_string(), *z)).collect(),
        ..Default::default()
    };
    let in_2023 = |o: Onderdeel, zetels: &[(&str, u16)]| Cijferset {
        id: format!("ps2023-{o:?}"),
        jaar: Some(2023),
        historisch: true,
        ..set(o, zetels)
    };
    let mut utrecht = set(Onderdeel::PV26, &[("gl", 12), ("bbb", 8)]);
    for (gm, p) in [("GM0344", "gl"), ("GM0307", "vvd"), ("GM0345", "bbb"), ("GM0353", "gl")] {
        utrecht.gemeenten.insert(gm.into(), [(p.to_string(), 1000)].into());
    }
    let mut utrecht_2023 = in_2023(Onderdeel::PV26, &[("gl", 12), ("bbb", 6)]);
    for (gm, gl) in [("GM0344", 500), ("GM0307", 0), ("GM0345", 0), ("GM0353", 1000)] {
        utrecht_2023.gemeenten.insert(gm.into(), [("gl".to_string(), gl), ("vvd".to_string(), 1000 - gl)].into());
    }
    Cijfers {
        partijen: vec![partij("bbb", BBB), partij("gl", GL), partij("vvd", VVD)],
        sets: vec![
            set(Onderdeel::PV20, &[("bbb", 15), ("gl", 9)]),
            set(Onderdeel::PV25, &[("bbb", 14), ("vvd", 9)]),
            set(Onderdeel::PV27, &[("vvd", 12), ("gl", 11)]),
            utrecht,
            in_2023(Onderdeel::PV20, &[("bbb", 10), ("gl", 12)]),
            in_2023(Onderdeel::PV27, &[("vvd", 15), ("gl", 6)]),
            utrecht_2023,
        ],
        ..Default::default()
    }
}

/// Een Kaartbeeld zonder labels: de proeven op kleur meten op de labelpunten.
fn zonder_labels(modus: Kaartmodus, partij: Option<&str>) -> Kaartbeeld {
    Kaartbeeld { modus, partij: partij.map(Into::into), labels: false, legenda: false, ..Default::default() }
}

fn ps_stand() -> Stand {
    ps_stand_met(zonder_labels(Kaartmodus::GrootstePartij, None))
}

fn ps_stand_met(kaartbeeld: Kaartbeeld) -> Stand {
    let mut s = Stand::default();
    let h = Herkomst { door: "Proef", volgnummer: 1, tijd_ms: 0 };
    s.voer_uit(&Opdracht::ZetUitzendmodus { modus: Uitzendmodus::ProvincialeStaten }, &h).unwrap();
    s.cijfers = cijfers();
    s.ether_kaartbeeld = Some(kaartbeeld);
    s
}

pub(crate) struct Proef {
    pub(crate) app: App,
    tik: u64,
}

impl Proef {
    pub(crate) fn nieuw() -> Self {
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

    pub(crate) fn stand(&mut self, volgnummer: u64, stand: Stand) {
        let mut standen = self.app.world_mut().resource_mut::<Standen>();
        let vorige = standen.huidig.replace(GenummerdeStand { volgnummer, stand });
        standen.vorige = vorige;
    }

    /// De camera van de Ether (en het Voorbeeld) op deze plek, met een nieuwe snede.
    pub(crate) fn camera(&mut self, punt: Camerapunt) {
        self.tik += 10;
        let beeld = Camerabeeld { tik: self.tik, ether: punt, voorbeeld: punt, opname: None, voorbeeld_rit: None, videowand: None };
        self.app.world_mut().resource_mut::<Camerabeelden>().neem(beeld, Instant::now());
    }

    pub(crate) fn stappen(&mut self, n: usize) {
        for _ in 0..n {
            stap(&mut self.app);
        }
    }

    pub(crate) fn beeld(&mut self) -> Rgb {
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

pub(crate) fn kaartpunt(letter: &str, snede: u32) -> Camerapunt {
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
    // de lichte grenzen tussen de Provincies (niet langs de kust: daar is de rand van het land
    // de grens)
    let licht = b
        .pixels()
        .filter(|p| p.0.iter().all(|&c| c > 150) && p.0.iter().max().unwrap() - p.0.iter().min().unwrap() < 40)
        .count();
    assert!(licht > 800, "grenzen: {licht} lichte pixels");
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
    let gedimd = crate::kaart::kleur_van(crate::kaart::eindkleur(Some(BBB.parse().unwrap()), true, true, &Default::default(), &Default::default())).to_srgba();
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

    // Toon naar Nederland totaal op Bewegen: automatisch Overvloeien van 0,8 s, een echte
    // overvloeier van de Zaal in de Kaart
    stand.camera.standpunt = kaart::NEDERLAND.into();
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
    fade.camera.standpunt = kaart::NEDERLAND.into();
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

/// De kleur die een gebied in beeld hoort te krijgen (sRGB, 0 tot 255).
fn verwacht(kleur: Option<Kleur>, gedimd: bool) -> [f32; 3] {
    let k = crate::kaart::kleur_van(crate::kaart::eindkleur(kleur, true, gedimd, &Default::default(), &Default::default())).to_srgba();
    [k.red, k.green, k.blue].map(|c| c * 255.0)
}

fn meng(a: &str, b: &str, t: f32) -> Kleur {
    let (a, b): (Kleur, Kleur) = (a.parse().unwrap(), b.parse().unwrap());
    let m = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t).round() as u8;
    Kleur { r: m(a.r, b.r), g: m(a.g, b.g), b: m(a.b, b.b) }
}

fn bekijk(p: &mut Proef, volgnummer: u64, kaartbeeld: Kaartbeeld, letter: &str) -> Rgb {
    p.stand(volgnummer, ps_stand_met(kaartbeeld));
    p.camera(kaartpunt(letter, volgnummer as u32));
    // de kleuren gaan vloeiend naar hun nieuwe doel
    p.stappen(120);
    p.beeld()
}

fn kijk_naar(b: &Rgb, stand: &Camerastand, code: &str, verwachting: [f32; 3], wat: &str) {
    let k = kleur_bij(b, pixel(stand, labelpunt(code), DIKTE));
    assert!(verschil(k, verwachting) < 6.0, "{wat} {code}: {k:?} tegen {verwachting:?}");
}

#[test]
#[ignore = "heeft Vulkan nodig (GPU of lavapipe)"]
fn alle_vier_kleurmodi_kleuren_heel_nederland() {
    let mut p = Proef::nieuw();
    let nl = kaartpunt(kaart::NEDERLAND, 0).stand;
    let k = |hex: &str| Some(hex.parse::<Kleur>().unwrap());

    // de sterkte van GL: Utrecht 60% (de top van de schaal), Noord-Holland 48%, Gelderland 0%
    let b = bekijk(&mut p, 1, zonder_labels(Kaartmodus::Partijsterkte, Some("gl")), kaart::NEDERLAND);
    bewaar(&b, "kaartmodus-sterkte-zonder-labels.png");
    kijk_naar(&b, &nl, "PV26", verwacht(k(GL), false), "sterkte");
    kijk_naar(&b, &nl, "PV25", verwacht(Some(meng("#d9dce3", GL, 0.12)), false), "sterkte");
    let nh = kleur_bij(&b, pixel(&nl, labelpunt("PV27"), DIKTE));
    assert!(verschil(nh, hex(GL)) > 15.0 && verschil(nh, hex("#d9dce3")) > 60.0, "Noord-Holland ertussen: {nh:?}");
    kijk_naar(&b, &nl, "PV31", verwacht(None, false), "geen cijfers");

    // winst en verlies van GL tegen 2023: Noord-Holland +5 (vol groen), Groningen -3, Utrecht 0,
    // Gelderland zonder uitslag van 2023 neutraal
    let b = bekijk(&mut p, 2, zonder_labels(Kaartmodus::WinstEnVerlies, Some("gl")), kaart::NEDERLAND);
    bewaar(&b, "kaartmodus-winst-zonder-labels.png");
    kijk_naar(&b, &nl, "PV27", verwacht(Some(WINST), false), "winst");
    kijk_naar(&b, &nl, "PV20", verwacht(Some(meng("#d9dce3", "#d8343a", 0.6)), false), "verlies");
    kijk_naar(&b, &nl, "PV26", verwacht(Some(BINNEN), false), "gelijk");
    kijk_naar(&b, &nl, "PV25", verwacht(None, false), "geen vergelijking");

    // binnen of nog niet binnen
    let b = bekijk(&mut p, 3, zonder_labels(Kaartmodus::Binnen, None), kaart::NEDERLAND);
    bewaar(&b, "kaartmodus-binnen-zonder-labels.png");
    for code in ["PV20", "PV25", "PV26", "PV27"] {
        kijk_naar(&b, &nl, code, verwacht(Some(BINNEN), false), "binnen");
    }
    kijk_naar(&b, &nl, "PV31", verwacht(None, false), "nog niet binnen");

    // de grootste Partij
    let b = bekijk(&mut p, 4, zonder_labels(Kaartmodus::GrootstePartij, None), kaart::NEDERLAND);
    kijk_naar(&b, &nl, "PV27", verwacht(k(VVD), false), "grootste");

    // en het beeld voor de uitzending, met legenda en labels
    for (i, (modus, partij, naam)) in [
        (Kaartmodus::GrootstePartij, None, "grootste"),
        (Kaartmodus::Partijsterkte, Some("gl"), "sterkte"),
        (Kaartmodus::WinstEnVerlies, Some("gl"), "winst"),
        (Kaartmodus::Binnen, None, "binnen"),
    ]
    .into_iter()
    .enumerate()
    {
        let kb = Kaartbeeld { modus, partij: partij.map(Into::into), ..Default::default() };
        let b = bekijk(&mut p, 10 + i as u64, kb, kaart::NEDERLAND);
        bewaar(&b, &format!("kaartmodus-{naam}.png"));
    }
}

#[test]
#[ignore = "heeft Vulkan nodig (GPU of lavapipe)"]
fn een_ingezoomde_provincie_kleurt_haar_gemeenten_in_elke_modus() {
    let mut p = Proef::nieuw();
    let utrecht = kaartpunt("kaart-PV26", 0).stand;
    let stad = kaart::naar_kaart([136_000.0, 456_000.0]); // GM0344, alleen GL
    let amersfoort = kaart::naar_kaart([155_000.0, 463_000.0]); // GM0307, alleen VVD
    let gemeente = |b: &Rgb, punt| kleur_bij(b, pixel(&utrecht, punt, DIKTE + LIFT));
    let gl: Kleur = GL.parse().unwrap();

    let b = bekijk(&mut p, 1, zonder_labels(Kaartmodus::Partijsterkte, Some("gl")), "kaart-PV26");
    bewaar(&b, "kaartmodus-sterkte-utrecht.png");
    assert!(verschil(gemeente(&b, stad), verwacht(Some(gl), false)) < 6.0, "100% GL");
    assert!(verschil(gemeente(&b, amersfoort), verwacht(Some(meng("#d9dce3", GL, 0.12)), false)) < 6.0, "0% GL");

    let b = bekijk(&mut p, 2, zonder_labels(Kaartmodus::WinstEnVerlies, Some("gl")), "kaart-PV26");
    bewaar(&b, "kaartmodus-winst-utrecht.png");
    // de stad +50 procentpunt (de top van de schaal), Amersfoort 0
    assert!(verschil(gemeente(&b, stad), verwacht(Some(WINST), false)) < 6.0, "{:?}", gemeente(&b, stad));
    assert!(verschil(gemeente(&b, amersfoort), verwacht(Some(BINNEN), false)) < 6.0);

    let b = bekijk(&mut p, 3, zonder_labels(Kaartmodus::Binnen, None), "kaart-PV26");
    assert!(verschil(gemeente(&b, stad), verwacht(Some(BINNEN), false)) < 6.0);
    // een gemeente zonder cijfers (Utrechtse Heuvelrug, GM1581) is neutraal
    let heuvelrug = kaart::naar_kaart([160_000.0, 445_000.0]);
    assert!(verschil(gemeente(&b, heuvelrug), verwacht(None, false)) < 6.0, "{:?}", gemeente(&b, heuvelrug));
    // de rest van het land blijft per Provincie, gedimd
    let gelderland = kleur_bij(&b, pixel(&utrecht, labelpunt("PV25"), DIKTE));
    assert!(verschil(gelderland, verwacht(Some(BINNEN), true)) < 4.0, "{gelderland:?}");
}

fn kaartset(p: &mut Proef) -> &crate::kaart::Kaartset {
    let mut q = p.app.world_mut().query::<&crate::kaart::Kaartset>();
    q.iter(p.app.world()).find(|s| s.bron == crate::graphic::Bron::Ether).expect("Kaartset van de Ether")
}

/// Hoeveel pixels in een vak bijna wit zijn (letters van de labels).
fn wit_in(b: &Rgb, [x, y]: [f32; 2], breed: u32, hoog: u32) -> usize {
    let (x0, y0) = ((x as u32).saturating_sub(breed / 2), (y as u32).saturating_sub(hoog / 2));
    (x0..x0 + breed)
        .flat_map(|x| (y0..y0 + hoog).map(move |y| (x, y)))
        .filter(|&(x, y)| x < BREEDTE && y < HOOGTE && b.get_pixel(x, y).0.iter().all(|&c| c > 215))
        .count()
}

#[test]
#[ignore = "heeft Vulkan nodig (GPU of lavapipe)"]
fn labels_met_naam_en_waarde_en_een_legenda_bovenin() {
    let mut p = Proef::nieuw();
    let b = bekijk(&mut p, 1, Kaartbeeld::default(), kaart::NEDERLAND);
    bewaar(&b, "kaart-labels-en-legenda.png");
    let set = kaartset(&mut p);
    assert_eq!(set.labels.iter().filter(|l| l.zichtbaar).count(), 12, "alle twaalf Provincies");
    let groningen = set.labels.iter().find(|l| l.provincie == Onderdeel::PV20).unwrap();
    assert_eq!(groningen.tekst.as_deref(), Some("BBB 15"));
    let limburg = set.labels.iter().find(|l| l.provincie == Onderdeel::PV31).unwrap();
    assert_eq!(limburg.tekst, None, "zonder cijfers alleen de naam");
    let utrecht = set.labels.iter().find(|l| l.provincie == Onderdeel::PV26).unwrap().plek.unwrap();
    let (legenda, plek) = set.legenda.clone().expect("legenda");
    assert_eq!(legenda.titel, "Grootste partij");
    assert_eq!(plek.y, gedeeld::kaartbeeld::LEGENDA_BOVEN);
    // wit van de naam rond het labelpunt, de donkere balk van de legenda bovenin
    let met_label = wit_in(&b, utrecht, 160, 60);
    let balk = kleur_bij(&b, (960, (plek.y + 6) as u32));
    assert!(verschil(balk, hex("#070b14")) < 20.0, "de balk van de legenda: {balk:?}");

    // los uit te zetten
    let b = bekijk(&mut p, 2, Kaartbeeld { labels: false, ..Default::default() }, kaart::NEDERLAND);
    assert!(kaartset(&mut p).labels.iter().all(|l| !l.zichtbaar));
    // zonder label blijven alleen de witte grenzen over
    let zonder = wit_in(&b, utrecht, 160, 60);
    assert!(met_label > zonder + 150, "label Utrecht: {met_label} witte pixels, zonder label {zonder}");
    assert!(kaartset(&mut p).legenda.is_some());
    bekijk(&mut p, 3, Kaartbeeld { legenda: false, ..Default::default() }, kaart::NEDERLAND);
    assert!(kaartset(&mut p).legenda.is_none());

    // ingezoomd: alleen het label van de opgetilde Provincie, en de legenda over haar gemeenten
    let b = bekijk(&mut p, 4, Kaartbeeld::default(), "kaart-PV26");
    bewaar(&b, "kaart-labels-utrecht.png");
    let set = kaartset(&mut p);
    let zichtbaar: Vec<_> = set.labels.iter().filter(|l| l.zichtbaar).map(|l| l.provincie).collect();
    assert_eq!(zichtbaar, [Onderdeel::PV26]);
    let namen: Vec<_> = set.legenda.as_ref().unwrap().0.vakken.iter().map(|v| v.tekst.clone()).collect();
    assert_eq!(namen, ["GL", "BBB", "VVD"]);
}

#[test]
#[ignore = "heeft Vulkan nodig (GPU of lavapipe)"]
fn de_labels_raken_elkaar_niet_ook_met_kleinste_letter_30() {
    let mut p = Proef::nieuw();
    let mut stand = ps_stand_met(Kaartbeeld { modus: Kaartmodus::Binnen, ..Default::default() });
    stand.stijl.kleinste_letter = 30;
    // de helft van de Provincies binnen: labels van één en van twee regels door elkaar
    stand.cijfers.sets.retain(|s| matches!(s.onderdeel, Onderdeel::PV20 | Onderdeel::PV27 | Onderdeel::PV26));
    p.stand(1, stand);
    p.camera(kaartpunt(kaart::NEDERLAND, 1));
    p.stappen(120);
    let b = p.beeld();
    bewaar(&b, "kaart-binnen-kleinste-letter-30.png");
    let set = kaartset(&mut p);
    let labels: Vec<_> = set.labels.iter().filter(|l| l.zichtbaar).collect();
    assert_eq!(labels.len(), 12, "alle twaalf Provincies");
    let groningen = labels.iter().find(|l| l.provincie == Onderdeel::PV20).unwrap();
    assert!(groningen.maat[1] > 2.0 * 30.0, "naam en waarde van minstens 30 px: {:?}", groningen.maat);
    for (i, a) in labels.iter().enumerate() {
        for c in &labels[i + 1..] {
            let (pa, pc) = (a.plek.unwrap(), c.plek.unwrap());
            let los = (pa[0] - pc[0]).abs() >= (a.maat[0] + c.maat[0]) / 2.0 || (pa[1] - pc[1]).abs() >= (a.maat[1] + c.maat[1]) / 2.0;
            assert!(los, "{:?} {pa:?} {:?} raakt {:?} {pc:?} {:?}", a.provincie, a.maat, c.provincie, c.maat);
        }
    }
}

#[test]
#[ignore = "heeft Vulkan nodig (GPU of lavapipe)"]
fn de_legenda_wijkt_uit_voor_een_graphic_bovenin() {
    let mut p = Proef::nieuw();
    let mut stand = ps_stand_met(Kaartbeeld { labels: false, ..Default::default() });
    // een Titelkaart met de kop bovenin, in plaats van onderin
    let mut sjabloon = gedeeld::sjabloon::vast_sjabloon("titelkaart").unwrap();
    sjabloon.blokken.retain(|b| b.plek.y > 700);
    for b in &mut sjabloon.blokken {
        b.plek.y -= 770;
    }
    let bovenste = sjabloon.blokken.iter().map(|b| b.plek.y + b.plek.hoogte as i32).max().unwrap();
    stand.ether = Some(gedeeld::GraphicInBeeld {
        id: 1,
        versie: 1,
        graphic: gedeeld::Graphic::Titelkaart { kop: "Provinciale Staten".into(), regel: "Uitslagen".into() },
        standpunt: None,
        getoond: 2,
        sinds_ms: 0,
        getoond_door: "Proef".into(),
        stijl: stand.stijl.clone(),
        sjabloon: Some(sjabloon),
    });
    p.stand(1, stand);
    p.camera(kaartpunt(kaart::NEDERLAND, 1));
    p.stappen(60);
    let b = p.beeld();
    bewaar(&b, "kaart-legenda-uitgeweken.png");
    let (_, plek) = kaartset(&mut p).legenda.clone().expect("legenda");
    assert_eq!(plek.y, bovenste + gedeeld::kaartbeeld::LEGENDA_MARGE);
    let balk = kleur_bij(&b, (960, (plek.y + 6) as u32));
    assert!(verschil(balk, hex("#070b14")) < 20.0, "de balk onder de kop: {balk:?}");
}

#[test]
#[ignore = "heeft Vulkan nodig (GPU of lavapipe)"]
fn terug_van_de_kaart_naar_de_zaal_vloeit_echt_over() {
    let mut p = Proef::nieuw();
    let mut stand = ps_stand();
    stand.camera.standpunt = kaart::NEDERLAND.into();
    p.stand(1, stand.clone());
    p.camera(kaartpunt(kaart::NEDERLAND, 0));
    p.stappen(5);
    let kaart_beeld = p.beeld();

    // Toon naar Standpunt A op Bewegen: de Kaart schuift van de Zaal af
    stand.camera.standpunt = "A".into();
    stand.camera.overvloei_sinds = 2;
    stand.camera.overvloei_nu_ms = Some(kaart::WERELDWISSEL_OVERVLOEI_MS);
    p.stand(2, stand);
    p.camera(zaalpunt(1));
    p.stappen(19);
    let halverwege = p.beeld();
    bewaar(&halverwege, "wissel-terug-halverwege.png");
    let utrecht = pixel(&kaartpunt(kaart::NEDERLAND, 0).stand, labelpunt("PV26"), DIKTE);
    let (rh, rk) = (kleur_bij(&halverwege, utrecht)[0], kleur_bij(&kaart_beeld, utrecht)[0]);
    assert!(rh > rk * 0.3 && rh < rk * 0.9, "de Kaart is halverwege nog half te zien: {rh} tegen {rk}");
    assert!(kaartset(&mut p).dekking > 0.2 && kaartset(&mut p).dekking < 0.8);
    p.stappen(40);
    let eind = p.beeld();
    assert!(kleur_bij(&eind, utrecht)[0] < rk * 0.3, "daarna alleen de Zaal");
    assert_eq!(kaartset(&mut p).dekking, 0.0);
}

/// De dekking van de naam in het eerste zichtbare label, en van de balk van de legenda.
fn dekking_van_label_en_legenda(p: &mut Proef) -> (f32, f32) {
    let set = kaartset(p);
    let label = set.labels.iter().find(|l| l.zichtbaar).map(|l| l.naam).expect("een label in beeld");
    let balk = set.legenda_balk;
    let world = p.app.world_mut();
    let naam = world.get::<TextColor>(label).unwrap().0.alpha();
    let achter = world.get::<BackgroundColor>(balk).unwrap().0.alpha();
    (naam, achter)
}

#[test]
#[ignore = "heeft Vulkan nodig (GPU of lavapipe)"]
fn legenda_en_labels_vloeien_mee_met_de_kaart() {
    let mut p = Proef::nieuw();
    let mut stand = ps_stand_met(Kaartbeeld::default());
    p.stand(1, stand.clone());
    p.camera(zaalpunt(0));
    p.stappen(5);

    // van de Zaal naar heel Nederland: halverwege staan legenda en labels er half
    stand.camera.standpunt = kaart::NEDERLAND.into();
    stand.camera.overvloei_sinds = 2;
    stand.camera.overvloei_nu_ms = Some(kaart::WERELDWISSEL_OVERVLOEI_MS);
    p.stand(2, stand.clone());
    p.camera(kaartpunt(kaart::NEDERLAND, 1));
    p.stappen(19);
    bewaar(&p.beeld(), "legenda-en-labels-overvloeien-halverwege.png");
    let (naam, balk) = dekking_van_label_en_legenda(&mut p);
    assert!(naam > 0.15 && naam < 0.85, "het label vloeit mee in: {naam}");
    assert!(balk > 0.1 && balk < 0.75, "de legenda vloeit mee in: {balk}");
    p.stappen(40);
    let (naam, _) = dekking_van_label_en_legenda(&mut p);
    assert_eq!(naam, 1.0);

    // en terug naar de Zaal: ze vloeien mee weg in plaats van eruit te springen
    stand.camera.standpunt = "A".into();
    stand.camera.overvloei_sinds = 3;
    p.stand(3, stand);
    p.camera(zaalpunt(2));
    p.stappen(19);
    bewaar(&p.beeld(), "legenda-en-labels-terug-halverwege.png");
    let (naam, _) = dekking_van_label_en_legenda(&mut p);
    assert!(naam > 0.15 && naam < 0.85, "het label vloeit mee weg: {naam}");
    p.stappen(40);
    assert!(kaartset(&mut p).labels.iter().all(|l| !l.zichtbaar));
}

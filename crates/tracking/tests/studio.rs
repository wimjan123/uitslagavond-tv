//! De tracker in een verzonnen studio: een wand en een tafelvoorkant met een willekeurig patroon.

use glam::{DMat3, DVec2, DVec3};
use tracking::{Beeld, Kijk, Opstelling, Referentie, Status, Tracker};

/// Een vast patroon van grote en kleine vlekken, 0 tot 255.
fn patroon(u: f64, v: f64) -> f64 {
    let hash = |i: i64, j: i64| {
        let mut h = (i.wrapping_mul(374_761_393) ^ j.wrapping_mul(668_265_263)) as u64;
        h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
        ((h ^ (h >> 16)) & 0xffff) as f64 / 65535.0
    };
    let ruis = |u: f64, v: f64| {
        let (i, j) = (u.floor(), v.floor());
        let zacht = |t: f64| t * t * (3.0 - 2.0 * t);
        let (fu, fv) = (zacht(u - i), zacht(v - j));
        let (i, j) = (i as i64, j as i64);
        let boven = hash(i, j) * (1.0 - fu) + hash(i + 1, j) * fu;
        let onder = hash(i, j + 1) * (1.0 - fu) + hash(i + 1, j + 1) * fu;
        boven * (1.0 - fv) + onder * fv
    };
    (0.4 * ruis(u * 1.7, v * 1.7) + 0.35 * ruis(u * 9.0, v * 9.0) + 0.25 * ruis(u * 23.0 + 7.0, v * 23.0)) * 255.0
}

/// Wat een camera ziet: de voorkant van een tafel op z = 0 met daarachter een wand op z = -4.
/// `los` zet een bewegend vlak over een deel van de wand, zoals een ledscherm.
fn kijk_naar(k: &Kijk, b: usize, h: usize, los: Option<f64>) -> (Vec<u8>, Vec<f32>) {
    let (mut grijs, mut diepte) = (Vec::with_capacity(b * h), Vec::with_capacity(b * h));
    for y in 0..h {
        for x in 0..b {
            let straal = k.punt(DVec2::new(x as f64 + 0.5, y as f64 + 0.5), 1.0, b, h) - k.positie;
            let raak = |z: f64| {
                let t = (z - k.positie.z) / straal.z;
                (t, k.positie + straal * t)
            };
            let (t, p) = raak(0.0);
            if p.y < 0.9 && p.x.abs() < 1.6 {
                grijs.push(patroon(p.x, p.y) as u8);
                diepte.push(t as f32);
                continue;
            }
            let (t, p) = raak(-4.0);
            if (0.0..1.8).contains(&p.x) && p.y > 1.0 {
                grijs.push(patroon(p.x + los.unwrap_or(0.0), p.y * 1.3 + 40.0) as u8);
                diepte.push(0.0);
            } else {
                grijs.push(patroon(p.x + 100.0, p.y) as u8);
                diepte.push(t as f32);
            }
        }
    }
    (grijs, diepte)
}

fn camera(positie: DVec3, draai: f64, helling: f64, half: f64) -> Kijk {
    Kijk { positie, draaiing: DMat3::from_rotation_y(draai) * DMat3::from_rotation_x(helling), half }
}

const PLEK: DVec3 = DVec3::new(0.3, 1.4, 6.0);
const B: usize = 960;
const H: usize = 540;

fn tracker(opstelling: Opstelling) -> Tracker {
    let kijk = camera(PLEK, 0.02, -0.03, 0.36);
    let (grijs, diepte) = kijk_naar(&kijk, 1600, 900, None);
    Tracker::nieuw(Referentie { beeld: Beeld::nieuw(1600, 900, grijs), diepte, kijk }, opstelling)
}

/// Hoeveel pixels een punt op de tafel verschuift door de fout in de camera.
fn fout(echt: &Kijk, gevonden: &Kijk) -> f64 {
    [[-0.4, 0.9, 0.0], [0.4, 0.9, 0.0], [-0.4, 1.8, 0.0], [0.4, 1.8, 0.0]]
        .map(|p| (echt.in_beeld(p.into(), B, H).unwrap() - gevonden.in_beeld(p.into(), B, H).unwrap()).length())
        .into_iter()
        .fold(0.0, f64::max)
}

#[test]
fn op_een_statief_volgt_hij_draaien_en_zoomen_terwijl_een_scherm_beweegt() {
    let mut t = tracker(Opstelling::Statief);
    assert!(t.aantal_punten() > 100, "{}", t.aantal_punten());
    for i in 0..25 {
        let f = f64::from(i) / 25.0;
        let echt = camera(PLEK, 0.02 + 0.06 * (f * 6.0).sin(), -0.03 + 0.02 * (f * 9.0).sin(), 0.2 - 0.05 * f);
        let (grijs, _) = kijk_naar(&echt, B, H, Some(f * 0.7));
        let m = t.volg(&Beeld::nieuw(B, H, grijs));
        assert_eq!(m.status, Status::Vast, "beeld {i}");
        assert!(fout(&echt, &m.kijk) < 0.5, "beeld {i}: {} px, {m:?}", fout(&echt, &m.kijk));
        assert_eq!(m.kijk.positie, PLEK, "een statief blijft staan");
    }
}

#[test]
fn hij_volgt_ook_een_camera_die_rijdt() {
    let mut t = tracker(Opstelling::Rijdt);
    for i in 0..25 {
        let f = f64::from(i) / 25.0;
        let plek = PLEK + DVec3::new(0.35 * (f * 5.0).sin(), 0.1 * f, -0.3 * f);
        let echt = camera(plek, 0.02 + 0.04 * (f * 5.0).sin(), -0.03, 0.21);
        let (grijs, _) = kijk_naar(&echt, B, H, Some(f));
        let m = t.volg(&Beeld::nieuw(B, H, grijs));
        assert_eq!(m.status, Status::Vast, "beeld {i}");
        assert!(fout(&echt, &m.kijk) < 0.8, "beeld {i}: {} px, {m:?}", fout(&echt, &m.kijk));
    }
}

#[test]
fn zonder_studio_in_beeld_is_hij_de_camera_kwijt_en_daarna_vindt_hij_hem_terug() {
    let mut t = tracker(Opstelling::Statief);
    let echt = camera(PLEK, 0.05, -0.04, 0.2);
    let goed = Beeld::nieuw(B, H, kijk_naar(&echt, B, H, None).0);
    assert_eq!(t.volg(&goed).status, Status::Vast);
    // even onscherp: dezelfde camera, maar geen houvast
    let klein = goed.verklein(20);
    let onscherp = Beeld::nieuw(B, H, (0..B * H).map(|i| klein.grijs[(i / B / 20) * klein.breedte + i % B / 20]).collect());
    let statussen: Vec<_> = (0..12).map(|_| t.volg(&onscherp).status).collect();
    assert_eq!(statussen[0], Status::Onzeker, "een paar slechte beelden overbrugt hij");
    assert_eq!(statussen[11], Status::Kwijt, "daarna toont hij geen AR meer");
    for _ in 0..10 {
        t.volg(&goed);
    }
    let iets_anders = Beeld::nieuw(B, H, (0..B * H).map(|i| (255.0 - patroon((i % B) as f64 / 90.0 + 900.0, (i / B) as f64 / 90.0)) as u8 / 2 + 120).collect());
    assert_eq!(t.volg(&goed).status, Status::Vast);
    assert_eq!(t.volg(&iets_anders).status, Status::Kwijt, "na een knip meteen, zonder door te gaan");
    let elders = camera(PLEK, -0.08, 0.0, 0.17);
    let elders_beeld = Beeld::nieuw(B, H, kijk_naar(&elders, B, H, None).0);
    // hij zoekt niet in elk beeld alles af: binnen een vijfde seconde bij 50 beelden per seconde
    let m = (0..10).map(|_| t.volg(&elders_beeld)).last().unwrap();
    assert!(m.status == Status::Vast && fout(&elders, &m.kijk) < 0.5, "{m:?}");
}

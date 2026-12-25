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
    studio_met(k, b, h, los, |p| patroon(p.x + 100.0, p.y))
}

/// Dezelfde studio met een eigen beeld op de wand.
fn studio_met(k: &Kijk, b: usize, h: usize, los: Option<f64>, wand: impl Fn(DVec3) -> f64) -> (Vec<u8>, Vec<f32>) {
    let (mut grijs, mut diepte) = (Vec::with_capacity(b * h), Vec::with_capacity(b * h));
    let oorsprong = k.punt(DVec2::new(0.5, 0.5), 1.0, b, h) - k.positie;
    let dx = (k.punt(DVec2::new(1.5, 0.5), 1.0, b, h) - k.positie) - oorsprong;
    let dy = (k.punt(DVec2::new(0.5, 1.5), 1.0, b, h) - k.positie) - oorsprong;
    let inv_z_tafel = 0.0 - k.positie.z;
    let inv_z_wand = -4.0 - k.positie.z;
    for y in 0..h {
        let rij = oorsprong + dy * y as f64;
        for x in 0..b {
            let straal = rij + dx * x as f64;
            let t = inv_z_tafel / straal.z;
            let p = k.positie + straal * t;
            if p.y < 0.9 && p.x.abs() < 1.6 {
                grijs.push(patroon(p.x, p.y) as u8);
                diepte.push(t as f32);
                continue;
            }
            let t = inv_z_wand / straal.z;
            let p = k.positie + straal * t;
            if (0.0..1.8).contains(&p.x) && p.y > 1.0 {
                grijs.push(patroon(p.x + los.unwrap_or(0.0), p.y * 1.3 + 40.0) as u8);
                diepte.push(0.0);
            } else {
                grijs.push(wand(p) as u8);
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

fn kloon_ref(r: &Referentie) -> Referentie {
    Referentie { beeld: r.beeld.clone(), diepte: r.diepte.clone(), kijk: r.kijk }
}

fn tracker(opstelling: Opstelling) -> Tracker {
    static STANDAARD: std::sync::OnceLock<Referentie> = std::sync::OnceLock::new();
    let basis = STANDAARD.get_or_init(|| {
        let kijk = camera(PLEK, 0.02, -0.03, 0.36);
        let (grijs, diepte) = kijk_naar(&kijk, 1600, 900, None);
        Referentie { beeld: Beeld::nieuw(1600, 900, grijs), diepte, kijk }
    });
    Tracker::nieuw(vec![kloon_ref(basis)], opstelling)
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

#[test]
fn een_egale_wand_lijkt_overal_op_maar_telt_niet_als_houvast() {
    // boven op de wand alleen een verloop, zoals een blauwe ledwand; eronder zitten herkenbare punten
    let wand = |p: DVec3| if p.y < 1.3 { patroon(p.x + 100.0, p.y) } else { (60.0 + p.y * 24.0 + p.x * 6.0).clamp(0.0, 255.0) };
    let kijk = camera(PLEK, 0.0, 0.02, 0.36);
    let (grijs, diepte) = studio_met(&kijk, 1600, 900, None, wand);
    let mut t = Tracker::nieuw(vec![Referentie { beeld: Beeld::nieuw(1600, 900, grijs), diepte, kijk }], Opstelling::Statief);
    for (draai, helling) in [(0.03, 0.0), (-0.05, 0.04), (0.06, 0.05), (-0.02, 0.06), (0.0, 0.02)] {
        let echt = camera(PLEK, draai, helling, 0.2);
        // iemand die er in de referentie niet was, staat voor een groot deel van de wand
        let met_gast = |p: DVec3| if p.x < -0.4 && p.y > 0.95 { patroon(p.x * 0.7 + 300.0, p.y * 0.7) } else { wand(p) };
        t.opnieuw();
        let m = t.volg(&Beeld::nieuw(B, H, studio_met(&echt, B, H, None, met_gast).0));
        assert_eq!(m.status, Status::Vast, "camera op {draai} en {helling}");
        assert!(fout(&echt, &m.kijk) < 0.5, "{} px", fout(&echt, &m.kijk));
    }
}

/// Een referentie van de verzonnen studio; `ernaast` is hoeveel haar opgegeven plek niet klopt.
fn referentie(echt: Kijk, ernaast: DVec3) -> Referentie {
    let (grijs, diepte) = kijk_naar(&echt, 1600, 900, None);
    Referentie { beeld: Beeld::nieuw(1600, 900, grijs), diepte, kijk: Kijk { positie: echt.positie + ernaast, ..echt } }
}

#[test]
fn een_tweede_referentie_die_net_anders_past_zit_de_eerste_niet_in_de_weg() {
    // de tweede denkt dat hij een stukje verderop stond, zoals bij een model dat niet precies klopt
    let tweede = referentie(camera(PLEK, 0.0, -0.02, 0.38), DVec3::new(0.1, 0.0, 0.05));
    let mut t = Tracker::nieuw(vec![referentie(camera(PLEK, 0.02, -0.03, 0.36), DVec3::ZERO), tweede], Opstelling::Rijdt);
    for i in 0..12 {
        let f = f64::from(i) / 12.0;
        let echt = camera(PLEK + DVec3::new(0.2 * f, 0.0, -0.1 * f), 0.02 + 0.03 * f, -0.03, 0.21);
        let m = t.volg(&Beeld::nieuw(B, H, kijk_naar(&echt, B, H, None).0));
        assert_eq!(m.status, Status::Vast, "beeld {i}");
        assert!(fout(&echt, &m.kijk) < 0.8, "beeld {i}: {} px, {m:?}", fout(&echt, &m.kijk));
    }
}

#[test]
fn draait_de_camera_uit_de_ene_referentie_dan_neemt_de_andere_het_zonder_gat_over() {
    let eerste = referentie(camera(PLEK, 0.02, -0.03, 0.25), DVec3::ZERO);
    let tweede = referentie(camera(PLEK, 0.8, -0.03, 0.36), DVec3::ZERO);
    let beelden: Vec<(Kijk, Beeld)> = (0..80)
        .map(|i| {
            let echt = camera(PLEK, 0.02 + 0.01 * f64::from(i), -0.03, 0.21);
            (echt, Beeld::nieuw(B, H, kijk_naar(&echt, B, H, None).0))
        })
        .collect();
    let volg = |mut t: Tracker| -> Vec<(Status, f64)> {
        beelden
            .iter()
            .map(|(echt, beeld)| {
                let m = t.volg(beeld);
                let p = echt.punt(DVec2::new(B as f64 / 2.0, H as f64 / 2.0), 8.0, B, H);
                (m.status, m.kijk.in_beeld(p, B, H).map_or(1e3, |q| (q - DVec2::new(B as f64, H as f64) / 2.0).length()))
            })
            .collect()
    };
    let samen = volg(Tracker::nieuw(vec![kloon_ref(&eerste), tweede], Opstelling::Statief));
    assert!(samen.iter().all(|(s, f)| *s == Status::Vast && *f < 0.5), "{samen:?}");
    let alleen = volg(Tracker::nieuw(vec![eerste], Opstelling::Statief));
    assert_ne!(alleen[79].0, Status::Vast, "met alleen de eerste raakt hij de camera kwijt");
}

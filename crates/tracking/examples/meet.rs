//! Meet de tracker op een proefcamera waarvan de echte stand bekend is:
//!
//!     cargo run --release -p tracking --example meet -- <map met beelden en echt.json> <pakket> <referenties> [rijdt] [los]
//!
//! Met `los` zoekt hij elk beeld zonder de vorige te kennen. De fout is hoeveel pixels de hoeken van een paneel op de tafel verschuiven, bij 1080p.

use std::path::Path;
use std::time::Instant;

use glam::{DMat3, DVec3};
use tracking::{Kijk, Opstelling, Status, Tracker};

include!("hulp/lees.rs");

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (map, pakket) = (Path::new(&a[0]), Path::new(&a[1]));
    let (referenties, grijs) = lees(pakket, &a[2]);
    let g = |v: &serde_json::Value| v.as_f64().unwrap();
    let mut t = Tracker::nieuw(referenties, if a.iter().any(|a| a == "rijdt") { Opstelling::Rijdt } else { Opstelling::Statief });
    println!("{} punten in de referentie", t.aantal_punten());
    let echt: serde_json::Value = serde_json::from_slice(&std::fs::read(map.join("echt.json")).expect("echt.json")).expect("json");
    let (mut fouten, mut tijden, mut sprongen, mut kwijt) = (vec![], vec![], vec![], 0);
    let mut vorige: Option<DVec3> = None;
    for (i, e) in echt.as_array().unwrap().iter().enumerate() {
        let m = |rij: usize, kolom: usize| g(&e["wereld"][rij][kolom]);
        // Blender (z omhoog) naar de Renderer (y omhoog)
        let as_ = |k: usize| DVec3::new(m(0, k), m(2, k), -m(1, k));
        let waar = Kijk { positie: as_(3), draaiing: DMat3::from_cols(as_(0), as_(1), as_(2)), half: 0.5 * 9.0 / 16.0 / g(&e["brandpunt"]) };
        let beeld = grijs(&map.join(format!("{i:04}.png")));
        if a.iter().any(|a| a == "los") {
            t.opnieuw();
        }
        let nu = Instant::now();
        let uit = t.volg(&beeld);
        tijden.push(nu.elapsed().as_secs_f64() * 1000.0);
        if uit.status != Status::Vast {
            println!("{i:4}: {:?}", uit.status);
            kwijt += 1;
            continue;
        }
        let hoeken = [[-0.84, 1.25, 0.1], [-0.04, 1.25, 0.1], [-0.84, 2.15, 0.1], [-0.04, 2.15, 0.1]];
        let verschil = hoeken.map(|p| {
            let p = DVec3::from(p);
            uit.kijk.in_beeld(p, 1920, 1080).unwrap() - waar.in_beeld(p, 1920, 1080).unwrap()
        });
        let f = verschil.iter().map(|v| v.length()).fold(0.0, f64::max);
        let gem = verschil.iter().fold(glam::DVec2::ZERO, |s, v| s + *v / 4.0);
        if let Some(v) = vorige {
            sprongen.push((gem - v.truncate()).length());
        }
        vorige = Some(gem.extend(0.0));
        if i % 50 == 0 || f > 3.0 {
            println!("{i:4}: fout {f:.2} px, {} punten, eigen fout {:.2} px, plek {:.0} mm ernaast", uit.punten, uit.fout_px, (uit.kijk.positie - waar.positie).length() * 1000.0);
        }
        fouten.push(f);
    }
    let deel = |v: &mut Vec<f64>, d: f64| {
        v.sort_by(f64::total_cmp);
        v[((v.len() - 1) as f64 * d) as usize]
    };
    println!("fout: midden {:.2} px, 95% {:.2} px, hoogst {:.2} px; niet vast: {kwijt} van {}", deel(&mut fouten, 0.5), deel(&mut fouten, 0.95), deel(&mut fouten, 1.0), fouten.len() + kwijt);
    println!("trilling van beeld tot beeld: midden {:.2} px, 95% {:.2} px", deel(&mut sprongen, 0.5), deel(&mut sprongen, 0.95));
    println!("rekentijd: midden {:.1} ms, 99% {:.1} ms, hoogst {:.1} ms", deel(&mut tijden, 0.5), deel(&mut tijden, 0.99), deel(&mut tijden, 1.0));
}

//! Laat zien wat de tracker van een map met beelden maakt, zonder dat de echte stand bekend is:
//!
//!     cargo run --release -p tracking --example bekijk -- <map> <pakket> <referenties> <aantal> [uit.csv] [rijdt]

use std::path::Path;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (referenties, _) = lees(Path::new(&a[1]), &a[2]);
    let mut t = tracking::Tracker::nieuw(referenties, if a.iter().any(|a| a == "rijdt") { tracking::Opstelling::Rijdt } else { tracking::Opstelling::Statief });
    println!("{} punten in de referentie", t.aantal_punten());
    let mut regels = String::new();
    let mut paden: Vec<_> = std::fs::read_dir(&a[0]).expect("map").map(|p| p.expect("bestand").path()).filter(|p| p.extension().is_some_and(|e| e == "png" || e == "jpg")).collect();
    paden.sort();
    for (i, pad) in paden.iter().take(a[3].parse().unwrap()).enumerate() {
        let b = image::open(pad).expect("beeld").to_luma8();
        let nu = std::time::Instant::now();
        let m = t.volg(&tracking::Beeld::nieuw(b.width() as usize, b.height() as usize, b.into_raw()));
        let ms = nu.elapsed().as_secs_f64() * 1000.0;
        let p = [[-0.84, 1.25, 0.1], [-0.04, 1.25, 0.1], [-0.84, 2.15, 0.1], [-0.04, 2.15, 0.1]]
            .map(|p| m.kijk.in_beeld(p.into(), 1920, 1080).unwrap_or_default());
        regels += &format!("{i},{:?},{},{:.3},{ms:.1}{}\n", m.status, m.punten, m.fout_px, p.map(|p| format!(",{:.3},{:.3}", p.x, p.y)).concat());
    }
    match a.get(4) {
        Some(pad) => std::fs::write(pad, regels).unwrap(),
        None => print!("{regels}"),
    }
}

include!("hulp/lees.rs");

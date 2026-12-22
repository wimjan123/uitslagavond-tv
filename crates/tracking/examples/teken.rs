//! Tekent waar het AR-paneel komt te staan in een los beeld, om een treffer met het oog te keuren:
//!
//!     cargo run --release -p tracking --example teken -- <beeld> <pakket> <referenties> <uit.png>

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (referenties, grijs) = lees(std::path::Path::new(&a[1]), &a[2]);
    let aantal = referenties.len();
    let mut t = tracking::Tracker::nieuw(referenties, tracking::Opstelling::Rijdt);
    let beeld = grijs(std::path::Path::new(&a[0]));
    // elke zoekbeurt probeert de volgende referentie
    let Some(m) = (0..aantal).map(|_| t.volg(&beeld)).find(|m| m.status == tracking::Status::Vast) else {
        eprintln!("niet herkend, dus niets getekend");
        std::process::exit(1);
    };
    println!("{:?}, {} punten, {:.2} px", m.status, m.punten, m.fout_px);
    let mut b = image::open(&a[0]).expect("beeld").to_rgb8();
    let mut lijn = |p: [f64; 3], q: [f64; 3], kleur: [u8; 3]| {
        for i in 0..=2000 {
            let f = f64::from(i) / 2000.0;
            let punt = [0, 1, 2].map(|k| p[k] + (q[k] - p[k]) * f);
            let Some(v) = m.kijk.in_beeld(punt.into(), b.width() as usize, b.height() as usize) else { continue };
            for (dx, dy) in (-1..=1).flat_map(|x| (-1..=1).map(move |y| (x, y))) {
                let (x, y) = (v.x as i64 + dx, v.y as i64 + dy);
                if x >= 0 && y >= 0 && x < i64::from(b.width()) && y < i64::from(b.height()) {
                    b.put_pixel(x as u32, y as u32, image::Rgb(kleur));
                }
            }
        }
    };
    // het paneel, en de voorkant van de tafel zoals het model die kent
    let (l, r, o, h, z) = (-0.84, -0.04, 1.2515, 2.147, 0.1);
    for (p, q) in [([l, o, z], [r, o, z]), ([r, o, z], [r, h, z]), ([r, h, z], [l, h, z]), ([l, h, z], [l, o, z])] {
        lijn(p, q, [255, 255, 255]);
    }
    for (p, q) in [([-1.193, o, 0.83], [1.153, o, 0.83]), ([-0.593, o, 0.83], [-0.593, 0.3, 0.83]), ([0.562, o, 0.83], [0.562, 0.3, 0.83])] {
        lijn(p, q, [80, 255, 80]);
    }
    b.save(&a[3]).expect("opslaan");
}

include!("hulp/lees.rs");

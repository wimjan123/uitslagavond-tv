//! Schrijft op waar elk punt van een referentie in een reeks beelden staat, om de referentie te
//! ijken (`scripts/ijk-referentie.py`):
//!
//!     ls beelden/*.jpg | cargo run --release -p tracking --example waarneem -- <pakket> <referenties> <uit.json>

use tracking::glam::DVec3;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (referenties, grijs) = lees(std::path::Path::new(&a[0]), &a[1]);
    let kijk = |k: &tracking::Kijk| {
        let r = |v: DVec3| vec![v.x, v.y, v.z];
        serde_json::json!({"positie": r(k.positie), "assen": [r(k.draaiing.x_axis), r(k.draaiing.y_axis), r(k.draaiing.z_axis)], "half": k.half})
    };
    let referentie: Vec<_> = referenties.iter().map(|r| serde_json::json!({"maat": [r.beeld.breedte, r.beeld.hoogte], "kijk": kijk(&r.kijk)})).collect();
    let aantal = referenties.len();
    let mut t = tracking::Tracker::nieuw(referenties, tracking::Opstelling::Rijdt);
    let punten: Vec<_> = t.punten().map(|(r, p, w)| serde_json::json!([r, p.x, p.y, w.x, w.y, w.z])).collect();
    let (mut beelden, mut vast) = (Vec::new(), 0);
    for pad in std::io::stdin().lines().map_while(Result::ok) {
        let b = grijs(std::path::Path::new(&pad));
        t.opnieuw();
        let m = (0..aantal).map(|_| t.volg(&b)).find(|m| m.status == tracking::Status::Vast);
        if let Some(m) = m {
            vast += 1;
            let w: Vec<_> = t.waarnemingen(&b, &m.kijk, 6).iter().map(|w| serde_json::json!([w.punt, w.pixel.x, w.pixel.y])).collect();
            beelden.push(serde_json::json!({"beeld": pad, "kijk": kijk(&m.kijk), "punten": w, "fout": m.fout_px}));
        }
    }
    println!("{vast} beelden vast");
    std::fs::write(&a[2], serde_json::json!({"referenties": referentie, "punten": punten, "beelden": beelden}).to_string()).expect("opslaan");
}

include!("hulp/lees.rs");

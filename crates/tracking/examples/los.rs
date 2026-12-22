//! Zoekt in elk beeld apart, om te zien welke shots bij een referentie horen.
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (referentie, grijs) = lees(std::path::Path::new(&a[1]), &a[2]);
    let mut t = tracking::Tracker::nieuw(referentie, if a.iter().any(|a| a == "rijdt") { tracking::Opstelling::Rijdt } else { tracking::Opstelling::Statief });
    for i in 0..a[3].parse::<usize>().unwrap() {
        t.opnieuw();
        let m = t.volg(&grijs(&std::path::Path::new(&a[0]).join(format!("{i:04}.png"))));
        if m.status == tracking::Status::Vast {
            let p = m.kijk.in_beeld([-0.44, 1.25, 0.1].into(), 1920, 1080).unwrap_or_default();
            println!("{i} {} punten, {:.2} px, zoom {:.3}, paneel op {:.0},{:.0}", m.punten, m.fout_px, m.kijk.half, p.x, p.y);
        }
    }
}

include!("hulp/lees.rs");

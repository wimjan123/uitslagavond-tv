//! Zoekt in losse beelden, elk zonder voorgeschiedenis, om te zien welke shots bij een referentie
//! horen. Leest paden van de invoer en schrijft per treffer een regel:
//!
//!     ls beelden/*.jpg | cargo run --release -p tracking --example los -- <pakket> <referenties> [rijdt]

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (referenties, grijs) = lees(std::path::Path::new(&a[0]), &a[1]);
    let (begin, aantal) = (referenties[0].kijk.positie, referenties.len());
    let mut t = tracking::Tracker::nieuw(referenties, if a.iter().any(|a| a == "rijdt") { tracking::Opstelling::Rijdt } else { tracking::Opstelling::Statief });
    for pad in std::io::stdin().lines().map_while(Result::ok) {
        t.opnieuw();
        let b = grijs(std::path::Path::new(&pad));
        // elke referentie komt een keer aan de beurt
        let m = (0..aantal).map(|_| t.volg(&b)).find(|m| m.status == tracking::Status::Vast);
        let Some(m) = m else { continue };
        if m.status == tracking::Status::Vast {
            let d = m.kijk.positie - begin;
            println!("{pad} {} {:.2} {:.3} {:.2} {:.2} {:.2}", m.punten, m.fout_px, m.kijk.half, d.x, d.y, d.z);
        }
    }
}

include!("hulp/lees.rs");

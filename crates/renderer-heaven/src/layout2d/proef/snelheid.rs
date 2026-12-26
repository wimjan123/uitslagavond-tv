//! Hoe lang het rekenwerk per beeld duurt. Draai dit alleen, met `--release`:
//!
//!     cargo test --release -- --ignored --nocapture snelheid

use std::time::Instant;

use gedeeld::sjabloon::Opbouwwijze;

use super::super::Zaalopbouw;
use super::gegevens::{BEGIN, Beeldbuis, elke_graphic};
use crate::kleurgolf::Opbouw;

const BEELDEN: usize = 1000;

/// Meet `teken` over [`BEELDEN`] beelden: vijf seconden op 50 beelden per seconde, steeds opnieuw, dus komen, groeien en
/// staan. Geeft p50, p99 en het maximum in milliseconden.
fn meet(mut teken: impl FnMut(f64)) -> [f64; 3] {
    // het eerste beeld meet de teksten; daarna staan ze klaar
    teken(0.0);
    let mut tijden: Vec<f64> = (0..BEELDEN)
        .map(|i| {
            let begin = Instant::now();
            teken((i % 250) as f64 * 0.02);
            begin.elapsed().as_secs_f64() * 1000.0
        })
        .collect();
    tijden.sort_by(f64::total_cmp);
    [tijden[BEELDEN / 2], tijden[BEELDEN * 99 / 100], tijden[BEELDEN - 1]]
}

/// De eis: ook het zwaarste Sjabloon in minder dan 0,2 ms per beeld (p99).
#[test]
#[ignore = "meet tijd: alleen zinvol met --release en zonder ander werk"]
fn elk_sjabloon_rekent_snel_genoeg() {
    let graphics = elke_graphic();
    let zoek = |naam: &str| &graphics.iter().find(|(n, _)| n == naam).unwrap().1;
    let verdeling = zoek("zetelverdeling");
    let naar: Vec<_> = verdeling.stoelkleuren.iter().copied().map(Some).collect();
    let opbouw = Opbouw::nieuw(&naar, &(0..naar.len()).collect::<Vec<_>>(), 0.3, Opbouwwijze::Vullen);
    let zaal = Zaalopbouw { opbouw: &opbouw, begin: BEGIN, eind: BEGIN + f64::from(opbouw.duur()) };

    let mut te_traag = Vec::new();
    for ronde in 1..=3 {
        let mut toets = |naam: &str, [p50, p99, max]: [f64; 3]| {
            println!("ronde {ronde} {naam:46} p50 {p50:.3} p99 {p99:.3} max {max:.3} ms");
            if p99 >= 0.2 {
                te_traag.push(format!("ronde {ronde}: {naam} p99 {p99:.3} ms"));
            }
        };
        for (naam, stand) in &graphics {
            let mut b = Beeldbuis::ether();
            b.volg(stand, 0.0);
            toets(naam, meet(|t| drop(std::hint::black_box(b.op(t)))));
        }
        let (mut een, mut twee) = (Beeldbuis::ether(), Beeldbuis::ether());
        een.volg(zoek("fracties-voor-en-tegen"), 0.0);
        twee.volg(verdeling, 0.0);
        let samen = meet(|t| {
            std::hint::black_box((een.op(t), twee.met_opbouw(t, Some(zaal))));
        });
        toets("fractielijst en zetelverdeling met Opbouw samen", samen);
    }
    assert!(te_traag.is_empty(), "boven 0,2 ms: {te_traag:#?}");
}

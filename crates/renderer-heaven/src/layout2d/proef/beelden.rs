//! Bewijsbeelden: elk vast Sjabloon en een paar momenten uit de beweging als PNG, om naar te kijken.
//!
//!     UITSLAGAVOND_BEWIJS=<map> cargo test --release -- --ignored beelden::

use std::path::PathBuf;

use super::super::Zaalopbouw;
use super::blokken::elke_inhoud;
use super::gegevens::{BEGIN, Beeldbuis, Proefstand, elke_graphic, zetelverdeling};
use super::schilder::Doek;
use crate::kleurgolf::Opbouw;
use gedeeld::sjabloon::Opbouwwijze;
use heaven_asset::Stroke;

fn bewaar(naam: &str, streken: &[Stroke], kast: &super::super::Letterkast) {
    let map = PathBuf::from(std::env::var_os("UITSLAGAVOND_BEWIJS").expect("zet UITSLAGAVOND_BEWIJS"));
    std::fs::create_dir_all(&map).unwrap();
    let mut doek = Doek::zaal([1920, 1080]);
    doek.teken(streken, kast);
    doek.beeld().save(map.join(format!("{naam}.png"))).unwrap();
}

#[test]
#[ignore = "maakt bewijsbeelden; heeft UITSLAGAVOND_BEWIJS nodig"]
fn elk_sjabloon_in_beeld() {
    let graphics = elke_graphic();
    std::thread::scope(|s| {
        for deel in graphics.chunks(graphics.len().div_ceil(5)) {
            s.spawn(move || {
                for (naam, stand) in deel {
                    let mut b = Beeldbuis::ether();
                    b.volg(stand, 0.0);
                    let streken = b.op(10.0);
                    bewaar(naam, &streken, &b.kast);
                }
            });
        }
    });
}

#[test]
#[ignore = "maakt bewijsbeelden; heeft UITSLAGAVOND_BEWIJS nodig"]
fn losse_blokken_in_beeld() {
    let mut b = Beeldbuis::ether();
    for (i, blok) in elke_inhoud().into_iter().enumerate() {
        let m = b.moment(0.0);
        let mut kast = b.kast.clone();
        let streken = super::super::teken_blokken(std::slice::from_ref(&blok), &mut kast, &m);
        let naam = format!("{:?}", blok.inhoud);
        let naam = naam.split([' ', '{']).next().unwrap();
        bewaar(&format!("blok-{i:02}-{naam}"), &streken, &b.kast);
    }
    b.laag = super::super::Laag::ether();
}

#[test]
#[ignore = "maakt bewijsbeelden; heeft UITSLAGAVOND_BEWIJS nodig"]
fn beweging_in_beeld() {
    let mut p = Proefstand::tweede_kamer();
    let stand = p.toon(zetelverdeling("tk2025"));
    let naar: Vec<_> = stand.stoelkleuren.iter().copied().map(Some).collect();
    let mut rang = vec![0; naar.len()];
    for (r, &i) in stand.zaalprofiel.stoelvolgorde.iter().enumerate() {
        rang[i] = r;
    }
    let opbouw = Opbouw::nieuw(&naar, &rang, 1.5, Opbouwwijze::Vullen);
    let mut b = Beeldbuis::ether();
    b.volg(&stand, 0.0);
    let zaal = Zaalopbouw { opbouw: &opbouw, begin: BEGIN, eind: BEGIN + f64::from(opbouw.duur()) };
    for t in [0.1, 6.0, 14.0] {
        let streken = b.met_opbouw(t, Some(zaal));
        bewaar(&format!("beweging-opbouw-{t:04.1}s"), &streken, &b.kast);
    }
    for (naam, stand) in elke_graphic() {
        if !["titelkaart", "zetelbalk", "provincie-in-staven", "persoonskaart"].contains(&naam.as_str()) {
            continue;
        }
        let mut b = Beeldbuis::ether();
        b.volg(&stand, 0.0);
        for t in [0.05, 0.15, 0.4, 0.8] {
            let streken = b.op(t);
            bewaar(&format!("beweging-{naam}-{t:.2}s"), &streken, &b.kast);
        }
    }
}

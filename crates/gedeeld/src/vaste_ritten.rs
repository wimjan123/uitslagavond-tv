//! De vaste Cameraritten uit het standaardzaalprofiel.

use crate::{camerarit::Camerarit, zaalprofiel::STANDAARD};

pub const VASTE_TOETSEN: [&str; 6] = ["Q", "W", "E", "T", "Y", "U"];

pub fn opname_van(letter: &str) -> Option<&'static [[f32; 6]]> {
    STANDAARD.camerarit(letter).map(|r| r.opname.as_slice())
}

pub fn is_vast(letter: &str) -> bool {
    VASTE_TOETSEN.contains(&letter)
}

pub fn vaste() -> Vec<Camerarit> {
    STANDAARD.cameraritten.iter().map(Camerarit::zonder_opname).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn het_rondje_herhaalt_en_de_rest_niet() {
        for r in vaste() {
            assert_eq!(r.kan_herhalen().is_ok(), r.letter == "E", "{}", r.naam);
        }
    }

    #[test]
    fn elke_vaste_rit_duurt_zo_lang_als_zijn_opname() {
        for r in vaste() {
            assert!((r.opname_s() - r.bijschaving.duur_s).abs() < 1e-3, "{}", r.naam);
            assert!(r.beginstand().is_some());
        }
    }
}

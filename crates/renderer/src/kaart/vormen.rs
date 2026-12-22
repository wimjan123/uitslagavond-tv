//! De 3D-vormen van de Kaart uit `assets/kaartvorm-2027.bin` (`scripts/kaart-naar-vorm.py`): per
//! gemeente een bovenvlak, en per Provincie een schuine rand, zijwanden en de gemeentegrenzen. De
//! Provincies zijn iets kleiner en ronder dan in het kaartbestand, met een naad ertussen.

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use gedeeld::kaart::DIKTE;

const VORMEN: &[u8] = include_bytes!("../../../../assets/kaartvorm-2027.bin");
/// Kilometers per stap van een coördinaat in het bestand.
const EENHEID: f32 = 0.0125;
/// Zo diep onder de bovenkant (in meter) begint wat op de vloer hoort te staan.
const VOET: i16 = -1000;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Soort {
    Boven,
    Rand,
    Zij,
    Groeven,
}

pub struct Vorm {
    /// De code van een gemeente of Provincie, of `BUREN`.
    pub naam: String,
    pub soort: Soort,
    pub punten: Vec<[f32; 3]>,
    pub normalen: Vec<[f32; 3]>,
    pub driehoeken: Vec<u32>,
}

impl Vorm {
    /// Voegt een andere vorm toe, zodat ze samen één mesh zijn.
    pub fn voeg_toe(&mut self, v: Vorm) {
        let begin = self.punten.len() as u32;
        self.punten.extend(v.punten);
        self.normalen.extend(v.normalen);
        self.driehoeken.extend(v.driehoeken.iter().map(|i| i + begin));
    }

    pub fn mesh(self) -> Mesh {
        let licht: Vec<_> = self.punten.iter().zip(&self.normalen).map(|(p, n)| licht(self.soort, p[1], Vec3::from(*n))).collect();
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.punten)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normalen)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, licht)
            .with_inserted_indices(Indices::U32(self.driehoeken))
    }
}

/// Het vaste studiolicht, van linksboven. Het bovenvlak blijft precies in de partijkleur; de rand
/// vangt het licht en de zijwand loopt naar de voet donker weg.
fn licht(soort: Soort, y: f32, n: Vec3) -> [f32; 4] {
    let sleutel = n.dot(Vec3::new(-0.42, 0.80, -0.43)).max(0.0);
    let [r, g, b] = match soort {
        Soort::Boven | Soort::Groeven => [1.0; 3],
        // met een smalle glans waar de rand het licht recht vangt
        Soort::Rand => [0.66 + 0.34 * sleutel + 0.45 * sleutel.powi(14); 3],
        Soort::Zij => {
            let l = (0.36 + 0.34 * sleutel - 0.08 * n.x) * (0.34 + 0.66 * (y / DIKTE).clamp(0.0, 1.0));
            [l * 0.96, l * 0.97, l * 1.10]
        }
    };
    [r, g, b, 1.0]
}

/// Leest het ingebouwde bestand. Het formaat staat in `scripts/kaartbestand.md`.
pub fn lees() -> Vec<Vorm> {
    let mut b = Lezer(VORMEN);
    assert_eq!(b.neem(4), b"KV01", "kaartvorm");
    let aantal = b.u32();
    (0..aantal)
        .map(|_| {
            let naam = String::from_utf8_lossy(b.neem(7)).trim_end_matches('\0').to_owned();
            let soort = [Soort::Boven, Soort::Rand, Soort::Zij, Soort::Groeven][usize::from(b.neem(1)[0])];
            let (punten, hoeken) = (b.u32() as usize, b.u32() as usize);
            let mut v = Vorm {
                naam,
                soort,
                punten: Vec::with_capacity(punten),
                normalen: Vec::with_capacity(punten),
                driehoeken: Vec::with_capacity(hoeken),
            };
            for p in b.neem(punten * 10).chunks_exact(10) {
                let i = |k: usize| i16::from_le_bytes([p[k], p[k + 1]]);
                let n = |k: usize| f32::from(p[k] as i8) / 127.0;
                let y = if i(4) < VOET { 0.0 } else { DIKTE + f32::from(i(4)) / 1000.0 };
                // RD kijkt naar het noorden, de Kaart naar het zuiden
                v.punten.push([f32::from(i(0)) * EENHEID, y, -f32::from(i(2)) * EENHEID]);
                v.normalen.push([n(6), n(8), -n(7)]);
            }
            v.driehoeken.extend(b.neem(hoeken * 2).chunks_exact(2).map(|h| u32::from(u16::from_le_bytes([h[0], h[1]]))));
            v
        })
        .collect()
}

struct Lezer(&'static [u8]);

impl Lezer {
    fn neem(&mut self, n: usize) -> &'static [u8] {
        let (a, b) = self.0.split_at(n);
        self.0 = b;
        a
    }

    fn u32(&mut self) -> u32 {
        u32::from_le_bytes(self.neem(4).try_into().expect("vier bytes"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gedeeld::kaart::{KAARTBESTAND, indeling, naar_kaart};
    use gedeeld::onderdeel::Onderdeel;

    #[test]
    fn elke_gemeente_en_provincie_uit_het_kaartbestand_heeft_een_vorm() {
        let vormen = lees();
        let kaart: serde_json::Value = serde_json::from_str(KAARTBESTAND).unwrap();
        for g in kaart["gemeenten"].as_array().unwrap() {
            let code = g["code"].as_str().unwrap();
            assert!(vormen.iter().any(|v| v.naam == code && v.soort == Soort::Boven && !v.driehoeken.is_empty()), "{code}");
        }
        for p in Onderdeel::PROVINCIES {
            for soort in [Soort::Rand, Soort::Zij, Soort::Groeven] {
                assert!(vormen.iter().any(|v| v.naam == format!("{p:?}") && v.soort == soort), "{p:?} {soort:?}");
            }
        }
    }

    /// De oppervlakte van een bovenvlak (km², positief als het van boven tegen de klok in loopt).
    fn oppervlakte(v: &Vorm) -> f32 {
        v.driehoeken
            .chunks(3)
            .map(|t| {
                let [a, b, c] = [t[0], t[1], t[2]].map(|i| Vec3::from(v.punten[i as usize]));
                (b - a).cross(c - a).y / 2.0
            })
            .sum()
    }

    #[test]
    fn bovenvlakken_kijken_omhoog_en_vullen_bijna_heel_nederland() {
        let vormen: Vec<_> = lees().into_iter().filter(|v| v.soort == Soort::Boven && v.naam != "BUREN").collect();
        assert_eq!(vormen.len(), 341);
        for v in &vormen {
            assert!(v.punten.iter().all(|p| p[1] == DIKTE), "{}", v.naam);
            assert!(oppervlakte(v) > 0.0, "{}", v.naam);
        }
        // het land zonder het grote water, min de naad en de schuine rand
        let totaal: f32 = vormen.iter().map(oppervlakte).sum();
        assert!((30_000.0..36_000.0).contains(&totaal), "{totaal} km²");
        // Texel, Vlieland, Terschelling, Ameland en Schiermonnikoog
        for code in ["GM0448", "GM0096", "GM0093", "GM0060", "GM0088"] {
            assert!(oppervlakte(vormen.iter().find(|v| v.naam == code).unwrap()) > 3.0, "{code}");
        }
    }

    #[test]
    fn de_vormen_blijven_binnen_hun_provincie_en_tussen_vloer_en_bovenkant() {
        for v in lees().iter().filter(|v| v.soort == Soort::Rand && v.naam != "BUREN") {
            let kader = indeling().provincies.iter().find(|p| format!("{:?}", p.code) == v.naam).unwrap().bbox;
            let ([x0, z1], [x1, z0]) = (naar_kaart([kader[0], kader[1]]), naar_kaart([kader[2], kader[3]]));
            for [x, y, z] in &v.punten {
                assert!((x0 - 0.1..=x1 + 0.1).contains(x) && (z0 - 0.1..=z1 + 0.1).contains(z), "{} {x} {z}", v.naam);
                assert!((0.0..=DIKTE).contains(y), "{} hoogte {y}", v.naam);
            }
        }
    }
}

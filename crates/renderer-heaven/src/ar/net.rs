//! De vormen die de studio's shaders tekenen, als gewone gegevens: punten met een nummer, en per nummer een rij met de
//! plek en de kleur. Een vorm gaat één keer naar de kaart; bewegen en kleuren doet alleen de rij.

use bytemuck::{Pod, Zeroable};
use gedeeld::Kleur;
use glam::{Affine3A, Vec3, Vec4};

use super::podium::BOOG;

/// `Punt` in `shaders/studio.slang`.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct Punt {
    pub plek: [f32; 3],
    pub rij: u32,
    /// Vast licht: 1 is de volle kleur van de rij. Zo heeft een blok zonder lampen toch diepte.
    pub licht: [f32; 4],
}

/// `Rij` in `shaders/studio.slang`.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct Rij {
    /// De drie rijen van de matrix naar de studio.
    pub vorm: [[f32; 4]; 3],
    /// Lineair licht. Bij een dekking onder nul tekent de rij niets.
    pub kleur: [f32; 4],
    /// Het deel van een beeld: links, boven, rechts en onder. Alleen voor vlakken.
    pub uv: [f32; 4],
}

impl Rij {
    pub const WEG: Rij = Rij { vorm: [[0.0; 4]; 3], kleur: [0.0, 0.0, 0.0, -1.0], uv: [0.0; 4] };

    pub fn nieuw(vorm: Affine3A, kleur: Vec4) -> Self {
        let m = glam::Mat4::from(vorm).transpose();
        let rij = |c: Vec4| c.to_array();
        Self { vorm: [rij(m.x_axis), rij(m.y_axis), rij(m.z_axis)], kleur: kleur.to_array(), uv: [0.0, 0.0, 1.0, 1.0] }
    }

    pub fn met_uv(self, uv: [f32; 4]) -> Self {
        Self { uv, ..self }
    }

    pub fn zichtbaar(&self) -> bool {
        self.kleur[3] >= 0.0
    }

    /// Waar een punt van de vorm in de studio staat.
    #[cfg(test)]
    pub fn punt(&self, p: Vec3) -> Vec3 {
        Vec3::from_array(self.vorm.map(|r| Vec4::from(r).dot(p.extend(1.0))))
    }
}

/// De kleur van het scherm als licht.
pub fn licht(k: Kleur) -> Vec3 {
    let een = |c: u8| {
        let c = f32::from(c) / 255.0;
        if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    };
    Vec3::new(een(k.r), een(k.g), een(k.b))
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Net {
    pub punten: Vec<Punt>,
    pub driehoeken: Vec<u32>,
}

impl Net {
    /// Zet er een vorm bij, met een eigen rij.
    pub fn erbij(&mut self, vorm: &Net, rij: u32) {
        let n = self.punten.len() as u32;
        self.punten.extend(vorm.punten.iter().map(|p| Punt { rij, ..*p }));
        self.driehoeken.extend(vorm.driehoeken.iter().map(|i| n + i));
    }

    fn vlak(&mut self, hoeken: [[f32; 3]; 4], licht: [f32; 4]) {
        let n = self.punten.len() as u32;
        self.punten.extend(hoeken.into_iter().zip(licht).map(|(plek, l)| Punt { plek, rij: 0, licht: [l, l, l, 1.0] }));
        self.driehoeken.extend([n, n + 1, n + 2, n, n + 2, n + 3]);
    }

    /// Zoveel losse vlakken van 1 bij 1 om hun midden, elk met een eigen rij. `licht` is hier de plek op het vlak, met
    /// 0 linksboven.
    pub fn vlakken(aantal: u32) -> Self {
        let mut uit = Self::default();
        for rij in 0..aantal {
            let hoeken = [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]];
            uit.punten.extend(hoeken.map(|[x, y]: [f32; 2]| Punt {
                plek: [x - 0.5, 0.5 - y, 0.0],
                rij,
                licht: [x, y, 0.0, 0.0],
            }));
            uit.driehoeken.extend([0, 1, 2, 0, 2, 3].map(|i| rij * 4 + i));
        }
        uit
    }
}

/// Een lat van de lijst om het glas: overal even licht.
pub fn lat() -> Net {
    doos([-0.5, -0.5], [1.0, 1.0], 1.0, 1.0, 1.0)
}

/// Een kubus van 0 tot 1, voor de blokken op het paneel.
pub fn kubus() -> Net {
    doos([0.0, 0.0], [0.94, 1.0], 0.8, 0.52, 0.35)
}

/// Een blok van 1 bij 1 bij 1 op zijn voet, om het midden.
pub fn blok() -> Net {
    doos([-0.5, -0.5], [0.90, 1.04], 0.82, 0.5, 0.35)
}

/// Een streepje op de vloer: donkere zijkanten en een lichte bovenkant.
pub fn streepje() -> Net {
    doos([-0.5, -0.5], [0.01, 0.05], 1.0, 0.03, 0.01)
}

/// Een blok van 1 bij 1 bij 1 vanaf deze x en z, op zijn voet. `voor` is het licht onder en boven op de voorkant.
fn doos([x, z]: [f32; 2], voor: [f32; 2], boven: f32, zij: f32, onder: f32) -> Net {
    let (a, b, c, d) = (x, x + 1.0, z, z + 1.0);
    let mut m = Net::default();
    m.vlak([[a, 0.0, d], [b, 0.0, d], [b, 1.0, d], [a, 1.0, d]], [voor[0], voor[0], voor[1], voor[1]]);
    m.vlak([[a, 1.0, d], [b, 1.0, d], [b, 1.0, c], [a, 1.0, c]], [boven; 4]);
    m.vlak([[b, 0.0, d], [b, 0.0, c], [b, 1.0, c], [b, 1.0, d]], [zij; 4]);
    m.vlak([[a, 0.0, c], [a, 0.0, d], [a, 1.0, d], [a, 1.0, c]], [zij; 4]);
    m.vlak([[b, 0.0, c], [a, 0.0, c], [a, 1.0, c], [b, 1.0, c]], [zij; 4]);
    m.vlak([[a, 0.0, c], [b, 0.0, c], [b, 0.0, d], [a, 0.0, d]], [onder; 4]);
    m
}

/// Een stuk van een halve cirkel met straal 1 om 0, van links (0) naar rechts (1), van z 0 tot 1.
pub fn wig(van: f32, tot: f32) -> Net {
    // een smalle kier tussen twee stukken
    const KIER: f32 = 0.0045;
    let binnen = BOOG[3] / BOOG[2];
    let pi = std::f32::consts::PI;
    let (a, b) = (pi * (1.0 - van) - KIER, pi * (1.0 - tot) + KIER);
    let n = (((a - b) / 0.05).ceil() as usize).max(1);
    let punt = |i: usize, r: f32, z: f32| {
        let hoek = a + (b - a) * i as f32 / n as f32;
        [hoek.cos() * r, hoek.sin() * r, z]
    };
    let mut m = Net::default();
    for i in 0..n {
        let j = i + 1;
        m.vlak([punt(i, binnen, 1.0), punt(i, 1.0, 1.0), punt(j, 1.0, 1.0), punt(j, binnen, 1.0)], [0.95, 1.03, 1.03, 0.95]);
        m.vlak([punt(i, 1.0, 1.0), punt(i, 1.0, 0.0), punt(j, 1.0, 0.0), punt(j, 1.0, 1.0)], [0.6; 4]);
        m.vlak([punt(i, binnen, 1.0), punt(i, binnen, 0.0), punt(j, binnen, 0.0), punt(j, binnen, 1.0)], [0.4; 4]);
    }
    for i in [0, n] {
        m.vlak([punt(i, binnen, 1.0), punt(i, 1.0, 1.0), punt(i, 1.0, 0.0), punt(i, binnen, 0.0)], [0.5; 4]);
    }
    m
}

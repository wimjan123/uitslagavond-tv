//! Glasplaten in de diepte achter een Graphic ([`gedeeld::sjabloon::Bloksoort::Glasplaten`]): dunne rechthoeken die
//! langzaam tuimelen, licht vangen als ze naar de lamp draaien, en onscherp zijn als ze ver weg staan. Bij Erin komen
//! ze van buiten draaiend op hun plek. Hier staan alleen de getallen voor de shader; [`Glas`] ligt in het geheugen
//! zoals de shader hem leest.

use bytemuck::{Pod, Zeroable};
use glam::{Mat3, Vec2, Vec3};

/// Hoe lang de platen erover doen om op hun plek te tuimelen, in seconden.
pub(super) const KOMST_S: f32 = 1.6;
/// Hoe lang ze erover doen om weg te gaan, in seconden.
pub(super) const VERTREK_S: f32 = 0.5;
/// De beweging herhaalt zich na zoveel seconden: een heel aantal rondjes, dus zonder sprong.
const LUS_S: f64 = 240.0;
const BRANDPUNT: f32 = 1500.0;

struct PlaatDef {
    plek: [f32; 3],
    maat: [f32; 2],
    hoek: [f32; 3],
    rondjes: f32,
}

const PLATEN: [PlaatDef; 15] = [
    PlaatDef { plek: [-0.86, -0.30, 260.0], maat: [92.0, 44.0], hoek: [0.5, 0.3, 0.62], rondjes: 11.0 },
    PlaatDef { plek: [-0.62, 0.72, 90.0], maat: [38.0, 92.0], hoek: [-0.4, 0.8, 0.38], rondjes: -13.0 },
    PlaatDef { plek: [-0.48, -0.78, 420.0], maat: [22.0, 150.0], hoek: [0.2, 1.1, -0.55], rondjes: 9.0 },
    PlaatDef { plek: [-0.16, -0.92, 120.0], maat: [56.0, 110.0], hoek: [0.7, 0.2, 0.14], rondjes: 12.0 },
    PlaatDef { plek: [-0.22, 0.86, 520.0], maat: [80.0, 40.0], hoek: [1.0, 0.5, -0.8], rondjes: -10.0 },
    PlaatDef { plek: [0.10, 0.28, 780.0], maat: [64.0, 34.0], hoek: [0.3, 1.3, 0.9], rondjes: 8.0 },
    PlaatDef { plek: [0.30, -0.62, 340.0], maat: [70.0, 38.0], hoek: [-0.8, 0.6, 1.1], rondjes: -12.0 },
    PlaatDef { plek: [0.44, 0.80, 200.0], maat: [104.0, 48.0], hoek: [0.9, -0.4, -0.32], rondjes: 11.0 },
    PlaatDef { plek: [0.60, -0.86, 640.0], maat: [28.0, 130.0], hoek: [0.1, 0.9, 0.5], rondjes: 9.0 },
    PlaatDef { plek: [0.74, 0.10, 150.0], maat: [48.0, 96.0], hoek: [-0.5, 1.0, -0.42], rondjes: -14.0 },
    PlaatDef { plek: [0.90, -0.42, 300.0], maat: [84.0, 46.0], hoek: [0.6, -0.7, 0.72], rondjes: 10.0 },
    PlaatDef { plek: [0.88, 0.70, 460.0], maat: [60.0, 30.0], hoek: [1.2, 0.3, -0.9], rondjes: -9.0 },
    PlaatDef { plek: [-0.94, 0.34, 600.0], maat: [54.0, 28.0], hoek: [0.4, -1.0, -0.2], rondjes: 13.0 },
    PlaatDef { plek: [-0.36, 0.12, 900.0], maat: [44.0, 90.0], hoek: [-0.9, 0.7, 0.3], rondjes: 8.0 },
    PlaatDef { plek: [0.20, -0.12, 1050.0], maat: [90.0, 40.0], hoek: [0.8, -0.9, -0.6], rondjes: -8.0 },
];

fn draai(h: Vec3) -> Mat3 {
    Mat3::from_rotation_z(h.z) * Mat3::from_rotation_y(h.y) * Mat3::from_rotation_x(h.x)
}

fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Eén plaat, gezien vanaf het oog op (0, 0, -1500).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct Plaat {
    /// De as langs de breedte (xyz), en hoe ver het oog langs die as van het midden ligt (w).
    pub u_as: [f32; 4],
    /// Hetzelfde langs de hoogte.
    pub v_as: [f32; 4],
    /// De normaal (xyz), en hoe ver het midden langs de normaal van het oog ligt (w).
    pub normaal: [f32; 4],
    /// De halve maat (x, y), de onscherpte (z) en de glans (w).
    pub maat_waas_glans: [f32; 4],
}

/// Alle getallen voor de shader van één Blok Glasplaten, in pixels van het 1080p-ontwerp.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct Glas {
    /// Als licht (lineair), met de dekking van het Blok.
    pub kleur: [f32; 4],
    /// De halve dikte van een plaat (x) en de maat van het Blok (z, w).
    pub maat: [f32; 4],
    /// Hoe zichtbaar alle platen samen zijn (x), hoe ver ze gekomen zijn (y) en weg zijn (z), en het deel van de
    /// breedte dat rechts wegloopt (w). De animatie van het Blok zelf zit in de groep om de streek.
    pub stand: [f32; 4],
    pub platen: [Plaat; 15],
}

/// Waar de platen in hun beweging zijn: hoe ver gekomen en weg (0 tot 1), en de uitzendtijd in seconden.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Platentijd {
    pub komst: f32,
    pub vertrek: f32,
    pub uitzendtijd: f64,
}

impl Glas {
    pub(super) fn op(kleur: gedeeld::Kleur, maat: Vec2, dekking: u8, vervaag_rechts: u8, tijd: Platentijd) -> Self {
        let Platentijd { komst, vertrek, uitzendtijd } = tijd;
        let lineair = |c: u8| {
            let c = f32::from(c) / 255.0;
            if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
        };
        let schaal = (maat.y / 760.0).clamp(0.62, 1.25);
        let zichtbaar = (1.0 - vertrek) * smoothstep(0.0, 0.35, komst) * f32::from(dekking) / 100.0;
        // zwakke platen horen op de achtergrond: die zijn ook onscherp
        let vaag = (60.0 - f32::from(dekking)).max(0.0) * 0.14;
        // op de uitzendtijd, zodat de Ether en de Reserve hetzelfde tonen
        let lus = (uitzendtijd.rem_euclid(LUS_S) / LUS_S) as f32 * std::f32::consts::TAU;
        let rest = (1.0 - komst).powi(3);
        let weg = vertrek * vertrek;
        let half = maat * 0.5 * (1.0 + 1.5 * rest + 0.7 * weg);
        let licht = Vec3::new(-0.35, -0.75, -0.55).normalize();
        let oog = Vec3::new(0.0, 0.0, -BRANDPUNT);
        let platen = std::array::from_fn(|i| {
            let s = &PLATEN[i];
            let n = i as f32;
            let ver = 1.0 + s.plek[2] / BRANDPUNT;
            let midden = Vec3::new(
                s.plek[0] * half.x * ver + (lus * 7.0 + n * 2.4).sin() * 16.0,
                s.plek[1] * half.y * ver + (lus * 6.0 + n * 1.7).cos() * 16.0,
                s.plek[2] - 500.0 * rest,
            );
            let extra = (rest * 4.2 + weg * 1.6) * if i % 2 == 0 { 1.0 } else { -1.0 };
            let r = draai(
                Vec3::from(s.hoek)
                    + Vec3::new(
                        lus * s.rondjes + extra,
                        0.35 * (lus * 9.0 + n).sin() + extra * 0.4,
                        0.12 * (lus * 5.0 + n * 3.1).sin(),
                    ),
            );
            let normaal = r.z_axis;
            let van_oog = oog - midden;
            let waas = 1.3 + (midden.z - 160.0).abs() * 0.016 + vaag;
            Plaat {
                u_as: r.x_axis.extend(van_oog.dot(r.x_axis)).into(),
                v_as: r.y_axis.extend(van_oog.dot(r.y_axis)).into(),
                normaal: normaal.extend(-van_oog.dot(normaal)).into(),
                maat_waas_glans: [s.maat[0] * schaal, s.maat[1] * schaal, waas, 0.62 * normaal.dot(licht).abs().powi(5)],
            }
        });
        Glas {
            kleur: [lineair(kleur.r), lineair(kleur.g), lineair(kleur.b), f32::from(dekking) / 100.0],
            maat: [5.0 * schaal, 0.0, maat.x, maat.y],
            stand: [zichtbaar, komst, vertrek, f32::from(vervaag_rechts) / 100.0],
            platen,
        }
    }
}

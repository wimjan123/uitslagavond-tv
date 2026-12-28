//! Plekken en camera's in de studio, in de assen van [`gedeeld`]: x naar rechts, y omhoog, en de camera kijkt langs -z.

use gedeeld::camera::Camerastand;
use glam::{Affine3A, Mat4, Quat, Vec2, Vec3, Vec4};

/// Waar iets staat, hoe het gedraaid is en hoe groot het is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Houding {
    pub plek: Vec3,
    pub draai: Quat,
    pub maat: Vec3,
}

impl Houding {
    pub const NUL: Houding = Houding { plek: Vec3::ZERO, draai: Quat::IDENTITY, maat: Vec3::ONE };

    pub fn op(plek: impl Into<Vec3>) -> Self {
        Self { plek: plek.into(), ..Self::NUL }
    }

    pub fn gedraaid(self, draai: Quat) -> Self {
        Self { draai, ..self }
    }

    pub fn groot(self, maat: Vec3) -> Self {
        Self { maat, ..self }
    }

    pub fn vorm(&self) -> Affine3A {
        Affine3A::from_scale_rotation_translation(self.maat, self.draai, self.plek)
    }

    pub fn punt(&self, p: Vec3) -> Vec3 {
        self.plek + self.draai * (self.maat * p)
    }
}

/// Een camera: waar hij staat, hoe hij kijkt, en zijn verticale beeldhoek in radialen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Kijk {
    pub plek: Vec3,
    pub draai: Quat,
    pub hoek: f32,
}

/// Dichterbij dan dit is er niets te zien.
const DICHTBIJ: f32 = 0.1;

impl Kijk {
    pub fn van(s: &Camerastand) -> Self {
        Self::scheef(s, 0.0)
    }

    /// Met een camera die `kanteling` radialen scheef hangt.
    pub fn scheef(s: &Camerastand, kanteling: f32) -> Self {
        let draai = Quat::from_rotation_y(s.draai) * Quat::from_rotation_x(s.helling) * Quat::from_rotation_z(kanteling);
        Self { plek: s.positie.into(), draai, hoek: s.beeldhoek }
    }

    /// De camera die de tracking vond.
    pub fn gevonden(k: &tracking::Kijk) -> Self {
        let draai = glam::Mat3::from_cols_array(&k.draaiing.to_cols_array().map(|v| v as f32));
        Self {
            plek: Vec3::from_array(k.positie.to_array().map(|v| v as f32)),
            draai: Quat::from_mat3(&draai).normalize(),
            hoek: 2.0 * k.half.atan() as f32,
        }
    }

    /// De halve hoogte van het beeld op één meter afstand.
    pub fn half(&self) -> f32 {
        (self.hoek / 2.0).tan()
    }

    /// Van de studio naar het beeld, met 1 dichtbij en 0 oneindig ver weg.
    pub fn projectie(&self, verhouding: f32) -> Mat4 {
        self.lens(verhouding) * Mat4::from_rotation_translation(self.draai, self.plek).inverse()
    }

    fn lens(&self, verhouding: f32) -> Mat4 {
        let f = 1.0 / self.half();
        Mat4::from_cols(f / verhouding * Vec4::X, f * Vec4::Y, -Vec4::W, DICHTBIJ * Vec4::Z)
    }

    /// Dezelfde camera, gespiegeld in een vlak op hoogte `y`: wat hij ziet, komt in beeld waar de spiegeling hoort.
    pub fn gespiegeld(&self, y: f32, verhouding: f32) -> Mat4 {
        let spiegel = Mat4::from_translation(Vec3::Y * 2.0 * y) * Mat4::from_scale(Vec3::new(1.0, -1.0, 1.0));
        self.projectie(verhouding) * spiegel
    }

    /// Waar een punt in beeld komt: 0 is het midden, 1 de rechterrand en de bovenrand.
    #[cfg(test)]
    pub fn in_beeld(&self, p: Vec3, verhouding: f32) -> Vec2 {
        let q = self.projectie(verhouding) * p.extend(1.0);
        Vec2::new(q.x, q.y) / q.w
    }
}

/// Van 0 tot 1 met een zacht begin en eind.
pub fn vloei(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Snel weg en zacht tot stilstand.
pub fn uitloop(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

/// Van 0 tot 1, met een zachte start en stop zonder knik in de versnelling.
pub fn zacht(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * t * (t * (6.0 * t - 15.0) + 10.0)
}

/// De plek van een punt ten opzichte van een camera, zonder zijn lens.
pub fn gezien(k: &Kijk, p: Vec3) -> Vec3 {
    k.draai.inverse() * (p - k.plek)
}

/// Een plek in beeld als deel van de halve beeldmaat bij deze halve beeldhoek.
pub fn schuin(p: Vec3, half: f32) -> Vec2 {
    Vec2::new(p.x, p.y) / -p.z / half
}

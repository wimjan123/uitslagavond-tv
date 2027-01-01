//! Coördinaten in het vlak van de uitslag. Op het podium volgen de x-posities de
//! omtrek van de ring. Voor de lens is hetzelfde vlak precies 1920 bij 1080.
use super::super::ruimte::{Houding, Kijk, gezien, zacht};
use super::{Rij, uv};
use gedeeld::sjabloon::Zetellijnstijl;
use glam::{Quat, Vec3, Vec4};

pub struct Boog {
    midden: Vec3,
    draai: Quat,
    schaal: f32,
    kromming: f32,
    pub vol: f32,
    pub stijl: Zetellijnstijl,
    diepte: f32,
}

impl Boog {
    pub fn nieuw(k: Kijk, straal: f32, vloer: f32, blad: f32, tijd: f32, stijl: Zetellijnstijl) -> Self {
        let f = zacht(tijd);
        let half = k.half();
        let hoek = k.plek.x.atan2(k.plek.z);
        let recht = Quat::from_rotation_y(hoek);
        // Bij een close-up ziet de camera de rand van het podium niet. Schuif de
        // boog dan terug tot voor het tafelblad, onder de gezichten.
        let afstand = k.plek.x.hypot(k.plek.z);
        let onder = k.draai * Vec3::new(0., -half * 0.94, -1.);
        let helling = onder.y / onder.x.hypot(onder.z).max(0.01);
        let ruimte = blad - k.plek.y - helling * (afstand - straal);
        let krap = zacht((0.72 - ruimte) / 0.58);
        let r = straal - krap * (straal - 1.65).max(0.);
        let diep = (afstand - r).max(0.5);
        let bodem = vloer.max(k.plek.y + helling * diep);
        let hoogte = (blad - 0.07 - bodem).clamp(0.29, 0.84).min(0.99 * diep * half);
        let s = hoogte / 520.;
        let start = recht * Vec3::new(0., bodem + hoogte * 0.5, r);
        let p = gezien(&k, start);
        // Interpoleer in beeldruimte. Zo heeft ook een korte lens dezelfde
        // rustige versnelling en stopt de rand precies buiten het kader.
        let d0 = (-p.z).max(0.5);
        let d1 = 0.86;
        // Haal de boog eerst langs de schermen vóór het podium. Pas daarna
        // ontvouwt hij over de hele breedte, ook bij het zijaanzicht.
        let d = d0 * (d1 / d0).powf(zacht(tijd * 1.65));
        let lift = 0.235 * (std::f32::consts::PI * f).sin() * half;
        let richting = (p / d0).lerp(Vec3::NEG_Z, f) + Vec3::Y * lift;
        Self {
            midden: k.plek + k.draai * (richting * d),
            draai: recht.slerp(k.draai, f),
            schaal: d * ((1. - f) * s / d0 + f * half / 540.),
            kromming: s / r.max(0.1) * (1. - f),
            vol: f,
            stijl,
            // Eén perspectief zodra de uitslag de studio vult. Anders verspringt
            // het reliëf bij een knip naar een camera met een andere lens.
            diepte: (1. - f) + f * 0.32 / half,
        }
    }

    pub fn maat(&self, van: f32, naar: f32) -> f32 {
        van + (naar - van) * self.vol
    }

    pub fn op(&self, x: f32, y: f32, z: f32) -> Houding {
        let a = x * self.kromming;
        let draai = Quat::from_rotation_y(a);
        let boog = if self.kromming < 1e-7 {
            Vec3::X * x
        } else {
            Vec3::new(a.sin(), 0., -2. * (a * 0.5).sin().powi(2)) / self.kromming
        };
        let mut lokaal = boog + draai * Vec3::new(0., y, z);
        lokaal.z *= self.diepte;
        Houding::op(self.midden + self.draai * (lokaal * self.schaal))
            .gedraaid(self.draai * draai)
            .groot(Vec3::splat(self.schaal))
    }

    /// Dezelfde correctie over de dikte van het land, rond zijn eigen anker.
    pub fn relief(&self, anker: Vec3, vorm: glam::Affine3A) -> glam::Affine3A {
        let aslijn = glam::Affine3A::from_rotation_translation(self.draai, anker);
        aslijn * glam::Affine3A::from_scale(Vec3::new(1., 1., self.diepte)) * aslijn.inverse() * vorm
    }

    /// De bovenkant van het gebogen paneel. De belichting beweegt met de kijkrichting.
    pub fn rand(&self, rijen: &mut Vec<Rij>, y: f32, breedte: f32, kleur: Vec4) {
        let diepte = 52. * (1. - self.vol);
        if diepte < 0.1 {
            return;
        }
        let stap = breedte / 100.;
        for n in 0..100 {
            let x = stap * (n as f32 - 49.5);
            let plek = self.op(x, y, -diepte / 2.);
            let vorm = plek
                .gedraaid(plek.draai * Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2))
                .groot(plek.maat * Vec3::new(stap * 1.002, diepte, 1.))
                .vorm();
            let licht = 0.16 + 0.34 * (-((x + 420.) / 167.).powi(2)).exp() + 0.26 * (-((x - 650.) / 121.).powi(2)).exp();
            rijen.push(Rij::nieuw(vorm, kleur * Vec4::new(licht, licht, licht, 1.)).met_uv(uv(super::WIT)));
        }
    }

    pub fn strook(&self, rijen: &mut Vec<Rij>, midden: Vec3, [b, h]: [f32; 2], bron: [f32; 4], kleur: Vec4) {
        self.baan(rijen, midden, b, self.draai * Vec3::Y * h * self.schaal, bron, kleur);
    }

    /// Beide uiteinden volgen het schuine accent van de uitzending. Dezelfde
    /// richting over de hele breedte houdt de naden gesloten op de ronde boog.
    pub fn statenbalk(&self, rijen: &mut Vec<Rij>, x: f32, y: f32, [b, h]: [f32; 2], kleur: Vec4) {
        let midden = Vec3::new(x + b * 0.5, y, 3.);
        let schuin = f32::from(self.stijl.schuinte_pct.min(100)) / 100.;
        let rand = |t: f32| self.op(midden.x + schuin * h * t, y + h * t, midden.z).plek;
        self.baan(rijen, midden, b, rand(0.5) - rand(-0.5), super::letters::BALK, kleur);
    }

    /// Deel de druklaag in koorden met gedeelde eindpunten. Dat voorkomt
    /// kieren tussen de stroken, ook midden in de beweging.
    fn baan(&self, rijen: &mut Vec<Rij>, midden: Vec3, b: f32, hoogte: Vec3, bron: [f32; 4], kleur: Vec4) {
        let [u, v, w, l] = bron;
        let n = (b / 26.).ceil().max(1.) as usize;
        let mut a = self.op(midden.x - b / 2., midden.y, midden.z).plek;
        for i in 0..n {
            let einde = midden.x + b * ((i + 1) as f32 / n as f32 - 0.5);
            let e = self.op(einde, midden.y, midden.z).plek;
            let vorm =
                glam::Affine3A::from_cols((e - a).into(), hoogte.into(), (self.draai * Vec3::Z).into(), ((a + e) * 0.5).into());
            let deel = w / n as f32;
            rijen.push(Rij::nieuw(vorm, kleur).met_uv(uv([u + deel * i as f32, v, deel, l])));
            a = e;
        }
    }
}

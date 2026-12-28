//! Wat er om het land heen ligt: de verlichte zee met glasscherven, en de schaduwen van het vaste studiolicht. De schaduw
//! op zee ligt stil. Bij het optillen valt een tweede, zachtere schaduw op de omliggende Provincies. De kleur van een
//! uitslag op het bovenvlak blijft ongewijzigd.

use anyhow::Result;
use gedeeld::Kleur;
use gedeeld::camera::Camerastand;
use gedeeld::kaart::{self, DIKTE, KAARTBESTAND, LIFT};
use gedeeld::onderdeel::Onderdeel;
use gedeeld::sjabloon::Kaartstijl;
use glam::{Vec2, Vec3, vec2};
use heaven_gpu::Gpu;
use heaven_render::{ImageId, MeshId, Plane, Renderer, ShaderId, Unlit};
use image::GrayImage;
use serde::Deserialize;

use super::draai;

/// Een schaduw in een blauwe studio is donkerblauw, niet zwart. In lineair licht.
const SCHADUW: [f32; 3] = [0.004, 0.006, 0.022];
const SCHADUW_OP_ZEE: f32 = 0.72;
const SCHADUW_OP_LAND: f32 = 0.66;
/// Zo ver, in km, loopt een schaduw buiten de omtrek door.
const UITLOOP: f32 = 14.0;
/// Pixels per km in het masker van een schaduw.
const FIJNHEID: f32 = 2.0;
/// Zo lang duurt een rondje van de gloed en de scherven, in seconden.
const RONDE_S: f64 = 24.0;

/// De 13 glasscherven op de vloer: (midden x, midden y, draai in graden), in pixels van 1920 × 1080.
const SCHERVEN: [(f32, f32, f32); 13] = [
    (1785.0, 505.0, 38.0),
    (1388.0, 75.0, -8.0),
    (1530.0, 270.0, 28.0),
    (1685.0, 330.0, 28.0),
    (1695.0, 710.0, 8.0),
    (1190.0, 1009.0, -14.0),
    (1315.0, 991.0, -14.0),
    (1509.0, 955.0, 24.0),
    (1865.0, 955.0, -24.0),
    (1050.0, 1005.0, 20.0),
    (70.0, 845.0, 24.0),
    (420.0, 95.0, -28.0),
    (635.0, 867.0, 32.0),
];

/// De achtergrond, zoals `Achtergrond` in `kaart_achtergrond.slang`. De kleuren zijn die van het scherm.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
struct Achtergrond {
    zee: [f32; 4],
    /// Met hoe sterk de scherven zijn (0 tot 1).
    gloed: [f32; 4],
    /// De middens van de twee gloeden.
    licht: [f32; 4],
    /// Het oog, en hoe het beeld opzij, omhoog en vooruit kijkt.
    oog: [f32; 4],
    opzij: [f32; 4],
    omhoog: [f32; 4],
    vooruit: [f32; 4],
    /// Per scherf het midden en de cosinus en sinus van de draai.
    scherven: [[f32; 4]; 13],
}

impl Achtergrond {
    /// De uitzendtijd bepaalt alleen waar de gloed en de scherven in hun eindeloze ronde zijn.
    fn bouw(stijl: &Kaartstijl, stand: &Camerastand, verhouding: f32, uitzendtijd: f64) -> Self {
        let scherm = |k: Kleur| Vec3::new(k.r.into(), k.g.into(), k.b.into()) / 255.0;
        let fase = std::f32::consts::TAU * (uitzendtijd.rem_euclid(RONDE_S) / RONDE_S) as f32;
        let (draai, tan) = (draai(stand), (stand.beeldhoek / 2.0).tan());
        let scherf = |i: usize| {
            let (x, y, graden) = SCHERVEN[i];
            let eigen = i as f32 * 2.4;
            let (sin, cos) = (fase + eigen).sin_cos();
            let (sh, ch) = (graden + 2.5 * (fase + eigen * 1.7).sin()).to_radians().sin_cos();
            [x + 26.0 * sin, y + 26.0 * 0.45 * cos, ch, sh]
        };
        Self {
            zee: scherm(stijl.zee).extend(0.0).into(),
            gloed: scherm(stijl.gloed).extend(f32::from(stijl.scherven.min(100)) / 100.0).into(),
            licht: [115.0 + 60.0 * fase.sin(), 454.0, 1978.0, 1123.0 - 50.0 * fase.cos()],
            oog: Vec3::from(stand.positie).extend(0.0).into(),
            opzij: (draai * Vec3::X * tan * verhouding).extend(0.0).into(),
            omhoog: (draai * Vec3::Y * tan).extend(0.0).into(),
            vooruit: (draai * Vec3::NEG_Z).extend(0.0).into(),
            scherven: std::array::from_fn(scherf),
        }
    }
}

/// De omtrek van een gebied als masker: hoe donker de schaduw op elke plek is, zacht aan de rand.
struct Masker {
    /// Het midden en de maat op de Kaart, in km.
    midden: Vec2,
    maat: Vec2,
    beeld: GrayImage,
}

impl Masker {
    /// Raster de omtrek één keer met de even-onevenregel, inclusief binnenwater.
    fn bak<'a>(ringen: impl Iterator<Item = &'a Vec<Vec2>> + Clone) -> Self {
        let (min, max) = ringen.clone().flatten().fold((Vec2::MAX, Vec2::MIN), |(min, max), &p| (min.min(p), max.max(p)));
        let maat = max - min + Vec2::splat(2.0 * UITLOOP);
        let pixels = (maat * FIJNHEID).ceil().as_uvec2();
        let pixel = |p: Vec2| (p - min + Vec2::splat(UITLOOP)) * pixels.as_vec2() / maat;
        let mut lijnen = vec![Vec::new(); pixels.y as usize];
        for ring in ringen {
            for (a, b) in ring.iter().zip(ring.iter().cycle().skip(1)) {
                let (a, b) = (pixel(*a), pixel(*b));
                let rijen = a.y.min(b.y).round() as usize..a.y.max(b.y).round() as usize;
                for (y, lijn) in rijen.clone().zip(&mut lijnen[rijen]) {
                    let x = a.x + (b.x - a.x) * (y as f32 + 0.5 - a.y) / (b.y - a.y);
                    lijn.push(x.round() as usize);
                }
            }
        }
        let mut masker = GrayImage::new(pixels.x, pixels.y);
        for (rij, sneden) in masker.chunks_mut(pixels.x as usize).zip(&mut lijnen) {
            sneden.sort_unstable();
            for paar in sneden.as_chunks::<2>().0 {
                rij[paar[0]..paar[1]].fill(255);
            }
        }
        Self { midden: (min + max) / 2.0, maat, beeld: image::imageops::fast_blur(&masker, 8.0) }
    }
}

/// De ringen van elke Provincie op de Kaart, uit het kaartbestand.
fn omtrekken() -> Vec<(Onderdeel, Vec<Vec<Vec2>>)> {
    #[derive(Deserialize)]
    struct Bestand {
        provincies: Vec<Gebied>,
    }
    #[derive(Deserialize)]
    struct Gebied {
        code: Onderdeel,
        polygonen: Vec<Vlak>,
    }
    #[derive(Deserialize)]
    struct Vlak {
        ringen: Vec<Vec<[f64; 2]>>,
    }
    let b: Bestand = serde_json::from_str(KAARTBESTAND).expect("ingebouwd kaartbestand");
    let ring = |r: &Vec<[f64; 2]>| r.iter().map(|rd| Vec2::from(kaart::naar_kaart(*rd))).collect();
    b.provincies.iter().map(|p| (p.code, p.polygonen.iter().flat_map(|v| &v.ringen).map(ring).collect())).collect()
}

#[derive(Clone, Copy, Debug)]
struct Schaduw {
    masker: ImageId,
    midden: Vec2,
    maat: Vec2,
}

/// De zee en de schaduwen op de videokaart, één keer voor alle beelden.
#[derive(Clone, Debug)]
pub(super) struct Studio {
    achtergrond: ShaderId,
    schaduw: ShaderId,
    vierkant: MeshId,
    van_land: Schaduw,
    /// In de volgorde van [`Onderdeel::PROVINCIES`].
    van_provincie: Vec<Schaduw>,
}

impl Studio {
    pub fn laad(r: &mut Renderer, gpu: &Gpu) -> Result<Self> {
        let omtrekken = omtrekken();
        let mut leg = |m: Masker| -> Result<Schaduw> {
            let masker = r.plane(gpu, m.beeld.dimensions().into(), Plane::R8)?;
            r.update_texture(masker, m.beeld.as_raw())?;
            Ok(Schaduw { masker, midden: m.midden, maat: m.maat })
        };
        let van_land = leg(Masker::bak(omtrekken.iter().flat_map(|(_, ringen)| ringen)))?;
        let ringen = |p: &Onderdeel| &omtrekken.iter().find(|(q, _)| p == q).expect("Provincie in het kaartbestand").1;
        let van_provincie = Onderdeel::PROVINCIES.iter().map(|p| leg(Masker::bak(ringen(p).iter()))).collect::<Result<_>>()?;
        Ok(Self {
            achtergrond: r.shader(gpu, "kaart_achtergrond.slang")?,
            schaduw: r.shader(gpu, "kaart_schaduw.slang")?,
            vierkant: r.mesh(gpu, &[[-0.5f32, -0.5], [0.5, -0.5], [0.5, 0.5], [-0.5, 0.5]], &[0, 1, 2, 0, 2, 3])?,
            van_land,
            van_provincie,
        })
    }

    pub fn zee(&self, stijl: &Kaartstijl, stand: &Camerastand, verhouding: f32, uitzendtijd: f64) -> Unlit {
        let data = Achtergrond::bouw(stijl, stand, verhouding, uitzendtijd);
        Unlit { shader: self.achtergrond, mesh: None, data: bytemuck::bytes_of(&data).into(), images: [None; 4] }
    }

    pub fn schaduw_op_zee(&self) -> Unlit {
        self.schaduw(self.van_land, vec2(4.0, 6.0), 0.0, SCHADUW_OP_ZEE)
    }

    /// De schaduw van een opgetilde Provincie op de Provincies eromheen.
    pub fn schaduw_op_land(&self, provincie: usize, lift: f32) -> Unlit {
        self.schaduw(self.van_provincie[provincie], vec2(0.6, 0.9) * lift, DIKTE + 0.02, SCHADUW_OP_LAND * lift / LIFT)
    }

    fn schaduw(&self, s: Schaduw, opzij: Vec2, hoogte: f32, dekking: f32) -> Unlit {
        let midden = s.midden + opzij;
        let [r, g, b] = SCHADUW;
        let data = [[midden.x, hoogte, midden.y, 0.0], [s.maat.x, s.maat.y, 0.0, 0.0], [r, g, b, dekking]];
        let images = [Some(s.masker), None, None, None];
        Unlit { shader: self.schaduw, mesh: Some(self.vierkant), data: bytemuck::cast_slice(&data).into(), images }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn het_masker_van_een_provincie_is_vol_in_het_midden_en_leeg_aan_de_rand() {
        for (p, ringen) in omtrekken() {
            let m = Masker::bak(ringen.iter());
            let [x, z] = kaart::naar_kaart(kaart::indeling().provincies.iter().find(|k| k.code == p).unwrap().labelpunt);
            let op = (vec2(x, z) - m.midden + m.maat / 2.0) * FIJNHEID;
            assert!(m.beeld.get_pixel(op.x as u32, op.y as u32)[0] > 120, "{p:?}");
            let (b, h) = m.beeld.dimensions();
            let rand = (0..b).flat_map(|x| [(x, 0), (x, h - 1)]).chain((0..h).flat_map(|y| [(0, y), (b - 1, y)]));
            assert!(rand.into_iter().all(|(x, y)| m.beeld.get_pixel(x, y)[0] < 3), "{p:?}");
        }
    }

    #[test]
    fn de_achtergrond_loopt_rond_op_de_uitzendtijd() {
        let stand = kaart::standpunten()[0].stand;
        let op = |t| bytemuck::bytes_of(&Achtergrond::bouw(&Kaartstijl::STANDAARD, &stand, 16.0 / 9.0, t)).to_vec();
        assert_eq!(op(3.0), op(3.0 + RONDE_S));
        assert_ne!(op(3.0), op(3.5));
    }
}

//! Vast studiolicht, gebakken uit dezelfde ringen als het land. De schaduw op zee ligt
//! stil. Bij het optillen valt een tweede, zachtere schaduw op de omliggende provincies.
//! De kleur van een uitslag op het bovenvlak blijft ongewijzigd.

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::RenderLayers;
use bevy::image::ImageSampler;
use bevy::prelude::*;
use gedeeld::kaart::{DIKTE, LIFT};
use image::{DynamicImage, GrayImage, RgbaImage};

/// De vloer onder het land, veel groter dan ooit in beeld komt. De shader tekent erop in beeldruimte.
pub(super) fn vloer() -> Mesh {
    Plane3d::default().mesh().size(6000.0, 6000.0).build()
}

/// Een schaduw in een blauwe studio is donkerblauw, niet zwart.
const SCHADUW: LinearRgba = LinearRgba::rgb(0.004, 0.006, 0.022);

pub(super) struct Schaduw {
    vlak: Handle<Mesh>,
    masker: Handle<Image>,
    midden: Vec3,
}

impl Schaduw {
    /// Raster de omtrek één keer met de even-onevenregel, inclusief binnenwater.
    pub(super) fn bak<'a>(
        ringen: impl Iterator<Item = &'a Vec<Vec3>> + Clone,
        meshes: &mut Assets<Mesh>,
        beelden: &mut Assets<Image>,
    ) -> Self {
        let (min, max) =
            ringen.clone().flatten().fold((Vec3::MAX, Vec3::MIN), |(min, max), &p| (min.min(p), max.max(p)));
        let rand = 14.0;
        let maat = (max - min).xz() + Vec2::splat(2.0 * rand);
        let pixels = (maat * 2.0).ceil().as_uvec2();
        let mut lijnen = vec![Vec::new(); pixels.y as usize];
        let pixel = |p: Vec3| ((p - min).xz() + Vec2::splat(rand)) * pixels.as_vec2() / maat;
        for rand in ringen.flat_map(|r| r.windows(2)) {
            let (a, b) = (pixel(rand[0]), pixel(rand[1]));
            for y in a.y.min(b.y).round() as usize..a.y.max(b.y).round() as usize {
                let x = a.x + (b.x - a.x) * (y as f32 + 0.5 - a.y) / (b.y - a.y);
                lijnen[y].push(x.round() as usize);
            }
        }
        let mut masker = GrayImage::new(pixels.x, pixels.y);
        for (rij, sneden) in masker.as_mut().chunks_mut(pixels.x as usize).zip(lijnen.iter_mut()) {
            sneden.sort_unstable();
            for paar in sneden.chunks_exact(2) {
                rij[paar[0]..paar[1]].fill(255);
            }
        }
        let zacht = image::imageops::fast_blur(&masker, 8.0);
        let rgba = RgbaImage::from_fn(pixels.x, pixels.y, |x, y| image::Rgba([255, 255, 255, zacht[(x, y)][0]]));
        let mut beeld = Image::from_dynamic(DynamicImage::ImageRgba8(rgba), false, RenderAssetUsages::RENDER_WORLD);
        beeld.sampler = ImageSampler::linear();
        Self {
            vlak: meshes.add(Plane3d::default().mesh().size(maat.x, maat.y)),
            masker: beelden.add(beeld),
            midden: (min + max) * 0.5,
        }
    }

    pub(super) fn plaats(
        &self,
        commands: &mut Commands,
        laag: &RenderLayers,
        materialen: &mut Assets<StandardMaterial>,
        op_zee: bool,
    ) -> (Entity, Handle<StandardMaterial>) {
        let mat = materialen.add(StandardMaterial {
            unlit: true,
            base_color: SCHADUW.with_alpha(if op_zee { 0.72 } else { 0.0 }).into(),
            base_color_texture: Some(self.masker.clone()),
            alpha_mode: AlphaMode::Blend,
            ..default()
        });
        let positie = self.midden + if op_zee { Vec3::new(4.0, 0.0, 6.0) } else { Vec3::Y * (DIKTE + 0.02) };
        let id = commands
            .spawn((
                Mesh3d(self.vlak.clone()),
                MeshMaterial3d(mat.clone()),
                laag.clone(),
                Transform::from_translation(positie),
                if op_zee { Visibility::Inherited } else { Visibility::Hidden },
            ))
            .id();
        (id, mat)
    }

    pub(super) fn verplaats(&self, t: &mut Transform, mat: &mut StandardMaterial, lift: f32) {
        t.translation = self.midden + Vec3::new(0.6 * lift, DIKTE + 0.02, 0.9 * lift);
        mat.base_color.set_alpha(0.66 * lift / LIFT);
    }
}

const SHADER: Handle<Shader> = bevy::asset::uuid_handle!("e8905a77-e1cf-4ba0-82c1-1f680bc6f789");

pub(super) fn achtergrond(app: &mut App) {
    app.world_mut()
        .resource_mut::<Assets<Shader>>()
        .insert(
            SHADER.id(),
            Shader::from_wesl(include_str!("achtergrond.wesl"), "uitslagavond_renderer/achtergrond.wesl"),
        )
        .expect("ingebouwde achtergrond");
    app.add_plugins(MaterialPlugin::<Achtergrond>::default());
}

/// De 13 glasscherven op de vloer: (midden_x, midden_y, draai_graden).
const SCHERVEN_BASIS: [(f32, f32, f32); 13] = [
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

/// De achtergrond in sRGB: de zee met de fase van de beweging, de gloed met hoe sterk de
/// glasscherven zijn (0 tot 1), en de per-beeld vooraf berekende posities en rotaties.
#[derive(Asset, TypePath, bevy::render::render_resource::AsBindGroup, Clone, Debug, Default, PartialEq)]
pub(super) struct Achtergrond {
    #[uniform(0)]
    pub zee_fase: Vec4,
    #[uniform(0)]
    pub gloed_scherven: Vec4,
    #[uniform(0)]
    pub licht_plek: Vec4,
    #[uniform(0)]
    pub scherven: [Vec4; 13],
}

impl Achtergrond {
    pub(super) fn bouw(zee: Vec3, fase: f32, gloed: Vec3, scherven_sterk: f32) -> Self {
        let licht_plek = Vec4::new(115.0 + 60.0 * fase.sin(), 454.0, 1978.0, 1123.0 - 50.0 * fase.cos());
        let scherven = if scherven_sterk > 0.0 {
            std::array::from_fn(|i| {
                let (mx, my, draai) = SCHERVEN_BASIS[i];
                let eigen = i as f32 * 2.4;
                let (se, ce) = (fase + eigen).sin_cos();
                let hoek = (draai + 2.5 * (fase + eigen * 1.7).sin()).to_radians();
                let (sh, ch) = hoek.sin_cos();
                Vec4::new(mx + 26.0 * se, my + 26.0 * 0.45 * ce, ch, sh)
            })
        } else {
            [Vec4::ZERO; 13]
        };
        Self {
            zee_fase: zee.extend(fase),
            gloed_scherven: gloed.extend(scherven_sterk),
            licht_plek,
            scherven,
        }
    }
}

impl Material for Achtergrond {
    fn fragment_shader() -> bevy::shader::ShaderRef {
        bevy::shader::ShaderRef::Handle(SHADER)
    }

    fn enable_shadows() -> bool {
        false
    }
}

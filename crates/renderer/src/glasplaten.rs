//! Glasplaten in de diepte achter een Graphic ([`gedeeld::sjabloon::Bloksoort::Glasplaten`]): dunne
//! rechthoeken die langzaam tuimelen, licht vangen als ze naar de lamp draaien, en onscherp zijn als
//! ze ver weg staan. Bij Erin komen ze van buiten draaiend op hun plek.

use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use gedeeld::sjabloon::IngevuldBlok;

use crate::beeld::Kaartklok;

/// Hoe lang de platen erover doen om op hun plek te tuimelen, in seconden.
const KOMST_S: f32 = 1.6;
/// De beweging herhaalt zich na zoveel seconden: een heel aantal rondjes, dus zonder sprong.
const LUS_S: f64 = 240.0;
const BRANDPUNT: f32 = 1500.0;

const SHADER: Handle<Shader> = bevy::asset::uuid_handle!("0d6b7a0e-6a55-4a0b-9c0e-3f3f0f5f9a21");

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
    let (sx, cx) = h.x.sin_cos();
    let (sy, cy) = h.y.sin_cos();
    let (sz, cz) = h.z.sin_cos();
    // zelfde kolomvolgorde als mat3x3 in WGSL
    let x = Mat3::from_cols(Vec3::new(1.0, 0.0, 0.0), Vec3::new(0.0, cx, sx), Vec3::new(0.0, -sx, cx));
    let y = Mat3::from_cols(Vec3::new(cy, 0.0, -sy), Vec3::new(0.0, 1.0, 0.0), Vec3::new(sy, 0.0, cy));
    let z = Mat3::from_cols(Vec3::new(cz, sz, 0.0), Vec3::new(-sz, cz, 0.0), Vec3::new(0.0, 0.0, 1.0));
    z * y * x
}

fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[derive(ShaderType, Clone, Copy, Debug, Default, PartialEq)]
struct PlaatUniform {
    u_as: Vec4,
    v_as: Vec4,
    normaal_d: Vec4,
    maat_waas_glans: Vec4,
}

pub struct GlasplatenPlugin;

impl Plugin for GlasplatenPlugin {
    fn build(&self, app: &mut App) {
        app.world_mut()
            .resource_mut::<Assets<Shader>>()
            .insert(SHADER.id(), Shader::from_wesl(include_str!("glasplaten.wesl"), "uitslagavond_renderer/glasplaten.wesl"))
            .expect("ingebouwde glasplaten");
        app.add_plugins(UiMaterialPlugin::<Glas>::default())
            .init_resource::<Kaartklok>()
            .add_systems(PostUpdate, beweeg.before(bevy::ui::UiSystems::Prepare));
    }
}

/// Een Blok met glasplaten. [`crate::graphic`] zet hoe zichtbaar het is.
#[derive(Component)]
pub struct Platenveld {
    kleur: Vec4,
    /// Extra onscherpte (y) en de maat (z, w), in pixels van het 1080p-beeld.
    plek: Vec4,
    vervaag: f32,
    pub zichtbaar: f32,
    pub weg: bool,
    komst: f32,
    vertrek: f32,
    laatste: Option<(f32, f32, f32, f32)>,
}

impl Platenveld {
    /// `begin` is de dekking waarmee het Blok start: bij 1 staat de Graphic er meteen, en de platen dus
    /// ook.
    pub fn nieuw(blok: &IngevuldBlok, dekking: u8, vervaag_rechts: u8, begin: f32) -> Self {
        let k = LinearRgba::from(crate::blokken::kleur(blok.kleur));
        let p = blok.plek;
        Platenveld {
            kleur: Vec4::new(k.red, k.green, k.blue, f32::from(dekking) / 100.0),
            // zwakke platen horen op de achtergrond: die zijn ook onscherp
            plek: Vec4::new(0.0, (60.0 - f32::from(dekking)).max(0.0) * 0.14, p.breedte as f32, p.hoogte as f32),
            vervaag: f32::from(vervaag_rechts) / 100.0,
            zichtbaar: begin,
            weg: false,
            komst: if begin >= 1.0 { 1.0 } else { 0.0 },
            vertrek: 0.0,
            laatste: None,
        }
    }
}

#[derive(Asset, TypePath, AsBindGroup, Clone, Debug, Default, PartialEq)]
struct Glas {
    #[uniform(0)]
    kleur: Vec4,
    #[uniform(0)]
    plek: Vec4,
    #[uniform(0)]
    stand: Vec4,
    #[uniform(0)]
    platen: [PlaatUniform; 15],
}

impl Glas {
    fn bouw(v: &Platenveld, lus: f32) -> Self {
        let kleur = v.kleur * Vec4::new(1.0, 1.0, 1.0, v.zichtbaar);
        let alfa_basis = (1.0 - v.vertrek) * smoothstep(0.0, 0.35, v.komst) * kleur.w;
        let schaal = (v.plek.w / 760.0).clamp(0.62, 1.25);
        let plek = Vec4::new(5.0 * schaal, v.plek.y, v.plek.z, v.plek.w);
        let stand = Vec4::new(alfa_basis, v.komst, v.vertrek, v.vervaag);
        let platen = if alfa_basis > 0.0 {
            let half = Vec2::new(v.plek.z, v.plek.w) * 0.5;
            let rest = (1.0 - v.komst).powi(3);
            let weg = v.vertrek * v.vertrek;
            let spreid = 1.0 + 1.5 * rest + 0.7 * weg;
            let licht = Vec3::new(-0.35, -0.75, -0.55).normalize();
            let oog = Vec3::new(0.0, 0.0, -BRANDPUNT);
            std::array::from_fn(|i| {
                let s = &PLATEN[i];
                let n = i as f32;
                let ver = 1.0 + s.plek[2] / BRANDPUNT;
                let mut midden = Vec3::new(
                    s.plek[0] * half.x * spreid * ver,
                    s.plek[1] * half.y * spreid * ver,
                    s.plek[2] - 500.0 * rest,
                );
                midden.x += (lus * 7.0 + n * 2.4).sin() * 16.0;
                midden.y += (lus * 6.0 + n * 1.7).cos() * 16.0;
                let extra = (rest * 4.2 + weg * 1.6) * if (i & 1) == 0 { 1.0 } else { -1.0 };
                let r = draai(
                    Vec3::from(s.hoek)
                        + Vec3::new(
                            lus * s.rondjes + extra,
                            0.35 * (lus * 9.0 + n).sin() + extra * 0.4,
                            0.12 * (lus * 5.0 + n * 3.1).sin(),
                        ),
                );
                let maat = Vec2::from(s.maat) * schaal;
                let normaal = r.z_axis;
                let waas = 1.3 + (midden.z - 160.0).abs() * 0.016 + v.plek.y;
                let glans = normaal.dot(licht).abs().powi(5);
                let oog_midden = oog - midden;
                PlaatUniform {
                    u_as: r.x_axis.extend(oog_midden.dot(r.x_axis)),
                    v_as: r.y_axis.extend(oog_midden.dot(r.y_axis)),
                    normaal_d: normaal.extend((midden - oog).dot(normaal)),
                    maat_waas_glans: Vec4::new(maat.x, maat.y, waas, 0.62 * glans),
                }
            })
        } else {
            [PlaatUniform::default(); 15]
        };
        Glas { kleur, plek, stand, platen }
    }
}

impl UiMaterial for Glas {
    fn fragment_shader() -> bevy::shader::ShaderRef {
        bevy::shader::ShaderRef::Handle(SHADER)
    }
}

fn beweeg(
    mut commands: Commands,
    tijd: Res<Time>,
    klok: Res<Kaartklok>,
    mut glas: ResMut<Assets<Glas>>,
    mut velden: Query<(Entity, &mut Platenveld, Option<&MaterialNode<Glas>>)>,
) {
    // op de uitzendklok, zodat de Ether en de Reserve hetzelfde tonen
    let lus = (klok.seconden.rem_euclid(LUS_S) / LUS_S) as f32 * std::f32::consts::TAU;
    let dt = tijd.delta_secs();
    for (e, mut v, mat) in &mut velden {
        // pas tellen als het Blok in beeld komt, niet terwijl het op de vorige Graphic wacht
        if v.zichtbaar > 0.0 && !v.weg {
            v.komst = (v.komst + dt / KOMST_S).min(1.0);
        }
        if v.weg {
            v.vertrek = (v.vertrek + dt / 0.5).min(1.0);
        }
        let sleutel = (lus, v.zichtbaar, v.komst, v.vertrek);
        if mat.is_some() && v.laatste == Some(sleutel) {
            continue;
        }
        v.laatste = Some(sleutel);
        let nieuw = Glas::bouw(&v, lus);
        match mat {
            Some(m) => {
                if let Some(mut g) = glas.get_mut(&m.0) {
                    *g = nieuw;
                }
            }
            None => {
                commands.entity(e).insert(MaterialNode(glas.add(nieuw)));
            }
        }
    }
}

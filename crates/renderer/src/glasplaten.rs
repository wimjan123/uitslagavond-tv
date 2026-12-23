//! Glasplaten in de diepte achter een Graphic ([`gedeeld::sjabloon::Bloksoort::Glasplaten`]): dunne
//! rechthoeken die langzaam tuimelen, licht vangen als ze naar de lamp draaien, en onscherp zijn als
//! ze ver weg staan. Bij Erin komen ze van buiten draaiend op hun plek.

use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use gedeeld::sjabloon::IngevuldBlok;

use crate::beeld::Kaartklok;

/// Hoe lang de platen erover doen om op hun plek te tuimelen, in seconden.
const KOMST_S: f32 = 1.6;
/// De beweging herhaalt zich na zoveel seconden: een heel aantal rondjes, dus zonder sprong.
const LUS_S: f64 = 240.0;

const SHADER: Handle<Shader> = bevy::asset::uuid_handle!("0d6b7a0e-6a55-4a0b-9c0e-3f3f0f5f9a21");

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
        }
    }
}

#[derive(Asset, TypePath, AsBindGroup, Clone, Debug, Default)]
struct Glas {
    #[uniform(0)]
    kleur: Vec4,
    #[uniform(0)]
    plek: Vec4,
    /// De draaiing van de lus (0 tot 2 pi), hoe ver de platen er zijn, hoe ver ze weer weg zijn, en over
    /// welk deel van de breedte ze rechts weglopen.
    #[uniform(0)]
    stand: Vec4,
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
        let nieuw = Glas {
            kleur: v.kleur * Vec4::new(1.0, 1.0, 1.0, v.zichtbaar),
            plek: v.plek,
            stand: Vec4::new(lus, v.komst, v.vertrek, v.vervaag),
        };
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

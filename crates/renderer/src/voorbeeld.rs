//! De rol Voorbeeld: draait op de regie-pc zonder venster en stuurt kleine beelden naar het
//! dashboard. Hij tekent drie beelden: de klaargezette Graphic (het Voorbeeld), de Graphic
//! in de Ether zoals de Ether hem tekent, en het eigen beeld van de Videowand (voor de
//! Videowand-lade, #74). Een beeld gaat alleen weg als het veranderd is.

use std::sync::mpsc::SyncSender;
use std::time::Duration;

use bevy::camera::RenderTarget;
use bevy::prelude::*;
use bevy::render::gpu_readback::{Readback, ReadbackComplete};
use bevy::render::render_resource::TextureUsages;
use gedeeld::Monitor;

use crate::beeld::{Doel, Wandtempo, lege_zaalcamera, zaalcamera};
use crate::camera::EtherCamera;
use crate::graphic::Bron;
use crate::opname::maak_doel;
use crate::volging::{Standen, Zender};

/// Grootte van de beelden voor het dashboard: scherp 720p (ADR 0005).
pub const KLEIN: (u32, u32) = (1280, 720);
/// Hoeveel beelden per seconde het Voorbeeld tekent en verstuurt: zoveel als een gewoon beeldscherm
/// toont. Een stilstaand beeld gaat dankzij de vingerafdruk niet opnieuw weg.
pub const PER_SECONDE: f64 = 60.0;
/// De Videowand staat meestal dicht in het dashboard. Dan is één op de zoveel beelden genoeg; na een
/// wijziging op de wand gaat hij [`WAND_VLOT`] lang op volle snelheid.
const WAND_DEELT: u32 = 12;
const WAND_VLOT: Duration = Duration::from_secs(4);
/// Zoveel beelden per Monitor mogen op hun JPEG wachten: meer, en het beeld loopt achter. Een beeld dat
/// er niet bij past, valt weg; het volgende komt een tel later.
const WACHTRIJ: usize = 2;
/// De videokaart levert rijen in veelvouden van 256 bytes. Deze breedte past precies.
const _: () = assert!(KLEIN.0 * 4 % 256 == 0);
/// Kwaliteit van de JPEG (1 tot 100).
const KWALITEIT: u8 = 82;

pub struct VoorbeeldPlugin {
    /// Of het Voorbeeld zijn kleine beelden naar de server stuurt. Niet met `--beeld` of
    /// `--reeks`: die vangen zelf het beeld van het Voorbeeld, en twee vangsten van hetzelfde
    /// beeld in één ronde laten Bevy er één weggooien ("Duplicate render target"), waarna de
    /// Renderer bleef wachten.
    pub stuur_beelden: bool,
}

impl Plugin for VoorbeeldPlugin {
    fn build(&self, app: &mut App) {
        // De Graphics zijn ontworpen voor 1080p; zo passen ze precies in het kleine beeld.
        app.insert_resource(UiScale(KLEIN.0 as f32 / crate::BREEDTE as f32));
        let handle = app.world().resource::<Doel>().0.clone();
        maak_leesbaar(app, &handle);
        let ether = maak_doel(app, KLEIN);
        let wand = maak_doel(app, KLEIN);
        maak_leesbaar(app, &ether.0);
        maak_leesbaar(app, &wand.0);
        app.insert_resource(EtherDoel(ether))
            .insert_resource(WandDoel(wand))
            .add_systems(Startup, (maak_ether_camera, maak_wand_camera));
        if self.stuur_beelden {
            let vangsten = Vangsten::nieuw(app.world().resource::<Zender>());
            app.insert_resource(vangsten).add_systems(Startup, maak_vangsten).add_systems(Update, kies_wandtempo).add_systems(Last, vang);
        }
    }
}

#[derive(Resource)]
struct EtherDoel(Doel);

#[derive(Resource)]
struct WandDoel(Doel);

#[derive(Component)]
struct Wandcamera;

/// Per Monitor de draad die er JPEG's van maakt. Eén draad per Monitor houdt de beelden op volgorde en
/// even ver uit elkaar.
#[derive(Resource)]
struct Vangsten([SyncSender<Vec<u8>>; 3]);

impl Vangsten {
    fn nieuw(zender: &Zender) -> Self {
        Vangsten(std::array::from_fn(|i| {
            let (werk, binnen) = std::sync::mpsc::sync_channel::<Vec<u8>>(WACHTRIJ);
            let zender = zender.0.clone();
            std::thread::Builder::new()
                .name(format!("jpeg-{i}"))
                .spawn(move || {
                    let mut vorige = None;
                    while let Ok(rgba) = binnen.recv() {
                        if let Some(jpeg) = maak_jpeg(&rgba, KLEIN, &mut vorige) {
                            zender.stuur(MONITORS[i], jpeg);
                        }
                    }
                })
                .expect("een draad voor de kleine beelden");
            werk
        }))
    }
}

/// Laat het beeld van dit doel teruglezen naar het geheugen.
fn maak_leesbaar(app: &mut App, doel: &RenderTarget) {
    let mut beelden = app.world_mut().resource_mut::<Assets<Image>>();
    if let Some(mut beeld) = beelden.get_mut(&beeld_van(doel)) {
        beeld.texture_descriptor.usage |= TextureUsages::COPY_SRC;
    }
}

fn beeld_van(doel: &RenderTarget) -> Handle<Image> {
    let RenderTarget::Image(beeld) = doel else {
        unreachable!("het Voorbeeld tekent altijd in een beeld")
    };
    beeld.handle.clone()
}

/// Leest het beeld van deze Monitor terug zolang hij een [`Readback`] heeft. Bevy gebruikt daarvoor
/// steeds dezelfde paar buffers. Een `Screenshot` maakt er elke keer nieuwe, en bij 120 per seconde
/// liep het geheugen vol.
#[derive(Component)]
struct Vangst(usize);

fn maak_vangsten(mut commands: Commands) {
    for i in 0..MONITORS.len() {
        commands.spawn(Vangst(i)).observe(
            move |mut gelezen: On<ReadbackComplete>, vangsten: Res<Vangsten>| {
                let _ = vangsten.0[i].try_send(std::mem::take(&mut gelezen.data));
            },
        );
    }
}

const MONITORS: [Monitor; 3] = [Monitor::Voorbeeld, Monitor::Ether, Monitor::Videowand];

fn maak_ether_camera(
    mut commands: Commands,
    doel: Res<EtherDoel>,
    vast: Option<Res<crate::volging::VastZaalpakket>>,
) {
    if vast.is_some_and(|v| v.0) {
        commands.spawn((
            EtherCamera,
            zaalcamera(),
            Camera { order: 1, ..default() },
            doel.0.0.clone(),
            Bron::Ether,
        ));
    } else {
        commands.spawn((
            EtherCamera,
            lege_zaalcamera(),
            Camera { order: 1, ..default() },
            doel.0.0.clone(),
            Bron::Ether,
        ));
    }
}

/// De camera van de Videowand: geen Zaal, alleen de eigen Kaart en de laag van de wand.
fn maak_wand_camera(mut commands: Commands, doel: Res<WandDoel>) {
    commands.spawn((
        Camera3d::default(),
        Camera { order: 2, clear_color: ClearColorConfig::Custom(Color::BLACK), ..default() },
        bevy::core_pipeline::tonemapping::Tonemapping::None,
        bevy::core_pipeline::tonemapping::DebandDither::Disabled,
        Msaa::Off,
        doel.0.0.clone(),
        bevy::camera::visibility::RenderLayers::layer(31),
        Bron::Videowand,
        Wandcamera,
    ));
}

/// Bepaalt vóór het tekenen of de Videowand dit beeld meedoet.
fn kies_wandtempo(
    standen: Res<Standen>,
    tijd: Res<Time>,
    mut tempo: ResMut<Wandtempo>,
    mut wand: Query<&mut Camera, With<Wandcamera>>,
    mut klok: Local<(u64, Duration, u32)>,
) {
    let sinds = standen.huidig.as_ref().map_or(0, |s| s.stand.videowand.sinds);
    if klok.0 != sinds {
        (klok.0, klok.1) = (sinds, tijd.elapsed() + WAND_VLOT);
    }
    klok.2 = klok.2.wrapping_add(1);
    tempo.overslaan = tijd.elapsed() >= klok.1 && klok.2 % WAND_DEELT != 0;
    for mut camera in &mut wand {
        if camera.is_active == tempo.overslaan {
            camera.is_active = !tempo.overslaan;
        }
    }
}

/// De Videowand alleen als hij dit beeld getekend is, de andere twee altijd.
fn vang(
    mut commands: Commands,
    (voorbeeld, ether, wand): (Res<Doel>, Res<EtherDoel>, Res<WandDoel>),
    tempo: Res<Wandtempo>,
    vangsten: Query<(Entity, &Vangst, Has<Readback>)>,
) {
    for (entiteit, vangst, leest) in &vangsten {
        let wil = MONITORS[vangst.0] != Monitor::Videowand || tempo.aan();
        if wil && !leest {
            let doel = [&voorbeeld.0, &ether.0.0, &wand.0.0][vangst.0];
            commands.entity(entiteit).insert(Readback::texture(beeld_van(doel)));
        } else if !wil && leest {
            commands.entity(entiteit).remove::<Readback>();
        }
    }
}

/// Een snelle vingerafdruk van de pixels: vier onafhankelijke banen (32 bytes per stap) voor
/// maximale instructie-parallelliteit op de CPU, met controle op elke byte.
fn vingerafdruk(bytes: &[u8]) -> u64 {
    const K: u64 = 0x517c_c1b7_2722_0a95;
    let meng = |h: u64, w: u64| (h.rotate_left(5) ^ w).wrapping_mul(K);
    let (blokken, staart) = bytes.as_chunks::<32>();
    let (mut h0, mut h1, mut h2, mut h3) = (0u64, 0x9e37_79b9_7f4a_7c15u64, 0xbf58_476d_1ce4_e5b9u64, 0x94d0_49bb_1331_11ebu64);
    for b in blokken {
        let w0 = u64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]);
        let w1 = u64::from_le_bytes([b[8], b[9], b[10], b[11], b[12], b[13], b[14], b[15]]);
        let w2 = u64::from_le_bytes([b[16], b[17], b[18], b[19], b[20], b[21], b[22], b[23]]);
        let w3 = u64::from_le_bytes([b[24], b[25], b[26], b[27], b[28], b[29], b[30], b[31]]);
        h0 = meng(h0, w0);
        h1 = meng(h1, w1);
        h2 = meng(h2, w2);
        h3 = meng(h3, w3);
    }
    let mut h = meng(meng(meng(h0, h1), h2), h3);
    let (delen, rest) = staart.as_chunks::<8>();
    for d in delen {
        h = meng(h, u64::from_le_bytes(*d));
    }
    for &b in rest {
        h = meng(h, u64::from(b));
    }
    h
}

/// Maakt van een vangst een JPEG, als het beeld anders is dan het vorige.
fn maak_jpeg(rgba: &[u8], (breedte, hoogte): (u32, u32), vorige: &mut Option<u64>) -> Option<Vec<u8>> {
    let afdruk = vingerafdruk(rgba);
    if vorige.replace(afdruk) == Some(afdruk) {
        return None;
    }
    let mut jpeg = Vec::with_capacity(96 * 1024);
    let mut encoder = jpeg_encoder::Encoder::new(&mut jpeg, KWALITEIT);
    encoder.set_sampling_factor(jpeg_encoder::SamplingFactor::F_2_2);
    if let Err(e) = encoder.encode(rgba, breedte as u16, hoogte as u16, jpeg_encoder::ColorType::Rgba) {
        error!("klein beeld niet te maken: {e}");
        return None;
    }
    Some(jpeg)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alleen_een_ander_beeld_gaat_weg() {
        let beeld = |kleur: u8| [kleur, 0, 0, 255].repeat(32 * 16);
        let maat = (32, 16);
        let mut vorige = None;
        let jpeg = maak_jpeg(&beeld(10), maat, &mut vorige).expect("het eerste beeld");
        assert_eq!(jpeg[..2], [0xff, 0xd8]);
        assert!(maak_jpeg(&beeld(10), maat, &mut vorige).is_none(), "gelijk gebleven");
        assert!(maak_jpeg(&beeld(20), maat, &mut vorige).is_some(), "veranderd");
        assert!(maak_jpeg(&beeld(10), maat, &mut vorige).is_some(), "weer veranderd");
    }

    #[test]
    fn de_vingerafdruk_ziet_een_andere_pixel_ook_aan_het_eind() {
        let a = vec![7u8; 1003];
        for plek in [0, 500, 1002] {
            let mut b = a.clone();
            b[plek] ^= 1;
            assert_ne!(vingerafdruk(&a), vingerafdruk(&b), "{plek}");
        }
    }
}

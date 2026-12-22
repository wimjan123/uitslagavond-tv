//! AR in de virtuele studio ([`gedeeld::ar`]): de derde wereld naast de Zaal en de Kaart.
//!
//! Elk beeld (de Ether, en in de rol Voorbeeld ook het Voorbeeld) heeft een eigen studio met een eigen
//! camera, zoals de Kaart. Die tekent het beeld uit het Studiopakket met zijn diepte ([`Plaat`]) en
//! daarin het AR-paneel: een glazen plaat op de tafel met de vormen van de Kaart rechtop. Omdat elk
//! punt van de studio op zijn echte afstand staat, dekt een schouder of glas het paneel vanzelf af.
//!
//! De tekst van het paneel is een eigen UI-beeld dat op de plaat ligt.

mod pakket;

use std::f32::consts::FRAC_PI_2;
use std::path::PathBuf;

use bevy::camera::visibility::{NoFrustumCulling, RenderLayers};
use bevy::camera::{ClearColorConfig, RenderTarget};
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, TextureFormat};
use gedeeld::ar::{Arbeeld, Paneeltekst};
use gedeeld::camera::Camerastand;
use gedeeld::kaart::{DIKTE, Wereld, indeling, naar_kaart};
use gedeeld::kaartbeeld::Kaartbeeld;
use gedeeld::onderdeel::Onderdeel;
use gedeeld::sjabloon::Stijl;
use gedeeld::{Kleur, Rol, Uitzendmodus};

use crate::Rolinfo;
use crate::beeld::{Kaartklok, OvervloeiStand};
use crate::bestanden::Bestanden;
use crate::blokken::beeld_deel;
use crate::camera::Cameraplekken;
use crate::graphic::Bron;
use crate::kaart::{eindkleur, provincievormen, randkleur, srgb, tekst};
use crate::volging::Standen;

const LAAG_ETHER: usize = 14;
const LAAG_KLAAR: usize = 15;

/// Hoe hoog het paneel is ten opzichte van zijn breedte.
const VERHOUDING: f32 = 1.12;
/// Het paneel in UI-pixels: zo breed is het ontwerp van de tekst.
const PANEEL_PX: f32 = 920.0;
/// Hoeveel echte pixels de tekst per UI-pixel krijgt.
const SCHERPTE: f32 = 1.5;
/// Zoveel draait het paneel van de camera weg, zodat je de dikte van het land ziet.
const WEGDRAAIEN: f32 = 0.32;
/// Seconden bij snelheid 100: de plaat komt omhoog, en de inhoud wisselt.
const PLAAT_DUUR: f32 = 0.6;
const WISSEL_DUUR: f32 = 0.25;
/// Wanneer de Provincies komen, hun kleur krijgen en wanneer de tekst verschijnt.
const LAND_START: f32 = 0.35;
const KLEUR_START: f32 = 0.85;
const TEKST_START: f32 = 1.0;
/// Het land staat iets boven de plaat, en is dikker dan op de Kaart.
const LAND_DIKTE: f32 = 2.6;

pub struct ArPlugin {
    /// De map van het Studiopakket. Zonder pakket staat het paneel in een lege ruimte.
    pub studio: Option<PathBuf>,
}

impl Plugin for ArPlugin {
    fn build(&self, app: &mut App) {
        app.world_mut()
            .resource_mut::<Assets<Shader>>()
            .insert(SHADER.id(), Shader::from_wesl(include_str!("ar/plaat.wesl"), "uitslagavond_renderer/plaat.wesl"))
            .expect("ingebouwde studioplaat");
        app.add_plugins(MaterialPlugin::<Plaat>::default())
            .insert_resource(Studiobron { map: self.studio.clone(), pakket: None, lader: None, platen: Vec::new() })
            .add_systems(Update, (laad_studio, bouw_ar).chain())
            .add_systems(
                PostUpdate,
                werk_ar_bij.after(crate::camera::ZetCamera).before(TransformSystems::Propagate).before(bevy::ui::UiSystems::Prepare),
            );
    }
}

const SHADER: Handle<Shader> = bevy::asset::uuid_handle!("5b0c5a4e-0f0a-4a56-9d0c-7a4c1c1f9a53");

/// Het beeld van een camerastand met zijn diepte.
#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
struct Plaat {
    #[uniform(0)]
    rechts: Vec4,
    #[uniform(0)]
    op: Vec4,
    #[uniform(0)]
    vooruit: Vec4,
    #[texture(1)]
    #[sampler(2)]
    beeld: Handle<Image>,
    #[texture(3, sample_type = "u_int")]
    diepte: Handle<Image>,
}

impl Material for Plaat {
    fn fragment_shader() -> bevy::shader::ShaderRef {
        bevy::shader::ShaderRef::Handle(SHADER)
    }

    fn enable_shadows() -> bool {
        false
    }

    fn enable_prepass() -> bool {
        false
    }
}

#[derive(Resource)]
struct Studiobron {
    map: Option<PathBuf>,
    pakket: Option<pakket::Pakket>,
    lader: Option<pakket::Lader>,
    /// Per camerastand van het pakket de plaat, zodra die binnen is.
    platen: Vec<Option<Handle<Plaat>>>,
}

impl Studiobron {
    /// De camerastand van het pakket waar deze camera staat: een camera in de studio gaat niet van
    /// zijn plek.
    fn bij(&self, stand: &Camerastand) -> Option<(usize, &pakket::Pakketstand)> {
        let afstand = |s: &pakket::Pakketstand| Vec3::from(s.stand.positie).distance_squared(Vec3::from(stand.positie));
        self.pakket.as_ref()?.standen.iter().enumerate().min_by(|a, b| afstand(a.1).total_cmp(&afstand(b.1)))
    }

    fn plek(&self) -> pakket::Plek {
        self.pakket.as_ref().map_or(pakket::Plek { positie: [0.0; 3], breedte: 0.9 }, |p| p.plek)
    }
}

fn draaiing(stand: &Camerastand, kanteling: f32) -> Quat {
    crate::camera::transform(stand).rotation * Quat::from_rotation_z(kanteling)
}

/// Begint met laden zodra de Stand een studio heeft, en maakt van elk beeld een plaat.
fn laad_studio(
    standen: Res<Standen>,
    mut bron: ResMut<Studiobron>,
    mut beelden: ResMut<Assets<Image>>,
    mut platen: ResMut<Assets<Plaat>>,
) {
    if bron.pakket.is_none() {
        let gevraagd = standen.huidig.as_ref().is_some_and(|s| s.stand.studio.is_some() && s.stand.uitzendmodus == Uitzendmodus::ProvincialeStaten);
        let Some(map) = bron.map.clone().filter(|_| gevraagd) else { return };
        match pakket::lees(&map) {
            Ok(p) => {
                bron.lader = Some(pakket::laad(map, &p));
                bron.platen = vec![None; p.standen.len()];
                bron.pakket = Some(p);
            }
            Err(e) => {
                error!("Studiopakket: {e}");
                bron.map = None;
            }
        }
        return;
    }
    let binnen = bron.lader.as_ref().map(pakket::Lader::binnen).unwrap_or_default();
    for b in binnen {
        let p = bron.pakket.as_ref().expect("net gecontroleerd");
        let s = &p.standen[b.index];
        let r = draaiing(&s.stand, s.kanteling);
        let half = (s.stand.beeldhoek / 2.0).tan() * s.overscan;
        let verhouding = b.beeld.width() as f32 / b.beeld.height() as f32;
        let plaat = platen.add(Plaat {
            rechts: (r * Vec3::X).extend(half * verhouding),
            op: (r * Vec3::Y).extend(half),
            vooruit: (r * Vec3::NEG_Z).extend(p.diepte_stap_m),
            beeld: beelden.add(b.beeld),
            diepte: beelden.add(b.diepte),
        });
        bron.platen[b.index] = Some(plaat);
        info!("studiocamera {} van {} geladen", b.index + 1, bron.platen.len());
    }
}

#[derive(Component)]
struct HeeftStudio;

struct Paneelprovincie {
    provincie: Onderdeel,
    groep: Entity,
    boven: Handle<StandardMaterial>,
    rand: Handle<StandardMaterial>,
    zij: Handle<StandardMaterial>,
    groeven: Handle<StandardMaterial>,
    /// De volgorde van opkomen, van zuid naar noord.
    rang: f32,
}

/// De studio met het paneel voor één beeld.
#[derive(Component)]
struct Arset {
    bron: Bron,
    camera: Entity,
    knoop: Entity,
    achter: Entity,
    paneel: Entity,
    land: Entity,
    glas: Vec<(Handle<StandardMaterial>, f32)>,
    schaduw: Handle<StandardMaterial>,
    provincies: Vec<Paneelprovincie>,
    tekst_camera: Entity,
    tekst_wortel: Entity,
    tekst_materiaal: Handle<StandardMaterial>,
    zichtbaar: bool,
    snede: Option<u32>,
    /// Wat er op het paneel staat, hoe ver de plaat omhoog is en hoe lang de inhoud er al staat.
    getoond: Option<Arbeeld>,
    plaat: f32,
    tijd: f32,
    weg: f32,
    gebouwd: Option<(Paneeltekst, Stijl, usize)>,
}

fn vloei(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn uitloop(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

fn effen(materialen: &mut Assets<StandardMaterial>, kleur: Color, modus: AlphaMode) -> Handle<StandardMaterial> {
    materialen.add(StandardMaterial { unlit: true, base_color: kleur, alpha_mode: modus, cull_mode: None, ..default() })
}

/// Een zachte vlek voor de schaduw onder het paneel.
fn vlek() -> Image {
    let n = 64u32;
    let beeld = image::RgbaImage::from_fn(n, n, |x, y| {
        let d = Vec2::new(x as f32 + 0.5, y as f32 + 0.5) / n as f32 * 2.0 - 1.0;
        image::Rgba([255, 255, 255, (vloei(1.0 - d.length()) * 255.0) as u8])
    });
    Image::from_dynamic(beeld.into(), false, bevy::asset::RenderAssetUsages::RENDER_WORLD)
}

#[expect(clippy::too_many_arguments, reason = "een Bevy-systeem krijgt elke Query en Resource als eigen parameter")]
fn bouw_ar(
    mut commands: Commands,
    standen: Res<Standen>,
    rolinfo: Res<Rolinfo>,
    bron: Res<Studiobron>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materialen: ResMut<Assets<StandardMaterial>>,
    mut beelden: ResMut<Assets<Image>>,
    mut vormen: Local<Vec<(Onderdeel, [Handle<Mesh>; 4])>>,
    cameras: Query<(Entity, &Bron), (With<Camera3d>, Without<HeeftStudio>)>,
) {
    let Some(stand) = standen.huidig.as_ref().map(|s| &s.stand) else { return };
    if stand.studio.is_none() || stand.uitzendmodus != Uitzendmodus::ProvincialeStaten {
        return;
    }
    // het pakket geeft de plek van het paneel
    if bron.map.is_some() && bron.pakket.is_none() {
        return;
    }
    let klein = rolinfo.rol == Rol::Voorbeeld;
    let (breedte, hoogte) = if klein { crate::voorbeeld::KLEIN } else { (crate::BREEDTE, crate::HOOGTE) };
    for (bron_camera, &van) in &cameras {
        let laag = match van {
            Bron::Ether => LAAG_ETHER,
            Bron::Klaar => LAAG_KLAAR,
            Bron::Videowand => continue,
        };
        commands.entity(bron_camera).insert(HeeftStudio);
        if vormen.is_empty() {
            vormen.extend(provincievormen().into_iter().map(|(p, m)| (p, m.map(|m| meshes.add(m)))));
        }
        let laag = RenderLayers::layer(laag);
        let doel = beelden.add(Image::new_target_texture(breedte, hoogte, TextureFormat::Rgba8UnormSrgb, None));
        let camera = commands
            .spawn((
                Camera3d::default(),
                Camera { order: if van == Bron::Ether { -4 } else { -3 }, clear_color: ClearColorConfig::Custom(Color::srgb_u8(6, 9, 20)), is_active: false, ..default() },
                RenderTarget::from(doel.clone()),
                Tonemapping::None,
                Msaa::Sample4,
                laag.clone(),
                Transform::default(),
                Projection::Perspective(PerspectiveProjection { near: 0.1, far: 100.0, ..default() }),
            ))
            .id();
        let knoop = commands
            .spawn((
                UiTargetCamera(bron_camera),
                GlobalZIndex(-1),
                Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() },
                ImageNode::new(doel),
                Visibility::Hidden,
            ))
            .id();
        // het studiobeeld vult het hele beeld; de shader zet elk punt op zijn diepte
        let achter = commands
            .spawn((ChildOf(camera), Mesh3d(meshes.add(Rectangle::new(40.0, 40.0))), Transform::from_xyz(0.0, 0.0, -5.0), NoFrustumCulling, laag.clone(), Visibility::Hidden))
            .id();

        let plek = bron.plek();
        let (b, h) = (plek.breedte, plek.breedte * VERHOUDING);
        let paneel = commands.spawn((Transform::from_translation(plek.positie.into()), Visibility::Hidden, laag.clone())).id();
        let kleuren = &stand.stijl.kleuren;
        let licht = Color::srgb_u8(214, 226, 255);
        let mut glas = Vec::new();
        let mut deel = |commands: &mut Commands, maat: Vec3, plek: Vec3, kleur: Color| {
            let mat = effen(&mut materialen, kleur, AlphaMode::Blend);
            glas.push((mat.clone(), kleur.alpha()));
            commands.spawn((ChildOf(paneel), Mesh3d(meshes.add(Cuboid::from_size(maat))), MeshMaterial3d(mat), Transform::from_translation(plek), laag.clone()));
        };
        let mut plaatkleur = srgb(kleuren.vlak);
        plaatkleur.set_alpha(0.74);
        deel(&mut commands, Vec3::new(b, h, 0.004), Vec3::new(0.0, h / 2.0, -0.004), plaatkleur);
        let lijst = 0.006;
        for (maat, plek, dekking) in [
            (Vec3::new(b, lijst, 0.016), Vec3::new(0.0, h, 0.0), 0.95),
            (Vec3::new(b, lijst, 0.016), Vec3::new(0.0, lijst / 2.0, 0.0), 0.55),
            (Vec3::new(lijst, h, 0.016), Vec3::new(-b / 2.0, h / 2.0, 0.0), 0.6),
            (Vec3::new(lijst, h, 0.016), Vec3::new(b / 2.0, h / 2.0, 0.0), 0.6),
        ] {
            deel(&mut commands, maat, plek, licht.with_alpha(dekking));
        }
        let schaduw = materialen.add(StandardMaterial {
            unlit: true,
            base_color: Color::NONE,
            base_color_texture: Some(beelden.add(vlek())),
            alpha_mode: AlphaMode::Blend,
            depth_bias: -10.0,
            ..default()
        });
        commands.spawn((
            ChildOf(paneel),
            Mesh3d(meshes.add(Plane3d::default().mesh().size(b * 1.35, 0.42))),
            MeshMaterial3d(schaduw.clone()),
            Transform::from_xyz(0.0, 0.004, 0.02),
            laag.clone(),
        ));

        let land = commands.spawn((ChildOf(paneel), Transform::default(), Visibility::default(), laag.clone())).id();
        let mut provincies = Vec::new();
        for (p, m) in vormen.iter() {
            let zuid = indeling().provincies.iter().find(|k| k.code == *p).map_or(0.0, |k| k.labelpunt[1]);
            let boven = effen(&mut materialen, Color::BLACK, AlphaMode::Opaque);
            let rand = effen(&mut materialen, Color::BLACK, AlphaMode::Opaque);
            let zij = effen(&mut materialen, Color::BLACK, AlphaMode::Opaque);
            let groeven = effen(&mut materialen, Color::NONE, AlphaMode::Blend);
            let groep = commands.spawn((ChildOf(land), Transform::default(), Visibility::Hidden, laag.clone())).id();
            for (mesh, mat, y) in [(&m[0], &boven, 0.001), (&m[1], &rand, 0.0), (&m[2], &zij, 0.0), (&m[3], &groeven, 0.1)] {
                commands.spawn((ChildOf(groep), Mesh3d(mesh.clone()), MeshMaterial3d(mat.clone()), Transform::from_xyz(0.0, y, 0.0), laag.clone()));
            }
            provincies.push((zuid, Paneelprovincie { provincie: *p, groep, boven, rand, zij, groeven, rang: 0.0 }));
        }
        provincies.sort_by(|a, b| a.0.total_cmp(&b.0));
        let provincies = provincies.into_iter().enumerate().map(|(i, (_, p))| Paneelprovincie { rang: i as f32, ..p }).collect();

        let schaal = if klein { crate::voorbeeld::KLEIN.0 as f32 / crate::BREEDTE as f32 } else { 1.0 };
        let px = Vec2::new(PANEEL_PX, PANEEL_PX * VERHOUDING) * SCHERPTE;
        let tekstbeeld = beelden.add(Image::new_target_texture(px.x as u32, px.y as u32, TextureFormat::Rgba8UnormSrgb, None));
        let tekst_camera = commands
            .spawn((
                Camera2d,
                Camera { order: if van == Bron::Ether { -6 } else { -5 }, clear_color: ClearColorConfig::Custom(Color::NONE), is_active: false, ..default() },
                RenderTarget::from(tekstbeeld.clone()),
                Tonemapping::None,
                Msaa::Off,
                RenderLayers::none(),
            ))
            .id();
        // de schaal van de UI verschilt per rol; het ontwerp blijft PANEEL_PX breed
        let tekst_wortel = commands
            .spawn((
                UiTargetCamera(tekst_camera),
                Node { width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() },
                Uischaal(SCHERPTE / schaal),
            ))
            .id();
        let tekst_materiaal = materialen.add(StandardMaterial {
            unlit: true,
            base_color: Color::NONE,
            base_color_texture: Some(tekstbeeld),
            alpha_mode: AlphaMode::Premultiplied,
            depth_bias: 20.0,
            ..default()
        });
        commands.spawn((
            ChildOf(paneel),
            Mesh3d(meshes.add(Rectangle::new(b, h))),
            MeshMaterial3d(tekst_materiaal.clone()),
            Transform::from_xyz(0.0, h / 2.0, 0.004),
            laag.clone(),
        ));
        commands.spawn(Arset {
            bron: van,
            camera,
            knoop,
            achter,
            paneel,
            land,
            glas,
            schaduw,
            provincies,
            tekst_camera,
            tekst_wortel,
            tekst_materiaal,
            zichtbaar: false,
            snede: None,
            getoond: None,
            plaat: 0.0,
            tijd: 0.0,
            weg: 0.0,
            gebouwd: None,
        });
    }
}

/// Hoeveel groter de tekst in het UI-beeld is dan in het ontwerp.
#[derive(Component, Clone, Copy)]
struct Uischaal(f32);

/// Zet de kop en de regels opnieuw neer.
#[expect(clippy::too_many_arguments, reason = "de tekst heeft de lettertypes, de logo's en de Stijl nodig")]
fn bouw_tekst(
    commands: &mut Commands,
    bestanden: &mut Bestanden,
    beelden: &Assets<Image>,
    wortel: Entity,
    s: f32,
    inhoud: &Paneeltekst,
    provincie: bool,
    stijl: &Stijl,
) {
    commands.entity(wortel).despawn_related::<Children>();
    let blok = commands
        .spawn((
            ChildOf(wortel),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(40.0 * s),
                top: Val::Px(26.0 * s),
                right: Val::Px(40.0 * s),
                flex_direction: FlexDirection::Column,
                ..default()
            },
        ))
        .id();
    let kop = tekst(commands, bestanden, blok, &stijl.lettertypes.cijfers, 84.0 * s, srgb(stijl.kleuren.tekst));
    commands.entity(kop).insert(Text::new(inhoud.kop.clone()));
    let regels = commands
        .spawn((
            ChildOf(wortel),
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(158.0 * s),
                left: if provincie { Val::Auto } else { Val::Px(40.0 * s) },
                right: if provincie { Val::Px(44.0 * s) } else { Val::Auto },
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(if provincie { 18.0 } else { 14.0 } * s),
                ..default()
            },
        ))
        .id();
    let maat = 112.0 * s;
    for r in &inhoud.regels {
        let rij = commands
            .spawn((ChildOf(regels), Node { align_items: AlignItems::Center, column_gap: Val::Px(24.0 * s), ..default() }))
            .id();
        let vak = commands
            .spawn((
                ChildOf(rij),
                Node {
                    width: Val::Px(maat),
                    height: Val::Px(maat),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    border_radius: BorderRadius::MAX,
                    ..default()
                },
            ))
            .id();
        let logo = r.partij.logo.as_deref().and_then(|l| {
            bestanden.vraag(l);
            bestanden.beeld(l)
        });
        if let Some(logo) = logo {
            beeld_deel(commands, vak, logo, beelden, maat, maat, false, 1.0, 1.0);
        } else {
            let kleur: Kleur = r.partij.kleur.parse().unwrap_or(gedeeld::sjabloon::GRIJS);
            commands.entity(vak).insert(BackgroundColor(srgb(kleur)));
            let lang = r.partij.kort.chars().count() as f32;
            let letter = (150.0 / lang.max(3.4)).min(40.0);
            let t = tekst(commands, bestanden, vak, &stijl.lettertypes.cijfers, letter * s, crate::blokken::leesbaar_op(kleur));
            commands.entity(t).insert(Text::new(r.partij.kort.clone()));
        }
        let getal = tekst(commands, bestanden, rij, &stijl.lettertypes.cijfers, 92.0 * s, srgb(stijl.kleuren.tekst));
        commands.entity(getal).insert(Text::new(r.getal.to_string()));
    }
}

/// Waar het land op het paneel staat: heel Nederland rechtsonder naast de tekst, een Provincie links.
/// Geeft de verschuiving (in km, op de Kaart) en de schaal in meter per km.
fn kadreer(ar: Arbeeld, b: f32, h: f32) -> (Vec3, f32, Vec2) {
    let (bbox, vak) = match ar {
        Arbeeld::Provincie { provincie } => (
            indeling().provincies.iter().find(|p| p.code == provincie).map_or(indeling().bbox, |p| p.bbox),
            // links, onder de kop: x, y van het midden, breedte en hoogte als deel van het paneel
            [-0.16, 0.41, 0.60, 0.74],
        ),
        _ => (indeling().bbox, [0.10, 0.44, 0.78, 0.84]),
    };
    let ([x0, z1], [x1, z0]) = (naar_kaart([bbox[0], bbox[1]]), naar_kaart([bbox[2], bbox[3]]));
    let schaal = (vak[2] * b / (x1 - x0)).min(vak[3] * h / (z1 - z0));
    (Vec3::new((x0 + x1) / 2.0, 0.0, (z0 + z1) / 2.0), schaal, Vec2::new(vak[0] * b, vak[1] * h))
}

#[expect(clippy::too_many_arguments, reason = "een Bevy-systeem krijgt elke Query en Resource als eigen parameter")]
fn werk_ar_bij(
    mut commands: Commands,
    klok: Res<Kaartklok>,
    standen: Res<Standen>,
    plekken: Res<Cameraplekken>,
    overvloei: Res<OvervloeiStand>,
    bron: Res<Studiobron>,
    mut bestanden: ResMut<Bestanden>,
    beelden: Res<Assets<Image>>,
    mut sets: Query<&mut Arset>,
    mut cameras: Query<(&mut Camera, &mut Projection, &mut Transform)>,
    mut knopen: Query<(&mut Visibility, &mut ImageNode)>,
    mut delen: Query<(&mut Transform, &mut Visibility), (Without<Camera>, Without<ImageNode>)>,
    schalen: Query<&Uischaal>,
    mut materialen: ResMut<Assets<StandardMaterial>>,
) {
    let Some(stand) = standen.huidig.as_ref().map(|s| &s.stand) else { return };
    let ps = stand.uitzendmodus == Uitzendmodus::ProvincialeStaten;
    let dt = klok.stap * f32::from(stand.stijl.snelheid.max(1)) / 100.0;
    for mut set in &mut sets {
        let set = &mut *set;
        let Some(punt) = plekken.voor(set.bron) else { continue };
        let zichtbaar = ps && punt.wereld == Wereld::Studio;
        let net_in_beeld = zichtbaar && !set.zichtbaar;
        set.zichtbaar = zichtbaar;
        let dekking = if ps && set.bron == Bron::Ether {
            overvloei.dekking(Wereld::Studio, zichtbaar)
        } else {
            f32::from(u8::from(zichtbaar))
        };
        if let Ok((mut z, mut beeld)) = knopen.get_mut(set.knoop) {
            z.set_if_neq(if dekking > 0.0 { Visibility::Inherited } else { Visibility::Hidden });
            if beeld.color.alpha() != dekking {
                beeld.color = Color::WHITE.with_alpha(dekking);
            }
        }
        for camera in [set.camera, set.tekst_camera] {
            if let Ok((mut c, ..)) = cameras.get_mut(camera)
                && c.is_active != (dekking > 0.0)
            {
                c.is_active = dekking > 0.0;
            }
        }
        if dekking == 0.0 {
            (set.getoond, set.plaat) = (None, 0.0);
            continue;
        }
        let plek = bron.plek();
        if zichtbaar {
            let (index, kanteling, eigen) = bron.bij(&punt.stand).map_or((None, 0.0, None), |(i, s)| (Some(i), s.kanteling, s.plek));
            if let Ok((_, mut p, mut t)) = cameras.get_mut(set.camera) {
                let r = draaiing(&punt.stand, kanteling);
                t.set_if_neq(Transform::from_translation(punt.stand.positie.into()).with_rotation(r));
                if let Projection::Perspective(q) = &mut *p
                    && q.fov != punt.stand.beeldhoek
                {
                    q.fov = punt.stand.beeldhoek;
                }
            }
            let plaat = index.and_then(|i| bron.platen[i].clone());
            if let Ok((_, mut z)) = delen.get_mut(set.achter) {
                z.set_if_neq(if plaat.is_some() { Visibility::Inherited } else { Visibility::Hidden });
            }
            if let Some(plaat) = plaat {
                commands.entity(set.achter).insert(MeshMaterial3d(plaat));
            }
            // na een knip kijkt het paneel naar de nieuwe camera; daarna blijft het staan
            if (set.snede != Some(punt.snede) || net_in_beeld)
                && let Ok((mut t, _)) = delen.get_mut(set.paneel)
            {
                t.translation = eigen.unwrap_or(plek.positie).into();
                let naar = Vec3::from(punt.stand.positie) - t.translation;
                let hoek = naar.x.atan2(naar.z);
                t.rotation = Quat::from_rotation_y(hoek - WEGDRAAIEN.copysign(hoek));
                set.snede = Some(punt.snede);
            }
        }

        let doel = stand.ar_in_beeld(set.bron == Bron::Klaar).filter(|_| zichtbaar);
        if set.bron == Bron::Klaar {
            // het Voorbeeld toont meteen hoe het na Take staat
            if doel != set.getoond {
                set.getoond = doel;
                set.gebouwd = None;
            }
            (set.plaat, set.tijd, set.weg) = (f32::from(u8::from(doel.is_some())), 10.0, 0.0);
        } else {
            let richting = if doel.is_some() { 1.0 } else { -1.3 };
            set.plaat = (set.plaat + richting * dt / PLAAT_DUUR).clamp(0.0, 1.0);
            if doel != set.getoond && doel.is_some() {
                // eerst gaat de oude inhoud weg
                set.weg += dt / WISSEL_DUUR;
                if set.getoond.is_none() || set.weg >= 1.0 {
                    (set.getoond, set.tijd, set.weg) = (doel, if set.plaat > 0.9 { LAND_START } else { 0.0 }, 0.0);
                    set.gebouwd = None;
                }
            } else {
                set.weg = 0.0;
                set.tijd += dt;
            }
            if set.plaat == 0.0 && doel.is_none() {
                set.getoond = None;
            }
        }
        let Some(ar) = set.getoond else {
            if let Ok((_, mut z)) = delen.get_mut(set.paneel) {
                z.set_if_neq(Visibility::Hidden);
            }
            continue;
        };
        let (b, h) = (plek.breedte, plek.breedte * VERHOUDING);
        let omhoog = uitloop(set.plaat);
        let inhoud = 1.0 - vloei(set.weg);
        if let Ok((mut t, mut z)) = delen.get_mut(set.paneel) {
            z.set_if_neq(Visibility::Inherited);
            t.scale = Vec3::new(1.0, omhoog.max(0.001), 1.0);
        }
        let mut dek = |mat: &Handle<StandardMaterial>, kleur: Color| {
            if materialen.get(mat).is_some_and(|m| m.base_color != kleur)
                && let Some(mut m) = materialen.get_mut(mat)
            {
                m.base_color = kleur;
            }
        };
        let zicht = (set.plaat * 3.0).min(1.0);
        for (i, (mat, vol)) in set.glas.iter().enumerate() {
            let kleur = if i == 0 { srgb(stand.stijl.kleuren.vlak) } else { Color::srgb_u8(214, 226, 255) };
            dek(mat, kleur.with_alpha(vol * zicht));
        }
        dek(&set.schaduw, Color::BLACK.with_alpha(0.55 * omhoog));

        // het land
        let (midden, schaal, waar) = kadreer(ar, b, h);
        if let Ok((mut t, _)) = delen.get_mut(set.land) {
            // op de Kaart ligt het land plat met het zuiden naar je toe; hier staat het rechtop
            let r = Quat::from_rotation_x(FRAC_PI_2);
            let s = Vec3::new(schaal, schaal * LAND_DIKTE, schaal);
            t.set_if_neq(Transform { translation: waar.extend(0.004) - r * (midden * s), rotation: r, scale: s });
        }
        let kleuren = Kaartbeeld::default().kleuren(&stand.cijfers, &stand.stijl.kaart).provincies;
        for p in &set.provincies {
            let te_zien = match ar {
                Arbeeld::Provincie { provincie } => provincie == p.provincie,
                _ => true,
            };
            let rang = if ar == Arbeeld::Nederland { p.rang } else { 0.0 };
            let op = uitloop((set.tijd - LAND_START - rang * 0.035) / 0.45) * inhoud;
            if let Ok((mut t, mut z)) = delen.get_mut(p.groep) {
                z.set_if_neq(if te_zien && op > 0.0 { Visibility::Inherited } else { Visibility::Hidden });
                // elk blok groeit uit de plaat naar voren
                t.set_if_neq(Transform::from_xyz(0.0, (op - 1.0) * DIKTE * 0.4, 0.0).with_scale(Vec3::new(1.0, op.max(0.01), 1.0)));
            }
            if !te_zien {
                continue;
            }
            let leeg = eindkleur(None, false, &stand.stijl.kaart);
            let vol = eindkleur(kleuren.get(&p.provincie).copied(), false, &stand.stijl.kaart);
            let kleur = leeg.mix(&vol, vloei((set.tijd - KLEUR_START - rang * 0.05) / 0.4));
            dek(&p.boven, kleur.into());
            dek(&p.rand, randkleur(kleur, &stand.stijl.kaart).into());
            dek(&p.zij, kleur.into());
            let groef = if ar == Arbeeld::Nederland { 0.0 } else { 0.5 * op };
            dek(&p.groeven, (kleur * 0.3).with_alpha(groef).into());
        }

        // de tekst, opnieuw als de cijfers, de Stijl of de binnengekomen logo's veranderen
        if set.gebouwd.is_none() || standen.is_changed() || bestanden.is_changed() {
            let inhoud = stand.paneeltekst(ar);
            let logos = inhoud.regels.iter().filter(|r| r.partij.logo.as_deref().is_some_and(|l| bestanden.beeld(l).is_some())).count();
            let nieuw = (inhoud, stand.stijl.clone(), logos);
            if set.gebouwd.as_ref() != Some(&nieuw) {
                let s = schalen.get(set.tekst_wortel).map_or(SCHERPTE, |s| s.0);
                bouw_tekst(&mut commands, &mut bestanden, &beelden, set.tekst_wortel, s, &nieuw.0, ar != Arbeeld::Nederland, &nieuw.1);
                set.gebouwd = Some(nieuw);
            }
        }
        let f = vloei((set.tijd - TEKST_START) / 0.35) * inhoud * zicht;
        dek(&set.tekst_materiaal, LinearRgba::new(f, f, f, f).into());
    }
}

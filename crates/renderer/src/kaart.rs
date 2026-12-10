//! De Kaart: de tweede 3D-wereld naast de Zaal in Uitzendmodus Provinciale Staten (ADR 0005),
//! getekend als variant B van het kaartprototype (#40).
//!
//! Zodra de Stand in Provinciale Staten staat, bouwt de Renderer de Kaart uit het ingebouwde
//! RD-kaartbestand ([`gedeeld::kaart::KAARTBESTAND`]): per gemeente een bovenvlak uit de
//! driehoeken van het bestand en zijwanden langs de ringen, per Provincie de grenzen als lijnen.
//! Elk beeld (de Ether, en in de rol Voorbeeld ook het Voorbeeld) krijgt een eigen Kaartset: een
//! kopie van de Kaart op een eigen [`RenderLayers`]-laag, met een eigen camera die in een beeld
//! tekent. Dat beeld ligt onder de Graphics over de Zaal en is alleen zichtbaar als de camera van
//! dat beeld op de Kaart staat ([`Cameraplekken`]). Zo wisselt een beeld tussen Zaal en Kaart
//! zonder te laden: beide werelden staan klaar en de camera van de Kaart tekent altijd mee.
//!
//! De Kaart is onverlicht en zonder toonweergave, zodat de partijkleuren precies zo in beeld
//! komen als de Stijl en de partijlijst ze geven.
//!
//! Bij het Kaartbeeld horen de legenda (een balk bovenin die uitwijkt voor de zichtbare Blokken
//! van een Graphic, [`gedeeld::kaartbeeld::legendaplek`], en bij een opgetilde Provincie naar een
//! hoek onderin, [`gedeeld::kaartbeeld::legendaplek_bij_provincie`]) en de labels met naam en waarde van elke
//! Provincie. Beide zijn UI onder het beeld van de Kaartset, in de letters en kleuren van de Stijl.

use std::collections::BTreeMap;
use std::sync::Arc;

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::RenderLayers;
use bevy::camera::{ClearColorConfig, RenderTarget};
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::gizmos::GizmoAsset;
use bevy::gizmos::config::{GizmoLineConfig, GizmoLineJoint};
use bevy::gizmos::retained::Gizmo;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use gedeeld::kaart::{self, DIKTE, LIFT, Wereld};
use gedeeld::camera::Camerastand;
use gedeeld::kaartbeeld::{self, Kaartkleuren, Legenda};
use gedeeld::onderdeel::Onderdeel;
use gedeeld::sjabloon::{Kaartstijl, Plek, Stijl};
use gedeeld::{Kleur, Rol, Stand, Uitzendmodus};
use serde::Deserialize;

use crate::Rolinfo;
use crate::beeld::OvervloeiStand;
use crate::bestanden::Bestanden;
use crate::blokken::Letter;
use crate::camera::Cameraplekken;
use crate::graphic::Bron;
use crate::volging::Standen;

/// De lagen van de Kaartsets: een voor de Ether en een voor het Voorbeeld.
const LAAG_ETHER: usize = 10;
const LAAG_KLAAR: usize = 11;
const LAAG_VIDEOWAND: usize = 12;
/// Variant B: de andere Provincies 80% naar de zee en grijs, de grenzen van de gekozen Provincie
/// dikker.
const DIMMEN: f32 = 0.8;
const GRIJS: f32 = 0.65;
/// Een gebied zonder cijfers schuift een kwart naar de zee.
const ZONDER_CIJFERS: f32 = 0.25;
/// De zijwanden zijn half zo licht als het bovenvlak.
const WAND: f32 = 0.5;
/// Grenslijnen in pixels bij 1080 beeldlijnen, en hun dekking.
const GRENS: f32 = 2.4;
const GRENS_GEKOZEN: f32 = 3.2;
const GRENS_DEKKING: f32 = 0.92;
const GRENS_GEDIMD: f32 = 0.25;
/// Hoe vlot kleuren en lift naar hun doel gaan (per seconde bij snelheid 100, zoals het
/// prototype); de snelheid van de Stijl maakt ze sneller of trager (`docs/vormgeving.md`).
const KLEUR_TEMPO: f32 = 5.0;
const LIFT_TEMPO: f32 = 3.5;
/// De grenzen liggen net boven het bovenvlak.
const GRENS_HOOGTE: f32 = DIKTE + 0.08;
/// Letters van legenda en labels, in pixels bij 1080 beeldlijnen.
const LEGENDA_TITEL: f32 = 24.0;
const LEGENDA_TEKST: f32 = 21.0;
const LEGENDA_VAK: f32 = 22.0;
/// De letters van een label; nooit kleiner dan [`Stijl::kleinste_letter`] ([`labelletters`]).
const LABEL_NAAM: f32 = 24.0;
const LABEL_WAARDE: f32 = 22.0;
/// Hoe dicht de achtergrond van de legenda is.
const LEGENDA_DEKKING: f32 = 0.86;
/// Een label staat op een plaatje in Vlak, zodat Accent ook leesbaar is op een lichte Provincie
/// (Binnen, of een lichte partijkleur): zo dicht, met deze ruimte rond de tekst, zonder ronding. De
/// Renderer mengt lineair: bij 0,82 bleef op Binnen een middengrijs plaatje over waarop Accent
/// net onder 4:1 kwam; bij 0,92 is dat ruim 6:1 (en Hoofd bijna 10:1).
pub(crate) const LABEL_DEKKING: f32 = 0.92;
const LABEL_RUIMTE: (f32, f32) = (12.0, 4.0);

pub struct KaartPlugin;

impl Plugin for KaartPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Kaartvormen>()
            .init_resource::<crate::zaal::Profiel>()
            .init_resource::<Cameraplekken>()
            .init_resource::<OvervloeiStand>()
            .add_systems(Update, bouw_kaart)
            .add_systems(
                PostUpdate,
                (werk_kaart_bij, werk_legenda_en_labels_bij, vervaag_legenda_en_labels)
                    .chain()
                    .after(crate::camera::ZetCamera)
                    .before(TransformSystems::Propagate)
                    .before(bevy::ui::UiSystems::Prepare),
            );
    }
}

// ======================= het kaartbestand =======================

#[derive(Deserialize)]
struct Bestand {
    gemeenten: Vec<Gebied>,
    provincies: Vec<Gebied>,
}

#[derive(Deserialize)]
struct Gebied {
    code: String,
    #[serde(default)]
    provincie: Option<Onderdeel>,
    polygonen: Vec<Vlak>,
}

#[derive(Deserialize)]
struct Vlak {
    ringen: Vec<Vec<[f64; 2]>>,
    #[serde(default)]
    driehoeken: Vec<u32>,
}

/// De vormen van één gemeente, in de assen van de Kaart (km).
pub struct Gemeentevorm {
    pub code: String,
    pub provincie: Onderdeel,
    /// Het bovenvlak op hoogte [`DIKTE`]: punten en driehoeken (tegen de klok in van boven).
    pub boven: (Vec<[f32; 3]>, Vec<u32>),
    /// De zijwanden van 0 tot [`DIKTE`]: vier punten per randstuk.
    pub wand: (Vec<[f32; 3]>, Vec<[f32; 3]>, Vec<u32>),
}

/// De hele Kaart als vormen, zonder Bevy.
pub struct Kaartgeometrie {
    pub gemeenten: Vec<Gemeentevorm>,
    /// Per Provincie de ringen van haar grens op hoogte 0.
    pub grenzen: Vec<(Onderdeel, Vec<Vec<Vec3>>)>,
}

impl Kaartgeometrie {
    pub fn uit_json(json: &str) -> serde_json::Result<Self> {
        let b: Bestand = serde_json::from_str(json)?;
        let gemeenten = b
            .gemeenten
            .iter()
            .map(|g| Gemeentevorm {
                code: g.code.clone(),
                provincie: g.provincie.unwrap_or_default(),
                boven: bovenvlak(&g.polygonen),
                wand: wanden(&g.polygonen),
            })
            .collect();
        let grenzen = b
            .provincies
            .iter()
            .filter_map(|p| {
                let code = serde_json::from_value(serde_json::Value::String(p.code.clone())).ok()?;
                let ringen = p
                    .polygonen
                    .iter()
                    .flat_map(|v| &v.ringen)
                    .map(|r| {
                        r.iter()
                            .chain(r.first())
                            .map(|&rd| {
                                let [x, z] = kaart::naar_kaart(rd);
                                Vec3::new(x, 0.0, z)
                            })
                            .collect()
                    })
                    .collect();
                Some((code, ringen))
            })
            .collect();
        Ok(Kaartgeometrie { gemeenten, grenzen })
    }
}

fn bovenvlak(vlakken: &[Vlak]) -> (Vec<[f32; 3]>, Vec<u32>) {
    let (mut punten, mut driehoeken) = (Vec::new(), Vec::new());
    for v in vlakken {
        let begin = punten.len() as u32;
        punten.extend(v.ringen.iter().flatten().map(|&rd| {
            let [x, z] = kaart::naar_kaart(rd);
            [x, DIKTE, z]
        }));
        driehoeken.extend(v.driehoeken.iter().map(|i| begin + i));
    }
    (punten, driehoeken)
}

fn wanden(vlakken: &[Vlak]) -> (Vec<[f32; 3]>, Vec<[f32; 3]>, Vec<u32>) {
    let (mut punten, mut normalen, mut driehoeken) = (Vec::new(), Vec::new(), Vec::new());
    for ring in vlakken.iter().flat_map(|v| &v.ringen) {
        for (i, &a) in ring.iter().enumerate() {
            let b = ring[(i + 1) % ring.len()];
            let ([ax, az], [bx, bz]) = (kaart::naar_kaart(a), kaart::naar_kaart(b));
            let n = Vec3::new(bz - az, 0.0, ax - bx).normalize_or_zero();
            let begin = punten.len() as u32;
            punten.extend([[ax, 0.0, az], [bx, 0.0, bz], [bx, DIKTE, bz], [ax, DIKTE, az]]);
            normalen.extend([n.to_array(); 4]);
            driehoeken.extend([0, 1, 2, 0, 2, 3].map(|k| begin + k));
        }
    }
    (punten, normalen, driehoeken)
}

fn mesh(punten: Vec<[f32; 3]>, normalen: Vec<[f32; 3]>, driehoeken: Vec<u32>) -> Mesh {
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, punten)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normalen)
        .with_inserted_indices(Indices::U32(driehoeken))
}

// ======================= kleuren (variant B) =======================

fn lineair(k: Kleur) -> LinearRgba {
    Color::srgb_u8(k.r, k.g, k.b).into()
}

fn meng(a: LinearRgba, b: LinearRgba, t: f32) -> LinearRgba {
    LinearRgba::rgb(
        a.red + (b.red - a.red) * t,
        a.green + (b.green - a.green) * t,
        a.blue + (b.blue - a.blue) * t,
    )
}

/// De kleur van een bovenvlak: de kleur uit het Kaartbeeld, of neutraal en een kwart naar de zee
/// zonder cijfers. Gedimd: grijzer en 80% naar de zee (prototype, `eindKleur`).
pub fn eindkleur(kleur: Option<Kleur>, gedimd: bool, stijl: &Kaartstijl) -> LinearRgba {
    let zee = lineair(stijl.zee);
    let mut c = match kleur {
        Some(k) => lineair(k),
        None => meng(lineair(stijl.neutraal), zee, ZONDER_CIJFERS),
    };
    if gedimd {
        let grijs = (c.red + c.green + c.blue) / 3.0;
        c = meng(meng(c, LinearRgba::rgb(grijs, grijs, grijs), GRIJS), zee, DIMMEN);
    }
    c
}

/// De doelkleur van elke gemeente: de kleur van haar Provincie, of bij de opgetilde Provincie
/// haar eigen gemeentekleur als die Provincie gemeentecijfers heeft.
pub fn doelkleuren(
    gemeenten: &[(String, Onderdeel)],
    kleuren: &Kaartkleuren,
    focus: Option<Onderdeel>,
    stijl: &Kaartstijl,
) -> Vec<LinearRgba> {
    let per_gemeente = |p: Onderdeel| {
        focus == Some(p) && gemeenten.iter().any(|(c, q)| *q == p && kleuren.gemeenten.contains_key(c))
    };
    let mut gemeentelijk = BTreeMap::new();
    gemeenten
        .iter()
        .map(|(code, p)| {
            let gedimd = focus.is_some_and(|f| f != *p);
            let eigen = *gemeentelijk.entry(*p).or_insert_with(|| per_gemeente(*p));
            let kleur = if eigen { kleuren.gemeenten.get(code).copied() } else { kleuren.provincies.get(p).copied() };
            eindkleur(kleur, gedimd, stijl)
        })
        .collect()
}

// ======================= Bevy =======================

/// De gedeelde meshes van de Kaart, gebouwd bij de eerste Stand in Provinciale Staten.
#[derive(Resource, Default)]
struct Kaartvormen(Option<Arc<Vormen>>);

struct Vormen {
    gemeenten: Vec<(String, Onderdeel)>,
    boven: Vec<Handle<Mesh>>,
    wand: Vec<Handle<Mesh>>,
    grenzen: Vec<(Onderdeel, Vec<Vec<Vec3>>)>,
}

/// Een camera met een Bron (de hoofdcamera of de camera van de Ether in de rol Voorbeeld) die
/// al een Kaartset heeft.
#[derive(Component)]
struct HeeftKaart;

/// Eén kopie van de Kaart voor één beeld.
#[derive(Component)]
pub struct Kaartset {
    pub bron: Bron,
    camera: Entity,
    knoop: Entity,
    provincies: Vec<(Onderdeel, Entity, Entity)>,
    boven: Vec<Handle<StandardMaterial>>,
    wand: Vec<Handle<StandardMaterial>>,
    grens_vol: Vec<Handle<GizmoAsset>>,
    grens_gedimd: Vec<Handle<GizmoAsset>>,
    /// Hoeveel pixels een pixel van 1080p is.
    schaal: f32,
    huidig: Vec<LinearRgba>,
    doel: Vec<LinearRgba>,
    lift: Vec<f32>,
    focus: Option<Onderdeel>,
    grens: Option<Kleur>,
    /// Of de Kaart in dit beeld te zien was: bij een wissel naar de Kaart staat hij meteen goed.
    pub zichtbaar: bool,
    /// Hoe dekkend het beeld van de Kaart over de Zaal ligt (0 tot 1): tussen 0 en 1 alleen
    /// tijdens een overvloeier tussen Zaal en Kaart.
    pub dekking: f32,
    /// De rij bovenin met de balk van de legenda, en wat die nu toont.
    legenda_rij: Entity,
    pub(crate) legenda_balk: Entity,
    pub legenda: Option<(Legenda, Plek)>,
    /// Waar de camera van dit beeld het laatst op de Kaart stond: daar blijven de labels staan
    /// terwijl ze bij een overvloeier naar de Zaal wegvloeien.
    laatste_kaartstand: Option<Camerastand>,
    /// Wat het Kaartbeeld vraagt: de legenda, en of de labels aan staan met hun waarden.
    gewenste_legenda: Option<Legenda>,
    labels_aan: bool,
    waarden: BTreeMap<Onderdeel, String>,
    /// De Stijl waarmee legenda en labels gebouwd zijn.
    stijl: Option<Stijl>,
    pub labels: Vec<Label>,
}

impl Kaartset {
    /// De camera die de Kaart van dit beeld tekent.
    pub fn camera(&self) -> Entity {
        self.camera
    }
}

/// Het label van een Provincie: naam en waarde, boven haar labelpunt.
pub struct Label {
    pub provincie: Onderdeel,
    knoop: Entity,
    /// Het plaatje in Vlak achter naam en waarde.
    plaatje: Entity,
    pub(crate) naam: Entity,
    waarde: Entity,
    /// Het labelpunt op de Kaart (`[x, z]`).
    punt: [f32; 2],
    /// De waarde die nu in beeld staat, en of het label te zien is.
    pub tekst: Option<String>,
    pub zichtbaar: bool,
    /// Waar het midden van het label staat, in pixels van 1920 × 1080: op het labelpunt, of
    /// ernaast als het anders een ander label raakt ([`kaartbeeld::schik_labels`]).
    pub plek: Option<[f32; 2]>,
    /// Hoe groot het plaatje is, in pixels van 1920 × 1080 (na de eerste layout).
    pub maat: [f32; 2],
}

fn standaard_materiaal(materialen: &mut Assets<StandardMaterial>) -> Handle<StandardMaterial> {
    materialen.add(StandardMaterial {
        unlit: true,
        cull_mode: None,
        base_color: Color::BLACK,
        ..default()
    })
}

fn grensbeeld(ringen: &[Vec<Vec3>], kleur: Kleur, dekking: f32) -> GizmoAsset {
    let mut g = GizmoAsset::default();
    let kleur = Color::srgba_u8(kleur.r, kleur.g, kleur.b, (dekking * 255.0) as u8);
    for r in ringen {
        g.linestrip(r.iter().copied(), kleur);
    }
    g
}

#[expect(clippy::too_many_arguments, reason = "een Bevy-systeem krijgt elke Query en Resource als eigen parameter")]
fn bouw_kaart(
    mut commands: Commands,
    standen: Res<Standen>,
    rolinfo: Res<Rolinfo>,
    mut vormen: ResMut<Kaartvormen>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materialen: ResMut<Assets<StandardMaterial>>,
    mut beelden: ResMut<Assets<Image>>,
    mut gizmos: ResMut<Assets<GizmoAsset>>,
    mut bestanden: ResMut<Bestanden>,
    cameras: Query<(Entity, &Bron), (With<Camera3d>, Without<HeeftKaart>)>,
) {
    let Some(stand) = standen.huidig.as_ref().map(|s| &s.stand) else { return };
    if stand.uitzendmodus != Uitzendmodus::ProvincialeStaten || cameras.is_empty() {
        return;
    }
    let v = vormen.0.get_or_insert_with(|| {
        let begin = std::time::Instant::now();
        let geo = Kaartgeometrie::uit_json(kaart::KAARTBESTAND).expect("ingebouwd kaartbestand");
        let mut gemeenten = Vec::new();
        let (mut boven, mut wand) = (Vec::new(), Vec::new());
        for g in geo.gemeenten {
            gemeenten.push((g.code, g.provincie));
            let (p, d) = g.boven;
            let n = vec![[0.0, 1.0, 0.0]; p.len()];
            boven.push(meshes.add(mesh(p, n, d)));
            let (p, n, d) = g.wand;
            wand.push(meshes.add(mesh(p, n, d)));
        }
        info!("Kaart gebouwd in {} ms", begin.elapsed().as_millis());
        Arc::new(Vormen { gemeenten, boven, wand, grenzen: geo.grenzen })
    });
    let v = v.clone();
    let (breedte, hoogte) =
        if rolinfo.rol == Rol::Voorbeeld { crate::voorbeeld::KLEIN } else { (crate::BREEDTE, crate::HOOGTE) };
    for (bron_camera, &bron) in &cameras {
        commands.entity(bron_camera).insert(HeeftKaart);
        let laag = RenderLayers::layer(match bron {
            Bron::Ether => LAAG_ETHER,
            Bron::Klaar => LAAG_KLAAR,
            Bron::Videowand => LAAG_VIDEOWAND,
        });
        let mut beeld = Image::new_target_texture(breedte, hoogte, TextureFormat::Rgba8UnormSrgb, None);
        beeld.asset_usage = RenderAssetUsages::RENDER_WORLD;
        let beeld = beelden.add(beeld);
        let zee = lineair(stand.stijl.kaart.zee);
        let camera = commands
            .spawn((
                Camera3d::default(),
                Camera {
                    order: match bron {
                        Bron::Videowand => -3,
                        Bron::Ether => -2,
                        Bron::Klaar => -1,
                    },
                    clear_color: ClearColorConfig::Custom(zee.into()),
                    ..default()
                },
                RenderTarget::from(beeld.clone()),
                Tonemapping::None,
                Msaa::Sample4,
                laag.clone(),
                Transform::default(),
                projectie(kaart::BEELDHOEK_GRADEN.to_radians()),
            ))
            .id();
        let knoop = commands
            .spawn((
                UiTargetCamera(bron_camera),
                GlobalZIndex(-1),
                Node {
                    position_type: PositionType::Absolute,
                    width: Val::Percent(100.0),
                    height: Val::Percent(100.0),
                    ..default()
                },
                ImageNode::new(beeld.clone()),
                Visibility::Hidden,
            ))
            .id();
        let schaal = hoogte as f32 / crate::HOOGTE as f32;
        let mut provincies = Vec::new();
        let (mut grens_vol, mut grens_gedimd) = (Vec::new(), Vec::new());
        for p in Onderdeel::PROVINCIES {
            let groep = commands.spawn((Transform::default(), Visibility::default(), laag.clone())).id();
            let ringen = v.grenzen.iter().find(|(c, _)| *c == p).map(|(_, r)| r.as_slice()).unwrap_or_default();
            let vol = gizmos.add(grensbeeld(ringen, stand.stijl.kaart.grens, GRENS_DEKKING));
            let gedimd = gizmos.add(grensbeeld(ringen, stand.stijl.kaart.grens, GRENS_GEDIMD));
            let grens = commands
                .spawn((
                    ChildOf(groep),
                    Gizmo {
                        handle: vol.clone(),
                        line_config: GizmoLineConfig {
                            width: GRENS * schaal,
                            joints: GizmoLineJoint::Round(4),
                            ..default()
                        },
                        depth_bias: -0.002,
                    },
                    Transform::from_xyz(0.0, GRENS_HOOGTE, 0.0),
                    laag.clone(),
                ))
                .id();
            provincies.push((p, groep, grens));
            grens_vol.push(vol);
            grens_gedimd.push(gedimd);
        }
        let (legenda_rij, legenda_balk) = maak_legenda(&mut commands, knoop);
        let labels = Onderdeel::PROVINCIES
            .into_iter()
            .map(|p| maak_label(&mut commands, &mut bestanden, knoop, p, &stand.stijl))
            .collect();
        let (mut boven, mut wand) = (Vec::new(), Vec::new());
        for (i, (_, p)) in v.gemeenten.iter().enumerate() {
            let groep = provincies.iter().find(|(q, ..)| q == p).map(|(_, g, _)| *g);
            let b = standaard_materiaal(&mut materialen);
            let w = standaard_materiaal(&mut materialen);
            for (m, mat) in [(&v.boven[i], &b), (&v.wand[i], &w)] {
                let mut e = commands.spawn((Mesh3d(m.clone()), MeshMaterial3d(mat.clone()), Transform::default(), laag.clone()));
                if let Some(g) = groep {
                    e.insert(ChildOf(g));
                }
            }
            boven.push(b);
            wand.push(w);
        }
        commands.spawn(Kaartset {
            bron,
            camera,
            knoop,
            provincies,
            boven,
            wand,
            grens_vol,
            grens_gedimd,
            schaal,
            huidig: vec![LinearRgba::BLACK; v.gemeenten.len()],
            doel: vec![LinearRgba::BLACK; v.gemeenten.len()],
            lift: vec![0.0; 12],
            focus: None,
            grens: Some(stand.stijl.kaart.grens),
            zichtbaar: false,
            dekking: 0.0,
            legenda_rij,
            legenda_balk,
            legenda: None,
            laatste_kaartstand: None,
            gewenste_legenda: None,
            labels_aan: false,
            waarden: BTreeMap::new(),
            stijl: None,
            labels,
        });
    }
}

// ======================= legenda en labels =======================

pub(crate) fn srgb(k: Kleur) -> Color {
    Color::srgb_u8(k.r, k.g, k.b)
}

/// De rij bovenin (over de hele breedte, de balk in het midden) met de balk van de legenda.
fn maak_legenda(commands: &mut Commands, knoop: Entity) -> (Entity, Entity) {
    let rij = commands
        .spawn((
            ChildOf(knoop),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                width: Val::Percent(100.0),
                top: Val::Px(kaartbeeld::LEGENDA_BOVEN as f32),
                justify_content: JustifyContent::Center,
                ..default()
            },
            Visibility::Hidden,
        ))
        .id();
    let balk = commands
        .spawn((
            ChildOf(rij),
            Node {
                height: Val::Px(kaartbeeld::LEGENDA_HOOGTE as f32),
                padding: UiRect::horizontal(Val::Px(24.0)),
                align_items: AlignItems::Center,
                column_gap: Val::Px(14.0),
                ..default()
            },
            BackgroundColor(Color::NONE),
            Kaartdeel(Color::NONE),
        ))
        .id();
    (rij, balk)
}

pub(crate) fn tekst(
    commands: &mut Commands,
    bestanden: &mut Bestanden,
    ouder: Entity,
    letter: &str,
    grootte: f32,
    kleur: Color,
) -> Entity {
    bestanden.vraag(letter);
    let font = bestanden.letter(letter).unwrap_or_else(|| bestanden.reserve());
    commands
        .spawn((
            ChildOf(ouder),
            Text::new(""),
            TextFont::from_font_size(grootte).with_font(font),
            TextColor(kleur),
            TextLayout::no_wrap(),
            Letter(letter.to_string()),
            Kaartdeel(kleur),
        ))
        .id()
}

/// Het label van een Provincie: een knoop zonder breedte op het labelpunt, met de naam en de
/// waarde gecentreerd eromheen.
fn maak_label(commands: &mut Commands, bestanden: &mut Bestanden, knoop: Entity, p: Onderdeel, stijl: &Stijl) -> Label {
    let kader = kaart::indeling().provincies.iter().find(|k| k.code == p);
    let punt = kader.map_or([0.0, 0.0], |k| kaart::naar_kaart(k.labelpunt));
    let label = commands
        .spawn((
            ChildOf(knoop),
            Node {
                position_type: PositionType::Absolute,
                width: Val::Px(0.0),
                height: Val::Px(0.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            Visibility::Hidden,
        ))
        .id();
    let plaatje = commands
        .spawn((
            ChildOf(label),
            Node {
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                flex_shrink: 0.0,
                padding: UiRect::axes(Val::Px(LABEL_RUIMTE.0), Val::Px(LABEL_RUIMTE.1)),
                ..default()
            },
            BackgroundColor(labelvlak(stijl)),
            Kaartdeel(labelvlak(stijl)),
        ))
        .id();
    let [naam_letter, waarde_letter] = labelletters(stijl);
    let naam = tekst(commands, bestanden, plaatje, &stijl.lettertypes.kop, naam_letter, srgb(stijl.kleuren.hoofd));
    let waarde = tekst(commands, bestanden, plaatje, &stijl.lettertypes.cijfers, waarde_letter, srgb(stijl.kleuren.accent));
    if let Some(k) = kader {
        commands.entity(naam).insert(Text::new(k.naam.clone()));
    }
    Label { provincie: p, knoop: label, plaatje, naam, waarde, punt, tekst: None, zichtbaar: false, plek: None, maat: [0.0; 2] }
}

/// De grootte van naam en waarde in een label: de vaste maat, of de kleinste letter van de Stijl
/// als die groter is.
fn labelletters(stijl: &Stijl) -> [f32; 2] {
    let kleinste = f32::from(stijl.kleinste_letter);
    [LABEL_NAAM.max(kleinste), LABEL_WAARDE.max(kleinste)]
}

/// De kleur van het plaatje achter een label: Vlak uit de Stijl.
pub(crate) fn labelvlak(stijl: &Stijl) -> Color {
    srgb(stijl.kleuren.vlak).with_alpha(LABEL_DEKKING)
}

/// Vult de balk van de legenda opnieuw.
fn vul_legenda(
    commands: &mut Commands,
    bestanden: &mut Bestanden,
    balk: Entity,
    legenda: &Legenda,
    stijl: &Stijl,
) {
    commands.entity(balk).despawn_related::<Children>();
    let achter = srgb(stijl.kleuren.vlak).with_alpha(LEGENDA_DEKKING);
    commands.entity(balk).insert((BackgroundColor(achter), Kaartdeel(achter)));
    let titel = tekst(commands, bestanden, balk, &stijl.lettertypes.kop, LEGENDA_TITEL, srgb(stijl.kleuren.hoofd));
    commands.entity(titel).insert((Text::new(legenda.titel.clone()), Node { margin: UiRect::right(Val::Px(10.0)), ..default() }));
    let neutraal = Color::from(eindkleur(None, false, &stijl.kaart));
    for vak in &legenda.vakken {
        let groep = commands
            .spawn((ChildOf(balk), Node { align_items: AlignItems::Center, column_gap: Val::Px(8.0), ..default() }))
            .id();
        commands.spawn((
            ChildOf(groep),
            Node {
                width: Val::Px(LEGENDA_VAK),
                height: Val::Px(LEGENDA_VAK),
                ..default()
            },
            BackgroundColor(vak.kleur.map_or(neutraal, srgb)),
            Kaartdeel(vak.kleur.map_or(neutraal, srgb)),
        ));
        if !vak.tekst.is_empty() {
            let t = tekst(commands, bestanden, groep, &stijl.lettertypes.tekst, LEGENDA_TEKST, srgb(stijl.kleuren.tekst));
            commands.entity(t).insert(Text::new(vak.tekst.clone()));
        }
    }
}

/// Waar een punt van de Kaart in beeld komt, in pixels van 1920 × 1080.
fn in_beeld(stand: &Camerastand, [x, z]: [f32; 2], y: f32) -> Option<[f32; 2]> {
    let [nx, ny] = stand.in_beeld([x, y, z])?;
    let plek = [(nx + 1.0) / 2.0 * crate::BREEDTE as f32, (1.0 - ny) / 2.0 * crate::HOOGTE as f32];
    (nx.abs() < 1.1 && ny.abs() < 1.1).then_some(plek)
}

fn projectie(beeldhoek: f32) -> Projection {
    Projection::Perspective(PerspectiveProjection { fov: beeldhoek, near: 5.0, far: 8000.0, ..default() })
}

/// Het Kaartbeeld dat een beeld toont: in de Ether dat van de Ether, in het Voorbeeld wat na Toon
/// in de Ether zou staan (ook dat van een klaargezette Partij uitgelicht op een Provincie).
fn kaartbeeld_voor(stand: &Stand, bron: Bron) -> Option<gedeeld::Kaartbeeld> {
    match bron {
        Bron::Ether => stand.ether_kaartbeeld.clone(),
        Bron::Klaar => stand.kaartbeeld_voor_voorbeeld(),
        // in Meerderheid ligt de Kaart neutraal en donker achter de tegels
        Bron::Videowand => (stand.videowand.stand == gedeeld::videowand::Wandstand::Kaart)
            .then(|| stand.videowand.kaartbeeld.clone()),
    }
}

#[expect(clippy::too_many_arguments, reason = "een Bevy-systeem krijgt elke Query en Resource als eigen parameter")]
fn werk_kaart_bij(
    tijd: Res<Time>,
    standen: Res<Standen>,
    plekken: Res<Cameraplekken>,
    overvloei: Res<OvervloeiStand>,
    vormen: Res<Kaartvormen>,
    mut sets: Query<&mut Kaartset>,
    mut cameras: Query<(&mut Camera, &mut Transform, &mut Projection), Without<Kaartset>>,
    mut knopen: Query<(&mut Visibility, &mut ImageNode)>,
    mut groepen: Query<&mut Transform, (Without<Camera>, Without<Gizmo>)>,
    mut grenzen: Query<&mut Gizmo>,
    mut materialen: ResMut<Assets<StandardMaterial>>,
    mut gizmos: ResMut<Assets<GizmoAsset>>,
) {
    let (Some(v), Some(stand)) = (vormen.0.as_ref(), standen.huidig.as_ref().map(|s| &s.stand)) else {
        return;
    };
    let ps = stand.uitzendmodus == Uitzendmodus::ProvincialeStaten;
    let stijl = &stand.stijl.kaart;
    let dt = tijd.delta_secs();
    let tempo = f32::from(stand.stijl.snelheid.max(1)) / 100.0;
    for mut set in &mut sets {
        let set = &mut *set;
        let Some(punt) = plekken.voor(set.bron) else { continue };
        let zichtbaar = ps && punt.wereld == Wereld::Kaart;
        let snap = zichtbaar && !set.zichtbaar;
        set.zichtbaar = zichtbaar;
        // bij een overvloeier tussen Zaal en Kaart schuift de Kaart over de Zaal heen of eraf
        let dekking = match overvloei.wereldwissel() {
            Some((naar, f)) if ps && set.bron == Bron::Ether => {
                if naar == Wereld::Kaart { f } else { 1.0 - f }
            }
            _ => f32::from(u8::from(zichtbaar)),
        };
        set.dekking = dekking;
        if let Ok((mut z, mut beeld)) = knopen.get_mut(set.knoop) {
            z.set_if_neq(if dekking > 0.0 { Visibility::Inherited } else { Visibility::Hidden });
            if beeld.color.alpha() != dekking {
                beeld.color = Color::WHITE.with_alpha(dekking);
            }
        }
        if let Ok((mut camera, mut t, mut p)) = cameras.get_mut(set.camera) {
            if camera.is_active != ps {
                camera.is_active = ps;
            }
            let zee: Color = lineair(stijl.zee).into();
            if !matches!(camera.clear_color, ClearColorConfig::Custom(c) if c == zee) {
                camera.clear_color = ClearColorConfig::Custom(zee);
            }
            if zichtbaar {
                t.set_if_neq(crate::camera::transform(&punt.stand));
                if !matches!(&*p, Projection::Perspective(q) if q.fov == punt.stand.beeldhoek) {
                    *p = projectie(punt.stand.beeldhoek);
                }
            }
        }
        if !ps {
            continue;
        }
        // de focus volgt de camera; op de Zaal blijft de Kaart zoals hij was
        let focus = if punt.wereld == Wereld::Kaart { punt.provincie } else { set.focus };
        if standen.is_changed() || focus != set.focus || snap {
            let kb = kaartbeeld_voor(stand, set.bron);
            let kb = kb.as_ref();
            let kleuren = kb.map(|kb| kb.kleuren(&stand.cijfers, &stand.stijl.kaart)).unwrap_or_default();
            set.doel = doelkleuren(&v.gemeenten, &kleuren, focus, stijl);
            set.gewenste_legenda = kb.filter(|kb| kb.legenda).and_then(|kb| kb.legenda(&stand.cijfers, focus, &stand.stijl.kaart));
            set.labels_aan = kb.is_some_and(|kb| kb.labels);
            set.waarden = kleuren.waarden;
        }
        if set.grens != Some(stijl.grens) {
            set.grens = Some(stijl.grens);
            for (i, p) in Onderdeel::PROVINCIES.into_iter().enumerate() {
                let ringen = v.grenzen.iter().find(|(c, _)| *c == p).map(|(_, r)| r.as_slice()).unwrap_or_default();
                let _ = gizmos.insert(&set.grens_vol[i], grensbeeld(ringen, stijl.grens, GRENS_DEKKING));
                let _ = gizmos.insert(&set.grens_gedimd[i], grensbeeld(ringen, stijl.grens, GRENS_GEDIMD));
            }
        }
        set.focus = focus;
        // kleuren
        let k = if snap { 1.0 } else { 1.0 - (-dt * KLEUR_TEMPO * tempo).exp() };
        for i in 0..set.huidig.len() {
            let (h, d) = (set.huidig[i], set.doel[i]);
            if h == d {
                continue;
            }
            let mut n = meng(h, d, k);
            if (n.red - d.red).abs() + (n.green - d.green).abs() + (n.blue - d.blue).abs() < 1e-4 {
                n = d;
            }
            set.huidig[i] = n;
            if let Some(mut m) = materialen.get_mut(&set.boven[i]) {
                m.base_color = n.into();
            }
            if let Some(mut m) = materialen.get_mut(&set.wand[i]) {
                m.base_color = LinearRgba::rgb(n.red * WAND, n.green * WAND, n.blue * WAND).into();
            }
        }
        // lift en grenzen
        let l = if snap { 1.0 } else { 1.0 - (-dt * LIFT_TEMPO * tempo).exp() };
        for (i, &(p, groep, grens)) in set.provincies.iter().enumerate() {
            let doel = if focus == Some(p) { LIFT } else { 0.0 };
            let mut lift = set.lift[i] + (doel - set.lift[i]) * l;
            if (lift - doel).abs() < 1e-3 {
                lift = doel;
            }
            set.lift[i] = lift;
            if let Ok(mut t) = groepen.get_mut(groep) {
                t.set_if_neq(Transform::from_xyz(0.0, lift, 0.0));
            }
            if let Ok(mut g) = grenzen.get_mut(grens) {
                let gedimd = focus.is_some_and(|f| f != p);
                let handle = if gedimd { &set.grens_gedimd[i] } else { &set.grens_vol[i] };
                let breedte = if focus == Some(p) { GRENS_GEKOZEN } else { GRENS } * set.schaal;
                if g.handle != *handle || g.line_config.width != breedte {
                    g.handle = handle.clone();
                    g.line_config.width = breedte;
                }
            }
        }
    }
}

/// De kleur van een deel van de legenda of een label zonder overvloeier: in beeld krijgt het die
/// kleur maal de dekking van het beeld van de Kaart, zodat het meevloeit met de Kaart.
#[derive(Component)]
pub(crate) struct Kaartdeel(pub Color);

/// Legenda en labels vloeien mee met het beeld van hun Kaart: hun kleuren krijgen de dekking
/// van de Kaartset ([`Kaartset::dekking`]).
fn vervaag_legenda_en_labels(
    sets: Query<&Kaartset>,
    kinderen: Query<&Children>,
    mut delen: Query<(&Kaartdeel, Option<&mut BackgroundColor>, Option<&mut TextColor>)>,
) {
    for set in &sets {
        let wortels = std::iter::once(set.legenda_rij).chain(set.labels.iter().map(|l| l.knoop));
        for e in wortels.flat_map(|w| std::iter::once(w).chain(kinderen.iter_descendants(w))) {
            let Ok((deel, achter, tekst)) = delen.get_mut(e) else { continue };
            let kleur = deel.0.with_alpha(deel.0.alpha() * set.dekking);
            // een tekst heeft als knoop ook een (lege) achtergrond: alleen de letters vervagen
            match (tekst, achter) {
                (Some(mut t), _) => {
                    t.set_if_neq(TextColor(kleur));
                }
                (None, Some(mut a)) => {
                    a.set_if_neq(BackgroundColor(kleur));
                }
                (None, None) => {}
            }
        }
    }
}

/// Legenda en labels: bouwt de legenda opnieuw als hij verandert, laat hem uitwijken voor de
/// Graphic in hetzelfde beeld, en zet de labels boven hun labelpunt. Ze staan er zolang de Kaart
/// in beeld is, ook tijdens een overvloeier.
#[expect(clippy::too_many_arguments, reason = "een Bevy-systeem krijgt elke Query en Resource als eigen parameter")]
fn werk_legenda_en_labels_bij(
    mut commands: Commands,
    standen: Res<Standen>,
    profiel: Res<crate::zaal::Profiel>,
    plekken: Res<Cameraplekken>,
    mut bestanden: ResMut<Bestanden>,
    mut sets: Query<&mut Kaartset>,
    mut knopen: Query<(&mut Node, &mut Visibility), Without<Text>>,
    mut teksten: Query<(&mut Text, &mut TextFont, &mut Letter)>,
    mut delen: Query<&mut Kaartdeel>,
    maten: Query<&ComputedNode>,
) {
    let Some(stand) = standen.huidig.as_ref().map(|s| &s.stand) else { return };
    for mut set in &mut sets {
        let set = &mut *set;
        let Some(punt) = plekken.voor(set.bron) else { continue };
        // ook tijdens een overvloeier: legenda en labels vervagen mee ([`vervaag_legenda_en_labels`])
        let vol = set.dekking > 0.0;
        if punt.wereld == Wereld::Kaart {
            set.laatste_kaartstand = Some(punt.stand);
        }
        let kaartstand = set.laatste_kaartstand.filter(|_| vol);
        let nieuwe_stijl = set.stijl.as_ref() != Some(&stand.stijl);
        if nieuwe_stijl {
            set.stijl = Some(stand.stijl.clone());
            for label in &set.labels {
                if let Ok(mut v) = delen.get_mut(label.plaatje) {
                    v.0 = labelvlak(&stand.stijl);
                }
                let [naam_letter, waarde_letter] = labelletters(&stand.stijl);
                for (e, letter, grootte, kleur) in [
                    (label.naam, &stand.stijl.lettertypes.kop, naam_letter, stand.stijl.kleuren.hoofd),
                    (label.waarde, &stand.stijl.lettertypes.cijfers, waarde_letter, stand.stijl.kleuren.accent),
                ] {
                    if let Ok(mut c) = delen.get_mut(e) {
                        c.0 = srgb(kleur);
                    }
                    if let Ok((_, mut f, mut l)) = teksten.get_mut(e) {
                        let grootte = bevy::text::FontSize::Px(grootte);
                        if f.font_size != grootte {
                            f.font_size = grootte;
                        }
                        if l.0 != *letter {
                            bestanden.vraag(letter);
                            l.0 = letter.clone();
                            f.font = bevy::text::FontSource::Handle(bestanden.letter(letter).unwrap_or_else(|| bestanden.reserve()));
                        }
                    }
                }
            }
        }

        // de legenda
        let plek = set
            .gewenste_legenda
            .as_ref()
            .filter(|_| vol)
            .and_then(|l| {
                let bezet = crate::graphic::zichtbare_plekken(stand, set.bron, &profiel.0);
                let plek = match set.focus {
                    Some(_) => kaartbeeld::legendaplek_bij_provincie(l.breedte(), &bezet),
                    None => kaartbeeld::legendaplek(l.breedte(), &bezet),
                };
                Some((l.clone(), plek?))
            });
        let inhoud_anders = plek.as_ref().map(|(l, _)| l) != set.legenda.as_ref().map(|(l, _)| l);
        if let Some((legenda, _)) = &plek
            && (inhoud_anders || nieuwe_stijl)
        {
            vul_legenda(&mut commands, &mut bestanden, set.legenda_balk, legenda, &stand.stijl);
        }
        if let Ok((mut node, mut z)) = knopen.get_mut(set.legenda_rij) {
            z.set_if_neq(if plek.is_some() { Visibility::Inherited } else { Visibility::Hidden });
            if let Some((_, p)) = &plek
                && node.top != Val::Px(p.y as f32)
            {
                node.top = Val::Px(p.y as f32);
            }
        }
        set.legenda = plek;

        // de labels: alleen de opgetilde Provincie, of alle twaalf bij heel Nederland, en waar ze
        // elkaar zouden raken iets uit elkaar
        let ankers: Vec<Option<[f32; 2]>> = set
            .labels
            .iter()
            .enumerate()
            .map(|(i, label)| {
                let gekozen = set.focus.is_none_or(|f| f == label.provincie);
                let lift = set.lift.get(i).copied().unwrap_or(0.0);
                kaartstand
                    .filter(|_| set.labels_aan && gekozen)
                    .and_then(|stand| in_beeld(&stand, label.punt, DIKTE + lift))
            })
            .collect();
        for label in &mut set.labels {
            if let Ok(n) = maten.get(label.plaatje) {
                label.maat = (n.size * n.inverse_scale_factor).to_array();
            }
        }
        let zichtbaar: Vec<usize> = (0..ankers.len()).filter(|&i| ankers[i].is_some()).collect();
        let vakken: Vec<kaartbeeld::Labelvak> = zichtbaar
            .iter()
            .filter_map(|&i| Some(kaartbeeld::Labelvak { anker: ankers[i]?, maat: set.labels[i].maat }))
            .collect();
        let mut plekken = ankers;
        for (&i, plek) in zichtbaar.iter().zip(kaartbeeld::schik_labels(&vakken)) {
            plekken[i] = Some(plek);
        }
        for (label, plek) in set.labels.iter_mut().zip(plekken) {
            let p = label.provincie;
            label.zichtbaar = plek.is_some();
            label.plek = plek;
            if let Ok((mut node, mut z)) = knopen.get_mut(label.knoop) {
                z.set_if_neq(if label.zichtbaar { Visibility::Inherited } else { Visibility::Hidden });
                if let Some([x, y]) = plek {
                    let (l, t) = (Val::Px(x), Val::Px(y));
                    if node.left != l || node.top != t {
                        node.left = l;
                        node.top = t;
                    }
                }
            }
            let tekst = set.waarden.get(&p).cloned();
            if tekst != label.tekst {
                if let Ok((mut t, ..)) = teksten.get_mut(label.waarde) {
                    t.0 = tekst.clone().unwrap_or_default();
                }
                label.tekst = tekst;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn geometrie() -> &'static Kaartgeometrie {
        static G: std::sync::LazyLock<Kaartgeometrie> =
            std::sync::LazyLock::new(|| Kaartgeometrie::uit_json(kaart::KAARTBESTAND).unwrap());
        &G
    }

    fn vorm(code: &str) -> &'static Gemeentevorm {
        geometrie().gemeenten.iter().find(|g| g.code == code).unwrap()
    }

    /// De oppervlakte van een bovenvlak uit zijn driehoeken (km², positief als ze van boven tegen
    /// de klok in lopen).
    fn oppervlakte((p, d): &(Vec<[f32; 3]>, Vec<u32>)) -> f64 {
        d.chunks(3)
            .map(|t| {
                let [a, b, c] = [t[0], t[1], t[2]].map(|i| p[i as usize]);
                // van boven gezien: x naar rechts, -z naar boven
                let (ax, ay, bx, by, cx, cy) = (a[0], -a[2], b[0], -b[2], c[0], -c[2]);
                f64::from((bx - ax) * (cy - ay) - (cx - ax) * (by - ay)) / 2.0
            })
            .sum()
    }

    #[test]
    fn de_kaart_heeft_341_gemeenten_met_een_bovenvlak_en_wanden() {
        let g = geometrie();
        assert_eq!(g.gemeenten.len(), 341);
        assert_eq!(g.grenzen.len(), 12);
        let driehoeken: usize = g.gemeenten.iter().map(|v| v.boven.1.len() / 3).sum();
        assert_eq!(driehoeken, 100_804);
        for v in &g.gemeenten {
            assert!(!v.boven.1.is_empty() && !v.wand.2.is_empty(), "{}", v.code);
            assert!(v.boven.0.iter().all(|p| p[1] == DIKTE));
            assert!(Onderdeel::PROVINCIES.contains(&v.provincie), "{}", v.code);
            assert!(oppervlakte(&v.boven) > 0.0, "{}: bovenvlak kijkt omhoog", v.code);
        }
    }

    #[test]
    fn de_waddeneilanden_en_de_enclaves_van_baarle_nassau_zijn_er() {
        // Texel, Vlieland, Terschelling, Ameland en Schiermonnikoog
        for code in ["GM0448", "GM0096", "GM0093", "GM0060", "GM0088"] {
            assert!(oppervlakte(&vorm(code).boven) > 10.0, "{code}");
        }
        // Baarle-Nassau heeft gaten (Baarle-Hertog): de wanden lopen ook langs de gaten, en het
        // bovenvlak is kleiner dan de buitenringen
        let baarle = vorm("GM0744");
        let ringen: usize = baarle.wand.0.len() / 4;
        assert!(ringen > 100, "randstukken langs buitenring en gaten: {ringen}");
        let bestand: Bestand = serde_json::from_str(kaart::KAARTBESTAND).unwrap();
        let b = bestand.gemeenten.iter().find(|g| g.code == "GM0744").unwrap();
        let gaten: usize = b.polygonen.iter().map(|v| v.ringen.len() - 1).sum();
        assert_eq!(gaten, 22);
        assert_eq!(b.polygonen.len(), 9);
        let buiten: f64 = b
            .polygonen
            .iter()
            .map(|v| {
                let r = &v.ringen[0];
                (0..r.len()).map(|i| {
                    let (a, c) = (r[i], r[(i + 1) % r.len()]);
                    a[0] * c[1] - c[0] * a[1]
                }).sum::<f64>() / 2.0 / 1e6
            })
            .sum();
        let boven = oppervlakte(&baarle.boven);
        assert!(boven < buiten - 1.0, "de gaten zijn open: {boven} tegen {buiten}");
    }

    #[test]
    fn variant_b_dimt_de_andere_provincies_grijs_naar_de_zee() {
        let stijl = Kaartstijl::default();
        let rood: Kleur = "#c4122f".parse().unwrap();
        let vol = eindkleur(Some(rood), false, &stijl);
        assert_eq!(vol, lineair(rood), "100% kleurkracht");
        let gedimd = eindkleur(Some(rood), true, &stijl);
        let zee = lineair(stijl.zee);
        let afstand = |a: LinearRgba, b: LinearRgba| (a.red - b.red).abs() + (a.green - b.green).abs() + (a.blue - b.blue).abs();
        assert!(afstand(gedimd, zee) < afstand(vol, zee) * 0.25, "80% naar de zee");
        assert!((gedimd.red - gedimd.green).abs() < (vol.red - vol.green).abs() * 0.2, "grijs");
        // zonder cijfers: neutraal, een kwart naar de zee
        let leeg = eindkleur(None, false, &stijl);
        assert!(afstand(leeg, lineair(stijl.neutraal)) > 0.0 && afstand(leeg, zee) < afstand(lineair(stijl.neutraal), zee));
    }

    #[test]
    fn de_opgetilde_provincie_kleurt_per_gemeente_als_er_gemeentecijfers_zijn() {
        let stijl = Kaartstijl::default();
        let gemeenten = vec![
            ("GM0344".to_string(), Onderdeel::PV26),
            ("GM0307".to_string(), Onderdeel::PV26),
            ("GM0363".to_string(), Onderdeel::PV27),
        ];
        let rood: Kleur = "#c4122f".parse().unwrap();
        let groen: Kleur = "#94c11f".parse().unwrap();
        let mut k = Kaartkleuren::default();
        k.provincies.insert(Onderdeel::PV26, groen);
        k.provincies.insert(Onderdeel::PV27, groen);
        k.gemeenten.insert("GM0344".into(), rood);
        let nl = doelkleuren(&gemeenten, &k, None, &stijl);
        assert!(nl.iter().all(|&c| c == lineair(groen)), "heel Nederland: per Provincie");
        let utrecht = doelkleuren(&gemeenten, &k, Some(Onderdeel::PV26), &stijl);
        assert_eq!(utrecht[0], lineair(rood), "gemeente met cijfers");
        assert_eq!(utrecht[1], eindkleur(None, false, &stijl), "gemeente nog niet binnen: neutraal");
        assert_eq!(utrecht[2], eindkleur(Some(groen), true, &stijl), "andere Provincie gedimd");
        let nh = doelkleuren(&gemeenten, &k, Some(Onderdeel::PV27), &stijl);
        assert_eq!(nh[2], lineair(groen), "zonder gemeentecijfers de kleur van de Provincie");
    }
}

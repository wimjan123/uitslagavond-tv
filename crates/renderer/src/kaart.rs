//! De Kaart: de tweede 3D-wereld naast de Zaal in Uitzendmodus Provinciale Staten (ADR 0005),
//! met een verlichte vloer en schaduw onder het land.
//!
//! Zodra de Stand in Provinciale Staten staat, bouwt de Renderer de Kaart uit de ingebouwde
//! [`vormen`]: per gemeente een bovenvlak, en per Provincie een lichte schuine rand, zijwanden en
//! de gemeentegrenzen als groeven, die bij het inzoomen verschijnen.
//! Elk beeld (de Ether, en in de rol Voorbeeld ook het Voorbeeld) krijgt een eigen Kaartset: een
//! kopie van de Kaart op een eigen [`RenderLayers`]-laag, met een eigen camera die in een beeld
//! tekent. Dat beeld ligt onder de Graphics over de Zaal en is alleen zichtbaar als de camera van
//! dat beeld op de Kaart staat ([`Cameraplekken`]). Zo wisselt een beeld tussen Zaal en Kaart
//! zonder te laden: beide werelden staan klaar en de camera van de Kaart tekent altijd mee.
//!
//! De bovenvlakken zijn onverlicht en zonder toonweergave, zodat de partijkleuren precies zo in beeld
//! komen als de Stijl en de partijlijst ze geven.
//!
//! In het totaalbeeld staan de uitslagen naast het land. Na een rit naar een provincie
//! komt haar zetelverdeling onder de kaart. Met Graphics of op de Videowand blijven de
//! labels op het land en wijkt de legenda uit voor de zichtbare Blokken.

pub(crate) mod bijschrift;
mod studio;
mod vormen;
mod zetels;

use std::collections::BTreeMap;
use std::sync::Arc;

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::RenderLayers;
use bevy::camera::{ClearColorConfig, RenderTarget};
use bevy::core_pipeline::tonemapping::{DebandDither, Tonemapping};
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use gedeeld::kaart::{self, DIKTE, LIFT, Wereld};
use self::vormen::Soort;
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
/// Zoveel hoger ligt de laag met alleen de achtergrond: bij de sprong vanaf het AR-paneel tekent
/// de camera het land nog niet.
const ACHTERGROND: usize = 20;
/// Zoveel beelden tekent een nieuwe Kaart ook als je haar niet ziet.
const WARM: u8 = 30;
/// Naast de gekozen Provincie zijn alle andere neutraal en bijna in de kleur van de zee: hun rand
/// tekent het land, en alleen de gekozen Provincie heeft een partijkleur.
const DIMMEN: f32 = 0.35;
/// Een gebied zonder cijfers schuift een kwart naar de zee.
const ZONDER_CIJFERS: f32 = 0.25;
/// De schuine rand van een Provincie: haar eigen kleur met zoveel van de grenskleur erin, en hoe
/// licht de rand van een Provincie zonder cijfers of buiten de aandacht nog is.
const RAND_MENG: f32 = 0.42;
/// De gemeentegrenzen: hoe donker tegen de kleur van de Provincie, en hun dekking.
const GROEF_DONKER: f32 = 0.30;
const GROEF_DEKKING: f32 = 0.62;
/// Hoe zichtbaar de buurlanden zijn als een Provincie in beeld staat.
const BUREN_DEKKING: f32 = 0.45;
/// Seconden bij snelheid 100. Het land komt los nadat de camera is gaan bewegen.
const KLEUR_DUUR: f32 = 0.58;
const LIFT_DUUR: f32 = 1.25;
/// Deel van de camerarit waarin de oude tekst uit beeld verdwijnt.
const VERTREK: f32 = 0.13;

fn vloei(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Letters van legenda en labels, in pixels bij 1080 beeldlijnen.
const LEGENDA_TITEL: f32 = 24.0;
const LEGENDA_TEKST: f32 = 21.0;
const LEGENDA_VAK: f32 = 22.0;
/// De letters van een label; nooit kleiner dan [`Stijl::kleinste_letter`] ([`labelletters`]).
const LABEL_NAAM: f32 = 24.0;
const LABEL_WAARDE: f32 = 22.0;
/// Hoe dicht de achtergrond van de legenda is.
const LEGENDA_DEKKING: f32 = 0.98;
/// Een label staat op een plaatje in Vlak, zodat Accent ook leesbaar is op een lichte Provincie
/// (Binnen, of een lichte partijkleur): zo dicht, met deze ruimte rond de tekst, zonder ronding. De
/// Renderer mengt lineair: bij 0,82 bleef op Binnen een middengrijs plaatje over waarop Accent
/// net onder 4:1 kwam; bij 0,92 is dat ruim 6:1 (en Hoofd bijna 10:1).
pub(crate) const LABEL_DEKKING: f32 = 0.92;
const LABEL_RUIMTE: (f32, f32) = (12.0, 4.0);

pub struct KaartPlugin;

impl Plugin for KaartPlugin {
    fn build(&self, app: &mut App) {
        studio::achtergrond(app);
        app.init_resource::<Kaartvormen>()
            .init_resource::<crate::zaal::Profiel>()
            .init_resource::<Cameraplekken>()
            .init_resource::<OvervloeiStand>()
            .init_resource::<crate::beeld::Wandtempo>()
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

// ======================= de omtrek =======================

/// Uit het kaartbestand: alleen de Provincie van elke gemeente (zonder de 7,5 MB polygonen te
/// deserialiseren), eenmalig gecachet.
fn gemeente_provincies() -> &'static BTreeMap<String, Onderdeel> {
    static MAP: std::sync::OnceLock<BTreeMap<String, Onderdeel>> = std::sync::OnceLock::new();
    MAP.get_or_init(|| {
        #[derive(Deserialize)]
        struct AlleenGemeenten {
            gemeenten: Vec<Gemeente>,
        }
        #[derive(Deserialize)]
        struct Gemeente {
            code: String,
            provincie: Onderdeel,
        }
        let b: AlleenGemeenten = serde_json::from_str(kaart::KAARTBESTAND).expect("ingebouwd kaartbestand");
        b.gemeenten.into_iter().map(|g| (g.code, g.provincie)).collect()
    })
}

/// Uit het kaartbestand: de ringen van elke Provincie op hoogte 0, voor de schaduwen.
fn lees_omtrekken() -> Vec<(Onderdeel, Vec<Vec<Vec3>>)> {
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
    let b: Bestand = serde_json::from_str(kaart::KAARTBESTAND).expect("ingebouwd kaartbestand");
    let punt = |&rd: &[f64; 2]| {
        let [x, z] = kaart::naar_kaart(rd);
        Vec3::new(x, 0.0, z)
    };
    b.provincies
        .iter()
        .map(|p| {
            let ringen = p.polygonen.iter().flat_map(|v| &v.ringen);
            (p.code, ringen.map(|r| r.iter().chain(r.first()).map(punt).collect()).collect())
        })
        .collect()
}

/// De vormen van een Provincie voor AR: het bovenvlak van al haar gemeenten samen, de rand, de zijwand en de
/// groeven. En het bovenvlak van de buurlanden.
pub(crate) fn provincievormen() -> (Vec<(Onderdeel, [Mesh; 4])>, Mesh) {
    let provincie_van = gemeente_provincies();
    let mut boven: BTreeMap<Onderdeel, vormen::Vorm> = BTreeMap::new();
    let mut delen = BTreeMap::new();
    for v in vormen::lees() {
        if let Some(p) = provincie_van.get(&v.naam) {
            match boven.entry(*p) {
                std::collections::btree_map::Entry::Vacant(leeg) => {
                    leeg.insert(v);
                }
                std::collections::btree_map::Entry::Occupied(mut vol) => vol.get_mut().voeg_toe(v),
            }
        } else {
            delen.insert((v.naam.clone(), v.soort as u8), v);
        }
    }
    let buren = delen.remove(&("BUREN".into(), Soort::Boven as u8)).expect("buren in kaartvorm").mesh();
    let provincies = Onderdeel::PROVINCIES
        .into_iter()
        .map(|p| {
            let mut deel = |s: Soort| delen.remove(&(format!("{p:?}"), s as u8)).expect("vorm in kaartvorm").mesh();
            let [rand, zij, groeven] = [Soort::Rand, Soort::Zij, Soort::Groeven].map(&mut deel);
            (p, [boven.remove(&p).expect("gemeenten in kaartvorm").mesh(), rand, zij, groeven])
        })
        .collect();
    (provincies, buren)
}

// ======================= kleuren =======================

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
/// zonder cijfers. Gedimd: zonder partijkleur, richting de zee.
pub fn eindkleur(kleur: Option<Kleur>, gedimd: bool, stijl: &Kaartstijl) -> LinearRgba {
    let zee = lineair(stijl.zee);
    if gedimd {
        return meng(lineair(stijl.neutraal), zee, DIMMEN);
    }
    match kleur {
        Some(k) => lineair(k),
        None => meng(lineair(stijl.neutraal), zee, ZONDER_CIJFERS),
    }
}

/// De kleur van de schuine rand bij een bovenvlak: lichter, met iets van de grenskleur.
pub(crate) fn randkleur(c: LinearRgba, stijl: &Kaartstijl) -> LinearRgba {
    meng(c, lineair(stijl.grens), RAND_MENG)
}

/// De doelkleur van elke gemeente: de kleur van haar Provincie, of bij de opgetilde Provincie
/// haar eigen gemeentekleur als die Provincie gemeentecijfers heeft. Daarna komen de kleuren van de
/// twaalf Provincies, voor hun rand en zijwand.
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
        .chain(Onderdeel::PROVINCIES.iter().map(|p| {
            eindkleur(kleuren.provincies.get(p).copied(), focus.is_some_and(|f| f != *p), stijl)
        }))
        .collect()
}

// ======================= Bevy =======================

/// De gedeelde meshes van de Kaart, gebouwd bij de eerste Stand in Provinciale Staten.
#[derive(Resource, Default)]
struct Kaartvormen(Option<Arc<Vormen>>);

struct Vormen {
    vloer: Handle<Mesh>,
    schaduw_land: studio::Schaduw,
    schaduwen: Vec<studio::Schaduw>,
    gemeenten: Vec<(String, Onderdeel)>,
    provincie_index: Vec<usize>,
    /// Per Provincie (0..12) de indices in `gemeenten` / `boven` / `huidig` / `doel`.
    provincie_gemeenten: [Vec<usize>; 12],
    boven: Vec<Handle<Mesh>>,
    /// Per Provincie één samengevoegd bovenvlak voor als alle gemeenten dezelfde kleur hebben.
    provincie_boven: [Handle<Mesh>; 12],
    /// Per Provincie de rand, de zijwand en de groeven.
    provincies: Vec<[Handle<Mesh>; 3]>,
    buren: [Handle<Mesh>; 2],
}

/// De materialen en bovenvlak-status van een Provincie.
struct Provinciemateriaal {
    boven: Handle<StandardMaterial>,
    boven_entiteit: Entity,
    gemeenten_groep: Option<Entity>,
    per_gemeente_actief: bool,
    rand: Handle<StandardMaterial>,
    zij: Handle<StandardMaterial>,
    groeven: Handle<StandardMaterial>,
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
    laag: RenderLayers,
    provincies: Vec<(Onderdeel, Entity, Provinciemateriaal)>,
    /// Per gemeente het materiaal zodra de Provincie per gemeente gesplitst is.
    vlakken: Vec<Option<Handle<StandardMaterial>>>,
    /// De materialen van de buurlanden, en hoe zichtbaar ze zijn (0 tot 1).
    buren: [Handle<StandardMaterial>; 2],
    buren_stand: f32,
    vloer: Handle<studio::Achtergrond>,
    schaduwen: Vec<(Entity, Handle<StandardMaterial>)>,
    snede: Option<u32>,
    kleur_tijd: f32,
    start: [f32; 12],
    /// Starttijden van de rijen. Een correctie kan een kleur opnieuw laten
    /// overvloeien zonder de opbouw van de andere rijen te onderbreken.
    opbouw: Option<[f32; 12]>,
    grootste: bool,
    gemeenten_leeg: bool,
    winnaars: BTreeMap<Onderdeel, (String, u64)>,
    kleuren: BTreeMap<Onderdeel, Kleur>,
    kleur_van: Vec<LinearRgba>,
    lift_tijd: f32,
    vorige_focus: Option<Onderdeel>,
    rit_tijd: f32,
    stoel_tijd: f32,
    stoel_provincie: Option<Onderdeel>,
    pub(crate) stoelen: zetels::Stoelen,
    opmaak: Opmaak,
    label_dekking: f32,
    vertrek_dekking: f32,
    lift_van: Vec<f32>,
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
    /// Hoe zichtbaar de namen en de legenda zijn bij de sprong vanaf het AR-paneel.
    bijschrift: f32,
    /// Hoeveel beelden de camera al tekende, tot [`WARM`].
    warm: u8,
    /// Wat de camera tekent: alles, of alleen de achtergrond.
    lagen: [RenderLayers; 2],
    /// De rij bovenin met de balk van de legenda, en wat die nu toont.
    legenda_rij: Entity,
    schaduw_tekst: Entity,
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
    /// Gecachete zichtbare blokken van de Graphic-laag, alleen herberekend bij nieuwe Stand of profiel.
    bezet: Vec<Plek>,
    bezet_geldig: bool,
    /// Laatst toegepaste vervaag-parameters; voorkomt onnodige descendant-wandelingen bij stilstaand beeld.
    vervaag_stand: Option<(f32, f32, f32, u32, bool)>,
    vervaag_vuil: bool,
    /// Of de legenda en alle labels al verborgen zijn (snelle uitgang als Kaart niet zichtbaar is).
    alles_verborgen: bool,
}

impl Kaartset {
    /// De camera die de Kaart van dit beeld tekent.
    pub fn camera(&self) -> Entity {
        self.camera
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Opmaak {
    OpKaart,
    NaastLand,
    OnderProvincie,
}

/// De naam en uitslag van een Provincie, in het overzicht of op de kaart.
pub struct Label {
    pub(crate) rij: bijschrift::Rij,
    pub provincie: Onderdeel,
    knoop: Entity,
    /// Het plaatje in Vlak achter naam en waarde.
    plaatje: Entity,
    pub(crate) naam: Entity,
    pub(crate) waarde: Entity,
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

fn materiaal(materialen: &mut Assets<StandardMaterial>, doorzichtig: bool) -> Handle<StandardMaterial> {
    materialen.add(StandardMaterial {
        unlit: true,
        base_color: Color::BLACK.with_alpha(if doorzichtig { 0.0 } else { 1.0 }),
        alpha_mode: if doorzichtig { AlphaMode::Blend } else { AlphaMode::Opaque },
        ..default()
    })
}

#[expect(clippy::too_many_arguments, reason = "een Bevy-systeem krijgt elke Query en Resource als eigen parameter")]
fn bouw_kaart(
    mut commands: Commands,
    standen: Res<Standen>,
    rolinfo: Res<Rolinfo>,
    mut vormen: ResMut<Kaartvormen>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materialen: ResMut<Assets<StandardMaterial>>,
    mut vloeren: ResMut<Assets<studio::Achtergrond>>,
    mut beelden: ResMut<Assets<Image>>,
    mut bestanden: ResMut<Bestanden>,
    cameras: Query<(Entity, &Bron), (With<Camera3d>, Without<HeeftKaart>)>,
) {
    let Some(stand) = standen.huidig.as_ref().map(|s| &s.stand) else { return };
    if stand.uitzendmodus != Uitzendmodus::ProvincialeStaten || cameras.is_empty() {
        return;
    }
    let v = vormen.0.get_or_insert_with(|| {
        let begin = std::time::Instant::now();
        let mut gemeenten = Vec::new();
        let mut boven = Vec::new();
        let mut delen = BTreeMap::new();
        let mut samengevoegd: [Option<vormen::Vorm>; 12] = std::array::from_fn(|_| None);
        let mut provincie_gemeenten: [Vec<usize>; 12] = std::array::from_fn(|_| Vec::new());
        let provincie_van = gemeente_provincies();
        let omtrekken = lees_omtrekken();
        for v in vormen::lees() {
            let (naam, soort) = (v.naam.clone(), v.soort);
            if let Some(&p) = provincie_van.get(&naam) {
                let pi = Onderdeel::PROVINCIES.iter().position(|q| *q == p).unwrap();
                let idx = gemeenten.len();
                provincie_gemeenten[pi].push(idx);
                // voeg samen voor het ene provincie-bovenvlak (als gemeenten niet apart kleuren),
                // met exact dezelfde per-gemeente y-stap zodat de randnaad bit-identiek blijft
                let y_stap = idx as f32 * 0.00002;
                let mut punten = v.punten.clone();
                for p in &mut punten {
                    p[1] += y_stap;
                }
                let kopie = vormen::Vorm {
                    naam: v.naam.clone(),
                    soort: v.soort,
                    punten,
                    normalen: v.normalen.clone(),
                    driehoeken: v.driehoeken.clone(),
                };
                match &mut samengevoegd[pi] {
                    None => samengevoegd[pi] = Some(kopie),
                    Some(vol) => vol.voeg_toe(kopie),
                }
                let m = meshes.add(v.mesh());
                gemeenten.push((naam, p));
                boven.push(m);
            } else {
                let m = meshes.add(v.mesh());
                delen.insert((naam, soort as u8), m);
            }
        }
        let provincie_boven = samengevoegd.map(|v| meshes.add(v.expect("gemeenten in kaartvorm").mesh()));
        let deel = |naam: &str, soort: Soort| delen.get(&(naam.to_owned(), soort as u8)).expect("vorm in kaartvorm").clone();
        let provincies = Onderdeel::PROVINCIES
            .iter()
            .map(|p| [Soort::Rand, Soort::Zij, Soort::Groeven].map(|s| deel(&format!("{p:?}"), s)))
            .collect();
        let buren = [Soort::Boven, Soort::Rand].map(|s| deel("BUREN", s));
        let vloer = meshes.add(studio::vloer());
        let schaduw_land = studio::Schaduw::bak(omtrekken.iter().flat_map(|(_, r)| r), &mut meshes, &mut beelden);
        let schaduwen = Onderdeel::PROVINCIES.iter().map(|p| {
            let (_, r) = omtrekken.iter().find(|(q, _)| p == q).expect("provincie in kaartbestand");
            studio::Schaduw::bak(r.iter(), &mut meshes, &mut beelden)
        }).collect();
        info!("Kaart gebouwd in {} ms", begin.elapsed().as_millis());
        let provincie_index = gemeenten.iter().map(|(_, p)| Onderdeel::PROVINCIES.iter().position(|q| p == q).unwrap()).chain(0..12).collect();
        Arc::new(Vormen { provincie_index, provincie_gemeenten, gemeenten, boven, provincie_boven, provincies, buren, vloer, schaduw_land, schaduwen })
    });
    let v = v.clone();
    let (breedte, hoogte) =
        if rolinfo.rol == Rol::Voorbeeld { crate::voorbeeld::KLEIN } else { (crate::BREEDTE, crate::HOOGTE) };
    for (bron_camera, &bron) in &cameras {
        commands.entity(bron_camera).insert(HeeftKaart);
        let nummer = match bron {
            Bron::Ether => LAAG_ETHER,
            Bron::Klaar => LAAG_KLAAR,
            Bron::Videowand => LAAG_VIDEOWAND,
        };
        let laag = RenderLayers::layer(nummer);
        let achtergrond = RenderLayers::layer(nummer + ACHTERGROND);
        let lagen = [laag.union(&achtergrond), achtergrond.clone()];
        let mut beeld = Image::new_target_texture(breedte, hoogte, TextureFormat::Rgba8UnormSrgb, None);
        beeld.asset_usage = RenderAssetUsages::RENDER_WORLD;
        let beeld = beelden.add(beeld);
        let zee = lineair(stand.stijl.kaart.zee);
        let vloer = vloeren.add(studio::Achtergrond::default());
        commands.spawn((Mesh3d(v.vloer.clone()), MeshMaterial3d(vloer.clone()), achtergrond,
            Transform::from_xyz(0.0, -0.05, 0.0)));
        v.schaduw_land.plaats(&mut commands, &laag, &mut materialen, true);
        let schaduwen = v.schaduwen.iter().map(|s| s.plaats(&mut commands, &laag, &mut materialen, false)).collect();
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
                DebandDither::Disabled,
                Msaa::Sample4,
                lagen[0].clone(),
                Transform::default(),
                projectie(kaart::BEELDHOEK_GRADEN.to_radians()),
            ))
            .id();
        let knoop = commands
            .spawn((
                UiTargetCamera(bron_camera),
                GlobalZIndex(-2),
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
        let buren = [materiaal(&mut materialen, true), materiaal(&mut materialen, true)];
        for (mesh, mat) in v.buren.iter().zip(&buren) {
            commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(mat.clone()), Transform::from_xyz(0.0, -DIKTE * 0.6, 0.0), laag.clone()));
        }
        let mut provincies = Vec::new();
        for (pi, (p, meshes)) in Onderdeel::PROVINCIES.into_iter().zip(&v.provincies).enumerate() {
            let boven_mat = materiaal(&mut materialen, false);
            let groep = commands.spawn((Transform::default(), Visibility::default(), laag.clone())).id();
            let boven_entiteit = commands
                .spawn((
                    ChildOf(groep),
                    Mesh3d(v.provincie_boven[pi].clone()),
                    MeshMaterial3d(boven_mat.clone()),
                    Transform::from_xyz(0.0, 0.001, 0.0),
                    laag.clone(),
                ))
                .id();
            let mat = Provinciemateriaal {
                boven: boven_mat,
                boven_entiteit,
                gemeenten_groep: None,
                per_gemeente_actief: false,
                rand: materiaal(&mut materialen, false),
                zij: materiaal(&mut materialen, false),
                groeven: materiaal(&mut materialen, true),
            };
            // de groeven liggen net boven het bovenvlak
            for ((mesh, mat), y) in meshes.iter().zip([&mat.rand, &mat.zij, &mat.groeven]).zip([0.0, 0.0, 0.04]) {
                commands.spawn((
                    ChildOf(groep),
                    Mesh3d(mesh.clone()),
                    MeshMaterial3d(mat.clone()),
                    Transform::from_xyz(0.0, y, 0.0),
                    laag.clone(),
                ));
            }
            provincies.push((p, groep, mat));
        }
        let schaduw_tekst = commands.spawn((
            ChildOf(knoop),
            Node {
                position_type: PositionType::Absolute,
                bottom: Val::Px(0.0),
                width: Val::Percent(100.0),
                height: Val::Px(500.0),
                ..default()
            },
            BackgroundGradient::default(),
        )).id();
        let (legenda_rij, legenda_balk) = maak_legenda(&mut commands, knoop);
        let labels = Onderdeel::PROVINCIES
            .into_iter()
            .map(|p| maak_label(&mut commands, &mut bestanden, knoop, p, &stand.stijl))
            .collect();
        let vlakken = vec![None; v.boven.len()];
        commands.spawn(Kaartset {
            bron,
            camera,
            knoop,
            laag,
            provincies,
            vlakken,
            buren,
            buren_stand: 0.0,
            vloer,
            schaduwen,
            snede: None,
            kleur_tijd: 0.0,
            start: [0.0; 12],
            opbouw: None,
            grootste: false,
            gemeenten_leeg: true,
            winnaars: BTreeMap::new(),
            kleuren: BTreeMap::new(),
            kleur_van: vec![LinearRgba::BLACK; v.provincie_index.len()],
            lift_tijd: 0.0,
            vorige_focus: None,
            rit_tijd: 1.0,
            stoel_tijd: 0.0,
            stoel_provincie: None,
            stoelen: default(),
            opmaak: Opmaak::OpKaart,
            label_dekking: 1.0,
            vertrek_dekking: 1.0,
            lift_van: vec![0.0; 12],
            huidig: vec![LinearRgba::BLACK; v.provincie_index.len()],
            doel: vec![LinearRgba::BLACK; v.provincie_index.len()],
            lift: vec![0.0; 12],
            focus: None,
            grens: Some(stand.stijl.kaart.grens),
            zichtbaar: false,
            dekking: 0.0,
            bijschrift: 1.0,
            warm: 0,
            lagen,
            legenda_rij,
            schaduw_tekst,
            legenda_balk,
            legenda: None,
            laatste_kaartstand: None,
            gewenste_legenda: None,
            labels_aan: false,
            waarden: BTreeMap::new(),
            stijl: None,
            labels,
            bezet: Vec::new(),
            bezet_geldig: false,
            vervaag_stand: None,
            vervaag_vuil: true,
            alles_verborgen: true,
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
    let rij = bijschrift::Rij::nieuw(commands, bestanden, plaatje, stijl);
    Label { rij, provincie: p, knoop: label, plaatje, naam, waarde, punt, tekst: None, zichtbaar: false, plek: None, maat: [0.0; 2] }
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
    vrij: bool,
) {
    commands.entity(balk).despawn_related::<Children>();
    let achter = if vrij { Color::NONE } else { srgb(stijl.kleuren.vlak).with_alpha(LEGENDA_DEKKING) };
    commands.entity(balk).insert((BackgroundColor(achter), Kaartdeel(achter)));
    let (font, tint) = if vrij { (&stijl.lettertypes.tekst, Color::srgb_u8(150, 220, 252)) }
        else { (&stijl.lettertypes.kop, srgb(stijl.kleuren.hoofd)) };
    let titel = tekst(commands, bestanden, balk, font, LEGENDA_TITEL, tint);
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
    mut commands: Commands,
    klok: Res<crate::beeld::Kaartklok>,
    wand: Res<crate::beeld::Wandtempo>,
    standen: Res<Standen>,
    plekken: Res<Cameraplekken>,
    overvloei: Res<OvervloeiStand>,
    vormen: Res<Kaartvormen>,
    mut sets: Query<&mut Kaartset>,
    mut cameras: Query<(&mut Camera, &mut Transform, &mut Projection, &mut RenderLayers), Without<Kaartset>>,
    mut knopen: Query<(&mut Visibility, &mut ImageNode)>,
    mut groepen: Query<(&mut Transform, &mut Visibility), (Without<Camera>, Without<ImageNode>)>,
    mut materialen: ResMut<Assets<StandardMaterial>>,
    mut vloeren: ResMut<Assets<studio::Achtergrond>>,
) {
    let (Some(v), Some(stand)) = (vormen.0.as_ref(), standen.huidig.as_ref().map(|s| &s.stand)) else {
        return;
    };
    let ps = stand.uitzendmodus == Uitzendmodus::ProvincialeStaten;
    let stijl = &stand.stijl.kaart;
    let fase = std::f32::consts::TAU * (klok.seconden.rem_euclid(24.0) / 24.0) as f32;
    let dt = klok.stap;
    let tempo = f32::from(stand.stijl.snelheid.max(1)) / 100.0;
    for mut set in &mut sets {
        let set = &mut *set;
        let Some(punt) = plekken.voor(set.bron) else { continue };
        let zichtbaar = ps && punt.wereld == Wereld::Kaart;
        let snap = zichtbaar && (!set.zichtbaar || set.snede != Some(punt.snede));
        if zichtbaar {
            set.snede = Some(punt.snede);
        }
        set.zichtbaar = zichtbaar;
        // bij een overvloeier tussen Zaal en Kaart schuift de Kaart over de Zaal heen of eraf
        let dekking = if ps && set.bron == Bron::Ether {
            overvloei.dekking(Wereld::Kaart, zichtbaar)
        } else {
            f32::from(u8::from(zichtbaar))
        };
        set.dekking = dekking;
        let (zonder_land, bijschrift) = if set.bron == Bron::Ether { overvloei.kaart_bij_sprong() } else { (false, 1.0) };
        set.bijschrift = bijschrift;
        if let Ok((mut z, mut beeld)) = knopen.get_mut(set.knoop) {
            z.set_if_neq(if dekking > 0.0 { Visibility::Inherited } else { Visibility::Hidden });
            if beeld.color.alpha() != dekking {
                beeld.color = Color::WHITE.with_alpha(dekking);
            }
        }
        let mut camera_aan = false;
        if let Ok((mut camera, mut t, mut p, mut lagen)) = cameras.get_mut(set.camera) {
            lagen.set_if_neq(set.lagen[usize::from(zonder_land)].clone());
            // in de eerste beelden tekent hij altijd mee, zodat alles klaarstaat; daarna alleen als
            // je hem ziet
            set.warm = (set.warm + 1).min(WARM);
            let aan = ps && (dekking > 0.0 || set.warm < WARM) && (set.bron != Bron::Videowand || wand.aan());
            camera_aan = aan;
            if camera.is_active != aan {
                camera.is_active = aan;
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
        if camera_aan {
            let srgb_v = |k: Kleur| Color::srgb_u8(k.r, k.g, k.b).to_srgba().to_vec3();
            let nieuw_vloer = studio::Achtergrond::bouw(
                srgb_v(stijl.zee),
                fase,
                srgb_v(stijl.gloed),
                f32::from(stijl.scherven.min(100)) / 100.0,
            );
            if vloeren.get(&set.vloer).is_some_and(|oud| *oud != nieuw_vloer)
                && let Some(mut vloer) = vloeren.get_mut(&set.vloer)
            {
                *vloer = nieuw_vloer;
            }
        }
        // de focus volgt de camera; op de Zaal blijft de Kaart zoals hij was
        let focus = if punt.wereld == Wereld::Kaart { punt.provincie } else { set.focus };
        // bij de sprong komt het land al in kleur aan
        let bij_overvloei = snap && overvloei.sprong().is_none() && set.bron == Bron::Ether && matches!(overvloei.wereldwissel(), Some((Wereld::Kaart, _)));
        if standen.is_changed() || focus != set.focus || snap {
            let kb = kaartbeeld_voor(stand, set.bron);
            let kb = kb.as_ref();
            let kleuren = kb.map(|kb| kb.kleuren(&stand.cijfers, &stand.stijl.kaart)).unwrap_or_default();
            let doel = doelkleuren(&v.gemeenten, &kleuren, focus, stijl);
            let grootste = kb.is_some_and(|k| k.modus == kaartbeeld::Kaartmodus::GrootstePartij);
            let overzicht = grootste && focus.is_none() && set.bron == Bron::Ether && zichtbaar
                && !kleuren.winnaars.is_empty() && kb.is_some_and(|k| k.labels);
            let begin = overzicht && (bij_overvloei || (!snap && set.winnaars.is_empty() && set.focus.is_none()));
            if let Some(tijden) = &mut set.opbouw
                && overzicht && !snap && !begin
            {
                bijschrift::vul_aan(tijden, &set.winnaars, &kleuren.winnaars, set.kleur_tijd);
                for (i, p) in Onderdeel::PROVINCIES.iter().enumerate() {
                    if !set.winnaars.contains_key(p) && kleuren.winnaars.contains_key(p) {
                        set.start[i] = tijden[i];
                    }
                }
                // Wijzig alleen vlakken met een nieuw doel, vanaf hun zichtbare kleur.
                for (i, kleur) in doel.iter().enumerate() {
                    if *kleur != set.doel[i] {
                        let j = v.provincie_index[i];
                        set.start[j] = set.start[j].max(set.kleur_tijd);
                        set.kleur_van[i] = set.huidig[i];
                    }
                }
                set.doel = doel;
            } else if doel != set.doel || begin || kleuren.waarden != set.waarden || set.focus != focus
                || (set.opbouw.is_some() && !overzicht)
            {
                set.start = [0.0; 12];
                if begin {
                    if bij_overvloei {
                        set.huidig.fill(eindkleur(None, false, stijl));
                    }
                    let nu = if bij_overvloei { 0.60 } else { 0.0 };
                    bijschrift::vul_aan(&mut set.start, &BTreeMap::new(), &kleuren.winnaars, nu);
                } else if !snap && set.focus.is_some() && focus.is_none() {
                    // Laat eerst het onderschrift verdwijnen en de camera uitzoomen.
                    set.start.fill(0.64);
                }
                set.opbouw = begin.then_some(set.start);
                set.kleur_van.clone_from(&set.huidig);
                set.kleur_tijd = 0.0;
                set.doel = doel;
            }

            set.gewenste_legenda = kb.filter(|kb| kb.legenda).and_then(|kb| kb.legenda(&stand.cijfers, focus, &stand.stijl.kaart));
            set.labels_aan = kb.is_some_and(|kb| kb.labels);
            if grootste && focus.is_none() && set.labels_aan && kb.is_some_and(|kb| kb.legenda)
                && set.gewenste_legenda.is_none() {
                set.gewenste_legenda = Some(Legenda { titel: "Grootste partij".into(), vakken: Vec::new() });
            }
            set.grootste = grootste;
            set.gemeenten_leeg = focus.is_none_or(|f| !v.gemeenten.iter().any(|(g, p)| *p == f && kleuren.gemeenten.contains_key(g)));
            set.kleuren = kleuren.provincies;
            set.winnaars = kleuren.winnaars;
            set.waarden = kleuren.waarden;
        }
        let grens_anders = set.grens != Some(stijl.grens);
        set.grens = Some(stijl.grens);
        if focus != set.focus {
            set.lift_van.clone_from(&set.lift);
            set.lift_tijd = 0.0;
            // Bij een onderbroken vertrek hoort de zichtbare tekst nog bij de vorige focus.
            if set.rit_tijd >= VERTREK {
                set.vorige_focus = set.focus;
            }
            set.vertrek_dekking = set.label_dekking;
            set.rit_tijd = 0.0;
            set.focus = focus;
        }
        // De server stuurt de camera op uitzendtijd, onafhankelijk van de snelheid van de Stijl.
        set.rit_tijd = if snap { 1.0 } else { (set.rit_tijd + dt / kaart::ZOOM_S).min(1.0) };
        if snap || set.bron != Bron::Ether {
            set.stoel_tijd = 5.0;
        } else if set.rit_tijd >= 0.97 {
            set.stoel_tijd = (set.stoel_tijd + dt * tempo).min(5.0);
        } else if set.rit_tijd >= VERTREK {
            set.stoel_tijd = 0.0;
        }
        set.lift_tijd = if snap { 1.0 } else { (set.lift_tijd + dt * tempo / LIFT_DUUR).min(1.0) };
        if snap && !(bij_overvloei && set.opbouw.is_some()) {
            set.opbouw = None;
            set.start.fill(0.0);
            set.kleur_tijd = KLEUR_DUUR;
        } else {
            set.kleur_tijd += dt * tempo;
            if set.opbouw.is_some_and(|tijden| tijden.iter().all(|t| set.kleur_tijd >= t + KLEUR_DUUR)) {
                set.opbouw = None;
            }
        }
        let voortgang = set.start.map(|start| vloei((set.kleur_tijd - start) / KLEUR_DUUR));
        let n_gem = v.boven.len();
        fn zet_kleur(materialen: &mut Assets<StandardMaterial>, mat: &Handle<StandardMaterial>, c: LinearRgba) {
            let Some(alpha) = materialen.get(mat).map(|m| m.base_color.alpha()) else { return };
            let doel_c: Color = c.with_alpha(alpha).into();
            if materialen.get(mat).is_some_and(|m| m.base_color != doel_c)
                && let Some(mut m) = materialen.get_mut(mat)
            {
                m.base_color = doel_c;
            }
        }
        // Eerst de 12 provincies (rand, zij, groeven en het samengevoegde bovenvlak)
        for pi in 0..12 {
            let i = n_gem + pi;
            let (h, d) = (set.huidig[i], set.doel[i]);
            if h != d || snap || grens_anders {
                let k = voortgang[pi];
                let n = if k == 1.0 { d } else { meng(set.kleur_van[i], d, k) };
                set.huidig[i] = n;
                let mat = &set.provincies[pi].2;
                zet_kleur(&mut materialen, &mat.boven, n);
                zet_kleur(&mut materialen, &mat.rand, randkleur(n, stijl));
                zet_kleur(&mut materialen, &mat.zij, n);
                zet_kleur(&mut materialen, &mat.groeven, n * GROEF_DONKER);
            }
        }
        // Per provincie: gebruik het ene samengevoegde bovenvlak zodra alle gemeenten dezelfde
        // kleur hebben (en houden); splits pas lui naar losse gemeentematerialen bij gemeentecijfers.
        for pi in 0..12 {
            let prov_i = n_gem + pi;
            let prov_huidig = set.huidig[prov_i];
            let prov_doel = set.doel[prov_i];
            let k = voortgang[pi];
            let gem_indices = &v.provincie_gemeenten[pi];
            let mut verschillend = false;
            for &gi in gem_indices {
                let (h, d) = (set.huidig[gi], set.doel[gi]);
                if h != d || snap {
                    let n = if k == 1.0 { d } else { meng(set.kleur_van[gi], d, k) };
                    set.huidig[gi] = n;
                }
                if set.huidig[gi] != prov_huidig || set.doel[gi] != prov_doel {
                    verschillend = true;
                }
            }
            if verschillend {
                if set.provincies[pi].2.gemeenten_groep.is_none() {
                    let ouder_groep = set.provincies[pi].1;
                    let subgroep = commands
                        .spawn((ChildOf(ouder_groep), Transform::default(), Visibility::Inherited, set.laag.clone()))
                        .id();
                    for &gi in gem_indices {
                        let mat = materiaal(&mut materialen, false);
                        if let Some(mut m) = materialen.get_mut(&mat) {
                            m.base_color = set.huidig[gi].with_alpha(1.0).into();
                        }
                        // Elk vlak ligt een paar centimeter anders: op gelijke hoogte beslist de
                        // tekenvolgorde welke kleur een naad krijgt, en die wisselt per beeld.
                        let y = 0.001 + gi as f32 * 0.00002;
                        commands.spawn((
                            ChildOf(subgroep),
                            Mesh3d(v.boven[gi].clone()),
                            MeshMaterial3d(mat.clone()),
                            Transform::from_xyz(0.0, y, 0.0),
                            set.laag.clone(),
                        ));
                        set.vlakken[gi] = Some(mat);
                    }
                    set.provincies[pi].2.gemeenten_groep = Some(subgroep);
                    set.provincies[pi].2.per_gemeente_actief = true;
                    if let Ok((_, mut z)) = groepen.get_mut(set.provincies[pi].2.boven_entiteit) {
                        z.set_if_neq(Visibility::Hidden);
                    }
                } else {
                    if !set.provincies[pi].2.per_gemeente_actief {
                        set.provincies[pi].2.per_gemeente_actief = true;
                        if let Ok((_, mut z)) = groepen.get_mut(set.provincies[pi].2.boven_entiteit) {
                            z.set_if_neq(Visibility::Hidden);
                        }
                        if let Some(sub) = set.provincies[pi].2.gemeenten_groep
                            && let Ok((_, mut z)) = groepen.get_mut(sub)
                        {
                            z.set_if_neq(Visibility::Inherited);
                        }
                    }
                    for &gi in gem_indices {
                        if let Some(mat) = &set.vlakken[gi] {
                            zet_kleur(&mut materialen, mat, set.huidig[gi]);
                        }
                    }
                }
            } else if set.provincies[pi].2.per_gemeente_actief {
                set.provincies[pi].2.per_gemeente_actief = false;
                if let Ok((_, mut z)) = groepen.get_mut(set.provincies[pi].2.boven_entiteit) {
                    z.set_if_neq(Visibility::Inherited);
                }
                if let Some(sub) = set.provincies[pi].2.gemeenten_groep
                    && let Ok((_, mut z)) = groepen.get_mut(sub)
                {
                    z.set_if_neq(Visibility::Hidden);
                }
            }
        }
        // de buurlanden komen op zodra een Provincie in beeld staat
        let stap = if snap { 1.0 } else { dt * tempo / LIFT_DUUR };
        let buren = if focus.is_some() { (set.buren_stand + stap).min(1.0) } else { (set.buren_stand - stap).max(0.0) };
        if buren != set.buren_stand || grens_anders || snap {
            set.buren_stand = buren;
            let land = eindkleur(None, true, stijl);
            for (mat, c) in set.buren.iter().zip([land, randkleur(land, stijl)]) {
                if let Some(mut m) = materialen.get_mut(mat) {
                    m.base_color = c.with_alpha(BUREN_DEKKING * vloei(buren)).into();
                }
            }
        }
        for (i, (p, groep, mat)) in set.provincies.iter().enumerate() {
            let (p, groep) = (*p, *groep);
            let lift = if focus == Some(p) {
                set.lift_van[i] + (LIFT - set.lift_van[i]) * vloei((set.lift_tijd - 0.18) / 0.82)
            } else {
                set.lift_van[i] * (1.0 - vloei(set.lift_tijd / 0.78))
            };
            if set.lift[i] != lift {
                set.lift[i] = lift;
                if let Ok((mut t, _)) = groepen.get_mut(groep) {
                    t.translation.y = lift;
                }
                if let Some(mut m) = materialen.get_mut(&mat.groeven) {
                    m.base_color.set_alpha(GROEF_DEKKING * lift / LIFT);
                }
                let (schaduw, materiaal) = &set.schaduwen[i];
                if let Ok((mut t, mut z)) = groepen.get_mut(*schaduw)
                    && let Some(mut mat) = materialen.get_mut(materiaal)
                {
                    *z = if lift > 0.0 { Visibility::Inherited } else { Visibility::Hidden };
                    v.schaduwen[i].verplaats(&mut t, &mut mat, lift);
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
    mut sets: Query<&mut Kaartset>,
    kinderen: Query<&Children>,
    mut delen: Query<(&Kaartdeel, Option<&mut BackgroundColor>, Option<&mut TextColor>, Option<&zetels::Start>)>,
    mut schaduwen: Query<&mut BackgroundGradient>,
) {
    for mut set in &mut sets {
        let set = &mut *set;
        let totaal = set.stoelen.totaal();
        let stoel_loopt = totaal > 0 && set.stoel_tijd < 5.0;
        let opbouw_loopt = set.opbouw.is_some();
        let nu = (set.dekking, set.bijschrift, set.label_dekking, totaal, stoel_loopt || opbouw_loopt);
        if !set.vervaag_vuil && !stoel_loopt && !opbouw_loopt && set.vervaag_stand == Some(nu) {
            continue;
        }
        set.vervaag_stand = Some(nu);
        set.vervaag_vuil = false;
        let label_dekking = set.label_dekking;
        let set_dekking = set.dekking;
        let bijschrift = set.bijschrift;
        let stoel_tijd = set.stoel_tijd;
        if let Ok(mut schaduw) = schaduwen.get_mut(set.schaduw_tekst) {
            let dekking = label_dekking * set_dekking * bijschrift;
            if totaal > 0 && dekking > 0.0 {
                let inkt = Color::srgb_u8(7, 21, 46);
                let verloop = crate::blokken::Verloopdeel {
                    hoek: std::f32::consts::PI,
                    kleuren: vec![(inkt.with_alpha(0.0), 0.0), (inkt.with_alpha(0.78), 42.0), (inkt.with_alpha(0.94), 100.0)],
                };
                schaduw.set_if_neq(verloop.bij(dekking));
            } else if !schaduw.0.is_empty() {
                schaduw.0.clear();
            }
        }
        let kop = kinderen.iter_descendants(set.legenda_rij).map(|e| (e, label_dekking));
        let labels = set.labels.iter().flat_map(|l| kinderen.iter_descendants(l.knoop).map(move |e| {
            let resultaat = e == l.waarde || e == l.rij.partij || e == l.rij.kleur;
            (e, label_dekking * if resultaat { l.rij.dekking } else { 1.0 })
        }));
        for (e, alpha) in kop.chain(labels) {
            let Ok((deel, achter, tekst, start)) = delen.get_mut(e) else { continue };
            let alpha = alpha * start.map_or(1.0, |s| vloei((stoel_tijd - s.0) / 0.32));
            let kleur = deel.0.with_alpha(deel.0.alpha() * set_dekking * bijschrift * alpha);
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
    fonts: Res<Assets<Font>>,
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
        if !vol && set.alles_verborgen && !standen.is_changed() && !profiel.is_changed() {
            continue;
        }
        let kaartstand = set.laatste_kaartstand.filter(|_| vol);
        if standen.is_changed() || profiel.is_changed() || !set.bezet_geldig {
            set.bezet = if vol && (set.labels_aan || set.gewenste_legenda.is_some()) {
                crate::graphic::zichtbare_plekken(stand, set.bron, &profiel.0)
            } else {
                Vec::new()
            };
            set.bezet_geldig = vol && (set.labels_aan || set.gewenste_legenda.is_some());
        }
        let bezet = &set.bezet;
        // Tijdens een rit verdwijnen de oude namen eerst. De nieuwe verschijnen
        // pas als de camera afremt. Een knip zet de hele compositie direct goed.
        let vertrek = set.rit_tijd < VERTREK;
        let focus = if vertrek { set.vorige_focus } else { set.focus };
        set.label_dekking = if vertrek {
            set.vertrek_dekking * (1.0 - vloei(set.rit_tijd / VERTREK))
        } else {
            vloei((set.rit_tijd - 0.86) / 0.14)
        };
        let nl = kaart::standpunten()[0].stand;
        let opmaak = if vertrek {
            set.opmaak
        } else if !bezet.is_empty() || set.bron == Bron::Videowand {
            Opmaak::OpKaart
        } else if focus.is_some() {
            Opmaak::OnderProvincie
        } else if kaartstand.is_some_and(|s| {
            Vec3::from(s.positie).distance(Vec3::from(nl.positie)) < 80.0
                && (s.draai - nl.draai).abs() < 0.01 && (s.helling - nl.helling).abs() < 0.01
                && (s.beeldhoek - nl.beeldhoek).abs() < 0.01
                && bijschrift::past_naast(&s)
        }) {
            Opmaak::NaastLand
        } else {
            Opmaak::OpKaart
        };
        let naast = opmaak == Opmaak::NaastLand;
        let kolommen = naast && set.grootste && set.labels_aan;
        let wissel = opmaak != set.opmaak;
        let nieuwe_stijl = set.stijl.as_ref() != Some(&stand.stijl);
        if nieuwe_stijl || wissel {
            set.opmaak = opmaak;
            set.stijl = Some(stand.stijl.clone());
            let stijl = &stand.stijl;
            let vrij = opmaak != Opmaak::OpKaart && gedeeld::sjabloon::luminantie(stijl.kaart.zee) < 0.05;
            let [naam_letter, waarde_letter] = labelletters(stijl);
            let (naam, waarde) = match opmaak {
                Opmaak::OpKaart => (naam_letter, waarde_letter),
                Opmaak::NaastLand => (waarde_letter, waarde_letter.max(24.0)),
                Opmaak::OnderProvincie => (naam_letter.max(30.0), waarde_letter.max(24.0)),
            };
            let naam_font = if opmaak != Opmaak::OpKaart { &stijl.lettertypes.tekst } else { &stijl.lettertypes.kop };
            for label in &set.labels {
                if let Ok(mut v) = delen.get_mut(label.plaatje) {
                    v.0 = if vrij { Color::NONE } else { labelvlak(stijl) };
                }
                if let Ok((mut vlak, _)) = knopen.get_mut(label.plaatje) {
                    vlak.width = if naast { Val::Px(bijschrift::BREEDTE) } else { Val::Auto };
                    vlak.height = if naast { Val::Px(52.0) } else { Val::Auto };
                    vlak.flex_direction = if opmaak == Opmaak::OpKaart { FlexDirection::Column } else { FlexDirection::Row };
                    vlak.column_gap = Val::Px(18.0);
                    vlak.padding = if naast { UiRect::default() } else { UiRect::axes(Val::Px(LABEL_RUIMTE.0), Val::Px(LABEL_RUIMTE.1)) };
                }
                commands.entity(label.naam).insert(if naast { bijschrift::cel(0.0) } else { Node::default() });
                commands.entity(label.waarde).insert(if naast { bijschrift::rechts() } else { Node::default() });
                let cijfertint = match opmaak {
                    Opmaak::OpKaart => stijl.kleuren.accent,
                    Opmaak::OnderProvincie => stijl.kleuren.tekst,
                    Opmaak::NaastLand => stijl.kleuren.hoofd,
                };
                for (e, letter, grootte, kleur) in [
                    (label.naam, naam_font, naam, stijl.kleuren.hoofd),
                    (label.rij.partij, &stijl.lettertypes.tekst, waarde_letter, stijl.kleuren.hoofd),
                    (label.waarde, if opmaak == Opmaak::OnderProvincie { naam_font } else { &stijl.lettertypes.cijfers }, waarde, cijfertint),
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

        let detail = focus.filter(|_| opmaak == Opmaak::OnderProvincie && set.grootste && set.labels_aan && vol);
        if standen.is_changed() || wissel || nieuwe_stijl || detail != set.stoel_provincie {
            let partijen = detail.map(|p| zetels::verdeling(stand, p)).unwrap_or_default();
            let ouder = set.labels.iter().find(|l| Some(l.provincie) == detail).map_or(set.knoop, |l| l.knoop);
            set.stoelen.toon(&mut commands, &mut bestanden, ouder, &stand.stijl, partijen,
                nieuwe_stijl || detail != set.stoel_provincie);
            set.stoel_provincie = detail;
            set.vervaag_vuil = true;
        }
        let totaal = set.stoelen.totaal();

        // de legenda
        let plek = if vertrek { set.legenda.clone() } else { set
            .gewenste_legenda
            .as_ref()
            .filter(|_| vol)
            .and_then(|l| {
                if kolommen {
                    return Some((l.clone(), Plek { x: bijschrift::LINKS as i32, y: bijschrift::BOVEN,
                        breedte: bijschrift::BREEDTE as u32, hoogte: kaartbeeld::LEGENDA_HOOGTE }));
                }
                if opmaak == Opmaak::OnderProvincie {
                    let mut l = l.clone();
                    if set.grootste && !set.gemeenten_leeg {
                        l.titel = "Grootste partij per gemeente".into();
                    }
                    let breedte = l.breedte();
                    return Some((l, Plek { x: (1920 - breedte as i32) / 2, y: if totaal > 0 { 945 } else { 865 },
                        breedte, hoogte: kaartbeeld::LEGENDA_HOOGTE }));
                }
                let plek = match focus {
                    Some(_) => kaartbeeld::legendaplek_bij_provincie(l.breedte(), bezet),
                    None => kaartbeeld::legendaplek(l.breedte(), bezet),
                };
                Some((l.clone(), plek?))
            }) };
        let inhoud_anders = plek != set.legenda;
        if let Some((legenda, _)) = &plek
            && (inhoud_anders || nieuwe_stijl)
        {
            set.vervaag_vuil = true;
            let balk = set.legenda_balk;
            if let Ok((mut node, _)) = knopen.get_mut(balk) {
                node.width = if kolommen { Val::Px(bijschrift::BREEDTE) } else { Val::Auto };
                node.padding = if kolommen { UiRect::default() } else { UiRect::horizontal(Val::Px(24.0)) };
            }
            if kolommen {
                commands.entity(balk).despawn_related::<Children>().insert(Kaartdeel(Color::NONE));
                bijschrift::kop(&mut commands, &mut bestanden, balk, &stand.stijl);
            } else {
                let vrij = opmaak == Opmaak::OnderProvincie && gedeeld::sjabloon::luminantie(stand.stijl.kaart.zee) < 0.05;
                vul_legenda(&mut commands, &mut bestanden, balk, legenda, &stand.stijl, vrij);
            }
        }
        if let Ok((mut node, mut z)) = knopen.get_mut(set.legenda_rij) {
            let links = if kolommen { bijschrift::LINKS } else { 0.0 };
            if node.left != Val::Px(links) {
                node.left = Val::Px(links);
                node.justify_content = if kolommen { JustifyContent::FlexStart } else { JustifyContent::Center };
            }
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
                let gekozen = focus.is_none_or(|f| f == label.provincie);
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
            plekken[i] = Some(match opmaak {
                Opmaak::OpKaart => plek,
                Opmaak::NaastLand => bijschrift::plek(i),
                Opmaak::OnderProvincie => [960.0, if totaal > 0 { 715.0 } else { 786.0 }],
            });
        }
        for (i, (label, plek)) in set.labels.iter_mut().zip(plekken).enumerate() {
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
            let fase = (set.kleur_tijd - set.start[i]) / KLEUR_DUUR;
            let winnaar = set.winnaars.get(&p);
            let uitslag = winnaar.filter(|_| kolommen);
            let partij = uitslag.map(|(sleutel, _)| stand.cijfers.partij(sleutel).map_or(sleutel.as_str(), |p| &p.kort)).unwrap_or("");
            label.rij.dekking = match set.opbouw {
                Some(tijden) if kolommen && winnaar.is_some() => vloei((set.kleur_tijd - tijden[i]) / KLEUR_DUUR),
                _ => 1.0,
            };
            if let Ok(mut kleur) = delen.get_mut(label.rij.kleur) {
                let c = uitslag.and_then(|_| set.kleuren.get(&p)).copied().map_or(Color::NONE, srgb);
                if kleur.0 != c {
                    kleur.0 = c;
                    set.vervaag_vuil = true;
                }
            }
            if let Ok((mut t, f, _)) = teksten.get_mut(label.rij.partij)
                && (standen.is_changed() || wissel || f.is_changed() || (partij.is_empty() != t.0.is_empty()))
            {
                t.set_if_neq(Text::new(bijschrift::partijnaam(partij, &f, &fonts)));
            }
            if wissel || kolommen || fase >= 0.5 || totaal > 0 {
                let inhoud = match uitslag {
                    Some((_, zetels)) => zetels.to_string(),
                    None if totaal > 0 && Some(p) == detail => format!("{totaal} zetels"),
                    None if set.grootste && opmaak == Opmaak::OnderProvincie && tekst.is_some() =>
                        format!("{} {}", tekst.as_deref().unwrap_or_default(),
                            if winnaar.is_some_and(|(_, z)| *z == 1) { "zetel" } else { "zetels" }),
                    None => tekst.clone().unwrap_or_default(),
                };
                if let Ok((mut t, ..)) = teksten.get_mut(label.waarde) && t.0 != inhoud {
                    t.0 = inhoud;
                }
                label.tekst = tekst;
            }
        }
        set.alles_verborgen = !vol && set.legenda.is_none() && set.labels.iter().all(|l| !l.zichtbaar);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn de_andere_provincies_verliezen_hun_partijkleur() {
        let stijl = Kaartstijl::default();
        let rood: Kleur = "#c4122f".parse().unwrap();
        let vol = eindkleur(Some(rood), false, &stijl);
        assert_eq!(vol, lineair(rood), "100% kleurkracht");
        let gedimd = eindkleur(Some(rood), true, &stijl);
        let zee = lineair(stijl.zee);
        let afstand = |a: LinearRgba, b: LinearRgba| (a.red - b.red).abs() + (a.green - b.green).abs() + (a.blue - b.blue).abs();
        assert!(afstand(gedimd, zee) < afstand(vol, zee) * 0.25, "gedimd naar de zee");
        assert_eq!(gedimd, eindkleur(None, true, &stijl), "geen vleug van de uitslag");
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
        assert!(nl[..3].iter().all(|&c| c == lineair(groen)), "heel Nederland: per Provincie");
        assert_eq!(nl.len(), 3 + 12, "en daarna de Provincies zelf");
        assert_eq!(nl[3 + 6], lineair(groen), "de rand van Utrecht");
        assert_eq!(nl[3], eindkleur(None, false, &stijl), "de rand van Groningen, zonder cijfers");
        let utrecht = doelkleuren(&gemeenten, &k, Some(Onderdeel::PV26), &stijl);
        assert_eq!(utrecht[0], lineair(rood), "gemeente met cijfers");
        assert_eq!(utrecht[1], eindkleur(None, false, &stijl), "gemeente nog niet binnen: neutraal");
        assert_eq!(utrecht[2], eindkleur(Some(groen), true, &stijl), "andere Provincie gedimd");
        let nh = doelkleuren(&gemeenten, &k, Some(Onderdeel::PV27), &stijl);
        assert_eq!(nh[2], lineair(groen), "zonder gemeentecijfers de kleur van de Provincie");
    }
}

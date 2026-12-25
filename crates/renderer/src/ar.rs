//! AR in de virtuele studio ([`gedeeld::ar`]): de derde wereld naast de Zaal en de Kaart.
//!
//! Elk beeld (de Ether, en in de rol Voorbeeld ook het Voorbeeld) heeft een eigen studio met een eigen
//! camera, zoals de Kaart. Die tekent het beeld uit het Studiopakket met zijn diepte ([`Plaat`]) en
//! daarin het AR-paneel: een glazen plaat op de tafel met de vormen van de Kaart rechtop. Omdat elk
//! punt van de studio op zijn echte afstand staat, dekt een schouder of glas het paneel vanzelf af.
//!
//! Bij een camera met bewegend beeld ([`feed`]) komt de stand uit de tracking van dat beeld. Is die de
//! camera kwijt, dan verdwijnt het paneel meteen: liever geen AR dan een paneel dat verkeerd staat.
//!
//! De tekst van het paneel is een eigen UI-beeld dat op de plaat ligt.

mod feed;
mod pakket;
mod podium;
mod vormen;

use std::f32::consts::FRAC_PI_2;
use std::path::PathBuf;

use bevy::camera::visibility::{NoFrustumCulling, RenderLayers};
use bevy::camera::{ClearColorConfig, RenderTarget};
use bevy::core_pipeline::tonemapping::{DebandDither, Tonemapping};
use bevy::prelude::*;
use bevy::mesh::MeshVertexBufferLayoutRef;
use bevy::pbr::{MaterialPipeline, MaterialPipelineKey};
use bevy::render::render_resource::{
    AsBindGroup, Extent3d, RenderPipelineDescriptor, SpecializedMeshPipelineError, TextureDimension, TextureFormat,
};
use gedeeld::ar::{Arbeeld, LEDWAND_PX, Ledwand, Paneelregel, Paneeltekst, Trackingmelding, Trackingstand};
use gedeeld::camera::Camerastand;
use gedeeld::kaart::{DIKTE, LIFT, Wereld, indeling, naar_kaart};
use gedeeld::onderdeel::Onderdeel;
use gedeeld::sjabloon::Stijl;
use gedeeld::{Kleur, Rol, Uitzendmodus};

use crate::Rolinfo;
use crate::beeld::{Kaartklok, OvervloeiStand, SPRONG_AAN};
use crate::bestanden::Bestanden;
use crate::blokken::beeld_deel;
use crate::camera::Cameraplekken;
use crate::graphic::Bron;
use crate::kaart::{eindkleur, provincievormen, randkleur, srgb, tekst};
use crate::volging::Standen;

const LAAG_ETHER: usize = 14;
const LAAG_KLAAR: usize = 15;
/// Zoveel beelden tekent een nieuwe studio mee zonder dat je haar ziet.
const WARM: u8 = 20;

/// Hoe hoog het paneel is ten opzichte van zijn breedte.
const VERHOUDING: f32 = 1.12;
/// Het paneel in UI-pixels: zo breed is het ontwerp van de tekst.
const PANEEL_PX: f32 = 920.0;
/// Hoeveel echte pixels de tekst per UI-pixel krijgt.
const SCHERPTE: f32 = 1.5;
/// Hoe dicht de kleur van het glas is: de rest is de studio erachter.
const GLASTINT: f32 = 0.62;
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
            .insert(SHADER.id(), Shader::from_wesl(include_str!("ar/studiobeeld.wesl"), "uitslagavond_renderer/studiobeeld.wesl"))
            .expect("ingebouwde studioplaat");
        app.add_plugins(MaterialPlugin::<Studiobeeld>::default())
            .insert_resource(Studiobron { map: self.studio.clone(), ..default() })
            .init_resource::<Trackinguitgang>()
            .add_systems(Update, (laad_studio, bouw_ar, speel_camera, werk_ledwand_bij).chain())
            .add_systems(
                PostUpdate,
                werk_ar_bij.after(crate::camera::ZetCamera).before(TransformSystems::Propagate).before(bevy::ui::UiSystems::Prepare),
            );
    }
}

const SHADER: Handle<Shader> = bevy::asset::uuid_handle!("5b0c5a4e-0f0a-4a56-9d0c-7a4c1c1f9a53");

/// Wat een vlak met het studiobeeld doet.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Rol3d {
    /// De studio zelf, met zijn diepte.
    Achtergrond,
    /// Het glas van het paneel, met de studio er wazig achter.
    Glas,
    /// De spiegeling van het paneel in de tafel; `beeld` is dan het spiegelbeeld.
    Spiegeling,
}

/// Of de studio in een proef is opgewarmd en alle platen van het pakket geladen zijn.
#[cfg(test)]
pub(crate) fn studio_gereed(world: &mut World) -> bool {
    let geladen = world.get_resource::<Studiobron>().is_some_and(|b| {
        b.pakket.is_some() && !b.platen.is_empty() && b.platen.iter().all(Option::is_some)
    });
    if !geladen {
        return false;
    }
    let mut q = world.query::<&Arset>();
    let mut gezien = false;
    for set in q.iter(world) {
        gezien = true;
        if set.warm < WARM {
            return false;
        }
    }
    gezien
}

/// Het beeld van de studio vanaf een camerastand, of een videobeeld.
#[derive(Asset, TypePath, AsBindGroup, Clone, Debug, PartialEq)]
#[bind_group_data(Rol3d)]
struct Studiobeeld {
    #[uniform(0)]
    rechts: Vec4,
    #[uniform(0)]
    op: Vec4,
    #[uniform(0)]
    vooruit: Vec4,
    #[uniform(0)]
    glas: Vec4,
    #[uniform(0)]
    soort: Vec4,
    #[uniform(0)]
    sprong: Vec4,
    #[texture(1)]
    #[sampler(2)]
    beeld: Handle<Image>,
    #[texture(3, sample_type = "u_int")]
    diepte: Handle<Image>,
    #[texture(4)]
    kleur: Handle<Image>,
    rol: Rol3d,
}

impl From<&Studiobeeld> for Rol3d {
    fn from(b: &Studiobeeld) -> Self {
        b.rol
    }
}

impl Material for Studiobeeld {
    fn fragment_shader() -> bevy::shader::ShaderRef {
        bevy::shader::ShaderRef::Handle(SHADER)
    }

    fn alpha_mode(&self) -> AlphaMode {
        match self.rol {
            Rol3d::Achtergrond => AlphaMode::Opaque,
            Rol3d::Glas => AlphaMode::Blend,
            Rol3d::Spiegeling => AlphaMode::Premultiplied,
        }
    }

    fn depth_bias(&self) -> f32 {
        if self.rol == Rol3d::Spiegeling { -5.0 } else { 0.0 }
    }

    fn enable_shadows() -> bool {
        false
    }

    fn enable_prepass() -> bool {
        false
    }

    fn specialize(
        _: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        if let Some(fragment) = &mut descriptor.fragment {
            fragment.entry_point = Some(
                match key.bind_group_data {
                    Rol3d::Achtergrond => "achtergrond",
                    Rol3d::Glas => "glas",
                    Rol3d::Spiegeling => "spiegeling",
                }
                .into(),
            );
        }
        Ok(())
    }
}

/// Waar de Renderer zijn tracking meldt; leeg zonder server.
#[derive(Resource, Default)]
pub struct Trackinguitgang(pub Option<gedeeld::volger::Trackingzender>);

#[derive(Resource, Default)]
struct Studiobron {
    map: Option<PathBuf>,
    pakket: Option<pakket::Pakket>,
    podium: podium::Bestand,
    lader: Option<pakket::Lader>,
    /// Per camerastand van het pakket de plaat, zodra die binnen is.
    platen: Vec<Option<Handle<Studiobeeld>>>,
    /// De camera's met bewegend beeld die nu draaien: die van de Ether, en die klaarstaat.
    feeds: Vec<Lopend>,
    /// Camera's waarvan de bestanden niet te lezen zijn.
    kapot: Vec<u16>,
    gemeld: (Option<Trackingmelding>, f32),
}

/// Een camera met bewegend beeld die draait.
struct Lopend {
    feed: feed::Feed,
    /// Het laatste videobeeld en de camera die erbij hoort, vanaf het eerste beeld.
    video: Option<Handle<Studiobeeld>>,
    meting: Option<tracking::Meting>,
    /// Hoe lang niemand hem nodig heeft, in seconden.
    ongebruikt: f32,
}

impl Studiobron {
    fn lopend(&self, nummer: u16) -> Option<&Lopend> {
        self.feeds.iter().find(|l| l.feed.nummer == nummer)
    }

    /// De camerastand van het pakket waar deze camera staat: een camera in de studio gaat niet van
    /// zijn plek.
    fn bij(&self, stand: &Camerastand) -> Option<(usize, &pakket::Pakketstand)> {
        let afstand = |s: &pakket::Pakketstand| Vec3::from(s.stand.positie).distance_squared(Vec3::from(stand.positie));
        self.pakket.as_ref()?.standen.iter().enumerate().min_by(|a, b| afstand(a.1).total_cmp(&afstand(b.1)))
    }

    fn plek(&self) -> pakket::Plek {
        self.pakket.as_ref().map_or(pakket::Plek { positie: [0.0; 3], breedte: 0.9, voor: 0.6 }, |p| p.plek)
    }
}

fn draaiing(stand: &Camerastand, kanteling: f32) -> Quat {
    crate::camera::transform(stand).rotation * Quat::from_rotation_z(kanteling)
}

/// Begint met laden zodra de Stand een studio heeft, en maakt van elk beeld een plaat.
fn laad_studio(
    tijd: Res<Time>,
    standen: Res<Standen>,
    mut bron: ResMut<Studiobron>,
    mut beelden: ResMut<Assets<Image>>,
    mut platen: ResMut<Assets<Studiobeeld>>,
) {
    if bron.pakket.is_none() {
        let gevraagd = standen.huidig.as_ref().is_some_and(|s| s.stand.studio.is_some() && s.stand.uitzendmodus == Uitzendmodus::ProvincialeStaten);
        let Some(map) = bron.map.clone().filter(|_| gevraagd) else { return };
        match pakket::lees(&map) {
            Ok(p) => {
                bron.podium = podium::Bestand::open(&map);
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
    bron.podium.ververs(tijd.delta_secs());
    let binnen = bron.lader.as_ref().map(pakket::Lader::binnen).unwrap_or_default();
    for b in binnen {
        let p = bron.pakket.as_ref().expect("net gecontroleerd");
        let s = &p.standen[b.index];
        let r = draaiing(&s.stand, s.kanteling);
        let half = (s.stand.beeldhoek / 2.0).tan() * s.overscan;
        let verhouding = b.beeld.width() as f32 / b.beeld.height() as f32;
        let geen_kleur = beelden.add(leeg_beeld(TextureFormat::Rg8Unorm));
        let plaat = platen.add(Studiobeeld {
            rechts: (r * Vec3::X).extend(half * verhouding),
            op: (r * Vec3::Y).extend(half),
            vooruit: (r * Vec3::NEG_Z).extend(p.diepte_stap_m),
            beeld: beelden.add(b.beeld),
            diepte: beelden.add(b.diepte),
            kleur: geen_kleur,
            glas: Vec4::ZERO,
            soort: Vec4::ZERO,
            sprong: Vec4::ZERO,
            rol: Rol3d::Achtergrond,
        });
        bron.platen[b.index] = Some(plaat);
        info!("studiocamera {} van {} geladen", b.index + 1, bron.platen.len());
    }
}

/// Eén pixel van nul: voor een textuur die een vlak niet gebruikt.
fn leeg_beeld(formaat: TextureFormat) -> Image {
    let bytes = formaat.block_copy_size(None).expect("eenvoudig formaat") as usize;
    Image::new(Extent3d::default(), TextureDimension::D2, vec![0; bytes], formaat, bevy::asset::RenderAssetUsages::RENDER_WORLD)
}

/// Start de camera's die in beeld zijn of klaarstaan, en zet elk nieuw videobeeld klaar met zijn
/// stand. Een camera die klaarstaat loopt ook in de Ether al mee, zodat hij er bij Take meteen is.
#[expect(clippy::too_many_arguments, reason = "een Bevy-systeem krijgt elke Query en Resource als eigen parameter")]
fn speel_camera(
    tijd: Res<Time>,
    standen: Res<Standen>,
    rolinfo: Res<Rolinfo>,
    plekken: Res<Cameraplekken>,
    uitgang: Res<Trackinguitgang>,
    mut bron: ResMut<Studiobron>,
    mut beelden: ResMut<Assets<Image>>,
    mut platen: ResMut<Assets<Studiobeeld>>,
) {
    if rolinfo.rol == Rol::Videowand {
        return;
    }
    let bron = &mut *bron;
    let ps = standen.huidig.as_ref().is_some_and(|s| s.stand.uitzendmodus == Uitzendmodus::ProvincialeStaten);
    let nodig = [plekken.ether, plekken.voorbeeld].map(|p| p.filter(|p| ps && p.wereld == Wereld::Studio).and_then(|p| p.feed));
    for l in &mut bron.feeds {
        l.ongebruikt = if nodig.contains(&Some(l.feed.nummer)) { 0.0 } else { l.ongebruikt + tijd.delta_secs() };
    }
    bron.feeds.retain(|l| l.ongebruikt < 3.0);
    for nummer in nodig.into_iter().flatten() {
        if bron.lopend(nummer).is_some() || bron.kapot.contains(&nummer) {
            continue;
        }
        let (Some(map), Some(p)) = (&bron.map, &bron.pakket) else { continue };
        let Some(c) = p.cameras.iter().find(|c| c.nummer == nummer) else { continue };
        match c.referenties.iter().map(|r| pakket::lees_referentie(map, p, r)).collect::<Result<Vec<_>, _>>() {
            Ok(referenties) => {
                let opstelling = if c.rijdt { tracking::Opstelling::Rijdt } else { tracking::Opstelling::Statief };
                let feed = feed::Feed::start(nummer, &map.join(&c.video), c.fps, referenties, opstelling);
                bron.feeds.push(Lopend { feed, video: None, meting: None, ongebruikt: 0.0 });
            }
            Err(e) => {
                error!("camera {nummer}: {e}");
                bron.kapot.push(nummer);
            }
        }
    }
    for l in &mut bron.feeds {
        let Some(b) = l.feed.nieuwste() else { continue };
        let vlak = |data: Vec<u8>, deel: usize, formaat| {
            let maat = Extent3d { width: (feed::BREEDTE / deel) as u32, height: (feed::HOOGTE / deel) as u32, depth_or_array_layers: 1 };
            let mut i = Image::new(maat, TextureDimension::D2, data, formaat, bevy::asset::RenderAssetUsages::RENDER_WORLD);
            i.sampler = bevy::image::ImageSampler::linear();
            i
        };
        let helder = beelden.add(vlak(b.helder, 1, TextureFormat::R8Unorm));
        let kleur = beelden.add(vlak(b.kleur, 2, TextureFormat::Rg8Unorm));
        if let Some(mut v) = l.video.as_ref().and_then(|v| platen.get_mut(v)) {
            (v.beeld, v.kleur) = (helder, kleur);
        } else {
            l.video = Some(platen.add(Studiobeeld {
                rechts: Vec4::ZERO,
                op: Vec4::ZERO,
                vooruit: Vec4::ZERO,
                glas: Vec4::ZERO,
                soort: Vec4::X,
                sprong: Vec4::ZERO,
                beeld: helder,
                diepte: beelden.add(leeg_beeld(TextureFormat::R16Uint)),
                kleur,
                rol: Rol3d::Achtergrond,
            }));
        }
        l.meting = Some(b.meting);
    }

    // de status van de camera in de Ether, vanaf het eerste beeld
    let melding = nodig[0].and_then(|n| bron.lopend(n)).and_then(|l| {
        let m = l.meting?;
        Some(Trackingmelding {
            camera: l.feed.nummer,
            stand: match m.status {
                tracking::Status::Vast => Trackingstand::Vast,
                tracking::Status::Onzeker => Trackingstand::Onzeker,
                tracking::Status::Kwijt => Trackingstand::Kwijt,
            },
            punten: m.punten as u16,
        })
    });
    bron.gemeld.1 += tijd.delta_secs();
    let stand_anders = melding.map(|m| (m.camera, m.stand)) != bron.gemeld.0.map(|m| (m.camera, m.stand));
    if (stand_anders || (bron.gemeld.1 > 1.0 && melding != bron.gemeld.0))
        && let Some(z) = &uitgang.0
    {
        z.stuur(melding);
        bron.gemeld = (melding, 0.0);
    }
}

/// De camera die de tracking vond, als stand van een Bevy-camera.
fn gevonden(m: &tracking::Meting) -> (Transform, f32) {
    let k = &m.kijk;
    let r = Mat3::from_cols(k.draaiing.x_axis.as_vec3(), k.draaiing.y_axis.as_vec3(), k.draaiing.z_axis.as_vec3());
    (Transform::from_translation(k.positie.as_vec3()).with_rotation(Quat::from_mat3(&r)), 2.0 * k.half.atan() as f32)
}

// ======================= de ledwand =======================

/// Het beeld op de ledwand van de studio, voor alle beelden samen.
#[derive(Resource)]
struct Ledbeeld {
    camera: Entity,
    wortel: Entity,
    getoond: Vec<gedeeld::sjabloon::IngevuldBlok>,
    logos: usize,
    /// Aantal resterende beelden dat `camera` moet tekenen om de UI-textuur te verversen.
    tekenen: u8,
}

fn werk_ledwand_bij(
    mut commands: Commands,
    standen: Res<Standen>,
    mut bestanden: ResMut<Bestanden>,
    beelden: Res<Assets<Image>>,
    led: Option<ResMut<Ledbeeld>>,
    mut cameras: Query<&mut Camera>,
    wachtend: Query<&crate::blokken::WachtOpBeeld>,
) {
    let (Some(mut led), Some(stand)) = (led, standen.huidig.as_ref().map(|s| &s.stand)) else { return };
    let aan = stand.studio.as_ref().is_some_and(|s| s.ledwand_aan) && stand.uitzendmodus == Uitzendmodus::ProvincialeStaten;
    if !aan {
        if let Ok(mut c) = cameras.get_mut(led.camera)
            && c.is_active
        {
            c.is_active = false;
        }
        return;
    }
    if bestanden.is_changed() {
        led.tekenen = led.tekenen.max(4);
    }
    // een logo dat later binnenkomt: opnieuw opbouwen
    let binnen = if standen.is_changed() || led.is_added() || bestanden.is_changed() {
        wachtend.iter().filter(|w| bestanden.beeld(&w.0).is_some()).count()
    } else {
        0
    };
    if standen.is_changed() || led.is_added() || binnen > 0 {
        let blokken = stand.ledwandblokken();
        if blokken != led.getoond || binnen > 0 {
            commands.entity(led.wortel).despawn_related::<Children>();
            for (i, blok) in blokken.iter().enumerate() {
                crate::blokken::bouw_blok(&mut commands, &mut bestanden, &beelden, led.wortel, i, blok, 1.0);
            }
            led.logos = binnen;
            led.getoond = blokken;
            // geef Groei, Krimp en lettertype-upload voldoende beelden om op de textuur te landen
            led.tekenen = 6;
        }
    }
    let actief = led.tekenen > 0;
    if led.tekenen > 0 {
        led.tekenen -= 1;
    }
    if let Ok(mut c) = cameras.get_mut(led.camera)
        && c.is_active != actief
    {
        c.is_active = actief;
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
    vlucht: Entity,
    /// Het studiobeeld waar bij de sprong de scherven overheen schuiven, en wat `achter` nu toont.
    achter_sprong: Handle<Studiobeeld>,
    achter_nu: Option<Handle<Studiobeeld>>,
    /// Hoeveel beelden er al getekend zijn, tot [`WARM`].
    warm: u8,
    /// Waar het paneel in de studio staat.
    paneelplek: Transform,
    /// De laatste camera op de Kaart met de Provincie die dan omhoog staat: daar vliegt het land heen,
    /// of vandaan.
    kaartcamera: Option<(Camerastand, Option<Onderdeel>)>,
    paneel: Entity,
    /// Het glas met zijn lijst, schaduw en tekst.
    plaat_delen: Entity,
    land: Entity,
    podium: Podium,
    /// De lijst van het paneel, met de dekking van elke lat.
    lijst: Vec<(Handle<StandardMaterial>, f32)>,
    glas: Handle<Studiobeeld>,
    /// Het beeld waar het glas nu doorheen kijkt.
    achter_glas: Option<Handle<Studiobeeld>>,
    spiegelcamera: Entity,
    spiegeling: Entity,
    spiegelbeeld: Handle<Studiobeeld>,
    ledwand: Option<Entity>,
    /// Bij bewegend beeld: of het paneel al naar deze camera gedraaid is.
    gericht: bool,
    schaduw: Handle<StandardMaterial>,
    provincies: Vec<Paneelprovincie>,
    tekst_camera: Entity,
    tekst_wortel: Entity,
    tekst_materiaal: Handle<StandardMaterial>,
    /// Aantal resterende beelden dat `tekst_camera` moet tekenen om `tekstbeeld` bij te werken.
    tekst_tekenen: u8,
    /// Gecachete provinciekleuren van dit AR-beeld, alleen herberekend bij een nieuwe Stand of een ander beeld.
    provincie_kleuren: std::collections::BTreeMap<Onderdeel, Kleur>,
    provincie_kleuren_van: Option<Arbeeld>,
    zichtbaar: bool,
    snede: Option<u32>,
    /// Wat er op het paneel staat, hoe ver de plaat omhoog is en hoe lang de inhoud er al staat.
    getoond: Option<Arbeeld>,
    plaat: f32,
    tijd: f32,
    weg: f32,
    gebouwd: Option<(Paneeltekst, Stijl, usize, vormen::Vormen)>,
    /// Het vlak met de blokken bij een beeld zonder land.
    vormvlak: Entity,
    kubus: Handle<Mesh>,
    blokken: Vec<Entity>,
    laag: RenderLayers,
}

/// Het Podiumbeeld, in plaats van het paneel.
struct Podium {
    /// Of de camera in beeld hem toont.
    aan: bool,
    wortel: Entity,
    kop: Entity,
    staven: Vec<Staaf>,
    /// Het scherm voor de tafel en de latten eromheen.
    scherm: [(Entity, Handle<StandardMaterial>); 5],
    /// Het getal bij de streep van de Meerderheid.
    grens: Entity,
    /// De indeling waarmee dit gebouwd is, en waar de camera staat.
    versie: u32,
    camera: Vec3,
}

struct Staaf {
    groep: Entity,
    romp: Entity,
    label: Entity,
    vlek: Entity,
    kleur: Handle<StandardMaterial>,
    schaduw: Handle<StandardMaterial>,
    hoogte: f32,
    /// De breedte en de cel waarmee zijn vormen gemaakt zijn.
    vorm: Option<f32>,
}

/// Zo ver loopt alles op het podium door onder het hout, zodat het daaruit omhoog kan komen.
const ONDER_HOUT: f32 = 1.3;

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
    mut platen: ResMut<Assets<Studiobeeld>>,
    led: Option<Res<Ledbeeld>>,
    mut ledtextuur: Local<Option<Handle<Image>>>,
    mut vormen: Local<Vec<(Onderdeel, [Handle<Mesh>; 4])>>,
    mut gedeeld_vlek: Local<Option<Handle<Image>>>,
    mut gedeeld_leeg: Local<Option<[Handle<Image>; 3]>>,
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
        // wat de spiegeling in de tafel niet mag zien, staat op een eigen laag
        let alleen_camera = RenderLayers::layer(laag + 2);
        let laag = RenderLayers::layer(laag);
        let doel = beelden.add(Image::new_target_texture(breedte, hoogte, TextureFormat::Rgba8UnormSrgb, None));
        let camera = commands
            .spawn((
                Camera3d::default(),
                Camera { order: if van == Bron::Ether { -4 } else { -3 }, clear_color: ClearColorConfig::Custom(Color::srgb_u8(6, 9, 20)), is_active: false, ..default() },
                RenderTarget::from(doel.clone()),
                Tonemapping::None,
                DebandDither::Disabled,
                Msaa::Sample4,
                laag.union(&alleen_camera),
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
            .spawn((ChildOf(camera), Mesh3d(meshes.add(Rectangle::new(40.0, 40.0))), Transform::from_xyz(0.0, 0.0, -5.0), NoFrustumCulling, alleen_camera.clone(), Visibility::Hidden))
            .id();

        let plek = bron.plek();
        let (b, h) = (plek.breedte, plek.breedte * VERHOUDING);
        // bij de sprong naar de Kaart hangt het paneel aan de camera, anders staat het in de studio
        let vlucht = commands.spawn((Transform::default(), Visibility::default())).id();
        let paneel = commands.spawn((ChildOf(vlucht), Transform::from_translation(plek.positie.into()), Visibility::Hidden, laag.clone())).id();
        let plaat_delen = commands.spawn((ChildOf(paneel), Transform::default(), Visibility::default())).id();
        let licht = Color::srgb_u8(214, 226, 255);
        let mut lijst = Vec::new();
        let mut deel = |commands: &mut Commands, maat: Vec3, plek: Vec3, kleur: Color| {
            let mat = effen(&mut materialen, kleur, AlphaMode::Blend);
            lijst.push((mat.clone(), kleur.alpha()));
            commands.spawn((ChildOf(plaat_delen), Mesh3d(meshes.add(Cuboid::from_size(maat))), MeshMaterial3d(mat), Transform::from_translation(plek), laag.clone()));
        };
        let dik = 0.006;
        for (maat, plek, dekking) in [
            (Vec3::new(b, dik, 0.016), Vec3::new(0.0, h, 0.0), 0.95),
            (Vec3::new(b, dik, 0.016), Vec3::new(0.0, dik / 2.0, 0.0), 0.55),
            (Vec3::new(dik, h, 0.016), Vec3::new(-b / 2.0, h / 2.0, 0.0), 0.6),
            (Vec3::new(dik, h, 0.016), Vec3::new(b / 2.0, h / 2.0, 0.0), 0.6),
        ] {
            deel(&mut commands, maat, plek, licht.with_alpha(dekking));
        }
        let [leeg_rgba, leeg_diepte, leeg_rg] = gedeeld_leeg.get_or_insert_with(|| {
            [
                beelden.add(leeg_beeld(TextureFormat::Rgba8UnormSrgb)),
                beelden.add(leeg_beeld(TextureFormat::R16Uint)),
                beelden.add(leeg_beeld(TextureFormat::Rg8Unorm)),
            ]
        }).clone();
        let leeg = |rol| Studiobeeld {
            rechts: Vec4::ZERO,
            op: Vec4::ZERO,
            vooruit: Vec4::ZERO,
            glas: Vec4::ZERO,
            soort: Vec4::ZERO,
            sprong: Vec4::ZERO,
            beeld: leeg_rgba.clone(),
            diepte: leeg_diepte.clone(),
            kleur: leeg_rg.clone(),
            rol,
        };
        let glas = platen.add(leeg(Rol3d::Glas));
        commands.spawn((
            ChildOf(plaat_delen),
            Mesh3d(meshes.add(Rectangle::new(b, h))),
            MeshMaterial3d(glas.clone()),
            Transform::from_xyz(0.0, h / 2.0, -0.004),
            laag.clone(),
        ));
        // het spiegelbeeld: dezelfde scène, bekeken door een camera die onder de tafel gespiegeld is
        let spiegeldoel = beelden.add(Image::new_target_texture(breedte / 2, hoogte / 2, TextureFormat::Rgba8UnormSrgb, None));
        let spiegelcamera = commands
            .spawn((
                Camera3d::default(),
                Camera { order: if van == Bron::Ether { -8 } else { -7 }, clear_color: ClearColorConfig::Custom(Color::NONE), is_active: false, ..default() },
                RenderTarget::from(spiegeldoel.clone()),
                Tonemapping::None,
                DebandDither::Disabled,
                Msaa::Off,
                laag.clone(),
                Transform::default(),
                Projection::Perspective(PerspectiveProjection { near: 0.1, far: 100.0, ..default() }),
            ))
            .id();
        let spiegelbeeld = platen.add(Studiobeeld { beeld: spiegeldoel, ..leeg(Rol3d::Spiegeling) });
        let diep = plek.voor.max(0.05);
        // de voet van het paneel is de bovenkant van het vlak
        let spiegeling = commands
            .spawn((
                Mesh3d(meshes.add(Plane3d::default().mesh().size(b * 1.5, diep))),
                MeshMaterial3d(spiegelbeeld.clone()),
                Transform::from_translation(Vec3::from(plek.positie) + Vec3::new(0.0, 0.003, diep / 2.0)),
                alleen_camera.clone(),
                Visibility::Hidden,
            ))
            .id();
        let ledwand = stand.studio.as_ref().and_then(|s| s.ledwand).map(|w| {
            let textuur = ledtextuur.get_or_insert_with(|| {
                beelden.add(Image::new_target_texture(LEDWAND_PX.0, LEDWAND_PX.1, TextureFormat::Rgba8UnormSrgb, None))
            });
            maak_ledwand(&mut commands, &mut meshes, &mut materialen, textuur.clone(), w, &alleen_camera)
        });
        let zacht_rond = gedeeld_vlek.get_or_insert_with(|| beelden.add(vlek())).clone();
        let schaduw = materialen.add(StandardMaterial {
            unlit: true,
            base_color: Color::NONE,
            base_color_texture: Some(zacht_rond.clone()),
            alpha_mode: AlphaMode::Blend,
            depth_bias: -10.0,
            ..default()
        });
        commands.spawn((
            ChildOf(plaat_delen),
            Mesh3d(meshes.add(Plane3d::default().mesh().size(b * 1.35, 0.42))),
            MeshMaterial3d(schaduw.clone()),
            Transform::from_xyz(0.0, 0.004, 0.02),
            alleen_camera.clone(),
        ));

        let land = commands.spawn((ChildOf(paneel), Transform::default(), Visibility::default(), laag.clone())).id();
        let vormvlak = commands.spawn((ChildOf(paneel), Transform::default(), Visibility::default(), laag.clone())).id();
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
                DebandDither::Disabled,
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
            base_color_texture: Some(tekstbeeld.clone()),
            alpha_mode: AlphaMode::Premultiplied,
            depth_bias: 20.0,
            ..default()
        });
        let wortel = commands.spawn((Transform::default(), Visibility::Hidden)).id();
        let label = materialen.add(StandardMaterial {
            unlit: true,
            base_color_texture: Some(tekstbeeld),
            alpha_mode: AlphaMode::Premultiplied,
            depth_bias: 20.0,
            ..default()
        });
        let mut op_hout = |commands: &mut Commands, schaduw: Handle<StandardMaterial>| {
            let vorm = meshes.add(Plane3d::default().mesh().size(1.0, 1.0));
            commands.spawn((ChildOf(wortel), Mesh3d(vorm), MeshMaterial3d(schaduw), Transform::default(), alleen_camera.clone())).id()
        };
        let staven = (0..gedeeld::ar::STAVEN_OP_PODIUM)
            .map(|_| {
                let kleur = effen(&mut materialen, Color::BLACK, AlphaMode::Opaque);
                let schaduw = materialen.add(StandardMaterial {
                    unlit: true,
                    base_color: Color::NONE,
                    base_color_texture: Some(zacht_rond.clone()),
                    alpha_mode: AlphaMode::Blend,
                    depth_bias: -10.0,
                    ..default()
                });
                let vlek = op_hout(&mut commands, schaduw.clone());
                let groep = commands.spawn((ChildOf(wortel), Transform::default(), Visibility::Hidden)).id();
                // de vormen komen bij de eerste indeling
                let romp = commands.spawn((ChildOf(groep), MeshMaterial3d(kleur.clone()), Transform::default(), Visibility::default(), alleen_camera.clone())).id();
                let label = commands.spawn((ChildOf(groep), MeshMaterial3d(label.clone()), Transform::default(), Visibility::default(), alleen_camera.clone())).id();
                Staaf { groep, romp, label, vlek, kleur, schaduw, hoogte: 0.0, vorm: None }
            })
            .collect();
        let kop = commands
            .spawn((ChildOf(wortel), MeshMaterial3d(tekst_materiaal.clone()), Transform::default(), Visibility::default(), alleen_camera.clone()))
            .id();
        let kubus = meshes.add(podium::kubus());
        let scherm = std::array::from_fn(|_| {
            let kleur = effen(&mut materialen, Color::NONE, AlphaMode::Blend);
            let deel = commands
                .spawn((ChildOf(wortel), Mesh3d(kubus.clone()), MeshMaterial3d(kleur.clone()), Transform::default(), Visibility::default(), alleen_camera.clone()))
                .id();
            (deel, kleur)
        });
        let grens = commands
            .spawn((ChildOf(wortel), MeshMaterial3d(tekst_materiaal.clone()), Transform::default(), Visibility::Hidden, alleen_camera.clone()))
            .id();
        let podium = Podium { aan: false, wortel, kop, staven, scherm, grens, versie: 0, camera: Vec3::Z * 5.0 };
        commands.spawn((
            ChildOf(plaat_delen),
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
            vlucht,
            achter_sprong: platen.add(leeg(Rol3d::Achtergrond)),
            achter_nu: None,
            warm: 0,
            paneelplek: Transform::default(),
            kaartcamera: None,
            paneel,
            plaat_delen,
            land,
            podium,
            lijst,
            glas,
            achter_glas: None,
            spiegelcamera,
            spiegeling,
            spiegelbeeld,
            ledwand,
            gericht: false,
            schaduw,
            provincies,
            tekst_camera,
            tekst_wortel,
            tekst_materiaal,
            tekst_tekenen: 0,
            provincie_kleuren: std::collections::BTreeMap::new(),
            provincie_kleuren_van: None,
            zichtbaar: false,
            snede: None,
            getoond: None,
            plaat: 0.0,
            tijd: 0.0,
            weg: 0.0,
            gebouwd: None,
            vormvlak,
            kubus,
            blokken: Vec::new(),
            laag,
        });
    }
    if let (None, Some(textuur)) = (led, ledtextuur.as_ref()) {
        let camera = commands
            .spawn((
                Camera2d,
                Camera { order: -9, clear_color: ClearColorConfig::Custom(Color::BLACK), is_active: false, ..default() },
                RenderTarget::from(textuur.clone()),
                Tonemapping::None,
                DebandDither::Disabled,
                Msaa::Off,
                RenderLayers::none(),
            ))
            .id();
        // de Blokken zijn in pixels van het ledbeeld; in de rol Voorbeeld maakt de UI alles kleiner
        let schaal = if klein { crate::BREEDTE as f32 / crate::voorbeeld::KLEIN.0 as f32 } else { 1.0 };
        let wortel = commands
            .spawn((
                UiTargetCamera(camera),
                Node { position_type: PositionType::Absolute, width: Val::Px(LEDWAND_PX.0 as f32), height: Val::Px(LEDWAND_PX.1 as f32), ..default() },
                UiTransform {
                    scale: Vec2::splat(schaal),
                    // schalen gaat om het midden: schuif de hoek terug naar linksboven
                    translation: Val2::px(LEDWAND_PX.0 as f32 * (schaal - 1.0) / 2.0, LEDWAND_PX.1 as f32 * (schaal - 1.0) / 2.0),
                    ..default()
                },
            ))
            .id();
        commands.insert_resource(Ledbeeld { camera, wortel, getoond: Vec::new(), logos: 0, tekenen: 0 });
    }
}

/// Het ledbeeld als vlak op de wand van de studio. De wand in het studiobeeld heeft zijn eigen
/// diepte, dus wie ervoor zit, dekt het af.
fn maak_ledwand(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materialen: &mut Assets<StandardMaterial>,
    textuur: Handle<Image>,
    w: Ledwand,
    laag: &RenderLayers,
) -> Entity {
    commands
        .spawn((
            Mesh3d(meshes.add(Rectangle::new(w.breedte, w.hoogte))),
            MeshMaterial3d(materialen.add(StandardMaterial {
                unlit: true,
                // een ledwand in de studio is iets donkerder dan het beeld zelf
                base_color: Color::srgb(0.90, 0.90, 0.92),
                base_color_texture: Some(textuur),
                ..default()
            })),
            Transform::from_translation(w.positie.into()),
            laag.clone(),
            Visibility::Hidden,
        ))
        .id()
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
    ar: &Arbeeld,
    op_podium: bool,
    stijl: &Stijl,
) {
    commands.entity(wortel).despawn_related::<Children>();
    if op_podium {
        return bouw_podiumtekst(commands, bestanden, beelden, wortel, s, inhoud, stijl);
    }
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
    let letters = inhoud.kop.chars().count() as f32;
    let kop = tekst(commands, bestanden, blok, &stijl.lettertypes.cijfers, (1500.0 / letters.max(1.0)).min(84.0) * s, srgb(stijl.kleuren.tekst));
    commands.entity(kop).insert(Text::new(inhoud.kop.clone()));
    if !inhoud.onder.is_empty() {
        let onder = tekst(commands, bestanden, blok, &stijl.lettertypes.tekst, 50.0 * s, srgb(stijl.kleuren.tekst));
        commands.entity(onder).insert(Text::new(inhoud.onder.clone()));
    }
    match ar {
        Arbeeld::EersteKamerStaven => return bouw_staaftekst(commands, bestanden, beelden, wortel, s, inhoud, stijl),
        Arbeeld::EersteKamerZaal => return bouw_logorijen(commands, bestanden, beelden, wortel, s, 206.0, &inhoud.regels, stijl),
        Arbeeld::Kabinet => return bouw_balktekst(commands, bestanden, beelden, wortel, s, inhoud, stijl),
        _ => {}
    }
    let provincie = ar.provincie().is_some();
    let regels = commands
        .spawn((
            ChildOf(wortel),
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(if inhoud.onder.is_empty() { 158.0 } else { 216.0 } * s),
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
        maak_logo(commands, bestanden, beelden, rij, maat, &r.partij, s, stijl);
        let getal = tekst(commands, bestanden, rij, &stijl.lettertypes.cijfers, 92.0 * s, srgb(stijl.kleuren.tekst));
        commands.entity(getal).insert(Text::new(r.tekst.clone()));
    }
}

/// Een vak op een vaste plek in het tekstbeeld (links, boven, breed, hoog), met de inhoud in het midden.
fn tekstvak(commands: &mut Commands, wortel: Entity, s: f32, [links, boven, breed, hoog]: [f32; 4]) -> Entity {
    commands
        .spawn((
            ChildOf(wortel),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(links * s),
                top: Val::Px(boven * s),
                width: Val::Px(breed * s),
                height: Val::Px(hoog * s),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                column_gap: Val::Px(12.0 * s),
                ..default()
            },
        ))
        .id()
}

/// Boven elke staaf de Zetels en eronder het logo.
fn bouw_staaftekst(
    commands: &mut Commands,
    bestanden: &mut Bestanden,
    beelden: &Assets<Image>,
    wortel: Entity,
    s: f32,
    inhoud: &Paneeltekst,
    stijl: &Stijl,
) {
    let meeste = inhoud.regels.first().map_or(1, |r| r.getal);
    for (i, r) in inhoud.regels.iter().take(gedeeld::ar::STAVEN_OP_PANEEL).enumerate() {
        let x = vormen::STAAF_LINKS + i as f32 * vormen::STAAF_VAK;
        let boven = vormen::STAAF_VOET - vormen::staafhoogte(r.getal, meeste);
        let vak = tekstvak(commands, wortel, s, [x, boven - 92.0, vormen::STAAF_VAK, 80.0]);
        let getal = tekst(commands, bestanden, vak, &stijl.lettertypes.cijfers, 72.0 * s, srgb(stijl.kleuren.tekst));
        commands.entity(getal).insert(Text::new(r.tekst.clone()));
        let vak = tekstvak(commands, wortel, s, [x, vormen::STAAF_VOET + 24.0, vormen::STAAF_VAK, 100.0]);
        maak_logo(commands, bestanden, beelden, vak, 96.0 * s, &r.partij, s, stijl);
    }
}

/// Hooguit twee rijen van vijf logo's met hun Zetels, vanaf hoogte `boven`.
#[expect(clippy::too_many_arguments, reason = "de tekst heeft de lettertypes, de logo's en de Stijl nodig")]
fn bouw_logorijen(
    commands: &mut Commands,
    bestanden: &mut Bestanden,
    beelden: &Assets<Image>,
    wortel: Entity,
    s: f32,
    boven: f32,
    regels: &[Paneelregel],
    stijl: &Stijl,
) {
    const NAAST: usize = 4;
    for (i, r) in regels.iter().enumerate() {
        let (x, y) = ((i % NAAST) as f32 * 212.0, (i / NAAST) as f32 * 116.0);
        let vak = tekstvak(commands, wortel, s, [40.0 + x, boven + y, 212.0, 104.0]);
        commands.entity(vak).entry::<Node>().and_modify(|mut n| n.justify_content = JustifyContent::FlexStart);
        maak_logo(commands, bestanden, beelden, vak, 92.0 * s, &r.partij, s * 0.88, stijl);
        let getal = tekst(commands, bestanden, vak, &stijl.lettertypes.cijfers, 72.0 * s, srgb(stijl.kleuren.tekst));
        commands.entity(getal).insert(Text::new(r.tekst.clone()));
    }
}

/// Het Kabinet: groot zijn Zetels, de Meerderheid boven de streep van de balk en de Partijen eronder.
fn bouw_balktekst(
    commands: &mut Commands,
    bestanden: &mut Bestanden,
    beelden: &Assets<Image>,
    wortel: Entity,
    s: f32,
    inhoud: &Paneeltekst,
    stijl: &Stijl,
) {
    let Some(balk) = inhoud.balk else { return };
    let vak = tekstvak(commands, wortel, s, [35.0, 225.0, 330.0, 210.0]);
    let getal = tekst(commands, bestanden, vak, &stijl.lettertypes.cijfers, 210.0 * s, srgb(stijl.kleuren.tekst));
    commands.entity(getal).insert(Text::new(balk.zetels.to_string()));
    let x = vormen::BALK_LINKS + f32::from(balk.drempel) / f32::from(balk.alle.max(1)) * vormen::BALK_BREED;
    let vak = tekstvak(commands, wortel, s, [x - 80.0, vormen::BALK_BOVEN - 92.0, 160.0, 64.0]);
    let streep = tekst(commands, bestanden, vak, &stijl.lettertypes.cijfers, 60.0 * s, srgb(stijl.kleuren.accent));
    commands.entity(streep).insert(Text::new(balk.drempel.to_string()));
    bouw_logorijen(commands, bestanden, beelden, wortel, s, 748.0, &inhoud.regels, stijl);
}

/// Zet de blokken op het paneel; ze groeien vanaf het volgende beeld.
fn bouw_blokken(commands: &mut Commands, materialen: &mut Assets<StandardMaterial>, set: &mut Arset, v: &vormen::Vormen) {
    commands.entity(set.vormvlak).insert(v.vlak);
    set.blokken = v
        .lijst
        .iter()
        .map(|f| {
            commands
                .spawn((
                    ChildOf(set.vormvlak),
                    Mesh3d(set.kubus.clone()),
                    MeshMaterial3d(effen(materialen, srgb(f.kleur), AlphaMode::Opaque)),
                    f.plek(0.0),
                    Visibility::Hidden,
                    set.laag.clone(),
                ))
                .id()
        })
        .collect();
}

/// Het logo van een Partij, of haar korte naam in een rondje.
#[expect(clippy::too_many_arguments, reason = "de tekst heeft de lettertypes, de logo's en de Stijl nodig")]
fn maak_logo(
    commands: &mut Commands,
    bestanden: &mut Bestanden,
    beelden: &Assets<Image>,
    ouder: Entity,
    maat: f32,
    partij: &gedeeld::cijfers::Partij,
    s: f32,
    stijl: &Stijl,
) {
    let vak = commands
        .spawn((
            ChildOf(ouder),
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
    let logo = partij.logo.as_deref().and_then(|l| {
        bestanden.vraag(l);
        bestanden.beeld(l)
    });
    if let Some(logo) = logo {
        beeld_deel(commands, vak, logo, beelden, maat, maat, false, 1.0, 1.0);
    } else {
        let kleur: Kleur = partij.kleur.parse().unwrap_or(gedeeld::sjabloon::GRIJS);
        commands.entity(vak).insert(BackgroundColor(srgb(kleur)));
        let lang = partij.kort.chars().count() as f32;
        let letter = (150.0 / lang.max(3.4)).min(40.0);
        let t = tekst(commands, bestanden, vak, &stijl.lettertypes.cijfers, letter * s, crate::blokken::leesbaar_op(kleur));
        commands.entity(t).insert(Text::new(partij.kort.clone()));
    }
}

/// De kop bovenaan en per Partij een cel met logo en zetels, die elk op hun eigen plek op het podium komen.
fn bouw_podiumtekst(
    commands: &mut Commands,
    bestanden: &mut Bestanden,
    beelden: &Assets<Image>,
    wortel: Entity,
    s: f32,
    inhoud: &Paneeltekst,
    stijl: &Stijl,
) {
    let (b, h) = (PANEEL_PX * s, PANEEL_PX * VERHOUDING * s);
    let mut vak = |[links, boven, rechts, onder]: [f32; 4]| {
        commands
            .spawn((
                ChildOf(wortel),
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(links * b),
                    top: Val::Px(boven * h),
                    width: Val::Px((rechts - links) * b),
                    height: Val::Px((onder - boven) * h),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    column_gap: Val::Px(13.0 * s),
                    ..default()
                },
            ))
            .id()
    };
    let kop = vak([0.0, 0.0, 1.0, podium::KOP_DEEL]);
    let regels = &inhoud.regels[..inhoud.regels.len().min(gedeeld::ar::STAVEN_OP_PODIUM)];
    let cellen: Vec<_> = (0..regels.len()).map(|i| vak(podium::cel(i))).collect();
    let grenscel = vak(podium::cel(podium::GRENSCEL));
    let letters = inhoud.podiumkop.chars().count() as f32;
    let t = tekst(commands, bestanden, kop, &stijl.lettertypes.cijfers, (1550.0 / letters.max(1.0)).min(66.0) * s, srgb(stijl.kleuren.tekst));
    commands.entity(t).insert(Text::new(inhoud.podiumkop.clone()));
    if let Some(k) = inhoud.balk {
        let t = tekst(commands, bestanden, grenscel, &stijl.lettertypes.cijfers, 150.0 * s, srgb(stijl.kleuren.accent));
        commands.entity(t).insert(Text::new(k.drempel.to_string()));
    }
    for (r, cel) in regels.iter().zip(cellen) {
        maak_logo(commands, bestanden, beelden, cel, 124.0 * s, &r.partij, s * 1.1, stijl);
        let kleur: Kleur = r.partij.kleur.parse().unwrap_or(gedeeld::sjabloon::GRIJS);
        let getal = tekst(commands, bestanden, cel, &stijl.lettertypes.cijfers, if r.tekst.chars().count() > 2 { 88.0 } else { 122.0 } * s, crate::blokken::leesbaar_op(kleur));
        commands.entity(getal).insert(Text::new(r.tekst.clone()));
    }
}

/// Waar het land op het paneel staat: heel Nederland rechtsonder naast de tekst, een Provincie links.
/// Geeft de verschuiving (in km, op de Kaart) en de schaal in meter per km.
fn kadreer(ar: &Arbeeld, b: f32, h: f32) -> (Vec3, f32, Vec2) {
    // x, y van het midden, breedte en hoogte als deel van het paneel; een Provincie links, onder de kop
    let vak = if ar.provincie().is_some() { [-0.15, 0.42, 0.56, 0.68] } else { [0.07, 0.42, 0.74, 0.76] };
    kadreer_in(ar, [vak[0] * b, vak[1] * h, vak[2] * b, vak[3] * h])
}

/// Zet het land zo groot mogelijk in een vak: x en y van het midden, breedte en hoogte, in meter.
fn kadreer_in(ar: &Arbeeld, vak: [f32; 4]) -> (Vec3, f32, Vec2) {
    let bbox = match ar.provincie() {
        Some(provincie) => {
            indeling().provincies.iter().find(|p| p.code == provincie).map_or(indeling().bbox, |p| p.bbox)
        }
        _ => indeling().bbox,
    };
    let ([x0, z1], [x1, z0]) = (naar_kaart([bbox[0], bbox[1]]), naar_kaart([bbox[2], bbox[3]]));
    let schaal = (vak[2] / (x1 - x0)).min(vak[3] / (z1 - z0));
    (Vec3::new((x0 + x1) / 2.0, 0.0, (z0 + z1) / 2.0), schaal, Vec2::new(vak[0], vak[1]))
}

/// Van 0 tot 1, met een zachte start en stop zonder knik in de versnelling.
fn zacht(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * t * (t * (6.0 * t - 15.0) + 10.0)
}

/// Waar het paneel staat als het `f` (0 tot 1) onderweg is van de tafel naar de Kaart, in de ruimte
/// van de studiocamera `van`. Op 1 ligt het land precies over dat van de Kaart: hetzelfde model, op
/// dezelfde plek in beeld. Geeft de knoop aan de camera (die het verschil in beeldhoek opvangt) en het
/// paneel daarin. `anker` is het midden van het land op het paneel, `midden` op de Kaart.
fn vlucht(
    f: f32,
    van: (Transform, f32),
    paneel: Transform,
    naar: (Transform, f32),
    anker: Vec3,
    midden: Vec3,
    schaal: f32,
) -> (Transform, Transform) {
    let ((studio, hoek_van), (kaart, hoek_naar)) = (van, naar);
    let (tan_van, tan_naar) = ((hoek_van / 2.0).tan(), (hoek_naar / 2.0).tan());
    let a = studio.rotation.inverse() * (paneel.transform_point(anker) - studio.translation);
    // terug naar een camera die nog niet gevonden is: begin gewoon recht vooruit
    let a = if a.z < -0.5 { a } else { Vec3::new(0.0, 0.0, -5.0) };
    let k = kaart.rotation.inverse() * (midden - kaart.translation);
    let begin = Vec2::new(a.x, a.y) / -a.z / tan_van;
    let eind = Vec2::new(k.x, k.y) / -k.z / tan_naar;
    // hij komt dichterbij terwijl hij groeit, met een lichte boog en een zwaai
    let zwaai = (std::f32::consts::PI * f).sin();
    let diepte = -a.z * (0.35f32.ln() * f).exp();
    let groei = 0.35 * a.z / k.z / schaal;
    let maat = (paneel.scale.x.ln() * (1.0 - f) + groei.ln() * f).exp();
    let rek = 1.0 + (tan_van / tan_naar - 1.0) * f;
    let plek = begin.lerp(eind, f) + Vec2::Y * 0.05 * zwaai;
    let draai = (studio.rotation.inverse() * paneel.rotation)
        .slerp(kaart.rotation.inverse() * Quat::from_rotation_x(-FRAC_PI_2), f)
        * Quat::from_rotation_y(-0.22 * zwaai);
    let anker_nu = Vec3::new(plek.x * tan_van * diepte / rek, plek.y * tan_van * diepte / rek, -diepte);
    // de beeldverhouding is voor beide camera's gelijk, dus opzij en omhoog rekken evenveel
    (
        studio.with_scale(Vec3::new(rek, rek, 1.0)),
        Transform { translation: anker_nu - draai * (anker * maat), rotation: draai, scale: Vec3::splat(maat) },
    )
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
    led: Option<Res<Ledbeeld>>,
    mut middelen: (ResMut<Assets<StandardMaterial>>, ResMut<Assets<Studiobeeld>>, ResMut<Assets<Mesh>>),
) {
    let (materialen, platen, meshes) = &mut middelen;
    let Some(stand) = standen.huidig.as_ref().map(|s| &s.stand) else { return };
    let ps = stand.uitzendmodus == Uitzendmodus::ProvincialeStaten;
    let dt = klok.stap * f32::from(stand.stijl.snelheid.max(1)) / 100.0;
    for mut set in &mut sets {
        let set = &mut *set;
        let Some(punt) = plekken.voor(set.bron) else { continue };
        let zichtbaar = ps && punt.wereld == Wereld::Studio;
        if punt.wereld == Wereld::Kaart {
            set.kaartcamera = Some((punt.stand, punt.provincie));
        }
        let sprong = if ps && set.bron == Bron::Ether { overvloei.sprong() } else { None };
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
        let opwarmen = ps && set.warm < WARM;
        if let Ok((mut c, ..)) = cameras.get_mut(set.camera) {
            let aan = dekking > 0.0 || opwarmen;
            if c.is_active != aan {
                c.is_active = aan;
            }
        }
        // zonder studiobeeld is alles bij de sprong doorzichtig: daar ligt de Kaart onder
        if let Ok((mut c, ..)) = cameras.get_mut(set.camera) {
            let leeg = if sprong.is_some() { Color::NONE } else { Color::srgb_u8(6, 9, 20) };
            if !matches!(c.clear_color, ClearColorConfig::Custom(k) if k == leeg) {
                c.clear_color = ClearColorConfig::Custom(leeg);
            }
        }
        if set.warm < WARM && ps {
            set.warm += 1;
            set.tekst_tekenen = set.tekst_tekenen.max(2);
            for e in [set.achter, set.paneel, set.spiegeling, set.land, set.podium.wortel] {
                if let Ok((_, mut z)) = delen.get_mut(e) {
                    z.set_if_neq(Visibility::Inherited);
                }
            }
            for p in &set.provincies {
                if let Ok((_, mut z)) = delen.get_mut(p.groep) {
                    z.set_if_neq(Visibility::Inherited);
                }
            }
            if set.achter_nu.is_none() {
                commands.entity(set.achter).insert(MeshMaterial3d(set.achter_sprong.clone()));
                set.achter_nu = Some(set.achter_sprong.clone());
            }
        }
        if dekking == 0.0 {
            (set.getoond, set.plaat) = (None, 0.0);
            for camera in [set.tekst_camera, set.spiegelcamera] {
                if let Ok((mut c, ..)) = cameras.get_mut(camera)
                    && c.is_active != opwarmen
                {
                    c.is_active = opwarmen;
                }
            }
            if set.warm == WARM {
                set.warm += 1;
                for e in [set.paneel, set.spiegeling, set.podium.wortel] {
                    if let Ok((_, mut z)) = delen.get_mut(e) {
                        z.set_if_neq(Visibility::Hidden);
                    }
                }
            }
            continue;
        }
        let plek = bron.plek();
        let lopend = punt.feed.and_then(|n| bron.lopend(n));
        let meting = lopend.and_then(|l| l.meting.as_ref());
        let vast = meting.is_some_and(|m| m.status != tracking::Status::Kwijt);
        if zichtbaar {
            let (mut plaat, mut stand_nu, mut eigen) = (None, None, None);
            let mut op_podium = false;
            if punt.feed.is_some() {
                plaat = lopend.and_then(|l| l.video.clone());
                stand_nu = meting.filter(|_| vast).map(gevonden);
            } else if let Some((i, s)) = bron.bij(&punt.stand) {
                (plaat, eigen) = (bron.platen[i].clone(), s.plek.map(|p| {
                    let maat = s.plek_breedte.unwrap_or(plek.breedte) / plek.breedte;
                    (p, maat, s.plek_voor.map_or(maat, |v| v / plek.voor.max(0.05)))
                }));
                op_podium = s.podium;
                let r = draaiing(&punt.stand, s.kanteling);
                stand_nu = Some((Transform::from_translation(punt.stand.positie.into()).with_rotation(r), punt.stand.beeldhoek));
            }
            if set.snede != Some(punt.snede) || net_in_beeld {
                (set.snede, set.gericht) = (Some(punt.snede), false);
            }
            if op_podium && set.podium.versie != bron.podium.versie {
                set.podium.versie = bron.podium.versie;
                set.gericht = false;
                let i = &bron.podium.indeling;
                for s in &mut set.podium.staven {
                    s.vorm = None;
                }
                let (plek, kop) = i.scherm.kop(VERHOUDING);
                commands.entity(set.podium.kop).insert((Mesh3d(meshes.add(kop)), plek));
                let hoog = i.scherm.ruimte().y * vormen::GRENSGETAL[1];
                commands.entity(set.podium.grens).insert(Mesh3d(meshes.add(podium::grens(hoog, VERHOUDING))));
                for ((deel, _), plek) in set.podium.scherm.iter().zip(i.scherm.delen()) {
                    commands.entity(*deel).insert(plek);
                }
            }
            // tot de tracking een bewegende camera terugvindt, vliegt het land naar waar hij ongeveer staat
            if stand_nu.is_none() && sprong.is_some() && !set.gericht {
                stand_nu = Some((crate::camera::transform(&punt.stand), punt.stand.beeldhoek));
            }
            if let Some((nieuw, beeldhoek)) = stand_nu {
                // na een knip kijkt het paneel naar de nieuwe camera; daarna blijft het staan
                if !set.gericht {
                    if set.podium.aan != op_podium {
                        (set.podium.aan, set.gebouwd) = (op_podium, None);
                    }
                    let t = &mut set.paneelplek;
                    let (waar, maat, voor) = eigen.unwrap_or((plek.positie, 1.0, 1.0));
                    t.translation = waar.into();
                    t.scale = Vec3::splat(maat);
                    let naar = nieuw.translation - t.translation;
                    let hoek = naar.x.atan2(naar.z);
                    t.rotation = Quat::from_rotation_y(hoek - WEGDRAAIEN.copysign(hoek));
                    if op_podium {
                        *t = bron.podium.indeling.scherm.midden();
                        set.podium.camera = nieuw.translation;
                        set.gebouwd = None;
                    }
                    let voet = t.translation;
                    if let Ok((mut q, _)) = delen.get_mut(set.spiegeling) {
                        q.translation = voet + Vec3::new(0.0, 0.003, plek.voor.max(0.05) / 2.0 * voor);
                        q.scale = Vec3::new(maat, 1.0, voor);
                    }
                    set.gericht = true;
                }
                // dezelfde camera, gespiegeld in het tafelblad
                let m = Mat3::from_diagonal(Vec3::new(1.0, -1.0, 1.0)) * Mat3::from_quat(nieuw.rotation) * Mat3::from_diagonal(Vec3::new(-1.0, 1.0, 1.0));
                let mut onder = nieuw.translation;
                onder.y = 2.0 * set.paneelplek.translation.y - onder.y;
                let gespiegeld = Transform { translation: onder, rotation: Quat::from_mat3(&m), scale: Vec3::new(-1.0, 1.0, 1.0) };
                for (camera, waar) in [(set.camera, nieuw), (set.spiegelcamera, gespiegeld)] {
                    if let Ok((_, mut p, mut t)) = cameras.get_mut(camera) {
                        t.set_if_neq(waar);
                        if let Projection::Perspective(q) = &mut *p
                            && q.fov != beeldhoek
                        {
                            q.fov = beeldhoek;
                        }
                    }
                }
            }
            if let Ok((_, mut z)) = delen.get_mut(set.achter) {
                z.set_if_neq(if plaat.is_some() { Visibility::Inherited } else { Visibility::Hidden });
            }
            if let Some(plaat) = plaat {
                set.achter_glas = Some(plaat);
            }
        }
        // bij de sprong schuiven de scherven over een eigen kopie van het studiobeeld
        if let (Some(t), Some(achter)) = (sprong, set.achter_glas.as_ref().and_then(|a| platen.get(a)).cloned()) {
            let zee: LinearRgba = srgb(stand.stijl.kaart.zee).into();
            let afstand = cameras.get(set.camera).map_or(8.0, |(_, _, c)| c.translation.distance(set.paneelplek.translation) * 1.3);
            let dicht = ((t - 0.08) / 0.5).clamp(0.0, 1.0);
            let nieuw = Studiobeeld {
                sprong: Vec4::new(zee.red, zee.green, zee.blue, dicht),
                soort: Vec4::new(achter.soort.x, 0.0, afstand, 0.0),
                ..achter
            };
            if let Some(mut p) = platen.get_mut(&set.achter_sprong) {
                *p = nieuw;
            }
        }
        let achter = if sprong.is_some() { set.achter_glas.as_ref().map(|_| &set.achter_sprong) } else { set.achter_glas.as_ref() };
        if let Some(achter) = achter.filter(|a| set.achter_nu.as_ref() != Some(a)).cloned() {
            commands.entity(set.achter).insert(MeshMaterial3d(achter.clone()));
            set.achter_nu = Some(achter);
        }
        if let Some(w) = set.ledwand
            && let Ok((_, mut z)) = delen.get_mut(w)
        {
            let aan = punt.feed.is_none() && stand.studio.as_ref().is_some_and(|s| s.ledwand_aan)
                // zonder cijfers blijft de gewone wand staan
                && led.as_ref().is_some_and(|l| !l.getoond.is_empty());
            z.set_if_neq(if aan { Visibility::Inherited } else { Visibility::Hidden });
        }
        // zonder houvast geen paneel, en ook niet laten zakken: het zou op de verkeerde plek zakken
        if punt.feed.is_some() && !vast && sprong.is_none() {
            (set.getoond, set.plaat, set.gebouwd) = (None, 0.0, None);
        }

        let doel = stand.ar_in_beeld(set.bron == Bron::Klaar).filter(|_| zichtbaar && (punt.feed.is_none() || vast));
        if set.bron == Bron::Klaar {
            // het Voorbeeld toont meteen hoe het na Take staat
            if doel != set.getoond {
                set.getoond.clone_from(&doel);
                set.gebouwd = None;
            }
            (set.plaat, set.tijd, set.weg) = (f32::from(u8::from(doel.is_some())), 10.0, 0.0);
        } else if sprong.is_some() {
            // het paneel vliegt met wat erop staat; terug naar de studio staat het er meteen al
            if let Some(ar) = stand.ar_in_beeld(false) {
                if set.getoond.as_ref() != Some(&ar) {
                    (set.getoond, set.gebouwd) = (Some(ar), None);
                }
                (set.plaat, set.tijd, set.weg) = (1.0, 10.0, 0.0);
            } else {
                // wie meteen na Take doorgaat, ziet het land onderweg zijn kleur krijgen
                set.tijd += dt;
            }
        } else {
            let richting = if doel.is_some() { 1.0 } else { -1.3 };
            set.plaat = (set.plaat + richting * dt / PLAAT_DUUR).clamp(0.0, 1.0);
            if doel != set.getoond && doel.is_some() {
                // eerst gaat de oude inhoud weg
                set.weg += dt / WISSEL_DUUR;
                if set.getoond.is_none() || set.weg >= 1.0 {
                    (set.getoond, set.tijd, set.weg) = (doel.clone(), if set.plaat > 0.9 { LAND_START } else { 0.0 }, 0.0);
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
        let Some(ar) = set.getoond.clone() else {
            for camera in [set.tekst_camera, set.spiegelcamera] {
                if let Ok((mut c, ..)) = cameras.get_mut(camera)
                    && c.is_active != opwarmen
                {
                    c.is_active = opwarmen;
                }
            }
            for deel in [set.paneel, set.spiegeling, set.podium.wortel] {
                if let Ok((_, mut z)) = delen.get_mut(deel) {
                    z.set_if_neq(Visibility::Hidden);
                }
            }
            continue;
        };
        if let Ok((mut c, ..)) = cameras.get_mut(set.spiegelcamera) {
            let aan = (!set.podium.aan && dekking > 0.0) || opwarmen;
            if c.is_active != aan {
                c.is_active = aan;
            }
        }
        let (b, h) = (plek.breedte, plek.breedte * VERHOUDING);
        let omhoog = uitloop(set.plaat);
        let inhoud = 1.0 - vloei(set.weg);
        let op_podium = set.podium.aan;
        let (midden, schaal, waar) = if op_podium {
            let r = bron.podium.indeling.scherm.ruimte();
            kadreer_in(&ar, [0.0, 0.0, r.x, r.y])
        } else {
            kadreer(&ar, b, h)
        };
        // het glas komt omhoog vanaf de tafel; op het podium komt elk deel zelf uit het hout
        let open = if op_podium { 1.0 } else { omhoog.max(0.001) };
        let mut hier = set.paneelplek.with_scale(set.paneelplek.scale * Vec3::new(1.0, open, 1.0));
        let mut knoop = Transform::IDENTITY;
        // hoe ver het land onderweg is naar de Kaart
        let mut ver = 0.0;
        if let (Some(t), Some((kaart, _))) = (sprong, set.kaartcamera)
            && let Ok((_, Projection::Perspective(p), camera)) = cameras.get(set.camera)
        {
            ver = zacht(t / SPRONG_AAN);
            (knoop, hier) = vlucht(
                ver,
                (*camera, p.fov),
                set.paneelplek,
                (crate::camera::transform(&kaart), kaart.beeldhoek),
                waar.extend(0.004),
                midden,
                schaal,
            );
        }
        // glas, lijst en tekst blijven niet hangen als het land vertrekt
        let blijft = |begin: f32, duur: f32| sprong.map_or(1.0, |t| 1.0 - vloei((t - begin) / duur));
        if let Ok((mut t, mut z)) = delen.get_mut(set.paneel) {
            z.set_if_neq(Visibility::Inherited);
            t.set_if_neq(hier);
        }
        if let Ok((mut t, _)) = delen.get_mut(set.vlucht) {
            t.set_if_neq(knoop);
        }
        let voet = omhoog * blijft(0.0, 0.2);
        for (deel, te_zien) in [(set.spiegeling, !op_podium), (set.plaat_delen, !op_podium), (set.podium.wortel, op_podium)] {
            if let Ok((_, mut z)) = delen.get_mut(deel) {
                z.set_if_neq(if te_zien { Visibility::Inherited } else { Visibility::Hidden });
            }
        }
        // het glas kijkt door naar hetzelfde beeld als de achtergrond
        if let Some(achter) = set.achter_glas.as_ref().and_then(|a| platen.get(a)).cloned() {
            let tint: LinearRgba = srgb(stand.stijl.kleuren.vlak).into();
            let nieuw = Studiobeeld {
                glas: Vec4::new(tint.red, tint.green, tint.blue, GLASTINT),
                soort: Vec4::new(achter.soort.x, (set.plaat * 3.0).min(1.0) * blijft(0.15, 0.5) / 3.0, 0.0, 0.0),
                rol: Rol3d::Glas,
                ..achter
            };
            if platen.get(&set.glas).is_some_and(|g| *g != nieuw)
                && let Some(mut g) = platen.get_mut(&set.glas)
            {
                *g = nieuw;
            }
        }
        if platen.get(&set.spiegelbeeld).is_some_and(|m| m.soort.y != voet)
            && let Some(mut m) = platen.get_mut(&set.spiegelbeeld)
        {
            m.soort.y = voet;
        }
        let mut dek = |mat: &Handle<StandardMaterial>, kleur: Color| {
            if materialen.get(mat).is_some_and(|m| m.base_color != kleur)
                && let Some(mut m) = materialen.get_mut(mat)
            {
                m.base_color = kleur;
            }
        };
        let zicht = (set.plaat * 3.0).min(1.0);
        for (mat, vol) in &set.lijst {
            dek(mat, Color::srgb_u8(214, 226, 255).with_alpha(vol * zicht * blijft(0.15, 0.5)));
        }
        dek(&set.schaduw, Color::BLACK.with_alpha(0.55 * voet));
        // het scherm voor de tafel: dicht, zodat de tekst op elk hout te lezen is
        let scherm = zicht * blijft(0.15, 0.5);
        for (n, (_, mat)) in set.podium.scherm.iter().enumerate() {
            dek(mat, if n == 0 { srgb(stand.stijl.kleuren.achtergrond).with_alpha(scherm) } else { Color::srgb_u8(214, 226, 255).with_alpha(0.6 * scherm) });
        }

        // het land
        // op de Kaart ligt het land plat met het zuiden naar je toe; hier staat het rechtop
        let r = Quat::from_rotation_x(FRAC_PI_2);
        let maat = Vec3::new(schaal, schaal * (LAND_DIKTE + (1.0 - LAND_DIKTE) * ver), schaal);
        if let Ok((mut t, _)) = delen.get_mut(set.land) {
            t.set_if_neq(Transform { translation: waar.extend(0.004) - r * (midden * maat), rotation: r, scale: maat });
        }
        // op het podium zakken de staven terug in het hout als het uit beeld gaat
        let boven = if op_podium { inhoud * vloei(set.plaat) } else { inhoud };
        let kaartbeeld = ar.kaartbeeld();
        if standen.is_changed() || set.provincie_kleuren_van.as_ref() != Some(&ar) {
            set.provincie_kleuren =
                kaartbeeld.as_ref().map(|kb| kb.kleuren(&stand.cijfers, &stand.stijl.kaart).provincies).unwrap_or_default();
            set.provincie_kleuren_van = Some(ar.clone());
        }
        let kleuren = &set.provincie_kleuren;
        for p in &set.provincies {
            let alleen = ar.provincie();
            let te_zien = kaartbeeld.is_some() && alleen.is_none_or(|q| q == p.provincie);
            let rang = if alleen.is_none() { p.rang } else { 0.0 };
            let op = uitloop((set.tijd - LAND_START - rang * 0.035) / 0.45) * boven;
            // op de Kaart staat de gekozen Provincie iets omhoog
            let omhoog = match (sprong, set.kaartcamera) {
                (Some(t), Some((_, Some(q)))) if q == p.provincie => LIFT * vloei((t - 0.7) / (SPRONG_AAN - 0.7)),
                _ => 0.0,
            };
            if let Ok((mut t, mut z)) = delen.get_mut(p.groep) {
                z.set_if_neq(if te_zien && op > 0.0 { Visibility::Inherited } else { Visibility::Hidden });
                // elk blok groeit uit de plaat naar voren
                t.set_if_neq(Transform::from_xyz(0.0, (op - 1.0) * DIKTE * 0.4 + omhoog, 0.0).with_scale(Vec3::new(1.0, op.max(0.01), 1.0)));
            }
            if !te_zien {
                continue;
            }
            let leeg = eindkleur(None, false, &stand.stijl.kaart);
            let vol = eindkleur(kleuren.get(&p.provincie).copied(), false, &stand.stijl.kaart);
            let kleur = leeg.mix(&vol, vloei((set.tijd - KLEUR_START - rang * 0.05) / 0.4));
            dek(&p.boven, kleur.into());
            dek(&p.rand, randkleur(kleur, &stand.stijl.kaart).with_alpha(1.0).into());
            dek(&p.zij, kleur.with_alpha(1.0).into());
            let groef = if alleen.is_none() { 0.0 } else { 0.5 * op };
            dek(&p.groeven, (kleur * 0.3).with_alpha(groef).into());
        }

        // de tekst, opnieuw als de cijfers, de Stijl of de binnengekomen logo's veranderen
        let mut nieuwe_blokken = None;
        if bestanden.is_changed() {
            set.tekst_tekenen = set.tekst_tekenen.max(4);
        }
        if set.gebouwd.is_none() || standen.is_changed() || bestanden.is_changed() {
            let inhoud = stand.paneeltekst(&ar);
            let stoelen = if ar == Arbeeld::EersteKamerZaal { stand.stoelen_op_paneel() } else { Vec::new() };
            let blokken = if op_podium {
                vormen::op_podium(&ar, &inhoud, &stoelen, &stand.stijl, &bron.podium.indeling)
            } else {
                vormen::vormen(&ar, &inhoud, &stoelen, &stand.stijl, b)
            };
            let logos = inhoud.regels.iter().filter(|r| r.partij.logo.as_deref().is_some_and(|l| bestanden.beeld(l).is_some())).count();
            let nieuw = (inhoud, stand.stijl.clone(), logos, blokken);
            if set.gebouwd.as_ref() != Some(&nieuw) {
                let s = schalen.get(set.tekst_wortel).map_or(SCHERPTE, |s| s.0);
                bouw_tekst(&mut commands, &mut bestanden, &beelden, set.tekst_wortel, s, &nieuw.0, &ar, op_podium, &nieuw.1);
                if set.gebouwd.as_ref().is_none_or(|g| g.3 != nieuw.3) {
                    commands.entity(set.vormvlak).despawn_related::<Children>();
                    set.blokken.clear();
                    nieuwe_blokken = Some(nieuw.3.clone());
                }
                set.gebouwd = Some(nieuw);
                set.tekst_tekenen = 4;
            }
        }
        if let Ok((mut c, ..)) = cameras.get_mut(set.tekst_camera) {
            let actief = set.tekst_tekenen > 0 || opwarmen;
            if c.is_active != actief {
                c.is_active = actief;
            }
        }
        if set.tekst_tekenen > 0 {
            set.tekst_tekenen -= 1;
        }
        let f = vloei((set.tijd - TEKST_START) / 0.35) * inhoud * zicht * blijft(0.0, 0.25);
        dek(&set.tekst_materiaal, LinearRgba::new(f, f, f, f).into());

        // de blokken bij een beeld zonder land
        if let Some((.., v)) = &set.gebouwd {
            for (f, blok) in v.lijst.iter().zip(&set.blokken) {
                let op = uitloop((set.tijd - LAND_START - f.na) / 0.6) * inhoud;
                if let Ok((mut t, mut z)) = delen.get_mut(*blok) {
                    z.set_if_neq(if op > 0.0 { Visibility::Inherited } else { Visibility::Hidden });
                    t.set_if_neq(f.plek(op));
                }
            }
        }

        // het getal van de Meerderheid boven de streep
        let grens = set.gebouwd.as_ref().filter(|_| op_podium).and_then(|g| g.0.balk);
        if let Ok((mut t, mut z)) = delen.get_mut(set.podium.grens) {
            z.set_if_neq(if grens.is_some() { Visibility::Inherited } else { Visibility::Hidden });
            if let Some(k) = grens {
                let (s, r) = (&bron.podium.indeling.scherm, bron.podium.indeling.scherm.ruimte());
                t.set_if_neq(s.midden() * Transform::from_xyz(vormen::grens_x(k.drempel, k.alle, r.x), r.y * vormen::GRENSGETAL[0], 0.006));
            }
        }

        // de staven op het podium
        let regels = set.gebouwd.as_ref().filter(|_| op_podium).map_or(&[][..], |g| &g.0.regels);
        let indeling = &bron.podium.indeling;
        let plekken = set.gebouwd.as_ref().filter(|_| op_podium)
            .map(|g| indeling.staven.plekken(&ar, &g.0, &indeling.scherm)).unwrap_or_default();
        for (i, s) in set.podium.staven.iter_mut().enumerate() {
            // de tekst van een staaf staat in de cel van zijn regel, en die van regel i hoort bij staaf i
            let Some((r, plek)) = regels.get(i).zip(plekken.iter().find(|p| p.regel == i)) else {
                s.hoogte = 0.0;
                for deel in [s.groep, s.vlek] {
                    if let Ok((_, mut z)) = delen.get_mut(deel) {
                        z.set_if_neq(Visibility::Hidden);
                    }
                }
                continue;
            };
            // andere cijfers terwijl hij staat: hij groeit of zakt ernaartoe
            let doel = plek.hoogte;
            s.hoogte = if set.bron == Bron::Klaar || s.hoogte == 0.0 { doel } else { s.hoogte + (doel - s.hoogte) * (1.0 - (-5.0 * dt).exp()) };
            let op = uitloop((set.tijd - KLEUR_START - i as f32 * 0.09) / 0.7) * boven * blijft(0.0, 0.2);
            for deel in [s.groep, s.vlek] {
                if let Ok((_, mut z)) = delen.get_mut(deel) {
                    z.set_if_neq(if op > 0.0 { Visibility::Inherited } else { Visibility::Hidden });
                }
            }
            // onder het hout zie je hem niet
            // de breedte hangt af van hoeveel er naast elkaar staan
            let breedte = plek.breedte * indeling.staven.verkort(&indeling.scherm, set.podium.camera);
            if s.vorm != Some(breedte) {
                s.vorm = Some(breedte);
                commands.entity(s.romp).insert(Mesh3d(meshes.add(indeling.staven.romp(breedte, ONDER_HOUT))));
                commands.entity(s.label).insert(Mesh3d(meshes.add(indeling.staven.label(breedte, i, VERHOUDING))));
            }
            let voet = indeling.staven.voet(plek, indeling.vloer, &indeling.scherm, set.podium.camera);
            let mut plat = voet.with_scale(Vec3::new(breedte * 1.9, 1.0, indeling.staven.diepte * 3.4));
            plat.translation.y += 0.003;
            for (deel, plek) in [(s.groep, voet), (s.vlek, plat)] {
                if let Ok((mut t, _)) = delen.get_mut(deel) {
                    t.set_if_neq(plek);
                }
            }
            let diep = Transform::from_xyz(0.0, s.hoogte * op - (1.0 - op) * 0.2, 0.0);
            for deel in [s.romp, s.label] {
                if let Ok((mut t, _)) = delen.get_mut(deel) {
                    t.set_if_neq(diep);
                }
            }
            let kleur: Kleur = r.partij.kleur.parse().unwrap_or(gedeeld::sjabloon::GRIJS);
            dek(&s.kleur, srgb(kleur));
            dek(&s.schaduw, Color::BLACK.with_alpha(indeling.schaduw * op));
        }
        if let Some(v) = nieuwe_blokken {
            bouw_blokken(&mut commands, materialen, set, &v);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Waar een punt in de ruimte van een camera in beeld komt: 1 is de bovenrand.
    fn in_beeld(p: Vec3, hoek: f32) -> Vec2 {
        Vec2::new(p.x, p.y) / -p.z / (hoek / 2.0).tan()
    }

    #[test]
    fn het_land_vliegt_van_het_paneel_precies_naar_zijn_plek_op_de_kaart() {
        let studio = (Transform::from_xyz(2.1, 1.7, 6.5).with_rotation(Quat::from_rotation_y(0.31)), 0.257);
        // ook een groter paneel, zoals op het podium
        let paneel = Transform::from_xyz(-0.44, 1.25, 0.1).with_rotation(Quat::from_rotation_y(0.05)).with_scale(Vec3::splat(2.2));
        // een camera die nog op zijn beginwaarde staat, geeft geen onzin
        let (knoop, plek) = vlucht(0.5, (Transform::IDENTITY, 0.257), Transform::IDENTITY, studio, Vec3::ZERO, Vec3::ZERO, 0.01);
        assert!(knoop.is_finite() && plek.is_finite() && plek.translation.z < 0.0);
        for s in gedeeld::kaart::standpunten() {
            let ar = s.provincie.map_or(Arbeeld::Nederland, |provincie| Arbeeld::Provincie { provincie });
            let (midden, schaal, waar) = kadreer(&ar, 0.8, 0.8 * VERHOUDING);
            let anker = waar.extend(0.004);
            let kaart = (crate::camera::transform(&s.stand), s.stand.beeldhoek);
            // een punt van de Kaart op het paneel, zonder de extra dikte
            let op_paneel = |p: Vec3| anker + Quat::from_rotation_x(FRAC_PI_2) * ((p - midden) * schaal);
            for p in [midden, midden + Vec3::new(30.0, 0.0, -40.0), midden + Vec3::new(-25.0, DIKTE, 35.0)] {
                let (knoop, plek) = vlucht(0.0, studio, paneel, kaart, anker, midden, schaal);
                let begin = knoop.transform_point(plek.transform_point(op_paneel(p)));
                assert!(begin.distance(paneel.transform_point(op_paneel(p))) < 1e-3, "begint op de tafel");
                let (knoop, plek) = vlucht(1.0, studio, paneel, kaart, anker, midden, schaal);
                // rekken gaat langs de assen van de camera, dus eerst rekken en dan draaien
                let eind = knoop.scale * plek.transform_point(op_paneel(p));
                let hoort = kaart.0.rotation.inverse() * (p - kaart.0.translation);
                let verschil = in_beeld(eind, studio.1).distance(in_beeld(hoort, kaart.1)) * 540.0;
                assert!(verschil < 0.25, "{}: {verschil} pixels ernaast", s.letter);
            }
        }
    }
}

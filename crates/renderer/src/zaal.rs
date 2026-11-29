//! De Zaal: het model met gebakken licht, de lampen, de reflecties (zie `omgeving.rs`) en de
//! Stoelen die hun kleur uit de Stand halen. De camera volgt de server (zie `camera.rs`).
//!
//! De bestanden komen uit `zaal/maak.sh` (zie `zaal/README.md`). Zonder `--zaal` tekent de
//! Renderer alleen de graphics op een effen achtergrond, zoals in CI.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use bevy::gltf::GltfMaterialName;
use bevy::light::{CascadeShadowConfigBuilder, GlobalAmbientLight};
use bevy::pbr::Lightmap;
use bevy::prelude::*;
use bevy::world_serialization::WorldInstanceReady;
use bevy::color::Mix;
use gedeeld::uitslagindeling::stoelen_van_links_naar_rechts;
use gedeeld::sjabloon::{GRIJS, Kleurovergang, Overgangsvorm};
use gedeeld::{AANTAL_STOELEN, Kleur, Stoel};
use serde::Deserialize;

use crate::afwerking::{Afgewerkt, AfwerkingPlugin};
use crate::omgeving::{self, OmgevingPlugin, Reflecties};
use crate::volging::Standen;
#[cfg(test)]
use crate::{BREEDTE, HOOGTE};
use crate::kleurgolf::{self, Opbouwdeel};
use crate::lichtkaart;

/// De kom van een plafondspot: dat is wat je van onderen ziet. In Cycles straalt daar de lamp zelf;
/// de lens van het model zit erachter. Zie [`spots_stralen`].
const SPOTKOM: &str = "daklicht_spotkom";
/// Hoe fel de kom van een plafondspot straalt: zoals de lens in het model (`spot`, sterkte 14).
const SPOT_STRAALT: LinearRgba = LinearRgba::rgb(14.0, 13.0, 11.2);
/// Het materiaal van het leer van een Stoel: dat deel krijgt de kleur uit de Stand.
const STOEL_LEER: &str = "stoel_leer";
/// Het wapen op de rugleuning: een eigen laag over het leer, die nooit de kleur van de Stoel
/// krijgt en niet meedimt. Het straalt zacht wit, zodat het op elke kleur licht en scherp leest.
const STOEL_WAPEN: &str = "stoel_wapen";
const WAPEN_STRAALT: LinearRgba = LinearRgba::rgb(0.22, 0.22, 0.21);
/// Het groene bordje van de nooduitgang: in het model zo fel dat het in een close-up de aandacht
/// trekt (council-ronde 3), en met een groene gloed bij de deur (ronde 4). Dit deel van zijn licht blijft over.
/// Materialen die uit het vaste deel van het model weg moeten. `middenvak_alu` is in `Zaal_Vast`
/// alleen een voetplaat van 61 cm op de vloer tussen de binnenste poten van de voorzittersbank
/// (x -0,56 tot 0,05). Hij las in de wijde shots als een wit streepje onder de katheder
/// (council-ronde 7), met gebakken licht en ook met alleen live licht. Waar hij lag, is de vloer
/// zwart gebakken: er blijft een smalle donkere streep, zoals de donkere voeten onder de
/// buitenste poten. Die voeten zijn losse onderdelen en blijven.
const ZAAL_WEG: [&str; 1] = ["middenvak_alu"];

const NOODUITGANG: &str = "nooduitgang";
const NOODUITGANG_LICHT: f32 = 0.03;
/// De straal in meter van een vlak licht uit de bak, live als spot: alleen voor de glans.
const VLAK_LICHT_STRAAL: f32 = 0.8;

pub struct ZaalPlugin {
    /// Map met de bestanden uit `zaal/maak.sh`; `None` voor een Renderer zonder Zaal.
    pub map: Option<PathBuf>,
}

impl Plugin for ZaalPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(ZaalKlaar(self.map.is_none()))
            .init_resource::<StoelMaterialen>()
            .init_resource::<Golf>()
            .init_resource::<Opbouwstand>()
            .init_resource::<Zaaldimmer>()
            .init_resource::<Uitlichting>()
            .init_resource::<Titelsterkte>()
            .init_resource::<crate::occlusie::Vloerlicht>()
            .add_systems(
                Update,
                (
                    stel_stof_en_hout_bij,
                    ((herken_stoelen, maak_voorbeeld_stoelen, kleur_stoelen, kleur_voorbeeld_stoelen, licht_stoel_op, kleur_de_bies, verlicht_de_opbouw, zet_sleutellicht, zet_titellicht).chain(), dim_zaal, geef_stoelen_licht),
                )
                    .chain()
                    .after(Afgewerkt),
            );
        if let Some(map) = &self.map {
            app.add_plugins((OmgevingPlugin, AfwerkingPlugin, crate::occlusie::OcclusiePlugin, crate::schil::SchilPlugin, crate::studio::StudioPlugin, crate::lens::LensPlugin))
                .insert_resource(ZaalMap(map.clone()))
                .init_resource::<ModelGeladen>()
                // de schaduwkaart van het sleutellicht: met 1024 px waren de randen getrapt
                .insert_resource(bevy::light::PointLightShadowMap { size: 2048 })
                .insert_resource(GlobalAmbientLight {
                    color: Color::srgb(1.0, 0.95, 0.88),
                    brightness: crate::beeld::BEELD.omgeving,
                    affects_lightmapped_meshes: false,
                })
                .add_systems(Startup, (laad.after(crate::beeld::bouw), zet_lijn_bij_76))
                .add_systems(Update, (stel_materialen_bij, spots_stralen.before(dim_zaal), meld_klaar, toon_lijn_bij_76));
        }
    }
}

#[derive(Resource)]
struct ZaalMap(PathBuf);

/// Of de Zaal klaar is om te tekenen: het model staat in de wereld en de reflecties zijn
/// gefilterd. Zonder Zaal meteen waar.
#[derive(Resource)]
pub struct ZaalKlaar(pub bool);

/// Het model staat in de wereld.
#[derive(Resource, Default)]
struct ModelGeladen(bool);

fn meld_klaar(model: Res<ModelGeladen>, reflecties: Res<Reflecties>, mut klaar: ResMut<ZaalKlaar>) {
    let nu = model.0 && reflecties.klaar;
    if klaar.0 != nu {
        klaar.0 = nu;
    }
}

/// Een Stoel uit het model.
#[derive(Component, Debug)]
pub struct ZaalStoel;

/// Het leer van een Stoel: dit deel krijgt de kleur uit de Stand (Ether / Live).
#[derive(Component, Debug)]
pub struct StoelLeer {
    pub index: usize,
}

/// Schaduw-leer alleen zichtbaar voor de Preview-camera (`Rol::Voorbeeld`, ADR 0005), zodat een
/// klaargezet Stoelbeeld of Graphic al echt in 3D-Preview te zien is zonder Live te raken.
#[derive(Component, Debug)]
struct StoelLeerVoorbeeld {
    index: usize,
}

/// Markeert een `StoelLeer` waarvan de Preview-kopie al bestaat.
#[derive(Component)]
struct HeeftVoorbeeldKopie;

#[allow(clippy::type_complexity)]
fn maak_voorbeeld_stoelen(
    mut commands: Commands,
    rolinfo: Option<Res<crate::Rolinfo>>,
    stoelen: Query<
        (
            Entity,
            &StoelLeer,
            &Mesh3d,
            &MeshMaterial3d<StandardMaterial>,
            &Transform,
            Option<&ChildOf>,
            Option<&Lightmap>,
        ),
        Without<HeeftVoorbeeldKopie>,
    >,
) {
    let is_voorbeeld = rolinfo.is_some_and(|r| r.rol == gedeeld::Rol::Voorbeeld);
    for (e, stoel, mesh, mat, transform, ouder, lightmap) in &stoelen {
        commands.entity(e).insert(HeeftVoorbeeldKopie);
        if !is_voorbeeld {
            commands.entity(e).insert(bevy::camera::visibility::RenderLayers::layer(crate::schil::STOEL_ETHER_LAAG));
            continue;
        }
        // Origineel alleen op de Live-laag; kopie alleen op de Preview-laag
        commands.entity(e).insert(bevy::camera::visibility::RenderLayers::layer(crate::schil::STOEL_ETHER_LAAG));
        let mut kopie = commands.spawn((
            StoelLeerVoorbeeld { index: stoel.index },
            mesh.clone(),
            mat.clone(),
            *transform,
            bevy::camera::visibility::RenderLayers::layer(crate::schil::STOEL_KLAAR_LAAG),
        ));
        if let Some(o) = ouder {
            kopie.insert(ChildOf(o.parent()));
        }
        if let Some(lm) = lightmap {
            kopie.insert(lm.clone());
        }
    }
}

/// Kleurt de Preview-stoelen direct (zonder golf) op basis van `klaar_stoelkleuren`, een
/// klaargezette Graphic met stoelkleuren, of anders de huidige Live-stoelkleuren.
fn kleur_voorbeeld_stoelen(
    standen: Res<Standen>,
    mut leer: Query<(&StoelLeerVoorbeeld, &mut MeshMaterial3d<StandardMaterial>)>,
    nieuw: Query<(), Added<StoelLeerVoorbeeld>>,
    mut materialen: ResMut<Assets<StandardMaterial>>,
    mut pm: ResMut<StoelMaterialen>,
) {
    if leer.is_empty() || (!standen.is_changed() && nieuw.is_empty()) {
        return;
    }
    let Some(origineel) = pm.origineel.clone() else { return };
    let Some(huidig) = &standen.huidig else { return };
    let stand = &huidig.stand;

    let kleuren: Vec<Kleur> = if let Some(sb) = &stand.klaar_stoelbeeld {
        if matches!(sb.bron, gedeeld::Stoelbron::Uit) {
            Vec::new()
        } else {
            stand.klaar_stoelkleuren.clone()
        }
    } else if let Some(klaar) = &stand.klaar {
        if let Some(g_kleuren) = klaar.graphic.stoelkleuren() {
            g_kleuren
        } else {
            stand.stoelkleuren.clone()
        }
    } else {
        stand.stoelkleuren.clone()
    };

    let kracht_u8 = stand
        .klaar_stoelbeeld
        .as_ref()
        .and_then(|sb| sb.kleurkracht)
        .unwrap_or(stand.stijl.kleurkracht);
    let kracht = f32::from(kracht_u8.min(100)) / 100.0;

    for (stoel, mut mat) in &mut leer {
        let gewenst = match kleuren.get(stoel.index).copied() {
            None => origineel.clone(),
            Some(kleur) => match pm.per_kleur.get(&kleur) {
                Some(h) => h.clone(),
                None => {
                    let Some(mut m) = materialen.get(&origineel).cloned() else { continue };
                    m.base_color = leer_bij(kleur, 0.0).into();
                    m.emissive = straling_bij(kleur, kracht, 0.0);
                    let h = materialen.add(m);
                    pm.per_kleur.insert(kleur, h.clone());
                    h
                }
            },
        };
        if mat.0 != gewenst {
            mat.0 = gewenst;
        }
    }
}

/// De bies langs de rand van de rugleuning en de naad over de rugleuning: een donkere tint van het
/// leer van zijn Stoel. In het model zijn ze donkerblauw, en dat bleven ze op een groene of grijze
/// Stoel (council-ronde 6). `naad`: de naad, anders de bies.
#[derive(Component, Debug)]
struct StoelBies {
    index: usize,
    naad: bool,
}

/// De materialen van bies en naad, en hoeveel donkerder dan het leer ze zijn (de bies zoals in het
/// model, de naad iets donkerder, zodat hij als naad in het leer leest).
const STOEL_BIES: &str = "stoel_bies";
const STOEL_NAAD: &str = "stoel_naad";
const BIES_DONKER: f32 = 0.45;
const NAAD_DONKER: f32 = 0.3;

/// Eén materiaal per kleur, gedeeld door alle Stoelen met die kleur.
#[derive(Resource, Default)]
struct StoelMaterialen {
    origineel: Option<Handle<StandardMaterial>>,
    per_kleur: HashMap<Kleur, Handle<StandardMaterial>>,
    /// Een eigen materiaal voor een Stoel midden in de kleurgolf.
    per_stoel: HashMap<usize, Handle<StandardMaterial>>,
}

/// Het gebakken licht van de Stoelen (`stoelkaart.bin`): één kaart, per Stoel een eigen vak. De
/// kaart bewaart alleen licht, geen kleur, dus de Stoelen kunnen nog steeds van kleur wisselen.
/// Een oudere Zaal heeft geen stoelkaart; dan krijgen de Stoelen live licht.
#[derive(Resource, Debug)]
pub struct Stoellicht {
    kaart: Handle<Image>,
    /// Per naam uit het model (`Stoel_<vak>_<rij>_<nummer>`) het vak op de kaart, in UV van glTF.
    vakken: HashMap<String, Rect>,
}

#[derive(Deserialize)]
struct Stoelkaart {
    stoelen: HashMap<String, [f32; 4]>,
}

impl Stoellicht {
    /// Leest `stoelkaart.json` uit `zaal/export.py`.
    pub fn uit_json(tekst: &str, kaart: Handle<Image>) -> Result<Self, String> {
        let k: Stoelkaart = serde_json::from_str(tekst).map_err(|e| e.to_string())?;
        let mut vakken = HashMap::new();
        for (naam, [x0, y0, x1, y1]) in k.stoelen {
            if stoel_uit_naam(&naam).is_none() {
                return Err(format!("geen Stoel: {naam}"));
            }
            let binnen = |v: f32| (0.0..=1.0).contains(&v);
            if ![x0, y0, x1, y1].into_iter().all(binnen) || x0 >= x1 || y0 >= y1 {
                return Err(format!("{naam}: vak buiten de kaart"));
            }
            vakken.insert(naam, Rect::new(x0, y0, x1, y1));
        }
        Ok(Self { kaart, vakken })
    }
}

/// De delen van een Stoel met gebakken licht: het leer en de houten kuip, samen bijna alles wat je
/// ziet. Bevy geeft elk deel met een lichtkaart een eigen plek (vier per groep), en elke groep
/// kost een eigen tekenopdracht; alle zes delen van 150 Stoelen kostte zo 6 ms per beeld. De
/// kleine delen (bies, naad, poten, wapen) krijgen live licht.
const STOEL_GEBAKKEN: [&str; 2] = [STOEL_LEER, "perenhout"];

/// Geeft het leer en de kuip van elke Stoel het gebakken licht uit zijn vak, zodra ze in de
/// wereld komen.
fn geef_stoelen_licht(
    mut commands: Commands,
    licht: Option<Res<Stoellicht>>,
    nieuw: Query<(Entity, &GltfMaterialName), Added<Mesh3d>>,
    ouders: Query<&ChildOf>,
    namen: Query<&Name>,
) {
    let Some(licht) = licht else { return };
    for (e, materiaal) in &nieuw {
        if !STOEL_GEBAKKEN.contains(&materiaal.0.as_str()) {
            continue;
        }
        let vak = ouders
            .iter_ancestors(e)
            .find_map(|a| namen.get(a).ok().and_then(|n| licht.vakken.get(n.as_str())));
        if let Some(vak) = vak {
            commands.entity(e).insert(Lightmap {
                image: licht.kaart.clone(),
                uv_rect: *vak,
                bicubic_sampling: true,
            });
        }
    }
}

/// Een camera uit het model (`standpunten.json`), voor de proeven naast Cycles. De camera van de
/// uitzending komt van de server.
#[cfg(test)]
#[derive(Deserialize, Clone, Debug)]
pub struct Modelcamera {
    pub naam: String,
    pub positie: [f32; 3],
    pub rotatie_xyzw: [f32; 4],
    pub lens_mm: f32,
    pub sensor_mm: f32,
}

#[cfg(test)]
impl Modelcamera {
    pub fn transform(&self) -> Transform {
        let [x, y, z, w] = self.rotatie_xyzw;
        // standpunten.json draait de assen van de wereld al om. De camera houdt haar eigen
        // assen (Blender en Bevy kijken allebei langs de lokale -z), dus nog één keer rechts erbij.
        let q = Quat::from_xyzw(x, y, z, w) * Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);
        Transform::from_translation(Vec3::from(self.positie)).with_rotation(q)
    }

    /// Verticale beeldhoek bij 16:9. De lens geldt voor de breedte van de sensor.
    pub fn fov(&self) -> f32 {
        let horizontaal = 2.0 * (self.sensor_mm / 2.0 / self.lens_mm).atan();
        2.0 * ((horizontaal / 2.0).tan() * HOOGTE as f32 / BREEDTE as f32).atan()
    }
}

#[derive(Deserialize)]
struct Lamp {
    soort: String,
    positie: [f32; 3],
    richting: [f32; 3],
    lumen: f32,
    kleur: [f32; 3],
    kegel: f32,
    zacht: f32,
    live: bool,
}

fn lees_json<T: for<'a> Deserialize<'a>>(map: &Path, naam: &str) -> T {
    let pad = map.join(naam);
    let tekst = std::fs::read_to_string(&pad).unwrap_or_else(|e| panic!("{}: {e}", pad.display()));
    serde_json::from_str(&tekst).unwrap_or_else(|e| panic!("{}: {e}", pad.display()))
}

/// De Stoel bij een naam uit het model, zoals `Stoel_3_2_1`.
pub fn stoel_uit_naam(naam: &str) -> Option<Stoel> {
    let mut delen = naam
        .strip_prefix("Stoel_")?
        .split('_')
        .map(|d| d.parse::<u8>().ok());
    let stoel = Stoel {
        vak: delen.next()??,
        rij: delen.next()??,
        nummer: delen.next()??,
    };
    (delen.next().is_none() && stoel.index().is_some()).then_some(stoel)
}

fn laad(
    mut commands: Commands,
    map: Res<ZaalMap>,
    server: Res<AssetServer>,
    mut images: ResMut<Assets<Image>>,
    mut reflecties: ResMut<Reflecties>,
) {
    let lampen: Vec<Lamp> = lees_json(&map.0, "licht.json");
    let lichtkaart = images.add(lichtkaart::lees(&map.0.join("lichtkaart.bin")));
    let (bin, json) = (map.0.join("stoelkaart.bin"), map.0.join("stoelkaart.json"));
    if bin.exists() && json.exists() {
        let kaart = images.add(lichtkaart::lees(&bin));
        let tekst = std::fs::read_to_string(&json)
            .unwrap_or_else(|e| panic!("{}: {e}", json.display()));
        let licht = Stoellicht::uit_json(&tekst, kaart)
            .unwrap_or_else(|e| panic!("{}: {e}", json.display()));
        info!("gebakken licht voor {} Stoelen", licht.vakken.len());
        commands.insert_resource(licht);
    }
    if !omgeving::zet_neer(&mut commands, &mut images, &mut reflecties, &map.0) {
        warn!(
            "geen omgeving.bin in {}: metaal en glas zonder reflecties (maak het met zaal/maak.sh <map> --alleen-omgeving)",
            map.0.display()
        );
    }

    for l in &lampen {
        let positie = Vec3::from(l.positie);
        let kleur = Color::linear_rgb(l.kleur[0], l.kleur[1], l.kleur[2]);
        if l.live {
            // Daglicht door het glas (alleen een oudere Zaal; de nieuwe heeft het in de bak): van
            // boven, iets schuin, met schaduw van de Stoelen.
            commands.spawn((
                DirectionalLight {
                    color: kleur,
                    illuminance: crate::beeld::BEELD.daglicht_lux,
                    shadow_maps_enabled: true,
                    affects_lightmapped_mesh_diffuse: true,
                    ..default()
                },
                Transform::from_translation(positie)
                    .looking_to(Vec3::new(0.12, -1.0, 0.18), Vec3::Z),
                CascadeShadowConfigBuilder {
                    num_cascades: 3,
                    minimum_distance: 0.1,
                    first_cascade_far_bound: 12.0,
                    maximum_distance: 45.0,
                    overlap_proportion: 0.2,
                }
                .build(),
            ));
            continue;
        }
        // De andere lampen zitten in de bak. Hier verlichten ze alleen wat niet gebakken is,
        // zonder schaduw; op de gebakken vlakken geven ze alleen glans.
        let richting = Vec3::from(l.richting).normalize_or(Vec3::NEG_Y);
        let boven = if richting.y.abs() > 0.99 {
            Vec3::Z
        } else {
            Vec3::Y
        };
        let plek = Transform::from_translation(positie).looking_to(richting, boven);
        if l.soort == "POINT" || l.kegel >= 3.0 {
            commands.spawn((
                PointLight {
                    color: kleur,
                    intensity: l.lumen,
                    range: crate::beeld::BEELD.lamp_bereik,
                    shadow_maps_enabled: false,
                    affects_lightmapped_mesh_diffuse: false,
                    ..default()
                },
                plek,
            ));
        } else {
            let half = (l.kegel / 2.0).min(1.5);
            // Een vlak licht (zoals boven het podium, 20 bij 1,6 m) heeft geen zachte rand in de
            // bak, maar als één spot gaf het een glanskegel met een harde rand: een lichte vlek met
            // een gebogen rand op de voorwand. Daarom valt zijn glans vanaf het midden geleidelijk
            // af, en is de bron zo groot dat de glans breed en zacht is.
            let vlak = l.soort == "AREA";
            let zacht = if vlak { 1.0 } else { l.zacht };
            commands.spawn((
                SpotLight {
                    color: kleur,
                    intensity: l.lumen,
                    range: crate::beeld::BEELD.lamp_bereik,
                    radius: if vlak { VLAK_LICHT_STRAAL } else { 0.0 },
                    outer_angle: half,
                    inner_angle: half * (1.0 - zacht).clamp(0.0, 1.0),
                    shadow_maps_enabled: false,
                    affects_lightmapped_mesh_diffuse: false,
                    ..default()
                },
                plek,
            ));
        }
    }

    let wereld = server.load(GltfAssetLabel::Scene(0).from_asset("zaal.glb"));
    commands.spawn(WorldAssetRoot(wereld)).observe(
        move |klaar: On<WorldInstanceReady>,
              mut commands: Commands,
              kinderen: Query<&Children>,
              namen: Query<&Name>,
              meshes: Query<(), With<Mesh3d>>,
              materiaalnamen: Query<&GltfMaterialName>,
              mut geladen: ResMut<ModelGeladen>| {
            let mut gebakken = 0;
            let mut stoelen = 0;
            for e in kinderen.iter_descendants(klaar.entity) {
                stoelen += namen
                    .get(e)
                    .is_ok_and(|n| stoel_uit_naam(n.as_str()).is_some())
                    as usize;
                if namen.get(e).is_ok_and(|n| n.as_str() == "Zaal_Vast") {
                    for d in kinderen.iter_descendants(e).chain([e]) {
                        if materiaalnamen.get(d).is_ok_and(|m| ZAAL_WEG.contains(&m.0.as_str())) {
                            commands.entity(d).despawn();
                            continue;
                        }
                        if meshes.contains(d) {
                            commands.entity(d).insert((
                                Lightmap {
                                    image: lichtkaart.clone(),
                                    uv_rect: Rect::new(0.0, 0.0, 1.0, 1.0),
                                    bicubic_sampling: true,
                                },
                                crate::schil::Splitsen,
                            ));
                            gebakken += 1;
                        }
                    }
                }
                if namen.get(e).is_ok_and(|n| crate::schil::in_de_schil_volgens_naam(n.as_str())) {
                    for d in kinderen.iter_descendants(e).chain([e]) {
                        if meshes.contains(d) {
                            commands.entity(d).insert(crate::schil::naar_de_schil());
                        }
                    }
                }
            }
            info!("Zaal geladen: {gebakken} delen met gebakken licht, {stoelen} Stoelen");
            geladen.0 = true;
        },
    );
}

/// Merkt de Stoelen in het model en hun leer, zodra ze in de wereld komen.
fn herken_stoelen(
    mut commands: Commands,
    nieuwe_namen: Query<(Entity, &Name), Added<Name>>,
    nieuwe_materialen: Query<(Entity, &GltfMaterialName), Added<GltfMaterialName>>,
    ouders: Query<&ChildOf>,
    namen: Query<&Name>,
) {
    for (e, naam) in &nieuwe_namen {
        if stoel_uit_naam(naam.as_str()).is_some() {
            commands.entity(e).insert(ZaalStoel);
        }
    }
    for (e, materiaal) in &nieuwe_materialen {
        if ![STOEL_LEER, STOEL_BIES, STOEL_NAAD].contains(&materiaal.0.as_str()) {
            continue;
        }
        let stoel = ouders
            .iter_ancestors(e)
            .find_map(|a| namen.get(a).ok().and_then(|n| stoel_uit_naam(n.as_str())));
        if let Some(index) = stoel.and_then(|s| s.index()) {
            if materiaal.0 == STOEL_LEER {
                commands.entity(e).insert(StoelLeer { index });
            } else {
                commands.entity(e).insert(StoelBies { index, naad: materiaal.0 == STOEL_NAAD });
            }
        }
    }
}

/// Geeft de bies en de naad van elke Stoel een donkere tint van zijn leer, ook midden in een
/// kleurgolf: per materiaal van het leer één materiaal voor de bies en één voor de naad.
#[allow(clippy::type_complexity)]
fn kleur_de_bies(
    leer: Query<(&StoelLeer, &MeshMaterial3d<StandardMaterial>)>,
    mut bies: Query<(&StoelBies, &mut MeshMaterial3d<StandardMaterial>), Without<StoelLeer>>,
    mut materialen: ResMut<Assets<StandardMaterial>>,
    mut per_leer: Local<HashMap<(AssetId<StandardMaterial>, bool), Handle<StandardMaterial>>>,
    mut origineel: Local<[Option<Handle<StandardMaterial>>; 2]>,
    mut leer_van: Local<Vec<Option<AssetId<StandardMaterial>>>>,
) {
    if bies.is_empty() {
        return;
    }
    for (b, m) in &bies {
        let o = &mut origineel[b.naad as usize];
        if o.is_none() {
            *o = Some(m.0.clone());
        }
    }
    leer_van.clear();
    leer_van.resize(AANTAL_STOELEN, None);
    for (s, m) in &leer {
        if let Some(l) = leer_van.get_mut(s.index) {
            *l = Some(m.0.id());
        }
    }
    // materialen van leer dat niet meer gebruikt wordt, kunnen weg
    per_leer.retain(|(id, _), _| leer_van.contains(&Some(*id)));
    let gebruikt: std::collections::HashSet<AssetId<StandardMaterial>> = leer_van.iter().flatten().copied().collect();
    for id in gebruikt {
        let Some((kleur, straling)) = materialen.get(id).map(|m| (LinearRgba::from(m.base_color), m.emissive)) else {
            continue;
        };
        for naad in [false, true] {
            let Some(basis) = origineel[naad as usize].clone() else { continue };
            let donker = if naad { NAAD_DONKER } else { BIES_DONKER };
            let (kleur, straling) = ((kleur * donker).with_alpha(1.0), straling * donker);
            let h = match per_leer.get(&(id, naad)) {
                Some(h) => h.clone(),
                None => {
                    let Some(mut m) = materialen.get(&basis).cloned() else { continue };
                    // de naad heeft een blauwe textuur: zonder, dan is hij effen de tint van het leer
                    m.base_color_texture = None;
                    let h = materialen.add(m);
                    per_leer.insert((id, naad), h.clone());
                    h
                }
            };
            if materialen.get(&h).is_some_and(|m| LinearRgba::from(m.base_color) != kleur || m.emissive != straling)
                && let Some(mut m) = materialen.get_mut(&h)
            {
                m.base_color = kleur.into();
                m.emissive = straling;
            }
        }
    }
    for (b, mut m) in &mut bies {
        let Some(h) = leer_van.get(b.index).copied().flatten().and_then(|id| per_leer.get(&(id, b.naad))) else { continue };
        if m.0 != *h {
            m.0 = h.clone();
        }
    }
}

/// De kleurgolf: waar elke Stoel vandaan komt, waar hij heen gaat en hoe ver de golf is.
#[derive(Resource, Default)]
struct Golf {
    /// Er is al een Stand op de Stoelen gezet. Daarvoor (de eerste Stand na het opstarten) komt
    /// de kleur meteen, zonder golf (ADR 0001).
    begonnen: bool,
    /// Wat elke Stoel toonde toen de golf begon (lineair), in de volgorde van [`Stoel::alle`].
    van: Vec<LinearRgba>,
    /// Hoe fel elke Stoel toen straalde.
    van_straalt: Vec<LinearRgba>,
    /// De kleur uit de Stand per Stoel; `None`: het eigen leer.
    naar: Vec<Option<Kleur>>,
    /// Plaats van elke Stoel van links naar rechts in beeld.
    rang: Vec<usize>,
    vorm: Overgangsvorm,
    tijd: f32,
    /// De duur van de overgang; bij de Opbouw de tijd per Partij.
    duur: f32,
    /// De stappen van de Opbouw.
    opbouw: kleurgolf::Opbouw,
    bezig: bool,
    /// De Kleurkracht (0 tot 1) waarmee de materialen per kleur gemaakt zijn.
    kracht: f32,
    /// En de nabijheid van de camera ([`crate::lens::Nabijheid`]).
    nabij: f32,
    /// Het volgnummer van de laatste `Toon` in de Ether, zodat een nieuwe `Toon` met `Opbouw`
    /// altijd opnieuw opbouwt (ook als de vorige Graphic, zoals Zetelbalk, al dezelfde eindkleuren
    /// op de Stoelen had staan).
    laatste_toon: Option<u64>,
}

/// Waar een Stoel in de Kleurovergang is.
enum Stoelstand {
    /// Nog niet aan de beurt: hij houdt wat hij had.
    Wacht,
    /// Onderweg: dit leer en deze straling.
    Onderweg(LinearRgba, LinearRgba),
    /// Klaar: de nieuwe kleur.
    Klaar,
}

impl Golf {
    /// Waar Stoel `i` nu is. `lineair` en `straalt` geven het leer en de straling van een kleur.
    fn stand(
        &self,
        i: usize,
        lineair: impl Fn(Option<Kleur>) -> LinearRgba,
        straalt: impl Fn(Option<Kleur>) -> LinearRgba,
    ) -> Stoelstand {
        if !self.bezig {
            return Stoelstand::Klaar;
        }
        let (van, van_straalt, naar) = (self.van[i], self.van_straalt[i], self.naar[i]);
        let meng = |a: LinearRgba, a_straalt: LinearRgba, b: Option<Kleur>, f: f32| {
            Stoelstand::Onderweg(a.mix(&lineair(b), f), a_straalt.mix(&straalt(b), f))
        };
        match self.vorm {
            Overgangsvorm::Golf | Overgangsvorm::Vervagen => {
                let f = kleurgolf::voortgang(self.vorm, self.rang[i], AANTAL_STOELEN - 1, self.tijd, self.duur);
                if f >= 1.0 || van == lineair(naar) {
                    Stoelstand::Klaar
                } else if f <= 0.0 {
                    Stoelstand::Wacht
                } else {
                    meng(van, van_straalt, naar, f)
                }
            }
            Overgangsvorm::Opbouw => {
                let wacht = leeg_leer();
                match self.opbouw.deel(i, self.tijd) {
                    Opbouwdeel::Donker(f) if f <= 0.0 => Stoelstand::Wacht,
                    // zonder kleur gaat hij meteen naar zijn eigen leer
                    Opbouwdeel::Donker(f) if naar.is_none() && f >= 1.0 => Stoelstand::Klaar,
                    Opbouwdeel::Donker(f) if naar.is_none() => meng(van, van_straalt, None, f),
                    // donker zonder straling
                    Opbouwdeel::Donker(f) => {
                        Stoelstand::Onderweg(van.mix(&wacht, f), van_straalt.mix(&LinearRgba::BLACK, f))
                    }
                    Opbouwdeel::Oplichten(f) => {
                        let t = self.tijd;
                        let (g, d, a) = (self.opbouw.gloed(i, t), self.opbouw.gedimd(i, t), self.opbouw.actief(i, t));
                        if f >= 1.0 && g <= 0.0 && d <= 0.0 && a <= 0.0 {
                            return Stoelstand::Klaar;
                        }
                        // eerst de kleur (zolang ze aan de beurt is lichter), dan gedimd naar
                        // grijs, dan de flits van de stap
                        let gedimd = naar.map_or(lineair(None), gedimd_leer);
                        let kleur = naar.map_or(lineair(None), |k| lineair(Some(k)).mix(&actief_leer(k, self.nabij), a));
                        let leer = wacht
                            .mix(&kleur, f)
                            .mix(&gedimd, d)
                            .mix(&lineair(Some(Kleur { r: 255, g: 255, b: 255 })), GLOED_LICHT * g);
                        let eigen = naar.filter(|k| *k != GRIJS).map_or(LinearRgba::BLACK, |k| gekalibreerd(k, 0.0));
                        let straling = LinearRgba::BLACK.mix(&straalt(naar), f) * (1.0 - d) + eigen * (GLOED_STRAALT * g + NAGLOED_STRAALT * a);
                        Stoelstand::Onderweg(leer, straling)
                    }
                }
            }
        }
    }

    /// Hoe lang de overgang in zijn geheel duurt.
    fn totaal(&self) -> f32 {
        match self.vorm {
            Overgangsvorm::Opbouw => self.opbouw.duur(),
            _ => self.duur,
        }
    }
}

/// Waar de Opbouw in de Zaal is, voor het grote label ([`gedeeld::sjabloon::Bloksoort::Opbouwlabel`])
/// en de Partijlabels die op het eind wachten.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct Opbouwstand {
    /// Er loopt een Opbouw.
    pub bezig: bool,
    /// De kleur die nu oplicht, met de seconden sinds hij begon; `None` als de Stoelen nog donker
    /// worden.
    pub stap: Option<(Kleur, f32)>,
    /// Seconden per Partij.
    pub per_stap: f32,
}

/// Een Stoel die niet meedoet ([`GRIJS`] in de Stand: geen Partij, niet uitgelicht, geen stem)
/// is in de Zaal donkergrijs en straalt niet, zodat de gekleurde Stoelen eruit springen. Niet
/// zwart: dat las als "daar zit niemand" (council-ronde 3). Het grijs zelf blijft voor de Graphics.
const STOEL_UIT: Kleur = Kleur { r: 0x4c, g: 0x4f, b: 0x55 };

/// Hoe een partijkleur leer wordt, zodat de Stoel in beeld de kleur van de Partij heeft en niet
/// een zalmkleurige of bleke variant ervan (council-ronde 3). Het gebakken licht, de belichting en
/// de toonweergave maken een kleur donkerder en grijzer, en een lichte kleur meer dan een donkere.
/// Het leer krijgt hem daarom lichter en voller mee, naar de lichtheid L van de kleur (Oklab, 0
/// tot 1): de lichtheid keer `licht + licht_l * L`, de kleurigheid keer `kleur + kleur_l * L +
/// kleur_c * C`. Gemeten op de render van Standpunt A met 24 kleuren verspreid over alle Stoelen,
/// ook de achterste rij; per kleur een paar keer bijgesteld tot het beeld klopte, en daar deze
/// rechte lijn door gelegd (`scripts/kleurmeting/`, council-ronde 4). Gemeten bij Kleurkracht 50,
/// de standaard; hoger straalt het leer iets meer ([`KLEUR_STRAALT`]).
///
/// Van dichtbij ([`crate::lens::Nabijheid`] 1, Partij uitgelicht en de Persoonskaart) staat een
/// Stoel recht in het licht en is er minder nodig: zonder dat werd D66-groen neonlimoen. Daar is
/// het licht keer `nabij_licht`, de extra kleurigheid keer `nabij_kleur` en de straling keer
/// `nabij_straalt`, gemeten bij D66, CDA en PVV; daartussen vloeiend. Van dichtbij straalt het
/// leer niet: met straling leek een gekleurde Stoel in een close-up zelf licht te geven, zonder
/// verloop van licht naar schaduw over de rugleuning (council-ronde 4). De kleur komt daar alleen
/// uit het leer en het licht.
#[derive(Clone, Copy, Debug)]
struct Kalibratie {
    licht: f32,
    licht_l: f32,
    kleur: f32,
    kleur_l: f32,
    kleur_c: f32,
    /// Het leer: de gekalibreerde kleur keer dit. De leertextuur zelf is licht (0,7 tot 1).
    albedo: f32,
    /// Hoe fel het leer altijd in zijn eigen kleur straalt, bovenop het licht uit de bak: zo houdt
    /// het zijn kleur ook waar de bak donker is.
    straalt: f32,
    nabij_licht: f32,
    nabij_kleur: f32,
    nabij_straalt: f32,
}

const KALIBRATIE: Kalibratie = Kalibratie {
    licht: 0.87,
    licht_l: 0.88,
    kleur: 0.2,
    kleur_l: 3.1,
    kleur_c: -1.5,
    albedo: 0.6,
    straalt: 0.11,
    nabij_licht: 0.7,
    nabij_kleur: 0.25,
    nabij_straalt: 0.0,
};

/// De kalibratie, of voor het meten (`scripts/kleurmeting/`) een andere uit
/// `UITSLAGAVOND_KAL`: de tien getallen van [`Kalibratie`] met komma's ertussen.
fn kalibratie() -> Kalibratie {
    static K: std::sync::OnceLock<Kalibratie> = std::sync::OnceLock::new();
    *K.get_or_init(|| {
        let Ok(t) = std::env::var("UITSLAGAVOND_KAL") else { return KALIBRATIE };
        let v: Vec<f32> = t.split(',').filter_map(|x| x.trim().parse().ok()).collect();
        let [licht, licht_l, kleur, kleur_l, kleur_c, albedo, straalt, nabij_licht, nabij_kleur, nabij_straalt] =
            v[..]
        else {
            warn!("UITSLAGAVOND_KAL heeft geen tien getallen: de gewone kalibratie");
            return KALIBRATIE;
        };
        Kalibratie { licht, licht_l, kleur, kleur_l, kleur_c, albedo, straalt, nabij_licht, nabij_kleur, nabij_straalt }
    })
}

/// Voor het meten per kleur (`scripts/kleurmeting/`): uit `UITSLAGAVOND_KAL_PER` de factoren op
/// lichtheid en kleurigheid van losse kleuren, als `rrggbb:licht:kleur` met `;` ertussen.
fn kalibratie_per_kleur() -> &'static HashMap<Kleur, (f32, f32)> {
    static K: std::sync::OnceLock<HashMap<Kleur, (f32, f32)>> = std::sync::OnceLock::new();
    K.get_or_init(|| {
        let t = std::env::var("UITSLAGAVOND_KAL_PER").unwrap_or_default();
        t.split(';')
            .filter_map(|d| {
                let v: Vec<&str> = d.split(':').collect();
                let k: Kleur = format!("#{}", v.first()?).parse().ok()?;
                Some((k, (v.get(1)?.parse().ok()?, v.get(2)?.parse().ok()?)))
            })
            .collect()
    })
}

/// Een kleur met zijn lichtheid en kleurigheid (Oklab) keer deze factoren, lineair. Een kanaal
/// onder nul wordt nul; boven 1 mag, want het leer krijgt maar een deel ervan.
fn in_oklab(k: Kleur, licht: f32, kleur: f32) -> LinearRgba {
    let mut c = Oklcha::from(Srgba::rgb_u8(k.r, k.g, k.b));
    c.lightness *= licht;
    c.chroma *= kleur;
    let l = LinearRgba::from(c);
    LinearRgba::rgb(l.red.max(0.0), l.green.max(0.0), l.blue.max(0.0))
}

/// De factoren op lichtheid en kleurigheid voor deze kleur, zie [`Kalibratie`].
fn factoren(k: Kleur) -> (f32, f32) {
    let kal = kalibratie();
    let c = Oklcha::from(Srgba::rgb_u8(k.r, k.g, k.b));
    (kal.licht + kal.licht_l * c.lightness, (kal.kleur + kal.kleur_l * c.lightness + kal.kleur_c * c.chroma).max(1.0))
}

/// Een partijkleur zoals het leer hem meekrijgt (lineair) bij deze nabijheid van de camera (0 tot
/// 1), zie [`Kalibratie`].
fn gekalibreerd(k: Kleur, nabij: f32) -> LinearRgba {
    let kal = kalibratie();
    let (licht, kleur) = kalibratie_per_kleur().get(&k).copied().unwrap_or_else(|| factoren(k));
    let licht = licht * (1.0 - (1.0 - kal.nabij_licht) * nabij);
    let kleur = 1.0 + (kleur - 1.0) * (1.0 - (1.0 - kal.nabij_kleur) * nabij);
    let vol = 1.0 - (1.0 - BREED_VERZADIGING) * (1.0 - nabij) - (1.0 - NABIJ_VERZADIGING) * nabij;
    in_oklab(k, licht, kleur * vol)
}

/// In een wijd shot is de kleur van het leer minder vol dan de kalibratie zegt: met de volle kleur
/// lazen de Stoelen als snoepkleurig (council-ronde 4), en met 0,88 nog steeds tegen de donkere
/// Zaal (ronde 5). Van dichtbij geldt dit niet.
const BREED_VERZADIGING: f32 = 0.64;
/// Van dichtbij: zoveel van de kleurigheid van het leer.
const NABIJ_VERZADIGING: f32 = 0.74;

/// De kleur van het leer bij een kleur uit de Stand (lineair), in het totaalbeeld.
#[cfg(test)]
fn leer_in_de_zaal(k: Kleur) -> LinearRgba {
    leer_bij(k, 0.0)
}

/// De kleur van het leer bij een kleur uit de Stand en deze nabijheid van de camera (lineair).
fn leer_bij(k: Kleur, nabij: f32) -> LinearRgba {
    if k == GRIJS {
        return in_oklab(STOEL_UIT, 1.0, 1.0) * kalibratie().albedo;
    }
    gekalibreerd(k, nabij) * kalibratie().albedo
}

/// Hoe het leer straalt bij een kleur uit de Stand, deze Kleurkracht (0 tot 1) en deze nabijheid
/// van de camera. Een Stoel die niet meedoet straalt niet.
fn straling_bij(k: Kleur, kracht: f32, nabij: f32) -> LinearRgba {
    if k == GRIJS {
        return LinearRgba::BLACK;
    }
    let kal = kalibratie();
    gekalibreerd(k, nabij) * ((kal.straalt + kracht * KLEUR_STRAALT) * (1.0 - (1.0 - kal.nabij_straalt) * nabij))
}

/// Bij de Opbouw staan de Stoelen op drie lichtheden: de Partij die aan de beurt is het lichtst en
/// vol in haar kleur, "al geweest" daaronder in grijs, en leeg (nog niet aan de beurt) het
/// donkerst, in blauwgrijs. Met "al geweest" donker leken gedimde donkere Partijen (PVV, JA21) op
/// lege Stoelen (council-ronde 4); met middengrijs (lichtheid 0,56) was het grijs het lichtste vlak
/// in de Zaal en kwam JA21-blauw er nauwelijks bovenuit (ronde 6). Nu is het grijs voor elke Partij
/// even licht (Oklab-lichtheid [`GEDIMD_L`], ongeveer 60 procent van de actieve Partij), met
/// [`GEDIMD_ZWEEM`] van haar kleurigheid, nooit meer dan [`GEDIMD_HOOGSTE_C`]: met een zweem tot
/// 0,03 lazen de gedimde Partijen als pastelkleuren (ronde 5). Met lichtheid 0,42 en bijna geen
/// kleur waren "al geweest" (RGB 22, 25, 26) en leeg (24, 33, 42) na compressie niet uit elkaar te
/// houden (ronde 7): nu iets lichter, met een spoor van de eigen kleur.
const GEDIMD_L: f32 = 0.52;
const GEDIMD_ZWEEM: f32 = 0.2;
const GEDIMD_HOOGSTE_C: f32 = 0.02;
/// De lege Stoelen in de Opbouw: donker blauwgrijs leer, duidelijk donkerder dan "al geweest".
/// Met de wachtkleur uit de Stand (#303030, nog donkerder gemaakt) stonden ze als zwarte gaten in
/// de banken (council-ronde 5). De wachtkleur zelf blijft voor de Graphics.
const OPBOUW_LEEG: Kleur = Kleur { r: 0x2a, g: 0x31, b: 0x40 };
/// De Partij die aan de beurt is, heeft minstens deze lichtheid (Oklab, voor het leer): een
/// donkere partijkleur (JA21, PVV) wordt zolang lichter in haar eigen tint, zodat ze ook naast
/// "al geweest" het lichtst is. Aan het eind krijgt ze haar gewone kleur terug.
const ACTIEF_L: f32 = 0.7;

/// Het leer van een gedimde Partij in de Opbouw (lineair).
fn gedimd_leer(k: Kleur) -> LinearRgba {
    let c = Oklcha::from(Srgba::rgb_u8(k.r, k.g, k.b));
    let grijs = Oklcha::new(GEDIMD_L, (c.chroma * GEDIMD_ZWEEM).min(GEDIMD_HOOGSTE_C), c.hue, 1.0);
    let l = LinearRgba::from(grijs);
    LinearRgba::rgb(l.red.max(0.0), l.green.max(0.0), l.blue.max(0.0)) * kalibratie().albedo
}

/// Het leer van een lege Stoel in de Opbouw (lineair).
fn leeg_leer() -> LinearRgba {
    in_oklab(OPBOUW_LEEG, 1.0, 1.0) * kalibratie().albedo
}

/// Het leer van de Partij die in de Opbouw aan de beurt is (lineair): haar kleur, met minstens
/// [`ACTIEF_L`] lichtheid.
fn actief_leer(k: Kleur, nabij: f32) -> LinearRgba {
    let mut c = Oklcha::from(gekalibreerd(k, nabij));
    c.lightness = c.lightness.max(ACTIEF_L);
    let l = LinearRgba::from(c);
    LinearRgba::rgb(l.red.max(0.0), l.green.max(0.0), l.blue.max(0.0)) * kalibratie().albedo
}

/// Hoe fel het leer bij Kleurkracht 100 extra straalt in zijn eigen kleur. Laag, anders leest
/// de stof als plastic dat zelf licht geeft.
const KLEUR_STRAALT: f32 = 0.12;
/// Bij de Opbouw: hoeveel de Partij die aan de beurt is naar wit opschuift, en hoe fel ze extra
/// straalt in haar eigen kleur.
const GLOED_LICHT: f32 = 0.3;
const GLOED_STRAALT: f32 = 0.4;
/// Na de flits gloeit de Partij die aan de beurt is zo fel na in haar eigen kleur, tot haar stap
/// voorbij is: zo blijft het blok te vinden als de flits weg is (council-ronde 6).
const NAGLOED_STRAALT: f32 = 0.16;
/// Hoeveel licht de rest van de Zaal bij Kleurkracht 100 overhoudt, zolang er Stoelen gekleurd
/// zijn. Daartussen daalt het licht in gelijke stappen voor het oog: bij 50 ongeveer 40 procent.
/// Met een tiende (bij 50 een derde) waren de wijde shots na compressie te donker, met tapijt en
/// banken die wegzakten (council-ronde 6); de gekleurde Stoelen springen er nog steeds uit.
const MINSTE_LICHT: f32 = 0.16;

/// De Kleurkracht van de Ether, van 0 tot 1 (inclusief losse Stoelbeeld-override uit ADR 0005).
fn kleurkracht(standen: &Standen) -> f32 {
    let k = standen.huidig.as_ref().map_or(gedeeld::sjabloon::KLEURKRACHT, |s| {
        s.stand.ether_kleurkracht.unwrap_or_else(|| s.stand.stijl_van_ether().kleurkracht)
    });
    f32::from(k.min(100)) / 100.0
}

/// De Kleurovergang van de Stand en hoe lang die duurt, in seconden.
fn kleurovergang(standen: &Standen) -> (Overgangsvorm, f32) {
    let (overgang, snelheid) = standen
        .huidig
        .as_ref()
        .map_or((Kleurovergang::default(), 100), |s| (s.stand.kleurovergang, s.stand.stijl_van_ether().snelheid));
    (overgang.vorm, kleurgolf::duur(overgang, snelheid))
}

/// Geeft elke Stoel de kleur uit de Stand. Na de eerste Stand gaat dat als een golf van links
/// naar rechts (zie `kleurgolf.rs`); Stoelen die gelijk blijven, veranderen niet. Zonder kleur
/// in de Stand krijgt de Stoel zijn eigen leer terug.
#[allow(clippy::too_many_arguments)]
fn kleur_stoelen(
    standen: Res<Standen>,
    tijd: Res<Time>,
    mut leer: Query<(&StoelLeer, &mut MeshMaterial3d<StandardMaterial>)>,
    nieuw_leer: Query<(), Added<StoelLeer>>,
    mut materialen: ResMut<Assets<StandardMaterial>>,
    mut pm: ResMut<StoelMaterialen>,
    mut golf: ResMut<Golf>,
    mut opbouwstand: ResMut<Opbouwstand>,
    nabijheid: Option<Res<crate::lens::Nabijheid>>,
) {
    let veranderd = standen.is_changed() || !nieuw_leer.is_empty();
    let nabij = nabijheid.map_or(0.0, |n| n.0);
    if !veranderd && !golf.bezig && nabij == golf.nabij {
        return;
    }
    let Some(origineel) = pm
        .origineel
        .clone()
        .or_else(|| leer.iter().next().map(|(_, m)| m.0.clone()))
    else {
        return;
    };
    pm.origineel = Some(origineel.clone());
    let Some(eigen_leer) = materialen.get(&origineel).map(|m| LinearRgba::from(m.base_color))
    else {
        return;
    };
    // van dichtbij anders (zie Kalibratie)
    let lineair = |k: Option<Kleur>| k.map_or(eigen_leer, |k| leer_bij(k, nabij));
    // Het leer straalt zacht in zijn eigen kleur, naar de Kleurkracht; het eigen leer en een
    // Stoel die niet meedoet niet.
    let kracht = kleurkracht(&standen);
    let straalt = |k: Option<Kleur>| k.map_or(LinearRgba::BLACK, |k| straling_bij(k, kracht, nabij));
    if kracht != golf.kracht || nabij != golf.nabij {
        // een andere Kleurkracht of camera: de materialen per kleur zijn anders
        for (kleur, h) in &pm.per_kleur {
            if let Some(mut m) = materialen.get_mut(h) {
                m.base_color = lineair(Some(*kleur)).into();
                m.emissive = straalt(Some(*kleur));
            }
        }
        (golf.kracht, golf.nabij) = (kracht, nabij);
    }
    if golf.rang.is_empty() {
        let mut rang = vec![0; AANTAL_STOELEN];
        for (r, i) in stoelen_van_links_naar_rechts().into_iter().enumerate() {
            rang[i] = r;
        }
        golf.rang = rang;
    }

    // De golf loopt verder; een nieuwe golf begint hieronder op nul.
    if golf.bezig {
        golf.tijd += tijd.delta_secs();
    }
    if veranderd {
        let kleuren = standen
            .huidig
            .as_ref()
            .map(|s| s.stand.stoelkleuren.as_slice())
            .unwrap_or_default();
        let doel: Vec<Option<Kleur>> = (0..AANTAL_STOELEN).map(|i| kleuren.get(i).copied()).collect();
        let ether_toon = standen.huidig.as_ref().and_then(|s| s.stand.ether.as_ref()).map(|e| e.getoond);
        if !golf.begonnen || !nieuw_leer.is_empty() {
            golf.van = doel.iter().map(|k| lineair(*k)).collect();
            golf.van_straalt = doel.iter().map(|k| straalt(*k)).collect();
            golf.naar = doel;
            golf.bezig = false;
            golf.begonnen = standen.huidig.is_some();
            golf.laatste_toon = ether_toon;
        } else {
            let (vorm, duur) = kleurovergang(&standen);
            // Opbouw overslaan: dezelfde kleuren, de rest met een andere overgang
            let overslaan = golf.bezig && golf.vorm == Overgangsvorm::Opbouw && vorm != Overgangsvorm::Opbouw;
            // Nieuwe Toon met Opbouw: altijd opnieuw opbouwen, ook als de vorige Graphic al
            // dezelfde eindkleuren op de Stoelen had (bijv. Zetelbalk → Zetelverdeling).
            let nieuwe_opbouw = vorm == Overgangsvorm::Opbouw
                && ether_toon.is_some()
                && ether_toon != golf.laatste_toon
                && doel.iter().any(Option::is_some);
            golf.laatste_toon = ether_toon;
            if doel != golf.naar || overslaan || nieuwe_opbouw {
                // vanaf wat nu te zien is, ook midden in een vorige golf
                let nu: Vec<(LinearRgba, LinearRgba)> = (0..AANTAL_STOELEN)
                    .map(|i| match golf.stand(i, &lineair, &straalt) {
                        Stoelstand::Wacht => (golf.van[i], golf.van_straalt[i]),
                        Stoelstand::Onderweg(k, st) => (k, st),
                        Stoelstand::Klaar => (lineair(golf.naar[i]), straalt(golf.naar[i])),
                    })
                    .collect();
                (golf.van, golf.van_straalt) = nu.into_iter().unzip();
                golf.naar = doel;
                golf.tijd = 0.0;
                (golf.vorm, golf.duur) = (vorm, duur);
                golf.opbouw = if vorm == Overgangsvorm::Opbouw {
                    kleurgolf::Opbouw::nieuw(&golf.naar, &golf.rang, duur)
                } else {
                    kleurgolf::Opbouw::default()
                };
                golf.bezig = true;
            }
        }
    }

    for (stoel, mut materiaal) in &mut leer {
        let i = stoel.index;
        let (true, Some(naar)) = (i < golf.van.len(), golf.naar.get(i).copied()) else {
            continue;
        };
        let gewenst = match golf.stand(i, &lineair, &straalt) {
            Stoelstand::Klaar => match naar {
                None => origineel.clone(),
                Some(kleur) => match pm.per_kleur.get(&kleur) {
                    Some(h) => h.clone(),
                    None => {
                        let Some(mut m) = materialen.get(&origineel).cloned() else {
                            continue;
                        };
                        m.base_color = lineair(Some(kleur)).into();
                        m.emissive = straalt(Some(kleur));
                        let h = materialen.add(m);
                        pm.per_kleur.insert(kleur, h.clone());
                        h
                    }
                },
            },
            // nog niet aan de beurt: hij houdt wat hij had
            Stoelstand::Wacht => continue,
            // midden in de golf: een eigen materiaal voor deze Stoel, tot hij klaar is
            Stoelstand::Onderweg(kleur, straling) => {
            let h = match pm.per_stoel.get(&i) {
                Some(h) => h.clone(),
                None => {
                    let Some(m) = materialen.get(&origineel).cloned() else {
                        continue;
                    };
                    let h = materialen.add(m);
                    pm.per_stoel.insert(i, h.clone());
                    h
                }
            };
            if let Some(mut m) = materialen.get_mut(&h) {
                m.base_color = kleur.into();
                m.emissive = straling;
            }
            h
            }
        };
        if materiaal.0 != gewenst {
            materiaal.0 = gewenst;
        }
    }
    if golf.bezig && golf.tijd >= golf.totaal() {
        golf.bezig = false;
        golf.van = golf.naar.iter().map(|k| lineair(*k)).collect();
        golf.van_straalt = golf.naar.iter().map(|k| straalt(*k)).collect();
    }
    let stand = if golf.bezig && golf.vorm == Overgangsvorm::Opbouw {
        Opbouwstand {
            bezig: true,
            stap: golf.opbouw.stap(golf.tijd).map(|(k, t)| (golf.opbouw.stappen[k], t)),
            per_stap: golf.opbouw.per_stap,
        }
    } else {
        Opbouwstand::default()
    };
    if *opbouwstand != stand {
        *opbouwstand = stand;
    }
}

/// De lichtkring onder de Partij die in de Opbouw aan de beurt is: licht op de vloer onder haar
/// blok ([`crate::occlusie::Vloerlicht`]), dat met de flits van de stap opkomt en daarna zacht
/// blijft branden, zodat ook een klein blok achterin (BBB, vier Stoelen) en een donkere Partij
/// naast een gedimde (JA21 naast PVV) meteen te vinden zijn (council-ronde 4). Een spot recht
/// boven het blok (ronde 5) was op tv-formaat nauwelijks te zien en maakte de rugleuningen zo licht
/// dat de partijkleur verbleekte (ronde 6); dit licht valt alleen op wat naar boven kijkt.
///
/// Het extra licht op de top van de flits (1 is twee keer zo licht) en wat daarna blijft.
const OPBOUWLICHT_TOP: f32 = 6.5;
const OPBOUWLICHT_BLIJFT: f32 = 0.85;
/// Rond de voet van elke Stoel van het blok is de vloer tot zoveel meter vol licht, en bij zoveel
/// meter is het licht weg. Zo ligt het licht dicht om de Stoelen en wijst het naar het blok; een
/// kring tot 2 m buiten de buitenste Stoel was breder dan het blok, en het open pad ernaast werd
/// het lichtste vlak in beeld (council-ronde 7).
const OPBOUWLICHT_BINNEN: f32 = 0.35;
const OPBOUWLICHT_BUITEN: f32 = 1.0;
/// De voet van een Stoel: zoveel meter voor de rugleuning, naar het midden van de Zaal.
const STOELVOET_VOOR: f32 = 0.3;
/// Hoeveel van de partijkleur in het licht zit; de rest is warm wit.
const OPBOUWLICHT_KLEUR: f32 = 0.25;

/// Hoe fel de lichtkring is (0 tot 1) op `t` seconden in een stap van `per_stap` seconden: hij
/// komt op met de flits, zakt naar [`OPBOUWLICHT_BLIJFT`] en dooft vlak voor de volgende stap.
pub fn opbouwlicht_sterkte(t: f32, per_stap: f32) -> f32 {
    let per_stap = per_stap.max(1e-3);
    let x = t / per_stap;
    let op = kleurgolf::zacht((x / 0.2).clamp(0.0, 1.0));
    let zakt = 1.0 - (1.0 - OPBOUWLICHT_BLIJFT) * kleurgolf::zacht(((x - 0.2) / 0.3).clamp(0.0, 1.0));
    let uit = 1.0 - kleurgolf::zacht(((x - 0.88) / 0.12).clamp(0.0, 1.0));
    op * zakt * uit
}

/// De voeten van een blok Stoelen op de vloer van hun rij.
fn stoelvoeten(stoelen: &[usize]) -> Vec<Vec3> {
    stoelen
        .iter()
        .filter_map(|&i| gedeeld::zaalkaart::STOELPLEKKEN.get(i))
        .map(|p| {
            let p = Vec3::from(*p);
            // de bovenkant van de rugleuning staat 0,8 m boven de vloer van zijn rij
            p - p.with_y(0.0).normalize_or_zero() * STOELVOET_VOOR - Vec3::Y * 0.8
        })
        .collect()
}

/// De kleur van een licht met wat van deze kleur erin, even helder als warm wit.
fn licht_met(kleur: Kleur, deel: f32) -> LinearRgba {
    let warm = LinearRgba::rgb(1.0, 0.93, 0.82);
    let eigen = LinearRgba::from(Srgba::rgb_u8(kleur.r, kleur.g, kleur.b));
    let eigen = eigen * (helderheid(warm) / helderheid(eigen).max(0.02)).min(6.0);
    warm.mix(&eigen, deel)
}

fn verlicht_de_opbouw(golf: Res<Golf>, mut vloer: ResMut<crate::occlusie::Vloerlicht>) {
    let stap = (golf.bezig && golf.vorm == Overgangsvorm::Opbouw).then(|| golf.opbouw.stap(golf.tijd)).flatten();
    let blok = stap.and_then(|(k, t)| {
        let blok: Vec<usize> = (0..golf.opbouw.stap_van.len()).filter(|&i| golf.opbouw.stap_van[i] == Some(k)).collect();
        let voeten = stoelvoeten(&blok);
        let sterkte = OPBOUWLICHT_TOP * opbouwlicht_sterkte(t, golf.opbouw.per_stap);
        (!voeten.is_empty()).then(|| crate::occlusie::Bloklicht {
            voeten,
            binnen: OPBOUWLICHT_BINNEN,
            buiten: OPBOUWLICHT_BUITEN,
            licht: licht_met(golf.opbouw.stappen[k], OPBOUWLICHT_KLEUR) * sterkte,
        })
    });
    if vloer.blok != blok {
        vloer.blok = blok;
    }
}

/// Het sleutellicht van een close-up: een zachte spot schuin van boven en opzij van de camera,
/// gericht op de Stoelen waar de lens op scherp staat, zoals een lamp in een studio. Het gebakken
/// licht in de Zaal komt van alle kanten tegelijk, dus van dichtbij was een Stoel één egale kleur
/// en leek hij zelf licht te geven (council-ronde 4). Een licht uit één richting (ronde 5) maakte
/// ook de muur achter de banken egaal lichtgrijs, en dat las als een game-render. Deze spot valt
/// af met de afstand en de rand van zijn kegel, en het gebakken licht van de rest van de Zaal
/// zakt in een close-up naar [`ZAAL_GEBAKKEN_NABIJ`]: alleen het onderwerp staat in het licht, de
/// muur erachter loopt naar donker. Hij werpt schaduw, zodat er schaduw in de hoeken van de
/// bureaus en onder de rugleuningen valt. Het komt op met de nabijheid van de camera
/// ([`crate::lens::Nabijheid`]); in een wijd shot is het uit.
#[derive(Component)]
struct Sleutellicht;

/// De lichtstroom van de spot bij een volle close-up, in lumen.
const SLEUTEL_LUMEN: f32 = 7000.0;
/// Zo ver van het punt van scherpte hangt de spot, in meter, en nooit hoger dan
/// [`SLEUTEL_HOOGSTE_Y`] (het plafond hangt op 5,15 m).
const SLEUTEL_AFSTAND: f32 = 4.0;
const SLEUTEL_HOOGSTE_Y: f32 = 4.7;
/// Achter de letterband (z vanaf 4,6) hangt het plafond van de nis achter de Voorzitter op 4,14 m,
/// en onder de publiekstribune (vanaf 12,9 m van het midden) op 2,71 m. Daar hangt de spot zo ver
/// eronder. Hing hij erboven, dan scheen hij door de opening en tekende de rand van dat plafond een
/// harde lichtvlek op de wand.
const NIS_Z: f32 = 4.6;
const NIS_HOOGSTE_Y: f32 = 3.9;
const TRIBUNE_STRAAL: f32 = 12.9;
const TRIBUNE_HOOGSTE_Y: f32 = 2.5;
/// De spot blijft zo ver binnen de voorwand (z 6,54) en de ronde wand (14,59 m van het midden).
const VOORWAND_Z: f32 = 6.3;
const WAND_STRAAL: f32 = 14.3;
/// Waar het vandaan komt, gezien vanaf de camera: zoveel graden naar links en omhoog. Meer opzij
/// dan van voren, zodat een rugleuning van licht naar schaduw loopt.
const SLEUTEL_OPZIJ: f32 = 72.0;
const SLEUTEL_OMHOOG: f32 = 42.0;
/// De halve kegel in radialen; het licht valt vanaf het midden geleidelijk af tot de rand.
const SLEUTEL_KEGEL: f32 = 0.75;
/// De straal van de spot in meter, zoals een softbox: hoe groter, hoe zachter de rand van zijn
/// schaduwen (PCSS). Met harde schaduwen tekenden de wandcamera en de rand van de tribune
/// getrapte, harde banen op de wand.
const SLEUTEL_STRAAL: f32 = 0.6;
/// Bij de Persoonskaart is de spot zoveel zwakker: de Zaal is daar achtergrond, en een fel
/// verlichte Stoel trok eerder het oog dan het gezicht op de kaart (council-ronde 5).
const PERSOON_SLEUTEL: f32 = 0.3;
/// Op deze afstand van de camera stelt hij scherp als er geen Stoel in het midden staat.
const SLEUTEL_STANDAARD_AFSTAND: f32 = 5.0;
/// Zo lang doet de close-up-belichting erover om aan of uit te gaan als er een Stoel in of uit
/// beeld komt, in seconden.
const STOEL_UIT_BEELD_S: f32 = 0.6;
/// Hoeveel van het gebakken licht het leer van de Stoelen bij een volle close-up houdt.
const SLEUTEL_GEBAKKEN: f32 = 0.4;
/// Hoeveel van het gebakken licht de rest van de Zaal bij een volle close-up houdt.
const ZAAL_GEBAKKEN_NABIJ: f32 = 0.3;
/// Het wapen op de rugleuning in een close-up: zoveel donkerder dan het leer eronder, zonder eigen
/// licht. Zo leest het als reliëf in de kleur van het leer, niet als een opgeplakt wit plaatje
/// (council-ronde 5). In een wijd shot blijft het wit, anders is het te klein om te zien.
const WAPEN_NABIJ_DEKKING: f32 = 0.38;

/// De richting van het sleutellicht (waar het heen schijnt) bij een camera met deze stand.
fn sleutelrichting(camera: &Transform) -> Vec3 {
    let vooruit = camera.forward().as_vec3().with_y(0.0).normalize_or(Vec3::NEG_Z);
    let draai = Quat::from_rotation_y(SLEUTEL_OPZIJ.to_radians());
    let vlak = draai * vooruit;
    let (s, c) = SLEUTEL_OMHOOG.to_radians().sin_cos();
    (vlak * c - Vec3::Y * s).normalize()
}

/// Waar de spot hangt bij een camera met deze stand die op `afstand` meter scherp staat, en het
/// punt waar hij op richt.
fn sleutelplek(camera: &Transform, afstand: f32) -> (Vec3, Vec3) {
    let doel = camera.translation + camera.forward().as_vec3() * afstand;
    let mut plek = doel - sleutelrichting(camera) * SLEUTEL_AFSTAND;
    plek.z = plek.z.min(VOORWAND_Z);
    let rond = plek.xz();
    if plek.z < 0.0 && rond.length() > WAND_STRAAL {
        let binnen = rond.normalize() * WAND_STRAAL;
        (plek.x, plek.z) = (binnen.x, binnen.y);
    }
    let hoogste = if plek.z > NIS_Z {
        NIS_HOOGSTE_Y
    } else if plek.z < 0.0 && plek.xz().length() > TRIBUNE_STRAAL {
        TRIBUNE_HOOGSTE_Y
    } else {
        SLEUTEL_HOOGSTE_Y
    };
    plek.y = plek.y.min(hoogste);
    (plek, doel)
}

/// Het wapen bij deze nabijheid: van wit en zacht stralend (`wit`) naar een donkere laag over het
/// leer, en de straling.
fn wapen_bij(wit: Color, nabij: f32) -> (Color, LinearRgba) {
    if nabij <= 0.0 {
        return (wit, WAPEN_STRAALT);
    }
    let wit = LinearRgba::from(wit);
    let donker = LinearRgba::new(0.0, 0.0, 0.0, WAPEN_NABIJ_DEKKING);
    (wit.mix(&donker, nabij).into(), WAPEN_STRAALT * (1.0 - nabij))
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn zet_sleutellicht(
    mut commands: Commands,
    nabijheid: Option<Res<crate::lens::Nabijheid>>,
    uitlichting: Res<Uitlichting>,
    titel: Res<Titelsterkte>,
    camera: Query<(&Transform, &Projection), (With<crate::beeld::HoofdCamera>, Without<Sleutellicht>)>,
    mut licht: Query<(&mut SpotLight, &mut Transform, &mut Visibility), With<Sleutellicht>>,
    leer: Query<&MeshMaterial3d<StandardMaterial>, With<StoelLeer>>,
    gebakken_zaal: Query<&MeshMaterial3d<StandardMaterial>, (With<Lightmap>, Without<StoelLeer>)>,
    wapens: Query<(&GltfMaterialName, &MeshMaterial3d<StandardMaterial>)>,
    mut materialen: ResMut<Assets<StandardMaterial>>,
    mut vorig: Local<Option<f32>>,
    mut wapen_wit: Local<HashMap<AssetId<StandardMaterial>, Color>>,
    tijd: Res<Time>,
    mut stoel_in_beeld: Local<Option<f32>>,
) {
    // De close-up-belichting is er voor een Stoel: zonder Stoel in beeld (de vlag, de katheder,
    // een wand) viel de spot willekeurig op de architectuur en tekenden plafondranden harde
    // lichtvlekken. Dan vloeit hij in [`STOEL_UIT_BEELD_S`] terug naar het gewone gebakken licht.
    let stoel = camera.iter().next().is_some_and(|(c, projectie)| {
        let fov = match projectie {
            Projection::Perspective(p) => p.fov,
            _ => 0.5,
        };
        crate::lens::stoel_in_beeld(c, fov)
    });
    let doel = if stoel { 1.0 } else { 0.0 };
    let f = stoel_in_beeld.get_or_insert(doel);
    let stap = tijd.delta_secs() / STOEL_UIT_BEELD_S;
    *f = if *f < doel { (*f + stap).min(doel) } else { (*f - stap).max(doel) };
    let nabij = nabijheid.map_or(0.0, |n| n.0) * kleurgolf::zacht(*f);
    let Ok((mut l, mut plek, mut zicht)) = licht.single_mut() else {
        commands.spawn((
            Sleutellicht,
            SpotLight {
                intensity: 0.0,
                color: Color::linear_rgb(1.0, 0.95, 0.88),
                range: 14.0,
                radius: SLEUTEL_STRAAL,
                outer_angle: SLEUTEL_KEGEL,
                inner_angle: 0.0,
                shadow_maps_enabled: true,
                soft_shadows_enabled: true,
                affects_lightmapped_mesh_diffuse: true,
                ..default()
            },
            Transform::IDENTITY,
            Visibility::Hidden,
        ));
        return;
    };
    if let Some((c, projectie)) = camera.iter().next()
        && nabij > 0.0
    {
        let fov = match projectie {
            Projection::Perspective(p) => p.fov,
            _ => 0.5,
        };
        let afstand = crate::lens::scherp_op(c, fov, uitlichting.stoel).unwrap_or(SLEUTEL_STANDAARD_AFSTAND);
        let (positie, doel) = sleutelplek(c, afstand);
        let nieuw = Transform::from_translation(positie).looking_at(doel, Vec3::Y);
        if *plek != nieuw {
            *plek = nieuw;
        }
    }
    let lumen = SLEUTEL_LUMEN * nabij * (1.0 - (1.0 - PERSOON_SLEUTEL) * uitlichting.sterkte);
    if l.intensity != lumen {
        l.intensity = lumen;
    }
    zicht.set_if_neq(if nabij > 0.0 { Visibility::Inherited } else { Visibility::Hidden });
    // het gebakken licht op het leer en op de rest van de Zaal, ook van materialen die er later
    // bij komen (een nieuwe kleur, een Stoel midden in de golf)
    let leer_gebakken = (1.0 - (1.0 - SLEUTEL_GEBAKKEN) * nabij) * (1.0 - (1.0 - TITEL_LEER) * kleurgolf::zacht(titel.0));
    let zaal_gebakken = 1.0 - (1.0 - ZAAL_GEBAKKEN_NABIJ) * nabij;
    let nieuw = *vorig != Some(nabij);
    *vorig = Some(nabij);
    let mut zet = |h: &Handle<StandardMaterial>, waarde: f32| {
        if materialen.get(h).is_some_and(|m| m.lightmap_exposure != waarde)
            && let Some(mut m) = materialen.get_mut(h)
        {
            m.lightmap_exposure = waarde;
        }
    };
    for m in &leer {
        zet(&m.0, leer_gebakken);
    }
    if !nieuw {
        return;
    }
    for m in &gebakken_zaal {
        zet(&m.0, zaal_gebakken);
    }
    for (naam, m) in &wapens {
        if naam.0 != STOEL_WAPEN {
            continue;
        }
        let Some(wit) = materialen.get(&m.0).map(|w| w.base_color) else { continue };
        let wit = *wapen_wit.entry(m.0.id()).or_insert(wit);
        let (kleur, straling) = wapen_bij(wit, nabij);
        if let Some(mut w) = materialen.get_mut(&m.0) {
            w.base_color = kleur;
            w.emissive = straling;
        }
    }
}

/// Bij de Titelkaart een gerichte lamp van boven op de middelste Stoelen, zoals een studiolamp:
/// het midden van de Zaal licht op en de rest valt terug (council-ronde 4: het totaalbeeld onder
/// de Titelkaart was overal even licht). Samen met de lichtplek op de vloer ([`TITELPLEK`]) het
/// punt van aandacht van het eerste beeld (council-ronde 5).
#[derive(Component)]
struct Titellicht;

/// Hoe ver het licht van de Titelkaart aan is: 0 uit, 1 helemaal.
#[derive(Resource, Default)]
struct Titelsterkte(f32);

/// Bij de Titelkaart houdt het leer van de Stoelen dit deel van zijn gebakken licht: alleen de
/// middelste Stoelen in de lamp zijn licht, de rest van de boog valt terug.
const TITEL_LEER: f32 = 0.35;

/// Waar de lamp hangt (net onder het plafond, voor de middelste Stoelen) en waar hij op richt, in
/// meter.
const TITELLICHT_PLEK: Vec3 = Vec3::new(-1.0, 4.8, -2.3);
const TITELLICHT_DOEL: Vec3 = Vec3::new(0.0, 0.9, -4.9);
/// De sterkte in lumen, de halve kegel in radialen en hoe lang hij erover doet om aan of uit te
/// gaan, in seconden.
const TITELLICHT_LUMEN: f32 = 9000.0;
/// Bij de Titelkaart houdt de rest van de Zaal (niet het leer van de Stoelen) dit deel van zijn
/// licht, zodat de Stoelen in het zijlicht het lichtst zijn en de tribune zachter.
const TITEL_ZAALLICHT: f32 = 0.5;
const TITELLICHT_KEGEL: f32 = 0.5;
const TITELLICHT_S: f32 = 0.8;

/// De lichtplek van de Titelkaart op de vloer onder de lamp: het midden, de straal en het extra
/// licht. Een zichtbare bundel recht omlaag in het middenpad (council-ronde 5) las als een streep
/// of paal zonder bron (ronde 6); nu valt er alleen licht op de middelste Stoelen en de vloer
/// eromheen.
const TITELPLEK: Vec3 = Vec3::new(0.0, 0.3, -5.2);
const TITELPLEK_STRAAL: f32 = 4.2;
const TITELPLEK_LICHT: f32 = 1.1;

fn zet_titellicht(
    mut commands: Commands,
    standen: Res<Standen>,
    tijd: Res<Time>,
    mut licht: Query<(&mut SpotLight, &mut Visibility), With<Titellicht>>,
    mut sterkte: ResMut<Titelsterkte>,
    mut vloer: ResMut<crate::occlusie::Vloerlicht>,
) {
    let sterkte = &mut sterkte.0;
    let Ok((mut l, mut zicht)) = licht.single_mut() else {
        commands.spawn((
            Titellicht,
            SpotLight {
                intensity: 0.0,
                color: Color::linear_rgb(1.0, 0.94, 0.85),
                range: 14.0,
                outer_angle: TITELLICHT_KEGEL,
                inner_angle: TITELLICHT_KEGEL * 0.5,
                shadow_maps_enabled: true,
                affects_lightmapped_mesh_diffuse: true,
                ..default()
            },
            Transform::from_translation(TITELLICHT_PLEK).looking_at(TITELLICHT_DOEL, Vec3::Y),
            Visibility::Hidden,
        ));
        return;
    };
    let titel = standen
        .huidig
        .as_ref()
        .and_then(|s| s.stand.ether.as_ref())
        .is_some_and(|e| matches!(e.graphic, gedeeld::Graphic::Titelkaart { .. }));
    let stap = tijd.delta_secs() / TITELLICHT_S;
    *sterkte = if titel { (*sterkte + stap).min(1.0) } else { (*sterkte - stap).max(0.0) };
    let lumen = TITELLICHT_LUMEN * kleurgolf::zacht(*sterkte);
    if l.intensity != lumen {
        l.intensity = lumen;
    }
    zicht.set_if_neq(if *sterkte > 0.0 { Visibility::Inherited } else { Visibility::Hidden });
    let plek = (*sterkte > 0.0).then(|| crate::occlusie::Lichtkring {
        midden: TITELPLEK,
        straal: TITELPLEK_STRAAL,
        licht: LinearRgba::rgb(1.0, 0.93, 0.8) * (TITELPLEK_LICHT * kleurgolf::zacht(*sterkte)),
    });
    if vloer.kringen[1] != plek {
        vloer.kringen[1] = plek;
    }
}

/// Hoe licht de rest van de Zaal is (alles behalve het leer van de Stoelen): 1 zoals gebakken,
/// lager zolang er Stoelen gekleurd zijn, naar de Kleurkracht. Het licht verandert mee met de
/// Kleurovergang.
#[derive(Resource)]
struct Zaaldimmer {
    /// De kleur en de straling van elk materiaal van de Zaal zoals het model ze gaf.
    /// Bij het hout ([`is_hout`]) ook de gemiddelde kleur van zijn textuur (lineair, anders wit).
    origineel: HashMap<AssetId<StandardMaterial>, (LinearRgba, LinearRgba, LinearRgba)>,
    van: f32,
    naar: f32,
    nu: f32,
    /// Hoe ver het leer buiten de 150 Stoelen (de kabinetsbank) naar donker neutraal is: 1
    /// zolang de Stoelen gekleurd zijn, zodat het blauw daar niet leest als PVV of JA21.
    neutraal_van: f32,
    neutraal_naar: f32,
    neutraal: f32,
    tijd: f32,
    duur: f32,
    begonnen: bool,
    /// Er zijn delen waarvan het materiaal nog niet geladen was: volgend beeld opnieuw.
    onaf: bool,
    /// De sterkte van elke lamp en van de reflecties zoals de Zaal ze gaf.
    lampen: HashMap<Entity, f32>,
    /// Het leer buiten de 150 Stoelen, als eigen materiaal.
    ander_leer: Option<Handle<StandardMaterial>>,
}

impl Uitlichting {
    /// Hoe ver de Stoel van de Persoonskaart opgelicht is: 0 uit, 1 helemaal.
    pub fn sterkte(&self) -> f32 {
        self.sterkte
    }
}

impl Default for Zaaldimmer {
    fn default() -> Self {
        Zaaldimmer {
            origineel: HashMap::new(),
            van: 1.0,
            naar: 1.0,
            nu: 1.0,
            neutraal_van: 0.0,
            neutraal_naar: 0.0,
            neutraal: 0.0,
            tijd: 0.0,
            duur: 1.0,
            begonnen: false,
            onaf: false,
            lampen: HashMap::new(),
            ander_leer: None,
        }
    }
}

/// Het leer van de kabinetsbank zolang de Stoelen gekleurd zijn: grijs, met dit deel van zijn
/// helderheid.
const KABINET_GRIJS: f32 = 0.8;

/// Hoeveel van zijn kleur het hout ([`is_hout`]) kwijtraakt zolang de Stoelen gekleurd zijn: het
/// wordt warm lichtbruin met dezelfde helderheid. Met het volle honingkleurige perenhout vielen de
/// oranje Partijen (VVD, SGP) weg tegen de bureaus en de kuipen. Met 0,7 was het verschil met de
/// lege Zaal te groot; zonder partijkleuren blijft het hout honingkleurig.
const HOUT_GRIJS: f32 = 0.5;

/// Het warme hout van de Zaal dat minder kleurig wordt zolang de Stoelen gekleurd zijn: het
/// perenhout ([`HOUT`], [`HOUTRAND`]), het leer op de balies vooraan, de lamellen op de wand en het
/// donkere hout. Het leer van de balies en de lamellen hebben een oranje of warmbruine textuur.
fn is_hout(naam: &str) -> bool {
    HOUT.contains(&naam)
        || HOUTRAND.contains(&naam)
        || ["balies_leer", "balies_naad", "hout_donker", "lamellen_breed"].contains(&naam)
}

/// De gemiddelde kleur van een textuur (lineair), uit een raster van 32 bij 32 punten. Wit als de
/// pixels niet te lezen zijn.
fn textuur_gemiddeld(beeld: &Image) -> LinearRgba {
    let (b, h) = (beeld.width(), beeld.height());
    let mut som = Vec3::ZERO;
    let mut n = 0.0;
    for y in 0..32 {
        for x in 0..32 {
            if let Ok(c) = beeld.get_color_at((x * 2 + 1) * b / 64, (y * 2 + 1) * h / 64) {
                let l = LinearRgba::from(c);
                som += Vec3::new(l.red, l.green, l.blue);
                n += 1.0;
            }
        }
    }
    if n == 0.0 {
        return LinearRgba::WHITE;
    }
    let g = som / n;
    LinearRgba::rgb(g.x, g.y, g.z)
}

/// De kleurfactor `k` van een materiaal met een textuur van gemiddeld `textuur`, zo bijgesteld dat
/// het samen (factor keer textuur) `s` van zijn kleur kwijtraakt bij dezelfde helderheid.
fn minder_kleurig(k: LinearRgba, textuur: LinearRgba, s: f32) -> LinearRgba {
    let samen = LinearRgba::rgb(k.red * textuur.red, k.green * textuur.green, k.blue * textuur.blue);
    let grijs = helderheid(samen);
    let kanaal = |k: f32, t: f32| if t > 1e-4 { k + (grijs / t - k) * s } else { k };
    LinearRgba::new(kanaal(k.red, textuur.red), kanaal(k.green, textuur.green), kanaal(k.blue, textuur.blue), k.alpha)
}

/// Hoe licht de rest van de Zaal moet zijn bij deze Stand.
fn zaallicht(gekleurd: bool, kracht: f32) -> f32 {
    if gekleurd { MINSTE_LICHT.powf(kracht) } else { 1.0 }
}

/// Dimt de rest van de Zaal zolang er Stoelen gekleurd zijn, zodat hun kleuren opvallen: het
/// gebakken licht en het live licht samen, door de kleur van elk materiaal te verlagen. De
/// eerste Stand na het opstarten komt meteen, zonder overgang.
fn dim_zaal(
    standen: Res<Standen>,
    tijd: Res<Time>,
    mut delen: Query<(Entity, &GltfMaterialName, &mut MeshMaterial3d<StandardMaterial>), (Without<StoelLeer>, Without<StoelBies>)>,
    ouders: Query<&ChildOf>,
    namen: Query<&Name>,
    nieuw: Query<(), Added<GltfMaterialName>>,
    mut licht: ParamSet<(
        Query<(Entity, &mut PointLight)>,
        Query<(Entity, &mut SpotLight), (Without<Titellicht>, Without<Sleutellicht>)>,
        Query<(Entity, &mut DirectionalLight)>,
        Query<(Entity, &mut EnvironmentMapLight)>,
        Query<(), Or<(Added<PointLight>, Added<SpotLight>, Added<DirectionalLight>, Added<EnvironmentMapLight>)>>,
    )>,
    pm: Res<StoelMaterialen>,
    mut materialen: ResMut<Assets<StandardMaterial>>,
    beelden: Option<Res<Assets<Image>>>,
    mut d: ResMut<Zaaldimmer>,
) {
    if standen.is_changed() {
        let gekleurd = standen.huidig.as_ref().is_some_and(|s| !s.stand.stoelkleuren.is_empty());
        let titel = standen
            .huidig
            .as_ref()
            .and_then(|s| s.stand.ether.as_ref())
            .is_some_and(|e| matches!(e.graphic, gedeeld::Graphic::Titelkaart { .. }));
        let doel = zaallicht(gekleurd, kleurkracht(&standen)) * if titel { TITEL_ZAALLICHT } else { 1.0 };
        let neutraal = if gekleurd { 1.0 } else { 0.0 };
        if !d.begonnen {
            (d.van, d.naar, d.nu) = (doel, doel, doel);
            (d.neutraal_van, d.neutraal_naar, d.neutraal) = (neutraal, neutraal, neutraal);
            d.begonnen = standen.huidig.is_some();
        } else if doel != d.naar || neutraal != d.neutraal_naar {
            (d.van, d.neutraal_van) = (d.nu, d.neutraal);
            (d.naar, d.neutraal_naar) = (doel, neutraal);
            d.tijd = 0.0;
            d.duur = kleurovergang(&standen).1;
        }
    }
    let vorig = (d.nu, d.neutraal);
    if d.nu != d.naar || d.neutraal != d.neutraal_naar {
        d.tijd += tijd.delta_secs();
        let f = kleurgolf::zacht((d.tijd / d.duur.max(1e-3)).clamp(0.0, 1.0));
        if f >= 1.0 {
            (d.nu, d.neutraal) = (d.naar, d.neutraal_naar);
        } else {
            d.nu = d.van + (d.naar - d.van) * f;
            d.neutraal = d.neutraal_van + (d.neutraal_naar - d.neutraal_van) * f;
        }
    }
    if (d.nu, d.neutraal) == vorig && nieuw.is_empty() && licht.p4().is_empty() && !d.onaf {
        return;
    }
    let (nu, neutraal) = (d.nu, d.neutraal);
    let ander_leer = d.ander_leer.as_ref().map(|h| h.id());
    d.onaf = false;

    for (e, naam, mut materiaal) in &mut delen {
        if naam.0 == STOEL_WAPEN {
            // het wapen dimt niet mee: anders wordt het op een gekleurde Stoel een donkere vlek
            continue;
        }
        if naam.0 == STOEL_LEER {
            let kamerstoel = ouders
                .iter_ancestors(e)
                .any(|a| namen.get(a).is_ok_and(|n| stoel_uit_naam(n.as_str()).is_some()));
            if kamerstoel {
                // het leer van een Kamerstoel dat herken_stoelen nog niet merkte
                continue;
            }
            // leer buiten de 150 Stoelen, zoals de stoelen van het kabinet: een eigen kopie,
            // zodat het leer van de Stoelen zelf niet dimt
            if pm.origineel.as_ref().is_none_or(|o| o.id() == materiaal.0.id()) {
                let Some(m) = materialen.get(&materiaal.0).cloned() else {
                    d.onaf = true;
                    continue;
                };
                let kopie = d.ander_leer.get_or_insert_with(|| materialen.add(m)).clone();
                materiaal.0 = kopie;
            }
        }
        let id = materiaal.0.id();
        if pm.origineel.as_ref().is_some_and(|o| o.id() == id) {
            continue;
        }
        let origineel = match d.origineel.get(&id) {
            Some(k) => *k,
            None => {
                let Some(m) = materialen.get(id) else {
                    d.onaf = true;
                    continue;
                };
                let textuur = match (&m.base_color_texture, is_hout(&naam.0)) {
                    (Some(h), true) => match beelden.as_ref().and_then(|b| b.get(h)) {
                        Some(b) => textuur_gemiddeld(b),
                        None => {
                            d.onaf = true;
                            continue;
                        }
                    },
                    _ => LinearRgba::WHITE,
                };
                let k = (LinearRgba::from(m.base_color), m.emissive, textuur);
                d.origineel.insert(id, k);
                k
            }
        };
        let (kleur, straling, textuur) = origineel;
        if let Some(mut m) = materialen.get_mut(id) {
            // de doorzichtigheid laat stel_materialen_bij staan (glas)
            let alpha = m.base_color.alpha();
            let mut k = LinearRgba::new(kleur.red * nu, kleur.green * nu, kleur.blue * nu, alpha);
            if Some(id) == ander_leer {
                // de kabinetsbank: naar grijs met dezelfde helderheid
                let grijs = helderheid(k) * KABINET_GRIJS;
                k = k.mix(&LinearRgba::new(grijs, grijs, grijs, alpha), neutraal);
            } else if is_hout(&naam.0) {
                // het hout: deels naar grijs met dezelfde helderheid, zodat een oranje Partij
                // niet wegvalt tegen het oranje perenhout
                k = minder_kleurig(k, textuur, neutraal * HOUT_GRIJS);
            }
            if LinearRgba::from(m.base_color) != k {
                m.base_color = k.into();
            }
            // wat zelf licht geeft (de plafondspots) dimt mee: anders blijven die als felle
            // vlekken in het plafond staan terwijl de rest donker wordt
            let s = (straling * nu).with_alpha(straling.alpha);
            if m.emissive != s {
                m.emissive = s;
            }
        }
    }
    // De glans van de lampen en de reflecties hangen niet van de kleur van het materiaal af:
    // die gaan apart mee.
    for (e, mut l) in &mut licht.p0() {
        l.intensity = d.lampen.entry(e).or_insert(l.intensity).to_owned() * nu;
    }
    for (e, mut l) in &mut licht.p1() {
        l.intensity = d.lampen.entry(e).or_insert(l.intensity).to_owned() * nu;
    }
    for (e, mut l) in &mut licht.p2() {
        l.illuminance = d.lampen.entry(e).or_insert(l.illuminance).to_owned() * nu;
    }
    for (e, mut l) in &mut licht.p3() {
        l.intensity = d.lampen.entry(e).or_insert(l.intensity).to_owned() * nu;
    }
}

/// De lijn bij Zetel 76 in de Coalitiebouwer (besluit #7): een lichtstrook in Accent tussen de
/// 75e en de 76e Stoel van links, plat op de vloer van het middenpad
/// ([`gedeeld::uitslagindeling::lijn_bij_76`]). `zicht` loopt van 0 (weg) tot 1 (helemaal);
/// `stil` telt hoe lang de camera al stilstaat.
#[derive(Component)]
struct LijnBij76 {
    zicht: f32,
    stil: f32,
    camera: Option<Transform>,
}

/// De lijn bij 76 is licht op de vloer ([`crate::occlusie::Vloerlicht`]): een smalle felle kern
/// van zoveel meter breed met zoveel extra licht, in een brede zachte lichtstrook. Een effen
/// streep van 10 cm las vanaf Standpunt A als een rechtopstaande staaf (council-ronde 6); licht
/// alleen op de treden las als losse roze stukken tussen de bureaus (ronde 7). Nu valt het licht
/// ook op de stootborden (`occlusie.wgsl`), zodat de lijn één gloed is, met een rustiger kern.
const LIJN_76_BREEDTE: f32 = 0.14;
const LIJN_76_KERN: f32 = 3.0;
/// De lichtstrook om de lijn: zo breed (meter, met een zachte rand) en zoveel extra licht, met
/// zoveel van Accent erin (de rest warm wit).
const LIJN_76_GLOED_BREEDTE: f32 = 1.8;
const LIJN_76_GLOED: f32 = 1.5;
const LIJN_76_TINT: f32 = 0.7;
/// Het getal 76 plat op het open tapijt tussen de katheder en de voorzittersbank, in de richting
/// van de lijn: het midden zoveel meter van het midden van de Zaal, zo lang in de diepte, en zo
/// breed als de letters keer [`GETAL_76_BREED`]. Vanaf Standpunt A ongeveer 70 px hoog. Aan het
/// voeteind van de lijn was er tot de katheder maar plaats voor 35 tot 45 px (council-ronde 6).
const GETAL_76_AFSTAND: f32 = 0.6;
const GETAL_76_HOOGTE: f32 = 1.65;
const GETAL_76_BREED: f32 = 1.05;
/// Zo lang groeit de lijn van voor naar achter, of krimpt hij weer, bij snelheid 100.
const LIJN_76_GROEIT: f32 = 0.6;
/// Zo lang staat de camera stil voor de lijn verschijnt, in seconden: tijdens een camerarit
/// leest een lijn in de Zaal als een losse prop.
const LIJN_76_NA_STIL: f32 = 0.25;
/// Langzamer dan dit (meter en radialen per seconde) telt de camera als stil, ook bij langzaam
/// schuiven na aankomst. Hoog in de virtuele studio (`y >= 6 m`) oogt een rustige boog of
/// coalitiebeweging veel kalmer, dus daar mag de 76-lijn al tijdens de beweging opkomen.
const STIL_M_PER_S: f32 = 0.15;
const STIL_RAD_PER_S: f32 = 0.05;
const STUDIO_STIL_M_PER_S: f32 = 2.0;
const STUDIO_STIL_RAD_PER_S: f32 = 0.25;
/// Het getal is licht dat op de vloer valt: het tapijt eronder blijft zichtbaar en er komt zoveel
/// Accent bij (lineair, keer de dekking). Een vlak getal in licht pastelroze (lichtheid 0,86) met
/// een dikke donkere rand las als een sticker, in een ander roze dan Accent in de Graphics
/// (council-ronde 7). Dit licht komt minder ver boven het tapijt uit dan dat getal en haalt nog
/// 3:1 tegen het tapijt.
const GETAL_76_LICHT: f32 = 3.2;
/// De tint van Accent, met hoogstens deze lichtheid (Oklch): de kleur van het licht, niet van een
/// vlak, dus niet lichter gemaakt.
const LIJN_76_L: f32 = 0.7;
/// De zachte rand van de cijfers en de gloed eromheen, in pixels van [`getal_76_beeld`] (letters
/// van 192 px): de standaardafwijking van de vervaging, en hoeveel van de gloed er blijft.
const GETAL_76_ZACHT_PX: f32 = 2.5;
const GETAL_76_GLOED_PX: f32 = 16.0;
const GETAL_76_GLOED: f32 = 0.2;

/// Het punt op `deel` (0 tot 1) van de lengte van de lijn.
fn langs_de_lijn(lijn: &[Vec3], deel: f32) -> Vec3 {
    let lengte: f32 = lijn.windows(2).map(|p| p[0].distance(p[1])).sum();
    let mut over = lengte * deel.clamp(0.0, 1.0);
    for p in lijn.windows(2) {
        let stuk = p[0].distance(p[1]);
        if stuk >= over && stuk > 0.0 {
            return p[0] + (p[1] - p[0]) * (over / stuk);
        }
        over -= stuk;
    }
    lijn[lijn.len() - 1]
}

fn lijn_76_punten() -> Vec<Vec3> {
    gedeeld::uitslagindeling::lijn_bij_76().into_iter().map(Vec3::from).collect()
}

/// Een vervaging met een Gauss-kern van `sigma` pixels over een beeld van `b` breed, in twee
/// richtingen na elkaar.
fn vervaag(beeld: &[f32], b: usize, sigma: f32) -> Vec<f32> {
    let h = beeld.len() / b;
    let r = (sigma * 3.0).ceil() as i64;
    let kern: Vec<f32> = (-r..=r).map(|i| (-(i * i) as f32 / (2.0 * sigma * sigma)).exp()).collect();
    let som: f32 = kern.iter().sum();
    let stap = |bron: &[f32], dx: i64, dy: i64| -> Vec<f32> {
        (0..b * h)
            .map(|i| {
                let (x, y) = ((i % b) as i64, (i / b) as i64);
                kern.iter()
                    .enumerate()
                    .map(|(k, w)| {
                        let d = k as i64 - r;
                        let (px, py) = (x + d * dx, y + d * dy);
                        if (0..b as i64).contains(&px) && (0..h as i64).contains(&py) { w * bron[py as usize * b + px as usize] } else { 0.0 }
                    })
                    .sum::<f32>()
                    / som
            })
            .collect()
    };
    stap(&stap(beeld, 1, 0), 0, 1)
}

/// Het getal 76 als beeld: witte cijfers met een zachte rand en een zachte gloed eromheen, met de
/// dekking in de alfa, en welk deel van de hoogte van het beeld de cijfers zelf zijn. Op de vloer
/// telt het licht op bij het tapijt (zie [`GETAL_76_LICHT`]).
fn getal_76_beeld() -> (Image, f32) {
    use ab_glyph::{Font, FontRef, PxScale, ScaleFont, point};
    use bevy::asset::RenderAssetUsages;
    use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
    let letter = FontRef::try_from_slice(include_bytes!("../assets/fonts/NunitoSans-ExtraBold.ttf"))
        .expect("NunitoSans ExtraBold");
    let schaal = PxScale::from(192.0);
    let geschaald = letter.as_scaled(schaal);
    let rand = (GETAL_76_GLOED_PX * 2.5).ceil();
    let mut x = rand;
    let mut tekens = Vec::new();
    for c in "76".chars() {
        let id = geschaald.glyph_id(c);
        tekens.push(id.with_scale_and_position(schaal, point(x, rand + geschaald.ascent())));
        x += geschaald.h_advance(id);
    }
    let (b, h) = ((x + rand).ceil() as usize, (geschaald.ascent() - geschaald.descent() + 2.0 * rand).ceil() as usize);
    let mut alfa = vec![0.0_f32; b * h];
    for t in tekens {
        if let Some(o) = letter.outline_glyph(t) {
            let grens = o.px_bounds();
            o.draw(|gx, gy, dekking| {
                let (px, py) = (grens.min.x as i64 + gx as i64, grens.min.y as i64 + gy as i64);
                if (0..b as i64).contains(&px) && (0..h as i64).contains(&py) {
                    let a = &mut alfa[py as usize * b + px as usize];
                    *a = a.max(dekking);
                }
            });
        }
    }
    let zacht = vervaag(&alfa, b, GETAL_76_ZACHT_PX);
    let gloed = vervaag(&alfa, b, GETAL_76_GLOED_PX);
    let dekking: Vec<f32> = zacht.iter().zip(&gloed).map(|(z, g)| (z + g * GETAL_76_GLOED).min(1.0)).collect();
    // alleen het getal met zijn gloed: zo is de hoogte van het vlak de hoogte van de cijfers
    let gevuld: Vec<(usize, usize)> = (0..b * h).filter(|&i| alfa[i] > 0.0).map(|i| (i % b, i / b)).collect();
    let (x0, x1) = (gevuld.iter().map(|p| p.0).min().unwrap_or(0), gevuld.iter().map(|p| p.0).max().unwrap_or(b - 1));
    let (y0, y1) = (gevuld.iter().map(|p| p.1).min().unwrap_or(0), gevuld.iter().map(|p| p.1).max().unwrap_or(h - 1));
    let marge = (GETAL_76_GLOED_PX * 2.0) as usize;
    let (x0, y0, x1, y1) = (x0.saturating_sub(marge), y0.saturating_sub(marge), (x1 + marge).min(b - 1), (y1 + marge).min(h - 1));
    let data = (y0..=y1)
        .flat_map(|y| (x0..=x1).map(move |x| y * b + x))
        .flat_map(|i| [255, 255, 255, (dekking[i].clamp(0.0, 1.0) * 255.0).round() as u8])
        .collect();
    let cijfers = (y1 - y0 + 1 - 2 * marge) as f32 / (y1 - y0 + 1) as f32;
    let beeld = Image::new(
        Extent3d { width: (x1 - x0 + 1) as u32, height: (y1 - y0 + 1) as u32, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    (beeld, cijfers)
}

/// Het vlak voor het getal 76: plat op de vloer voor de katheder, in de richting van de lijn, te
/// lezen vanaf de kant van de Voorzitter (de bovenkant van het getal wijst langs de lijn naar
/// achteren).
fn getal_76_vlak(lijn: &[Vec3], verhouding: f32, cijfers: f32) -> Mesh {
    use bevy::asset::RenderAssetUsages;
    use bevy::mesh::{Indices, PrimitiveTopology};
    let langs = (lijn[1] - lijn[0]).with_y(0.0).normalize_or(Vec3::NEG_Z);
    let rechts = langs.cross(Vec3::Y);
    // de cijfers zijn GETAL_76_HOOGTE lang, de gloed eromheen komt erbij
    let h = GETAL_76_HOOGTE / cijfers.max(0.1);
    let b = h * verhouding * GETAL_76_BREED;
    let midden = langs * GETAL_76_AFSTAND + Vec3::Y * 0.012;
    let hoek = |x: f32, y: f32| (midden + rechts * (x * b / 2.0) + langs * (y * h / 2.0)).to_array();
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![hoek(-1.0, 1.0), hoek(1.0, 1.0), hoek(1.0, -1.0), hoek(-1.0, -1.0)])
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; 4])
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]])
        .with_inserted_indices(Indices::U32(vec![0, 2, 1, 0, 3, 2]))
}

/// Het getal 76 op de vloer bij de lijn bij 76.
#[derive(Component)]
struct Getal76;

fn zet_lijn_bij_76(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materialen: ResMut<Assets<StandardMaterial>>,
    mut beelden: ResMut<Assets<Image>>,
) {
    let (beeld, cijfers) = getal_76_beeld();
    let verhouding = beeld.width() as f32 / beeld.height() as f32;
    commands.spawn((
        Getal76,
        Mesh3d(meshes.add(getal_76_vlak(&lijn_76_punten(), verhouding, cijfers))),
        MeshMaterial3d(materialen.add(StandardMaterial {
            base_color: Color::WHITE.with_alpha(0.0),
            base_color_texture: Some(beelden.add(beeld)),
            unlit: true,
            // licht dat bij het tapijt optelt, geen vlak eroverheen
            alpha_mode: AlphaMode::Add,
            double_sided: true,
            cull_mode: None,
            ..default()
        })),
        Transform::IDENTITY,
        Visibility::Hidden,
        bevy::light::NotShadowCaster,
    ));
    commands.spawn(LijnBij76 { zicht: 0.0, stil: 0.0, camera: None });
}

/// Of de lijn bij 76 op de vloer hoort bij deze Graphic in de Ether: alleen bij de Coalitie.
fn lijn_76_bij(graphic: Option<&gedeeld::Graphic>) -> bool {
    matches!(graphic, Some(gedeeld::Graphic::Coalitie { .. }))
}

/// Het licht van het getal (lineair) bij deze kleur Accent: de tint en kleurigheid van Accent,
/// hoogstens [`LIJN_76_L`] licht, keer [`GETAL_76_LICHT`].
fn lijn_76_kleur(accent: Kleur) -> LinearRgba {
    let mut c = Oklcha::from(Srgba::rgb_u8(accent.r, accent.g, accent.b));
    c.lightness = c.lightness.min(LIJN_76_L);
    let l = LinearRgba::from(c);
    LinearRgba::rgb(l.red.max(0.0), l.green.max(0.0), l.blue.max(0.0)) * GETAL_76_LICHT
}

/// Of de camera tussen twee beelden stilstond (of rustig bewoog in de virtuele studio).
fn camera_stil(vorig: &Transform, nu: &Transform, dt: f32) -> bool {
    let dt = dt.max(1e-4);
    let schuift = vorig.translation.distance(nu.translation) / dt;
    let draait = vorig.rotation.angle_between(nu.rotation) / dt;
    if nu.translation.y >= 6.0 {
        schuift < STUDIO_STIL_M_PER_S && draait < STUDIO_STIL_RAD_PER_S
    } else {
        schuift < STIL_M_PER_S && draait < STIL_RAD_PER_S
    }
}

/// Eén beeld verder voor de lijn bij 76: hoe ver hij zichtbaar is (0 tot 1) en hoe lang de camera
/// al stilstaat, met `stap` het deel dat hij in dit beeld groeit of krimpt. Stilstaan telt pas
/// zodra de Coalitie in de Ether staat: stond de camera daarvoor al stil, dan rijdt hij er nu
/// misschien net mee weg naar zijn Standpunt.
fn stap_lijn_76(zicht: f32, stil: f32, coalitie: bool, camera_stil: bool, dt: f32, stap: f32) -> (f32, f32) {
    let stil = if coalitie && camera_stil { stil + dt } else { 0.0 };
    let zicht = if coalitie && (zicht > 0.0 || stil >= LIJN_76_NA_STIL) {
        (zicht + stap).min(1.0)
    } else if coalitie {
        zicht
    } else {
        (zicht - stap).max(0.0)
    };
    (zicht, stil)
}

/// De lijn bij 76 staat er zolang de Graphic in de Ether een Coalitie is, in de kleur Accent van
/// de Stijl, lichter gemaakt en met een donkere rand. Niet bij de Coalitiebalk: daar staat 76 al
/// in de balk, en vanaf Totaal boven het paneel viel het getal half achter de voorzittersbank
/// (council-ronde 5). Hij verschijnt pas als de camera stilstaat, groeit dan van voor naar
/// achter, en krimpt terug als hij weggaat. Wat er al staat, blijft staan als de camera weer gaat
/// rijden.
#[allow(clippy::too_many_arguments)]
fn toon_lijn_bij_76(
    standen: Res<Standen>,
    tijd: Res<Time>,
    camera: Query<&Transform, With<crate::beeld::HoofdCamera>>,
    mut materialen: ResMut<Assets<StandardMaterial>>,
    mut lijn: Query<&mut LijnBij76>,
    mut getal: Query<(&mut Visibility, &MeshMaterial3d<StandardMaterial>), With<Getal76>>,
    mut vloer: ResMut<crate::occlusie::Vloerlicht>,
    mut punten: Local<Vec<Vec3>>,
) {
    let Some(stand) = standen.huidig.as_ref().map(|s| &s.stand) else {
        return;
    };
    let coalitie = lijn_76_bij(stand.ether.as_ref().map(|e| &e.graphic));
    if punten.is_empty() {
        *punten = lijn_76_punten();
    }
    let dt = tijd.delta_secs();
    let snelheid = f32::from(stand.stijl.snelheid.max(10)) / 100.0;
    let nu = camera.iter().next().copied();
    for mut l in &mut lijn {
        let stil = match (l.camera, nu) {
            (Some(vorig), Some(nu)) => camera_stil(&vorig, &nu, dt),
            _ => true,
        };
        l.camera = nu;
        (l.zicht, l.stil) = stap_lijn_76(l.zicht, l.stil, coalitie, stil, dt, dt * snelheid / LIJN_76_GROEIT);
        let deel = crate::animatie::zacht_uit(l.zicht);
        let accent = stand.stijl.kleur(gedeeld::sjabloon::Stijlkleur::Accent);
        // de lijn en zijn gloed als licht op de vloer, dat van voor naar achter groeit
        let strook = (l.zicht > 0.0).then(|| crate::occlusie::Lichtstrook {
            van: punten[0],
            naar: langs_de_lijn(&punten, deel),
            breedte: LIJN_76_GLOED_BREEDTE,
            licht: licht_met(accent, LIJN_76_TINT) * (LIJN_76_GLOED * crate::animatie::zacht_uit((l.zicht * 2.0).min(1.0))),
            kern: LIJN_76_BREEDTE,
            kern_licht: LIJN_76_KERN,
        });
        if vloer.strook != strook {
            vloer.strook = strook;
        }
        // het getal komt op zodra de lijn het voeteind uit is, en gaat met hem weg
        let kleur = Color::from(lijn_76_kleur(accent).with_alpha(1.0));
        let dekking = crate::animatie::zacht_uit((l.zicht * 3.0).min(1.0));
        for (mut z, m) in &mut getal {
            z.set_if_neq(if dekking > 0.0 { Visibility::Inherited } else { Visibility::Hidden });
            let kleur = kleur.with_alpha(dekking);
            if materialen.get(&m.0).is_some_and(|m| m.base_color != kleur)
                && let Some(mut m) = materialen.get_mut(&m.0)
            {
                m.base_color = kleur;
            }
        }
    }
}

/// De Stoel van de Persoonskaart tussen gekleurde Stoelen: hoeveel feller hij straalt dan een
/// gekleurde Stoel, zodat hij boven zijn buren uit licht. Tussen grijze Stoelen (het gewone geval)
/// is hij gewoon een gekleurde Stoel: de markering is dat alleen hij kleur heeft.
const UITGELICHT_EXTRA: f32 = 0.25;
/// Zo lang duurt het oplichten en uitgaan, in seconden bij snelheid 100.
const UITLICHTEN_S: f32 = 0.5;

/// De Stoel die oplicht (Persoonskaart): welke, hoe ver, en per materiaal van het leer de
/// stralende kopie.
#[derive(Resource, Default)]
pub struct Uitlichting {
    pub stoel: Option<usize>,
    /// 0 uit, 1 helemaal aan.
    sterkte: f32,
    /// De kleur van de Partij van wie er zit.
    kleur: Option<Kleur>,
    /// Van het gewone materiaal naar de stralende kopie, en terug.
    straalt: HashMap<AssetId<StandardMaterial>, Handle<StandardMaterial>>,
    gewoon: HashMap<AssetId<StandardMaterial>, Handle<StandardMaterial>>,
}

/// De kleur van de Partij van het Kamerlid op een Persoonskaart.
fn partijkleur(stand: &gedeeld::Stand, graphic: &gedeeld::Graphic) -> Option<Kleur> {
    let gedeeld::Graphic::Persoonskaart { gegevens: Some(g), .. } = graphic else {
        return None;
    };
    stand.cijfers.partij(g.partij.as_deref()?)?.kleur.parse().ok()
}

/// Het leer en de straling van de uitgelichte Stoel bij `sterkte` (0 tot 1): het leer gaat naar
/// de kleur van de Partij en straalt zacht in die kleur, zoals een gekleurde Stoel. Zonder Partij
/// houdt het zijn eigen kleur en straalt daarin. `straalt` is hoe de Stoel uit zichzelf straalt
/// (zwart als hij grijs is); `kracht` de Kleurkracht en `nabij` de nabijheid van de camera.
/// Tussen gekleurde Stoelen licht hij boven zijn buren uit.
fn uitgelicht(leer: LinearRgba, straalt: LinearRgba, partij: Option<Kleur>, kracht: f32, nabij: f32, sterkte: f32) -> (LinearRgba, LinearRgba) {
    let eigen = partij.map_or(leer * (1.0 / kalibratie().albedo), |k| gekalibreerd(k, nabij)).with_alpha(1.0);
    let kal = kalibratie();
    let gewoon = partij.map_or(eigen * (kal.straalt * (1.0 - (1.0 - kal.nabij_straalt) * nabij)), |k| straling_bij(k, kracht, nabij));
    let naar = partij.map_or(leer, |k| gedempt(leer_bij(k, nabij)));
    let straling = if straalt == LinearRgba::BLACK { gewoon } else { gewoon + eigen * UITGELICHT_EXTRA };
    let straling = if partij.is_some() { gedempt(straling) } else { straling };
    (leer.mix(&naar, sterkte), straalt.mix(&straling, sterkte))
}

/// In het shot van de Persoonskaart is de Stoel achtergrond bij het portret: zijn leer is zoveel
/// minder licht en minder kleurig (Oklch). Met de volle partijkleur was een felblauwe PVV-Stoel
/// groter en feller dan het portret (council-ronde 7).
const PERSOON_LICHT: f32 = 0.8;
const PERSOON_KLEUR: f32 = 0.65;

/// Een kleur van het leer gedempt voor de Persoonskaart, zie [`PERSOON_LICHT`].
fn gedempt(k: LinearRgba) -> LinearRgba {
    let mut c = Oklcha::from(k);
    c.lightness *= PERSOON_LICHT;
    c.chroma *= PERSOON_KLEUR;
    let l = LinearRgba::from(c);
    LinearRgba::rgb(l.red.max(0.0), l.green.max(0.0), l.blue.max(0.0)).with_alpha(k.alpha)
}

/// Laat de Stoel van de Graphic oplichten: in de Ether en de Reserve die in de Ether, in het
/// Voorbeeld de klaargezette. Het leer krijgt een stralende kopie van zijn eigen materiaal, zodat
/// de kleur van de Stoel blijft (ook midden in een kleurgolf); de andere Stoelen houden hun
/// materiaal.
fn licht_stoel_op(
    standen: Res<Standen>,
    rolinfo: Option<Res<crate::Rolinfo>>,
    tijd: Res<Time>,
    mut leer: Query<(&StoelLeer, &mut MeshMaterial3d<StandardMaterial>)>,
    mut materialen: ResMut<Assets<StandardMaterial>>,
    mut u: ResMut<Uitlichting>,
    nabijheid: Option<Res<crate::lens::Nabijheid>>,
) {
    let stand = standen.huidig.as_ref().map(|s| &s.stand);
    let voorbeeld = rolinfo.is_some_and(|r| r.rol == gedeeld::Rol::Voorbeeld);
    let graphic = stand.and_then(|s| {
        if voorbeeld {
            s.klaar.as_ref().map(|k| &k.graphic)
        } else {
            s.ether.as_ref().map(|e| &e.graphic)
        }
    });
    let gewenst = graphic.and_then(|g| g.uitgelichte_stoel()).and_then(|s| s.index());
    if let Some((s, g)) = stand.zip(graphic).filter(|_| gewenst.is_some()) {
        u.kleur = partijkleur(s, g);
    }
    let stijl = |s: &'_ gedeeld::Stand| if voorbeeld { s.stijl.snelheid } else { s.stijl_van_ether().snelheid };
    let snelheid = f32::from(stand.map_or(100, stijl).max(10)) / 100.0;
    let stap = tijd.delta_secs() * snelheid / UITLICHTEN_S;
    if gewenst.is_some() && gewenst != u.stoel {
        // een andere Stoel: die licht op, de vorige is meteen uit
        u.stoel = gewenst;
        u.sterkte = 0.0;
    }
    u.sterkte = if gewenst.is_some() {
        (u.sterkte + stap).min(1.0)
    } else {
        (u.sterkte - stap).max(0.0)
    };
    if u.sterkte == 0.0 && gewenst.is_none() {
        u.stoel = None;
    }
    if u.stoel.is_none() && u.gewoon.is_empty() {
        return;
    }
    let (sterkte, partij, kracht) = (u.sterkte, u.kleur, kleurkracht(&standen));
    let nabij = nabijheid.map_or(0.0, |n| n.0);
    for (stoel, mut materiaal) in &mut leer {
        let gewoon = u.gewoon.get(&materiaal.0.id()).cloned().unwrap_or_else(|| materiaal.0.clone());
        let doel = if Some(stoel.index) == u.stoel {
            let Some(basis) = materialen.get(&gewoon).cloned() else {
                continue;
            };
            let h = match u.straalt.get(&gewoon.id()) {
                Some(h) => h.clone(),
                None => {
                    let h = materialen.add(basis.clone());
                    u.straalt.insert(gewoon.id(), h.clone());
                    u.gewoon.insert(h.id(), gewoon.clone());
                    h
                }
            };
            if let Some(mut m) = materialen.get_mut(&h) {
                // de kleur van het leer, ook als die midden in een golf verandert
                let (leer, straling) =
                    uitgelicht(LinearRgba::from(basis.base_color), basis.emissive, partij, kracht, nabij, sterkte);
                m.base_color = leer.into();
                m.emissive = straling;
            }
            h
        } else {
            gewoon
        };
        if materiaal.0 != doel {
            materiaal.0 = doel;
        }
    }
    if u.stoel.is_none() {
        // alles is weer gewoon: de kopieën zijn niet meer nodig
        u.straalt.clear();
        u.gewoon.clear();
    }
}

/// Eén honingkleurig perenhout voor bladen, fronten en randen (#D48E3E), zoals op de foto's van de
/// plenaire zaal (een bureaufront op foto zaal-1 meet #9F6C30). Het model gaf elk deel een eigen
/// oranje of geelgroene kleur, die in close-ups zalmroze en limoengroen las; daarna was het hout
/// neutraal beuken (#C9A87C), dat in de Renderer las als vaal grijsbeige laminaat. Eén tint met
/// de helderheid uit het model houdt het hout warm zonder zalm of limoen.
const PERENHOUT: Srgba = Srgba::rgb(0xD4 as f32 / 255.0, 0x8E as f32 / 255.0, 0x3E as f32 / 255.0);
/// Het hout dat [`PERENHOUT`] wordt: de bureaubladen, de kuip van de Stoelen, de balies, de
/// tafels voor de Voorzitter en het spreekgestoelte. Elk houdt zijn eigen helderheid.
const HOUT: [&str; 15] = [
    "perenhout",
    "perenhout_blad",
    "desk_leer",
    "middenvak_blad",
    "middenvak_paneel",
    "middenvak_katheder",
    "balies_kader",
    "balies_kap",
    "balies_kastje",
    "balies_fineer_lichta",
    "balies_fineer_lichtb",
    "balies_fineer_middena",
    "balies_fineer_middenb",
    "balies_fineer_donkera",
    "balies_fineer_donkerb",
];
/// De rand van de bureaubladen en balies: hetzelfde hout, donkerder, zodat het blad een rand
/// houdt zonder te gloeien.
const HOUTRAND: [&str; 2] = ["desk_rand", "balies_bladrand"];
/// De kleur van de rand: perenhout op deze helderheid.
const RAND_DONKER: f32 = 0.55;
/// Het leer van de Stoelen is matte stof: geen glans van de reflecties, geen snoepkleur.
const STOF_RUWHEID: f32 = 0.62;
const STOF_REFLECTIE: f32 = 0.45;
/// Het eigen blauwe leer van de Stoelen, zonder partijkleur: diep koningsblauw zoals op de foto's
/// (een rugleuning op foto zaal-1 meet #434D83 in het licht, op foto zaal-3 dieper). Het model gaf
/// bijna zuiver blauw (lineair 0,005 / 0,055 / 0,36), dat in de Renderer las als elektrisch blauw;
/// met meer rood dan dit trekt het in de warme bak naar paars.
const EIGEN_LEER: Srgba = Srgba::rgb(0x22 as f32 / 255.0, 0x3A as f32 / 255.0, 0x9A as f32 / 255.0);

/// De helderheid van een lineaire kleur, zoals het oog hem ziet (Rec. 709).
fn helderheid(k: LinearRgba) -> f32 {
    0.2126 * k.red + 0.7152 * k.green + 0.0722 * k.blue
}

/// Het hout in [`PERENHOUT`] met de helderheid van `oud`; de rand vast iets donkerder.
fn perenhout(oud: LinearRgba, rand: bool) -> LinearRgba {
    let hout = LinearRgba::from(PERENHOUT);
    let f = if rand { RAND_DONKER } else { helderheid(oud) / helderheid(hout) };
    LinearRgba::new(hout.red * f, hout.green * f, hout.blue * f, oud.alpha)
}

/// Stelt het hout en het leer uit het model bij, één keer per materiaal en vóór de Stoelen hun
/// kleur krijgen en de Zaal dimt (die nemen de bijgestelde kleur als hun eigen):
/// - hout ([`HOUT`], [`HOUTRAND`]) naar [`PERENHOUT`];
/// - het leer van de Stoelen ([`STOEL_LEER`]) naar matte stof, zonder de ruwheidstextuur die het
///   liet glanzen als plastic;
/// - het wapen ([`STOEL_WAPEN`]) zacht stralend, en de nooduitgang ([`NOODUITGANG`]) gedempt.
fn stel_stof_en_hout_bij(
    nieuw: Query<(&GltfMaterialName, &MeshMaterial3d<StandardMaterial>), Added<GltfMaterialName>>,
    mut materialen: ResMut<Assets<StandardMaterial>>,
    mut gedaan: Local<std::collections::HashSet<AssetId<StandardMaterial>>>,
) {
    for (naam, materiaal) in &nieuw {
        let naam = naam.0.as_str();
        let (hout, rand, leer) = (HOUT.contains(&naam), HOUTRAND.contains(&naam), naam == STOEL_LEER);
        let (wapen, nood) = (naam == STOEL_WAPEN, naam == NOODUITGANG);
        if !(hout || rand || leer || wapen || nood) || !gedaan.insert(materiaal.0.id()) {
            continue;
        }
        let Some(mut m) = materialen.get_mut(&materiaal.0) else {
            // een glTF-scène komt pas in de wereld als zijn materialen geladen zijn
            warn!("materiaal {naam} nog niet geladen: niet bijgesteld");
            continue;
        };
        if wapen {
            m.emissive = WAPEN_STRAALT;
        } else if nood {
            m.emissive *= NOODUITGANG_LICHT;
        } else if leer {
            m.base_color = EIGEN_LEER.into();
            m.metallic_roughness_texture = None;
            m.perceptual_roughness = STOF_RUWHEID;
            m.metallic = 0.0;
            m.reflectance = STOF_REFLECTIE;
        } else {
            m.base_color = perenhout(LinearRgba::from(m.base_color), rand).into();
        }
    }
}

/// Materialen uit Blender die Bevy anders tekent dan Cycles.
///
/// Glas komt uit Blender als "transmission". Bevy tekent dat hier grijs, waardoor het daklicht
/// dicht lijkt. Daarom gewone doorzichtigheid met een beetje glans (besluit #8).
fn stel_materialen_bij(
    mut events: MessageReader<AssetEvent<StandardMaterial>>,
    mut materialen: ResMut<Assets<StandardMaterial>>,
) {
    let nieuw: Vec<_> = events
        .read()
        .filter_map(|e| match e {
            AssetEvent::Added { id } => Some(*id),
            _ => None,
        })
        .collect();
    for id in nieuw {
        let Some(mut m) = materialen.get_mut(id) else {
            continue;
        };
        if m.specular_transmission > 0.5 {
            m.specular_transmission = 0.0;
            m.alpha_mode = AlphaMode::Blend;
            m.base_color = m.base_color.with_alpha(0.12);
            m.perceptual_roughness = 0.1;
        }
    }
}

/// De plafondspots stralen, zoals in de zaal en in Cycles: hun kom krijgt het licht van de lamp.
fn spots_stralen(
    mut kommen: Query<(&GltfMaterialName, &mut MeshMaterial3d<StandardMaterial>), Added<GltfMaterialName>>,
    mut materialen: ResMut<Assets<StandardMaterial>>,
    mut stralend: Local<Option<Handle<StandardMaterial>>>,
) {
    for (naam, mut materiaal) in &mut kommen {
        if naam.0 != SPOTKOM {
            continue;
        }
        let h = match &*stralend {
            Some(h) => h.clone(),
            None => {
                let Some(mut m) = materialen.get(&materiaal.0).cloned() else {
                    continue;
                };
                m.emissive = SPOT_STRAALT;
                let h = materialen.add(m);
                *stralend = Some(h.clone());
                h
            }
        };
        materiaal.0 = h;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gedeeld::{GenummerdeStand, Stand};

    #[test]
    fn de_lijn_bij_76_wacht_tot_de_camera_na_de_rit_stilstaat() {
        let dt = 0.02;
        let stap = dt / LIJN_76_GROEIT;
        // de camera stond al lang stil voor de Coalitie kwam
        let (mut zicht, mut stil) = (0.0, 0.0);
        for _ in 0..100 {
            (zicht, stil) = stap_lijn_76(zicht, stil, false, true, dt, stap);
        }
        // de Coalitie komt; na 0,1 s rijdt de camera 2 s naar A: geen lijn tijdens de rit
        for i in 0..110 {
            (zicht, stil) = stap_lijn_76(zicht, stil, true, i < 5, dt, stap);
            assert_eq!(zicht, 0.0, "beeld {i}");
        }
        // stil bij A: na een kwart seconde groeit hij, en is na zijn groeitijd helemaal
        let wacht = (LIJN_76_NA_STIL / dt).ceil() as usize;
        for _ in 0..wacht {
            (zicht, stil) = stap_lijn_76(zicht, stil, true, true, dt, stap);
        }
        assert!(zicht > 0.0);
        for _ in 0..((LIJN_76_GROEIT / dt).ceil() as usize) {
            (zicht, stil) = stap_lijn_76(zicht, stil, true, true, dt, stap);
        }
        assert_eq!(zicht, 1.0);
        // rijdt de camera weer (naar een ander Standpunt), dan blijft hij staan
        (zicht, stil) = stap_lijn_76(zicht, stil, true, false, dt, stap);
        assert_eq!(zicht, 1.0);
        // weg met de Coalitie: hij krimpt
        (zicht, _) = stap_lijn_76(zicht, stil, false, false, dt, stap);
        assert!(zicht < 1.0);
    }

    #[test]
    fn namen_uit_het_model_worden_stoelen() {
        assert_eq!(
            stoel_uit_naam("Stoel_3_2_1"),
            Some(Stoel {
                vak: 3,
                rij: 2,
                nummer: 1
            })
        );
        assert_eq!(
            stoel_uit_naam("Stoel_6_6_6"),
            Some(Stoel {
                vak: 6,
                rij: 6,
                nummer: 6
            })
        );
        // rij 1 heeft maar twee Stoelen, en de voorzittersstoel is geen Stoel van een Kamerlid
        assert_eq!(stoel_uit_naam("Stoel_1_1_3"), None);
        assert_eq!(stoel_uit_naam("Stoel_1_1_1_kuip"), None);
        assert_eq!(stoel_uit_naam("Voorzittersstoel"), None);
    }

    /// Een Zaal zonder GPU: 150 Stoelen zoals de glTF-lader ze neerzet (een Stoel met een kind
    /// met het leer), en een kuip die nooit van kleur wisselt.
    fn zaal_zonder_gpu() -> (App, Handle<StandardMaterial>) {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                std::time::Duration::from_millis(BEELD_MS),
            ))
            .init_asset::<StandardMaterial>()
            .init_resource::<Standen>()
            .add_plugins(ZaalPlugin { map: None });
        let blauw = app
            .world_mut()
            .resource_mut::<Assets<StandardMaterial>>()
            .add(StandardMaterial::from_color(Color::srgb(0.1, 0.2, 0.6)));
        for s in Stoel::alle() {
            let naam = format!("Stoel_{}_{}_{}", s.vak, s.rij, s.nummer);
            let stoel = app.world_mut().spawn(Name::new(naam)).id();
            app.world_mut().spawn((
                ChildOf(stoel),
                GltfMaterialName(STOEL_LEER.into()),
                MeshMaterial3d(blauw.clone()),
                Mesh3d::default(),
            ));
            app.world_mut().spawn((
                ChildOf(stoel),
                GltfMaterialName("stoel_kuip".into()),
                MeshMaterial3d(blauw.clone()),
                Mesh3d::default(),
            ));
        }
        (app, blauw)
    }

    /// Tijd per beeld in de proeven: 50 beelden per seconde, zoals de uitzending.
    const BEELD_MS: u64 = 20;

    /// Laat `seconden` voorbijgaan, beeld voor beeld.
    fn wacht(app: &mut App, seconden: f32) {
        for _ in 0..(seconden * 1000.0 / BEELD_MS as f32).round() as usize {
            app.update();
        }
    }

    fn zet_stand(app: &mut App, volgnummer: u64, kleuren: Vec<Kleur>) {
        let mut standen = app.world_mut().resource_mut::<Standen>();
        let vorige = standen.huidig.replace(GenummerdeStand {
            volgnummer,
            stand: Stand {
                stoelkleuren: kleuren,
                ..default()
            },
        });
        standen.vorige = vorige;
    }

    /// Kleur van het leer per Stoel, in de volgorde van de Stand.
    fn leerkleuren(app: &mut App) -> Vec<Srgba> {
        let mut q = app
            .world_mut()
            .query::<(&StoelLeer, &MeshMaterial3d<StandardMaterial>)>();
        let mut per_stoel: Vec<(usize, Handle<StandardMaterial>)> = q
            .iter(app.world())
            .map(|(s, m)| (s.index, m.0.clone()))
            .collect();
        per_stoel.sort_by_key(|(i, _)| *i);
        let materialen = app.world().resource::<Assets<StandardMaterial>>();
        per_stoel
            .iter()
            .map(|(_, h)| Srgba::from(materialen.get(h).unwrap().base_color))
            .collect()
    }

    fn ongeveer(a: Srgba, b: Srgba) -> bool {
        (a.red - b.red).abs() < 1e-3
            && (a.green - b.green).abs() < 1e-3
            && (a.blue - b.blue).abs() < 1e-3
    }

    #[test]
    fn alle_150_stoelen_krijgen_in_het_volgende_beeld_de_kleur_uit_de_stand() {
        let (mut app, blauw) = zaal_zonder_gpu();
        app.update();
        let origineel = Srgba::from(
            app.world()
                .resource::<Assets<StandardMaterial>>()
                .get(&blauw)
                .unwrap()
                .base_color,
        );
        let leer = leerkleuren(&mut app);
        assert_eq!(leer.len(), 150, "elke Stoel heeft één deel leer");
        assert!(
            leer.iter().all(|k| ongeveer(*k, origineel)),
            "zonder kleuren in de Stand: eigen leer"
        );

        // VOORBEELDGEGEVENS: alle Stoelen rood (#d4202c); het leer krijgt de helft (lineair) door de textuur
        zet_stand(&mut app, 1, vec!["#d4202c".parse().unwrap(); 150]);
        app.update();
        let rood_half = Srgba::from(leer_in_de_zaal(Kleur { r: 0xd4, g: 0x20, b: 0x2c }));
        let leer = leerkleuren(&mut app);
        let fout: Vec<usize> = (0..150)
            .filter(|i| !ongeveer(leer[*i], rood_half))
            .collect();
        assert!(fout.is_empty(), "Stoelen zonder de nieuwe kleur: {fout:?}");

        // één Stoel anders: alleen die wisselt, en een lege lijst geeft het eigen leer terug
        let mut kleuren = vec!["#d4202c".parse().unwrap(); 150];
        kleuren[Stoel {
            vak: 4,
            rij: 6,
            nummer: 6,
        }
        .index()
        .unwrap()] = "#00ae41".parse().unwrap();
        zet_stand(&mut app, 2, kleuren);
        wacht(&mut app, 1.05);
        let leer = leerkleuren(&mut app);
        assert_eq!(
            leer.iter().filter(|k| ongeveer(**k, rood_half)).count(),
            149
        );
        zet_stand(&mut app, 3, vec![]);
        wacht(&mut app, 1.05);
        assert!(
            leerkleuren(&mut app)
                .iter()
                .all(|k| ongeveer(*k, origineel))
        );
    }

    #[test]
    fn na_herverbinden_met_dezelfde_stand_loopt_er_geen_kleurgolf() {
        let (mut app, _) = zaal_zonder_gpu();
        app.update();
        // VOORBEELDGEGEVENS: alle Stoelen rood
        let rood: Vec<Kleur> = vec!["#d4202c".parse().unwrap(); 150];
        zet_stand(&mut app, 4, rood.clone());
        app.update();
        let voor = leerkleuren(&mut app);
        // de server viel weg en kwam terug: dezelfde Stand nog eens
        zet_stand(&mut app, 4, rood);
        app.update();
        assert!(!app.world().resource::<Golf>().bezig, "geen golf bij dezelfde Stand");
        assert_eq!(leerkleuren(&mut app), voor);
    }

    /// Het leermateriaal per Stoel, in de volgorde van de Stand.
    fn leermaterialen(app: &mut App) -> Vec<Handle<StandardMaterial>> {
        let mut q = app
            .world_mut()
            .query::<(&StoelLeer, &MeshMaterial3d<StandardMaterial>)>();
        let mut v: Vec<(usize, Handle<StandardMaterial>)> =
            q.iter(app.world()).map(|(s, m)| (s.index, m.0.clone())).collect();
        v.sort_by_key(|(i, _)| *i);
        v.into_iter().map(|(_, h)| h).collect()
    }

    #[test]
    fn de_kleur_gaat_als_een_golf_van_links_naar_rechts_in_een_seconde() {
        let (mut app, _) = zaal_zonder_gpu();
        app.update();
        // VOORBEELDGEGEVENS: alle Stoelen rood, daarna alle Stoelen groen
        let rood: Kleur = "#d4202c".parse().unwrap();
        let groen: Kleur = "#00ae41".parse().unwrap();
        let half = |k: Kleur| Srgba::from(leer_in_de_zaal(k));
        zet_stand(&mut app, 1, vec![rood; 150]);
        app.update();
        assert!(leerkleuren(&mut app).iter().all(|k| ongeveer(*k, half(rood))), "de eerste Stand meteen");

        zet_stand(&mut app, 2, vec![groen; 150]);
        app.update();
        let links_naar_rechts = stoelen_van_links_naar_rechts();
        wacht(&mut app, 0.5);
        let leer = leerkleuren(&mut app);
        let (links, rechts) = (links_naar_rechts[0], links_naar_rechts[149]);
        assert!(ongeveer(leer[links], half(groen)), "halverwege: links al groen");
        assert!(ongeveer(leer[rechts], half(rood)), "halverwege: rechts nog rood");
        let groen_nu = links_naar_rechts.iter().take_while(|&&i| ongeveer(leer[i], half(groen))).count();
        assert!((40..110).contains(&groen_nu), "halverwege een aaneengesloten stuk links: {groen_nu}");

        wacht(&mut app, 0.52);
        assert!(leerkleuren(&mut app).iter().all(|k| ongeveer(*k, half(groen))), "na een seconde alles groen");
    }

    #[test]
    fn stoelen_die_gelijk_blijven_veranderen_niet() {
        let (mut app, _) = zaal_zonder_gpu();
        app.update();
        let rood: Kleur = "#d4202c".parse().unwrap();
        let blauw: Kleur = "#12357a".parse().unwrap();
        // VOORBEELDGEGEVENS: links 75 rood en rechts 75 blauw; daarna rechts ook rood
        let links_naar_rechts = stoelen_van_links_naar_rechts();
        let mut eerst = vec![blauw; 150];
        for &i in &links_naar_rechts[..75] {
            eerst[i] = rood;
        }
        zet_stand(&mut app, 1, eerst);
        app.update();
        let voor = leermaterialen(&mut app);
        zet_stand(&mut app, 2, vec![rood; 150]);
        for _ in 0..60 {
            app.update();
            let nu = leermaterialen(&mut app);
            for &i in &links_naar_rechts[..75] {
                assert_eq!(nu[i], voor[i], "een rode Stoel links houdt zijn materiaal");
            }
        }
    }

    #[test]
    fn vervagen_laat_alle_stoelen_tegelijk_van_kleur_wisselen() {
        let (mut app, _) = zaal_zonder_gpu();
        app.update();
        // VOORBEELDGEGEVENS: alle Stoelen rood, daarna groen met Vervagen van anderhalve seconde
        let vervagen = Kleurovergang::standaard(Overgangsvorm::Vervagen);
        let mut stand = Stand { stoelkleuren: vec!["#d4202c".parse().unwrap(); 150], kleurovergang: vervagen, ..default() };
        app.world_mut().resource_mut::<Standen>().huidig = Some(GenummerdeStand { volgnummer: 1, stand: stand.clone() });
        app.update();
        stand.stoelkleuren = vec!["#00ae41".parse().unwrap(); 150];
        app.world_mut().resource_mut::<Standen>().huidig = Some(GenummerdeStand { volgnummer: 2, stand });
        app.update();
        wacht(&mut app, 0.75);
        let leer = leerkleuren(&mut app);
        let groen = Srgba::from(leer_in_de_zaal(Kleur { r: 0x00, g: 0xae, b: 0x41 }));
        assert!(!ongeveer(leer[0], groen), "halverwege nog niet groen");
        assert!(leer.iter().all(|k| ongeveer(*k, leer[0])), "halverwege links en rechts gelijk");
        wacht(&mut app, 0.8);
        assert!(leerkleuren(&mut app).iter().all(|k| ongeveer(*k, groen)), "na anderhalve seconde alles groen");
    }

    #[test]
    fn de_opbouw_kleurt_een_partij_tegelijk_de_grootste_eerst_en_kan_worden_overgeslagen() {
        let (mut app, _) = zaal_zonder_gpu();
        app.update();
        // VOORBEELDGEGEVENS: 40 Stoelen rood links, 110 groen rechts; anderhalve seconde per Partij
        let rood: Kleur = "#d4202c".parse().unwrap();
        let groen: Kleur = "#00ae41".parse().unwrap();
        let mut kleuren = vec![groen; 150];
        for i in stoelen_van_links_naar_rechts().into_iter().take(40) {
            kleuren[i] = rood;
        }
        let opbouw = Kleurovergang::standaard(Overgangsvorm::Opbouw);
        let stand = Stand { stoelkleuren: kleuren.clone(), kleurovergang: opbouw, ..default() };
        app.world_mut().resource_mut::<Standen>().huidig = Some(GenummerdeStand { volgnummer: 1, stand: stand.clone() });
        app.update();
        let lin = |k: Kleur| Srgba::from(leer_in_de_zaal(k));
        let stap = |app: &App| app.world().resource::<Opbouwstand>().stap.map(|(k, _)| k);
        let tel = |app: &mut App, k: Kleur| leerkleuren(app).iter().filter(|l| ongeveer(**l, lin(k))).count();

        // de eerste Stand na het opstarten komt meteen; de volgende bouwt op
        let mut nieuw = stand.clone();
        nieuw.stoelkleuren.iter_mut().for_each(|k| *k = if *k == rood { groen } else { rood });
        app.world_mut().resource_mut::<Standen>().huidig = Some(GenummerdeStand { volgnummer: 2, stand: nieuw.clone() });
        app.update();
        wacht(&mut app, 0.74);
        assert!(app.world().resource::<Opbouwstand>().bezig);
        assert_eq!(stap(&app), None, "eerst worden de Stoelen donker");
        let wachtkleur = Srgba::from(leeg_leer());
        let bijna = |l: &Srgba| (l.red - wachtkleur.red).abs().max((l.green - wachtkleur.green).abs()) < 0.01;
        assert!(leerkleuren(&mut app).iter().all(bijna), "alle 150 (bijna) in de wachtkleur");

        // de grootste Partij (nu rood, 110) eerst en flitst kort op; de rest wacht donker
        wacht(&mut app, 0.36);
        assert_eq!(stap(&app), Some(rood));
        assert_eq!(leerkleuren(&mut app).iter().filter(|l| ongeveer(**l, wachtkleur)).count(), 40);
        assert_eq!(tel(&mut app, rood), 0, "rood flitst, lichter dan zijn eigen kleur");
        // midden in de stap staat rood in zijn eigen kleur
        wacht(&mut app, 0.4);
        assert_eq!(tel(&mut app, rood), 110, "midden in de stap de eigen kleur");
        // in de volgende stap is rood gedimd naar grijs, zodat alleen groen in kleur staat
        wacht(&mut app, 1.44);
        assert_eq!(stap(&app), Some(groen));
        assert_eq!(tel(&mut app, rood), 0, "rood gedimd");
        let gedimd = Srgba::from(gedimd_leer(rood));
        let grijs = (gedimd.red - gedimd.green).abs().max((gedimd.red - gedimd.blue).abs());
        let vol = Srgba::from(leer_in_de_zaal(rood));
        assert!(grijs < 0.3 * (vol.red - vol.green).abs(), "gedimd is bijna grijs: {gedimd:?} tegen {vol:?}");
        assert!(gedimd.red + gedimd.green + gedimd.blue < vol.red + vol.green + vol.blue, "en donkerder");
        // drie lichtheden: leeg donker, al geweest middengrijs, aan de beurt vol
        let licht = |l: Srgba| helderheid(LinearRgba::from(l));
        assert!(licht(gedimd) > 2.0 * licht(wachtkleur), "al geweest is veel lichter dan leeg: {gedimd:?} {wachtkleur:?}");
        let blauw: Kleur = "#0e3a8c".parse().unwrap();
        let (b, r) = (licht(Srgba::from(gedimd_leer(blauw))), licht(gedimd));
        assert!((b - r).abs() < 0.1 * r, "elke Partij even licht gedimd, ook een donkere: {b} {r}");
        // na de laatste stap komt alles tegelijk terug in zijn eigen kleur
        wacht(&mut app, 1.5);
        assert_eq!(tel(&mut app, rood), 110);
        assert_eq!(tel(&mut app, groen), 40);
        assert!(!app.world().resource::<Opbouwstand>().bezig, "na de laatste Partij en haar nagloed klaar");

        // overslaan: dezelfde kleuren met Vervagen; de Partijen die nog wachtten, kleuren meteen mee
        app.world_mut().resource_mut::<Standen>().huidig = Some(GenummerdeStand { volgnummer: 3, stand });
        app.update();
        wacht(&mut app, 1.0);
        assert_eq!(stap(&app), Some(groen), "groen (110) is nu het grootst");
        let mut over = app.world().resource::<Standen>().huidig.clone().unwrap();
        over.volgnummer = 4;
        over.stand.kleurovergang = Kleurovergang { vorm: Overgangsvorm::Vervagen, duur_ms: gedeeld::OPBOUW_OVERSLAAN_MS };
        app.world_mut().resource_mut::<Standen>().huidig = Some(over);
        app.update();
        assert!(!app.world().resource::<Opbouwstand>().bezig);
        wacht(&mut app, 0.55);
        assert_eq!((tel(&mut app, groen), tel(&mut app, rood)), (110, 40));
    }

    #[test]
    fn de_zaal_dimt_naar_de_kleurkracht_zolang_er_stoelen_gekleurd_zijn() {
        let (mut app, _) = zaal_zonder_gpu();
        let grijs = Color::srgb(0.6, 0.6, 0.6);
        let vloer = app.world_mut().resource_mut::<Assets<StandardMaterial>>().add(StandardMaterial::from(grijs));
        app.world_mut().spawn((GltfMaterialName("vloer".into()), MeshMaterial3d(vloer.clone()), Mesh3d::default()));
        let licht = |app: &mut App| LinearRgba::from(app.world().resource::<Assets<StandardMaterial>>().get(&vloer).unwrap().base_color).red;
        let origineel = LinearRgba::from(grijs).red;
        zet_stand(&mut app, 1, vec![]);
        app.update();
        assert_eq!(licht(&mut app), origineel, "zonder kleur zoals gebakken");

        // VOORBEELDGEGEVENS: alle Stoelen rood, standaard-Kleurkracht 50: een derde van het licht
        zet_stand(&mut app, 2, vec!["#d4202c".parse().unwrap(); 150]);
        wacht(&mut app, 0.5);
        let halverwege = licht(&mut app);
        let doel = origineel * MINSTE_LICHT.sqrt();
        assert!(halverwege < origineel && halverwege > doel, "het licht gaat mee met de overgang");
        wacht(&mut app, 0.6);
        assert!((licht(&mut app) - doel).abs() < 1e-4);

        // Kleur uit: weer zoals gebakken
        zet_stand(&mut app, 3, vec![]);
        wacht(&mut app, 1.1);
        assert!((licht(&mut app) - origineel).abs() < 1e-4);
    }

    #[test]
    fn het_hout_wordt_grijzer_zolang_er_stoelen_gekleurd_zijn() {
        let (mut app, _) = zaal_zonder_gpu();
        let hout = app.world_mut().resource_mut::<Assets<StandardMaterial>>().add(StandardMaterial::from(Color::from(PERENHOUT)));
        app.world_mut().spawn((GltfMaterialName("perenhout_blad".into()), MeshMaterial3d(hout.clone()), Mesh3d::default()));
        let kleur = |app: &mut App| LinearRgba::from(app.world().resource::<Assets<StandardMaterial>>().get(&hout).unwrap().base_color);
        // hoe ver rood en blauw uit elkaar liggen, naar de helderheid: 0 is grijs
        let kleurig = |k: LinearRgba| (k.red - k.blue) / helderheid(k);
        zet_stand(&mut app, 1, vec![]);
        app.update();
        let eigen = kleur(&mut app);
        assert_eq!(eigen, LinearRgba::from(PERENHOUT), "zonder partijkleuren honingkleurig");

        // VOORBEELDGEGEVENS: alle Stoelen oranje, zoals de VVD
        zet_stand(&mut app, 2, vec!["#ff7a1a".parse().unwrap(); 150]);
        wacht(&mut app, 1.1);
        let gekleurd = kleur(&mut app);
        let rest = kleurig(gekleurd) / kleurig(eigen);
        assert!((rest - (1.0 - HOUT_GRIJS)).abs() < 1e-3, "nog {rest} van zijn kleur");
        assert!(gekleurd.red > gekleurd.green && gekleurd.green > gekleurd.blue, "nog een zweem warm: {gekleurd:?}");

        // een oranje textuur, zoals het leer van de balies: factor keer textuur verliest evenveel kleur
        let oranje = LinearRgba::rgb(0.8, 0.41, 0.12);
        let k = minder_kleurig(LinearRgba::WHITE, oranje, HOUT_GRIJS);
        let samen = LinearRgba::rgb(k.red * oranje.red, k.green * oranje.green, k.blue * oranje.blue);
        let rest = kleurig(samen) / kleurig(oranje);
        assert!((rest - (1.0 - HOUT_GRIJS)).abs() < 1e-3, "de balies houden {rest} van hun kleur");
        assert!((helderheid(samen) - helderheid(oranje)).abs() < 1e-4, "even licht");

        zet_stand(&mut app, 3, vec![]);
        wacht(&mut app, 1.1);
        let terug = kleur(&mut app);
        assert!((terug.red - eigen.red).abs() < 1e-4 && (terug.blue - eigen.blue).abs() < 1e-4, "weer honingkleurig: {terug:?}");
    }

    #[test]
    fn de_snelheid_van_de_stijl_maakt_de_golf_sneller() {
        let (mut app, _) = zaal_zonder_gpu();
        app.update();
        let rood: Kleur = "#d4202c".parse().unwrap();
        let mut stand = Stand { stoelkleuren: vec![rood; 150], ..default() };
        stand.stijl.snelheid = 200;
        app.world_mut().resource_mut::<Standen>().huidig =
            Some(GenummerdeStand { volgnummer: 1, stand: stand.clone() });
        app.update();
        stand.stoelkleuren = vec!["#00ae41".parse().unwrap(); 150];
        app.world_mut().resource_mut::<Standen>().huidig =
            Some(GenummerdeStand { volgnummer: 2, stand });
        app.update();
        wacht(&mut app, 0.52);
        let groen = Srgba::from(leer_in_de_zaal(Kleur { r: 0x00, g: 0xae, b: 0x41 }));
        assert!(leerkleuren(&mut app).iter().all(|k| ongeveer(*k, groen)), "snelheid 200: na een halve seconde klaar");
    }

    #[test]
    fn elke_stoel_krijgt_zijn_eigen_vak_van_de_stoelkaart() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<StandardMaterial>()
            .init_asset::<Image>()
            .init_resource::<Standen>()
            .add_plugins(ZaalPlugin { map: None });
        // zoals zaal/export.py hem schrijft: per Stoel een vak in UV van glTF
        let json = r#"{"px": 3072, "stoelen": {
            "Stoel_1_1_1": [0.0, 0.0, 0.0769, 0.0833],
            "Stoel_3_2_1": [0.5, 0.25, 0.5769, 0.3333]}}"#;
        let kaart = app.world_mut().resource_mut::<Assets<Image>>().add(Image::default());
        app.insert_resource(Stoellicht::uit_json(json, kaart.clone()).unwrap());
        // een Stoel zoals de glTF-lader hem neerzet: per materiaal een deel
        let mut stoel = |naam: &str| {
            let s = app.world_mut().spawn(Name::new(naam.to_string())).id();
            ["stoel_leer", "perenhout", "stoel_poot"].map(|m| {
                app.world_mut()
                    .spawn((ChildOf(s), Mesh3d::default(), GltfMaterialName(m.into())))
                    .id()
            })
        };
        let [a_leer, a_kuip, a_poot] = stoel("Stoel_1_1_1");
        let [b_leer, b_kuip, _] = stoel("Stoel_3_2_1");
        let zonder = stoel("Stoel_6_6_6");
        app.update();
        let vak = |e: Entity| app.world().get::<Lightmap>(e).map(|l| (l.uv_rect, l.image.clone()));
        let a = Some((Rect::new(0.0, 0.0, 0.0769, 0.0833), kaart.clone()));
        let b = Some((Rect::new(0.5, 0.25, 0.5769, 0.3333), kaart.clone()));
        assert_eq!((vak(a_leer), vak(a_kuip)), (a.clone(), a));
        assert_eq!((vak(b_leer), vak(b_kuip)), (b.clone(), b));
        assert_eq!(vak(a_poot), None, "kleine delen krijgen live licht (zie STOEL_GEBAKKEN)");
        for e in zonder {
            assert_eq!(vak(e), None, "een Stoel zonder vak houdt het live licht");
        }
    }

    #[test]
    fn een_vak_buiten_de_stoelkaart_is_een_fout() {
        let json = r#"{"px": 3072, "stoelen": {"Stoel_1_1_1": [0.9, 0.0, 1.2, 0.1]}}"#;
        assert!(Stoellicht::uit_json(json, Handle::default()).is_err());
        let json = r#"{"px": 3072, "stoelen": {"Voorzittersstoel": [0.0, 0.0, 0.1, 0.1]}}"#;
        assert!(Stoellicht::uit_json(json, Handle::default()).is_err());
    }

    #[test]
    fn de_kuip_van_een_stoel_houdt_zijn_eigen_kleur() {
        let (mut app, blauw) = zaal_zonder_gpu();
        app.update();
        zet_stand(&mut app, 1, vec!["#d4202c".parse().unwrap(); 150]);
        app.update();
        let mut q = app
            .world_mut()
            .query_filtered::<(&GltfMaterialName, &MeshMaterial3d<StandardMaterial>), Without<StoelLeer>>();
        let kuipen: Vec<_> = q.iter(app.world()).collect();
        assert_eq!(kuipen.len(), 150);
        assert!(kuipen.iter().all(|(_, m)| m.0 == blauw));
    }

    /// Een Stand met een Persoonskaart in de Ether voor het Kamerlid op `stoel`, of zonder.
    fn zet_persoonskaart(app: &mut App, volgnummer: u64, stoel: Option<Stoel>, kleuren: Vec<Kleur>) {
        zet_persoonskaart_van(app, volgnummer, stoel, kleuren, None);
    }

    /// Idem, voor een Kamerlid van een Partij met deze kleur.
    fn zet_persoonskaart_van(
        app: &mut App,
        volgnummer: u64,
        stoel: Option<Stoel>,
        kleuren: Vec<Kleur>,
        partijkleur: Option<&str>,
    ) {
        use gedeeld::persoonskaart::{Extra, Persoonsgegevens, Wie};
        use gedeeld::{Graphic, GraphicInBeeld};
        // VOORBEELDGEGEVENS
        let graphic = Graphic::Persoonskaart {
            wie: Wie::Eigen { id: "p1".into() },
            regel: String::new(),
            extra: Extra::default(),
            gegevens: Some(Persoonsgegevens {
                naam: "Proef Persoon".into(),
                voorletters: "PP".into(),
                foto: None,
                partij: partijkleur.map(|_| "cda".into()),
                functie: None,
                stoel,
                leeftijd: None,
                woonplaats: None,
                geboorteplaats: None,
                in_de_kamer_sinds: None,
            }),
        };
        let ether = GraphicInBeeld {
            id: 1,
            versie: 1,
            graphic,
            standpunt: None,
            getoond: 1,
            sinds_ms: 0,
            getoond_door: "Proef".into(),
            stijl: Default::default(),
            sjabloon: None,
        };
        let mut cijfers = gedeeld::cijfers::Cijfers::default();
        if let Some(k) = partijkleur {
            cijfers.partijen.push(gedeeld::cijfers::Partij {
                sleutel: "cda".into(),
                naam: "CDA".into(),
                kort: "CDA".into(),
                kleur: k.into(),
                kleur_tijdelijk: false,
                logo: None,
                fractie_zonder_lijst: false,
                voorgangers: vec![],
            });
        }
        let mut standen = app.world_mut().resource_mut::<Standen>();
        let vorige = standen.huidig.replace(GenummerdeStand {
            volgnummer,
            stand: Stand { ether: Some(ether), stoelkleuren: kleuren, cijfers, ..default() },
        });
        standen.vorige = vorige;
    }

    /// Hoe fel het leer van elke Stoel straalt, in de volgorde van de Stand.
    fn straling(app: &mut App) -> Vec<f32> {
        let mut q = app.world_mut().query::<(&StoelLeer, &MeshMaterial3d<StandardMaterial>)>();
        let mut per_stoel: Vec<(usize, Handle<StandardMaterial>)> =
            q.iter(app.world()).map(|(s, m)| (s.index, m.0.clone())).collect();
        per_stoel.sort_by_key(|(i, _)| *i);
        let materialen = app.world().resource::<Assets<StandardMaterial>>();
        per_stoel
            .iter()
            .map(|(_, h)| {
                let e = materialen.get(h).unwrap().emissive;
                e.red + e.green + e.blue
            })
            .collect()
    }

    #[test]
    fn het_bloklicht_flitst_met_de_stap_blijft_branden_en_ligt_rond_de_voeten_van_het_blok() {
        let per_stap = 1.5;
        assert_eq!(opbouwlicht_sterkte(0.0, per_stap), 0.0, "begint uit");
        let top = (0..30).map(|i| opbouwlicht_sterkte(i as f32 * 0.05, per_stap)).fold(0.0, f32::max);
        assert!(top > 0.95, "flitst op: {top}");
        let midden = opbouwlicht_sterkte(0.9, per_stap);
        assert!((midden - OPBOUWLICHT_BLIJFT).abs() < 0.05, "blijft branden: {midden}");
        assert!(opbouwlicht_sterkte(per_stap, per_stap) < 1e-3, "uit voor de volgende stap");
        // een blok van vier: een voet per Stoel, op de vloer net voor de Stoel, naar het midden
        let vier: Vec<usize> = stoelen_van_links_naar_rechts().into_iter().take(4).collect();
        let voeten = stoelvoeten(&vier);
        assert_eq!(voeten.len(), 4);
        for (v, &i) in voeten.iter().zip(&vier) {
            let stoel = Vec3::from(gedeeld::zaalkaart::STOELPLEKKEN[i]);
            let opzij = v.with_y(0.0).distance(stoel.with_y(0.0));
            assert!((opzij - STOELVOET_VOOR).abs() < 1e-3, "net voor de Stoel: {opzij}");
            assert!(v.with_y(0.0).length() < stoel.with_y(0.0).length(), "naar het midden");
            assert!(v.y < stoel.y - 0.5 && v.y > -0.5, "op de vloer: {}", v.y);
        }
        // het licht reikt maar zo ver buiten de voeten dat het pad naast het blok donker blijft
        assert!(OPBOUWLICHT_BUITEN <= 1.0 && OPBOUWLICHT_BINNEN < OPBOUWLICHT_BUITEN);
    }

    #[test]
    fn de_bies_en_de_naad_krijgen_een_donkere_tint_van_het_leer_van_hun_stoel() {
        let (mut app, _) = zaal_zonder_gpu();
        // de bies en de naad van het model zijn donkerblauw
        let blauw = app.world_mut().resource_mut::<Assets<StandardMaterial>>().add(StandardMaterial::from_color(Color::srgb(0.0, 0.1, 0.4)));
        let stoel = Stoel { vak: 2, rij: 3, nummer: 1 };
        let ouder = app
            .world_mut()
            .query::<(Entity, &Name)>()
            .iter(app.world())
            .find(|(_, n)| stoel_uit_naam(n.as_str()) == Some(stoel))
            .map(|(e, _)| e)
            .unwrap();
        let delen: Vec<Entity> = [STOEL_BIES, STOEL_NAAD]
            .map(|naam| {
                app.world_mut()
                    .spawn((ChildOf(ouder), GltfMaterialName(naam.into()), MeshMaterial3d(blauw.clone()), Mesh3d::default()))
                    .id()
            })
            .into();
        app.update();
        // VOORBEELDGEGEVENS: alle Stoelen groen
        let groen = Kleur { r: 0x2d, g: 0xbe, b: 0x4f };
        zet_stand(&mut app, 1, vec![groen; AANTAL_STOELEN]);
        app.update();
        app.update();
        let leer = LinearRgba::from(leer_in_de_zaal(groen));
        let materialen = app.world().resource::<Assets<StandardMaterial>>();
        for (e, donker) in delen.into_iter().zip([BIES_DONKER, NAAD_DONKER]) {
            let m = materialen.get(&app.world().get::<MeshMaterial3d<StandardMaterial>>(e).unwrap().0).unwrap();
            let k = LinearRgba::from(m.base_color);
            assert!((k.green - leer.green * donker).abs() < 1e-4 && k.green > k.blue, "groen, niet blauw: {k:?}");
            assert!(m.base_color_texture.is_none(), "zonder de blauwe textuur");
        }
    }

    #[test]
    fn tijdens_de_opbouw_ligt_het_bloklicht_rond_de_partij_van_de_stap_en_daarna_niet() {
        let (mut app, _) = zaal_zonder_gpu();
        app.update();
        // VOORBEELDGEGEVENS: 100 Stoelen rood links, 50 blauw rechts
        let rood = Kleur { r: 200, g: 20, b: 20 };
        let blauw = Kleur { r: 20, g: 20, b: 200 };
        let volgorde = stoelen_van_links_naar_rechts();
        let opbouw = Kleurovergang::standaard(Overgangsvorm::Opbouw);
        let stand = Stand { stoelkleuren: vec![GRIJS; AANTAL_STOELEN], kleurovergang: opbouw, ..default() };
        app.world_mut().resource_mut::<Standen>().huidig = Some(GenummerdeStand { volgnummer: 1, stand: stand.clone() });
        app.update();
        let mut nieuw = stand;
        for (r, &i) in volgorde.iter().enumerate() {
            nieuw.stoelkleuren[i] = if r < 100 { rood } else { blauw };
        }
        app.world_mut().resource_mut::<Standen>().huidig = Some(GenummerdeStand { volgnummer: 2, stand: nieuw });
        app.update();
        assert!(app.world().resource::<crate::occlusie::Vloerlicht>().blok.is_none(), "in de inleiding nog niet");
        // na de inleiding en een stukje van de eerste stap: rood licht op
        wacht(&mut app, 1.3);
        let blok = app.world().resource::<crate::occlusie::Vloerlicht>().blok.clone().expect("licht op het blok");
        let mut rood_blok = volgorde[..100].to_vec();
        rood_blok.sort();
        assert_eq!(blok.voeten, stoelvoeten(&rood_blok), "rond de voeten van het rode blok");
        assert!(blok.licht.red > blok.licht.blue, "met wat van de partijkleur");
        wacht(&mut app, 6.0);
        assert!(app.world().resource::<crate::occlusie::Vloerlicht>().blok.is_none(), "na de Opbouw uit");
    }

    #[test]
    fn de_stoel_van_de_persoonskaart_licht_op_ook_als_de_stoelen_van_kleur_wisselen() {
        let (mut app, _) = zaal_zonder_gpu();
        app.update();
        let stoel = Stoel { vak: 2, rij: 3, nummer: 1 };
        let i = stoel.index().unwrap();
        zet_persoonskaart(&mut app, 1, Some(stoel), vec![]);
        wacht(&mut app, 1.0);
        let s = straling(&mut app);
        assert!(s[i] > 0.0, "de Stoel straalt");
        assert!(s.iter().enumerate().all(|(n, e)| n == i || *e == 0.0), "alleen die Stoel");
        let leer = leerkleuren(&mut app);
        assert!(ongeveer(leer[i], leer[0]), "het leer houdt zijn kleur");

        // nieuwe Stoelkleuren (zoals een Zetelverdeling): de Stoel straalt in de nieuwe kleur
        zet_persoonskaart(&mut app, 2, Some(stoel), vec!["#d4202c".parse().unwrap(); 150]);
        wacht(&mut app, 2.0);
        let rood_half = Srgba::from(leer_in_de_zaal(Kleur { r: 0xd4, g: 0x20, b: 0x2c }));
        assert!(ongeveer(leerkleuren(&mut app)[i], rood_half));
        // gekleurd leer straalt zacht in zijn kleur (de Kleurkracht); de uitgelichte Stoel feller
        let s = straling(&mut app);
        assert!(s[i] > s[(i + 1) % 150] + 0.1, "de Stoel straalt boven de rest uit");

        // zonder Persoonskaart straalt hij weer als de rest
        zet_persoonskaart(&mut app, 3, None, vec!["#d4202c".parse().unwrap(); 150]);
        wacht(&mut app, 1.0);
        let s = straling(&mut app);
        assert!(s.iter().all(|e| (*e - s[0]).abs() < 1e-4));
        assert!(ongeveer(leerkleuren(&mut app)[i], rood_half));
    }

    #[test]
    fn de_stoel_van_de_persoonskaart_krijgt_de_kleur_van_de_partij_en_straalt_daarin() {
        let (mut app, _) = zaal_zonder_gpu();
        app.update();
        let stoel = Stoel { vak: 2, rij: 3, nummer: 1 };
        let i = stoel.index().unwrap();
        // VOORBEELDGEGEVENS: alle Stoelen blauw, het Kamerlid van een groene Partij
        zet_persoonskaart_van(&mut app, 1, Some(stoel), vec!["#1f4fd6".parse().unwrap(); 150], Some("#007c5e"));
        wacht(&mut app, 1.0);
        let groen: Kleur = "#007c5e".parse().unwrap();
        // gedempt, zodat het portret het eerste leespunt blijft
        let verwacht = gedempt(leer_in_de_zaal(groen));
        assert!(ongeveer(leerkleuren(&mut app)[i], Srgba::from(verwacht)), "het leer is groen");
        assert!(helderheid(verwacht) < helderheid(leer_in_de_zaal(groen)), "en minder licht dan gewoon");
        let mut q = app.world_mut().query::<(&StoelLeer, &MeshMaterial3d<StandardMaterial>)>();
        let h = q.iter(app.world()).find(|(s, _)| s.index == i).unwrap().1.0.clone();
        let e = app.world().resource::<Assets<StandardMaterial>>().get(&h).unwrap().emissive;
        assert!(e.green > e.red && e.green > e.blue, "straalt groen, geen wit: {e:?}");
    }

    #[test]
    fn een_stoel_die_niet_meedoet_is_donker_en_straalt_niet() {
        let (mut app, _) = zaal_zonder_gpu();
        app.update();
        // VOORBEELDGEGEVENS: Partij uitgelicht, 26 groene Stoelen en de rest grijs
        let groen: Kleur = "#00ae41".parse().unwrap();
        let kleuren: Vec<Kleur> = (0..150).map(|i| if i < 26 { groen } else { GRIJS }).collect();
        zet_stand(&mut app, 1, kleuren);
        app.update();
        let leer = leerkleuren(&mut app);
        let licht = |k: Srgba| 0.2126 * k.red + 0.7152 * k.green + 0.0722 * k.blue;
        assert!(licht(leer[100]) < licht(leer[0]) * 0.5, "grijs is veel donkerder dan de Partij");
        let s = straling(&mut app);
        assert_eq!(s[100], 0.0);
        assert!(s[0] > 0.0);
    }

    #[test]
    fn de_lijn_bij_76_staat_alleen_bij_de_coalitie_in_de_tint_van_accent() {
        let partijen = vec!["d66".to_string(), "cda".to_string()];
        let coalitie = gedeeld::Graphic::Coalitie { set: "tk2025".into(), partijen: partijen.clone(), cijfers: None };
        let balk = gedeeld::Graphic::Coalitiebalk { set: "tk2025".into(), partijen, cijfers: None };
        assert!(lijn_76_bij(Some(&coalitie)));
        assert!(!lijn_76_bij(Some(&balk)), "de Coalitiebalk heeft 76 al in de balk");
        assert!(!lijn_76_bij(None));
        // VOORBEELDGEGEVENS: een rode Accent; het getal houdt tint en kleurigheid, geen pastel
        let accent = Kleur { r: 0xe8, g: 0x2e, b: 0x5c };
        let getal = Oklcha::from(lijn_76_kleur(accent) * (1.0 / GETAL_76_LICHT));
        let eigen = Oklcha::from(Srgba::rgb_u8(accent.r, accent.g, accent.b));
        assert!(getal.lightness <= LIJN_76_L + 0.01, "{getal:?}");
        assert!((getal.hue - eigen.hue).abs() < 3.0 && (getal.chroma - eigen.chroma).abs() < 0.02, "Accent, niet pastel: {getal:?} {eigen:?}");
        // een lichte Accent wordt niet lichter dan het licht mag zijn
        let licht = Oklcha::from(lijn_76_kleur(Kleur { r: 0xff, g: 0xc0, b: 0xd0 }) * (1.0 / GETAL_76_LICHT));
        assert!(licht.lightness <= LIJN_76_L + 0.01, "{licht:?}");
    }

    #[test]
    fn actief_is_het_lichtst_al_geweest_grijs_en_leeg_donker_blauwgrijs_niet_zwart() {
        // VOORBEELDGEGEVENS: de felste kleuren uit het palet van een uitslag
        for k in ["#e8336b", "#2dbe4f", "#0a8a74", "#2b63d9", "#a8c81e", "#ff7a1a"] {
            let g = Oklcha::from(gedimd_leer(k.parse().unwrap()));
            assert!(g.chroma <= GEDIMD_HOOGSTE_C + 1e-3, "{k}: {g:?}");
        }
        let leeg = Srgba::from(leeg_leer() * (1.0 / kalibratie().albedo));
        assert!(leeg.blue > leeg.red + 0.03, "blauwgrijs: {leeg:?}");
        let licht = helderheid(LinearRgba::from(leeg));
        assert!(licht > 0.025, "geen zwart gat: {licht}");
        assert!(helderheid(gedimd_leer("#2b63d9".parse().unwrap())) > 2.0 * helderheid(leeg_leer()), "donkerder dan al geweest");
        // een donkere Partij (JA21) is aan de beurt lichter dan haar gewone kleur en veel lichter
        // dan al geweest, en houdt haar tint
        let ja21: Kleur = "#3a4fb8".parse().unwrap();
        let (actief, gewoon) = (actief_leer(ja21, 0.0), leer_in_de_zaal(ja21));
        assert!(helderheid(actief) > 1.2 * helderheid(gewoon), "lichter dan gewoon");
        assert!(helderheid(actief) > 2.0 * helderheid(gedimd_leer(ja21)), "veel lichter dan al geweest");
        assert!((Oklcha::from(actief).hue - Oklcha::from(gewoon).hue).abs() < 3.0, "zelfde tint");
        // een lichte Partij (VVD-oranje) verandert niet
        let vvd: Kleur = "#ff7a1a".parse().unwrap();
        assert!((helderheid(actief_leer(vvd, 0.0)) - helderheid(leer_in_de_zaal(vvd))).abs() < 1e-3);
    }

    #[test]
    fn het_sleutellicht_hangt_opzij_onder_het_plafond_en_het_wapen_wordt_reliëf() {
        // de camera van Aanschuiven bij een blok links, 5 m van de Stoelen
        let camera = Transform::from_xyz(-2.0, 3.0, 1.0).looking_at(Vec3::new(-5.0, 1.0, -3.0), Vec3::Y);
        let (plek, doel) = sleutelplek(&camera, 5.0);
        assert!(plek.y <= SLEUTEL_HOOGSTE_Y && plek.y > doel.y + 1.5, "van boven, onder het plafond: {plek}");
        let naar_lamp = (plek - doel).with_y(0.0).normalize();
        let naar_camera = (camera.translation - doel).with_y(0.0).normalize();
        let hoek = naar_lamp.angle_between(naar_camera).to_degrees();
        assert!(hoek > 45.0, "van opzij, niet van voren: {hoek}");
        let wit = Color::srgb(0.8, 0.8, 0.78);
        assert_eq!(wapen_bij(wit, 0.0), (wit, WAPEN_STRAALT), "in een wijd shot wit");
        let (k, straalt) = wapen_bij(wit, 1.0);
        let k = LinearRgba::from(k);
        assert!(k.red < 0.01 && k.alpha < 0.5, "van dichtbij een donkere laag over het leer: {k:?}");
        assert_eq!(straalt.red + straalt.green + straalt.blue, 0.0, "zonder eigen licht");
    }

    #[test]
    fn het_sleutellicht_hangt_in_de_nis_en_onder_de_tribune_onder_het_lage_plafond() {
        // de camera op de vlag naast de Voorzitter: de spot zou in de nis boven 4,14 m hangen
        let camera = Transform::from_xyz(5.0, 2.2, 2.5).looking_at(Vec3::new(7.1, 2.2, 6.2), Vec3::Y);
        let (plek, _) = sleutelplek(&camera, 4.0);
        assert!(plek.z <= VOORWAND_Z, "binnen de voorwand: {plek}");
        if plek.z > NIS_Z {
            assert!(plek.y < 4.14, "onder het plafond van de nis: {plek}");
        }
        // een camera op de achterste rij links: de spot onder de tribune en binnen de wand
        let camera = Transform::from_xyz(-6.0, 3.0, -6.0).looking_at(Vec3::new(-9.0, 1.5, -10.0), Vec3::Y);
        let (plek, _) = sleutelplek(&camera, 5.0);
        assert!(plek.xz().length() <= WAND_STRAAL + 1e-3, "binnen de wand: {plek}");
        if plek.xz().length() > TRIBUNE_STRAAL {
            assert!(plek.y < 2.71, "onder de tribune: {plek}");
        }
    }
}


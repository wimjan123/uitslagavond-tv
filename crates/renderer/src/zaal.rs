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
#[cfg(test)]
use gedeeld::uitslagindeling::stoelen_van_links_naar_rechts;
use gedeeld::sjabloon::{GRIJS, Kleurovergang, Overgangsvorm};
use gedeeld::{Kleur, Stoel};
use gedeeld::zaalprofiel::Zaalprofiel;
use serde::Deserialize;

use crate::afwerking::{Afgewerkt, AfwerkingPlugin};
use crate::omgeving::{self, OmgevingPlugin, Reflecties};
use crate::volging::Standen;
#[cfg(test)]
use crate::{BREEDTE, HOOGTE};
use crate::kleurgolf::{self, Opbouwdeel};
use crate::lichtkaart;

#[cfg(test)]
const WAPEN_STRAALT: LinearRgba = LinearRgba::rgb(0.22, 0.22, 0.21);
/// De straal in meter van een vlak licht uit de bak, live als spot: alleen voor de glans.
const VLAK_LICHT_STRAAL: f32 = 0.8;

#[derive(Resource, Clone)]
pub struct Profiel(pub std::sync::Arc<Zaalprofiel>);

impl Default for Profiel {
    fn default() -> Self {
        Self(gedeeld::zaalprofiel::standaard())
    }
}

pub struct ZaalPlugin {
    /// Map met de bestanden uit `zaal/maak.sh`; `None` voor een Renderer zonder Zaal.
    pub map: Option<PathBuf>,
}

impl Plugin for ZaalPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Profiel>()
            .insert_resource(ZaalKlaar(self.map.is_none()))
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
                    (stel_stof_en_hout_bij, stel_emissie_bij).chain(),
                    ((herken_stoelen, maak_voorbeeld_stoelen, kleur_stoelen, kleur_voorbeeld_stoelen, licht_stoel_op, kleur_de_bies, verlicht_de_opbouw, zet_sleutellicht, zet_titellicht).chain(), dim_zaal.after(kleur_stoelen), geef_stoelen_licht),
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
                .add_systems(Startup, (laad.after(crate::beeld::bouw), zet_meerderheidslijn))
                .add_systems(Update, (stel_materialen_bij, meld_klaar, toon_meerderheidslijn));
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
    origineel: Handle<StandardMaterial>,
}

/// Schaduw-leer alleen zichtbaar voor de Preview-camera (`Rol::Voorbeeld`, ADR 0005), zodat een
/// klaargezet Stoelbeeld of Graphic al echt in 3D-Preview te zien is zonder Live te raken.
#[derive(Component, Debug)]
struct StoelLeerVoorbeeld {
    index: usize,
    origineel: Handle<StandardMaterial>,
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
            StoelLeerVoorbeeld { index: stoel.index, origineel: stoel.origineel.clone() },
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
    profiel: Res<Profiel>,
    standen: Res<Standen>,
    mut leer: Query<(&StoelLeerVoorbeeld, &mut MeshMaterial3d<StandardMaterial>)>,
    nieuw: Query<(), Added<StoelLeerVoorbeeld>>,
    mut materialen: ResMut<Assets<StandardMaterial>>,
    mut pm: ResMut<StoelMaterialen>,
) {
    if leer.is_empty() || (!standen.is_changed() && nieuw.is_empty()) {
        return;
    }
    let Some(huidig) = &standen.huidig else { return };
    let stand = &huidig.stand;

    let kleuren: Vec<Kleur> = if let Some(sb) = stand.stoelbeeld_voor_voorbeeld() {
        if matches!(sb.bron, gedeeld::Stoelbron::Uit) {
            Vec::new()
        } else {
            stand.klaar_stoelkleuren.clone()
        }
    } else if let Some(klaar) = stand.graphic_voor_voorbeeld() {
        if let Some(g_kleuren) = klaar.graphic.stoelkleuren_voor(&profiel.0) {
            g_kleuren
        } else {
            stand.stoelkleuren.clone()
        }
    } else {
        stand.stoelkleuren.clone()
    };

    let kracht_u8 = stand
        .stoelbeeld_voor_voorbeeld()
        .and_then(|sb| sb.kleurkracht)
        .unwrap_or(stand.stijl.kleurkracht);
    let kracht = f32::from(kracht_u8.min(100)) / 100.0;

    for (stoel, mut mat) in &mut leer {
        let origineel = &stoel.origineel;
        let gewenst = match kleuren.get(stoel.index).copied() {
            None => origineel.clone(),
            Some(kleur) => match pm.per_kleur.get(&(origineel.id(), kleur)) {
                Some(h) => h.clone(),
                None => {
                    let Some(mut m) = materialen.get(origineel).cloned() else { continue };
                    m.base_color = leer_bij(kleur, 0.0).into();
                    m.emissive = straling_bij(kleur, kracht, 0.0);
                    let h = materialen.add(m);
                    pm.per_kleur.insert((origineel.id(), kleur), h.clone());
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
#[cfg(test)]
const STOEL_BIES: &str = "stoel_bies";
#[cfg(test)]
const STOEL_NAAD: &str = "stoel_naad";
const BIES_DONKER: f32 = 0.45;
const NAAD_DONKER: f32 = 0.3;

/// Eén materiaal per kleur, gedeeld door alle Stoelen met die kleur.
#[derive(Resource, Default)]
struct StoelMaterialen {
    originelen: std::collections::HashSet<AssetId<StandardMaterial>>,
    /// Stoelen met hetzelfde basismateriaal en dezelfde kleur delen één materiaal.
    per_kleur: HashMap<(AssetId<StandardMaterial>, Kleur), Handle<StandardMaterial>>,
    /// Elke Stoel gebruikt tijdelijk een eigen materiaal midden in een kleurgolf.
    per_stoel: HashMap<(AssetId<StandardMaterial>, usize), Handle<StandardMaterial>>,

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
    pub fn uit_json(tekst: &str, kaart: Handle<Image>, profiel: &Zaalprofiel) -> Result<Self, String> {
        let k: Stoelkaart = serde_json::from_str(tekst).map_err(|e| e.to_string())?;
        let mut vakken = HashMap::new();
        for (naam, [x0, y0, x1, y1]) in k.stoelen {
            if stoelindex(&naam, profiel).is_none() {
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

/// Geeft het leer en de kuip van elke Stoel het gebakken licht uit zijn vak, zodra ze in de
/// wereld komen.
fn geef_stoelen_licht(
    profiel: Res<Profiel>,
    mut commands: Commands,
    licht: Option<Res<Stoellicht>>,
    nieuw: Query<(Entity, &GltfMaterialName), Added<Mesh3d>>,
    ouders: Query<&ChildOf>,
    namen: Query<&Name>,
) {
    let Some(licht) = licht else { return };
    for (e, materiaal) in &nieuw {
        if !profiel.0.materialen.stoel_gebakken.contains(&materiaal.0) {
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
fn lees_stoelnaam(naam: &str) -> Option<Stoel> {
    let mut delen = naam
        .strip_prefix("Stoel_")?
        .split('_')
        .map(|d| d.parse::<u8>().ok());
    let stoel = Stoel {
        vak: delen.next()??,
        rij: delen.next()??,
        nummer: delen.next()??,
    };
    delen.next().is_none().then_some(stoel)
}

fn stoelindex(naam: &str, profiel: &Zaalprofiel) -> Option<usize> {
    profiel.index(lees_stoelnaam(naam)?)
}

#[cfg(test)]
fn stoel_uit_naam(naam: &str) -> Option<Stoel> {
    let stoel = lees_stoelnaam(naam)?;
    stoel.index().map(|_| stoel)
}

/// Maximale afstand tot het groepsmidden waarbij gelijke gebakken lampen samengaan.
const LAMP_BUNDEL_STRAAL: f32 = 2.2;
/// Maximaal hoogteverschil binnen één gebundelde lampgroep (houdt plafondlagen gescheiden).
const LAMP_HOOGTE_MARGE: f32 = 0.6;
/// Onder deze verlichtingssterkte (in lux) draagt een gebakken lamp niet merkbaar meer bij.
const LAMP_DREMPEL_LUX: f32 = 0.25;
/// Kleinste bereik van een gebakken lamp in meter.
const LAMP_MIN_BEREIK: f32 = 2.5;

#[derive(Debug, Clone)]
struct GebakkenLamp {
    punt: bool,
    vlak: bool,
    positie: Vec3,
    richting: Vec3,
    lumen: f32,
    kleur: [f32; 3],
    kegel: f32,
    zacht: f32,
    straal: f32,
    bereik: f32,
}

fn is_puntlamp(l: &Lamp) -> bool {
    l.soort == "POINT" || l.kegel >= 3.0
}

fn kleur_dichtbij(a: [f32; 3], b: [f32; 3]) -> bool {
    (a[0] - b[0]).abs() <= 0.05 && (a[1] - b[1]).abs() <= 0.05 && (a[2] - b[2]).abs() <= 0.05
}

fn lamp_bereik(max_lumen: f32, spreiding: f32, max_bereik: f32) -> f32 {
    let basis = (max_lumen.max(0.0) / (4.0 * std::f32::consts::PI * LAMP_DREMPEL_LUX)).sqrt();
    (basis + spreiding).clamp(LAMP_MIN_BEREIK, max_bereik)
}

/// Bundelt nabije gelijke gebakken lampen (`live == false`) en beperkt hun bereik naar hun
/// lichtsterkte. Live lampen blijven ongemoeid (die handelt `laad` direct af).
fn bundel_gebakken_lampen(lampen: &[Lamp], max_bereik: f32) -> Vec<GebakkenLamp> {
    let mut indices: Vec<usize> = lampen
        .iter()
        .enumerate()
        .filter(|(_, l)| !l.live && l.lumen > 0.0)
        .map(|(i, _)| i)
        .collect();
    // Deterministische volgorde zodat bundeling niet afhangt van de volgorde in licht.json.
    indices.sort_by(|&a, &b| {
        let (la, lb) = (&lampen[a], &lampen[b]);
        la.soort
            .cmp(&lb.soort)
            .then_with(|| la.positie[1].total_cmp(&lb.positie[1]))
            .then_with(|| la.positie[0].total_cmp(&lb.positie[0]))
            .then_with(|| la.positie[2].total_cmp(&lb.positie[2]))
    });

    struct Groep {
        leden: Vec<usize>,
        som_pos: Vec3,
    }

    let mut groepen: Vec<Groep> = Vec::new();
    for idx in indices {
        let l = &lampen[idx];
        let pos = Vec3::from(l.positie);
        let dir = Vec3::from(l.richting).normalize_or(Vec3::NEG_Y);
        let punt = is_puntlamp(l);
        let vlak = l.soort == "AREA";

        let mut beste: Option<(usize, f32)> = None;
        for (gi, g) in groepen.iter().enumerate() {
            let kern = &lampen[g.leden[0]];
            if is_puntlamp(kern) != punt || (kern.soort == "AREA") != vlak {
                continue;
            }
            if !kleur_dichtbij(kern.kleur, l.kleur) {
                continue;
            }
            if (kern.positie[1] - l.positie[1]).abs() > LAMP_HOOGTE_MARGE {
                continue;
            }
            if !punt {
                if (kern.kegel - l.kegel).abs() > 0.25 || (kern.zacht - l.zacht).abs() > 0.15 {
                    continue;
                }
                let kern_dir = Vec3::from(kern.richting).normalize_or(Vec3::NEG_Y);
                if kern_dir.dot(dir) < 0.95 {
                    continue;
                }
            }
            let midden = g.som_pos / g.leden.len() as f32;
            let afstand = pos.distance(midden);
            if afstand <= LAMP_BUNDEL_STRAAL
                && beste.is_none_or(|(_, beste_afstand)| afstand < beste_afstand)
            {
                beste = Some((gi, afstand));
            }
        }

        if let Some((gi, _)) = beste {
            groepen[gi].leden.push(idx);
            groepen[gi].som_pos += pos;
        } else {
            groepen.push(Groep { leden: vec![idx], som_pos: pos });
        }
    }

    groepen
        .into_iter()
        .map(|g| {
            let kern = &lampen[g.leden[0]];
            let punt = is_puntlamp(kern);
            let vlak = kern.soort == "AREA";
            let mut totaal_lumen = 0.0_f32;
            let mut max_lumen = 0.0_f32;
            let mut pos = Vec3::ZERO;
            let mut dir = Vec3::ZERO;
            let mut kleur = [0.0_f32; 3];
            let mut kegel = 0.0_f32;
            let mut zacht = 0.0_f32;

            for &i in &g.leden {
                let l = &lampen[i];
                let w = l.lumen;
                totaal_lumen += w;
                max_lumen = max_lumen.max(w);
                pos += Vec3::from(l.positie) * w;
                dir += Vec3::from(l.richting).normalize_or(Vec3::NEG_Y) * w;
                for c in 0..3 {
                    kleur[c] += l.kleur[c] * w;
                }
                kegel += l.kegel * w;
                zacht += l.zacht * w;
            }
            pos /= totaal_lumen;
            let richting = dir.normalize_or(Vec3::NEG_Y);
            for c in &mut kleur {
                *c /= totaal_lumen;
            }
            kegel /= totaal_lumen;
            zacht /= totaal_lumen;

            let spreiding = g
                .leden
                .iter()
                .map(|&i| Vec3::from(lampen[i].positie).distance(pos))
                .fold(0.0_f32, f32::max);
            let meervoud = g.leden.len() > 1;
            let straal = if vlak && !punt { VLAK_LICHT_STRAAL } else { 0.0 };
            let kegel = if !punt && meervoud {
                let half = (kegel / 2.0).min(1.5);
                ((half.tan() + spreiding * 0.12).atan().min(1.5)) * 2.0
            } else {
                kegel
            };
            let zacht = if vlak { 1.0 } else { zacht };

            GebakkenLamp {
                punt,
                vlak,
                positie: pos,
                richting,
                lumen: totaal_lumen,
                kleur,
                kegel,
                zacht,
                straal,
                bereik: lamp_bereik(max_lumen, spreiding, max_bereik),
            }
        })
        .collect()
}

fn laad(
    profiel: Res<Profiel>,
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
        let licht = Stoellicht::uit_json(&tekst, kaart, &profiel.0)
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

    for l in lampen.iter().filter(|l| l.live) {
        let positie = Vec3::from(l.positie);
        let kleur = Color::linear_rgb(l.kleur[0], l.kleur[1], l.kleur[2]);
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
    }

    // De andere lampen zitten in de bak. Hier verlichten ze alleen wat niet gebakken is, zonder
    // schaduw; op de gebakken vlakken geven ze alleen glans. Nabije gelijke lampen gaan samen en
    // zwakkere lampen krijgen een korter bereik zodat de GPU veel minder lampen per pixel rekent.
    let aantal_gebakken = lampen.iter().filter(|l| !l.live).count();
    let gebundeld = bundel_gebakken_lampen(&lampen, crate::beeld::BEELD.lamp_bereik);
    if aantal_gebakken != gebundeld.len() {
        info!("gebakken lampen gebundeld: {aantal_gebakken} -> {}", gebundeld.len());
    }
    for l in &gebundeld {
        let kleur = Color::linear_rgb(l.kleur[0], l.kleur[1], l.kleur[2]);
        let boven = if l.richting.y.abs() > 0.99 {
            Vec3::Z
        } else {
            Vec3::Y
        };
        let plek = Transform::from_translation(l.positie).looking_to(l.richting, boven);
        if l.punt {
            commands.spawn((
                PointLight {
                    color: kleur,
                    intensity: l.lumen,
                    range: l.bereik,
                    radius: l.straal,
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
            let zacht = if l.vlak { 1.0 } else { l.zacht };
            commands.spawn((
                SpotLight {
                    color: kleur,
                    intensity: l.lumen,
                    range: l.bereik,
                    radius: l.straal,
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
              mut geladen: ResMut<ModelGeladen>,
              profiel: Res<Profiel>| {
            let mut gebakken = 0;
            let mut stoelen = 0;
            for e in kinderen.iter_descendants(klaar.entity) {
                stoelen += namen
                    .get(e)
                    .is_ok_and(|n| stoelindex(n.as_str(), &profiel.0).is_some())
                    as usize;
                if namen.get(e).is_ok_and(|n| n.as_str() == "Zaal_Vast") {
                    for d in kinderen.iter_descendants(e).chain([e]) {
                        if materiaalnamen.get(d).is_ok_and(|m| profiel.0.materialen.verborgen.contains(&m.0)) {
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
                if namen.get(e).is_ok_and(|n| profiel.0.schil.naamvoorvoegsels.iter().any(|b| n.as_str().starts_with(b))) {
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
    profiel: Res<Profiel>,
    mut commands: Commands,
    nieuwe_namen: Query<(Entity, &Name), Added<Name>>,
    nieuwe_materialen: Query<(Entity, &GltfMaterialName, &MeshMaterial3d<StandardMaterial>), Added<GltfMaterialName>>,
    ouders: Query<&ChildOf>,
    namen: Query<&Name>,
) {
    for (e, naam) in &nieuwe_namen {
        if stoelindex(naam.as_str(), &profiel.0).is_some() {
            commands.entity(e).insert(ZaalStoel);
        }
    }
    let materialen = &profiel.0.materialen;
    for (e, materiaal, basis) in &nieuwe_materialen {
        let bekleding = materialen.is_bekleding(&materiaal.0);
        let bies = materialen.bies.as_ref() == Some(&materiaal.0);
        let naad = materialen.naad.as_ref() == Some(&materiaal.0);
        if !(bekleding || bies || naad) {
            continue;
        }
        let index = ouders.iter_ancestors(e)
            .find_map(|a| stoelindex(namen.get(a).ok()?.as_str(), &profiel.0));
        if let Some(index) = index {
            if bekleding {
                commands.entity(e).insert(StoelLeer { index, origineel: basis.0.clone() });
            } else {
                commands.entity(e).insert(StoelBies { index, naad });
            }
        }
    }
}

/// Geeft de bies en de naad van elke Stoel een donkere tint van zijn leer, ook midden in een
/// kleurgolf: per materiaal van het leer één materiaal voor de bies en één voor de naad.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn kleur_de_bies(
    profiel: Res<Profiel>,
    standen: Res<Standen>,
    golf: Res<Golf>,
    uitlichting: Res<Uitlichting>,
    leer: Query<(&StoelLeer, &MeshMaterial3d<StandardMaterial>)>,
    gewijzigd_leer: Query<(), (With<StoelLeer>, Changed<MeshMaterial3d<StandardMaterial>>)>,
    mut bies: Query<(&StoelBies, &mut MeshMaterial3d<StandardMaterial>), Without<StoelLeer>>,
    nieuw_bies: Query<(), Added<StoelBies>>,
    mut materialen: ResMut<Assets<StandardMaterial>>,
    mut per_leer: Local<HashMap<(AssetId<StandardMaterial>, bool), Handle<StandardMaterial>>>,
    mut origineel: Local<[Option<Handle<StandardMaterial>>; 2]>,
    mut leer_van: Local<Vec<Option<AssetId<StandardMaterial>>>>,
    mut gedaan: Local<bool>,
) {
    if bies.is_empty() {
        return;
    }
    if *gedaan
        && !golf.bezig
        && !golf.is_changed()
        && !uitlichting.is_changed()
        && !standen.is_changed()
        && !profiel.is_changed()
        && gewijzigd_leer.is_empty()
        && nieuw_bies.is_empty()
    {
        return;
    }
    *gedaan = true;
    for (b, m) in &bies {
        let o = &mut origineel[b.naad as usize];
        if o.is_none() {
            *o = Some(m.0.clone());
        }
    }
    leer_van.clear();
    leer_van.resize(profiel.0.stoelaantal, None);
    for (s, m) in &leer {
        if let Some(l) = leer_van.get_mut(s.index) {
            *l = Some(m.0.id());
        }
    }
    let gebruikt: std::collections::HashSet<AssetId<StandardMaterial>> = leer_van.iter().flatten().copied().collect();
    // materialen van leer dat niet meer gebruikt wordt, kunnen weg
    per_leer.retain(|(id, _), _| gebruikt.contains(id));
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
    langs_boog: bool,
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
        wacht: LinearRgba,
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
                let (rang, laatste) = (self.rang[i], self.rang.len().saturating_sub(1));
                let f = if self.langs_boog && self.vorm == Overgangsvorm::Vervagen {
                    kleurgolf::vervaag_langs_boog(rang, laatste, self.tijd, self.duur)
                } else {
                    kleurgolf::voortgang(self.vorm, rang, laatste, self.tijd, self.duur)
                };
                if f >= 1.0 || van == lineair(naar) {
                    Stoelstand::Klaar
                } else if f <= 0.0 {
                    Stoelstand::Wacht
                } else {
                    meng(van, van_straalt, naar, f)
                }
            }
            Overgangsvorm::Opbouw => {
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
                        let (g, a) = (self.opbouw.gloed(i, t), self.opbouw.actief(i, t));
                        if f >= 1.0 && g <= 0.0 && a <= 0.0 {
                            return Stoelstand::Klaar;
                        }
                        // de kleur (zolang ze aan de beurt is iets lichter), met een zachte gloed
                        let kleur = naar.map_or(lineair(None), |k| lineair(Some(k)).mix(&actief_leer(k, self.nabij), a));
                        let leer = wacht.mix(&kleur, f).mix(&lineair(Some(Kleur { r: 255, g: 255, b: 255 })), GLOED_LICHT * g);
                        let eigen = naar.filter(|k| *k != GRIJS).map_or(LinearRgba::BLACK, |k| gekalibreerd(k, 0.0));
                        let straling = LinearRgba::BLACK.mix(&straalt(naar), f) + eigen * (GLOED_STRAALT * g + NAGLOED_STRAALT * a);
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
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Opbouwstand {
    /// Er loopt een Opbouw.
    pub bezig: bool,
    /// De kleur die nu oplicht, met de seconden sinds hij begon; `None` als de Stoelen nog donker
    /// worden.
    pub stap: Option<(Kleur, f32)>,
    /// Seconden voor de Partij die nu aan de beurt is.
    pub per_stap: f32,
    /// De hele Opbouw en de seconden sinds hij begon, zodat een Graphic precies met de Stoelen
    /// mee kan lopen (de Zetelstrook).
    pub opbouw: crate::kleurgolf::Opbouw,
    pub tijd: f32,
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

/// De Partij die aan de beurt is, heeft minstens deze lichtheid (Oklab, voor het leer): een
/// donkere partijkleur (JA21, PVV) wordt zolang iets lichter in haar eigen tint, zodat ze naast de
/// donkere lege Stoelen te vinden is. Aan het eind van haar beurt krijgt ze haar gewone kleur terug.
const ACTIEF_L: f32 = 0.6;

/// Het leer van een lege Stoel in de Opbouw (lineair).
fn leeg_leer(profiel: &Zaalprofiel) -> LinearRgba {
    let materiaal = &profiel.materialen;
    in_oklab(materiaal.opbouwkleur.unwrap_or(materiaal.basiskleur), 1.0, 1.0) * kalibratie().albedo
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
/// Bij de Opbouw: hoeveel een Stoel die zijn kleur krijgt naar wit opschuift, en hoe sterk hij
/// dan extra straalt in zijn eigen kleur. Een witte flits van 30 procent en 0,4 straling oogde als
/// een kermis; nu is het een zachte gloed.
const GLOED_LICHT: f32 = 0.06;
const GLOED_STRAALT: f32 = 0.12;
/// Zolang een Partij aan de beurt is, straalt ze zo zacht na in haar eigen kleur, zodat haar blok
/// bij het label te vinden blijft.
const NAGLOED_STRAALT: f32 = 0.05;
/// Hoeveel licht de rest van de Zaal bij Kleurkracht 100 overhoudt, zolang er Stoelen gekleurd
/// zijn. Daartussen daalt het licht in gelijke stappen voor het oog: bij 50 ongeveer 40 procent.
/// Met een tiende (bij 50 een derde) waren de wijde shots na compressie te donker, met tapijt en
/// banken die wegzakten (council-ronde 6). Met de toonweergave ACES (meer contrast, diepere
/// schaduwen) zakte de Zaal bij 0,16 weg; nu bij 50 ongeveer de helft, en de gekleurde Stoelen
/// springen er nog steeds uit.


/// De Kleurkracht van de Ether, van 0 tot 1 (inclusief losse Stoelbeeld-override uit ADR 0005).
fn kleurkracht(standen: &Standen) -> f32 {
    let k = standen.huidig.as_ref().map_or(gedeeld::sjabloon::KLEURKRACHT, |s| {
        s.stand.ether_kleurkracht.unwrap_or_else(|| s.stand.stijl_van_ether().kleurkracht)
    });
    f32::from(k.min(100)) / 100.0
}

/// De Kleurovergang van de Stand en hoe lang die duurt, in seconden.
fn kleurovergang(standen: &Standen) -> (Kleurovergang, f32) {
    let (overgang, snelheid) = standen
        .huidig
        .as_ref()
        .map_or((Kleurovergang::default(), 100), |s| (s.stand.kleurovergang, s.stand.stijl_van_ether().snelheid));
    (overgang, kleurgolf::duur(overgang, snelheid))
}

/// Geeft elke Stoel de kleur uit de Stand. Na de eerste Stand gaat dat als een golf van links
/// naar rechts (zie `kleurgolf.rs`); Stoelen die gelijk blijven, veranderen niet. Zonder kleur
/// in de Stand krijgt de Stoel zijn eigen leer terug.
#[allow(clippy::too_many_arguments)]
fn kleur_stoelen(
    profiel: Res<Profiel>,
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
    let langs_boog = standen.huidig.as_ref()
        .is_some_and(|s| s.stand.uitzendmodus == gedeeld::Uitzendmodus::ProvincialeStaten);
    if leer.is_empty() && !langs_boog && !golf.langs_boog {
        return;
    }
    let nabij = nabijheid.map_or(0.0, |n| n.0);
    if !veranderd && !golf.bezig && nabij == golf.nabij {
        return;
    }
    if !nieuw_leer.is_empty() {
        pm.originelen.extend(leer.iter().map(|(stoel, _)| stoel.origineel.id()));
    }
    let Kleur { r, g, b } = profiel.0.materialen.basiskleur;
    let eigen_leer = LinearRgba::from(Srgba::rgb_u8(r, g, b));
    let wachtkleur = leeg_leer(&profiel.0);
    // van dichtbij anders (zie Kalibratie)
    let lineair = |k: Option<Kleur>| k.map_or(eigen_leer, |k| leer_bij(k, nabij));
    // Het leer straalt zacht in zijn eigen kleur, naar de Kleurkracht; het eigen leer en een
    // Stoel die niet meedoet niet.
    let kracht = kleurkracht(&standen);
    let straalt = |k: Option<Kleur>| k.map_or(LinearRgba::BLACK, |k| straling_bij(k, kracht, nabij));
    if kracht != golf.kracht || nabij != golf.nabij {
        // een andere Kleurkracht of camera: de materialen per kleur zijn anders
        for ((_, kleur), h) in &pm.per_kleur {
            if let Some(mut m) = materialen.get_mut(h) {
                m.base_color = lineair(Some(*kleur)).into();
                m.emissive = straalt(Some(*kleur));
            }
        }
        (golf.kracht, golf.nabij) = (kracht, nabij);
    }
    if profiel.is_changed() || golf.rang.is_empty() {
        *golf = Golf::default();
        let mut rang = vec![0; profiel.0.stoelaantal];
        for (r, &i) in profiel.0.stoelvolgorde.iter().enumerate() {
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
        let doel: Vec<Option<Kleur>> = (0..profiel.0.stoelaantal).map(|i| kleuren.get(i).copied()).collect();
        let ether_toon = standen.huidig.as_ref().and_then(|s| s.stand.ether.as_ref()).map(|e| e.getoond);
        golf.langs_boog = langs_boog;
        if !golf.begonnen || !nieuw_leer.is_empty() {
            golf.van = doel.iter().map(|k| lineair(*k)).collect();
            golf.van_straalt = doel.iter().map(|k| straalt(*k)).collect();
            golf.naar = doel;
            golf.bezig = false;
            golf.begonnen = standen.huidig.is_some();
            golf.laatste_toon = ether_toon;
        } else {
            let (overgang, duur) = kleurovergang(&standen);
            let vorm = overgang.vorm;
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
                let nu: Vec<(LinearRgba, LinearRgba)> = (0..profiel.0.stoelaantal)
                    .map(|i| match golf.stand(i, &lineair, &straalt, wachtkleur) {
                        Stoelstand::Wacht => (golf.van[i], golf.van_straalt[i]),
                        Stoelstand::Onderweg(k, st) => (k, st),
                        Stoelstand::Klaar => (lineair(golf.naar[i]), straalt(golf.naar[i])),
                    })
                    .collect();
                (golf.van, golf.van_straalt) = nu.into_iter().unzip();
                golf.naar = doel;
                golf.tijd = 0.0;
                (golf.vorm, golf.duur) = (vorm, duur);
                golf.opbouw = match vorm {
                    Overgangsvorm::Opbouw if golf.langs_boog => kleurgolf::Opbouw::langs_boog(
                        &golf.naar, &golf.rang, &profiel.0.stoelvolgorde, duur, overgang.opbouw,
                    ),
                    Overgangsvorm::Opbouw => kleurgolf::Opbouw::nieuw(&golf.naar, &golf.rang, duur, overgang.opbouw),
                    _ => kleurgolf::Opbouw::default(),
                };
                golf.bezig = true;
            }
        }
    }

    for (stoel, mut materiaal) in &mut leer {
        let i = stoel.index;
        let origineel = &stoel.origineel;
        let (true, Some(naar)) = (i < golf.van.len(), golf.naar.get(i).copied()) else {
            continue;
        };
        let gewenst = match golf.stand(i, &lineair, &straalt, wachtkleur) {
            Stoelstand::Klaar => match naar {
                None => origineel.clone(),
                Some(kleur) => match pm.per_kleur.get(&(origineel.id(), kleur)) {
                    Some(h) => h.clone(),
                    None => {
                        let Some(mut m) = materialen.get(origineel).cloned() else {
                            continue;
                        };
                        m.base_color = lineair(Some(kleur)).into();
                        m.emissive = straalt(Some(kleur));
                        let h = materialen.add(m);
                        pm.per_kleur.insert((origineel.id(), kleur), h.clone());
                        h
                    }
                },
            },
            // nog niet aan de beurt: hij houdt wat hij had
            Stoelstand::Wacht => continue,
            // midden in de golf: een eigen materiaal voor deze Stoel, tot hij klaar is
            Stoelstand::Onderweg(kleur, straling) => {
            let h = match pm.per_stoel.get(&(origineel.id(), i)) {
                Some(h) => h.clone(),
                None => {
                    let Some(m) = materialen.get(origineel).cloned() else {
                        continue;
                    };
                    let h = materialen.add(m);
                    pm.per_stoel.insert((origineel.id(), i), h.clone());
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
            per_stap: golf.opbouw.stap(golf.tijd).map_or(golf.opbouw.per_stap, |(k, _)| golf.opbouw.lengte(k)),
            opbouw: golf.opbouw.clone(),
            tijd: golf.tijd,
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
/// Het extra licht op de top (1 is twee keer zo licht) en wat daarna blijft. Met 6,5 was de vloer
/// onder het blok een felle vlek; nu is het een zachte lichtplek.
const OPBOUWLICHT_TOP: f32 = 3.0;
const OPBOUWLICHT_BLIJFT: f32 = 0.85;
/// Rond de voet van elke Stoel van het blok is de vloer tot zoveel meter vol licht, en bij zoveel
/// meter is het licht weg. Zo ligt het licht dicht om de Stoelen en wijst het naar het blok; een
/// kring tot 2 m buiten de buitenste Stoel was breder dan het blok, en het open pad ernaast werd
/// het lichtste vlak in beeld (council-ronde 7).
const OPBOUWLICHT_BINNEN: f32 = 0.35;
const OPBOUWLICHT_BUITEN: f32 = 1.0;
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
fn stoelvoeten(profiel: &Zaalprofiel, stoelen: &[usize]) -> Vec<Vec3> {
    stoelen
        .iter()
        .filter_map(|&i| profiel.stoelen.get(i))
        .map(|p| {
            let p = Vec3::from(p.positie);
            // de bovenkant van de rugleuning staat 0,8 m boven de vloer van zijn rij
            p - p.with_y(0.0).normalize_or_zero() * profiel.stoelvoet_voor.unwrap_or(0.3)
                - Vec3::Y * profiel.stoelhoogte.unwrap_or(0.8)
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

fn verlicht_de_opbouw(
    profiel: Res<Profiel>,
    golf: Res<Golf>,
    mut vloer: ResMut<crate::occlusie::Vloerlicht>,
    mut cache: Local<Option<(usize, Vec<Vec3>)>>,
) {
    let stap = (golf.bezig && golf.vorm == Overgangsvorm::Opbouw).then(|| golf.opbouw.stap(golf.tijd)).flatten();
    if stap.is_none() {
        *cache = None;
        if vloer.blok.is_some() {
            vloer.blok = None;
        }
        return;
    }
    let blok = stap.and_then(|(k, t)| {
        let voeten = match cache.as_ref() {
            Some((ck, v)) if *ck == k && !profiel.is_changed() => v.clone(),
            _ => {
                let blok: Vec<usize> = (0..golf.opbouw.stap_van.len()).filter(|&i| golf.opbouw.stap_van[i] == Some(k)).collect();
                let v = stoelvoeten(&profiel.0, &blok);
                *cache = Some((k, v.clone()));
                v
            }
        };
        let sterkte = OPBOUWLICHT_TOP * opbouwlicht_sterkte(t, golf.opbouw.lengte(k));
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
/// Het zaalprofiel bepaalt de maximale hoogte.
const SLEUTEL_AFSTAND: f32 = 4.0;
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
fn sleutelplek(profiel: &Zaalprofiel, camera: &Transform, afstand: f32) -> (Vec3, Vec3) {
    use gedeeld::zaalprofiel::Achterwand;
    let doel = camera.translation + camera.forward().as_vec3() * afstand;
    let mut plek = doel - sleutelrichting(camera) * SLEUTEL_AFSTAND;
    let r = &profiel.vliegruimte;
    let licht = profiel.sleutellicht.as_ref();
    let voor_z = licht.map_or(r.voor_diepte, |l| l.voor_z);
    let diepte = licht.map_or(r.straal, |l| l.straal);
    plek.z = plek.z.min(voor_z);
    match r.achterwand {
        Achterwand::Rond if plek.z < 0.0 && plek.xz().length() > diepte => {
            let binnen = plek.xz().normalize() * diepte;
            (plek.x, plek.z) = (binnen.x, binnen.y);
        }
        Achterwand::Recht => {
            plek.x = plek.x.clamp(-r.voor_halve_breedte, r.voor_halve_breedte);
            plek.z = plek.z.max(-diepte);
        }
        Achterwand::Rond => {}
    }
    let achter = match r.achterwand {
        Achterwand::Rond => plek.xz().length(),
        Achterwand::Recht => -plek.z,
    };
    let hoogste = if let Some([grens, y]) = licht.and_then(|l| l.laag_voor) && plek.z > grens {
        y
    } else if let Some([grens, y]) = licht.and_then(|l| l.laag_achter) && plek.z < 0.0 && achter > grens {
        y
    } else {
        licht.map_or(r.plafond, |l| l.plafond_y)
    };
    plek.y = plek.y.min(hoogste);
    (plek, doel)
}

/// Het wapen bij deze nabijheid: van wit en zacht stralend (`wit`) naar een donkere laag over het
/// leer, en de straling.
fn wapen_bij(wit: Color, nabij: f32, emissie: LinearRgba) -> (Color, LinearRgba) {
    if nabij <= 0.0 {
        return (wit, emissie);
    }
    let wit = LinearRgba::from(wit);
    let donker = LinearRgba::new(0.0, 0.0, 0.0, WAPEN_NABIJ_DEKKING);
    (wit.mix(&donker, nabij).into(), emissie * (1.0 - nabij))
}

#[derive(Default)]
struct SleutelCache {
    vorig: Option<f32>,
    vorig_leer: Option<f32>,
    wapen_wit: HashMap<AssetId<StandardMaterial>, Color>,
    stoel_in_beeld: Option<f32>,
    laatste_stoel: Option<bool>,
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn zet_sleutellicht(
    profiel: Res<Profiel>,
    mut commands: Commands,
    nabijheid: Option<Res<crate::lens::Nabijheid>>,
    uitlichting: Res<Uitlichting>,
    titel: Res<Titelsterkte>,
    golf: Res<Golf>,
    camera: Query<(Ref<Transform>, Ref<Projection>), (With<crate::beeld::HoofdCamera>, Without<Sleutellicht>)>,
    mut licht: Query<(&mut SpotLight, &mut Transform, &mut Visibility), With<Sleutellicht>>,
    leer: Query<&MeshMaterial3d<StandardMaterial>, With<StoelLeer>>,
    gewijzigd_leer: Query<(), (With<StoelLeer>, Changed<MeshMaterial3d<StandardMaterial>>)>,
    gebakken_zaal: Query<&MeshMaterial3d<StandardMaterial>, (With<Lightmap>, Without<StoelLeer>)>,
    wapens: Query<(&GltfMaterialName, &MeshMaterial3d<StandardMaterial>)>,
    mut materialen: ResMut<Assets<StandardMaterial>>,
    tijd: Res<Time>,
    mut cache: Local<SleutelCache>,
) {
    // De close-up-belichting is er voor een Stoel: zonder Stoel in beeld (de vlag, de katheder,
    // een wand) viel de spot willekeurig op de architectuur en tekenden plafondranden harde
    // lichtvlekken. Dan vloeit hij in [`STOEL_UIT_BEELD_S`] terug naar het gewone gebakken licht.
    let cam = camera.iter().next();
    let cam_veranderd = profiel.is_changed()
        || cam.as_ref().is_some_and(|(c, p)| c.is_changed() || p.is_changed());
    let stoel = match (cache.laatste_stoel, cam_veranderd) {
        (Some(s), false) => s,
        _ => {
            let s = cam.as_ref().is_some_and(|(c, projectie)| {
                let fov = match &**projectie {
                    Projection::Perspective(p) => p.fov,
                    _ => 0.5,
                };
                crate::lens::stoel_in_beeld(&profiel.0, c, fov)
            });
            cache.laatste_stoel = Some(s);
            s
        }
    };
    let doel = if stoel { 1.0 } else { 0.0 };
    let f = cache.stoel_in_beeld.get_or_insert(doel);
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
    if let Some((c, projectie)) = cam
        && nabij > 0.0
        && (cam_veranderd || uitlichting.is_changed() || cache.vorig != Some(nabij))
    {
        let fov = match &*projectie {
            Projection::Perspective(p) => p.fov,
            _ => 0.5,
        };
        let afstand = crate::lens::scherp_op(&profiel.0, &c, fov, uitlichting.stoel).unwrap_or(SLEUTEL_STANDAARD_AFSTAND);
        let (positie, doel) = sleutelplek(&profiel.0, &c, afstand);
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
    let nieuw = cache.vorig != Some(nabij);
    cache.vorig = Some(nabij);
    let leer_nieuw = cache.vorig_leer != Some(leer_gebakken);
    cache.vorig_leer = Some(leer_gebakken);
    let mut zet = |h: &Handle<StandardMaterial>, waarde: f32| {
        if materialen.get(h).is_some_and(|m| m.lightmap_exposure != waarde)
            && let Some(mut m) = materialen.get_mut(h)
        {
            m.lightmap_exposure = waarde;
        }
    };
    if leer_nieuw || !gewijzigd_leer.is_empty() || golf.is_changed() {
        for m in &leer {
            zet(&m.0, leer_gebakken);
        }
    }
    if !nieuw {
        return;
    }
    for m in &gebakken_zaal {
        zet(&m.0, zaal_gebakken);
    }
    for (naam, m) in &wapens {
        if profiel.0.materialen.stoelwapen.as_ref() != Some(&naam.0) {
            continue;
        }
        let Some(wit) = materialen.get(&m.0).map(|w| w.base_color) else { continue };
        let wit = *cache.wapen_wit.entry(m.0.id()).or_insert(wit);
        let (kleur, straling) = wapen_bij(wit, nabij, emissiekleur(&profiel.0, &naam.0).unwrap_or(LinearRgba::BLACK));
        if let Some(mut w) = materialen.get_mut(&m.0) {
            w.base_color = kleur;
            w.emissive = straling;
        }
    }
}

/// Bij de Titelkaart een gerichte lamp van boven op de middelste Stoelen, zoals een studiolamp:
/// het midden van de Zaal licht op en de rest valt terug (council-ronde 4: het totaalbeeld onder
/// de Titelkaart was overal even licht). Samen met de lichtplek op de vloer geeft dat het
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
const TITELPLEK_STRAAL: f32 = 4.2;
const TITELPLEK_LICHT: f32 = 1.1;

fn zet_titellicht(
    profiel: Res<Profiel>,
    mut commands: Commands,
    standen: Res<Standen>,
    tijd: Res<Time>,
    mut licht: Query<(&mut SpotLight, &mut Visibility), With<Titellicht>>,
    mut sterkte: ResMut<Titelsterkte>,
    mut vloer: ResMut<crate::occlusie::Vloerlicht>,
) {
    let Some(plaatsen) = &profiel.0.titellicht else { return };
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
            Transform::from_translation(Vec3::from(plaatsen.spot)).looking_at(Vec3::from(plaatsen.doel), Vec3::Y),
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
        midden: Vec3::from(plaatsen.vloerplek),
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
    ander_leer: HashMap<AssetId<StandardMaterial>, Handle<StandardMaterial>>,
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
            ander_leer: HashMap::new(),
        }
    }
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

/// Dimt de rest van de Zaal zolang er Stoelen gekleurd zijn, zodat hun kleuren opvallen: het
/// gebakken licht en het live licht samen, door de kleur van elk materiaal te verlagen. De
/// eerste Stand na het opstarten komt meteen, zonder overgang.
fn dim_zaal(
    profiel: Res<Profiel>,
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
        let doel = profiel.0.omgevingslicht(gekleurd, kleurkracht(&standen)) * if titel && profiel.0.titellicht.is_some() { TITEL_ZAALLICHT } else { 1.0 };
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
    d.onaf = false;

    for (e, naam, mut materiaal) in &mut delen {
        if profiel.0.materialen.stoelwapen.as_ref() == Some(&naam.0) {
            // het wapen dimt niet mee: anders wordt het op een gekleurde Stoel een donkere vlek
            continue;
        }
        let desaturatie = profiel.0.materialen.desaturatie.get(&naam.0).copied();
        if profiel.0.materialen.is_bekleding(&naam.0) {
            let kamerstoel = ouders
                .iter_ancestors(e)
                .any(|a| namen.get(a).is_ok_and(|n| stoelindex(n.as_str(), &profiel.0).is_some()));
            if kamerstoel {
                // het leer van een Kamerstoel dat herken_stoelen nog niet merkte
                continue;
            }
            // leer buiten de 150 Stoelen, zoals de stoelen van het kabinet: een eigen kopie,
            // zodat het leer van de Stoelen zelf niet dimt
            if pm.originelen.contains(&materiaal.0.id()) {
                let Some(m) = materialen.get(&materiaal.0).cloned() else {
                    d.onaf = true;
                    continue;
                };
                let kopie = d.ander_leer.entry(materiaal.0.id()).or_insert_with(|| materialen.add(m)).clone();
                materiaal.0 = kopie;
            }
        }
        let id = materiaal.0.id();
        if pm.originelen.contains(&id) {
            continue;
        }
        let origineel = match d.origineel.get(&id) {
            Some(k) => *k,
            None => {
                let Some(m) = materialen.get(id) else {
                    d.onaf = true;
                    continue;
                };
                let textuur = match (&m.base_color_texture, desaturatie.is_some()) {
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
            if let Some(factor) = profiel.0.materialen.neutrale_bekleding.filter(|_| d.ander_leer.values().any(|h| h.id() == id)) {
                // de kabinetsbank: naar grijs met dezelfde helderheid
                let grijs = helderheid(k) * factor;
                k = k.mix(&LinearRgba::new(grijs, grijs, grijs, alpha), neutraal);
            } else if let Some(factor) = desaturatie {
                // het hout: deels naar grijs met dezelfde helderheid, zodat een oranje Partij
                // niet wegvalt tegen het oranje perenhout
                k = minder_kleurig(k, textuur, neutraal * factor);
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
/// ([`gedeeld::uitslagindeling::meerderheidslijn`]). `zicht` loopt van 0 (weg) tot 1 (helemaal);
/// `stil` telt hoe lang de camera al stilstaat.
#[derive(Component)]
struct Meerderheidslijn {
    zicht: f32,
    stil: f32,
    camera: Option<Transform>,
}

/// De lijn bij 76 is licht op de vloer ([`crate::occlusie::Vloerlicht`]): een smalle felle kern
/// van zoveel meter breed met zoveel extra licht, in een brede zachte lichtstrook. Een effen
/// streep van 10 cm las vanaf Standpunt A als een rechtopstaande staaf (council-ronde 6); licht
/// alleen op de treden las als losse roze stukken tussen de bureaus (ronde 7). Nu valt het licht
/// ook op de stootborden (`occlusie.wgsl`), zodat de lijn één gloed is, met een rustiger kern.
const MEERDERHEIDSLIJN_BREEDTE: f32 = 0.14;
const MEERDERHEIDSLIJN_KERN: f32 = 3.0;
/// De lichtstrook om de lijn: zo breed (meter, met een zachte rand) en zoveel extra licht, met
/// zoveel van Accent erin (de rest warm wit).
const MEERDERHEIDSLIJN_GLOED_BREEDTE: f32 = 1.8;
const MEERDERHEIDSLIJN_GLOED: f32 = 1.5;
const MEERDERHEIDSLIJN_TINT: f32 = 0.7;
/// Het getal 76 plat op het open tapijt tussen de katheder en de voorzittersbank, in de richting
/// van de lijn: het midden zoveel meter van het midden van de Zaal, zo lang in de diepte, en zo
/// breed als de letters keer [`MEERDERHEIDSGETAL_BREED`]. Vanaf Standpunt A ongeveer 70 px hoog. Aan het
/// voeteind van de lijn was er tot de katheder maar plaats voor 35 tot 45 px (council-ronde 6).
const MEERDERHEIDSGETAL_HOOGTE: f32 = 1.65;
const MEERDERHEIDSGETAL_BREED: f32 = 1.05;
/// Zo lang groeit de lijn van voor naar achter, of krimpt hij weer, bij snelheid 100.
const MEERDERHEIDSLIJN_GROEIT: f32 = 0.6;
/// Zo lang staat de camera stil voor de lijn verschijnt, in seconden: tijdens een camerarit
/// leest een lijn in de Zaal als een losse prop.
const MEERDERHEIDSLIJN_NA_STIL: f32 = 0.25;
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
const MEERDERHEIDSGETAL_LICHT: f32 = 3.2;
/// De tint van Accent, met hoogstens deze lichtheid (Oklch): de kleur van het licht, niet van een
/// vlak, dus niet lichter gemaakt.
const MEERDERHEIDSLIJN_L: f32 = 0.7;
/// De zachte rand van de cijfers en de gloed eromheen, in pixels van [`meerderheidsgetal_beeld`] (letters
/// van 192 px): de standaardafwijking van de vervaging, en hoeveel van de gloed er blijft.
const MEERDERHEIDSGETAL_ZACHT_PX: f32 = 2.5;
const MEERDERHEIDSGETAL_GLOED_PX: f32 = 16.0;
const MEERDERHEIDSGETAL_GLOED: f32 = 0.2;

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

fn meerderheidslijn_punten(profiel: &Zaalprofiel) -> Vec<Vec3> {
    profiel.meerderheidslijn.iter().copied().map(Vec3::from).collect()
}

/// Een vervaging met een Gauss-kern van `sigma` pixels over een beeld van `b` breed, in twee
/// richtingen na elkaar.
fn vervaag(beeld: &[f32], b: usize, sigma: f32) -> Vec<f32> {
    let h = beeld.len() / b;
    let r = (sigma * 3.0).ceil() as i64;
    let mut kern: Vec<f32> = (-r..=r).map(|i| (-(i * i) as f32 / (2.0 * sigma * sigma)).exp()).collect();
    let inv_som = 1.0 / kern.iter().sum::<f32>();
    for w in &mut kern {
        *w *= inv_som;
    }
    let stap = |bron: &[f32], dx: i64, dy: i64| -> Vec<f32> {
        let mut uit = vec![0.0f32; b * h];
        for y in 0..h as i64 {
            for x in 0..b as i64 {
                let mut acc = 0.0;
                for (k, &w) in kern.iter().enumerate() {
                    let d = k as i64 - r;
                    let (px, py) = (x + d * dx, y + d * dy);
                    if px >= 0 && px < b as i64 && py >= 0 && py < h as i64 {
                        acc += w * bron[py as usize * b + px as usize];
                    }
                }
                uit[y as usize * b + x as usize] = acc;
            }
        }
        uit
    };
    stap(&stap(beeld, 1, 0), 0, 1)
}

/// Het getal 76 als beeld: witte cijfers met een zachte rand en een zachte gloed eromheen, met de
/// dekking in de alfa, en welk deel van de hoogte van het beeld de cijfers zelf zijn. Op de vloer
/// telt het licht op bij het tapijt (zie [`MEERDERHEIDSGETAL_LICHT`]).
fn meerderheidsgetal_beeld(meerderheid: u32) -> (Image, f32) {
    use ab_glyph::{Font, FontRef, PxScale, ScaleFont, point};
    use bevy::asset::RenderAssetUsages;
    use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
    let letter = FontRef::try_from_slice(include_bytes!("../assets/fonts/SchibstedGrotesk-ExtraBold-Cijfers.ttf"))
        .expect("Schibsted Grotesk ExtraBold");
    let schaal = PxScale::from(192.0);
    let geschaald = letter.as_scaled(schaal);
    let rand = (MEERDERHEIDSGETAL_GLOED_PX * 2.5).ceil();
    let mut x = rand;
    let mut tekens = Vec::new();
    for c in meerderheid.to_string().chars() {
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
    let zacht = vervaag(&alfa, b, MEERDERHEIDSGETAL_ZACHT_PX);
    let gloed = vervaag(&alfa, b, MEERDERHEIDSGETAL_GLOED_PX);
    let dekking: Vec<f32> = zacht.iter().zip(&gloed).map(|(z, g)| (z + g * MEERDERHEIDSGETAL_GLOED).min(1.0)).collect();
    // alleen het getal met zijn gloed: zo is de hoogte van het vlak de hoogte van de cijfers
    let gevuld: Vec<(usize, usize)> = (0..b * h).filter(|&i| alfa[i] > 0.0).map(|i| (i % b, i / b)).collect();
    let (x0, x1) = (gevuld.iter().map(|p| p.0).min().unwrap_or(0), gevuld.iter().map(|p| p.0).max().unwrap_or(b - 1));
    let (y0, y1) = (gevuld.iter().map(|p| p.1).min().unwrap_or(0), gevuld.iter().map(|p| p.1).max().unwrap_or(h - 1));
    let marge = (MEERDERHEIDSGETAL_GLOED_PX * 2.0) as usize;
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
fn meerderheidsgetal_vlak(lijn: &[Vec3], midden: Vec3, verhouding: f32, cijfers: f32) -> Mesh {
    use bevy::asset::RenderAssetUsages;
    use bevy::mesh::{Indices, PrimitiveTopology};
    let langs = (lijn[1] - lijn[0]).with_y(0.0).normalize_or(Vec3::NEG_Z);
    let rechts = langs.cross(Vec3::Y);
    // de cijfers zijn MEERDERHEIDSGETAL_HOOGTE lang, de gloed eromheen komt erbij
    let h = MEERDERHEIDSGETAL_HOOGTE / cijfers.max(0.1);
    let b = h * verhouding * MEERDERHEIDSGETAL_BREED;
    let hoek = |x: f32, y: f32| (midden + rechts * (x * b / 2.0) + langs * (y * h / 2.0)).to_array();
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![hoek(-1.0, 1.0), hoek(1.0, 1.0), hoek(1.0, -1.0), hoek(-1.0, -1.0)])
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; 4])
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]])
        .with_inserted_indices(Indices::U32(vec![0, 2, 1, 0, 3, 2]))
}

/// Het getal 76 op de vloer bij de lijn bij 76.
#[derive(Component)]
struct Meerderheidsgetal;

fn zet_meerderheidslijn(
    profiel: Res<Profiel>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materialen: ResMut<Assets<StandardMaterial>>,
    mut beelden: ResMut<Assets<Image>>,
) {
    let lijn = meerderheidslijn_punten(&profiel.0);
    if lijn.len() < 2 {
        return;
    }
    commands.spawn(Meerderheidslijn { zicht: 0.0, stil: 0.0, camera: None });
    let Some(midden) = profiel.0.meerderheidsgetal.map(Vec3::from) else { return };
    let (beeld, cijfers) = meerderheidsgetal_beeld(profiel.0.meerderheid);
    let verhouding = beeld.width() as f32 / beeld.height() as f32;
    commands.spawn((
        Meerderheidsgetal,
        Mesh3d(meshes.add(meerderheidsgetal_vlak(&lijn, midden, verhouding, cijfers))),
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
}

/// Of de lijn bij de Meerderheid op de vloer hoort bij deze Graphic in de Ether: alleen bij de
/// Coalitie en de Kabinetsstand.
fn meerderheidslijn_bij(graphic: Option<&gedeeld::Graphic>) -> bool {
    matches!(graphic, Some(gedeeld::Graphic::Coalitie { .. } | gedeeld::Graphic::Kabinetsstand { .. }))
}

/// Het licht van het getal (lineair) bij deze kleur Accent: de tint en kleurigheid van Accent,
/// hoogstens [`MEERDERHEIDSLIJN_L`] licht, keer [`MEERDERHEIDSGETAL_LICHT`].
fn meerderheidslijn_kleur(accent: Kleur) -> LinearRgba {
    let mut c = Oklcha::from(Srgba::rgb_u8(accent.r, accent.g, accent.b));
    c.lightness = c.lightness.min(MEERDERHEIDSLIJN_L);
    let l = LinearRgba::from(c);
    LinearRgba::rgb(l.red.max(0.0), l.green.max(0.0), l.blue.max(0.0)) * MEERDERHEIDSGETAL_LICHT
}

/// Of de camera tussen twee beelden stilstond (of rustig bewoog in de virtuele studio).
fn camera_stil(vorig: &Transform, nu: &Transform, dt: f32, studio_y: f32) -> bool {
    let dt = dt.max(1e-4);
    let schuift = vorig.translation.distance(nu.translation) / dt;
    let draait = vorig.rotation.angle_between(nu.rotation) / dt;
    if nu.translation.y >= studio_y {
        schuift < STUDIO_STIL_M_PER_S && draait < STUDIO_STIL_RAD_PER_S
    } else {
        schuift < STIL_M_PER_S && draait < STIL_RAD_PER_S
    }
}

/// Eén beeld verder voor de lijn bij 76: hoe ver hij zichtbaar is (0 tot 1) en hoe lang de camera
/// al stilstaat, met `stap` het deel dat hij in dit beeld groeit of krimpt. Stilstaan telt pas
/// zodra de Coalitie in de Ether staat: stond de camera daarvoor al stil, dan rijdt hij er nu
/// misschien net mee weg naar zijn Standpunt.
fn stap_meerderheidslijn(zicht: f32, stil: f32, coalitie: bool, camera_stil: bool, dt: f32, stap: f32) -> (f32, f32) {
    let stil = if coalitie && camera_stil { stil + dt } else { 0.0 };
    let zicht = if coalitie && (zicht > 0.0 || stil >= MEERDERHEIDSLIJN_NA_STIL) {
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
fn toon_meerderheidslijn(
    profiel: Res<Profiel>,
    standen: Res<Standen>,
    tijd: Res<Time>,
    camera: Query<&Transform, With<crate::beeld::HoofdCamera>>,
    mut materialen: ResMut<Assets<StandardMaterial>>,
    mut lijn: Query<&mut Meerderheidslijn>,
    mut getal: Query<(&mut Visibility, &MeshMaterial3d<StandardMaterial>), With<Meerderheidsgetal>>,
    mut vloer: ResMut<crate::occlusie::Vloerlicht>,
    mut punten: Local<Vec<Vec3>>,
) {
    let Some(stand) = standen.huidig.as_ref().map(|s| &s.stand) else {
        return;
    };
    let coalitie = meerderheidslijn_bij(stand.ether.as_ref().map(|e| &e.graphic));
    if punten.is_empty() {
        *punten = meerderheidslijn_punten(&profiel.0);
    }
    let dt = tijd.delta_secs();
    let snelheid = f32::from(stand.stijl.snelheid.max(10)) / 100.0;
    let nu = camera.iter().next().copied();
    for mut l in &mut lijn {
        let stil = match (l.camera, nu) {
            (Some(vorig), Some(nu)) => camera_stil(&vorig, &nu, dt, profiel.0.schil.studio_stil_y.unwrap_or(profiel.0.schil.plafond_y)),
            _ => true,
        };
        l.camera = nu;
        let oude_zicht = l.zicht;
        (l.zicht, l.stil) = stap_meerderheidslijn(l.zicht, l.stil, coalitie, stil, dt, dt * snelheid / MEERDERHEIDSLIJN_GROEIT);
        if !coalitie && l.zicht == 0.0 && oude_zicht == 0.0 {
            continue;
        }
        let deel = crate::animatie::zacht_uit(l.zicht);
        let accent = stand.stijl.kleur(gedeeld::sjabloon::Stijlkleur::Accent);
        // de lijn en zijn gloed als licht op de vloer, dat van voor naar achter groeit
        let strook = (l.zicht > 0.0).then(|| crate::occlusie::Lichtstrook {
            van: punten[0],
            naar: langs_de_lijn(&punten, deel),
            breedte: MEERDERHEIDSLIJN_GLOED_BREEDTE,
            licht: licht_met(accent, MEERDERHEIDSLIJN_TINT) * (MEERDERHEIDSLIJN_GLOED * crate::animatie::zacht_uit((l.zicht * 2.0).min(1.0))),
            kern: MEERDERHEIDSLIJN_BREEDTE,
            kern_licht: MEERDERHEIDSLIJN_KERN,
        });
        if vloer.strook != strook {
            vloer.strook = strook;
        }
        // het getal komt op zodra de lijn het voeteind uit is, en gaat met hem weg
        let kleur = Color::from(meerderheidslijn_kleur(accent).with_alpha(1.0));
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
    profiel: Res<Profiel>,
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
    let gewenst = graphic.and_then(|g| g.uitgelichte_stoel()).and_then(|s| profiel.0.index(s));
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
            let (leer, straling) =
                uitgelicht(LinearRgba::from(basis.base_color), basis.emissive, partij, kracht, nabij, sterkte);
            let leer_c: Color = leer.into();
            if materialen.get(&h).is_some_and(|m| m.base_color != leer_c || m.emissive != straling)
                && let Some(mut m) = materialen.get_mut(&h)
            {
                // de kleur van het leer, ook als die midden in een golf verandert
                m.base_color = leer_c;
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

#[cfg(test)]
const PERENHOUT: Srgba = Srgba::rgb(0xD4 as f32 / 255.0, 0x8E as f32 / 255.0, 0x3E as f32 / 255.0);

/// De helderheid van een lineaire kleur, zoals het oog hem ziet (Rec. 709).
fn helderheid(k: LinearRgba) -> f32 {
    0.2126 * k.red + 0.7152 * k.green + 0.0722 * k.blue
}

fn getinte_kleur(oud: LinearRgba, tint: &gedeeld::zaalprofiel::Tint) -> LinearRgba {
    let Kleur { r, g, b } = tint.kleur;
    let basis = LinearRgba::from(Srgba::rgb_u8(r, g, b));
    let f = tint.factor.unwrap_or_else(|| helderheid(oud) / helderheid(basis).max(1e-6));
    (basis * f).with_alpha(oud.alpha)
}

fn emissiekleur(profiel: &Zaalprofiel, naam: &str) -> Option<LinearRgba> {
    let &[r, g, b] = profiel.materialen.emissie.get(naam)?;
    Some(LinearRgba::rgb(r, g, b))
}

/// Stelt de materialen bij voordat de stoelkleuring en de dimmer hun basismateriaal lezen.
fn stel_stof_en_hout_bij(
    profiel: Res<Profiel>,
    nieuw: Query<(&GltfMaterialName, &MeshMaterial3d<StandardMaterial>), Added<GltfMaterialName>>,
    mut materialen: ResMut<Assets<StandardMaterial>>,
    mut gedaan: Local<std::collections::HashSet<AssetId<StandardMaterial>>>,
) {
    for (naam, materiaal) in &nieuw {
        let naam = naam.0.as_str();
        let mat = &profiel.0.materialen;
        let tint = mat.tinten.get(naam);
        let leer = mat.is_bekleding(naam);
        let factor = mat.emissiefactor.get(naam);
        if !(tint.is_some() || leer || factor.is_some()) || !gedaan.insert(materiaal.0.id()) {
            continue;
        }
        let Some(mut m) = materialen.get_mut(&materiaal.0) else {
            // een glTF-scène komt pas in de wereld als zijn materialen geladen zijn
            warn!("materiaal {naam} nog niet geladen: niet bijgesteld");
            continue;
        };
        if let Some(factor) = factor {
            m.emissive *= *factor;
        }
        if leer {
            let Kleur { r, g, b } = profiel.0.materialen.basiskleur;
            m.base_color = Srgba::rgb_u8(r, g, b).into();
            m.metallic_roughness_texture = None;
            m.perceptual_roughness = profiel.0.materialen.ruwheid;
            m.metallic = 0.0;
            m.reflectance = profiel.0.materialen.glans;
        } else if let Some(tint) = tint {
            m.base_color = getinte_kleur(LinearRgba::from(m.base_color), tint).into();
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

/// De straling van materialen die in het model een lichtbron voorstellen.
fn stel_emissie_bij(
    profiel: Res<Profiel>,
    nieuw: Query<(&GltfMaterialName, &MeshMaterial3d<StandardMaterial>), Added<GltfMaterialName>>,
    mut materialen: ResMut<Assets<StandardMaterial>>,
) {
    for (naam, materiaal) in &nieuw {
        if let Some(kleur) = emissiekleur(&profiel.0, &naam.0)
            && let Some(mut m) = materialen.get_mut(&materiaal.0)
        {
            m.emissive = kleur;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gedeeld::{GenummerdeStand, Stand};

    #[test]
    fn de_meerderheidslijn_wacht_tot_de_camera_na_de_rit_stilstaat() {
        let dt = 0.02;
        let stap = dt / MEERDERHEIDSLIJN_GROEIT;
        // de camera stond al lang stil voor de Coalitie kwam
        let (mut zicht, mut stil) = (0.0, 0.0);
        for _ in 0..100 {
            (zicht, stil) = stap_meerderheidslijn(zicht, stil, false, true, dt, stap);
        }
        // de Coalitie komt; na 0,1 s rijdt de camera 2 s naar A: geen lijn tijdens de rit
        for i in 0..110 {
            (zicht, stil) = stap_meerderheidslijn(zicht, stil, true, i < 5, dt, stap);
            assert_eq!(zicht, 0.0, "beeld {i}");
        }
        // stil bij A: na een kwart seconde groeit hij, en is na zijn groeitijd helemaal
        let wacht = (MEERDERHEIDSLIJN_NA_STIL / dt).ceil() as usize;
        for _ in 0..wacht {
            (zicht, stil) = stap_meerderheidslijn(zicht, stil, true, true, dt, stap);
        }
        assert!(zicht > 0.0);
        for _ in 0..((MEERDERHEIDSLIJN_GROEIT / dt).ceil() as usize) {
            (zicht, stil) = stap_meerderheidslijn(zicht, stil, true, true, dt, stap);
        }
        assert_eq!(zicht, 1.0);
        // rijdt de camera weer (naar een ander Standpunt), dan blijft hij staan
        (zicht, stil) = stap_meerderheidslijn(zicht, stil, true, false, dt, stap);
        assert_eq!(zicht, 1.0);
        // weg met de Coalitie: hij krimpt
        (zicht, _) = stap_meerderheidslijn(zicht, stil, false, false, dt, stap);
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
        zaal_zonder_gpu_met(Profiel::default())
    }

    fn zaal_zonder_gpu_met(profiel: Profiel) -> (App, Handle<StandardMaterial>) {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                std::time::Duration::from_millis(BEELD_MS),
            ))
            .init_asset::<StandardMaterial>()
            .init_resource::<Standen>()
            .insert_resource(profiel.clone())
            .add_plugins(ZaalPlugin { map: None });
        let blauw = app
            .world_mut()
            .resource_mut::<Assets<StandardMaterial>>()
            .add(StandardMaterial::from_color(Color::srgb(0.1, 0.2, 0.6)));
        for plek in &profiel.0.stoelen {
            let s = plek.stoel;
            let naam = format!("Stoel_{}_{}_{}", s.vak, s.rij, s.nummer);
            let stoel = app.world_mut().spawn(Name::new(naam)).id();
            app.world_mut().spawn((
                ChildOf(stoel),
                GltfMaterialName(profiel.0.materialen.bekleding[0].clone()),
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
        // Vullen: elke Partij vult haar blok van links naar rechts
        let opbouw =
            Kleurovergang { opbouw: gedeeld::sjabloon::Opbouwwijze::Vullen, ..Kleurovergang::standaard(Overgangsvorm::Opbouw) };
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
        let wachtkleur = Srgba::from(leeg_leer(&gedeeld::zaalprofiel::STANDAARD));
        let bijna = |l: &Srgba| (l.red - wachtkleur.red).abs().max((l.green - wachtkleur.green).abs()) < 0.01;
        assert!(leerkleuren(&mut app).iter().all(bijna), "alle 150 (bijna) in de wachtkleur");

        // de grootste Partij (nu rood, 110) eerst, van links naar rechts; groen wacht donker
        wacht(&mut app, 0.5);
        assert_eq!(stap(&app), Some(rood));
        let wachten = leerkleuren(&mut app).iter().filter(|l| ongeveer(**l, wachtkleur)).count();
        assert!(wachten > 40 && wachten < 150, "rood vult zijn blok, de rest wacht: {wachten}");
        // na haar beurt (7,5 s voor 110 Stoelen) houdt rood zijn eigen kleur, ook als groen aan de beurt is
        wacht(&mut app, 8.26);
        assert_eq!(stap(&app), Some(groen));
        assert_eq!(tel(&mut app, rood), 110, "rood blijft in zijn kleur");
        // aan het eind staat alles in zijn eigen kleur
        wacht(&mut app, 3.5);
        assert_eq!(tel(&mut app, rood), 110);
        assert_eq!(tel(&mut app, groen), 40);
        assert!(!app.world().resource::<Opbouwstand>().bezig, "na de laatste Partij en haar gloed klaar");

        // overslaan: dezelfde kleuren met Vervagen; de Partijen die nog wachtten, kleuren meteen mee
        app.world_mut().resource_mut::<Standen>().huidig = Some(GenummerdeStand { volgnummer: 3, stand });
        app.update();
        wacht(&mut app, 1.0);
        assert_eq!(stap(&app), Some(groen), "groen (110) is nu het grootst");
        let mut over = app.world().resource::<Standen>().huidig.clone().unwrap();
        over.volgnummer = 4;
        over.stand.kleurovergang =
            Kleurovergang { duur_ms: gedeeld::OPBOUW_OVERSLAAN_MS, ..Kleurovergang::standaard(Overgangsvorm::Vervagen) };
        app.world_mut().resource_mut::<Standen>().huidig = Some(over);
        app.update();
        assert!(!app.world().resource::<Opbouwstand>().bezig);
        wacht(&mut app, 0.55);
        assert_eq!((tel(&mut app, groen), tel(&mut app, rood)), (110, 40));
    }

    #[test]
    fn de_renderer_kleurt_en_dimt_een_zaal_van_75_stoelen() {
        let profiel = Profiel(std::sync::Arc::new(Zaalprofiel::uit_json(
            include_str!("../../../zaal/tests/afwijkend.json"),
        ).unwrap()));
        let (mut app, _) = zaal_zonder_gpu_met(profiel);
        let vloer = app.world_mut().resource_mut::<Assets<StandardMaterial>>()
            .add(StandardMaterial::from_color(Color::WHITE));
        app.world_mut().spawn((GltfMaterialName("vloer".into()), MeshMaterial3d(vloer.clone()), Mesh3d::default()));
        let basis = Srgba::rgb_u8(0x8c, 0x9b, 0x82);
        let rood: Kleur = "#d4202c".parse().unwrap();
        zet_stand(&mut app, 1, vec![rood; 75]);
        app.world_mut().resource_mut::<Standen>().huidig.as_mut().unwrap().stand.stijl.kleurkracht = 100;
        app.update();
        assert_eq!(leerkleuren(&mut app), vec![Srgba::from(leer_bij(rood, 0.0)); 75]);
        let licht = |app: &App| LinearRgba::from(app.world().resource::<Assets<StandardMaterial>>().get(&vloer).unwrap().base_color).red;
        assert!((licht(&app) - 0.1).abs() < 1e-5);
        zet_stand(&mut app, 2, vec![]);
        wacht(&mut app, 1.2);
        assert_eq!(leerkleuren(&mut app), vec![basis; 75]);
        assert!((licht(&app) - 1.0).abs() < 1e-5);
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
        let doel = origineel * gedeeld::zaalprofiel::STANDAARD.kleurkracht_dimfactor.sqrt();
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
        let meer_grijs = gedeeld::zaalprofiel::STANDAARD.materialen.desaturatie["perenhout_blad"];        let (mut app, _) = zaal_zonder_gpu();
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
        assert!((rest - (1.0 - meer_grijs)).abs() < 1e-3, "nog {rest} van zijn kleur");
        assert!(gekleurd.red > gekleurd.green && gekleurd.green > gekleurd.blue, "nog een zweem warm: {gekleurd:?}");

        // een oranje textuur, zoals het leer van de balies: factor keer textuur verliest evenveel kleur
        let oranje = LinearRgba::rgb(0.8, 0.41, 0.12);
        let k = minder_kleurig(LinearRgba::WHITE, oranje, meer_grijs);
        let samen = LinearRgba::rgb(k.red * oranje.red, k.green * oranje.green, k.blue * oranje.blue);
        let rest = kleurig(samen) / kleurig(oranje);
        assert!((rest - (1.0 - meer_grijs)).abs() < 1e-3, "de balies houden {rest} van hun kleur");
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
        app.insert_resource(Stoellicht::uit_json(json, kaart.clone(), &gedeeld::zaalprofiel::STANDAARD).unwrap());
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
        assert!(Stoellicht::uit_json(json, Handle::default(), &gedeeld::zaalprofiel::STANDAARD).is_err());
        let json = r#"{"px": 3072, "stoelen": {"Voorzittersstoel": [0.0, 0.0, 0.1, 0.1]}}"#;
        assert!(Stoellicht::uit_json(json, Handle::default(), &gedeeld::zaalprofiel::STANDAARD).is_err());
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
                ..gedeeld::cijfers::Partij::default()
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
        let voeten = stoelvoeten(&gedeeld::zaalprofiel::STANDAARD, &vier);
        assert_eq!(voeten.len(), 4);
        for (v, &i) in voeten.iter().zip(&vier) {
            let stoel = Vec3::from(gedeeld::zaalkaart::STOELPLEKKEN[i]);
            let opzij = v.with_y(0.0).distance(stoel.with_y(0.0));
            assert!((opzij - 0.3).abs() < 1e-3, "net voor de Stoel: {opzij}");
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
        zet_stand(&mut app, 1, vec![groen; gedeeld::zaalprofiel::STANDAARD.stoelaantal]);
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
        let stand = Stand { stoelkleuren: vec![GRIJS; gedeeld::zaalprofiel::STANDAARD.stoelaantal], kleurovergang: opbouw, ..default() };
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
        assert_eq!(blok.voeten, stoelvoeten(&gedeeld::zaalprofiel::STANDAARD, &rood_blok), "rond de voeten van het rode blok");
        assert!(blok.licht.red > blok.licht.blue, "met wat van de partijkleur");
        // rood 6,9 s en blauw 3,9 s: daarna is de Opbouw voorbij
        wacht(&mut app, 12.0);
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
    fn de_meerderheidslijn_staat_alleen_bij_de_coalitie_in_de_tint_van_accent() {
        let partijen = vec!["d66".to_string(), "cda".to_string()];
        let coalitie = gedeeld::Graphic::Coalitie { zonder_tk_context: false, set: "tk2025".into(), partijen: partijen.clone(), cijfers: None };
        let balk = gedeeld::Graphic::Coalitiebalk { zonder_tk_context: false, set: "tk2025".into(), partijen, cijfers: None };
        assert!(meerderheidslijn_bij(Some(&coalitie)));
        assert!(!meerderheidslijn_bij(Some(&balk)), "de Coalitiebalk heeft 76 al in de balk");
        let kabinet = gedeeld::Graphic::Kabinetsstand { set: "ek".into(), cijfers: None };
        assert!(meerderheidslijn_bij(Some(&kabinet)), "de Kabinetsstand toont de lijn bij 38");
        assert!(!meerderheidslijn_bij(None));
        // VOORBEELDGEGEVENS: een rode Accent; het getal houdt tint en kleurigheid, geen pastel
        let accent = Kleur { r: 0xe8, g: 0x2e, b: 0x5c };
        let getal = Oklcha::from(meerderheidslijn_kleur(accent) * (1.0 / MEERDERHEIDSGETAL_LICHT));
        let eigen = Oklcha::from(Srgba::rgb_u8(accent.r, accent.g, accent.b));
        assert!(getal.lightness <= MEERDERHEIDSLIJN_L + 0.01, "{getal:?}");
        assert!((getal.hue - eigen.hue).abs() < 3.0 && (getal.chroma - eigen.chroma).abs() < 0.02, "Accent, niet pastel: {getal:?} {eigen:?}");
        // een lichte Accent wordt niet lichter dan het licht mag zijn
        let licht = Oklcha::from(meerderheidslijn_kleur(Kleur { r: 0xff, g: 0xc0, b: 0xd0 }) * (1.0 / MEERDERHEIDSGETAL_LICHT));
        assert!(licht.lightness <= MEERDERHEIDSLIJN_L + 0.01, "{licht:?}");
    }

    #[test]
    fn leeg_is_donker_blauwgrijs_niet_zwart_en_een_heel_donkere_partij_is_aan_de_beurt_iets_lichter() {
        let leeg = Srgba::from(leeg_leer(&gedeeld::zaalprofiel::STANDAARD) * (1.0 / kalibratie().albedo));
        assert!(leeg.blue > leeg.red + 0.03, "blauwgrijs: {leeg:?}");
        let licht = helderheid(LinearRgba::from(leeg));
        assert!(licht > 0.025, "geen zwart gat: {licht}");
        // een heel donkere Partij is aan de beurt lichter dan haar gewone kleur, en houdt haar tint;
        // JA21 is al licht genoeg
        let donker: Kleur = "#14205a".parse().unwrap();
        assert!(helderheid(actief_leer(donker, 0.0)) > 1.1 * helderheid(leer_in_de_zaal(donker)), "lichter dan gewoon");
        let ja21: Kleur = "#3a4fb8".parse().unwrap();
        let (actief, gewoon) = (actief_leer(ja21, 0.0), leer_in_de_zaal(ja21));
        assert!(helderheid(actief) >= helderheid(gewoon) - 1e-4, "nooit donkerder");
        assert!(helderheid(actief) > 2.0 * helderheid(leeg_leer(&gedeeld::zaalprofiel::STANDAARD)), "veel lichter dan leeg");
        assert!((Oklcha::from(actief).hue - Oklcha::from(gewoon).hue).abs() < 3.0, "zelfde tint");
        // een lichte Partij (VVD-oranje) verandert niet
        let vvd: Kleur = "#ff7a1a".parse().unwrap();
        assert!((helderheid(actief_leer(vvd, 0.0)) - helderheid(leer_in_de_zaal(vvd))).abs() < 1e-3);
    }

    #[test]
    fn het_sleutellicht_hangt_opzij_onder_het_plafond_en_het_wapen_wordt_reliëf() {
        // de camera van Aanschuiven bij een blok links, 5 m van de Stoelen
        let camera = Transform::from_xyz(-2.0, 3.0, 1.0).looking_at(Vec3::new(-5.0, 1.0, -3.0), Vec3::Y);
        let (plek, doel) = sleutelplek(&gedeeld::zaalprofiel::STANDAARD, &camera, 5.0);
        assert!(plek.y <= 4.7 && plek.y > doel.y + 1.5, "van boven, onder het plafond: {plek}");
        let naar_lamp = (plek - doel).with_y(0.0).normalize();
        let naar_camera = (camera.translation - doel).with_y(0.0).normalize();
        let hoek = naar_lamp.angle_between(naar_camera).to_degrees();
        assert!(hoek > 45.0, "van opzij, niet van voren: {hoek}");
        let wit = Color::srgb(0.8, 0.8, 0.78);
        assert_eq!(wapen_bij(wit, 0.0, WAPEN_STRAALT), (wit, WAPEN_STRAALT), "in een wijd shot wit");
        let (k, straalt) = wapen_bij(wit, 1.0, WAPEN_STRAALT);
        let k = LinearRgba::from(k);
        assert!(k.red < 0.01 && k.alpha < 0.5, "van dichtbij een donkere laag over het leer: {k:?}");
        assert_eq!(straalt.red + straalt.green + straalt.blue, 0.0, "zonder eigen licht");
    }

    #[test]
    fn het_sleutellicht_hangt_in_de_nis_en_onder_de_tribune_onder_het_lage_plafond() {
        // de camera op de vlag naast de Voorzitter: de spot zou in de nis boven 4,14 m hangen
        let camera = Transform::from_xyz(5.0, 2.2, 2.5).looking_at(Vec3::new(7.1, 2.2, 6.2), Vec3::Y);
        let (plek, _) = sleutelplek(&gedeeld::zaalprofiel::STANDAARD, &camera, 4.0);
        assert!(plek.z <= 6.3, "binnen de voorwand: {plek}");
        if plek.z > 4.6 {
            assert!(plek.y < 4.14, "onder het plafond van de nis: {plek}");
        }
        // een camera op de achterste rij links: de spot onder de tribune en binnen de wand
        let camera = Transform::from_xyz(-6.0, 3.0, -6.0).looking_at(Vec3::new(-9.0, 1.5, -10.0), Vec3::Y);
        let (plek, _) = sleutelplek(&gedeeld::zaalprofiel::STANDAARD, &camera, 5.0);
        assert!(plek.xz().length() <= 14.3 + 1e-3, "binnen de wand: {plek}");
        if plek.xz().length() > 12.9 {
            assert!(plek.y < 2.71, "onder de tribune: {plek}");
        }
    }

    #[test]
    fn gebakken_lampen_worden_ruimtelijk_gebundeld_met_behoud_van_lumen_en_live_licht() {
        let spot = |x: f32, y: f32, z: f32, lumen: f32| Lamp {
            soort: "SPOT".into(),
            positie: [x, y, z],
            richting: [0.0, -1.0, 0.0],
            lumen,
            kleur: [1.0, 0.86, 0.68],
            kegel: 1.15,
            zacht: 0.5,
            live: false,
        };
        let lampen = vec![
            // Drie gelijke plafondspots dicht bij elkaar: gaan samen in één lamp met de totale lumen.
            spot(0.0, 5.1, 0.0, 260.0),
            spot(1.1, 5.1, 0.0, 260.0),
            spot(0.5, 5.1, 1.0, 260.0),
            // Een verre spot van hetzelfde type blijft apart.
            spot(9.0, 5.1, 0.0, 260.0),
            // Een andere plafondlaag (> 0,6 m hoger) blijft apart, ook al ligt hij recht erboven.
            spot(0.5, 6.2, 0.5, 90.0),
            // Een zwakke puntlamp krijgt een krap bereik in plaats van 12 m.
            Lamp {
                soort: "POINT".into(),
                positie: [0.0, 2.0, 0.0],
                richting: [0.0, -1.0, 0.0],
                lumen: 22.0,
                kleur: [1.0, 0.96, 0.9],
                kegel: std::f32::consts::PI,
                zacht: 0.0,
                live: false,
            },
            // Een groot vlak licht houdt het volledige maximale bereik.
            Lamp {
                soort: "AREA".into(),
                positie: [0.0, 4.1, 5.0],
                richting: [0.0, -1.0, 0.0],
                lumen: 2400.0,
                kleur: [1.0, 0.95, 0.88],
                kegel: 1.2,
                zacht: 0.0,
                live: false,
            },
            // Een live lamp hoort niet in de gebakken bundel.
            Lamp { live: true, ..spot(0.0, 5.1, 0.0, 500.0) },
        ];

        let uit = bundel_gebakken_lampen(&lampen, 12.0);
        assert_eq!(uit.len(), 5, "3 nabije spots samen, 4 overige los, live uitgesloten");

        let bundel = uit.iter().find(|l| (l.lumen - 780.0).abs() < 1e-3).expect("gebundelde spots");
        assert!(!bundel.punt);
        assert_eq!(bundel.straal, 0.0, "gebundelde spots behouden puntstraal zoals origineel");
        assert!(bundel.bereik < 11.0 && bundel.bereik > 8.5, "bereik volgt enkele lamp + spreiding: {}", bundel.bereik);

        let zwak = uit.iter().find(|l| l.punt).expect("zwakke puntlamp");
        assert!(zwak.bereik < 3.0, "zwakke 22 lm lamp krijgt krap bereik: {}", zwak.bereik);

        let groot = uit.iter().find(|l| l.vlak).expect("groot vlak licht");
        assert_eq!(groot.bereik, 12.0);
        assert_eq!(groot.straal, VLAK_LICHT_STRAAL);
    }
}


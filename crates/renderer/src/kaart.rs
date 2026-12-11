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
use gedeeld::kaartbeeld::{self, Kaartkleuren, Legenda, Legendavak};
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
pub use crate::kaartvlak::{Grensstijl, Kaartontwerp};
use crate::kaartvlak::{Kaartvlak, KaartvlakPlugin, Vlakgegevens};
use crate::volging::Standen;

/// De lagen van de Kaartsets: een voor de Ether en een voor het Voorbeeld.
const LAAG_ETHER: usize = 10;
const LAAG_KLAAR: usize = 11;
const LAAG_VIDEOWAND: usize = 12;
/// Dimmen zoals variant B ([`Kaartontwerp::dim_oud`]): de andere Provincies 80% naar de zee en
/// grijs.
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
/// De grenzen tussen Provincies bij [`Grensstijl::Binnen`]: wat zachter dan de omlijning van de
/// opgetilde Provincie.
const BINNENGRENS_DEKKING: f32 = 0.7;
/// Hoe vlot de lift naar zijn doel gaat (per seconde bij snelheid 100, zoals het prototype); de
/// snelheid van de Stijl maakt hem sneller of trager (`docs/vormgeving.md`). De kleuren gaan over
/// in [`Kaartontwerp::overgang_s`].
const LIFT_TEMPO: f32 = 3.5;
/// De letters van het voorbehoud onder de waarde van een label ("exitpoll").
const LABEL_VOORBEHOUD: f32 = 19.0;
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
        if !app.is_plugin_added::<KaartvlakPlugin>() {
            app.add_plugins(KaartvlakPlugin);
        }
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
    /// De grenzen tussen twee Provincies, elk stuk één keer, zonder kust en zonder eilanden.
    pub binnengrenzen: Vec<Vec<Vec3>>,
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
        let binnengrenzen = binnengrenzen(&b.provincies);
        Ok(Kaartgeometrie { gemeenten, grenzen, binnengrenzen })
    }
}

/// De randstukken die twee Provincies delen, aan elkaar geregen tot lijnen tussen de punten
/// waar drie gebieden (of de kust) samenkomen. De ringen van het kaartbestand delen hun punten
/// exact, dus elk gedeeld stuk komt in twee ringen voor.
fn binnengrenzen(provincies: &[Gebied]) -> Vec<Vec<Vec3>> {
    use std::collections::{HashMap, HashSet};
    type Punt = (i64, i64);
    let punt = |rd: [f64; 2]| -> Punt { ((rd[0] * 1000.0).round() as i64, (rd[1] * 1000.0).round() as i64) };
    let mut stukken: HashMap<(Punt, Punt), HashSet<usize>> = HashMap::new();
    for (i, p) in provincies.iter().enumerate() {
        for ring in p.polygonen.iter().flat_map(|v| &v.ringen) {
            for k in 0..ring.len() {
                let (a, b) = (punt(ring[k]), punt(ring[(k + 1) % ring.len()]));
                if a != b {
                    stukken.entry((a.min(b), a.max(b))).or_default().insert(i);
                }
            }
        }
    }
    let gedeeld: Vec<(Punt, Punt)> = stukken.into_iter().filter(|(_, p)| p.len() > 1).map(|(s, _)| s).collect();
    let mut buren: HashMap<Punt, Vec<Punt>> = HashMap::new();
    for &(a, b) in &gedeeld {
        buren.entry(a).or_default().push(b);
        buren.entry(b).or_default().push(a);
    }
    let mut gelopen: HashSet<(Punt, Punt)> = HashSet::new();
    let mut lijnen = Vec::new();
    let loop_vanaf = |begin: Punt, eerste: Punt, gelopen: &mut HashSet<(Punt, Punt)>| -> Vec<Punt> {
        let mut lijn = vec![begin];
        let (mut vorige, mut nu) = (begin, eerste);
        loop {
            gelopen.insert((vorige.min(nu), vorige.max(nu)));
            lijn.push(nu);
            let b = &buren[&nu];
            if b.len() != 2 || nu == begin {
                break;
            }
            let volgende = if b[0] == vorige { b[1] } else { b[0] };
            if gelopen.contains(&(nu.min(volgende), nu.max(volgende))) {
                break;
            }
            (vorige, nu) = (nu, volgende);
        }
        lijn
    };
    let mut knopen: Vec<&Punt> = buren.iter().filter(|(_, b)| b.len() != 2).map(|(p, _)| p).collect();
    knopen.sort();
    for &k in knopen {
        let mut volgende = buren[&k].clone();
        volgende.sort();
        for n in volgende {
            if !gelopen.contains(&(k.min(n), k.max(n))) {
                lijnen.push(loop_vanaf(k, n, &mut gelopen));
            }
        }
    }
    // wat overblijft zijn gesloten lussen (een Provincie die helemaal binnen een andere ligt)
    let mut rest: Vec<(Punt, Punt)> = gedeeld.into_iter().filter(|s| !gelopen.contains(s)).collect();
    rest.sort();
    for (a, b) in rest {
        if !gelopen.contains(&(a, b)) {
            lijnen.push(loop_vanaf(a, b, &mut gelopen));
        }
    }
    lijnen
        .into_iter()
        .map(|l| {
            l.into_iter()
                .map(|(x, y)| {
                    let [x, z] = kaart::naar_kaart([x as f64 / 1000.0, y as f64 / 1000.0]);
                    Vec3::new(x, 0.0, z)
                })
                .collect()
        })
        .collect()
}

/// Een lijn vereenvoudigd (Douglas-Peucker) tot hooguit `afwijking` km van het origineel, met
/// begin en eind op hun plek: zo sluiten de lijnen in een knooppunt aan.
pub fn vereenvoudig(lijn: &[Vec3], afwijking: f32) -> Vec<Vec3> {
    if afwijking <= 0.0 || lijn.len() < 3 {
        return lijn.to_vec();
    }
    let mut houd = vec![false; lijn.len()];
    let (eerste, laatste) = (0, lijn.len() - 1);
    houd[eerste] = true;
    houd[laatste] = true;
    let mut stapel = vec![(eerste, laatste)];
    while let Some((a, b)) = stapel.pop() {
        let (p, q) = (lijn[a].xz(), lijn[b].xz());
        let d = q - p;
        let lengte = d.length();
        let (mut verst, mut i_verst) = (0.0f32, None);
        for i in a + 1..b {
            let r = lijn[i].xz() - p;
            let afstand = if lengte < 1e-6 { r.length() } else { (d.x * r.y - d.y * r.x).abs() / lengte };
            if afstand > verst {
                (verst, i_verst) = (afstand, Some(i));
            }
        }
        if let Some(i) = i_verst
            && verst > afwijking
        {
            houd[i] = true;
            stapel.push((a, i));
            stapel.push((i, b));
        }
    }
    lijn.iter().zip(houd).filter(|(_, h)| *h).map(|(p, _)| *p).collect()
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

/// De kleur van een bovenvlak en hoeveel sluier erover ligt (in `w`): de kleur uit het
/// Kaartbeeld, met een sluier als de cijfers nog niet [`kaartbeeld::zeker`] zijn, of neutraal en
/// een kwart naar de zee zonder cijfers. Gedimd: donkerder en minder kleurig
/// ([`Kaartontwerp::dim_licht`]), of zoals variant B grijs en 80% naar de zee.
pub fn eindkleur(kleur: Option<Kleur>, zeker: bool, gedimd: bool, stijl: &Kaartstijl, ontwerp: &Kaartontwerp) -> Vec4 {
    let zee = lineair(stijl.zee);
    let mate = if kleur.is_some() && !zeker { ontwerp.sluier } else { 0.0 };
    let mut c = match kleur {
        Some(k) => crate::kaartvlak::sluier(lineair(k), mate),
        None => meng(lineair(stijl.neutraal), zee, ZONDER_CIJFERS),
    };
    if gedimd {
        c = if ontwerp.dim_oud {
            let grijs = (c.red + c.green + c.blue) / 3.0;
            meng(meng(c, LinearRgba::rgb(grijs, grijs, grijs), GRIJS), zee, DIMMEN)
        } else {
            crate::kaartvlak::dim(c, zee, ontwerp.dim_licht, ontwerp.dim_kleur)
        };
    }
    Vec4::new(c.red, c.green, c.blue, mate)
}

/// De doelkleur van elke gemeente (met de sluier in `w`): de kleur van haar Provincie, of bij de
/// opgetilde Provincie haar eigen gemeentekleur als die Provincie gemeentecijfers heeft.
pub fn doelkleuren(
    gemeenten: &[(String, Onderdeel)],
    kleuren: &Kaartkleuren,
    focus: Option<Onderdeel>,
    stijl: &Kaartstijl,
    ontwerp: &Kaartontwerp,
) -> Vec<Vec4> {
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
            let zeker = !kleuren.sluier || kleuren.soorten.get(p).is_none_or(|s| kaartbeeld::zeker(*s));
            eindkleur(kleur, zeker, gedimd, stijl, ontwerp)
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
    binnengrenzen: Vec<Vec<Vec3>>,
    /// Per Provincie het midden van het front van een overgang (haar labelpunt) en hoe ver het
    /// moet lopen om haar hele omtrek te halen: `[x, z, straal]`.
    fronten: Vec<(Onderdeel, Vec3)>,
}

/// De kleurovergang van één vlak: van een kleur naar een andere (sluier in `w`), vanaf `begin`
/// (seconden) in `duur`, als front vanuit `front` (`[x, z, straal]`; straal 0: overal tegelijk).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Overgang {
    van: Vec4,
    naar: Vec4,
    begin: f32,
    duur: f32,
    front: Vec3,
    /// Of het vlak de eindkleur al heeft gekregen.
    klaar: bool,
}

impl Overgang {
    fn stil(kleur: Vec4) -> Self {
        Overgang { van: kleur, naar: kleur, begin: 0.0, duur: 0.0, front: Vec3::ZERO, klaar: false }
    }

    fn voortgang(&self, nu: f32) -> f32 {
        if self.duur <= 0.0 {
            return 1.0;
        }
        crate::kleurgolf::zacht(((nu - self.begin) / self.duur).clamp(0.0, 1.0))
    }

    /// De kleur zoals hij nu ongeveer in beeld staat (zonder front): het begin van een nieuwe
    /// overgang.
    fn nu(&self, nu: f32) -> Vec4 {
        self.van.lerp(self.naar, self.voortgang(nu))
    }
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
    boven: Vec<Handle<Kaartvlak>>,
    wand: Vec<Handle<Kaartvlak>>,
    grens_vol: Vec<Handle<GizmoAsset>>,
    grens_gedimd: Vec<Handle<GizmoAsset>>,
    /// De grenzen tussen Provincies bij [`Grensstijl::Binnen`]: één lijnstuk op de grond, vol en
    /// gedimd, en een leeg lijnstuk voor wat niet getekend wordt.
    binnen: Entity,
    binnen_vol: Handle<GizmoAsset>,
    binnen_gedimd: Handle<GizmoAsset>,
    leeg: Handle<GizmoAsset>,
    /// Hoeveel pixels een pixel van 1080p is.
    schaal: f32,
    overgangen: Vec<Overgang>,
    doel: Vec<Vec4>,
    lift: Vec<f32>,
    focus: Option<Onderdeel>,
    grens: Option<(Kleur, Grensstijl)>,
    /// Het ontwerp waarmee de kleuren zijn uitgerekend.
    ontwerp: Option<Kaartontwerp>,
    /// De soort cijfers per Provincie, voor het voorbehoud in de labels en de legenda, en of het
    /// Kaartbeeld een sluier geeft ([`Kaartkleuren::sluier`]).
    soorten: BTreeMap<Onderdeel, gedeeld::cijfers::Soort>,
    sluier: bool,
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
    /// Vanaf wanneer (seconden) het label van een Provincie haar nieuwe waarde toont: als haar
    /// front halverwege is, zodat label en kleur samen veranderen.
    label_vanaf: BTreeMap<Onderdeel, f32>,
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
    /// "exitpoll" of "tussenstand" onder de waarde, zolang de cijfers niet zeker zijn.
    voorbehoud: Entity,
    voorbehoud_tekst: Option<String>,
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

fn vlakmateriaal(materialen: &mut Assets<Kaartvlak>, helderheid: f32) -> Handle<Kaartvlak> {
    materialen.add(Kaartvlak {
        g: Vlakgegevens { van: Vec4::ZERO, naar: Vec4::ZERO, front: Vec4::new(0.0, 0.0, 0.0, 1.0), extra: Vec4::new(helderheid, 0.0, 0.0, 0.0) },
    })
}

/// Lijnstukken als gizmo, vereenvoudigd tot `afwijking` km.
fn lijnbeeld(lijnen: &[Vec<Vec3>], kleur: Kleur, dekking: f32, afwijking: f32) -> GizmoAsset {
    let mut g = GizmoAsset::default();
    let kleur = Color::srgba_u8(kleur.r, kleur.g, kleur.b, (dekking * 255.0) as u8);
    for l in lijnen {
        g.linestrip(vereenvoudig(l, afwijking), kleur);
    }
    g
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
    mut materialen: ResMut<Assets<Kaartvlak>>,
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
        let omtrekken = kaart::omtrekken();
        let fronten = kaart::indeling()
            .provincies
            .iter()
            .map(|p| {
                let [x, z] = kaart::naar_kaart(p.labelpunt);
                let straal = omtrekken
                    .van(p.code)
                    .unwrap_or_default()
                    .iter()
                    .map(|q| Vec2::new(q[0] - x, q[1] - z).length())
                    .fold(1.0, f32::max);
                (p.code, Vec3::new(x, z, straal))
            })
            .collect();
        info!("Kaart gebouwd in {} ms", begin.elapsed().as_millis());
        Arc::new(Vormen { gemeenten, boven, wand, grenzen: geo.grenzen, binnengrenzen: geo.binnengrenzen, fronten })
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
        let leeg = gizmos.add(GizmoAsset::default());
        let binnen_vol = gizmos.add(GizmoAsset::default());
        let binnen_gedimd = gizmos.add(GizmoAsset::default());
        let binnen = commands
            .spawn((
                Gizmo {
                    handle: leeg.clone(),
                    line_config: GizmoLineConfig { width: GRENS * schaal, joints: GizmoLineJoint::Round(4), ..default() },
                    depth_bias: -0.002,
                },
                Transform::from_xyz(0.0, GRENS_HOOGTE, 0.0),
                laag.clone(),
            ))
            .id();
        let (legenda_rij, legenda_balk) = maak_legenda(&mut commands, knoop);
        let labels = Onderdeel::PROVINCIES
            .into_iter()
            .map(|p| maak_label(&mut commands, &mut bestanden, knoop, p, &stand.stijl))
            .collect();
        let (mut boven, mut wand) = (Vec::new(), Vec::new());
        for (i, (_, p)) in v.gemeenten.iter().enumerate() {
            let groep = provincies.iter().find(|(q, ..)| q == p).map(|(_, g, _)| *g);
            let b = vlakmateriaal(&mut materialen, 1.0);
            let w = vlakmateriaal(&mut materialen, WAND);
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
            binnen,
            binnen_vol,
            binnen_gedimd,
            leeg,
            schaal,
            overgangen: vec![Overgang::stil(Vec4::ZERO); v.gemeenten.len()],
            doel: vec![Vec4::ZERO; v.gemeenten.len()],
            lift: vec![0.0; 12],
            focus: None,
            grens: None,
            ontwerp: None,
            soorten: BTreeMap::new(),
            sluier: false,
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
            label_vanaf: BTreeMap::new(),
            labels,
        });
    }
}

// ======================= legenda en labels =======================

/// Een kleur uit [`eindkleur`] (lineair, sluier in `w`) als Bevy-kleur.
pub fn kleur_van(v: Vec4) -> Color {
    Color::from(LinearRgba::rgb(v.x, v.y, v.z))
}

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
    let voorbehoud = tekst(
        commands,
        bestanden,
        plaatje,
        &stijl.lettertypes.tekst,
        LABEL_VOORBEHOUD.max(f32::from(stijl.kleinste_letter)),
        srgb(stijl.kleuren.tekst),
    );
    commands.entity(voorbehoud).insert(Node { display: Display::None, ..default() });
    if let Some(k) = kader {
        commands.entity(naam).insert(Text::new(k.naam.clone()));
    }
    Label {
        provincie: p,
        knoop: label,
        plaatje,
        naam,
        waarde,
        voorbehoud,
        voorbehoud_tekst: None,
        punt,
        tekst: None,
        zichtbaar: false,
        plek: None,
        maat: [0.0; 2],
    }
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
    let neutraal = kleur_van(eindkleur(None, true, false, &stijl.kaart, &Kaartontwerp::default()));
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
    mut materialen: ResMut<Assets<Kaartvlak>>,
    mut gizmos: ResMut<Assets<GizmoAsset>>,
    ontwerp: Res<Kaartontwerp>,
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
        let ontwerp_anders = set.ontwerp.as_ref() != Some(&*ontwerp);
        let focus_wissel = focus != set.focus;
        let nu = tijd.elapsed_secs();
        if standen.is_changed() || focus_wissel || snap || ontwerp_anders {
            let kb = kaartbeeld_voor(stand, set.bron);
            let kb = kb.as_ref();
            let kleuren = kb.map(|kb| kb.kleuren(&stand.cijfers, &stand.stijl.kaart)).unwrap_or_default();
            let doel = doelkleuren(&v.gemeenten, &kleuren, focus, stijl, &ontwerp);
            // nieuwe cijfers lopen per Provincie als front over de Kaart, van noord naar zuid kort
            // na elkaar; een andere focus (de camera) gaat overal tegelijk
            let gebeurtenis = !focus_wissel && ontwerp.front;
            let mut veranderd: Vec<(Onderdeel, Vec3)> = v
                .fronten
                .iter()
                .filter(|(p, _)| (0..doel.len()).any(|i| v.gemeenten[i].1 == *p && doel[i] != set.overgangen[i].naar))
                .copied()
                .collect();
            veranderd.sort_by(|a, b| a.1.y.total_cmp(&b.1.y).then(a.1.x.total_cmp(&b.1.x)));
            let duur = ontwerp.overgang_s / tempo;
            for (rang, (p, _)) in veranderd.iter().enumerate() {
                let vanaf = if gebeurtenis && !snap && !ontwerp_anders {
                    nu + rang as f32 * ontwerp.na_elkaar_s / tempo + duur * 0.5
                } else {
                    nu
                };
                set.label_vanaf.insert(*p, vanaf);
            }
            for i in 0..doel.len() {
                let o = set.overgangen[i];
                if doel[i] == o.naar && !snap && !ontwerp_anders {
                    continue;
                }
                let p = v.gemeenten[i].1;
                set.overgangen[i] = if snap || ontwerp_anders {
                    Overgang::stil(doel[i])
                } else {
                    let rang = veranderd.iter().position(|(q, _)| *q == p).unwrap_or(0) as f32;
                    let front = veranderd.iter().find(|(q, _)| *q == p).map_or(Vec3::ZERO, |(_, f)| *f);
                    Overgang {
                        van: o.nu(nu),
                        naar: doel[i],
                        begin: nu + if gebeurtenis { rang * ontwerp.na_elkaar_s / tempo } else { 0.0 },
                        duur,
                        front: if gebeurtenis { front } else { Vec3::ZERO },
                        klaar: false,
                    }
                };
            }
            set.doel = doel;
            set.gewenste_legenda = kb
                .filter(|kb| kb.legenda)
                .and_then(|kb| kb.legenda(&stand.cijfers, focus, &stand.stijl.kaart))
                .map(|l| if kleuren.sluier { met_voorbehoud(l, &kleuren.soorten, focus, stijl, &ontwerp) } else { l });
            set.labels_aan = kb.is_some_and(|kb| kb.labels);
            set.waarden = kleuren.waarden;
            set.soorten = kleuren.soorten;
            set.sluier = kleuren.sluier;
            set.ontwerp = Some(ontwerp.clone());
        }
        let grensstijl = (stijl.grens, ontwerp.grenzen);
        if set.grens != Some(grensstijl) {
            set.grens = Some(grensstijl);
            for (i, p) in Onderdeel::PROVINCIES.into_iter().enumerate() {
                let ringen = v.grenzen.iter().find(|(c, _)| *c == p).map(|(_, r)| r.as_slice()).unwrap_or_default();
                let _ = gizmos.insert(&set.grens_vol[i], grensbeeld(ringen, stijl.grens, GRENS_DEKKING));
                let _ = gizmos.insert(&set.grens_gedimd[i], grensbeeld(ringen, stijl.grens, GRENS_GEDIMD));
            }
            let (vol, gedimd) = match ontwerp.grenzen {
                Grensstijl::Binnen(afwijking) => (
                    lijnbeeld(&v.binnengrenzen, stijl.grens, BINNENGRENS_DEKKING, afwijking),
                    lijnbeeld(&v.binnengrenzen, stijl.grens, GRENS_GEDIMD, afwijking),
                ),
                Grensstijl::Alles => (GizmoAsset::default(), GizmoAsset::default()),
            };
            let _ = gizmos.insert(&set.binnen_vol, vol);
            let _ = gizmos.insert(&set.binnen_gedimd, gedimd);
        }
        set.focus = focus;
        // kleuren: elk vlak dat nog overgaat krijgt zijn voortgang
        for i in 0..set.overgangen.len() {
            let o = set.overgangen[i];
            if o.klaar {
                continue;
            }
            let t = o.voortgang(nu);
            let g = |helderheid: f32| Vlakgegevens {
                van: o.van,
                naar: o.naar,
                front: o.front.extend(t),
                extra: Vec4::new(helderheid, if o.front.z > 0.0 { ontwerp.randlicht } else { 0.0 }, 0.0, 0.0),
            };
            if let Some(mut m) = materialen.get_mut(&set.boven[i]) {
                m.g = g(1.0);
            }
            if let Some(mut m) = materialen.get_mut(&set.wand[i]) {
                m.g = g(WAND);
            }
            if nu >= o.begin + o.duur {
                set.overgangen[i].klaar = true;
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
                let handle = match ontwerp.grenzen {
                    Grensstijl::Alles if gedimd => &set.grens_gedimd[i],
                    Grensstijl::Alles => &set.grens_vol[i],
                    Grensstijl::Binnen(_) if focus == Some(p) => &set.grens_vol[i],
                    Grensstijl::Binnen(_) => &set.leeg,
                };
                let breedte = if focus == Some(p) { GRENS_GEKOZEN } else { GRENS } * set.schaal;
                if g.handle != *handle || g.line_config.width != breedte {
                    g.handle = handle.clone();
                    g.line_config.width = breedte;
                }
            }
        }
        if let Ok(mut g) = grenzen.get_mut(set.binnen) {
            let handle = if focus.is_some() { &set.binnen_gedimd } else { &set.binnen_vol };
            if g.handle != *handle {
                g.handle = handle.clone();
            }
        }
    }
}

/// De legenda met, als een Provincie in beeld nog geen zekere cijfers heeft, een vak dat zegt
/// wat de lichtere kleur betekent ("lichter: exitpoll, tussenstand").
fn met_voorbehoud(
    mut legenda: Legenda,
    soorten: &BTreeMap<Onderdeel, gedeeld::cijfers::Soort>,
    focus: Option<Onderdeel>,
    stijl: &Kaartstijl,
    ontwerp: &Kaartontwerp,
) -> Legenda {
    if ontwerp.sluier <= 0.0 {
        return legenda;
    }
    let mut onzeker: Vec<gedeeld::cijfers::Soort> = soorten
        .iter()
        .filter(|(p, s)| focus.is_none_or(|f| f == **p) && !kaartbeeld::zeker(**s))
        .map(|(_, s)| *s)
        .collect();
    onzeker.sort_by_key(|s| s.bronrang());
    onzeker.dedup();
    if onzeker.is_empty() {
        return legenda;
    }
    let basis = legenda.vakken.iter().find_map(|v| v.kleur).unwrap_or(stijl.binnen);
    let k = eindkleur(Some(basis), false, false, stijl, ontwerp);
    let c = Color::from(LinearRgba::rgb(k.x, k.y, k.z)).to_srgba();
    let kleur = Kleur { r: (c.red * 255.0).round() as u8, g: (c.green * 255.0).round() as u8, b: (c.blue * 255.0).round() as u8 };
    let namen: Vec<&str> = onzeker.into_iter().map(kaartbeeld::soortnaam).collect();
    legenda.vakken.push(Legendavak { kleur: Some(kleur), tekst: format!("lichter: {}", namen.join(", ")) });
    legenda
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
    tijd: Res<Time>,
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
                let voorbehoud_letter = LABEL_VOORBEHOUD.max(f32::from(stand.stijl.kleinste_letter));
                for (e, letter, grootte, kleur) in [
                    (label.naam, &stand.stijl.lettertypes.kop, naam_letter, stand.stijl.kleuren.hoofd),
                    (label.waarde, &stand.stijl.lettertypes.cijfers, waarde_letter, stand.stijl.kleuren.accent),
                    (label.voorbehoud, &stand.stijl.lettertypes.tekst, voorbehoud_letter, stand.stijl.kleuren.tekst),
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
        // het voorbehoud per label als er verschillende onzekere soorten in beeld zijn, of als het
        // Kaartbeeld geen sluier geeft (een schaal): anders zegt de legenda het al ("lichter:
        // tussenstand")
        let mut onzeker: Vec<gedeeld::cijfers::Soort> = set
            .labels
            .iter()
            .zip(&plekken)
            .filter(|(_, plek)| plek.is_some())
            .filter_map(|(l, _)| set.soorten.get(&l.provincie).copied())
            .filter(|s| !kaartbeeld::zeker(*s))
            .collect();
        onzeker.sort_by_key(|s| s.bronrang());
        onzeker.dedup();
        let per_label = onzeker.len() > 1 || (!set.sluier && !onzeker.is_empty());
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
            // de nieuwe waarde pas als het front van de Provincie halverwege is
            if set.label_vanaf.get(&p).is_some_and(|&t| tijd.elapsed_secs() < t) {
                continue;
            }
            let tekst = set.waarden.get(&p).cloned();
            let voorbehoud = set
                .soorten
                .get(&p)
                .filter(|s| per_label && tekst.is_some() && !kaartbeeld::zeker(**s))
                .map(|s| kaartbeeld::soortnaam(*s).to_string());
            if tekst != label.tekst {
                if let Ok((mut t, ..)) = teksten.get_mut(label.waarde) {
                    t.0 = tekst.clone().unwrap_or_default();
                }
                label.tekst = tekst;
            }
            if voorbehoud != label.voorbehoud_tekst {
                if let Ok((mut t, ..)) = teksten.get_mut(label.voorbehoud) {
                    t.0 = voorbehoud.clone().unwrap_or_default();
                }
                let display = if voorbehoud.is_some() { Display::Flex } else { Display::None };
                commands.entity(label.voorbehoud).insert(Node { display, ..default() });
                label.voorbehoud_tekst = voorbehoud;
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

    fn rgb(v: Vec4) -> LinearRgba {
        LinearRgba::rgb(v.x, v.y, v.z)
    }

    fn afstand(a: LinearRgba, b: LinearRgba) -> f32 {
        (a.red - b.red).abs() + (a.green - b.green).abs() + (a.blue - b.blue).abs()
    }

    #[test]
    fn variant_b_dimt_de_andere_provincies_grijs_naar_de_zee() {
        let stijl = Kaartstijl::default();
        let oud = Kaartontwerp { dim_oud: true, ..Kaartontwerp::default() };
        let rood: Kleur = "#c4122f".parse().unwrap();
        let vol = rgb(eindkleur(Some(rood), true, false, &stijl, &oud));
        assert_eq!(vol, lineair(rood), "100% kleurkracht");
        let gedimd = rgb(eindkleur(Some(rood), true, true, &stijl, &oud));
        let zee = lineair(stijl.zee);
        assert!(afstand(gedimd, zee) < afstand(vol, zee) * 0.25, "80% naar de zee");
        assert!((gedimd.red - gedimd.green).abs() < (vol.red - vol.green).abs() * 0.2, "grijs");
        // zonder cijfers: neutraal, een kwart naar de zee
        let leeg = rgb(eindkleur(None, true, false, &stijl, &oud));
        assert!(afstand(leeg, lineair(stijl.neutraal)) > 0.0 && afstand(leeg, zee) < afstand(lineair(stijl.neutraal), zee));
    }

    #[test]
    fn gedimd_is_donkerder_dan_de_gekozen_provincie_ook_zonder_cijfers() {
        let stijl = Kaartstijl::default();
        let o = Kaartontwerp::default();
        let licht = |v: Vec4| bevy::color::Oklaba::from(rgb(v)).lightness;
        let leeg = licht(eindkleur(None, true, false, &stijl, &o));
        for k in ["#94c11f", "#c4122f", "#1f4e9c", "#d9dce3", "#ffde00"] {
            let k: Kleur = k.parse().unwrap();
            let gedimd = licht(eindkleur(Some(k), true, true, &stijl, &o));
            assert!(gedimd < leeg, "{k:?} gedimd ({gedimd}) donkerder dan een Provincie zonder cijfers ({leeg})");
        }
    }

    #[test]
    fn cijfers_die_nog_niet_zeker_zijn_krijgen_een_sluier() {
        let stijl = Kaartstijl::default();
        let o = Kaartontwerp::default();
        let rood: Kleur = "#c4122f".parse().unwrap();
        let zeker = eindkleur(Some(rood), true, false, &stijl, &o);
        let onzeker = eindkleur(Some(rood), false, false, &stijl, &o);
        assert_eq!(zeker.w, 0.0);
        assert_eq!(onzeker.w, o.sluier);
        assert!(bevy::color::Oklaba::from(rgb(onzeker)).lightness > bevy::color::Oklaba::from(rgb(zeker)).lightness);
        // zonder cijfers geen sluier: dat is gewoon neutraal
        assert_eq!(eindkleur(None, false, false, &stijl, &o).w, 0.0);
    }

    #[test]
    fn de_opgetilde_provincie_kleurt_per_gemeente_als_er_gemeentecijfers_zijn() {
        let stijl = Kaartstijl::default();
        let o = Kaartontwerp::default();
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
        let nl = doelkleuren(&gemeenten, &k, None, &stijl, &o);
        assert!(nl.iter().all(|&c| rgb(c) == lineair(groen)), "heel Nederland: per Provincie");
        let utrecht = doelkleuren(&gemeenten, &k, Some(Onderdeel::PV26), &stijl, &o);
        assert_eq!(rgb(utrecht[0]), lineair(rood), "gemeente met cijfers");
        assert_eq!(utrecht[1], eindkleur(None, true, false, &stijl, &o), "gemeente nog niet binnen: neutraal");
        assert_eq!(utrecht[2], eindkleur(Some(groen), true, true, &stijl, &o), "andere Provincie gedimd");
        let nh = doelkleuren(&gemeenten, &k, Some(Onderdeel::PV27), &stijl, &o);
        assert_eq!(rgb(nh[2]), lineair(groen), "zonder gemeentecijfers de kleur van de Provincie");
        // een tussenstand in Utrecht: bij Grootste Partij een sluier over Utrecht, bij een schaal
        // niet (daar is lichter al een waarde)
        k.soorten.insert(Onderdeel::PV26, gedeeld::cijfers::Soort::Tussenstand);
        assert_eq!(doelkleuren(&gemeenten, &k, None, &stijl, &o)[0].w, 0.0, "schaal: geen sluier");
        k.sluier = true;
        let nl = doelkleuren(&gemeenten, &k, None, &stijl, &o);
        assert_eq!(nl[0].w, o.sluier);
        assert_eq!(nl[2].w, 0.0);
    }

    #[test]
    fn de_binnengrenzen_zijn_gedeeld_en_zonder_kust() {
        let g = geometrie();
        assert!(!g.binnengrenzen.is_empty());
        let stukken: usize = g.binnengrenzen.iter().map(|l| l.len() - 1).sum();
        let ringen: usize = g.grenzen.iter().flat_map(|(_, r)| r).map(|r| r.len() - 1).sum();
        // elk gedeeld stuk zit in twee ringen; de kust zit maar in één
        assert!(stukken * 2 < ringen, "{stukken} gedeelde stukken tegen {ringen} in alle ringen");
        // Noord-Brabant en Limburg delen een grens rond Venlo (RD 195 tot 215 km oost, 373 tot
        // 403 km noord)
        let dichtbij = g.binnengrenzen.iter().flatten().any(|p| p.x > 40.0 && p.x < 60.0 && p.z > 60.0 && p.z < 90.0);
        assert!(dichtbij);
    }

    #[test]
    fn vereenvoudigen_houdt_begin_en_eind_en_blijft_binnen_de_afwijking() {
        let lijn: Vec<Vec3> = (0..=100).map(|i| Vec3::new(i as f32 * 0.1, 0.0, (i as f32 * 0.7).sin() * 0.05)).collect();
        let v = vereenvoudig(&lijn, 0.1);
        assert_eq!(v.first(), lijn.first());
        assert_eq!(v.last(), lijn.last());
        assert!(v.len() < lijn.len() / 5, "{} punten over", v.len());
        assert_eq!(vereenvoudig(&lijn, 0.0), lijn);
    }

    /// Experiment grenzen (`docs/kaart-herontwerp.md`): hoeveel lijnstukken elke grensstijl
    /// tekent, en hoeveel daarvan in Nederland totaal korter zijn dan een pixel (daar rafelt een
    /// lijn). Draai met `cargo test -p renderer -- --ignored --nocapture grenzen_tellen`.
    #[test]
    #[ignore = "experiment: drukt een tabel af"]
    fn grenzen_tellen() {
        let g = geometrie();
        let nl = kaart::standpunten()[0].stand;
        let tel = |lijnen: &[Vec<Vec3>]| {
            let (mut stukken, mut kort) = (0usize, 0usize);
            for l in lijnen {
                for w in l.windows(2) {
                    let (Some(a), Some(b)) = (in_beeld(&nl, [w[0].x, w[0].z], DIKTE), in_beeld(&nl, [w[1].x, w[1].z], DIKTE)) else {
                        continue;
                    };
                    stukken += 1;
                    if (a[0] - b[0]).hypot(a[1] - b[1]) < 1.0 {
                        kort += 1;
                    }
                }
            }
            (stukken, kort)
        };
        let alles: Vec<Vec<Vec3>> = g.grenzen.iter().flat_map(|(_, r)| r.iter().cloned()).collect();
        let mut rijen = vec![("alles (variant B)".to_string(), tel(&alles))];
        for afwijking in [0.0, 0.15, 0.4] {
            let v: Vec<Vec<Vec3>> = g.binnengrenzen.iter().map(|l| vereenvoudig(l, afwijking)).collect();
            rijen.push((format!("binnen, vereenvoudigd {afwijking} km"), tel(&v)));
        }
        for (naam, (stukken, kort)) in rijen {
            println!("{naam:32} {stukken:>6} lijnstukken, {kort:>6} korter dan 1 px ({:.0}%)", kort as f32 / stukken as f32 * 100.0);
        }
    }
}

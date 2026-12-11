//! De Kaart: de tweede 3D-wereld naast de Zaal in Uitzendmodus Provinciale Staten (ADR 0005).
//! Nederland met 12 Provincies en 341 gemeenten uit het gedeelde RD-kaartbestand
//! (`assets/kaart-2027.json`, zie `scripts/kaartbestand.md`), getekend als variant B van het
//! kaartprototype (#40): schuin van boven, 6 km dik, de gekozen Provincie 7 km opgetild.
//!
//! De assen van de Kaart: 1 eenheid is 1 km, x naar het oosten, y omhoog en -z naar het noorden,
//! met de oorsprong op RD (155 000, 463 000). Een [`Camerastand`] op de Kaart gebruikt dezelfde
//! eenheden; [`Wereld`] zegt in welke wereld hij staat.

use std::sync::LazyLock;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::camera::{CameraOvergang, Camerastand, NaAankomst, OvergangSoort, Standpunt};
use crate::onderdeel::Onderdeel;
use crate::sjabloon::Plek;

/// Het RD-kaartbestand, ingebouwd zodat server en Renderers altijd dezelfde Kaart hebben.
pub const KAARTBESTAND: &str = include_str!("../../../assets/kaart-2027.json");

/// De RD-coördinaat van de oorsprong van de Kaart, in meter.
pub const OORSPRONG: [f64; 2] = [155_000.0, 463_000.0];
/// Hoe dik de Kaart is, in km (variant B).
pub const DIKTE: f32 = 6.0;
/// Hoe ver de gekozen Provincie omhoog komt, in km (variant B).
pub const LIFT: f32 = 7.0;
/// De camera kijkt 34 graden onder de horizon (variant B: 46). Met de lange lens hieronder vult
/// Nederland zo de helft van het vrije beeld, en is het noorden minder verkleind dan in variant B
/// (`docs/kaart-herontwerp.md`, kadrering).
pub const HELLING_GRADEN: f32 = -34.0;
/// En is -12 graden gedraaid (variant B).
pub const DRAAI_GRADEN: f32 = -12.0;
/// Verticale beeldhoek op de Kaart: een lange lens (variant B: 28 graden).
pub const BEELDHOEK_GRADEN: f32 = 12.0;
/// Duur van de zoom tussen twee Kaart-Standpunten, in seconden (prototype).
pub const ZOOM_S: f32 = 1.8;
/// Hoe lang Toon overvloeit bij een wissel tussen Zaal en Kaart als de overgang op Bewegen staat.
pub const WERELDWISSEL_OVERVLOEI_MS: u16 = 800;

/// Sleutels van de vaste Kaart-Standpunten. Een Provincie heeft `kaart-PV20` tot `kaart-PV31`.
pub const NEDERLAND: &str = "kaart-NL";
pub const NEDERLAND_PANEEL: &str = "kaart-NL-paneel";

/// Welk deel van het beeld een gebied vult: links, boven, breedte en hoogte als deel van het
/// beeld (prototype, `rectVoor`). Heel Nederland vult bijna het hele beeld; met paneel blijft
/// rechts ruimte vrij; een Provincie staat boven een paneel onderin.
/// Heel Nederland staat binnen graphics safe (EBU R 95: 5% van elke rand) onder de legenda.
pub const VAK_NEDERLAND: [f32; 4] = [0.05, 0.111, 0.9, 0.839];
pub const VAK_PANEEL: [f32; 4] = [0.05, 0.111, 0.55, 0.839];
/// Een opgetilde Provincie staat onder de legenda en boven een paneel onderin.
pub const VAK_PROVINCIE: [f32; 4] = [0.05, 0.111, 0.9, 0.54];
/// Hoeveel van het vak het gebied hooguit vult: de omtrek ligt strak om het land.
const MARGE: f32 = 0.97;
/// Hoe ver een opgetilde Provincie van een Blok van de Graphic wegblijft, in pixels bij 1080p.
pub const PROVINCIE_MARGE: i32 = 24;
/// Past de Provincie naast de Blokken van de Graphic op minder dan dit deel van haar vaste maat,
/// dan blijft ze op haar vaste Standpunt: liever een Blok over de rand dan een stipje.
const KLEINSTE_DEEL: f32 = 0.4;
/// Vakken waarin de Provincie op zoveel na even groot past, tellen als even goed.
const GELIJK_PASSEN: f32 = 0.05;

/// De 3D-wereld van een Standpunt, Camerarit of camerabeeld.
#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[ts(export)]
pub enum Wereld {
    #[default]
    Zaal,
    Kaart,
}

/// De sleutel van het vaste Kaart-Standpunt van een Provincie.
pub fn provinciesleutel(provincie: Onderdeel) -> String {
    format!("kaart-{provincie:?}")
}

/// Een RD-punt (meter) als `[x, z]` op de Kaart (km).
pub fn naar_kaart(rd: [f64; 2]) -> [f32; 2] {
    [
        ((rd[0] - OORSPRONG[0]) / 1000.0) as f32,
        (-(rd[1] - OORSPRONG[1]) / 1000.0) as f32,
    ]
}

/// Een punt op de Kaart (`[x, z]` in km) als RD-punt (meter): het omgekeerde van [`naar_kaart`].
pub fn rd_van_kaart([x, z]: [f32; 2]) -> [f64; 2] {
    [f64::from(x) * 1000.0 + OORSPRONG[0], -f64::from(z) * 1000.0 + OORSPRONG[1]]
}

/// Of een punt binnen deze ringen ligt, met de even-oneven-regel: een gat telt als buiten, een
/// eiland in een gat weer als binnen. De ringen hoeven niet gesloten te zijn.
pub fn binnen_ringen(p: [f64; 2], ringen: &[Vec<[f64; 2]>]) -> bool {
    let mut binnen = false;
    for ring in ringen {
        let n = ring.len();
        for i in 0..n {
            let (a, b) = (ring[i], ring[(i + 1) % n]);
            if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]) {
                binnen = !binnen;
            }
        }
    }
    binnen
}

/// Eén gemeente in RD voor het opzoeken van een punt: begrenzing en alle ringen.
struct Gemeentevlak {
    provincie: Onderdeel,
    bbox: [f64; 4],
    /// Per vlak de buitenring en de gaten.
    vlakken: Vec<Vec<Vec<[f64; 2]>>>,
}

#[derive(Deserialize)]
struct VlakkenBestand {
    gemeenten: Vec<GemeenteBron>,
}

#[derive(Deserialize)]
struct GemeenteBron {
    provincie: Onderdeel,
    bbox: [f64; 4],
    polygonen: Vec<RingenBron>,
}

#[derive(Deserialize)]
struct RingenBron {
    ringen: Vec<Vec<[f64; 2]>>,
}

/// De Provincie onder een RD-punt (meter), of `None` op zee, open water of buiten Nederland. Hij
/// vergelijkt eerst met de begrenzing van elke gemeente en dan met haar detailringen, inclusief
/// de gaten (zoals de enclaves van Baarle-Nassau). Voor de aanraking van de Videowand.
pub fn provincie_op(rd: [f64; 2]) -> Option<Onderdeel> {
    static VLAKKEN: LazyLock<Vec<Gemeentevlak>> = LazyLock::new(|| {
        let b: VlakkenBestand = serde_json::from_str(KAARTBESTAND).expect("ingebouwd kaartbestand");
        b.gemeenten
            .into_iter()
            .map(|g| Gemeentevlak {
                provincie: g.provincie,
                bbox: g.bbox,
                vlakken: g.polygonen.into_iter().map(|p| p.ringen).collect(),
            })
            .collect()
    });
    VLAKKEN
        .iter()
        .filter(|g| rd[0] >= g.bbox[0] && rd[0] <= g.bbox[2] && rd[1] >= g.bbox[1] && rd[1] <= g.bbox[3])
        .find(|g| g.vlakken.iter().any(|ringen| binnen_ringen(rd, ringen)))
        .map(|g| g.provincie)
}

/// Het lichte deel van het kaartbestand: de begrenzing van het land en van elke Provincie.
#[derive(Deserialize, Clone, Debug, PartialEq)]
pub struct Kaartindeling {
    /// `[min_x, min_y, max_x, max_y]` in RD-meter.
    pub bbox: [f64; 4],
    pub provincies: Vec<Provinciekader>,
}

#[derive(Deserialize, Clone, Debug, PartialEq)]
pub struct Provinciekader {
    pub code: Onderdeel,
    pub naam: String,
    pub bbox: [f64; 4],
    /// Waar het label staat: op het grootste vlak, in RD-meter.
    #[serde(default)]
    pub labelpunt: [f64; 2],
}

/// De lichte SVG-kaart van de 12 Provincies voor dashboard en tablet (`GET /api/kaart`).
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq)]
#[ts(export)]
pub struct Svgkaart {
    /// De `viewBox` van de `<svg>`: `[x, y, breedte, hoogte]` in RD-meter met y omgekeerd.
    pub view_box: [f64; 4],
    pub provincies: Vec<Svgprovincie>,
}

#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq)]
#[ts(export)]
pub struct Svgprovincie {
    pub code: Onderdeel,
    pub naam: String,
    /// De `d` van één `<path>` met `fill-rule="evenodd"`.
    pub pad: String,
    /// Het labelpunt in de coördinaten van de `viewBox`.
    pub labelpunt: [f64; 2],
}

#[derive(Deserialize)]
struct SvgBestand {
    svg_view_box: [f64; 4],
    provincies: Vec<SvgBron>,
}

#[derive(Deserialize)]
struct SvgBron {
    code: Onderdeel,
    naam: String,
    svg_pad: String,
    labelpunt: [f64; 2],
}

impl Svgkaart {
    pub fn uit_json(json: &str) -> serde_json::Result<Self> {
        let b: SvgBestand = serde_json::from_str(json)?;
        Ok(Svgkaart {
            view_box: b.svg_view_box,
            provincies: b
                .provincies
                .into_iter()
                .map(|p| Svgprovincie { code: p.code, naam: p.naam, pad: p.svg_pad, labelpunt: [p.labelpunt[0], -p.labelpunt[1]] })
                .collect(),
        })
    }
}

/// De SVG-kaart van het ingebouwde kaartbestand.
pub fn svgkaart() -> &'static Svgkaart {
    static SVG: LazyLock<Svgkaart> = LazyLock::new(|| Svgkaart::uit_json(KAARTBESTAND).expect("ingebouwd kaartbestand"));
    &SVG
}

impl Kaartindeling {
    pub fn uit_json(json: &str) -> serde_json::Result<Self> {
        serde_json::from_str(json)
    }
}

/// De indeling van het ingebouwde kaartbestand.
pub fn indeling() -> &'static Kaartindeling {
    static INDELING: LazyLock<Kaartindeling> = LazyLock::new(|| {
        Kaartindeling::uit_json(KAARTBESTAND).expect("ingebouwd kaartbestand")
    });
    &INDELING
}

/// De omtrek van Nederland en van elke Provincie: het convexe omhulsel van hun buitenringen, als
/// `[x, z]` op de Kaart (km). Daarop kadreert de camera, zodat de lege hoeken van een
/// begrenzing geen beeld kosten.
#[derive(Clone, Debug, PartialEq)]
pub struct Omtrekken {
    pub nederland: Vec<[f32; 2]>,
    pub provincies: Vec<(Onderdeel, Vec<[f32; 2]>)>,
}

impl Omtrekken {
    pub fn van(&self, code: Onderdeel) -> Option<&[[f32; 2]]> {
        self.provincies.iter().find(|(c, _)| *c == code).map(|(_, o)| o.as_slice())
    }
}

#[derive(Deserialize)]
struct OmtrekBestand {
    provincies: Vec<OmtrekBron>,
}

#[derive(Deserialize)]
struct OmtrekBron {
    code: Onderdeel,
    polygonen: Vec<RingenBron>,
}

/// Het convexe omhulsel van punten (monotone keten), tegen de klok in.
pub fn omhulsel(punten: impl IntoIterator<Item = [f32; 2]>) -> Vec<[f32; 2]> {
    let mut p: Vec<[f32; 2]> = punten.into_iter().collect();
    p.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    p.dedup();
    if p.len() < 3 {
        return p;
    }
    let kruis = |o: [f32; 2], a: [f32; 2], b: [f32; 2]| (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0]);
    let mut onder: Vec<[f32; 2]> = Vec::new();
    for &q in &p {
        while onder.len() >= 2 && kruis(onder[onder.len() - 2], onder[onder.len() - 1], q) <= 0.0 {
            onder.pop();
        }
        onder.push(q);
    }
    let mut boven: Vec<[f32; 2]> = Vec::new();
    for &q in p.iter().rev() {
        while boven.len() >= 2 && kruis(boven[boven.len() - 2], boven[boven.len() - 1], q) <= 0.0 {
            boven.pop();
        }
        boven.push(q);
    }
    onder.pop();
    boven.pop();
    onder.extend(boven);
    onder
}

/// De omtrekken van het ingebouwde kaartbestand.
pub fn omtrekken() -> &'static Omtrekken {
    static OMTREKKEN: LazyLock<Omtrekken> = LazyLock::new(|| {
        let b: OmtrekBestand = serde_json::from_str(KAARTBESTAND).expect("ingebouwd kaartbestand");
        let provincies: Vec<(Onderdeel, Vec<[f32; 2]>)> = b
            .provincies
            .into_iter()
            .map(|p| {
                let punten = p.polygonen.iter().filter_map(|v| v.ringen.first()).flatten().map(|&rd| naar_kaart(rd));
                (p.code, omhulsel(punten))
            })
            .collect();
        let nederland = omhulsel(provincies.iter().flat_map(|(_, o)| o.iter().copied()));
        Omtrekken { nederland, provincies }
    });
    &OMTREKKEN
}

/// Een omtrek als punten op de grond en op `hoogte` km, om te kadreren.
pub fn omtrekpunten(omtrek: &[[f32; 2]], hoogte: f32) -> Vec<[f32; 3]> {
    omtrek.iter().flat_map(|&[x, z]| [[x, 0.0, z], [x, hoogte, z]]).collect()
}

/// De 14 vaste Kaart-Standpunten uit het ingebouwde kaartbestand.
pub fn standpunten() -> &'static [Standpunt] {
    static STANDPUNTEN: LazyLock<Vec<Standpunt>> = LazyLock::new(|| vaste_standpunten(indeling()));
    &STANDPUNTEN
}

/// De 14 vaste Kaart-Standpunten: Nederland totaal, Nederland met ruimte voor paneel en de 12
/// Provincies, gekadreerd op hun begrenzing in het kaartbestand.
pub fn vaste_standpunten(indeling: &Kaartindeling) -> Vec<Standpunt> {
    let overgang = CameraOvergang {
        soort: OvergangSoort::Bewegen,
        duur_s: ZOOM_S,
        zacht_starten: 1.0,
        zacht_stoppen: 1.0,
    };
    let standpunt = |letter: String, naam: String, stand, provincie| Standpunt {
        letter,
        naam,
        vast: true,
        toets: None,
        stand,
        overgang,
        na_aankomst: NaAankomst::Stil,
        wereld: Wereld::Kaart,
        provincie,
    };
    let omtrek = omtrekken();
    let nederland = omtrekpunten(&omtrek.nederland, DIKTE);
    let mut uit = vec![
        standpunt(
            NEDERLAND.into(),
            "Nederland totaal".into(),
            kadreer_punten(&nederland, VAK_NEDERLAND, KIJKRICHTING, MARGE),
            None,
        ),
        standpunt(
            NEDERLAND_PANEEL.into(),
            "Nederland met paneel".into(),
            kadreer_punten(&nederland, VAK_PANEEL, KIJKRICHTING, MARGE),
            None,
        ),
    ];
    for p in &indeling.provincies {
        uit.push(standpunt(provinciesleutel(p.code), p.naam.clone(), kadreer_provincie(p, VAK_PROVINCIE), Some(p.code)));
    }
    uit
}

/// Het vak van het beeld voor een opgetilde Provincie als de Graphic in hetzelfde beeld de
/// plekken `bezet` gebruikt (pixels bij 1080p): het grootste deel van [`VAK_PROVINCIE`] dat
/// [`PROVINCIE_MARGE`] van elk Blok wegblijft, gemeten aan hoe groot de Provincie erin past. Zonder
/// Blokken in het vak, of als ze dan te klein zou worden, is het gewoon [`VAK_PROVINCIE`].
pub fn provincievak(code: Onderdeel, bezet: &[Plek]) -> [f32; 4] {
    let [l, t, b, h] = VAK_PROVINCIE;
    let vak = [l * 1920.0, t * 1080.0, (l + b) * 1920.0, (t + h) * 1080.0];
    let m = PROVINCIE_MARGE as f32;
    let blokken: Vec<[f32; 4]> = bezet
        .iter()
        .map(|p| [p.x as f32 - m, p.y as f32 - m, (p.x + p.breedte as i32) as f32 + m, p.onder() as f32 + m])
        .filter(|p| p[0] < vak[2] && vak[0] < p[2] && p[1] < vak[3] && vak[1] < p[3])
        .collect();
    if blokken.is_empty() {
        return VAK_PROVINCIE;
    }
    // hoe groot de Provincie in een vak past: dat hangt van haar verhouding in beeld af
    let [bw, bh] = maat_in_beeld(code);
    let past = |v: &[f32; 4]| ((v[2] - v[0]) / bw).min((v[3] - v[1]) / bh);
    // de grootste vrije rechthoek heeft elke zijde op de rand van het vak of op die van een Blok
    let randen = |i: usize, vaste: f32| -> Vec<f32> {
        let mut r: Vec<f32> = std::iter::once(vaste)
            .chain(blokken.iter().map(|p| p[i]))
            .filter(|x| (vak[i % 2]..=vak[i % 2 + 2]).contains(x))
            .collect();
        r.sort_by(f32::total_cmp);
        r.dedup();
        r
    };
    let (links, boven) = (randen(2, vak[0]), randen(3, vak[1]));
    let (rechts, onder) = (randen(0, vak[2]), randen(1, vak[3]));
    let mut vrij = Vec::new();
    for &x0 in &links {
        for &x1 in rechts.iter().filter(|&&x1| x1 > x0) {
            for &y0 in &boven {
                for &y1 in onder.iter().filter(|&&y1| y1 > y0) {
                    if !blokken.iter().any(|p| p[0] < x1 && x0 < p[2] && p[1] < y1 && y0 < p[3]) {
                        vrij.push([x0, y0, x1, y1]);
                    }
                }
            }
        }
    }
    let grootst = vrij.iter().map(past).fold(0.0, f32::max);
    if grootst < KLEINSTE_DEEL * past(&vak) {
        return VAK_PROVINCIE;
    }
    // past ze in twee vakken (bijna) even groot, dan het ruimste: daar staat ze het meest in het
    // midden, en een Blok dat net iets lager eindigt schuift haar niet opzij
    let oppervlak = |v: &[f32; 4]| (v[2] - v[0]) * (v[3] - v[1]);
    let Some(v) = vrij
        .iter()
        .filter(|v| past(v) >= grootst * (1.0 - GELIJK_PASSEN))
        .reduce(|a, b| if oppervlak(b) > oppervlak(a) { b } else { a })
    else {
        return VAK_PROVINCIE;
    };
    [v[0] / 1920.0, v[1] / 1080.0, (v[2] - v[0]) / 1920.0, (v[3] - v[1]) / 1080.0]
}

/// Breedte en hoogte (pixels bij 1080p) van de opgetilde Provincie op haar vaste Standpunt.
fn maat_in_beeld(code: Onderdeel) -> [f32; 2] {
    let vast = standpunten().iter().find(|s| s.provincie == Some(code));
    let kader = indeling().provincies.iter().find(|p| p.code == code);
    let (Some(s), Some(p)) = (vast, kader) else { return [1.0, 1.0] };
    let o = omvang_van(&s.stand, &provinciepunten(p)).unwrap_or([-1.0, -1.0, 1.0, 1.0]);
    [(o[2] - o[0]) / 2.0 * 1920.0, (o[3] - o[1]) / 2.0 * 1080.0]
}

/// De camera van een opgetilde Provincie die vrij van de plekken `bezet` van de Graphic in
/// hetzelfde beeld staat ([`provincievak`]). Zonder Graphic is dat haar vaste Kaart-Standpunt.
pub fn provinciestand(code: Onderdeel, bezet: &[Plek]) -> Camerastand {
    let vak = provincievak(code, bezet);
    let vast = standpunten().iter().find(|s| s.provincie == Some(code));
    match (vast, indeling().provincies.iter().find(|p| p.code == code)) {
        (Some(s), _) if vak == VAK_PROVINCIE => s.stand,
        (_, Some(p)) => kadreer_provincie(p, vak),
        _ => kadreer_punten(&omtrekpunten(&omtrekken().nederland, DIKTE), VAK_NEDERLAND, KIJKRICHTING, MARGE),
    }
}

/// De camera die een opgetilde Provincie op haar omtrek in het `vak` zet.
fn kadreer_provincie(p: &Provinciekader, vak: [f32; 4]) -> Camerastand {
    match omtrekken().van(p.code) {
        Some(o) => kadreer_punten(&omtrekpunten(o, DIKTE + LIFT), vak, KIJKRICHTING, MARGE),
        None => kadreer(p.bbox, DIKTE + LIFT, vak),
    }
}

/// De punten van een opgetilde Provincie om te meten waar ze in beeld staat: haar omtrek, of
/// anders de hoeken van haar begrenzing.
fn provinciepunten(p: &Provinciekader) -> Vec<[f32; 3]> {
    omtrekken().van(p.code).map_or_else(|| hoeken(p.bbox, DIKTE + LIFT).to_vec(), |o| omtrekpunten(o, DIKTE + LIFT))
}

/// Waar de begrenzing van een opgetilde Provincie in beeld staat met deze camera, in pixels bij
/// 1080p, of `None` als ze (deels) achter de camera ligt.
pub fn provincie_in_beeld(s: &Camerastand, code: Onderdeel) -> Option<Plek> {
    let p = indeling().provincies.iter().find(|p| p.code == code)?;
    let [l, o, r, b] = omvang_van(s, &provinciepunten(p))?;
    let (x0, y0) = (((l + 1.0) / 2.0 * 1920.0).floor() as i32, ((1.0 - b) / 2.0 * 1080.0).floor() as i32);
    let (x1, y1) = (((r + 1.0) / 2.0 * 1920.0).ceil() as i32, ((1.0 - o) / 2.0 * 1080.0).ceil() as i32);
    Some(Plek { x: x0, y: y0, breedte: (x1 - x0).max(0) as u32, hoogte: (y1 - y0).max(0) as u32 })
}

/// De hoeken van een RD-begrenzing met de Kaart tot `hoogte` km dik.
fn hoeken(bbox: [f64; 4], hoogte: f32) -> [[f32; 3]; 8] {
    let [x0, z1] = naar_kaart([bbox[0], bbox[1]]);
    let [x1, z0] = naar_kaart([bbox[2], bbox[3]]);
    let mut uit = [[0.0; 3]; 8];
    for (i, h) in uit.iter_mut().enumerate() {
        *h = [[x0, x1][i & 1], [0.0, hoogte][i >> 2], [z0, z1][(i >> 1) & 1]];
    }
    uit
}

/// Links, onder, rechts en boven van een puntenwolk in beeld, of `None` als een punt achter de
/// camera ligt.
pub fn omvang_van(s: &Camerastand, punten: &[[f32; 3]]) -> Option<[f32; 4]> {
    let mut o = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
    for &h in punten {
        let [x, y] = s.in_beeld(h)?;
        o = [o[0].min(x), o[1].min(y), o[2].max(x), o[3].max(y)];
    }
    Some(o)
}

/// Een camera in de vaste richting van de Kaart die op `doel` (op de grond) kijkt van `afstand`
/// km.
pub fn stand_op(doel: [f32; 2], afstand: f32, draai: f32, helling: f32, beeldhoek: f32) -> Camerastand {
    let mut s = Camerastand { positie: [0.0; 3], draai, helling, beeldhoek };
    let v = s.vooruit();
    s.positie = [doel[0] - v[0] * afstand, -v[1] * afstand, doel[1] - v[2] * afstand];
    s
}

/// De richting waarin de camera op de Kaart kijkt: draai, helling en verticale beeldhoek, in
/// radialen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Kijkrichting {
    pub draai: f32,
    pub helling: f32,
    pub beeldhoek: f32,
}

/// De vaste richting van variant B.
pub const KIJKRICHTING: Kijkrichting = Kijkrichting {
    draai: DRAAI_GRADEN.to_radians(),
    helling: HELLING_GRADEN.to_radians(),
    beeldhoek: BEELDHOEK_GRADEN.to_radians(),
};

fn stand_in(doel: [f32; 2], afstand: f32, r: Kijkrichting) -> Camerastand {
    stand_op(doel, afstand, r.draai, r.helling, r.beeldhoek)
}

/// Waar de camera de grond (de hoogte `y`) raakt door het punt `ndc` van het beeld (x en y van
/// -1 tot 1, zoals [`Camerastand::in_beeld`]).
pub fn grondpunt(s: &Camerastand, ndc: [f32; 2], y: f32) -> Option<[f32; 2]> {
    let v = s.vooruit();
    let (sd, cd) = s.draai.sin_cos();
    let rechts = [cd, 0.0, -sd];
    let boven = [
        rechts[1] * v[2] - rechts[2] * v[1],
        rechts[2] * v[0] - rechts[0] * v[2],
        rechts[0] * v[1] - rechts[1] * v[0],
    ];
    let th = (s.beeldhoek / 2.0).tan();
    let tw = th * 16.0 / 9.0;
    let r: [f32; 3] = [0, 1, 2].map(|i| v[i] + rechts[i] * ndc[0] * tw + boven[i] * ndc[1] * th);
    if r[1] >= -1e-6 {
        return None;
    }
    let t = (y - s.positie[1]) / r[1];
    (t > 0.0).then(|| [s.positie[0] + r[0] * t, s.positie[2] + r[2] * t])
}

/// De camera die een RD-begrenzing (`bbox`, met de Kaart tot `hoogte` km dik) in het `vak` van
/// het beeld zet, in de vaste richting van variant B (prototype, `pas`).
pub fn kadreer(bbox: [f64; 4], hoogte: f32, vak: [f32; 4]) -> Camerastand {
    kadreer_punten(&hoeken(bbox, hoogte), vak, KIJKRICHTING, MARGE)
}

/// De camera in richting `richting` die alle `punten` (in km op de Kaart) in het `vak` van het
/// beeld zet, zodat ze er hooguit `marge` van vullen.
pub fn kadreer_punten(punten: &[[f32; 3]], vak: [f32; 4], richting: Kijkrichting, marge: f32) -> Camerastand {
    let n = punten.len().max(1) as f32;
    let som = punten.iter().fold([0.0f32; 3], |a, p| [a[0] + p[0], a[1] + p[1], a[2] + p[2]]);
    let hoogte = som[1] / n;
    let [links, top, breedte, hoog] = vak;
    let midden = [(links + breedte / 2.0) * 2.0 - 1.0, 1.0 - (top + hoog / 2.0) * 2.0];
    let mut doel = [som[0] / n, som[2] / n];
    let mut afstand = 300.0;
    let omvang = |s: &Camerastand| omvang_van(s, punten);
    for _ in 0..6 {
        let (mut lo, mut hi) = (5.0f32, 4000.0f32);
        for _ in 0..40 {
            let d = (lo + hi) / 2.0;
            let past = omvang(&stand_in(doel, d, richting))
                .is_some_and(|o| o[2] - o[0] <= 2.0 * breedte * marge && o[3] - o[1] <= 2.0 * hoog * marge);
            if past { hi = d } else { lo = d }
        }
        afstand = hi;
        let s = stand_in(doel, afstand, richting);
        let Some(o) = omvang(&s) else { break };
        let (Some(a), Some(b)) = (
            grondpunt(&s, [(o[0] + o[2]) / 2.0, (o[1] + o[3]) / 2.0], hoogte),
            grondpunt(&s, midden, hoogte),
        ) else {
            break;
        };
        doel = [doel[0] + a[0] - b[0], doel[1] + a[1] - b[1]];
    }
    stand_in(doel, afstand, richting)
}

/// Waar een camera op de Kaart naar kijkt (op de grond) en van hoe ver.
fn doel_en_afstand(s: &Camerastand) -> Option<([f32; 2], f32)> {
    let doel = grondpunt(s, [0.0, 0.0], 0.0)?;
    let d = [s.positie[0] - doel[0], s.positie[1], s.positie[2] - doel[1]];
    Some((doel, (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()))
}

/// De zoom tussen twee standen op de Kaart na voortgang `s` (0 tot 1, al zacht gemaakt): het
/// doelpunt schuift recht, de afstand verandert gelijkmatig in verhouding en buigt halverwege
/// licht uit naar buiten, des te meer naarmate de reis langer is (prototype, `tussen`).
pub fn tussen(van: &Camerastand, naar: &Camerastand, s: f32) -> Camerastand {
    // begin en eind precies: de omweg via doel en afstand rondt een verre camera af
    if s <= 0.0 {
        return *van;
    }
    if s >= 1.0 {
        return *naar;
    }
    let hoek = |a: f32, b: f32| {
        use std::f32::consts::{PI, TAU};
        a + ((b - a + PI).rem_euclid(TAU) - PI) * s
    };
    let draai = hoek(van.draai, naar.draai);
    let helling = hoek(van.helling, naar.helling);
    let beeldhoek = van.beeldhoek + (naar.beeldhoek - van.beeldhoek) * s;
    let (Some((da, a)), Some((db, b))) = (doel_en_afstand(van), doel_en_afstand(naar)) else {
        return Camerastand {
            positie: [0, 1, 2].map(|i| van.positie[i] + (naar.positie[i] - van.positie[i]) * s),
            draai,
            helling,
            beeldhoek,
        };
    };
    let reis = ((db[0] - da[0]).powi(2) + (db[1] - da[1]).powi(2)).sqrt();
    let bult = (reis / a.max(b) * 0.5).min(0.7);
    let afstand = (a.ln() + (b.ln() - a.ln()) * s).exp() * (1.0 + bult * (std::f32::consts::PI * s).sin());
    let doel = [da[0] + (db[0] - da[0]) * s, da[1] + (db[1] - da[1]) * s];
    stand_op(doel, afstand, draai, helling, beeldhoek)
}

/// Houdt een camera boven en rond de Kaart, zoals de onzichtbare ruimte in de Zaal. Met de
/// lange lens staat de camera van heel Nederland ruim 1000 km achter het land.
pub fn klem(p: [f32; 3]) -> [f32; 3] {
    [p[0].clamp(-1500.0, 1500.0), p[1].clamp(2.0, 3000.0), p[2].clamp(-450.0, 3000.0)]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kader(code: Onderdeel) -> [f64; 4] {
        indeling().provincies.iter().find(|p| p.code == code).unwrap().bbox
    }

    fn hoeken(bbox: [f64; 4], hoogte: f32) -> Vec<[f32; 3]> {
        let [x0, z1] = naar_kaart([bbox[0], bbox[1]]);
        let [x1, z0] = naar_kaart([bbox[2], bbox[3]]);
        let mut h = Vec::new();
        for x in [x0, x1] {
            for z in [z0, z1] {
                for y in [0.0, hoogte] {
                    h.push([x, y, z]);
                }
            }
        }
        h
    }

    /// De omvang in beeld als deel van het beeld: links, boven, rechts, onder.
    fn in_beeld(s: &Camerastand, bbox: [f64; 4], hoogte: f32) -> [f32; 4] {
        in_beeld_punten(s, &hoeken(bbox, hoogte))
    }

    /// De omvang van punten in beeld als deel van het beeld: links, boven, rechts, onder.
    fn in_beeld_punten(s: &Camerastand, punten: &[[f32; 3]]) -> [f32; 4] {
        let mut o = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        for &h in punten {
            let [x, y] = s.in_beeld(h).expect("voor de camera");
            let (bx, by) = ((x + 1.0) / 2.0, (1.0 - y) / 2.0);
            o = [o[0].min(bx), o[1].min(by), o[2].max(bx), o[3].max(by)];
        }
        o
    }

    #[test]
    fn het_kaartbestand_heeft_twaalf_provincies_binnen_nederland() {
        let k = indeling();
        assert_eq!(k.provincies.len(), 12);
        assert_eq!(k.provincies.iter().map(|p| p.code).collect::<Vec<_>>(), Onderdeel::PROVINCIES);
        for p in &k.provincies {
            assert!(p.bbox[0] >= k.bbox[0] && p.bbox[2] <= k.bbox[2], "{}", p.naam);
            assert!(p.bbox[1] >= k.bbox[1] && p.bbox[3] <= k.bbox[3], "{}", p.naam);
        }
    }

    #[test]
    fn er_zijn_veertien_vaste_kaart_standpunten_in_de_kaart() {
        let s = standpunten();
        assert_eq!(s.len(), 14);
        assert_eq!(s[0].letter, NEDERLAND);
        assert_eq!(s[1].letter, NEDERLAND_PANEEL);
        for (p, code) in s[2..].iter().zip(Onderdeel::PROVINCIES) {
            assert_eq!(p.letter, provinciesleutel(code));
            assert_eq!(p.provincie, Some(code));
        }
        for p in s {
            assert!(p.vast && p.wereld == Wereld::Kaart && p.toets.is_none(), "{}", p.letter);
            assert_eq!(p.overgang.soort, OvergangSoort::Bewegen);
            assert!((p.overgang.duur() - ZOOM_S).abs() < 1e-6);
            assert!((p.stand.helling.to_degrees() - HELLING_GRADEN).abs() < 1e-3);
            assert!((p.stand.draai.to_degrees() - DRAAI_GRADEN).abs() < 1e-3);
            assert!(p.stand.positie[1] > DIKTE + LIFT, "{} boven de Kaart", p.letter);
        }
    }

    #[test]
    fn nederland_totaal_vult_het_beeld_en_met_paneel_blijft_rechts_vrij() {
        let nl = omtrekpunten(&omtrekken().nederland, DIKTE);
        let totaal = in_beeld_punten(&standpunten()[0].stand, &nl);
        let paneel = in_beeld_punten(&standpunten()[1].stand, &nl);
        // binnen het vak, en in één richting bijna helemaal gevuld
        for (o, vak) in [(totaal, VAK_NEDERLAND), (paneel, VAK_PANEEL)] {
            let [l, t, b, h] = vak;
            assert!(o[0] >= l - 0.01 && o[2] <= l + b + 0.01, "{o:?} in {vak:?}");
            assert!(o[1] >= t - 0.01 && o[3] <= t + h + 0.01, "{o:?} in {vak:?}");
            let gevuld = ((o[2] - o[0]) / b).max((o[3] - o[1]) / h);
            assert!((gevuld - MARGE).abs() < 0.01, "gevuld {gevuld}");
        }
        assert!(paneel[2] < 0.62, "rechts vrij voor het paneel: {paneel:?}");
        assert!(totaal[2] - totaal[0] > paneel[2] - paneel[0]);
    }

    #[test]
    fn een_provincie_staat_opgetild_boven_het_paneel_onderin() {
        for p in &standpunten()[2..] {
            let code = p.provincie.unwrap();
            let o = in_beeld_punten(&p.stand, &omtrekpunten(omtrekken().van(code).unwrap(), DIKTE + LIFT));
            let [l, t, b, h] = VAK_PROVINCIE;
            assert!(o[0] >= l - 0.01 && o[2] <= l + b + 0.01, "{code:?} {o:?}");
            assert!(o[1] >= t - 0.01 && o[3] <= t + h + 0.01, "{code:?} {o:?}");
            let midden = [(o[0] + o[2]) / 2.0, (o[1] + o[3]) / 2.0];
            assert!((midden[0] - 0.5).abs() < 0.02 && (midden[1] - (t + h / 2.0)).abs() < 0.02, "{code:?} {midden:?}");
        }
        // Zeeland is kleiner dan Gelderland, dus de camera staat dichterbij
        let hoogte = |c| standpunten().iter().find(|s| s.provincie == Some(c)).unwrap().stand.positie[1];
        assert!(hoogte(Onderdeel::PV29) < hoogte(Onderdeel::PV25));
    }

    #[test]
    fn de_zoom_tussen_twee_provincies_zoomt_halverwege_licht_uit() {
        let s = standpunten();
        let (a, b) = (&s[2].stand, &s[12].stand); // Groningen naar Zeeland
        assert_eq!(tussen(a, b, 0.0), *a);
        let eind = tussen(a, b, 1.0);
        for i in 0..3 {
            assert!((eind.positie[i] - b.positie[i]).abs() < 0.01, "{eind:?} {b:?}");
        }
        let midden = tussen(a, b, 0.5);
        let gewoon = (a.positie[1] * b.positie[1]).sqrt();
        assert!(midden.positie[1] > gewoon * 1.2, "uitzoom-boog: {} tegen {gewoon}", midden.positie[1]);
        assert!(midden.positie[1] < gewoon * 1.71);
        // van een Provincie naar heel Nederland is er geen grote bult
        let nl = tussen(&s[2].stand, &s[0].stand, 0.5);
        assert!(nl.positie[1] < s[0].stand.positie[1] * 1.2);
        // de camera blijft de hele weg in de vaste richting
        for i in 0..=10 {
            let t = tussen(a, b, i as f32 / 10.0);
            assert!((t.helling - a.helling).abs() < 1e-5 && (t.draai - a.draai).abs() < 1e-5);
        }
    }

    fn plek(x: i32, y: i32, breedte: u32, hoogte: u32) -> Plek {
        Plek { x, y, breedte, hoogte }
    }

    fn plek_in_beeld(s: &Camerastand, code: Onderdeel) -> Plek {
        provincie_in_beeld(s, code).expect("voor de camera")
    }

    /// De Blokken van Partij uitgelicht in een Stijl met grote Plekken (zoals NvdD): een naambalk
    /// bovenin, een logo rechtsboven en de Verloopgrafiek linksonder.
    const NAAMBALK_BOVENIN: [Plek; 3] = [
        Plek { x: 96, y: 54, breedte: 1300, hoogte: 212 },
        Plek { x: 1448, y: 46, breedte: 400, hoogte: 131 },
        Plek { x: 96, y: 724, breedte: 520, hoogte: 292 },
    ];

    #[test]
    fn zonder_graphic_staat_een_provincie_op_haar_vaste_kaart_standpunt() {
        for p in &standpunten()[2..] {
            let code = p.provincie.unwrap();
            assert_eq!(provincievak(code, &[]), VAK_PROVINCIE);
            assert_eq!(provinciestand(code, &[]), p.stand, "{code:?}");
        }
        // Blokken onder het vak, zoals de Zetelbalk onderin, laten de Provincie staan
        let onderin = [plek(96, 760, 1728, 220)];
        let utrecht = standpunten().iter().find(|p| p.provincie == Some(Onderdeel::PV26)).unwrap();
        assert_eq!(provinciestand(Onderdeel::PV26, &onderin), utrecht.stand);
    }

    #[test]
    fn een_provincie_staat_vrij_van_een_naambalk_bovenin() {
        for code in Onderdeel::PROVINCIES {
            let s = provinciestand(code, &NAAMBALK_BOVENIN);
            let o = plek_in_beeld(&s, code);
            for b in &NAAMBALK_BOVENIN {
                assert!(!o.raakt(b, 0), "{code:?} {o:?} raakt {b:?}");
            }
            assert!(o.x >= 0 && o.y >= 0 && o.x + o.breedte as i32 <= 1920 && o.onder() <= 1080, "{code:?} {o:?}");
            // niet piepklein: minstens de helft van het vaste Standpunt
            let vast = plek_in_beeld(&standpunten().iter().find(|p| p.provincie == Some(code)).unwrap().stand, code);
            assert!(o.breedte * 2 >= vast.breedte, "{code:?} {o:?} tegen {vast:?}");
        }
    }

    #[test]
    fn onder_een_brede_naambalk_blijft_de_provincie_in_het_midden() {
        // een cijferkolom links die 10 px lager eindigt dan de naam ernaast (standaard-Stijl)
        let standaard = [plek(96, 34, 196, 136), plek(96, 170, 196, 42), plek(332, 66, 1490, 92), plek(334, 160, 1490, 42)];
        for bezet in [&standaard[..], &NAAMBALK_BOVENIN[..]] {
            let o = plek_in_beeld(&provinciestand(Onderdeel::PV26, bezet), Onderdeel::PV26);
            let midden = o.x + o.breedte as i32 / 2;
            assert!((midden - 960).abs() < 20, "{o:?}");
        }
    }

    #[test]
    fn naast_een_blok_rechtsboven_schuift_de_provincie_naar_links() {
        let teller = [plek(1388, 196, 460, 172)];
        let o = plek_in_beeld(&provinciestand(Onderdeel::PV26, &teller), Onderdeel::PV26);
        assert!(!o.raakt(&teller[0], 0), "{o:?}");
        assert!(o.x + (o.breedte as i32) < 1388, "{o:?}");
    }

    #[test]
    fn bezet_een_graphic_bijna_alles_dan_blijft_het_vaste_vak() {
        let alles = [plek(0, 0, 1920, 900)];
        assert_eq!(provincievak(Onderdeel::PV26, &alles), VAK_PROVINCIE);
    }

    #[test]
    fn klem_houdt_de_camera_boven_de_kaart() {
        assert_eq!(klem([0.0, -5.0, 0.0])[1], 2.0);
        assert_eq!(klem([9000.0, 100.0, -9000.0]), [1500.0, 100.0, -450.0]);
        // de camera van heel Nederland blijft binnen de klem
        for s in standpunten() {
            assert_eq!(klem(s.stand.positie), s.stand.positie, "{}", s.letter);
        }
    }

    /// Experiment kadrering (#kaart-herontwerp): hoeveel van het vrije vak onder de legenda
    /// Nederland vult, per helling, draai en manier van kadreren. Draai met
    /// `cargo test -p gedeeld -- --ignored --nocapture kadrering_sweep`.
    #[test]
    #[ignore = "experiment: drukt een tabel af"]
    fn kadrering_sweep() {
        let px = |s: &Camerastand, p: [f32; 3]| {
            let [x, y] = s.in_beeld(p).unwrap();
            [(x + 1.0) / 2.0 * 1920.0, (1.0 - y) / 2.0 * 1080.0]
        };
        let oppervlak = |pt: &[[f32; 2]]| {
            let n = pt.len();
            (0..n).map(|i| pt[i][0] * pt[(i + 1) % n][1] - pt[(i + 1) % n][0] * pt[i][1]).sum::<f32>().abs() / 2.0
        };
        // het vak onder de legenda (die eindigt op 104 px) binnen graphics safe (EBU R 95: 5%)
        let boven = (crate::kaartbeeld::LEGENDA_BOVEN as f32 + crate::kaartbeeld::LEGENDA_HOOGTE as f32 + 16.0) / 1080.0;
        let vak = [0.05, boven, 0.9, 0.95 - boven];
        let vak_px = vak[2] * 1920.0 * vak[3] * 1080.0;
        let nl = &omtrekken().nederland;
        let noord = nl.iter().copied().min_by(|a, b| a[1].total_cmp(&b[1])).unwrap();
        let zuid = nl.iter().copied().max_by(|a, b| a[1].total_cmp(&b[1])).unwrap();
        let mut rijen = Vec::new();
        let combinaties = [true, false].into_iter().flat_map(|kader| {
            [-46.0f32, -40.0, -34.0, -28.0].into_iter().flat_map(move |helling| {
                [-12.0f32, -6.0, 0.0].into_iter().flat_map(move |draai| {
                    let lenzen: &[f32] = if kader { &[28.0] } else { &[28.0, 18.0, 12.0] };
                    lenzen.iter().map(move |&lens| (kader, helling, draai, lens))
                })
            })
        });
        {
            for (kader, helling, draai, lens) in combinaties {
                {
                    let r = Kijkrichting { draai: draai.to_radians(), helling: helling.to_radians(), beeldhoek: lens.to_radians() };
                    let punten = if kader { hoeken(indeling().bbox, DIKTE).to_vec() } else { omtrekpunten(nl, DIKTE) };
                    let s = kadreer_punten(&punten, vak, r, 1.0);
                    let land: Vec<[f32; 2]> = nl.iter().map(|&[x, z]| px(&s, [x, DIKTE, z])).collect();
                    let o = omvang_van(&s, &omtrekpunten(nl, DIKTE)).unwrap();
                    let km = |[x, z]: [f32; 2]| {
                        let (a, b) = (px(&s, [x - 5.0, DIKTE, z]), px(&s, [x + 5.0, DIKTE, z]));
                        ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
                    };
                    let rij = format!(
                        "{:6} lens {lens:>2} helling {helling:>4} draai {draai:>4}: vult {:>4.1}% van het vak, breedte {:>4.1}% hoogte {:>4.1}%, noord/zuid {:.2}",
                        if kader { "kader" } else { "omtrek" },
                        oppervlak(&land) / vak_px * 100.0,
                        (o[2] - o[0]) / 2.0 / vak[2] * 100.0,
                        (o[3] - o[1]) / 2.0 / vak[3] * 100.0,
                        km(noord) / km(zuid),
                    );
                    println!("{rij}");
                    rijen.push(rij);
                }
            }
        }
        // en de Provincies in hun vaste vak
        for kader in [true, false] {
            let mut vul = Vec::new();
            for p in &indeling().provincies {
                let omtrek = omtrekken().van(p.code).unwrap();
                let punten = if kader { hoeken(p.bbox, DIKTE + LIFT).to_vec() } else { omtrekpunten(omtrek, DIKTE + LIFT) };
                let s = kadreer_punten(&punten, VAK_PROVINCIE, KIJKRICHTING, MARGE);
                let land: Vec<[f32; 2]> = omtrek.iter().map(|&[x, z]| px(&s, [x, DIKTE + LIFT, z])).collect();
                vul.push(oppervlak(&land) / (VAK_PROVINCIE[2] * 1920.0 * VAK_PROVINCIE[3] * 1080.0) * 100.0);
            }
            let gem = vul.iter().sum::<f32>() / vul.len() as f32;
            let min = vul.iter().copied().fold(f32::MAX, f32::min);
            println!("Provincies {}: vullen gemiddeld {gem:.1}% van hun vak, kleinste {min:.1}%", if kader { "kader" } else { "omtrek" });
        }
    }
}

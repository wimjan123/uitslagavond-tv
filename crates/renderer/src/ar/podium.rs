//! Het Podiumbeeld ([`gedeeld::podiumbeeld`]) in de studio: matglas met de cijfers vóór de tafel, en op de vloer om
//! het ronde podium de klokstreepjes van het programma. Alles blijft onder het tafelblad, zodat je iedereen
//! aan tafel ziet.
//!
//! Hier staat wáár alles komt. De tekst op het glas tekent [`super::bord`], op dezelfde plekken.
//!
//! De maten staan in `podium.json` in het Studiopakket. De Renderer leest dat bestand opnieuw zodra het
//! verandert, dus je kunt het verschuiven terwijl het in beeld staat.

use std::f32::consts::{FRAC_PI_2, TAU};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use gedeeld::Kleur;
use gedeeld::podiumbeeld::{Bord, Podiumbeeld, Staaf};
use serde::Deserialize;

use super::vormen::Groeit;

/// Maten in meter, hoeken in graden. Het glas staat recht voor de tafel, om haar midden.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Indeling {
    /// Hoe hoog het hout van het podium ligt.
    pub vloer: f32,
    pub glas: Glas,
    pub ring: Ring,
}

#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Glas {
    /// Het midden, en hoe ver naar voren.
    pub x: f32,
    pub z: f32,
    pub breedte: f32,
    pub hoogte: f32,
}

/// De streepjes liggen om het midden van het podium, met het midden van de boog naar voren.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Ring {
    pub straal: f32,
    pub lengte: f32,
    pub hoogte: f32,
    pub boog: f32,
    /// Hoeveel van zijn vak een streepje vult.
    pub dicht: f32,
}

impl Default for Indeling {
    fn default() -> Self {
        Self { vloer: 0.151, glas: Glas::default(), ring: Ring::default() }
    }
}

impl Default for Glas {
    fn default() -> Self {
        Self { x: 0.0, z: 1.55, breedte: BREED, hoogte: HOOG }
    }
}

impl Default for Ring {
    fn default() -> Self {
        Self { straal: 2.44, lengte: 0.30, hoogte: 0.07, boog: 208.0, dicht: 0.46 }
    }
}

/// Houdt `podium.json` in de gaten.
#[derive(Default)]
pub struct Bestand {
    pad: PathBuf,
    van: Option<SystemTime>,
    wacht: f32,
    pub indeling: Indeling,
    /// Telt op bij elke andere indeling, zodat de delen opnieuw gebouwd worden.
    pub versie: u32,
}

impl Bestand {
    pub fn open(map: &Path) -> Self {
        let mut b = Self { pad: map.join("podium.json"), versie: 1, ..default() };
        b.ververs(1.0);
        b
    }

    /// Kijkt een paar keer per seconde of het bestand veranderd is. Een half opgeslagen bestand of een
    /// tikfout laat het beeld staan zoals het stond.
    pub fn ververs(&mut self, dt: f32) {
        self.wacht += dt;
        if self.wacht < 0.2 {
            return;
        }
        self.wacht = 0.0;
        let van = std::fs::metadata(&self.pad).and_then(|m| m.modified()).ok();
        if van == self.van {
            return;
        }
        self.van = van;
        let nieuw = match std::fs::read_to_string(&self.pad) {
            Ok(tekst) => serde_json::from_str(&tekst).map_err(|e| e.to_string()),
            Err(_) => Ok(Indeling::default()),
        };
        match nieuw {
            Ok(i) if i != self.indeling => {
                self.indeling = i;
                self.versie += 1;
            }
            Ok(_) => {}
            Err(e) => error!("{}: {e}", self.pad.display()),
        }
    }
}

/// Het ontwerp van het glas is zo breed en hoog; [`Glas`] kan het geheel groter of kleiner zetten.
pub const BREED: f32 = 2.9;
pub const HOOG: f32 = 1.0;
/// De baan bovenaan het glas met de kop.
pub const KOPBAAN: f32 = 0.13;
/// Waar de staven staan, en hoe hoog de hoogste is.
pub const VOET: f32 = 0.155;
const HOOGSTE: f32 = 0.47;
const LAAGSTE: f32 = 0.035;
/// Zo hoog is de baan met de zetels en het verschil boven een staaf.
const GETALBAAN: f32 = 0.245;
/// Bij winst en verlies: tussen deze hoogtes hangen de staven, met één getal erboven of eronder.
const VERSCHIL_LAAG: f32 = 0.29;
const VERSCHIL_HOOG: f32 = 0.73;
const VERSCHILBAAN: f32 = 0.13;
/// Hoe dik de staven zijn, en hoe ver de tekst voor het glas ligt.
const DIEP: f32 = 0.045;
pub const TEKST_Z: f32 = 0.055;
/// Een Provincie op de vloer is een groepje van zoveel streepjes: twaalf keer vijf, zoals de minuten van een klok.
const PER_PROVINCIE: usize = 5;

/// De plek van staaf `i` op het glas: het midden, de breedte van zijn vak, van de staaf en de straal van het logo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vak {
    pub x: f32,
    pub breed: f32,
    pub staaf: f32,
    pub logo: f32,
}

pub fn vakken(n: usize) -> impl Iterator<Item = Vak> {
    let breed = ((BREED - 0.2) / n.max(1) as f32).min(0.44);
    let links = -breed * (n as f32 - 1.0) / 2.0;
    (0..n).map(move |i| Vak { x: links + breed * i as f32, breed, staaf: (breed * 0.58).min(0.21), logo: (breed * 0.42).min(0.084) })
}

/// Hoe hoog elke staaf van een uitslag is.
pub fn hoogtes(staven: &[Staaf]) -> Vec<f32> {
    let meeste = staven.iter().map(|s| s.zetels).max().unwrap_or(1).max(1);
    staven.iter().map(|s| (HOOGSTE * f32::from(s.zetels) / f32::from(meeste)).max(LAAGSTE)).collect()
}

/// De nullijn bij winst en verlies, en hoe hoog elke staaf is: onder nul hangt hij naar beneden.
pub fn verschillen(staven: &[Staaf]) -> (f32, Vec<f32>) {
    let v: Vec<f32> = staven.iter().map(|s| s.verschil.unwrap_or(0) as f32).collect();
    let (meest, minst) = v.iter().fold((0.0f32, 0.0f32), |(a, b), v| (a.max(*v), b.min(*v)));
    let per_zetel = (VERSCHIL_HOOG - VERSCHIL_LAAG) / (meest - minst).max(1.0);
    // zonder verliezers staan de staven op de onderste lijn
    let nul = if minst == 0.0 { VOET + 0.03 } else { VERSCHIL_LAAG - minst * per_zetel };
    (nul, v.into_iter().map(|v| v * per_zetel).collect())
}

/// Een stoel in de halve cirkel: de plek van het midden, van links naar rechts.
pub fn boog(aantal: usize) -> Vec<Vec2> {
    const RIJEN: [f32; 5] = [0.345, 0.455, 0.565, 0.675, 0.785];
    let som: f32 = RIJEN.iter().sum();
    let mut plekken: Vec<(f32, f32)> = Vec::new();
    let mut nog = aantal;
    for (i, r) in RIJEN.iter().enumerate() {
        let n = if i + 1 == RIJEN.len() { nog } else { ((aantal as f32 * r / som).round() as usize).min(nog) };
        nog -= n;
        plekken.extend((0..n).map(|k| (std::f32::consts::PI * (1.0 - k as f32 / (n.max(2) - 1) as f32), *r)));
    }
    plekken.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.total_cmp(&b.1)));
    plekken.into_iter().map(|(hoek, r)| Vec2::new(hoek.cos() * r, BOOG_Y + hoek.sin() * r)).collect()
}
pub const BOOG_Y: f32 = 0.10;
const STOEL: f32 = 0.043;

/// Het midden van ruit `i` van `n` bij het Kabinet, en de straal. Rechts blijft ruimte voor wat er ontbreekt.
pub fn ruiten(n: usize) -> impl Iterator<Item = (Vec2, f32)> {
    let stap = (1.86 / n.max(1) as f32).min(0.62);
    let r = (stap * 0.36).min(0.215);
    let links = -BREED / 2.0 + 1.03 - stap * (n as f32 - 1.0) / 2.0;
    (0..n).map(move |i| (Vec2::new(links + stap * i as f32, 0.76), r))
}

/// De kolommen bij "Grootste partij": het midden van de kolom, haar breedte en de straal van de ruit.
pub fn kolommen(n: usize) -> impl Iterator<Item = (f32, f32, f32)> {
    let breed = BREED / n.max(1) as f32;
    (0..n).map(move |i| (-BREED / 2.0 + breed * (i as f32 + 0.5), breed, (breed * 0.19).min(0.27)))
}

/// De tegels van de Provincies: het midden, en de maat.
pub fn tegels() -> (Vec<Vec2>, Vec2) {
    let maat = Vec2::new(0.435, 0.36);
    let plekken = (0..12).map(|i| Vec2::new(-BREED / 2.0 + 0.265 + (i % 6) as f32 * 0.474, if i < 6 { 0.73 } else { 0.27 })).collect();
    (plekken, maat)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Soort {
    /// Staat op zijn voet, met het midden op 0.
    Blok,
    /// Een plat rondje en een ruit, om hun midden, met de voorkant naar de camera.
    Schijf,
    Ruit,
    /// Een streepje op de vloer: donkere zijkanten en een lichte bovenkant.
    Streepje,
    /// Het licht van een streepje op de vloer.
    Gloed,
}

/// Een vorm op zijn plek, met hoeveel seconden na het begin hij komt.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stuk {
    pub soort: Soort,
    pub plek: Transform,
    pub kleur: Kleur,
    pub na: f32,
    pub groeit: Groeit,
}

impl Stuk {
    /// Waar hij staat als hij voor `deel` (0 tot 1) gegroeid is.
    pub fn op(&self, plek: Transform, deel: f32) -> Transform {
        let d = deel.max(0.001);
        let groei = match self.groeit {
            Groeit::Omhoog => Vec3::new(1.0, d, 1.0),
            Groeit::Opzij => Vec3::new(d, 1.0, 1.0),
            Groeit::NaarVoren => Vec3::new(1.0, 1.0, d),
            Groeit::Heel => Vec3::splat(d),
        };
        plek.with_scale(plek.scale * groei)
    }
}

/// Een stuk van de tekst op het glas: links, onder, rechts en boven. Hoort hij bij een staaf, dan rijdt hij op
/// de top daarvan mee omhoog.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strook {
    pub vak: [f32; 4],
    pub staaf: Option<usize>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Opstelling {
    pub stukken: Vec<Stuk>,
    pub stroken: Vec<Strook>,
}

/// Het lijntje van de rand en van het raster, en het wit van de nullijn.
const RAND: Kleur = Kleur { r: 0xb4, g: 0xb6, b: 0xdc };
const RASTER: Kleur = Kleur { r: 0x6d, g: 0x6b, b: 0x92 };
const WIT: Kleur = Kleur { r: 255, g: 255, b: 255 };
/// Een streepje dat uit is.
const UIT: Kleur = Kleur { r: 0x2b, g: 0x36, b: 0x66 };

impl Glas {
    /// Van het ontwerp naar de studio: 0 is het midden van de voet van het glas.
    pub fn plek(&self, vloer: f32) -> Transform {
        Transform::from_xyz(self.x, vloer, self.z).with_scale(Vec3::new(self.breedte / BREED, self.hoogte / HOOG, self.breedte / BREED))
    }
}

fn lijn(x: [f32; 2], y: [f32; 2], z: f32, kleur: Kleur, na: f32) -> Stuk {
    let plek = Transform::from_xyz((x[0] + x[1]) / 2.0, y[0], z).with_scale(Vec3::new(x[1] - x[0], y[1] - y[0], 0.004));
    Stuk { soort: Soort::Blok, plek, kleur, na, groeit: Groeit::Opzij }
}

/// Alle vormen op het glas en op de vloer. De vormen op het glas staan in de ruimte van [`Glas::plek`],
/// die op de vloer in de studio; het getal zegt vanaf welke.
pub fn opstelling(p: &Podiumbeeld, i: &Indeling) -> (Opstelling, usize) {
    let mut uit = Opstelling::default();
    let (b, h) = (BREED / 2.0, HOOG);
    let s = &mut uit.stukken;
    // de rand van het glas, met het meeste licht op de bovenkant
    s.push(lijn([-b, b], [h - 0.006, h], 0.002, WIT, 0.0));
    s.push(lijn([-b, b], [0.0, 0.004], 0.002, RAND, 0.0));
    s.push(lijn([-b, -b + 0.004], [0.0, h], 0.002, RAND, 0.0));
    s.push(lijn([b - 0.004, b], [0.0, h], 0.002, RAND, 0.0));
    let staaf = |vak: &Vak, y: f32, hoog: f32, kleur, n: usize| Stuk {
        soort: Soort::Blok,
        plek: Transform::from_xyz(vak.x, y, 0.004 + DIEP / 2.0).with_scale(Vec3::new(vak.staaf, hoog, DIEP)),
        kleur,
        na: 0.15 + n as f32 * 0.07,
        groeit: Groeit::Omhoog,
    };
    let kopbaan = Strook { vak: [-b, h - KOPBAAN, b, h], staaf: None };
    match &p.bord {
        Bord::Leeg => {}
        Bord::Staven(staven) => {
            for n in 0..5 {
                let y = VOET + n as f32 * HOOGSTE / 4.0;
                s.push(lijn([-b + 0.06, b - 0.06], [y, y + 0.003], 0.0015, if n == 0 { WIT } else { RASTER }, 0.0));
            }
            uit.stroken.extend([kopbaan, Strook { vak: [-b, 0.0, b, VOET + 0.056], staaf: None }]);
            for (n, ((vak, hoog), st)) in vakken(staven.len()).zip(hoogtes(staven)).zip(staven).enumerate() {
                let top = VOET + hoog;
                let onder = top.max(VOET + 0.056);
                uit.stroken.push(Strook { vak: [vak.x - vak.breed / 2.0, onder, vak.x + vak.breed / 2.0, top + GETALBAAN], staaf: Some(s.len()) });
                s.push(staaf(&vak, VOET, hoog, st.wie.kleur(), n));
            }
        }
        Bord::Verschil(staven) => {
            let (nul, hoogtes) = verschillen(staven);
            s.push(lijn([-b + 0.06, b - 0.06], [nul - 0.002, nul + 0.002], 0.0015, WIT, 0.0));
            uit.stroken.extend([kopbaan, Strook { vak: [-b, 0.0, b, VOET + 0.004], staaf: None }]);
            for (n, ((vak, hoog), st)) in vakken(staven.len()).zip(hoogtes).zip(staven).enumerate() {
                let (onder, boven) = if hoog >= 0.0 { (nul + hoog, nul + hoog + VERSCHILBAAN) } else { (nul + hoog - VERSCHILBAAN, nul + hoog) };
                uit.stroken.push(Strook { vak: [vak.x - vak.breed / 2.0, onder, vak.x + vak.breed / 2.0, boven], staaf: Some(s.len()) });
                s.push(staaf(&vak, nul, hoog, st.wie.kleur(), n));
            }
        }
        Bord::Boog { stoelen, .. } => {
            uit.stroken.push(Strook { vak: [-b, 0.0, b, h], staaf: None });
            let n = stoelen.len().max(1) as f32;
            s.extend(boog(stoelen.len()).into_iter().zip(stoelen).enumerate().map(|(i, (p, kleur))| Stuk {
                soort: Soort::Schijf,
                plek: Transform::from_translation(p.extend(0.006)).with_scale(Vec3::new(STOEL, STOEL, 0.03)),
                kleur: *kleur,
                // van links naar rechts, zoals de Opbouw
                na: 0.1 + 0.9 * i as f32 / n,
                groeit: Groeit::Heel,
            }));
        }
        Bord::Ruiten { partijen, .. } => {
            uit.stroken.push(Strook { vak: [-b, 0.0, b, h], staaf: None });
            for (n, ((p, r), regel)) in ruiten(partijen.len()).zip(partijen).enumerate() {
                s.push(ruit(p, r, regel.partij.kleur.parse().unwrap_or(gedeeld::sjabloon::GRIJS), n));
            }
        }
        Bord::Winnaars(kolom) => {
            uit.stroken.push(Strook { vak: [-b, 0.0, b, h], staaf: None });
            for (n, ((x, breed, r), (partij, _))) in kolommen(kolom.len()).zip(kolom).enumerate() {
                s.push(ruit(Vec2::new(x - breed * 0.18, 0.62), r, partij.kleur.parse().unwrap_or(gedeeld::sjabloon::GRIJS), n));
            }
        }
        Bord::Binnen(provincies) => {
            uit.stroken.push(Strook { vak: [-b, 0.0, b, h], staaf: None });
            let (plekken, maat) = tegels();
            for (n, (p, (_, er))) in plekken.into_iter().zip(provincies).enumerate() {
                s.push(Stuk {
                    soort: Soort::Blok,
                    plek: Transform::from_xyz(p.x, p.y - maat.y / 2.0, 0.02).with_scale(Vec3::new(maat.x, maat.y, if *er { 0.035 } else { 0.01 })),
                    kleur: if *er { TEGEL_AAN } else { TEGEL_UIT },
                    na: 0.1 + n as f32 * 0.05,
                    groeit: Groeit::Omhoog,
                });
            }
        }
    }
    let op_vloer = uit.stukken.len();
    i.ring.leg(p, &mut uit.stukken);
    (uit, op_vloer)
}

/// Een tegel van een Provincie die binnen is, en van een die nog komt.
pub const TEGEL_AAN: Kleur = Kleur { r: 0x96, g: 0xdc, b: 0xfc };
const TEGEL_UIT: Kleur = Kleur { r: 0x33, g: 0x3a, b: 0x6b };

fn ruit(p: Vec2, r: f32, kleur: Kleur, n: usize) -> Stuk {
    let plek = Transform::from_translation(p.extend(0.006)).with_scale(Vec3::new(r, r, 0.04));
    Stuk { soort: Soort::Ruit, plek, kleur, na: 0.1 + n as f32 * 0.15, groeit: Groeit::Heel }
}

impl Ring {
    /// De plek en de draai van een streepje op `deel` (0 tot 1) van de boog, met het midden `r` van het podium.
    fn plek(&self, deel: f32, r: f32) -> Transform {
        let hoek = (deel - 0.5) * self.boog.to_radians();
        // het streepje loopt langs z, van het podium af
        Transform::from_xyz(hoek.sin() * r, 0.0, hoek.cos() * r).with_rotation(Quat::from_rotation_y(hoek))
    }

    fn leg(&self, p: &Podiumbeeld, uit: &mut Vec<Stuk>) {
        let provincies = p.ring.len() == gedeeld::onderdeel::Onderdeel::PROVINCIES.len();
        let per = if provincies { PER_PROVINCIE } else { 1 };
        // tussen twee Provincies valt een streepje weg
        let vakken = p.ring.len() * (per + usize::from(provincies));
        if vakken == 0 {
            return;
        }
        let r = self.straal + self.lengte / 2.0;
        let breed = self.boog.to_radians() * r / vakken as f32 * self.dicht;
        for (n, kleur) in p.ring.iter().enumerate() {
            for k in 0..per {
                let vak = n * (per + usize::from(provincies)) + k;
                let begin = if provincies { 1.0 } else { 0.5 };
                let deel = (vak as f32 + begin) / vakken as f32;
                let plek = self.plek(deel, r);
                let na = 0.2 + 1.1 * deel;
                uit.push(Stuk {
                    soort: Soort::Streepje,
                    plek: plek.with_scale(Vec3::new(breed, self.hoogte, self.lengte)),
                    kleur: kleur.unwrap_or(UIT),
                    na,
                    groeit: Groeit::Omhoog,
                });
                if let Some(kleur) = kleur {
                    let mut licht = plek.with_scale(Vec3::new(breed * 5.0, 1.0, self.lengte * 2.2));
                    licht.translation.y = 0.004;
                    uit.push(Stuk { soort: Soort::Gloed, plek: licht, kleur: *kleur, na, groeit: Groeit::Heel });
                }
            }
        }
        if let Some(grens) = p.grens.filter(|_| !provincies) {
            // de Meerderheid ligt vóór haar eerste Zetel
            let deel = f32::from(grens.saturating_sub(1)) / vakken as f32;
            let lengte = self.lengte * 1.7;
            uit.push(Stuk {
                soort: Soort::Streepje,
                plek: self.plek(deel, self.straal + lengte / 2.0).with_scale(Vec3::new(0.035, self.hoogte * 2.2, lengte)),
                kleur: GRENS,
                na: 1.3,
                groeit: Groeit::Omhoog,
            });
        }
    }
}

/// Het Accent van het programma, voor de grens van de Meerderheid.
const GRENS: Kleur = Kleur { r: 0xee, g: 0x80, b: 0x0c };

/// Een vlak met een stuk van een beeld erop, vanaf linksonder tegen de klok in. `uv` is links, boven, rechts, onder.
/// `dekking` is hoe dicht het beeld links en rechts is.
pub fn vlak([x0, y0, x1, y1]: [f32; 4], [links, boven, rechts, onder]: [f32; 4], [l, r]: [f32; 2]) -> Mesh {
    let mut m = Vormer::default();
    m.vlak([[x0, y0, 0.0], [x1, y0, 0.0], [x1, y1, 0.0], [x0, y1, 0.0]], [1.0; 4]);
    m.licht = [l, r, r, l].map(|d| [d; 4]).to_vec();
    m.mesh().with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[links, onder], [rechts, onder], [rechts, boven], [links, boven]])
}

/// Een kubus van 0 tot 1 met vaste schaduw, zodat een blok zonder lampen toch diepte heeft.
pub fn kubus() -> Mesh {
    doos([0.0, 0.0], [0.94, 1.0], 0.8, 0.52, 0.35)
}

/// De vorm van elk soort stuk, met zijn eigen licht: 1 is de volle kleur.
pub fn vorm(soort: Soort) -> Mesh {
    match soort {
        Soort::Blok => doos([-0.5, -0.5], [0.90, 1.04], 0.82, 0.5, 0.35),
        Soort::Streepje => doos([-0.5, -0.5], [0.01, 0.05], 1.0, 0.03, 0.01),
        Soort::Schijf => prisma(36),
        Soort::Ruit => prisma(4),
        Soort::Gloed => Plane3d::default().mesh().size(1.0, 1.0).build(),
    }
}

/// Een blok van 1 bij 1 bij 1 vanaf deze x en z, op zijn voet. `voor` is het licht onder en boven op de voorkant.
fn doos([x, z]: [f32; 2], voor: [f32; 2], boven: f32, zij: f32, onder: f32) -> Mesh {
    let (a, b, c, d) = (x, x + 1.0, z, z + 1.0);
    let mut m = Vormer::default();
    m.vlak([[a, 0.0, d], [b, 0.0, d], [b, 1.0, d], [a, 1.0, d]], [voor[0], voor[0], voor[1], voor[1]]);
    m.vlak([[a, 1.0, d], [b, 1.0, d], [b, 1.0, c], [a, 1.0, c]], [boven; 4]);
    m.vlak([[b, 0.0, d], [b, 0.0, c], [b, 1.0, c], [b, 1.0, d]], [zij; 4]);
    m.vlak([[a, 0.0, c], [a, 0.0, d], [a, 1.0, d], [a, 1.0, c]], [zij; 4]);
    m.vlak([[b, 0.0, c], [a, 0.0, c], [a, 1.0, c], [b, 1.0, c]], [zij; 4]);
    m.vlak([[a, 0.0, c], [b, 0.0, c], [b, 0.0, d], [a, 0.0, d]], [onder; 4]);
    m.mesh()
}

/// Een plat prisma met straal 1 om 0, de eerste hoek boven, van z 0 tot 1.
fn prisma(n: usize) -> Mesh {
    let hoek = |i: usize| {
        let a = FRAC_PI_2 + TAU * i as f32 / n as f32;
        [a.cos(), a.sin()]
    };
    let mut m = Vormer::default();
    for i in 0..n {
        let ([x0, y0], [x1, y1]) = (hoek(i), hoek(i + 1));
        // van boven valt er meer licht op
        let licht = |y: f32| 0.96 + 0.06 * y;
        m.vlak([[0.0, 0.0, 1.0], [x0, y0, 1.0], [x1, y1, 1.0], [0.0, 0.0, 1.0]], [licht(0.0), licht(y0), licht(y1), licht(0.0)]);
        let zij = 0.5 + 0.22 * (y0 + y1) / 2.0;
        m.vlak([[x0, y0, 1.0], [x0, y0, 0.0], [x1, y1, 0.0], [x1, y1, 1.0]], [zij; 4]);
    }
    m.mesh()
}

#[derive(Default)]
struct Vormer {
    plek: Vec<[f32; 3]>,
    licht: Vec<[f32; 4]>,
    index: Vec<u32>,
}

impl Vormer {
    fn vlak(&mut self, p: [[f32; 3]; 4], licht: [f32; 4]) {
        let n = self.plek.len() as u32;
        self.plek.extend(p);
        self.licht.extend(licht.map(|l| [l, l, l, 1.0]));
        self.index.extend([n, n + 1, n + 2, n, n + 2, n + 3]);
    }

    fn mesh(self) -> Mesh {
        let normaal = vec![[0.0, 1.0, 0.0]; self.plek.len()];
        let uv = vec![[0.0, 0.0]; self.plek.len()];
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.plek)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normaal)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.licht)
            .with_inserted_indices(Indices::U32(self.index))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gedeeld::cijfers::Partij;
    use gedeeld::podiumbeeld::Wie;

    fn staven(v: &[(u16, i32)]) -> Vec<Staaf> {
        v.iter().map(|&(zetels, v)| Staaf { wie: Wie::Partij(Partij::default()), zetels, verschil: Some(v) }).collect()
    }

    /// Hoe hoog een punt vóór de tafel uitkomt op de rand van het tafelblad, gezien vanaf een camera.
    fn op_de_tafelrand(oog: Vec3, p: Vec3) -> f32 {
        let tafel_z = 0.83;
        oog.y + (p.y - oog.y) * (oog.z - tafel_z) / (oog.z - p.z)
    }

    #[test]
    fn niets_op_het_podium_komt_voor_het_tafelblad() {
        let i = Indeling::default();
        // de podiumcamera's van het Studiopakket, en een tafelblad van 1,25 meter
        for oog in [Vec3::new(1.364, 1.565, 5.45), Vec3::new(-1.058, 1.496, 4.3), Vec3::new(-1.43, 1.44, 6.49)] {
            let top = i.vloer + i.glas.hoogte;
            assert!(op_de_tafelrand(oog, Vec3::new(0.0, top, i.glas.z)) < 1.25, "{oog}: {}", op_de_tafelrand(oog, Vec3::new(0.0, top, i.glas.z)));
        }
    }

    #[test]
    fn elke_vorm_en_elke_tekst_blijft_op_het_glas() {
        let i = Indeling::default();
        let partijen = |n: usize| vec![gedeeld::ar::Paneelregel { partij: Partij::default(), getal: 3, tekst: "3".into() }; n];
        let balk = gedeeld::ar::Paneelbalk { zetels: 24, drempel: 38, alle: 75 };
        let borden = (1..=gedeeld::podiumbeeld::STAVEN).flat_map(|n| {
            let v: Vec<(u16, i32)> = (0..n).map(|k| ((20 - k) as u16, 6 - k as i32 * 2)).collect();
            [Bord::Staven(staven(&v)), Bord::Verschil(staven(&v)), Bord::Ruiten { partijen: partijen(n.min(6)), balk }, Bord::Winnaars(vec![(Partij::default(), vec![]); n.min(4)])]
        });
        let kamer = Bord::Boog { stoelen: vec![WIT; 75], partijen: partijen(14) };
        let binnen = Bord::Binnen(gedeeld::onderdeel::Onderdeel::PROVINCIES.map(|o| (o, true)).to_vec());
        for bord in borden.chain([kamer, binnen]) {
            let (o, vloer) = opstelling(&Podiumbeeld { bord: bord.clone(), ..default() }, &i);
            assert_eq!(vloer, o.stukken.len());
            for s in &o.stukken {
                let hoeken: &[Vec3] = match s.soort {
                    Soort::Blok => &[Vec3::new(-0.5, 0.0, 0.5), Vec3::new(0.5, 1.0, 0.5)],
                    _ => &[Vec3::NEG_X, Vec3::X, Vec3::NEG_Y, Vec3::Y],
                };
                for p in hoeken.iter().map(|p| s.plek.transform_point(*p)) {
                    assert!(p.x.abs() <= BREED / 2.0 + 1e-3 && (-1e-3..=HOOG + 1e-3).contains(&p.y) && p.z < TEKST_Z, "{bord:?}: {p}");
                }
            }
            for s in &o.stroken {
                assert!(s.vak[0] >= -BREED / 2.0 - 1e-3 && s.vak[2] <= BREED / 2.0 + 1e-3, "{bord:?}: {:?}", s.vak);
                assert!(s.vak[1] >= -1e-3 && s.vak[3] <= HOOG + 1e-3 && s.vak[1] < s.vak[3], "{bord:?}: {:?}", s.vak);
                // het getal van een staaf komt niet door de kop of door de logo's
                assert!(s.staaf.is_none() || (s.vak[3] <= HOOG - KOPBAAN + 1e-3 && s.vak[1] >= VOET - 1e-3), "{bord:?}: {:?}", s.vak);
            }
        }
    }

    #[test]
    fn winst_staat_boven_de_nullijn_en_verlies_eronder() {
        let (nul, h) = verschillen(&staven(&[(12, 4), (8, 1), (3, -2)]));
        assert!(h[0] > h[1] && h[1] > 0.0 && h[2] < 0.0);
        assert!((h[0] / h[2] + 2.0).abs() < 1e-4, "per Zetel even hoog");
        assert!(nul + h[2] >= VERSCHIL_LAAG - 1e-4 && nul + h[0] <= VERSCHIL_HOOG + 1e-4);
    }

    #[test]
    fn de_halve_cirkel_loopt_van_links_naar_rechts_zonder_overlap() {
        let b = boog(75);
        assert_eq!(b.len(), 75);
        assert!(b[0].x < -0.3 && b[74].x > 0.3);
        for (i, p) in b.iter().enumerate() {
            for q in &b[i + 1..] {
                assert!(p.distance(*q) > 2.0 * STOEL, "{p} {q}");
            }
        }
    }

    #[test]
    fn de_streepjes_liggen_naast_het_podium_en_de_grens_voor_zetel_38() {
        let i = Indeling::default();
        let beeld = Podiumbeeld { ring: vec![Some(WIT); 75], grens: Some(38), ..default() };
        let (o, vloer) = opstelling(&beeld, &i);
        let ring = &o.stukken[vloer..];
        let hoek = |s: &Stuk| s.plek.translation.x.atan2(s.plek.translation.z);
        let streepjes: Vec<&Stuk> = ring.iter().filter(|s| s.soort == Soort::Streepje).collect();
        assert_eq!(streepjes.len(), 76);
        for s in &streepjes {
            // het podium is 2,29 meter
            assert!(s.plek.translation.xz().length() - s.plek.scale.z / 2.0 > 2.29);
        }
        assert!(streepjes[..75].windows(2).all(|s| hoek(s[0]) < hoek(s[1])), "van links naar rechts");
        assert!(hoek(streepjes[36]) < hoek(streepjes[75]) && hoek(streepjes[75]) < hoek(streepjes[37]));
        // twaalf Provincies zijn samen zestig streepjes
        let (o, vloer) = opstelling(&Podiumbeeld { ring: vec![None; 12], ..default() }, &i);
        assert_eq!(o.stukken.len() - vloer, 60);
    }

    #[test]
    fn een_tikfout_in_het_bestand_laat_de_graphic_staan() {
        let map = tempfile::tempdir().unwrap();
        let schrijf = |t: &str, s: u64| {
            let pad = map.path().join("podium.json");
            std::fs::write(&pad, t).unwrap();
            std::fs::File::options().write(true).open(pad).unwrap().set_modified(SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(s)).unwrap();
        };
        schrijf(r#"{"glas": {"z": 1.7}}"#, 1);
        let mut b = Bestand::open(map.path());
        assert_eq!((b.indeling.glas.z, b.indeling.glas.breedte), (1.7, BREED));
        let versie = b.versie;
        schrijf(r#"{"glas": {"z": 1.8"#, 2);
        b.ververs(1.0);
        assert_eq!((b.indeling.glas.z, b.versie), (1.7, versie));
        schrijf(r#"{"glas": {"z": 1.8}}"#, 3);
        b.ververs(1.0);
        assert_eq!((b.indeling.glas.z, b.versie), (1.8, versie + 1));
    }
}

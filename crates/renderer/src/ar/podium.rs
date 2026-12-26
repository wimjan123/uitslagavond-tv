//! Het Podiumbeeld ([`gedeeld::podiumbeeld`]) in de studio: matglas met de cijfers vóór de tafel, en op de vloer om
//! het ronde podium de klokstreepjes van het programma. Alles blijft onder het tafelblad, zodat je iedereen
//! aan tafel ziet.
//!
//! Hier staat wáár alles komt. De tekst op het glas tekent [`super::bord`], op dezelfde plekken.
//!
//! De maten staan in `podium.json` in het Studiopakket. De Renderer leest dat bestand opnieuw zodra het
//! verandert, dus je kunt het verschuiven terwijl het in beeld staat.

use std::f32::consts::{FRAC_PI_2, PI};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use gedeeld::Kleur;
use gedeeld::kaart::{DIKTE, indeling, naar_kaart};
use gedeeld::onderdeel::Onderdeel;
use gedeeld::podiumbeeld::{Bord, GELIJK, Kaarttekst, Land, Podiumbeeld, STIL, Staaf, WACHT};
use gedeeld::sjabloon::GRIJS;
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
/// Zoveel pixels van het tekstbeeld gaan er in een meter glas. De indeling hieronder is in die pixels, vanaf
/// linksboven, zodat de vormen en de tekst van [`super::bord`] vanzelf op dezelfde plek staan.
pub const PPM: f32 = 720.0;
/// Het glas in pixels.
pub const B: f32 = BREED * PPM;
pub const H: f32 = HOOG * PPM;
/// Hoe dik de vormen zijn, en hoe ver de tekst voor het glas ligt.
const DIEP: f32 = 0.045;
const TEGELDIEP: f32 = 0.03;
pub const TEKST_Z: f32 = 0.055;
/// Een Provincie op de vloer is een groepje van zoveel streepjes: twaalf keer vijf, zoals de minuten van een klok.
const PER_PROVINCIE: usize = 5;

/// Van pixels naar meters op het glas, met 0 in het midden van de voet.
fn meter(x: f32, y: f32) -> Vec2 {
    Vec2::new(x / PPM - BREED / 2.0, HOOG - y / PPM)
}

/// Een staaf met zijn logo eronder: het midden, de breedte, waar hij begint en hoe hoog hij is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Staafplek {
    pub x: f32,
    pub vak: f32,
    pub breed: f32,
    pub voet: f32,
    pub hoog: f32,
    /// Het logo: het midden van zijn hoogte en zijn straal.
    pub logo: [f32; 2],
    /// Hoe groot het getal erboven is.
    pub maat: f32,
}

/// De staven, over de hele breedte of links van de kleinere Partijen.
pub fn staafplekken(staven: &[Staaf], met_rest: bool) -> Vec<Staafplek> {
    let b = if met_rest { B * DEEL_STAVEN } else { B };
    let n = staven.len().max(1) as f32;
    let vak = ((b - 56.0) / n).min(300.0);
    let r = (vak * 0.47).min(120.0);
    let y = H - 22.0 - r;
    let voet = y - r + 6.0;
    let maat = (vak * 0.8).min(118.0);
    let meeste = staven.iter().map(|s| s.zetels).max().unwrap_or(1).max(1);
    let per_zetel = (voet - 34.0 - maat) / f32::from(meeste);
    let links = b / 2.0 - vak * (n - 1.0) / 2.0;
    staven
        .iter()
        .enumerate()
        .map(|(i, s)| Staafplek { x: links + vak * i as f32, vak, breed: (vak * 0.70).min(170.0), voet, hoog: f32::from(s.zetels) * per_zetel, logo: [y, r], maat })
        .collect()
}
/// Welk deel van het glas de staven krijgen als er nog kleinere Partijen naast staan.
pub const DEEL_STAVEN: f32 = 0.53;

/// De halve cirkel van de Eerste Kamer: het midden, en de straal buiten en binnen.
pub const BOOG: [f32; 4] = [B / 2.0, 694.0, 650.0, 235.0];

/// De balk van het Kabinet: links, boven, breed en hoog. Hij loopt tot de Meerderheid, of verder als er meer Zetels zijn.
pub const BALK: [f32; 4] = [70.0, 226.0, 1940.0, 276.0];

/// Waar op de balk zoveel Zetels liggen.
pub fn op_balk(zetels: u16, som: u16, drempel: u16) -> f32 {
    BALK[0] + BALK[2] * f32::from(zetels) / f32::from(som.max(drempel).max(1))
}

/// De tegels bij "Grootste partij" (links, boven, breed, hoog) en het vak van de kaart (het midden, breed, hoog). De
/// grootste Partij staat links van de kaart en de andere rechts onder elkaar. Staat het ergens gelijk, dan komt dat
/// onder de kaart op [`strook`].
pub fn tegels(partijen: &[u16], met_strook: bool) -> (Vec<[f32; 4]>, [f32; 4]) {
    let gelijk = partijen.len() > 2 && partijen[0] == partijen[1];
    let links = if gelijk { 2 } else { 1 }.min(partijen.len());
    let breed = match partijen {
        [_] => 1000.0,
        [a, b, ..] if a == b => 674.0,
        _ => 760.0,
    };
    let x = if partijen.len() == 1 { 1540.0 } else { 40.0 + breed + 330.0 };
    let kaart = if met_strook { [x, 300.0, 620.0, 550.0] } else { [x, H / 2.0, 620.0, 672.0] };
    let kolom = |n: usize, x: f32, b: f32| {
        let hoog = (640.0 - 24.0 * (n.max(1) as f32 - 1.0)) / n.max(1) as f32;
        (0..n).map(move |i| [x, 40.0 + i as f32 * (hoog + 24.0), b, hoog])
    };
    let rechts = 1348.0 - breed;
    (kolom(links, 40.0, breed).chain(kolom(partijen.len() - links, B - 40.0 - rechts, rechts)).collect(), kaart)
}

/// De strook onder de kaart: links, boven, breed en hoog.
pub fn strook([x, ..]: [f32; 4]) -> [f32; 4] {
    [x - 300.0, 588.0, 600.0, 92.0]
}

/// Het vak van de kaart als er tekst naast staat: het midden, de breedte en de hoogte.
pub const KAART: [f32; 4] = [430.0, H / 2.0, 640.0, 668.0];

/// Het vak van de kaart bij deze tekst: zonder namen staat het land in het midden.
pub fn kaartvak(tekst: &Kaarttekst) -> [f32; 4] {
    match tekst {
        Kaarttekst::Namen { namen, .. } if namen.is_empty() => [B / 2.0, KAART[1], KAART[2], KAART[3]],
        _ => KAART,
    }
}

/// Het vak van de kaart op het glas, in meters: daar vliegt het land vandaan naar volledig beeld.
pub fn landvak(bord: &Bord) -> Option<[f32; 4]> {
    let [x, y, b, h] = match bord {
        Bord::Winnaars { partijen, gelijk, .. } => tegels(&partijen.iter().map(|p| p.1).collect::<Vec<_>>(), *gelijk > 0).1,
        Bord::Kaart { tekst, .. } => kaartvak(tekst),
        _ => return None,
    };
    let m = meter(x, y);
    Some([m.x, m.y, b / PPM, h / PPM])
}

/// Hoe het land in een vak past: het midden op de Kaart in km, en meter per km.
fn passend([_, _, b, h]: [f32; 4]) -> (Vec3, f32) {
    let bbox = indeling().bbox;
    let ([x0, z1], [x1, z0]) = (naar_kaart([bbox[0], bbox[1]]), naar_kaart([bbox[2], bbox[3]]));
    (Vec3::new((x0 + x1) / 2.0, 0.0, (z0 + z1) / 2.0), (b / (x1 - x0)).min(h / (z1 - z0)))
}

/// Waar een Provincie op de kaart in dit vak ligt, in pixels: daar begint de lijn naar haar naam.
pub fn punt_op_kaart(o: Onderdeel, vak: [f32; 4]) -> Vec2 {
    let (midden, schaal) = passend(vak);
    let [x, z] = indeling().provincies.iter().find(|p| p.code == o).map_or([midden.x, midden.z], |p| naar_kaart(p.labelpunt));
    Vec2::new(vak[0] + (x - midden.x) * schaal, vak[1] + (z - midden.z) * schaal)
}

/// De kaart op het glas. Provincies die meedoen, komen naar voren uit de rest van het land.
fn kaart(uit: &mut Vec<Stuk>, land: &Land, [x, y, b, h]: [f32; 4]) {
    let (midden, schaal) = passend([x, y, b / PPM, h / PPM]);
    let r = Quat::from_rotation_x(FRAC_PI_2);
    let hier = meter(x, y).extend(0.003) - r * (midden * schaal);
    for (i, (o, kleur)) in land.iter().enumerate() {
        let mee = *kleur != STIL && *kleur != WACHT;
        let dik = if mee { TEGELDIEP } else { 0.006 };
        let plek = Transform { translation: hier, rotation: r, scale: Vec3::new(schaal, dik / DIKTE, schaal) };
        let na = if mee { 0.35 + i as f32 * 0.04 } else { 0.1 };
        for (deel, kleur) in [(Landdeel::Vlak, *kleur), (Landdeel::Zij, *kleur), (Landdeel::Rand, WIT)] {
            uit.push(Stuk { soort: Soort::Land(*o, deel), plek, kleur, na, groeit: Groeit::Omhoog });
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Landdeel {
    Vlak,
    Zij,
    Rand,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Soort {
    /// Staat op zijn voet, met het midden op 0.
    Blok,
    /// Een stuk van een halve cirkel met straal 1: van en tot welke Zetel, en van hoeveel.
    Wig(u16, u16, u16),
    /// De vorm van een Provincie, uit de Kaart.
    Land(Onderdeel, Landdeel),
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

/// Het lijntje van de rand, en het wit van de bovenkant en de grenzen.
const RAND: Kleur = Kleur { r: 0xb4, g: 0xb6, b: 0xdc };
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
    // een blok op het glas: links, boven, breed en hoog in pixels
    let blok = |[x, y, b, h]: [f32; 4], diep: f32, kleur: Kleur, na: f32, groeit: Groeit| {
        let voet = meter(x + b / 2.0, y + h).extend(0.004 + diep / 2.0);
        Stuk { soort: Soort::Blok, plek: Transform::from_translation(voet).with_scale(Vec3::new(b / PPM, h / PPM, diep)), kleur, na, groeit }
    };
    if p.bord != Bord::Leeg {
        uit.stroken.push(Strook { vak: [-b, 0.0, b, h], staaf: None });
    }
    match &p.bord {
        Bord::Leeg => {}
        Bord::Staven { staven, rest } => {
            // de getallen rijden op hun staaf mee omhoog; de logo's staan stil
            uit.stroken.clear();
            for (n, (v, st)) in staafplekken(staven, !rest.is_empty()).into_iter().zip(staven).enumerate() {
                let grens = meter(0.0, v.logo[0] - v.logo[1]).y;
                if n == 0 {
                    uit.stroken.push(Strook { vak: [-b, 0.0, if rest.is_empty() { b } else { meter(B * DEEL_STAVEN, 0.0).x }, grens], staaf: None });
                }
                let top = meter(0.0, v.voet - v.hoog).y;
                let (links, rechts) = (meter(v.x - v.vak / 2.0, 0.0).x, meter(v.x + v.vak / 2.0, 0.0).x);
                uit.stroken.push(Strook { vak: [links.max(-b), top.max(grens), rechts, (top + v.maat * 1.05 / PPM).min(h)], staaf: Some(s.len()) });
                // de staaf loopt door tot achter het logo
                let vlak = [v.x - v.breed / 2.0, v.voet - v.hoog, v.breed, v.hoog + v.logo[1]];
                s.push(blok(vlak, DIEP, st.partij.kleur.parse().unwrap_or(GRIJS), 0.15 + n as f32 * 0.07, Groeit::Omhoog));
            }
            if !rest.is_empty() {
                uit.stroken.push(Strook { vak: [meter(B * DEEL_STAVEN, 0.0).x, 0.0, b, h], staaf: None });
            }
        }
        Bord::Verschil { .. } => {}
        Bord::Wiggen(delen) => {
            let alle = delen.iter().map(|d| d.1).sum::<u16>();
            let [x, y, r, _] = BOOG;
            let plek = Transform::from_translation(meter(x, y).extend(0.004)).with_scale(Vec3::new(r / PPM, r / PPM, DIEP));
            let mut van = 0;
            for (n, (partij, zetels)) in delen.iter().enumerate() {
                let kleur = partij.as_ref().map_or(OVERIG, |p| p.kleur.parse().unwrap_or(GRIJS));
                s.push(Stuk { soort: Soort::Wig(van, van + zetels, alle), plek, kleur, na: 0.1 + n as f32 * 0.09, groeit: Groeit::Heel });
                van += zetels;
            }
        }
        Bord::Balk { partijen, zetels, drempel } => {
            let [_, y, _, hoog] = BALK;
            let mut van = 0;
            for (n, r) in partijen.iter().enumerate() {
                let (x0, x1) = (op_balk(van, *zetels, *drempel), op_balk(van + r.getal, *zetels, *drempel));
                s.push(blok([x0 + 3.0, y, (x1 - x0 - 6.0).max(2.0), hoog], DIEP, r.partij.kleur.parse().unwrap_or(GRIJS), 0.15 + n as f32 * 0.2, Groeit::Opzij));
                van += r.getal;
            }
            let x = op_balk(*drempel, *zetels, *drempel);
            s.push(blok([x - 11.0, y - 30.0, 22.0, hoog + 60.0], DIEP + 0.004, GRENS, 0.8, Groeit::Omhoog));
        }
        Bord::Winnaars { land, partijen, gelijk } => {
            let (plekken, vak) = tegels(&partijen.iter().map(|p| p.1).collect::<Vec<_>>(), *gelijk > 0);
            if *gelijk > 0 {
                s.push(blok(strook(vak), 0.012, GELIJK, 0.6, Groeit::Opzij));
            }
            for (n, (plek, (partij, _))) in plekken.into_iter().zip(partijen).enumerate() {
                s.push(blok(plek, TEGELDIEP, partij.kleur.parse().unwrap_or(GRIJS), 0.1 + n as f32 * 0.2, Groeit::Omhoog));
            }
            kaart(s, land, vak);
        }
        Bord::Kaart { land, tekst } => kaart(s, land, kaartvak(tekst)),
    }
    let op_vloer = uit.stukken.len();
    i.ring.leg(p, &mut uit.stukken);
    (uit, op_vloer)
}

/// De kleine Partijen samen.
pub const OVERIG: Kleur = Kleur { r: 0x6f, g: 0x70, b: 0x8c };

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
    }
}

/// Het Accent van het programma, voor de grens van de Meerderheid.
const GRENS: Kleur = Kleur { r: 0xee, g: 0x80, b: 0x0c };

/// Een vlak met een stuk van een beeld erop, vanaf linksonder tegen de klok in. `uv` is links, boven, rechts, onder.
pub fn vlak([x0, y0, x1, y1]: [f32; 4], [links, boven, rechts, onder]: [f32; 4]) -> Mesh {
    let mut m = Vormer::default();
    m.vlak([[x0, y0, 0.0], [x1, y0, 0.0], [x1, y1, 0.0], [x0, y1, 0.0]], [1.0; 4]);
    m.mesh().with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[links, onder], [rechts, onder], [rechts, boven], [links, boven]])
}

/// Een kubus van 0 tot 1 met vaste schaduw, zodat een blok zonder lampen toch diepte heeft.
pub fn kubus() -> Mesh {
    doos([0.0, 0.0], [0.94, 1.0], 0.8, 0.52, 0.35)
}

/// De vorm van elk soort stuk, met zijn eigen licht: 1 is de volle kleur. Die van het land komen van de Kaart.
pub fn vorm(soort: Soort) -> Mesh {
    match soort {
        Soort::Blok => doos([-0.5, -0.5], [0.90, 1.04], 0.82, 0.5, 0.35),
        Soort::Streepje => doos([-0.5, -0.5], [0.01, 0.05], 1.0, 0.03, 0.01),
        Soort::Wig(van, tot, alle) => wig(f32::from(van) / f32::from(alle.max(1)), f32::from(tot) / f32::from(alle.max(1))),
        Soort::Gloed | Soort::Land(..) => Plane3d::default().mesh().size(1.0, 1.0).build(),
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

/// Een stuk van een halve cirkel met straal 1 om 0, van links (0) naar rechts (1), van z 0 tot 1.
fn wig(van: f32, tot: f32) -> Mesh {
    // een smalle kier tussen twee stukken
    const KIER: f32 = 0.0045;
    let binnen = BOOG[3] / BOOG[2];
    let (a, b) = (PI * (1.0 - van) - KIER, PI * (1.0 - tot) + KIER);
    let n = (((a - b) / 0.05).ceil() as usize).max(1);
    let punt = |i: usize, r: f32, z: f32| {
        let hoek = a + (b - a) * i as f32 / n as f32;
        [hoek.cos() * r, hoek.sin() * r, z]
    };
    let mut m = Vormer::default();
    for i in 0..n {
        m.vlak([punt(i, binnen, 1.0), punt(i, 1.0, 1.0), punt(i + 1, 1.0, 1.0), punt(i + 1, binnen, 1.0)], [0.95, 1.03, 1.03, 0.95]);
        m.vlak([punt(i, 1.0, 1.0), punt(i, 1.0, 0.0), punt(i + 1, 1.0, 0.0), punt(i + 1, 1.0, 1.0)], [0.6; 4]);
        m.vlak([punt(i, binnen, 1.0), punt(i, binnen, 0.0), punt(i + 1, binnen, 0.0), punt(i + 1, binnen, 1.0)], [0.4; 4]);
    }
    for i in [0, n] {
        m.vlak([punt(i, binnen, 1.0), punt(i, 1.0, 1.0), punt(i, 1.0, 0.0), punt(i, binnen, 0.0)], [0.5; 4]);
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

    fn staven(n: usize) -> Vec<Staaf> {
        (0..n).map(|i| Staaf { partij: Partij::default(), zetels: 20 - i as u16, verschil: Some(1) }).collect()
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
        let land: Land = Onderdeel::PROVINCIES.map(|o| (o, WIT)).to_vec();
        let regels = |v: &[u16]| v.iter().map(|&getal| gedeeld::ar::Paneelregel { partij: Partij::default(), getal, tekst: getal.to_string() }).collect::<Vec<_>>();
        let mut borden: Vec<Bord> = (1..=gedeeld::podiumbeeld::STAVEN).map(|n| Bord::Staven { staven: staven(n), rest: Vec::new() }).collect();
        borden.push(Bord::Staven { staven: staven(6), rest: staven(12) });
        borden.push(Bord::Wiggen(vec![(None, 17), (None, 13), (None, 45)]));
        borden.push(Bord::Balk { partijen: regels(&[10, 6, 5]), zetels: 21, drempel: 38 });
        borden.push(Bord::Balk { partijen: regels(&[17, 13, 10, 6]), zetels: 46, drempel: 38 });
        for v in [&[12][..], &[7, 5], &[6, 6], &[5, 4, 3], &[4, 4, 4], &[4, 4, 2, 2], &[6, 3, 2, 1]] {
            for gelijk in [0, 2] {
                borden.push(Bord::Winnaars { land: land.clone(), partijen: v.iter().map(|n| (Partij::default(), *n)).collect(), gelijk });
            }
        }
        borden.push(Bord::Kaart { land, tekst: Kaarttekst::Totaal(3) });
        for bord in borden {
            let (o, vloer) = opstelling(&Podiumbeeld { bord: bord.clone(), ..default() }, &i);
            assert_eq!(vloer, o.stukken.len());
            for s in &o.stukken {
                let hoeken: &[Vec3] = match s.soort {
                    Soort::Blok => &[Vec3::new(-0.5, 0.0, 0.5), Vec3::new(0.5, 1.0, 0.5)],
                    Soort::Land(o, _) => {
                        let b = indeling().provincies.iter().find(|p| p.code == o).unwrap().bbox;
                        let ([x0, z0], [x1, z1]) = (naar_kaart([b[0], b[1]]), naar_kaart([b[2], b[3]]));
                        &[Vec3::new(x0, DIKTE, z0), Vec3::new(x1, DIKTE, z1)]
                    }
                    _ => &[Vec3::NEG_X, Vec3::X, Vec3::Y, Vec3::Z],
                };
                for p in hoeken.iter().map(|p| s.plek.transform_point(*p)) {
                    assert!(p.x.abs() <= BREED / 2.0 + 1e-3 && (-1e-3..=HOOG + 1e-3).contains(&p.y) && p.z < TEKST_Z, "{bord:?}: {p}");
                }
            }
            for s in &o.stroken {
                assert!(s.vak[0] >= -BREED / 2.0 - 1e-3 && s.vak[2] <= BREED / 2.0 + 1e-3, "{bord:?}: {:?}", s.vak);
                assert!(s.vak[1] >= -1e-3 && s.vak[3] <= HOOG + 1e-3 && s.vak[1] < s.vak[3], "{bord:?}: {:?}", s.vak);
            }
        }
    }

    #[test]
    fn de_kaart_en_de_tegels_van_de_winnaars_raken_elkaar_niet() {
        for v in [&[7, 5][..], &[6, 6], &[5, 4, 3], &[4, 4, 2, 2], &[6, 3, 2, 1]] {
            let (_, vak) = tegels(v, true);
            assert!(vak[1] + vak[3] / 2.0 <= strook(vak)[1], "de kaart staat boven de strook");
            let (t, [x, y, b, h]) = tegels(v, false);
            assert_eq!(t.len(), v.len());
            // het land zelf is smaller dan zijn vak
            let (_, schaal) = passend([x, y, b, h]);
            let breed = (indeling().bbox[2] - indeling().bbox[0]) as f32 / 1000.0 * schaal;
            for (i, p) in t.iter().enumerate() {
                assert!(p[0] + p[2] <= x - breed / 2.0 || p[0] >= x + breed / 2.0, "{v:?}: {p:?}, kaart om {x}, {breed} breed");
                assert!(t[i + 1..].iter().all(|q| p[0] + p[2] <= q[0] || p[1] + p[3] <= q[1]), "{v:?}");
            }
        }
    }

    #[test]
    fn de_streep_van_de_meerderheid_ligt_op_de_balk() {
        assert_eq!(op_balk(38, 21, 38), BALK[0] + BALK[2]);
        assert!(op_balk(21, 21, 38) < op_balk(38, 21, 38));
        assert!(op_balk(38, 41, 38) < op_balk(41, 41, 38));
    }

    #[test]
    fn de_streepjes_liggen_naast_het_podium() {
        let i = Indeling::default();
        let beeld = Podiumbeeld { ring: vec![Some(WIT); 75], ..default() };
        let (o, vloer) = opstelling(&beeld, &i);
        let ring = &o.stukken[vloer..];
        let hoek = |s: &Stuk| s.plek.translation.x.atan2(s.plek.translation.z);
        let streepjes: Vec<&Stuk> = ring.iter().filter(|s| s.soort == Soort::Streepje).collect();
        assert_eq!(streepjes.len(), 75);
        for s in &streepjes {
            // het podium is 2,29 meter
            assert!(s.plek.translation.xz().length() - s.plek.scale.z / 2.0 > 2.29);
        }
        assert!(streepjes.windows(2).all(|s| hoek(s[0]) < hoek(s[1])), "van links naar rechts");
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

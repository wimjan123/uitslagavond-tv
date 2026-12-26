//! Het vel waarop een Blok tekent: vlakken, beelden en gemeten tekst, op plekken binnen het Blok.
//!
//! De maten zijn pixels van het 1080p-ontwerp, zonder afronding. [`op_pixels`] rekent het hele vel op het eind om naar
//! het echte beeld en legt elke rand en elke regel op een hele pixel.

use std::collections::HashMap;

use gedeeld::Kleur;
use gedeeld::sjabloon::Uitlijning;
use glam::{Mat2, Vec2, vec2};
use heaven_asset::{Clip, Fill, FontId, ImageId, Ink, PassId, Place, Rect, Stroke};

use super::letters::Letterkast;

/// Een regel is zo hoog als de letter keer dit getal.
const REGELHOOGTE: f32 = 1.2;

/// Een logo, foto of afbeelding die de engine al heeft.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Beeld {
    pub id: ImageId,
    /// In pixels van het bestand.
    pub maat: Vec2,
}

/// De beelden die er zijn, op bestandsnaam. Een beeld dat ontbreekt, geeft de vorm zonder beeld.
pub type Beelden = HashMap<String, Beeld>;

/// Hoe een tekst eruitziet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Letter {
    pub nummer: FontId,
    pub grootte: f32,
    pub inkt: Ink,
    pub regelhoogte: f32,
}

impl Letter {
    pub fn op(self, grootte: f32) -> Self {
        Self { grootte, ..self }
    }

    pub fn in_inkt(self, inkt: Ink) -> Self {
        Self { inkt, ..self }
    }

    /// Hoe hoog een regel in deze letter is.
    pub fn regel(&self) -> f32 {
        self.grootte * self.regelhoogte
    }
}

/// Een rij teksten op één basislijn.
pub(super) type Stukken<'s> = &'s [(&'s str, Letter)];

pub(super) fn inkt(k: Kleur, dekking: f32) -> Ink {
    [f32::from(k.r) / 255.0, f32::from(k.g) / 255.0, f32::from(k.b) / 255.0, dekking]
}

pub(super) fn met_dekking(k: Ink, dekking: f32) -> Ink {
    [k[0], k[1], k[2], dekking]
}

/// Procenten als deel.
pub(super) fn deel(procent: u8) -> f32 {
    f32::from(procent) / 100.0
}

pub(super) const WIT: Ink = [1.0; 4];

/// Een vak op `x`, `y` van `breed` bij `hoog`.
pub(super) fn vak(x: f32, y: f32, breed: f32, hoog: f32) -> Rect {
    Rect::new(vec2(x, y), vec2(x + breed, y + hoog))
}

/// Waar iets van `maat` begint in `ruimte`.
pub(super) fn plaats(ruimte: f32, maat: f32, uitlijning: Uitlijning) -> f32 {
    match uitlijning {
        Uitlijning::Links => 0.0,
        Uitlijning::Midden => (ruimte - maat) / 2.0,
        Uitlijning::Rechts => ruimte - maat,
    }
}

pub(super) struct Vel<'a> {
    kast: &'a mut Letterkast,
    beelden: &'a Beelden,
    pub glasplaten: Option<PassId>,
    pub streken: Vec<Stroke>,
    /// Waar (0, 0) van het Blok in beeld ligt.
    pub hoek: Vec2,
}

impl<'a> Vel<'a> {
    pub fn nieuw(kast: &'a mut Letterkast, beelden: &'a Beelden, glasplaten: Option<PassId>) -> Self {
        Self { kast, beelden, glasplaten, streken: Vec::new(), hoek: Vec2::ZERO }
    }

    pub fn letter(&self, naam: &str, grootte: f32, inkt: Ink) -> Letter {
        Letter { nummer: self.kast.nummer(naam), grootte, inkt, regelhoogte: REGELHOOGTE }
    }

    /// Een vak van het Blok, in pixels van het hele ontwerp.
    pub fn in_beeld(&self, v: Rect) -> Rect {
        Rect::new(v.low + self.hoek, v.high + self.hoek)
    }

    /// Wat `teken` tekent, samen verplaatst, gedraaid, vervaagd of geknipt. `plek` rekent in pixels van het hele ontwerp.
    pub fn groep(&mut self, plek: Place, teken: impl FnOnce(&mut Self)) {
        let buiten = std::mem::take(&mut self.streken);
        teken(self);
        let strokes = std::mem::replace(&mut self.streken, buiten);
        if !strokes.is_empty() {
            self.streken.push(Stroke::Group { place: plek, strokes });
        }
    }

    /// Wat `teken` tekent, geknipt op een vak van het Blok met ronde hoeken.
    pub fn geknipt(&mut self, v: Rect, hoek: f32, teken: impl FnOnce(&mut Self)) {
        let clip = Some(Clip { rect: self.in_beeld(v), radii: [hoek; 4] });
        self.groep(Place { clip, ..Place::default() }, teken);
    }

    pub fn vlak(&mut self, v: Rect, inkt: Ink) {
        self.rond(v, 0.0, Fill::Ink(inkt));
    }

    /// Een vlak met ronde hoeken.
    pub fn rond(&mut self, v: Rect, hoek: f32, fill: Fill) {
        if v.size().min_element() > 0.0 {
            self.streken.push(Stroke::Card { rect: self.in_beeld(v), radii: [hoek; 4], fill, border: None });
        }
    }

    pub fn beeld(&self, naam: Option<&str>) -> Option<Beeld> {
        self.beelden.get(naam?).copied()
    }

    /// Een heel beeld in `v`, zo groot als erin past en in de hoogte in het midden.
    pub fn passend_beeld(&mut self, v: Rect, b: Beeld, uitlijning: Uitlijning, dekking: f32) {
        let ruimte = v.size();
        let maat = b.maat * (ruimte / b.maat).min_element();
        let low = v.low + vec2(plaats(ruimte.x, maat.x, uitlijning), (ruimte.y - maat.y) / 2.0);
        self.deel_van_beeld(Rect::new(low, low + maat), b, Rect::new(Vec2::ZERO, Vec2::ONE), dekking);
    }

    /// Het stuk `part` (0 tot 1) van een beeld, zo groot als `v`.
    pub fn deel_van_beeld(&mut self, v: Rect, b: Beeld, part: Rect, dekking: f32) {
        self.rond(v, 0.0, Fill::Image { image: b.id, part, ink: met_dekking(WIT, dekking) });
    }

    /// Hoe breed een regel is, in hele pixels naar boven.
    pub fn breed(&mut self, tekst: &str, l: Letter) -> f32 {
        if tekst.is_empty() { 0.0 } else { self.kast.breed(tekst, l.nummer, l.grootte).ceil() }
    }

    /// De letter waarin deze regel in `ruimte` past: zijn eigen grootte, of anders zo groot als kan in hele pixels.
    pub fn passend(&mut self, tekst: &str, l: Letter, ruimte: f32) -> Letter {
        let breed = self.breed(tekst, l);
        if breed <= ruimte {
            return l;
        }
        let mut grootte = (l.grootte * ruimte.max(0.0) / breed).floor();
        // `ruimte` is soms geen heel aantal pixels, en de breedte is naar boven afgerond
        while grootte > 1.0 && self.breed(tekst, l.op(grootte)) > ruimte {
            grootte -= 1.0;
        }
        l.op(grootte.max(1.0))
    }

    /// Hoe ver de lijn waar de letters op staan onder de bovenkant van hun regel ligt: de letters staan midden in de
    /// regel, op hele pixels zoals in een browser.
    fn basislijn(&self, l: Letter) -> f32 {
        let [boven, onder] = self.kast.reik(l.nummer, l.grootte).map(f32::round);
        boven + ((l.regel() - boven - onder) / 2.0).floor()
    }

    /// Een regel met zijn linkerbovenhoek op (`x`, `y`).
    pub fn schrijf(&mut self, x: f32, y: f32, tekst: &str, l: Letter) {
        if tekst.is_empty() || l.grootte <= 0.0 {
            return;
        }
        // eerst de regel op een hele pixel, dan de basislijn
        let y = (self.hoek.y + y).round() + self.basislijn(l);
        let at = vec2(self.hoek.x + x, y);
        self.streken.push(Stroke::Write { text: tekst.into(), font: l.nummer, em: l.grootte, at, apart: 0.0, ink: l.inkt });
    }

    /// Een regel in `v`, in de hoogte in het midden.
    pub fn schrijf_in(&mut self, v: Rect, tekst: &str, l: Letter, uitlijning: Uitlijning) {
        self.schrijf_regels(v, &[tekst], l, uitlijning);
    }

    /// De regels van een tekst die bij `ruimte` afbreekt na een spatie of een streepje.
    pub fn regels<'t>(&mut self, tekst: &'t str, l: Letter, ruimte: f32) -> Vec<&'t str> {
        let mut uit = Vec::new();
        for alinea in tekst.split('\n') {
            let mut rest = alinea.trim_end();
            while self.breed(rest, l) > ruimte {
                let mut knip = None;
                for k in rest.char_indices().filter(|(_, c)| matches!(c, ' ' | '-')).map(|(i, _)| i + 1) {
                    if k < rest.len() && (knip.is_none() || self.breed(rest[..k].trim_end(), l) <= ruimte) {
                        knip = Some(k);
                    }
                }
                // één lang woord steekt uit
                let Some(k) = knip else { break };
                uit.push(rest[..k].trim_end());
                rest = rest[k..].trim_start();
            }
            uit.push(rest);
        }
        uit
    }

    /// Regels onder elkaar in `v`, samen in de hoogte in het midden.
    pub fn schrijf_regels(&mut self, v: Rect, regels: &[&str], l: Letter, uitlijning: Uitlijning) {
        let boven = v.low.y + (v.size().y - regels.len() as f32 * l.regel()) / 2.0;
        for (i, regel) in regels.iter().enumerate() {
            let breed = if uitlijning == Uitlijning::Links { 0.0 } else { self.breed(regel, l) };
            self.schrijf(v.low.x + plaats(v.size().x, breed, uitlijning), boven + i as f32 * l.regel(), regel, l);
        }
    }

    /// Hoe breed en hoe hoog een rij teksten op één basislijn is, met `gat` ertussen.
    pub fn rijmaat(&mut self, stukken: Stukken, gat: f32) -> Vec2 {
        let (mut breed, mut boven, mut onder) = (gat * stukken.len().saturating_sub(1) as f32, 0f32, 0f32);
        for (tekst, l) in stukken {
            let lijn = self.basislijn(*l);
            breed += self.breed(tekst, *l);
            boven = boven.max(lijn);
            onder = onder.max(l.regel() - lijn);
        }
        vec2(breed, boven + onder)
    }

    /// Een rij teksten op één basislijn, met zijn linkerbovenhoek op (`x`, `y`).
    pub fn schrijf_rij(&mut self, mut x: f32, y: f32, stukken: Stukken, gat: f32) {
        let lijnen: Vec<f32> = stukken.iter().map(|(_, l)| self.basislijn(*l)).collect();
        let onderste = lijnen.iter().copied().fold(0.0, f32::max);
        for ((tekst, l), lijn) in stukken.iter().zip(lijnen) {
            self.schrijf(x, y + onderste - lijn, tekst, *l);
            x += self.breed(tekst, *l) + gat;
        }
    }

    /// Een rij teksten vanaf `x`, in de hoogte in het midden van `hoog` pixels vanaf `boven`.
    pub fn schrijf_rij_midden(&mut self, x: f32, boven: f32, hoog: f32, stukken: Stukken, gat: f32) {
        let eigen = self.rijmaat(stukken, gat).y;
        self.schrijf_rij(x, boven + (hoog - eigen) / 2.0, stukken, gat);
    }
}

/// Van het 1080p-ontwerp naar een beeld dat `schaal` keer zo groot is. Randen, regels en verschuivingen komen op hele
/// pixels, zodat lijnen en letters scherp blijven, ook als een Blok beweegt.
pub(super) fn op_pixels(streken: &mut [Stroke], schaal: f32) {
    let rond = |v: Vec2| (v * schaal).round();
    let vak = |r: &mut Rect| *r = Rect::new(rond(r.low), rond(r.high));
    for s in streken {
        match s {
            Stroke::Write { em, at, .. } => {
                *em *= schaal;
                *at = rond(*at);
            }
            Stroke::Card { rect, radii, border, .. } => {
                vak(rect);
                radii.iter_mut().for_each(|r| *r *= schaal);
                if let Some(b) = border {
                    b.wide = (b.wide * schaal).round().max(1.0);
                }
            }
            Stroke::Own { rect, .. } => vak(rect),
            Stroke::Group { place, strokes } => {
                let verplaatst = &mut place.turn.translation;
                *verplaatst = if place.turn.matrix2 == Mat2::IDENTITY { rond(*verplaatst) } else { *verplaatst * schaal };
                if let Some(clip) = &mut place.clip {
                    vak(&mut clip.rect);
                    clip.radii.iter_mut().for_each(|r| *r *= schaal);
                }
                op_pixels(strokes, schaal);
            }
            _ => debug_assert!(false, "een streek die geen Blok tekent"),
        }
    }
}

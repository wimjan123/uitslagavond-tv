//! Tracking op beeld: waar staat en kijkt de camera, alleen uit het videobeeld.
//!
//! Er is één [`Referentie`]: een breed beeld van de studio waarvan de camera bekend is, met de
//! afstand van elk punt dat vaststaat (0 voor mensen, ledschermen en andere dingen die bewegen).
//! Daaruit kiest de [`Tracker`] een paar honderd herkenbare punten. In elk videobeeld zoekt hij die
//! op en rekent hij uit bij welke camera ze op die plek staan.
//!
//! Hij vergelijkt altijd met de referentie en nooit met het vorige beeld, dus de fout loopt niet
//! op. Punten die niet passen, zoals een gast die voor de wand schuift, tellen niet mee. Is er te
//! weinig over, dan zegt hij dat hij de camera kwijt is ([`Status::Kwijt`]) en begint hij opnieuw te
//! zoeken.
//!
//! Coördinaten zoals in de Renderer: x rechts, y omhoog, z naar de zaal; de camera kijkt langs -z.

mod beeld;
mod oplossen;
mod zoeken;

pub use beeld::Beeld;
pub use glam;
use glam::{DMat3, DVec2, DVec3};

/// Waar een camera staat, hoe hij gedraaid is en hoe ver hij inzoomt.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Kijk {
    pub positie: DVec3,
    /// Van cameraruimte naar wereldruimte.
    pub draaiing: DMat3,
    /// De halve hoogte van het beeld op één meter afstand.
    pub half: f64,
}

impl Kijk {
    /// Waar een punt in een beeld van deze maat staat, in pixels vanaf linksboven.
    pub fn in_beeld(&self, punt: DVec3, breedte: usize, hoogte: usize) -> Option<DVec2> {
        let p = self.draaiing.transpose() * (punt - self.positie);
        if p.z > -0.05 {
            return None;
        }
        let brandpunt = hoogte as f64 / 2.0 / self.half;
        Some(DVec2::new(breedte as f64 / 2.0 - brandpunt * p.x / p.z, hoogte as f64 / 2.0 + brandpunt * p.y / p.z))
    }

    /// Het punt bij een pixel, op zoveel meter langs de kijkrichting.
    pub fn punt(&self, pixel: DVec2, afstand: f64, breedte: usize, hoogte: usize) -> DVec3 {
        let brandpunt = hoogte as f64 / 2.0 / self.half;
        let straal = DVec3::new((pixel.x - breedte as f64 / 2.0) / brandpunt, -(pixel.y - hoogte as f64 / 2.0) / brandpunt, -1.0);
        self.positie + self.draaiing * straal * afstand
    }
}

/// Een beeld met een bekende camera.
pub struct Referentie {
    pub beeld: Beeld,
    /// Per pixel de afstand langs de kijkrichting in meter; 0 waar iets kan bewegen.
    pub diepte: Vec<f32>,
    pub kijk: Kijk,
}

/// Hoe goed de tracker de camera volgt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// De camera ligt vast.
    Vast,
    /// Net te weinig houvast: de stand komt uit de beweging van de laatste beelden.
    Onzeker,
    /// De camera is niet te vinden. Toon geen AR.
    Kwijt,
}

/// Wat één videobeeld oplevert.
#[derive(Clone, Copy, Debug)]
pub struct Meting {
    pub status: Status,
    /// De laatst bekende camera; bij [`Status::Kwijt`] niet te gebruiken.
    pub kijk: Kijk,
    /// Hoeveel punten passen, en hoe ver die er in de regel naast zitten.
    pub punten: usize,
    pub fout_px: f64,
}

/// Hoe de camera staat opgesteld.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Opstelling {
    /// Op een vaste plek: hij draait en zoomt.
    Statief,
    /// Hij kan ook rijden of schuiven.
    Rijdt,
}

/// Zoveel beelden lang mag de tracker op de laatste beweging doorgaan.
const DOORGAAN: u32 = 8;
const MIN_PUNTEN: usize = 24;
/// Zoveel pixels mag een punt er in de regel naast zitten. Ruimer dan bij een goede referentie nodig
/// is: een statief dat een paar centimeter verschoof, geeft al een halve pixel.
const MAX_FOUT: f64 = 1.0;
/// Zoveel van de punten in beeld moet passen zolang hij de camera volgt. Bij opnieuw zoeken is hij
/// strenger.
const VOLGEND: f64 = 0.25;
/// Zonder houvast zoekt hij om de zoveel beelden de hele referentie af.
const ZOEK_ELKE: u32 = 10;

pub struct Tracker {
    punten: Vec<zoeken::Punt>,
    referentie: Referentie,
    klein: zoeken::Klein,
    opstelling: Opstelling,
    vorige: Option<Kijk>,
    daarvoor: Option<Kijk>,
    gemist: u32,
    /// Het vorige beeld op een paar duizend plekken, om een knip te herkennen.
    steekproef: Vec<u8>,
}

impl Tracker {
    pub fn nieuw(referentie: Referentie, opstelling: Opstelling) -> Self {
        let punten = zoeken::kies_punten(&referentie);
        let klein = zoeken::Klein::van(&referentie);
        Tracker { punten, referentie, klein, opstelling, vorige: None, daarvoor: None, gemist: 0, steekproef: Vec::new() }
    }

    /// Hoeveel herkenbare punten de referentie heeft.
    pub fn aantal_punten(&self) -> usize {
        self.punten.len()
    }

    /// Vergeet de vorige beelden, bijvoorbeeld na een knip.
    pub fn opnieuw(&mut self) {
        (self.vorige, self.daarvoor, self.gemist) = (None, None, 0);
    }

    /// Zoekt de camera bij dit videobeeld.
    pub fn volg(&mut self, beeld: &Beeld) -> Meting {
        if self.is_knip(beeld) {
            // een andere camera: niet doorgaan op de oude beweging
            self.opnieuw();
        }
        let verwacht = match (self.vorige, self.daarvoor) {
            (Some(v), Some(d)) => Some(oplossen::doortrekken(&d, &v)),
            (v, _) => v,
        };
        let gevonden = verwacht
            .and_then(|k| self.pas(beeld, k, &[(10, 60), (2, 260)], VOLGEND))
            // een ruk aan de camera: ruimer zoeken vanaf de laatste stand
            .or_else(|| self.vorige.and_then(|k| self.pas(beeld, k, &[(40, 90), (10, 120), (2, 260)], 0.5)))
            // kwijt: niet elk beeld overal zoeken, want dat duurt langer dan een beeld
            .or_else(|| (self.gemist < 3 || self.gemist.is_multiple_of(ZOEK_ELKE)).then(|| self.zoek_overal(beeld)).flatten());
        if let Some((kijk, punten, fout_px)) = gevonden {
            self.daarvoor = self.vorige.filter(|_| self.gemist == 0);
            self.vorige = Some(kijk);
            self.gemist = 0;
            return Meting { status: Status::Vast, kijk, punten, fout_px };
        }
        self.gemist += 1;
        match verwacht {
            Some(kijk) if self.gemist <= DOORGAAN => {
                (self.daarvoor, self.vorige) = (self.vorige, Some(kijk));
                Meting { status: Status::Onzeker, kijk, punten: 0, fout_px: 0.0 }
            }
            _ => {
                let kijk = self.vorige.unwrap_or(self.referentie.kijk);
                (self.vorige, self.daarvoor) = (None, None);
                Meting { status: Status::Kwijt, kijk, punten: 0, fout_px: 0.0 }
            }
        }
    }

    /// Of bijna het hele beeld ineens anders is. Een wisselend ledscherm of een snelle
    /// camerabeweging verandert maar een deel.
    fn is_knip(&mut self, beeld: &Beeld) -> bool {
        let (sx, sy) = ((beeld.breedte / 64).max(1), (beeld.hoogte / 36).max(1));
        let nu: Vec<u8> = (sy / 2..beeld.hoogte)
            .step_by(sy)
            .flat_map(|y| (sx / 2..beeld.breedte).step_by(sx).map(move |x| beeld.grijs[y * beeld.breedte + x]))
            .collect();
        let anders = nu.iter().zip(&self.steekproef).filter(|(a, b)| a.abs_diff(**b) > 22).count();
        let knip = self.steekproef.len() == nu.len() && anders * 100 > nu.len() * 55;
        self.steekproef = nu;
        knip
    }

    fn zoek_overal(&self, beeld: &Beeld) -> Option<(Kijk, usize, f64)> {
        let verhouding = beeld.breedte as f64 / beeld.hoogte as f64;
        let rijdt = self.opstelling == Opstelling::Rijdt;
        self.klein
            .zoek(beeld, &self.referentie.kijk, verhouding, rijdt)
            .into_iter()
            .filter_map(|k| self.pas(beeld, k, &[(48, 160), (24, 160), (8, 200), (2, 260), (2, 261)], if rijdt { 0.5 } else { 0.45 }))
            // veel punten die precies passen; een verkeerde stand past altijd net niet
            .max_by(|a, b| (a.1 as f64 / (0.1 + a.2)).total_cmp(&(b.1 as f64 / (0.1 + b.2))))
    }

    /// Verfijnt een geschatte camera in stappen: per stap hoeveel pixels rond elk punt hij zoekt,
    /// en hoeveel punten. Aan het eind moet `deel` van wat er te zien hoort te zijn ook passen.
    fn pas(&self, beeld: &Beeld, begin: Kijk, stappen: &[(i32, usize)], deel: f64) -> Option<(Kijk, usize, f64)> {
        let mut kijk = begin;
        let mut uit = None;
        let opnieuw = deel > VOLGEND;
        for (i, &(straal, hoeveel)) in stappen.iter().enumerate() {
            let laatste = i + 1 == stappen.len();
            let (gezien, te_zien) = zoeken::zoek_punten(&self.punten, &self.referentie, beeld, &kijk, straal, hoeveel, opnieuw && straal > 2);
            // rijen lampjes lijken op elkaar: wie de camera nog zoekt, let daar niet op
            let grens = if laatste { 1.0 } else { 0.1 * f64::from(straal) + 0.8 };
            let o = oplossen::los_op(&gezien, &kijk, self.referentie.kijk.positie, self.opstelling, grens, beeld, !opnieuw, laatste)?;
            // een toevallige oplossing past bij een deel van de punten, een goede bij de meeste
            let genoeg = if laatste { (gezien.len() * 13 / 20).max((te_zien as f64 * deel) as usize).max(MIN_PUNTEN) } else { (gezien.len() / 4).max(8) };
            if o.1 < genoeg || (laatste && o.2 > if opnieuw && self.opstelling == Opstelling::Rijdt { 0.7 } else { MAX_FOUT }) {
                return None;
            }
            kijk = o.0;
            uit = Some(o);
        }
        uit
    }
}

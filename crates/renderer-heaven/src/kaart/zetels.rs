//! Onder de opgetilde Provincie krijgt iedere Partij een groep Stoelen. De volgorde is dezelfde als bij de opbouw in de
//! Zaal.

use gedeeld::Kleur;
use gedeeld::cijfers::Cijfers;
use gedeeld::onderdeel::Onderdeel;
use gedeeld::sjabloon::{Stijl, Uitlijning};
use gedeeld::uitslagindeling::Volgorde;
use glam::Vec2;
use heaven_asset::Fill;

use super::vloei;
use crate::layout2d::vel::{Vel, inkt, vak};

/// Hoger dan dit wordt de rij niet, vanaf zo ver onder het midden van het label.
const BOVEN: f32 = 36.0;
const HOOG: f32 = 158.0;
/// De Stoelen van één Partij, en de ruimte tot haar naam.
const STOELEN_HOOG: f32 = 80.0;
const NAAR_NAAM: f32 = 7.0;
/// Een rij die breder is dan dit past niet in het titelveilige beeld.
const BREEDSTE: f32 = 1728.0;
const MEESTE_ZETELS: u32 = 55;

/// De Stoelen van één Partij.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Stoelgroep {
    naam: String,
    kleur: Kleur,
    pub aantal: u32,
}

fn letter(stijl: &Stijl) -> f32 {
    f32::from(stijl.kleinste_letter).max(22.0)
}

impl Stoelgroep {
    fn breedte(&self, stijl: &Stijl) -> f32 {
        (self.naam.chars().count() as f32 * letter(stijl) * 0.78 + 26.0).max(99.0)
    }
}

/// De zetelverdeling van een Provincie. Leeg als er geen is, of als hij niet past: dan blijft de winnaar in beeld, want
/// een deel van de uitslag tonen we nooit.
pub(super) fn verdeling(cijfers: &Cijfers, indeling: &Volgorde, stijl: &Stijl, provincie: Onderdeel) -> Vec<Stoelgroep> {
    let Some(set) = cijfers.hoogste_set(provincie) else { return Vec::new() };
    let mut partijen: Vec<_> = set.zetels.iter().filter(|(_, z)| **z > 0).collect();
    partijen.sort_by_key(|(p, z)| (std::cmp::Reverse(**z), indeling.plaats(p)));
    let groepen: Vec<_> = partijen
        .into_iter()
        .map(|(sleutel, z)| {
            let p = cijfers.partij(sleutel);
            Stoelgroep {
                naam: p.map_or_else(|| sleutel.clone(), |p| p.kort.clone()),
                kleur: p.and_then(|p| p.kleur.parse().ok()).unwrap_or(stijl.kaart.neutraal),
                aantal: u32::from(*z),
            }
        })
        .collect();
    let breed: f32 = groepen.iter().map(|g| g.breedte(stijl)).sum();
    let past = breed <= BREEDSTE && groepen.iter().map(|g| g.aantal).sum::<u32>() <= MEESTE_ZETELS;
    if past { groepen } else { Vec::new() }
}

/// Tekent de groepen onder het label op `midden`. `tijd` loopt in seconden vanaf het begin van hun opbouw.
pub(super) fn teken(vel: &mut Vel, groepen: &[Stoelgroep], stijl: &Stijl, midden: Vec2, tijd: f32) {
    let breed: f32 = groepen.iter().map(|g| g.breedte(stijl)).sum();
    let mut x = midden.x - breed / 2.0;
    let onder = midden.y + BOVEN + HOOG;
    for (i, g) in groepen.iter().enumerate() {
        let ruimte = g.breedte(stijl);
        let begin = i as f32 * 0.11;
        let zicht = |start: f32| vloei((tijd - start) / 0.32);
        let wit = inkt(stijl.kleuren.hoofd, zicht(begin));
        let naam = vel.letter(&stijl.lettertypes.tekst, letter(stijl), wit);
        let getal = vel.letter(&stijl.lettertypes.cijfers, letter(stijl).max(25.0), wit);
        let getal_boven = onder - getal.regel();
        let naam_boven = getal_boven - naam.regel();
        vel.schrijf_in(vak(x, getal_boven, ruimte, getal.regel()), &g.aantal.to_string(), getal, Uitlijning::Midden);
        vel.schrijf_in(vak(x, naam_boven, ruimte, naam.regel()), &g.naam, naam, Uitlijning::Midden);

        let per_rij = g.aantal.div_ceil(5).clamp(4, 8);
        let stap = (STOELEN_HOOG / g.aantal.div_ceil(per_rij) as f32).min(88.0 / per_rij as f32).min(17.0);
        let links = x + (ruimte - per_rij as f32 * stap) / 2.0;
        for n in 0..g.aantal {
            let rij = n / per_rij;
            let lengte = (g.aantal - rij * per_rij).min(per_rij);
            let op = (n % per_rij) as f32 + 0.5 * (per_rij - lengte) as f32;
            let maat = stap * 0.8;
            let stoel = vak(links + (op + 0.1) * stap, naam_boven - NAAR_NAAM - rij as f32 * stap - maat, maat, maat);
            let kleur = inkt(g.kleur, zicht(begin + n as f32 * 0.024));
            if kleur[3] > 0.0 {
                vel.rond(stoel, maat / 2.0, Fill::Ink(kleur));
            }
        }
        x += ruimte;
    }
}

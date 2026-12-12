//! Eén leesrichting naast het land. De namen blijven staan als de uitslagen binnenkomen.
use super::{Bestanden, Kaartdeel, Kaartkleuren, Onderdeel, Stijl, tekst};
use bevy::prelude::*;

pub(super) const LINKS: f32 = 106.0;
pub(super) const BREEDTE: f32 = 544.0;
pub(super) const BOVEN: i32 = 114;
const PARTIJ: f32 = 235.0;
const ZETELS: f32 = 442.0;

pub(super) fn plek(rij: usize) -> [f32; 2] {
    [LINKS + BREEDTE / 2.0, 213.0 + rij as f32 * 60.0]
}

pub(super) fn cel(x: f32) -> Node {
    Node { position_type: PositionType::Absolute, left: Val::Px(x), ..default() }
}

pub(super) fn rechts() -> Node {
    Node { position_type: PositionType::Absolute, right: Val::Px(0.0), ..default() }
}

pub(super) fn kop(commands: &mut Commands, bestanden: &mut Bestanden, balk: Entity, stijl: &Stijl) {
    for (naam, positie) in [("Provincie", cel(0.0)), ("Grootste partij", cel(PARTIJ)), ("Zetels", rechts())] {
        let kleur = Color::srgb_u8(150, 220, 252);
        let letter = f32::from(stijl.kleinste_letter).max(22.0);
        let id = tekst(commands, bestanden, balk, &stijl.lettertypes.tekst, letter, kleur);
        commands.entity(id).insert((Text::new(naam), positie));
    }
}

pub(crate) struct Rij {
    pub partij: Entity,
    pub kleur: Entity,
    pub dekking: f32,
}

impl Rij {
    pub fn nieuw(commands: &mut Commands, bestanden: &mut Bestanden, ouder: Entity, stijl: &Stijl) -> Self {
        let partij = tekst(commands, bestanden, ouder, &stijl.lettertypes.cijfers, 22.0, Color::WHITE);
        commands.entity(partij).insert(Node { max_width: Val::Px(ZETELS - PARTIJ - 25.0), ..cel(PARTIJ + 29.0) });
        let kleur = commands
            .spawn((
                ChildOf(ouder),
                Node { width: Val::Px(18.0), height: Val::Px(18.0), ..cel(PARTIJ) },
                BackgroundColor(Color::NONE),
                Kaartdeel(Color::NONE),
            ))
            .id();
        Self { partij, kleur, dekking: 1.0 }
    }
}

/// Eén groep per partij, in volgorde van de eerste provincie in het overzicht.
/// De laatste provincie van een groep is op kleur voor de volgende partij begint.
pub(super) fn opbouw(kleuren: &Kaartkleuren) -> [f32; 12] {
    let mut tijden = [0.0; 12];
    let mut geweest = Vec::new();
    let mut begin = 0.0;
    for (partij, _) in kleuren.winnaars.values() {
        if geweest.contains(&partij) {
            continue;
        }
        geweest.push(partij);
        let mut tijd = begin;
        for (i, p) in Onderdeel::PROVINCIES.iter().enumerate() {
            if kleuren.winnaars.get(p).is_some_and(|(k, _)| k == partij) {
                tijden[i] = tijd;
                tijd += 0.19;
            }
        }
        begin = tijd + 0.58;
    }
    tijden
}

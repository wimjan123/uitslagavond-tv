//! Onder de opgetilde provincie krijgt iedere partij een groep stoelen.
//! De volgorde is dezelfde als bij de opbouw in de Zaal.
use super::{Bestanden, Kaartdeel, Onderdeel, Stand, srgb, tekst};
use bevy::prelude::*;
use gedeeld::Kleur;

#[derive(Component)]
pub(super) struct Start(pub f32);

#[derive(PartialEq)]
pub(super) struct Partij {
    naam: String,
    kleur: Kleur,
    aantal: u32,
}

pub(super) fn verdeling(stand: &Stand, provincie: Onderdeel) -> Vec<Partij> {
    let Some(set) = stand.cijfers.hoogste_set(provincie) else { return Vec::new() };
    let mut partijen = set.zetels.iter().filter(|(_, z)| **z > 0).collect::<Vec<_>>();
    partijen.sort_by_key(|(p, z)| (std::cmp::Reverse(**z), stand.uitslagindeling.plaats(p)));
    partijen
        .into_iter()
        .map(|(sleutel, z)| {
            let p = stand.cijfers.partij(sleutel);
            Partij {
                naam: p.map_or_else(|| sleutel.clone(), |p| p.kort.clone()),
                kleur: p.and_then(|p| p.kleur.parse().ok()).unwrap_or(stand.stijl.kaart.neutraal),
                aantal: u32::from(*z),
            }
        })
        .collect()
}

#[derive(Default)]
pub(crate) struct Stoelen {
    rij: Option<Entity>,
    partijen: Vec<Partij>,
}

impl Stoelen {
    pub fn totaal(&self) -> u32 {
        self.partijen.iter().map(|p| p.aantal).sum()
    }

    pub(super) fn toon(
        &mut self,
        commands: &mut Commands,
        bestanden: &mut Bestanden,
        ouder: Entity,
        stijl: &gedeeld::sjabloon::Stijl,
        partijen: Vec<Partij>,
        nieuwe_stijl: bool,
    ) {
        if partijen == self.partijen && !nieuwe_stijl {
            return;
        }
        if let Some(rij) = self.rij.take() {
            commands.entity(rij).despawn();
        }
        self.partijen = partijen;
        let letter = f32::from(stijl.kleinste_letter).max(22.0);
        let breedte = |p: &Partij| (p.naam.chars().count() as f32 * letter * 0.78 + 26.0).max(99.0);
        let breed: f32 = self.partijen.iter().map(breedte).sum();
        // Als het niet past blijft de winnaar in beeld. Nooit een deel van de uitslag tonen.
        if breed > 1728.0 || self.totaal() > 55 || self.partijen.is_empty() {
            self.partijen.clear();
            return;
        }
        let rij = commands
            .spawn((
                ChildOf(ouder),
                Node {
                    position_type: PositionType::Absolute,
                    top: Val::Px(36.0),
                    left: Val::Px(-breed * 0.5),
                    width: Val::Px(breed),
                    height: Val::Px(158.0),
                    align_items: AlignItems::FlexEnd,
                    ..default()
                },
            ))
            .id();
        self.rij = Some(rij);
        for (i, p) in self.partijen.iter().enumerate() {
            let begin = i as f32 * 0.11;
            let groep = commands
                .spawn((
                    ChildOf(rij),
                    Node {
                        width: Val::Px(breedte(p)),
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                ))
                .id();
            let kleur = srgb(p.kleur);
            let per_rij = p.aantal.div_ceil(5).clamp(4, 8);
            let stap = (80.0 / p.aantal.div_ceil(per_rij) as f32).min(88.0 / per_rij as f32).min(17.0);
            let punten = commands
                .spawn((
                    ChildOf(groep),
                    Node {
                        width: Val::Px(per_rij as f32 * stap),
                        height: Val::Px(80.0),
                        margin: UiRect::bottom(Val::Px(7.0)),
                        ..default()
                    },
                ))
                .id();
            for n in 0..p.aantal {
                let rij = n / per_rij;
                let lengte = (p.aantal - rij * per_rij).min(per_rij);
                let x = (n % per_rij) as f32 + 0.5 * (per_rij - lengte) as f32;
                commands.spawn((
                    ChildOf(punten),
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px((x + 0.1) * stap),
                        bottom: Val::Px(rij as f32 * stap),
                        width: Val::Px(stap * 0.8),
                        height: Val::Px(stap * 0.8),
                        border_radius: BorderRadius::MAX,
                        ..default()
                    },
                    BackgroundColor(kleur),
                    Kaartdeel(kleur),
                    Start(begin + n as f32 * 0.024),
                ));
            }
            for (waarde, font, px) in [
                (p.naam.clone(), &stijl.lettertypes.tekst, letter),
                (p.aantal.to_string(), &stijl.lettertypes.cijfers, letter.max(25.0)),
            ] {
                let id = tekst(commands, bestanden, groep, font, px, srgb(stijl.kleuren.hoofd));
                commands.entity(id).insert((Text::new(waarde), Start(begin)));
            }
        }
    }
}

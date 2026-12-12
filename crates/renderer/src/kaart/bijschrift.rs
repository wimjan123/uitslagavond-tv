//! Eén leesrichting naast het land. De namen blijven staan als de uitslagen binnenkomen.
use super::{Bestanden, Camerastand, Kaartdeel, Onderdeel, Stijl, kaart, tekst};
use bevy::prelude::*;
use std::collections::BTreeMap;

pub(super) const LINKS: f32 = 106.0;
pub(super) const BREEDTE: f32 = 544.0;
pub(super) const BOVEN: i32 = 114;
const PARTIJ: f32 = 235.0;
const NAAM: f32 = PARTIJ + 29.0;
const NAAM_BREEDTE: f32 = BREEDTE - NAAM - 64.0;

/// Houd het corps van de Stijl aan, ook als de korte naam te breed is.
/// De clip op de cel vangt afwijkende glyphs en een wisseling van lettertype op.
pub(super) fn partijnaam(naam: &str, tekst: &TextFont, fonts: &Assets<Font>) -> String {
    use ab_glyph::{Font as _, FontRef};
    let (bevy::text::FontSource::Handle(id), bevy::text::FontSize::Px(px)) = (&tekst.font, tekst.font_size) else {
        return naam.to_owned();
    };
    let Some(font) = fonts.get(id).and_then(|f| FontRef::try_from_slice(f.data.as_ref()).ok()) else {
        return naam.to_owned();
    };
    let breedte = |c| font.h_advance_unscaled(font.glyph_id(c));
    let ruimte = (NAAM_BREEDTE - 4.0) * font.units_per_em().unwrap_or(1000.0) / px;
    if naam.chars().map(breedte).sum::<f32>() <= ruimte {
        return naam.to_owned();
    }
    let mut over = ruimte - breedte('…');
    let begin: String = naam
        .chars()
        .take_while(|&c| {
            over -= breedte(c);
            over >= 0.0
        })
        .collect();
    format!("{}…", begin.trim_end())
}

/// Controleer ook de projectie bij een vrije camera vlak bij het vaste standpunt.
pub(super) fn past_naast(stand: &Camerastand) -> bool {
    kaart::omvang_in_beeld(stand, kaart::indeling().bbox, kaart::DIKTE)
        .is_some_and(|o| (o[0] + 1.0) * 0.5 * crate::BREEDTE as f32 >= LINKS + BREEDTE + 12.0)
}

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
        let vak = commands
            .spawn((ChildOf(ouder), Node { width: Val::Px(NAAM_BREEDTE), overflow: Overflow::clip_x(), ..cel(NAAM) }))
            .id();
        let partij = tekst(commands, bestanden, vak, &stijl.lettertypes.tekst, 22.0, Color::WHITE);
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

/// Plan nieuwe uitslagen per partij achter de bestaande groepen. Een correctie
/// van het zetelaantal verschuift geen enkele eerder geplande provincie.
pub(super) fn vul_aan(
    tijden: &mut [f32; 12],
    oud: &BTreeMap<Onderdeel, (String, u64)>,
    nieuw: &BTreeMap<Onderdeel, (String, u64)>,
    nu: f32,
) {
    const STAP: f32 = 0.19;
    let mut volgende = 0.0;
    let mut laatste = None;
    for (i, p) in Onderdeel::PROVINCIES.iter().enumerate() {
        let Some((partij, _)) = nieuw.get(p) else {
            tijden[i] = 0.0;
            continue;
        };
        if oud.contains_key(p) && tijden[i] + STAP >= volgende {
            volgende = tijden[i] + STAP;
            laatste = Some(partij);
        }
    }
    let mut resterend: Vec<_> = Onderdeel::PROVINCIES
        .iter()
        .enumerate()
        .filter_map(|(i, p)| Some((i, &nieuw.get(p)?.0)).filter(|_| !oud.contains_key(p)))
        .collect();
    while let Some(&(_, partij)) = resterend.first() {
        if laatste.is_some_and(|vorige| vorige != partij) {
            volgende += super::KLEUR_DUUR;
        }
        volgende = volgende.max(nu);
        resterend.retain(|&(i, sleutel)| {
            if sleutel != partij {
                return true;
            }
            tijden[i] = volgende;
            volgende += STAP;
            false
        });
        laatste = Some(partij);
    }
}

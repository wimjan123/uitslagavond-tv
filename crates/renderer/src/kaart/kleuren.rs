//! De kleuren van de Kaart: van een Kaartbeeld naar een kleur per gemeente en per Provincie, in lineair licht.

use std::collections::BTreeMap;

use gedeeld::Kleur;
use gedeeld::kaartbeeld::Kaartkleuren;
use gedeeld::onderdeel::Onderdeel;
use gedeeld::sjabloon::Kaartstijl;
use glam::Vec3;

/// Naast de gekozen Provincie zijn alle andere neutraal en bijna in de kleur van de zee: hun rand
/// tekent het land, en alleen de gekozen Provincie heeft een partijkleur.
const DIMMEN: f32 = 0.35;
/// Een gebied zonder cijfers schuift een kwart naar de zee.
const ZONDER_CIJFERS: f32 = 0.25;
/// De schuine rand van een Provincie: haar eigen kleur met zoveel van de grenskleur erin.
const RAND_MENG: f32 = 0.42;

/// Een kleur uit de Stijl of de partijlijst, in lineair licht.
pub fn lineair(k: Kleur) -> Vec3 {
    let licht = |c: u8| {
        let c = f32::from(c) / 255.0;
        if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    };
    Vec3::new(licht(k.r), licht(k.g), licht(k.b))
}

/// De kleur van een bovenvlak: de kleur uit het Kaartbeeld, of neutraal en een kwart naar de zee
/// zonder cijfers. Gedimd: zonder partijkleur, richting de zee.
pub fn eindkleur(kleur: Option<Kleur>, gedimd: bool, stijl: &Kaartstijl) -> Vec3 {
    let naar_zee = |deel| lineair(stijl.neutraal).lerp(lineair(stijl.zee), deel);
    match kleur {
        _ if gedimd => naar_zee(DIMMEN),
        Some(k) => lineair(k),
        None => naar_zee(ZONDER_CIJFERS),
    }
}

/// De kleur van de schuine rand bij een bovenvlak: lichter, met iets van de grenskleur.
pub fn randkleur(boven: Vec3, stijl: &Kaartstijl) -> Vec3 {
    boven.lerp(lineair(stijl.grens), RAND_MENG)
}

/// De doelkleur van elke gemeente: de kleur van haar Provincie, of bij de opgetilde Provincie
/// haar eigen gemeentekleur als die Provincie gemeentecijfers heeft. Daarna komen de kleuren van de
/// twaalf Provincies, voor hun rand en zijwand.
pub(super) fn doelkleuren(
    gemeenten: &[(String, Onderdeel)],
    kleuren: &Kaartkleuren,
    focus: Option<Onderdeel>,
    stijl: &Kaartstijl,
) -> Vec<Vec3> {
    let gedimd = |p: Onderdeel| focus.is_some_and(|f| f != p);
    let van_provincie: BTreeMap<_, _> =
        Onderdeel::PROVINCIES.iter().map(|p| (*p, eindkleur(kleuren.provincies.get(p).copied(), gedimd(*p), stijl))).collect();
    let per_gemeente = focus.filter(|f| heeft_gemeentecijfers(gemeenten, kleuren, *f));
    gemeenten
        .iter()
        .map(|(code, p)| match per_gemeente {
            Some(f) if f == *p => eindkleur(kleuren.gemeenten.get(code).copied(), false, stijl),
            _ => van_provincie[p],
        })
        .chain(Onderdeel::PROVINCIES.iter().map(|p| van_provincie[p]))
        .collect()
}

pub(super) fn heeft_gemeentecijfers(gemeenten: &[(String, Onderdeel)], kleuren: &Kaartkleuren, provincie: Onderdeel) -> bool {
    gemeenten.iter().any(|(code, p)| *p == provincie && kleuren.gemeenten.contains_key(code))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn de_andere_provincies_verliezen_hun_partijkleur() {
        let stijl = Kaartstijl::default();
        let rood: Kleur = "#c4122f".parse().unwrap();
        let vol = eindkleur(Some(rood), false, &stijl);
        assert_eq!(vol, lineair(rood), "100% kleurkracht");
        let gedimd = eindkleur(Some(rood), true, &stijl);
        let zee = lineair(stijl.zee);
        let afstand = |a: Vec3, b: Vec3| (a - b).abs().element_sum();
        assert!(afstand(gedimd, zee) < afstand(vol, zee) * 0.25, "gedimd naar de zee");
        assert_eq!(gedimd, eindkleur(None, true, &stijl), "geen vleug van de uitslag");
        // zonder cijfers: neutraal, een kwart naar de zee
        let leeg = eindkleur(None, false, &stijl);
        assert!(afstand(leeg, lineair(stijl.neutraal)) > 0.0 && afstand(leeg, zee) < afstand(lineair(stijl.neutraal), zee));
    }

    #[test]
    fn de_opgetilde_provincie_kleurt_per_gemeente_als_er_gemeentecijfers_zijn() {
        let stijl = Kaartstijl::default();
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
        let nl = doelkleuren(&gemeenten, &k, None, &stijl);
        assert!(nl[..3].iter().all(|&c| c == lineair(groen)), "heel Nederland: per Provincie");
        assert_eq!(nl.len(), 3 + 12, "en daarna de Provincies zelf");
        assert_eq!(nl[3 + 6], lineair(groen), "de rand van Utrecht");
        assert_eq!(nl[3], eindkleur(None, false, &stijl), "de rand van Groningen, zonder cijfers");
        let utrecht = doelkleuren(&gemeenten, &k, Some(Onderdeel::PV26), &stijl);
        assert_eq!(utrecht[0], lineair(rood), "gemeente met cijfers");
        assert_eq!(utrecht[1], eindkleur(None, false, &stijl), "gemeente nog niet binnen: neutraal");
        assert_eq!(utrecht[2], eindkleur(Some(groen), true, &stijl), "andere Provincie gedimd");
        let nh = doelkleuren(&gemeenten, &k, Some(Onderdeel::PV27), &stijl);
        assert_eq!(nh[2], lineair(groen), "zonder gemeentecijfers de kleur van de Provincie");
    }
}

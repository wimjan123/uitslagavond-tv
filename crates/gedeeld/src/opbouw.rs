//! De tijden van de Opbouw in de Zaal: de Renderer kleurt er de Stoelen mee in, de server laat
//! de camera er gelijk mee lopen. Eerst worden alle Stoelen donker (de inleiding), dan krijgt elke
//! Partij haar kleur, de grootste eerst, en blijft die kleur staan. Een Partij met meer Zetels
//! krijgt meer tijd: zo loopt de Opbouw in de Zetelverdeling (de grootste Partij links) in een
//! rustig tempo van links naar rechts door het halfrond. Alle tijden zijn een deel van de tijd
//! per Partij uit de Kleurovergang (1,5 seconde bij snelheid 100).

use crate::Kleur;

/// Hoe lang de Stoelen eerst donker worden.
pub const INLEIDING: f32 = 0.5;
/// Hoe lang een Partij aan de beurt is: dit vaste deel, plus [`PER_ZETEL`] per Zetel. Met
/// 1,5 seconde per Partij is dat bijna een seconde voor een Partij met één Zetel en 2,5 seconde
/// voor een Partij met 26. Met 0,6 en 1,4 seconde ging de hele Opbouw (15 seconden) veel te snel.
pub const STAP_BASIS: f32 = 0.6;
pub const PER_ZETEL: f32 = 0.04;
/// Na de laatste Partij: zo lang zakt haar zachte gloed nog weg.
pub const UITLOOP: f32 = 0.4;

/// De groepen van de Opbouw: per kleur hoeveel Stoelen en de plaats van de meest linkse, de
/// grootste eerst, bij gelijke grootte de meest linkse eerst. `rang[i]` is de plaats van Stoel `i`
/// van links naar rechts.
pub fn groepen(naar: &[Option<Kleur>], rang: &[usize]) -> Vec<(Kleur, usize, usize)> {
    let mut groepen: Vec<(Kleur, usize, usize)> = Vec::new();
    for (i, k) in naar.iter().enumerate() {
        let Some(k) = *k else { continue };
        let r = rang.get(i).copied().unwrap_or(i);
        match groepen.iter_mut().find(|g| g.0 == k) {
            Some(g) => {
                g.1 += 1;
                g.2 = g.2.min(r);
            }
            None => groepen.push((k, 1, r)),
        }
    }
    groepen.sort_by_key(|&(_, n, links)| (std::cmp::Reverse(n), links));
    groepen
}

/// Hoe lang een Partij met `zetels` Stoelen aan de beurt is, in seconden.
pub fn stapduur(zetels: usize, per_stap: f32) -> f32 {
    per_stap * (STAP_BASIS + PER_ZETEL * zetels as f32)
}

/// Hoe lang de hele Opbouw duurt bij deze kleuren per Stoel (in de volgorde van
/// [`crate::Stoel::alle`]), in seconden.
pub fn duur(stoelkleuren: &[Kleur], per_stap: f32) -> f32 {
    let naar: Vec<Option<Kleur>> = stoelkleuren.iter().copied().map(Some).collect();
    let rang: Vec<usize> = (0..naar.len()).collect();
    let stappen: f32 = groepen(&naar, &rang).iter().map(|g| stapduur(g.1, per_stap)).sum();
    (INLEIDING + UITLOOP) * per_stap + stappen
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn een_grote_partij_krijgt_meer_tijd_dan_een_kleine() {
        assert!((stapduur(1, 1.5) - 0.96).abs() < 1e-4);
        assert!((stapduur(26, 1.5) - 2.46).abs() < 1e-4);
        // vijftien Partijen met samen 150 Zetels: ongeveer 24 seconden
        let mut kleuren = Vec::new();
        for (i, n) in [26, 26, 22, 20, 18, 9, 7, 4, 3, 3, 3, 3, 3, 2, 1].into_iter().enumerate() {
            kleuren.extend(std::iter::repeat_n(Kleur { r: i as u8, g: 0, b: 0 }, n));
        }
        let d = duur(&kleuren, 1.5);
        assert!((22.0..26.0).contains(&d), "{d}");
    }
}

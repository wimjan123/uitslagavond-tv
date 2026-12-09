//! De tijden van de Opbouw in de Zaal: de Renderer kleurt er de Stoelen mee in, de server laat
//! de camera er gelijk mee lopen. Eerst worden alle Stoelen donker (de inleiding), dan krijgt elke
//! Partij haar kleur, de grootste eerst, en blijft die kleur staan. Een Partij met meer Zetels
//! krijgt meer tijd: zo loopt de Opbouw in de Zetelverdeling (de grootste Partij links) in een
//! rustig tempo van links naar rechts door het halfrond. Alle tijden zijn een deel van de tijd
//! per Partij uit de Kleurovergang (1,5 seconde bij snelheid 100).

use crate::Kleur;
use crate::sjabloon::Opbouwwijze;

/// Hoe lang de Stoelen eerst donker worden.
pub const INLEIDING: f32 = 0.5;
/// Na de laatste Partij: zo lang zakt haar zachte gloed nog weg.
pub const UITLOOP: f32 = 0.4;

/// Uitloop tot ook de laatste zachte Opbouwgloed weg is, langs de U-boog.
pub const BOOG_GLOED_UITLOOP: f32 = 0.6;

/// Het tempo van een [`Opbouwwijze`], als deel van de tijd per Partij.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tempo {
    /// Hoe lang een Partij aan de beurt is: dit vaste deel, plus `per_zetel` per Zetel.
    pub basis: f32,
    pub per_zetel: f32,
    /// Hoe lang één Stoel erover doet om zijn kleur te krijgen.
    pub oplichten: f32,
    /// In welk deel van haar beurt de Stoelen van een Partij beginnen met oplichten, van links
    /// naar rechts: 0 allemaal tegelijk. Bij `None` volgen ze elkaar op gelijke afstand op, zo dat
    /// de eerste Stoel van de volgende Partij in hetzelfde ritme volgt.
    pub spreiding: Option<f32>,
}

impl Default for Tempo {
    fn default() -> Self {
        tempo(Opbouwwijze::default())
    }
}

/// Het tempo van elke Opbouwwijze. Bij Vullen (1,5 seconde per Partij) is een Partij met één
/// Zetel bijna een seconde aan de beurt en een met 26 Zetels 2,5 seconde; met 0,6 en 1,4 seconde
/// ging de hele Opbouw (15 seconden) veel te snel. Vloeiend laat elke Stoel lang overvloeien,
/// zodat er steeds een stuk of tien tegelijk onderweg zijn.
pub fn tempo(wijze: Opbouwwijze) -> Tempo {
    match wijze {
        Opbouwwijze::Samen => Tempo { basis: 0.8, per_zetel: 0.02, oplichten: 0.6, spreiding: Some(0.0) },
        Opbouwwijze::Vullen => Tempo { basis: 0.6, per_zetel: 0.04, oplichten: 0.45, spreiding: Some(0.7) },
        Opbouwwijze::Vloeiend => Tempo { basis: 0.25, per_zetel: 0.065, oplichten: 1.0, spreiding: None },
    }
}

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

/// Per aaneengesloten kleurblok een stap langs de U-boog. Dezelfde kleur kan op
/// meerdere plaatsen staan, bijvoorbeeld met een neutraal blok ertussen.
pub fn stappen_langs_boog(naar: &[Option<Kleur>], stoelvolgorde: &[usize]) -> (Vec<(Kleur, usize)>, Vec<Option<usize>>) {
    let mut stappen: Vec<(Kleur, usize)> = Vec::new();
    let mut stap_van = vec![None; naar.len()];
    let mut vorige = None;
    for &i in stoelvolgorde {
        let kleur = naar[i];
        if let Some(kleur) = kleur {
            if vorige == Some(kleur) && let Some((_, aantal)) = stappen.last_mut() {
                *aantal += 1;
            } else {
                stappen.push((kleur, 1));
            }
            stap_van[i] = Some(stappen.len() - 1);
        }
        vorige = kleur;
    }
    (stappen, stap_van)
}

/// De U-boog duurt met standaardinstellingen 20 seconden bij elke Opbouwwijze.
/// Aangepaste duur en Stijlsnelheid schalen die tijd in dezelfde verhouding als in TK.
pub fn tijd_per_boog(stappen: &[(Kleur, usize)], per_stap: f32, wijze: Opbouwwijze) -> f32 {
    if stappen.is_empty() {
        return per_stap;
    }
    per_stap / 1.5 * 20.0 / duur_langs_boog(stappen, 1.0, wijze)
}

pub fn duur_langs_boog(stappen: &[(Kleur, usize)], per_stap: f32, wijze: Opbouwwijze) -> f32 {
    let maten = stappen.iter().map(|&(_, n)| (n, if n == 1 { 0.0 } else { spreiding(wijze, n) }));
    duur_van_stappen(maten, per_stap, wijze, BOOG_GLOED_UITLOOP)
}

/// Hoe lang een Partij met `zetels` Stoelen aan de beurt is, in seconden.
pub fn stapduur(zetels: usize, per_stap: f32, wijze: Opbouwwijze) -> f32 {
    let t = tempo(wijze);
    per_stap * (t.basis + t.per_zetel * zetels as f32)
}

/// In welk deel van haar beurt de Stoelen van een Partij met `zetels` Stoelen beginnen met
/// oplichten: de meest linkse aan het begin, de meest rechtse op dit deel.
pub fn spreiding(wijze: Opbouwwijze, zetels: usize) -> f32 {
    tempo(wijze).spreiding.unwrap_or((zetels as f32 - 1.0).max(0.0) / zetels.max(1) as f32)
}

/// Hoe lang de hele Opbouw duurt bij deze kleuren per Stoel (in de volgorde van
/// [`crate::Stoel::alle`]), in seconden: tot de laatste stap voorbij is en de laatste Stoel zijn
/// kleur heeft, plus de uitloop.
pub fn duur(stoelkleuren: &[Kleur], per_stap: f32, wijze: Opbouwwijze) -> f32 {
    let naar: Vec<Option<Kleur>> = stoelkleuren.iter().copied().map(Some).collect();
    let rang: Vec<usize> = (0..naar.len()).collect();
    let groepen = groepen(&naar, &rang);
    let maten = groepen.iter().map(|&(_, n, _)| (n, spreiding(wijze, n)));
    duur_van_stappen(maten, per_stap, wijze, UITLOOP)
}

fn duur_van_stappen(
    maten: impl IntoIterator<Item = (usize, f32)>,
    per_stap: f32,
    wijze: Opbouwwijze,
    uitloop: f32,
) -> f32 {
    let mut t = INLEIDING * per_stap;
    let mut laatste_stoel = 0.0_f32;
    for (aantal, spreiding) in maten {
        let lengte = stapduur(aantal, per_stap, wijze);
        laatste_stoel = laatste_stoel.max(t + spreiding * lengte + tempo(wijze).oplichten * per_stap);
        t += lengte;
    }
    t.max(laatste_stoel) + uitloop * per_stap
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn een_grote_partij_krijgt_meer_tijd_dan_een_kleine() {
        assert!((stapduur(1, 1.5, Opbouwwijze::Vullen) - 0.96).abs() < 1e-4);
        assert!((stapduur(26, 1.5, Opbouwwijze::Vullen) - 2.46).abs() < 1e-4);
        // vijftien Partijen met samen 150 Zetels: ongeveer 24 seconden
        let mut kleuren = Vec::new();
        for (i, n) in [26, 26, 22, 20, 18, 9, 7, 4, 3, 3, 3, 3, 3, 2, 1].into_iter().enumerate() {
            kleuren.extend(std::iter::repeat_n(Kleur { r: i as u8, g: 0, b: 0 }, n));
        }
        for wijze in [Opbouwwijze::Samen, Opbouwwijze::Vullen, Opbouwwijze::Vloeiend] {
            let d = duur(&kleuren, 1.5, wijze);
            assert!((20.0..26.0).contains(&d), "{wijze:?}: {d}");
        }
    }

    #[test]
    fn de_opbouw_duurt_tot_de_laatste_stoel_zijn_kleur_heeft() {
        // 90 en 60 Stoelen, Stoel voor Stoel: de laatste Stoel begint op 0,75 + 9,15 + 59/60 van
        // 6,225 seconden (16,02) en is anderhalve seconde later helemaal in kleur
        let a = Kleur { r: 1, g: 0, b: 0 };
        let b = Kleur { r: 2, g: 0, b: 0 };
        let mut kleuren = vec![a; 90];
        kleuren.extend(std::iter::repeat_n(b, 60));
        let laatste = 0.75 + 9.15 + 59.0 / 60.0 * 6.225 + 1.5;
        let d = duur(&kleuren, 1.5, Opbouwwijze::Vloeiend);
        assert!(d >= laatste, "{d} < {laatste}");
        assert!((d - (laatste + UITLOOP * 1.5)).abs() < 1e-3, "{d}");
    }
}

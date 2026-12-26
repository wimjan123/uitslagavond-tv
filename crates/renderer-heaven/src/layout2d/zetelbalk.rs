//! De Zetelbalk: per Partij een deel naar rato van haar Zetels, met haar label erin of eronder en een streep bij de
//! Meerderheid.

use gedeeld::sjabloon::{Inhoud, LETTER_VET, Zeteldeel};
use gedeeld::zetelbalk::Pijl;
use glam::{Vec2, vec2};
use heaven_asset::Ink;

use super::blokken::{Vorig, deelkleur, leesbaar_op, tel};
use super::vel::{Letter, Vel, inkt, vak};

/// Tussen de delen van een Zetelbalk, in pixels.
const TUSSENRUIMTE: f32 = 3.0;
/// De letter van de labels en van de Meerderheid.
const LETTER: f32 = 30.0;
/// Hoe ver de tweede rij labels onder de eerste staat, in pixels.
const LABELRIJ: f32 = 46.0;
/// De marge van een label in een deel van de Zetelbalk, links en rechts.
const BINNEN_MARGE: f32 = 12.0;
/// Het blokje in de partijkleur voor een label onder de Zetelbalk, en de ruimte erachter.
const BLOKJE: f32 = 18.0;
const BLOKJE_TUSSEN: f32 = 8.0;

/// Een deel met zijn breedte (deel van de hele balk) en Zetels van dit moment, en waar het heen gaat.
pub(super) struct Onderweg<'a> {
    pub deel: &'a Zeteldeel,
    pub breed: f32,
    pub naar: f32,
    pub zetels: u16,
}

/// Elk deel op dit moment. Bij Bijwerken groeit een nieuw deel vanaf nul en krimpt een deel dat weg is naar nul.
pub(super) fn onderweg<'a>(
    delen: &'a [Zeteldeel],
    vorig: Option<(&'a [Zeteldeel], f32)>,
    breed: impl Fn(&Zeteldeel) -> f32,
) -> Vec<Onderweg<'a>> {
    let Some((oude, f)) = vorig else {
        return delen.iter().map(|d| Onderweg { deel: d, breed: breed(d), naar: breed(d), zetels: d.zetels }).collect();
    };
    let tussen = |van: f32, naar: f32| van + (naar - van) * f;
    let nu = delen.iter().map(|d| {
        let oud = oude.iter().find(|o| o.partij == d.partij);
        let was = oud.map_or(0, |o| o.zetels);
        let zetels = tel(was.into(), d.zetels.into(), f) as u16;
        Onderweg { deel: d, breed: tussen(oud.map_or(0.0, &breed), breed(d)), naar: breed(d), zetels }
    });
    let weg = oude.iter().filter(|o| !delen.iter().any(|d| d.partij == o.partij));
    nu.chain(weg.map(|o| Onderweg { deel: o, breed: tussen(breed(o), 0.0), naar: 0.0, zetels: o.zetels })).collect()
}

pub(super) fn teken(vel: &mut Vel, inhoud: &Inhoud, k: Ink, b: f32, h: f32, vorig: Option<Vorig>) {
    let Inhoud::Zetelbalk {
        delen,
        letter,
        meerderheidslijn,
        totaal_zetels,
        naamletter,
        labels,
        twee_labelrijen,
        tekstkleur,
        naamkleur,
    } = inhoud
    else {
        return;
    };
    let totaal = (*totaal_zetels).max(1) as f32;
    let vorig = vorig.and_then(|v| match v.inhoud {
        Inhoud::Zetelbalk { delen, .. } => Some((delen.as_slice(), v.voortgang)),
        _ => None,
    });
    let delen = onderweg(delen, vorig, |d| f32::from(d.zetels) / totaal);
    let letters = [vel.letter(letter, LETTER, inkt(*tekstkleur, 1.0)), vel.letter(naamletter, LETTER, inkt(*naamkleur, 1.0))];

    // De labels staan op de plek van de nieuwe stand. Zonder korte naam geen label: Zetels zonder Partij, en in de
    // Coalitiebalk de Partijen buiten de coalitie.
    let mut x = 0.0;
    let mut plaatsen: Vec<(f32, f32, Option<f32>)> = Vec::with_capacity(delen.len());
    for d in &delen {
        let heeft = *labels && d.naar > 0.0 && d.deel.partij.is_some() && !d.deel.kort.is_empty();
        plaatsen.push((x, d.naar * b, heeft.then(|| label(vel, d.deel, d.deel.zetels, letters).maat.x)));
        x += d.naar * b;
    }
    let plekken = if *twee_labelrijen { labelplekken(&plaatsen, b) } else { eronder(&plaatsen, b) };

    let mut x = 0.0;
    for ((d, plek), (begin, breed_straks, breed_label)) in delen.iter().zip(plekken).zip(plaatsen) {
        let breed = d.breed * b;
        // 3 pixels tussenruimte naar het volgende deel
        vel.vlak(vak(x, 0.0, breed - TUSSENRUIMTE, h), deelkleur(d.deel));
        match plek {
            Labelplek::Binnen => {
                let op = leesbaar_op(d.deel.kleur);
                let l = label(vel, d.deel, d.zetels, letters.map(|l| l.in_inkt(op)));
                // loopt de lijn van de meerderheid door het label, dan begint het erachter
                let lijn = meerderheidslijn.map(|m| b * m as f32 / totaal - begin);
                let links = naast_lijn(lijn, breed_straks, breed_label.unwrap_or(0.0));
                l.teken(vel, x + links, (h - l.maat.y) / 2.0);
            }
            Labelplek::Onder { rij, x: links } => {
                // een blokje in de partijkleur voor het label, zodat je het zonder lijntje aan zijn deel koppelt
                let l = label(vel, d.deel, d.zetels, letters);
                let (links, y) = (links.round(), h + 16.0 + rij as f32 * LABELRIJ);
                vel.vlak(vak(links, y + (l.maat.y - BLOKJE) / 2.0, BLOKJE, BLOKJE), inkt(d.deel.kleur, 1.0));
                l.teken(vel, links + BLOKJE + BLOKJE_TUSSEN, y);
            }
            Labelplek::Aan => label(vel, d.deel, d.zetels, letters).teken(vel, x, h + 20.0),
            Labelplek::Geen => {}
        }
        x += breed;
    }
    if let Some(meerderheid) = meerderheidslijn {
        let x = b * *meerderheid as f32 / totaal;
        vel.vlak(vak((x - 4.0).round(), -16.0, 8.0, h + 32.0), k);
        let l = vel.letter(letter, LETTER, k);
        vel.schrijf((x + 16.0).round(), -44.0, &meerderheid.to_string(), l);
    }
}

/// Een gemeten label: de Zetels en de korte naam, en bij Twee sets het pijltje op een regel eronder.
struct Label {
    regel: [(String, Letter); 2],
    pijl: Vec<(String, Letter)>,
    hoog: f32,
    maat: Vec2,
}

fn label(vel: &mut Vel, d: &Zeteldeel, zetels: u16, [cijfers, naam]: [Letter; 2]) -> Label {
    let regel = [(zetels.to_string(), cijfers), (d.kort.clone(), naam)];
    let pijl = match d.pijl {
        None => Vec::new(),
        Some(p) => {
            let (teken, getal) = match p {
                Pijl::Omhoog(n) => ("\u{25B2}", n.to_string()),
                Pijl::Omlaag(n) => ("\u{25BC}", n.to_string()),
                Pijl::Gelijk => ("=", String::new()),
            };
            let teken = (teken.to_string(), vel.letter(LETTER_VET, (cijfers.grootte * 0.7).round(), naam.inkt));
            [teken, (getal, cijfers.in_inkt(naam.inkt))].into_iter().filter(|(t, _)| !t.is_empty()).collect()
        }
    };
    let boven = vel.rijmaat(&stukken(&regel), 8.0);
    let onder = if pijl.is_empty() { Vec2::ZERO } else { vel.rijmaat(&stukken(&pijl), 4.0) };
    Label { regel, pijl, hoog: boven.y, maat: vec2(boven.x.max(onder.x), boven.y + onder.y) }
}

fn stukken(rij: &[(String, Letter)]) -> Vec<(&str, Letter)> {
    rij.iter().map(|(t, l)| (t.as_str(), *l)).collect()
}

impl Label {
    fn teken(&self, vel: &mut Vel, x: f32, y: f32) {
        vel.schrijf_rij(x, y, &stukken(&self.regel), 8.0);
        vel.schrijf_rij(x, y + self.hoog, &stukken(&self.pijl), 4.0);
    }
}

/// Waar het label van een deel staat.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Labelplek {
    /// In het deel zelf, als het erin past.
    Binnen,
    /// Onder de balk op rij `rij`, links op `x`, met een blokje in de partijkleur ervoor.
    Onder { rij: usize, x: f32 },
    /// Onder de balk, recht onder het begin van zijn deel.
    Aan,
    /// Nergens: het past nergens.
    Geen,
}

/// Bij Twee sets en de Coalitiebalk: elk label onder het begin van zijn deel. `delen` is per deel waar het begint, hoe
/// breed het is en de breedte van zijn label (geen label: `None`). De breedste delen kiezen eerst; een label dat er
/// een ander zou raken of rechts uitsteekt, valt weg. Een label mag doorlopen over de delen erna zonder label, zodat
/// "9 JA21" onder de Coalitiebalk ook past als het deel van JA21 smaller is (mockup `3-zetelbalk.jpg`).
fn eronder(delen: &[(f32, f32, Option<f32>)], b: f32) -> Vec<Labelplek> {
    const RUIMTE: f32 = 10.0;
    let mut volgorde: Vec<usize> = (0..delen.len()).filter(|&i| delen[i].2.is_some()).collect();
    volgorde.sort_by(|&a, &b| delen[b].1.total_cmp(&delen[a].1).then(a.cmp(&b)));
    let mut plekken = vec![Labelplek::Geen; delen.len()];
    let mut bezet: Vec<(f32, f32)> = Vec::new();
    for i in volgorde {
        let (x, _, Some(breed)) = delen[i] else { continue };
        let eind = x + breed + RUIMTE;
        if eind <= b && bezet.iter().all(|&(a, z)| eind <= a || x >= z) {
            bezet.push((x, eind));
            plekken[i] = Labelplek::Aan;
        }
    }
    plekken
}

/// Waar elk label van een losse Zetelbalk staat, met `delen` als bij [`eronder`]. Past een label in zijn deel, dan
/// staat het erin; anders onder de balk met een blokje in de partijkleur ervoor, zo dat het label onder het midden van
/// zijn deel staat, op de eerste of tweede rij waar plaats is.
fn labelplekken(delen: &[(f32, f32, Option<f32>)], b: f32) -> Vec<Labelplek> {
    const RUIMTE: f32 = 12.0;
    let mut eind = [f32::NEG_INFINITY; 2];
    // waar de labels op de eerste rij beginnen: een label op de tweede rij lijnt daarop uit, als dat hooguit zoveel
    // pixels van zijn eigen plek is
    const UITLIJNEN: f32 = 72.0;
    let mut kolommen: Vec<f32> = Vec::new();
    delen
        .iter()
        .map(|&(x, breed, label)| {
            let Some(w) = label else { return Labelplek::Geen };
            if w + 2.0 * BINNEN_MARGE <= breed {
                return Labelplek::Binnen;
            }
            let midden = x + breed / 2.0;
            // onder de balk komt er een blokje in de partijkleur voor
            let w = w + BLOKJE + BLOKJE_TUSSEN;
            let gewenst = (midden - BLOKJE / 2.0).clamp(0.0, (b - w).max(0.0));
            for (rij, e) in eind.iter_mut().enumerate() {
                let mut links = gewenst.max(*e);
                // op de tweede rij recht onder het dichtstbijzijnde label erboven beginnen, als het daar nog onder
                // zijn eigen deel staat: kolommen in plaats van een trap
                if rij == 1
                    && let Some(&k) = kolommen
                        .iter()
                        .filter(|&&k| k >= *e && (k - gewenst).abs() <= UITLIJNEN && k <= midden && k + w >= midden && k + w <= b)
                        .min_by(|a, c| (*a - links).abs().total_cmp(&(*c - links).abs()))
                {
                    links = k;
                }
                // het label moet onder zijn deel beginnen: het blokje onder het midden
                if links <= midden && links + w >= midden && links + w <= b {
                    *e = links + w + RUIMTE;
                    if rij == 0 {
                        kolommen.push(links);
                    }
                    return Labelplek::Onder { rij, x: links };
                }
            }
            Labelplek::Geen
        })
        .collect()
}

/// Waar een label in zijn deel begint, in pixels vanaf de linkerkant: naast de lijn van de meerderheid als die er
/// anders doorheen loopt. `lijn` is waar die lijn staat, ook vanaf links.
fn naast_lijn(lijn: Option<f32>, breed: f32, label: f32) -> f32 {
    const NAAST: f32 = 14.0;
    match lijn {
        Some(l) if l + NAAST > BINNEN_MARGE && l - NAAST < BINNEN_MARGE + label && l + NAAST + label <= breed => l + NAAST,
        _ => BINNEN_MARGE,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn een_label_mag_doorlopen_over_de_delen_erna_zonder_label() {
        // (begin, breedte, label): D66, CDA, JA21, dan de rest van de Coalitiebalk zonder label
        let delen = [
            (0.0, 200.0, Some(150.0)),
            (200.0, 100.0, Some(90.0)),
            (300.0, 50.0, Some(120.0)),
            (350.0, 300.0, None),
            (650.0, 350.0, None),
        ];
        assert_eq!(eronder(&delen, 1000.0), [Labelplek::Aan, Labelplek::Aan, Labelplek::Aan, Labelplek::Geen, Labelplek::Geen]);
        assert_eq!(eronder(&[], 1000.0), []);
        assert_eq!(eronder(&[(900.0, 100.0, Some(95.0))], 1000.0), [Labelplek::Geen], "steekt rechts uit");
    }

    #[test]
    fn het_label_begint_achter_de_lijn_van_de_meerderheid_als_het_daar_past() {
        assert_eq!(naast_lijn(Some(20.0), 220.0, 110.0), 34.0);
        assert_eq!(naast_lijn(Some(20.0), 130.0, 110.0), BINNEN_MARGE);
        assert_eq!(naast_lijn(Some(400.0), 220.0, 110.0), BINNEN_MARGE);
        assert_eq!(naast_lijn(None, 220.0, 110.0), BINNEN_MARGE);
    }

    #[test]
    fn de_grootste_partijen_krijgen_eerst_een_plek() {
        // twee smalle delen vooraan, dan een groot deel dat ze anders zou verliezen
        let delen = [(0.0, 20.0, Some(80.0)), (20.0, 20.0, Some(80.0)), (40.0, 40.0, Some(80.0)), (80.0, 400.0, Some(120.0))];
        assert_eq!(eronder(&delen, 1000.0), [Labelplek::Geen, Labelplek::Geen, Labelplek::Geen, Labelplek::Aan]);
    }

    #[test]
    fn een_label_staat_in_zijn_deel_als_het_past_en_anders_eronder_onder_zijn_midden() {
        // de linkerkant van de uitslag van 2025: SP 3, PvdD 3, GL-PvdA 20, DENK 3, Volt 1 (1632 breed)
        let z = |n: f32| n * 1632.0 / 150.0;
        let mut x = 0.0;
        let delen: Vec<(f32, f32, Option<f32>)> = [(3.0, 62.0), (3.0, 98.0), (20.0, 171.0), (3.0, 98.0), (1.0, 98.0)]
            .iter()
            .map(|&(zetels, label)| {
                let deel = (x, z(zetels), Some(label));
                x += z(zetels);
                deel
            })
            .collect();
        let p = labelplekken(&delen, 1632.0);
        assert_eq!(p[2], Labelplek::Binnen, "GL-PvdA past in haar deel");
        assert!(matches!(p[0], Labelplek::Onder { rij: 0, .. }));
        assert!(matches!(p[1], Labelplek::Onder { rij: 1, .. }), "PvdD botst met SP en gaat een rij lager");
        assert!(matches!(p[3], Labelplek::Onder { rij: 0, .. }));
        assert!(matches!(p[4], Labelplek::Onder { rij: 1, .. }));
        for (plek, (begin, breed, label)) in p.iter().zip(&delen) {
            if let Labelplek::Onder { x, .. } = plek {
                let midden = begin + breed / 2.0;
                assert!(*x <= midden && x + label.unwrap() >= midden, "het label staat onder het midden van zijn deel");
            }
        }
        // een label op de tweede rij begint recht onder het label erboven als dat kan, zodat de labels in kolommen staan
        // en niet trapsgewijs (council-ronde 7)
        let x = |i: usize| match p[i] {
            Labelplek::Onder { x, .. } => x,
            _ => f32::NAN,
        };
        assert_eq!(x(1), x(0), "PvdD onder SP");
        assert_eq!(x(4), x(3), "Volt onder DENK");
    }
}

//! De Zetelstrook van de Zetelverdeling: een vakje per Zetel, met een scorebord eronder. Tijdens de Opbouw in de Zaal
//! vult elk vakje op het moment dat zijn Stoel zijn kleur krijgt, rijdt een label boven de strook mee naar de Partij
//! die aan de beurt is, en komt het scorebord per Partij in beeld met een getal dat meetelt.

use gedeeld::Kleur;
use gedeeld::sjabloon::{Inhoud, Partijlabel, Uitlijning};
use glam::vec2;
use heaven_asset::{Clip, Ink, Place};

use super::animatie::zacht_uit;
use super::blokken::deelkleur;
use super::vel::{Vel, WIT, inkt, met_dekking, vak};
use crate::kleurgolf::Opbouw;

/// Hoe de Zetelstrook erbij staat.
#[derive(Clone, Copy, Debug)]
pub(super) enum Strooktijd<'a> {
    /// In de Ether, vlak voor de Opbouw in de Zaal begint: alles nog leeg.
    Wacht,
    /// Alles staat er.
    Vol,
    /// Loopt mee met de Opbouw. Daarna rijdt alleen het label nog weg.
    Mee(Meeloop<'a>),
}

/// De Opbouw in de Zaal, `tijd` seconden na zijn begin. Hij eindigt op `eind`, ook als de Regie hem overslaat.
#[derive(Clone, Copy, Debug)]
pub(super) struct Meeloop<'a> {
    pub opbouw: &'a Opbouw,
    pub tijd: f32,
    pub eind: f32,
}

impl Meeloop<'_> {
    fn bezig(&self) -> bool {
        self.tijd < self.eind
    }
}

impl Strooktijd<'_> {
    /// De kleur die nu oplicht, met de seconden sinds hij begon.
    pub fn aan_de_beurt(&self) -> Option<(Kleur, f32)> {
        match self {
            Strooktijd::Mee(m) if m.bezig() => m.opbouw.stap(m.tijd).map(|(k, t)| (m.opbouw.stappen[k], t)),
            _ => None,
        }
    }

    /// Hoe ver een vakje gevuld is; `plek` is zijn plaats in het deel van zijn Partij (0 links, 1 rechts).
    fn vakje(&self, rang: usize, kleur: Kleur, plek: f32) -> f32 {
        match self {
            Strooktijd::Wacht => 0.0,
            Strooktijd::Mee(m) if m.bezig() => m.opbouw.vak_in_strook(rang, kleur, plek, m.tijd),
            _ => 1.0,
        }
    }

    /// Hoe ver een Partij in het scorebord in beeld is, en hoeveel Zetels er bij haar staan.
    fn score(&self, kleur: Kleur, zetels: u16) -> (f32, u16) {
        match self {
            Strooktijd::Wacht => (0.0, 0),
            Strooktijd::Mee(m) if m.bezig() => match m.opbouw.stap_van_kleur(kleur) {
                Some(k) => (zacht_uit((m.tijd - m.opbouw.begin(k)) / 0.6), geteld(m.opbouw, k, zetels, m.tijd)),
                None => (1.0, zetels),
            },
            _ => (1.0, zetels),
        }
    }
}

/// Hoeveel Zetels van stap `k` (met `n` Zetels) op `t` seconden hun kleur hebben: een vakje telt vanaf de helft van
/// zijn vullen.
fn geteld(o: &Opbouw, k: usize, n: u16, t: f32) -> u16 {
    let laatste = f32::from(n.max(2) - 1);
    (0..n).filter(|j| o.vak(k, f32::from(*j) / laatste, t) >= 0.5).count() as u16
}

/// Maten van de Zetelstrook binnen zijn Plek, in pixels van het 1080p-beeld.
const RUITER_HOOG: f32 = 58.0;
const RUITER_PUNT: f32 = 12.0;
const STROOK_Y: f32 = 96.0;
const STROOK_HOOG: f32 = 16.0;
const SCOREBORD_Y: f32 = 142.0;
const SCOREBORD_HOOG: f32 = 124.0;

/// Een Partij in de Zetelstrook met het midden van haar deel, voor het label dat meerijdt.
struct Ruiterpartij<'a> {
    kleur: Kleur,
    zetels: u16,
    label: Option<&'a Partijlabel>,
    midden: f32,
}

pub(super) fn teken(vel: &mut Vel, inhoud: &Inhoud, k: Ink, b: f32, tijd: &Strooktijd) {
    let Inhoud::Zetelstrook { meerderheid, totaal_zetels, delen, labels, letter, naamletter, tekstkleur, naamkleur, vlakkleur } =
        inhoud
    else {
        return;
    };
    if delen.is_empty() {
        return;
    }
    let totaal = delen.iter().map(|d| u32::from(d.zetels)).sum::<u32>().max(*totaal_zetels).max(1);
    let cw = b / totaal as f32;
    let gat = if cw >= 8.0 { 2.0 } else { 1.0 };
    let leeg = met_dekking(k, 0.16);
    let mut rang = 0u32;
    let mut partijen = Vec::new();
    for d in delen {
        if d.partij.is_some() {
            let label = labels.iter().find(|l| Some(&l.partij) == d.partij.as_ref());
            let midden = (rang as f32 + f32::from(d.zetels) / 2.0) * cw;
            partijen.push(Ruiterpartij { kleur: d.kleur, zetels: d.zetels, label, midden });
        }
        let laatste = f32::from(d.zetels.max(2) - 1);
        for j in 0..d.zetels {
            let x0 = (rang as f32 * cw).round();
            let x1 = ((rang + 1) as f32 * cw - gat).round();
            let breed = (x1 - x0).max(1.0);
            let vol = if d.partij.is_some() { tijd.vakje(rang as usize, d.kleur, f32::from(j) / laatste) } else { 0.0 };
            vel.vlak(vak(x0, STROOK_Y, breed, STROOK_HOOG), leeg);
            vel.vlak(vak(x0, STROOK_Y + STROOK_HOOG * (1.0 - vol), breed, STROOK_HOOG * vol), deelkleur(d));
            rang += 1;
        }
    }
    // de streep bij de Meerderheid, met het getal erboven: in het gat na die Zetel, zoals bij de Zetelbalk
    let grens = (*meerderheid as f32 * cw - gat / 2.0 - 1.0).round();
    vel.vlak(vak(grens, STROOK_Y - 12.0, 2.0, STROOK_HOOG + 24.0), k);
    let l = vel.letter(letter, 26.0, k);
    vel.schrijf_in(vak(grens - 40.0, STROOK_Y - 46.0, 82.0, l.regel()), &meerderheid.to_string(), l, Uitlijning::Midden);

    // het scorebord: per Partij haar kleur, Zetels en korte naam, op gelijke afstand
    let lw = (b / labels.len().max(1) as f32).floor();
    let getal_g = if lw >= 90.0 { 46.0 } else { (lw * 0.5).floor().max(26.0) };
    let getal = vel.letter(letter, getal_g, inkt(*tekstkleur, 1.0));
    let naam = vel.letter(naamletter, 28.0, inkt(*naamkleur, 1.0));
    for (i, label) in labels.iter().enumerate() {
        let (zicht, zetels) = tijd.score(label.kleur, label.zetels.unwrap_or(0));
        if zicht <= 0.0 {
            continue;
        }
        let x = i as f32 * lw;
        let score = |vel: &mut Vel| {
            vel.vlak(vak(x, SCOREBORD_Y, (lw - 20.0).max(8.0), 5.0), inkt(label.kleur, 1.0));
            let mut y = SCOREBORD_Y + 10.0;
            if label.zetels.is_some() {
                vel.schrijf(x, y, &zetels.to_string(), getal);
                y += getal.regel();
            }
            if let Some(kort) = label.kort.as_deref() {
                let l = vel.passend(kort, naam, lw - 10.0);
                vel.schrijf(x, y, kort, l);
            }
        };
        if zicht < 1.0 {
            vel.geknipt(vak(x, SCOREBORD_Y, (lw * zicht).round(), SCOREBORD_HOOG), 0.0, score);
        } else {
            score(vel);
        }
    }

    // het label boven de strook: alleen tijdens de Opbouw
    if let Strooktijd::Mee(m) = tijd
        && !labels.is_empty()
        && let Some((i, midden, zicht)) = rijd(m, &partijen)
    {
        let p = &partijen[i];
        let kort = p.label.and_then(|l| l.kort.as_deref()).unwrap_or_default();
        // het label noemt meteen al haar Zetels; het scorebord telt mee
        let zetels = p.label.and_then(|l| l.zetels).map(|_| p.zetels.to_string()).unwrap_or_default();
        let naam = vel.letter(naamletter, 32.0, inkt(*tekstkleur, 1.0));
        let getal = vel.letter(letter, 40.0, inkt(*tekstkleur, 1.0));
        let (naam_b, getal_b) = (vel.breed(kort, naam), vel.breed(&zetels, getal));
        let breed = 24.0 + naam_b + 16.0 + getal_b + 18.0;
        let hoog = RUITER_HOOG + RUITER_PUNT;
        let x = (midden - breed / 2.0).clamp(0.0, (b - breed).max(0.0));
        let clip = Some(Clip { rect: vel.in_beeld(vak(0.0, 0.0, b, hoog)), radii: [0.0; 4] });
        vel.groep(Place { clip, ..Place::default() }, |vel| {
            vel.groep(Place::moved(vec2(x, hoog * (1.0 - zacht_uit(zicht)))), |vel| {
                vel.vlak(vak(0.0, 0.0, breed, RUITER_HOOG), inkt(*vlakkleur, 0.9));
                vel.vlak(vak(0.0, 0.0, 8.0, RUITER_HOOG), inkt(p.kleur, 1.0));
                vel.schrijf_in(vak(24.0, 0.0, naam_b, RUITER_HOOG), kort, naam, Uitlijning::Links);
                vel.schrijf_in(vak(40.0 + naam_b, 0.0, getal_b, RUITER_HOOG), &zetels, getal, Uitlijning::Links);
                vel.vlak(vak(breed / 2.0 - 1.0, RUITER_HOOG, 2.0, RUITER_PUNT), met_dekking(WIT, 0.7));
            });
        });
    }
}

/// Bij welke Partij het label boven de strook nu is, waar zijn midden is en hoe ver het in beeld is (0 tot 1). Per
/// beurt schuift het in 0,35 seconde in beeld en rijdt het zacht naar het midden van die Partij; zonder beurt zakt het
/// in 0,4 seconde weg.
fn rijd(m: &Meeloop, partijen: &[Ruiterpartij]) -> Option<(usize, f32, f32)> {
    let mut bij: Option<(usize, f32)> = None;
    let mut zicht = 0f32;
    let mut klok = 0.0;
    let nu = m.tijd;
    let einde = nu.min(m.eind);
    for (stap, kleur) in m.opbouw.stappen.iter().enumerate() {
        let begin = m.opbouw.begin(stap);
        if begin >= einde {
            break;
        }
        let tot = (begin + m.opbouw.lengte(stap)).min(einde);
        zicht = (zicht - (begin - klok) / 0.4).max(0.0);
        match partijen.iter().position(|p| p.kleur == *kleur) {
            Some(i) => {
                let doel = partijen[i].midden;
                let van = bij.map_or(doel, |(_, x)| x);
                bij = Some((i, doel + (van - doel) * (-(tot - begin) * 7.0).exp()));
                zicht = (zicht + (tot - begin) / 0.35).min(1.0);
            }
            None => zicht = (zicht - (tot - begin) / 0.4).max(0.0),
        }
        klok = tot;
    }
    zicht = (zicht - (nu - klok) / 0.4).max(0.0);
    bij.filter(|_| zicht > 0.0).map(|(i, x)| (i, x, zicht))
}

#[cfg(test)]
mod tests {
    use super::*;
    use gedeeld::sjabloon::Opbouwwijze;

    fn kleur(r: u8) -> Kleur {
        Kleur { r, g: 0, b: 0 }
    }

    /// Partij 1 met 4 Zetels links en Partij 2 met 6 Zetels rechts, op een strook van 100 pixels.
    fn proef() -> (Opbouw, Vec<Ruiterpartij<'static>>) {
        let naar: Vec<_> = [vec![Some(kleur(1)); 4], vec![Some(kleur(2)); 6]].concat();
        let rang: Vec<usize> = (0..10).collect();
        let partijen = vec![
            Ruiterpartij { kleur: kleur(1), zetels: 4, label: None, midden: 20.0 },
            Ruiterpartij { kleur: kleur(2), zetels: 6, label: None, midden: 70.0 },
        ];
        (Opbouw::nieuw(&naar, &rang, 1.0, Opbouwwijze::Vullen), partijen)
    }

    #[test]
    fn het_label_rijdt_per_beurt_naar_de_partij_en_zakt_na_de_opbouw_weg() {
        let (o, p) = proef();
        let eind = o.duur();
        let op = |tijd: f32| rijd(&Meeloop { opbouw: &o, tijd, eind }, &p);
        assert_eq!(op(0.2), None, "in de inleiding nog niets");
        // de grootste Partij eerst, meteen op haar plek
        let (i, x, zicht) = op(o.begin(0) + 0.1).unwrap();
        assert_eq!((i, x), (1, 70.0));
        assert!(zicht > 0.0 && zicht < 1.0);
        // dan naar links, zonder sprong bij de wissel
        let (voor, na) = (op(o.begin(1) - 0.001).unwrap(), op(o.begin(1) + 0.001).unwrap());
        assert_eq!((voor.0, na.0), (1, 0));
        assert!((voor.1 - na.1).abs() < 1.0, "{} {}", voor.1, na.1);
        let laat = op(o.begin(1) + 0.6).unwrap();
        assert!((laat.1 - 20.0).abs() < 1.0 && laat.2 == 1.0, "{laat:?}");
        assert_eq!(op(eind + 0.5), None);
        // overslaan: het label zakt weg vanaf dat moment
        let gestopt = |tijd| rijd(&Meeloop { opbouw: &o, tijd, eind: o.begin(0) + 0.5 }, &p);
        assert_eq!(gestopt(o.begin(0) + 0.5).unwrap().2, 1.0);
        assert!((gestopt(o.begin(0) + 0.7).unwrap().2 - 0.5).abs() < 1e-3);
    }

    #[test]
    fn de_strook_vult_en_telt_mee_met_de_opbouw_en_is_erna_vol() {
        let (o, _) = proef();
        let eind = o.duur();
        let mee = |tijd| Strooktijd::Mee(Meeloop { opbouw: &o, tijd, eind });
        assert_eq!(mee(0.0).vakje(4, kleur(2), 0.0), 0.0);
        assert_eq!(mee(0.0).score(kleur(2), 6), (0.0, 0));
        let half = mee(o.begin(0) + 0.5);
        assert!(half.vakje(4, kleur(2), 0.0) > half.vakje(9, kleur(2), 1.0));
        assert!((1..6).contains(&half.score(kleur(2), 6).1));
        assert_eq!(half.score(kleur(1), 4).1, 0, "nog niet aan de beurt");
        assert_eq!(half.aan_de_beurt().map(|(k, _)| k), Some(kleur(2)));
        for klaar in [mee(eind), Strooktijd::Vol] {
            assert_eq!((klaar.vakje(0, kleur(1), 0.0), klaar.score(kleur(1), 4)), (1.0, (1.0, 4)));
            assert_eq!(klaar.aan_de_beurt(), None);
        }
        assert_eq!(Strooktijd::Wacht.vakje(0, kleur(1), 0.0), 0.0);
    }
}

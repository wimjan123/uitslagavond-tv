//! De twee helften van het vel bevatten de nieuwe en de vorige uitslag.
//! Onder de kop is ruimte voor de volledige verdeling zodra de boog open is.
use super::inhoud::{Beeld, Fractie, Inhoud, Provincie};
use crate::layout2d::vel::{Vel, inkt, vak};
use gedeeld::ar::provincienaam;
use gedeeld::podiumbeeld::{VERLIES, WINST, met_teken};
use gedeeld::sjabloon::{Stijl, Uitlijning};
use glam::Vec2;
use heaven_asset::{Border, Fill, Gradient, Mix, Stroke};

pub const VLAK: [f32; 4] = [3., 1212., 3196., 324.];
pub const KOP: [f32; 4] = [2., 2., 1780., 242.];
pub const CIJFERS: [f32; 4] = [2., 250., 1780., 270.];
pub const TOTAAL: [f32; 4] = [2., 2., 1780., 334.];
pub const BRON: [f32; 4] = [2., 350., 1780., 110.];
pub const PROVINCIE: [f32; 4] = [2., 2., 1072., 230.];
pub const STATUS: [f32; 4] = [1090., 2., 690., 104.];
pub const SINDS: [f32; 4] = [1090., 120., 690., 104.];
pub const BALK: [f32; 4] = [3456., 1290., 112., 132.];
pub const TABEL: [f32; 4] = [2., 552., 1120., 644.];
pub const KAMER: [f32; 4] = [2., 552., 1780., 535.];
pub const GRENS: [f32; 4] = [752., 1096., 1026., 92.];
pub const OUD: f32 = 1796.;
pub const DICHT: [f32; 4] = [3240., 1210., 82., 272.];
pub const OPEN: [f32; 4] = [3340., 1210., 82., 272.];
pub const WIT: [f32; 4] = [3460., 1220., 30., 30.];

fn kamer(v: &mut Vel, rijen: &[Fractie], stijl: &Stijl) {
    let k = &stijl.kleuren;
    let l = &stijl.lettertypes;
    let max = f32::from(rijen.first().map_or(1, |r| r.zetels.max(1)));
    let aantal = rijen.len().div_ceil(2).max(1);
    let [_, _, breedte, hoogte] = KAMER;
    let h = ((hoogte - 10.) / aantal as f32).min(100.);
    let kolom = breedte / 2. + 22.;
    let breed = kolom - 65.;
    let begin = 253.;
    let maat = (h * 0.64).min(57.);
    for (i, p) in rijen.iter().enumerate() {
        let x = 14. + (i / aantal) as f32 * kolom;
        let y = 558. + (i % aantal) as f32 * h;
        v.vlak(vak(x, y, breed, 2.), inkt(k.hoofd, 0.25));
        let naam = v.letter(&l.cijfers, maat, inkt(k.tekst, 1.));
        let naam = v.passend(&p.naam, naam, begin - 16.);
        v.schrijf(x, y + h / 2. - naam.regel() / 2., &p.naam, naam);
        let lengte = (breed - begin - 87.) * f32::from(p.zetels) / max;
        v.vlak(vak(x + begin, y + h * 0.32, lengte, h * 0.36), inkt(p.kleur, 1.));
        let cijfer = v.letter(&l.cijfers, maat, inkt(k.tekst, 1.));
        v.schrijf_in(vak(x + breed - 75., y, 75., h), &p.zetels.to_string(), cijfer, Uitlijning::Rechts);
    }
}

fn koplopers(v: &mut Vel, alle: &[Provincie], stijl: &Stijl) {
    let k = &stijl.kleuren;
    let l = &stijl.lettertypes;
    for (i, p) in alle.iter().enumerate() {
        let x = 14. + (i / 6) as f32 * 582.;
        let y = 558. + (i % 6) as f32 * 105.;
        v.vlak(vak(x, y, 517., 2.), inkt(k.hoofd, 0.26));
        let naam = provincienaam(p.code);
        let letter = v.letter(&l.cijfers, 43., inkt(k.tekst, 1.));
        let provincie = v.passend(&naam, letter, 278.);
        v.schrijf(x, y + 53. - provincie.regel() / 2., &naam, provincie);
        let kop = match p.kop.as_slice() {
            [] => "Nog open".into(),
            [a] => a.naam.clone(),
            [a, b] => format!("{} / {}", a.naam, b.naam),
            _ => "Gelijk".into(),
        };
        let fractie = v.passend(&kop, letter, 188.);
        v.vlak(vak(x + 291., y + 34., 18., 38.), inkt(p.kleur(), 1.));
        v.schrijf(x + 324., y + 53. - fractie.regel() / 2., &kop, fractie);
    }
}

// Houd de naam en het zeteltal bij elkaar, ook bij een gedeelde plaats.
fn score(v: &mut Vel, cijfers: &[Fractie], stijl: &Stijl) {
    let wit = inkt(stijl.kleuren.tekst, 1.);
    let naam = v.letter(&stijl.lettertypes.cijfers, 123., wit);
    let getal = naam.op(201.);
    let rijen = cijfers.iter().map(|p| (&p.naam, p.zetels.to_string(), p.kleur)).collect::<Vec<_>>();
    let breed = rijen.iter().map(|(n, z, _)| 112. + v.breed(n, naam) + v.breed(z, getal)).sum::<f32>()
        + 142. * rijen.len().saturating_sub(1) as f32;
    let s = (1720. / breed.max(1.)).min(1.);
    let mut x = 20.;
    for (n, z, kleur) in &rijen {
        let rij = [(n.as_str(), naam.op(naam.grootte * s)), (z.as_str(), getal.op(getal.grootte * s))];
        let h = 132. * s;
        v.vlak(vak(x, 394. - h / 2., 30. * s, h), inkt(*kleur, 1.));
        x += 68. * s;
        v.schrijf_rij_midden(x, 250., 270., &rij, 44. * s);
        x += v.rijmaat(&rij, 44. * s).x + 142. * s;
    }
}

/// Twee kolommen in leesvolgorde. Iedere regel heeft drie losse uitsneden
/// zodat de aantallen kunnen opschuiven om plaats te maken voor het verschil.
pub struct Kolommen {
    pub hoogte: usize,
    nu: usize,
}

impl Kolommen {
    pub fn nieuw(rijen: &[Fractie]) -> Self {
        Self { hoogte: rijen.len().div_ceil(2).max(1), nu: rijen.partition_point(|p| p.zetels > 0) }
    }

    pub fn links(&self) -> usize {
        self.nu.div_ceil(2)
    }

    pub fn plek(&self, i: usize) -> (usize, usize) {
        let links = self.links();
        // Zetelverlies tot nul verandert de volgorde op het podium niet.
        if i < links {
            (0, i)
        } else if i < self.nu {
            (1, i - links)
        } else {
            (i % 2, i / 2)
        }
    }

    pub fn vakken(&self, i: usize) -> [[f32; 4]; 3] {
        let (kolom, rij) = self.plek(i);
        let stap = (948. / self.hoogte as f32).floor().min(134.);
        let x = 4. + kolom as f32 * 888.;
        let y = 246. + rij as f32 * stap;
        [[x, y, 352., stap - 4.], [x + 368., y, 172., stap - 4.], [x + 558., y, 214., stap - 4.]]
    }
}

fn staten(v: &mut Vel, inhoud: &Inhoud, stijl: &Stijl, sinds: Option<u16>) {
    let l = &stijl.lettertypes;
    let k = &stijl.kleuren;
    let wit = inkt(k.tekst, 1.);
    let [x, y, b, h] = PROVINCIE;
    let kop = v.letter(&l.kop, 182., inkt(k.hoofd, 1.));
    let kop = v.passend(&inhoud.kop, kop, b - 20.);
    v.schrijf_in(vak(x, y, b, h), &inhoud.kop, kop, Uitlijning::Midden);
    let [x, y, b, h] = STATUS;
    let label = v.letter(&l.cijfers, 61., inkt(k.tekst, 0.9));
    let label = v.passend(&inhoud.label, label, b - 72.);
    let begin = x + (b - v.breed(&inhoud.label, label) - 60.) / 2.;
    v.streken.push(Stroke::line(
        v.hoek + Vec2::new(begin + 4., y + 76.),
        v.hoek + Vec2::new(begin + 28., y + 28.),
        15.,
        inkt(k.accent, 1.),
    ));
    v.schrijf_in(vak(begin + 60., y, b - 60., h), &inhoud.label, label, Uitlijning::Links);
    if let Some(jaar) = sinds {
        let [x, y, b, h] = SINDS;
        let tekst = format!("sinds {jaar}");
        let stukken = [
            ("+", v.letter(&l.cijfers, 72., inkt(WINST, 1.))),
            ("−", v.letter(&l.cijfers, 72., inkt(VERLIES, 1.))),
            (tekst.as_str(), v.letter(&l.tekst, 61., inkt(k.hoofd, 1.))),
        ];
        let maat = v.rijmaat(&stukken, 16.);
        v.schrijf_rij_midden(x + (b - maat.x) * 0.5, y, h, &stukken, 16.);
    }
    let kolommen = Kolommen::nieuw(&inhoud.cijfers);
    for (i, p) in inhoud.cijfers.iter().enumerate() {
        let [naam, getal, verschil] = kolommen.vakken(i);
        let koploper = p.zetels == inhoud.cijfers[0].zetels;
        let [x, y, b, h] = naam;
        let gewicht = if koploper { &l.cijfers } else { &l.tekst };
        let letter = v.letter(gewicht, h * if koploper { 0.72 } else { 0.66 }, wit);
        let letter = v.passend(&p.naam, letter, b - if p.zetels > 9 { 76. } else { 40. });
        v.schrijf_in(vak(x + 4., y, b - 4., h), &p.naam, letter, Uitlijning::Links);
        let [x, y, b, h] = getal;
        let n = p.zetels.to_string();
        let cijfer = v.letter(&l.cijfers, h * if koploper { 0.9 } else { 0.8 }, wit);
        let cijfer = v.passend(&n, cijfer, b - 12.);
        v.schrijf_in(vak(x, y, b - 4., h), &n, cijfer, Uitlijning::Rechts);
        if let Some(d) = p.verschil.filter(|&d| d != 0) {
            let [x, y, b, h] = verschil;
            let kleur = if d > 0 { WINST } else { VERLIES };
            let delta = v.letter(&l.cijfers, h * 0.63, inkt(kleur, 1.));
            let tekst = met_teken(d);
            let delta = v.passend(&tekst, delta, b - 12.);
            v.schrijf_in(vak(x + 4., y, b - 4., h), &tekst, delta, Uitlijning::Links);
        }
    }
}

fn tekst(v: &mut Vel, inhoud: &Inhoud, stijl: &Stijl) {
    if let Beeld::Staten { sinds, .. } = inhoud.beeld {
        return staten(v, inhoud, stijl, sinds);
    }
    let k = &stijl.kleuren;
    let l = &stijl.lettertypes;
    let accent = inkt(k.accent, 1.);
    let kop = v.letter(&l.kop, 174., inkt(k.hoofd, 1.));
    let label = v.letter(&l.cijfers, 51., inkt(k.hoofd, 1.));
    let totaal = match inhoud.beeld {
        Beeld::Kabinet(n) => Some(n.to_string()),
        Beeld::Onvolledig(n) => Some(format!("{n}/{}", super::AANTAL)),
        _ => None,
    };
    if let Some(totaal) = totaal {
        let getal = v.letter(&l.cijfers, 306., inkt(k.tekst, 1.));
        let breed = v.breed(&totaal, getal);
        let kop = v.passend(&inhoud.kop, kop.op(164.), 1650. - breed);
        v.schrijf_in(vak(14., 27., 1752., 310.), &inhoud.kop, kop, Uitlijning::Links);
        v.schrijf_in(vak(14., 2., 1752., 334.), &totaal, getal, Uitlijning::Rechts);
        v.streken.push(Stroke::line(v.hoek + Vec2::new(27., 428.), v.hoek + Vec2::new(53., 382.), 16., accent));
        v.schrijf_in(vak(86., 350., 1660., 110.), &inhoud.label, label.op(58.), Uitlijning::Links);
    } else {
        let breed = v.breed(&inhoud.label, label);
        let kop = v.passend(&inhoud.kop, kop, 1590. - breed);
        v.schrijf_in(vak(14., 2., 1726., 242.), &inhoud.kop, kop, Uitlijning::Links);
        let x = 1740. - breed;
        v.streken.push(Stroke::line(v.hoek + Vec2::new(x - 54., 149.), v.hoek + Vec2::new(x - 32., 111.), 14., accent));
        v.schrijf_in(vak(x, 9., breed, 242.), &inhoud.label, label, Uitlijning::Links);
        score(v, &inhoud.cijfers, stijl);
    }
    match &inhoud.beeld {
        Beeld::Overzicht(alle) => koplopers(v, alle, stijl),
        Beeld::Kamer(rijen) => kamer(v, rijen, stijl),
        _ => {}
    }
    if !inhoud.zetels.is_empty() {
        let grens = v.letter(&l.cijfers, 76., accent);
        v.schrijf_in(
            vak(GRENS[0], GRENS[1], GRENS[2], GRENS[3]),
            &format!("Meerderheid {}", super::DREMPEL),
            grens,
            Uitlijning::Midden,
        );
    }
}

pub fn teken(v: &mut Vel, inhoud: &Inhoud, vorige: Option<&Inhoud>, stijl: &Stijl) {
    tekst(v, inhoud, stijl);
    if let Some(oud) = vorige {
        v.hoek.x = OUD;
        tekst(v, oud, stijl);
        v.hoek.x = 0.;
    }
    let k = &stijl.kleuren;
    // Eén brede lichtval linksboven. De schuine lijn volgt de hoek van
    // het oranje streepje, ook na uitrekken van het vel naar 16:9.
    let lijn = stijl.zetellijnstijl();
    let plaat = vak(0., 1209., 3202., 330.);
    let stops = vec![(0., inkt(k.achtergrond, 1.)), (0.50, inkt(k.vlak, 1.)), (1., inkt(lijn.eindkleur, 1.))];
    v.rond(plaat, 0., Fill::Gradient(Gradient { angle: 2.2, stops, mix: Mix::Oklab }));
    let uitloop = inkt(lijn.gloed, 0.).map(|kanaal| kanaal * 0.53);
    let stops = vec![(0., inkt(lijn.gloed, 0.38)), (0.45, uitloop)];
    v.rond(plaat, 0., Fill::Gradient(Gradient { angle: 2.9, stops, mix: Mix::Oklab }));
    let stops = [
        (0., 0.),
        (0.210, 0.),
        (0.211, 0.036),
        (0.216, 0.036),
        (0.217, 0.12),
        (0.218, 0.036),
        (0.252, 0.036),
        (0.253, 0.),
        (1., 0.),
    ]
    .map(|(x, a)| (x, inkt(k.hoofd, a)))
    .to_vec();
    v.rond(plaat, 0., Fill::Gradient(Gradient { angle: 2.79, stops, mix: Mix::Oklab }));
    let [x, y, b, h] = BALK;
    let stops = vec![(0., [1.; 4]), (1., [0.89, 0.89, 0.89, 1.])];
    v.rond(
        vak(x - 1., y - 1., b + 2., h + 2.),
        0.,
        Fill::Gradient(Gradient { angle: std::f32::consts::PI, stops, mix: Mix::Oklab }),
    );
    let [x, y, b, h] = DICHT;
    v.vlak(vak(x - 1., y - 1., b + 2., h + 2.), [1.; 4]);
    let [x, y, b, h] = OPEN;
    v.streken.push(Stroke::Card {
        rect: vak(x + 2., y + 2., b - 4., h - 4.),
        radii: [0.; 4],
        fill: Fill::Ink([1., 1., 1., 0.08]),
        border: Some(Border { wide: 9., ink: [1.; 4] }),
    });
    v.vlak(vak(3452., 1212., 46., 46.), [1.; 4]);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn nulzetels_vullen_de_kolommen_aan_zonder_bestaande_rijen_te_verplaatsen() {
        for nu in 1_usize..=55 {
            let podium = Kolommen { nu, hoogte: nu.div_ceil(2) };
            for weg in 0..=16 {
                let vol = Kolommen { nu, hoogte: (nu + weg).div_ceil(2) };
                let mut plekken = BTreeSet::new();
                for i in 0..nu + weg {
                    let (kolom, rij) = vol.plek(i);
                    assert!(kolom < 2 && rij < vol.hoogte);
                    assert!(plekken.insert((kolom, rij)));
                    if i < nu {
                        assert_eq!(podium.plek(i), (kolom, rij));
                    }
                    for [x, y, b, h] in vol.vakken(i) {
                        assert!(x + b < OUD && y >= PROVINCIE[1] + PROVINCIE[3] && y + h < VLAK[1]);
                    }
                }
            }
        }
    }
}

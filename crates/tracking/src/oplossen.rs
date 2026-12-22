//! Van teruggevonden punten naar een camera: Gauss-Newton met weinig gewicht voor uitschieters.

use glam::{DMat3, DQuat, DVec3};

use crate::zoeken::Gezien;
use crate::{Beeld, Kijk, Opstelling};

/// Draaiing (3), zoom (1) en plek (3).
const N: usize = 7;
/// Hoe sterk zoom en plek aan de verwachte beweging vastzitten, in verhouding tot de punten.
const ZOOM_VAST: f64 = 40_000.0;
const PLEK_VAST: f64 = 2_000.0;
/// Zoveel meter mag de plek onzeker zijn als de tracker de camera net terugvond.
const PLEK_ONZEKER: f64 = 0.02;

/// Trekt de beweging van twee beelden een beeld verder door.
pub fn doortrekken(van: &Kijk, naar: &Kijk) -> Kijk {
    let stap = DQuat::from_mat3(&(naar.draaiing * van.draaiing.transpose()));
    Kijk {
        positie: naar.positie + (naar.positie - van.positie),
        draaiing: DMat3::from_quat((stap * DQuat::from_mat3(&naar.draaiing)).normalize()),
        half: naar.half * (naar.half / van.half).clamp(0.9, 1.1),
    }
}

fn verschuif(k: &Kijk, d: &[f64; N]) -> Kijk {
    let draai = DQuat::from_scaled_axis(DVec3::new(d[0], d[1], d[2]));
    Kijk {
        draaiing: DMat3::from_quat((DQuat::from_mat3(&k.draaiing) * draai).normalize()),
        half: k.half * d[3].clamp(-0.5, 0.5).exp(),
        positie: k.positie + k.draaiing * DVec3::new(d[4], d[5], d[6]),
    }
}

/// Met `verwacht` ligt `begin` al dicht bij de echte stand; met `keur` valt een oplossing af waarvan
/// de plek niet zeker is. De camera waarbij de punten het best passen, hoeveel punten binnen `grens` pixels liggen, en de
/// middelste fout daarvan.
pub fn los_op(gezien: &[Gezien], begin: &Kijk, statief: DVec3, opstelling: Opstelling, grens: f64, beeld: &Beeld, verwacht: bool, keur: bool) -> Option<(Kijk, usize, f64)> {
    if gezien.len() < 8 {
        return None;
    }
    let (b, h) = (beeld.breedte, beeld.hoogte);
    let mut kijk = *begin;
    if opstelling == Opstelling::Statief {
        kijk.positie = statief;
    }
    let vrij = if opstelling == Opstelling::Statief { 4 } else { N };
    let fouten = |k: &Kijk| -> Vec<f64> {
        gezien.iter().map(|g| k.in_beeld(g.plek, b, h).map_or(1e3, |p| (p - g.pixel).length())).collect()
    };
    let middelste = |mut v: Vec<f64>| -> f64 {
        let i = v.len() / 2;
        *v.select_nth_unstable_by(i, f64::total_cmp).1
    };
    // Rijden zie je aan het verschil tussen dichtbij en ver weg. Er zijn altijd meer punten op de wand
    // dan op de tafel: laat beide groepen even zwaar tellen.
    let afstand: Vec<f64> = gezien.iter().map(|g| (g.plek - kijk.positie).length()).collect();
    let grens_dichtbij = 0.8 * middelste(afstand.clone());
    let dichtbij: Vec<bool> = afstand.iter().map(|a| *a < grens_dichtbij).collect();
    let aantal_dichtbij = dichtbij.iter().filter(|d| **d).count();
    let zwaarder = if opstelling == Opstelling::Rijdt {
        ((gezien.len() - aantal_dichtbij) as f64 / aantal_dichtbij.max(1) as f64).clamp(1.0, 8.0)
    } else {
        1.0
    };
    // van ruim naar streng: eerst mag elk punt meedoen, dan alleen wat bij de rest past
    let mut maat = middelste(fouten(&kijk)).clamp(2.0, 60.0);
    for ronde in 0..24 {
        let (mut a, mut r) = ([[0.0f64; N]; N], [0.0f64; N]);
        for (g, dichtbij) in gezien.iter().zip(&dichtbij) {
            let Some((afgeleide, u, v)) = afgeleiden(g.plek, &kijk, h) else { continue };
            let (eu, ev) = (b as f64 / 2.0 + u - g.pixel.x, h as f64 / 2.0 + v - g.pixel.y);
            let e2 = (eu * eu + ev * ev) / (maat * maat);
            let gewicht = if *dichtbij { zwaarder } else { 1.0 } * g.gelijkenis * g.gelijkenis / ((1.0 + e2) * (1.0 + e2));
            for i in 0..vrij {
                r[i] -= gewicht * (afgeleide[i][0] * eu + afgeleide[i][1] * ev);
                for j in 0..vrij {
                    a[i][j] += gewicht * (afgeleide[i][0] * afgeleide[j][0] + afgeleide[i][1] * afgeleide[j][1]);
                }
            }
        }
        for (i, rij) in a.iter_mut().enumerate().take(vrij) {
            // zonder houvast blijft een richting staan waar hij was
            rij[i] += if i >= 4 { 40.0 } else { 1e-3 };
        }
        if verwacht && vrij == N {
            // inzoomen en naar voren rijden lijken op elkaar. Een camera doet geen van beide met een
            // ruk, dus bij twijfel blijft hij bij wat de beweging van de vorige beelden voorspelt.
            let zoom = (kijk.half / begin.half).ln();
            a[3][3] += ZOOM_VAST;
            r[3] -= ZOOM_VAST * zoom;
            let weg = kijk.draaiing.transpose() * (kijk.positie - begin.positie);
            for (k, w) in weg.to_array().into_iter().enumerate() {
                a[4 + k][4 + k] += PLEK_VAST;
                r[4 + k] -= PLEK_VAST * w;
            }
        }
        let stap = stelsel(&mut a, &mut r, vrij)?;
        kijk = verschuif(&kijk, &stap);
        maat = (maat * 0.6).max(grens);
        if ronde > 6 && stap.iter().all(|s| s.abs() < 1e-7) {
            break;
        }
    }
    let alle = fouten(&kijk);
    // past de tafel niet, dan klopt de plek van de camera niet, hoe goed de wand ook past
    let tafel = alle.iter().zip(&dichtbij).filter(|(e, d)| **d && **e < grens * 2.0).count();
    if keur && opstelling == Opstelling::Rijdt && aantal_dichtbij >= 8 && tafel * 5 < aantal_dichtbij * 2 {
        return None;
    }
    let binnen: Vec<f64> = alle.iter().copied().filter(|e| *e < grens * 2.0).collect();
    if binnen.is_empty() || !kijk.positie.is_finite() || !(0.01..3.0).contains(&kijk.half) {
        return None;
    }
    let n = binnen.len();
    let fout = middelste(binnen);
    // zonder vorige beelden moeten de punten zelf zeggen waar de camera staat
    if keur && vrij == N && !verwacht {
        let passend: Vec<&Gezien> = gezien.iter().zip(&alle).filter(|(_, e)| **e < grens * 2.0).map(|(g, _)| g).collect();
        if onzekerheid(&passend, &kijk, h)? * fout.max(0.1) > PLEK_ONZEKER {
            return None;
        }
    }
    Some((kijk, n, fout))
}

/// Hoeveel meter de plek van de camera ernaast kan zitten per pixel fout in de punten. Groot als
/// alle punten ongeveer even ver weg zijn: dan lijken rijden, draaien en inzoomen op elkaar.
fn onzekerheid(gezien: &[&Gezien], kijk: &Kijk, h: usize) -> Option<f64> {
    let mut a = [[0.0f64; N]; N];
    for g in gezien {
        let (d, _, _) = afgeleiden(g.plek, kijk, h)?;
        for i in 0..N {
            for j in 0..N {
                a[i][j] += d[i][0] * d[j][0] + d[i][1] * d[j][1];
            }
        }
    }
    let mut som = 0.0;
    for k in 4..N {
        let mut r = [0.0; N];
        r[k] = 1.0;
        som += stelsel(&mut a.clone(), &mut r, N)?[k];
    }
    Some(som.max(0.0).sqrt())
}

/// Hoe een punt in beeld verschuift per stap van [`verschuif`], en waar het staat vanaf het midden.
fn afgeleiden(plek: DVec3, kijk: &Kijk, h: usize) -> Option<([[f64; 2]; N], f64, f64)> {
    let brandpunt = h as f64 / 2.0 / kijk.half;
    let c = kijk.draaiing.transpose() * (plek - kijk.positie);
    if c.z > -0.05 {
        return None;
    }
    let (u, v) = (-brandpunt * c.x / c.z, brandpunt * c.y / c.z);
    let mut uit = [[0.0; 2]; N];
    for (k, as_) in [DVec3::X, DVec3::Y, DVec3::Z].into_iter().enumerate() {
        for (i, d) in [(k, -as_.cross(c)), (k + 4, -as_)] {
            uit[i] = [-brandpunt * (d.x - c.x * d.z / c.z) / c.z, brandpunt * (d.y - c.y * d.z / c.z) / c.z];
        }
    }
    uit[3] = [-u, -v];
    Some((uit, u, v))
}

/// Lost het stelsel op met vegen en wisselen van rijen.
fn stelsel(a: &mut [[f64; N]; N], r: &mut [f64; N], n: usize) -> Option<[f64; N]> {
    for i in 0..n {
        let p = (i..n).max_by(|&p, &q| a[p][i].abs().total_cmp(&a[q][i].abs()))?;
        if a[p][i].abs() < 1e-12 {
            return None;
        }
        a.swap(i, p);
        r.swap(i, p);
        for j in i + 1..n {
            let f = a[j][i] / a[i][i];
            for k in i..n {
                a[j][k] -= f * a[i][k];
            }
            r[j] -= f * r[i];
        }
    }
    let mut x = [0.0; N];
    for i in (0..n).rev() {
        x[i] = (r[i] - (i + 1..n).map(|k| a[i][k] * x[k]).sum::<f64>()) / a[i][i];
    }
    Some(x)
}

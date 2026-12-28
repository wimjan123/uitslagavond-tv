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

#[inline]
fn middelste_in_plaats(v: &mut [f64]) -> f64 {
    let i = v.len() / 2;
    *v.select_nth_unstable_by(i, f64::total_cmp).1
}

/// Met `verwacht` ligt `begin` al dicht bij de echte stand; met `keur` valt een oplossing af waarvan
/// de plek niet zeker is. De camera waarbij de punten het best passen, hoeveel punten binnen `grens` pixels liggen, en de
/// middelste fout daarvan.
#[allow(clippy::too_many_arguments)]
pub fn los_op(gezien: &[Gezien], begin: &Kijk, statief: DVec3, opstelling: Opstelling, grens: f64, beeld: &Beeld, verwacht: bool, keur: bool) -> Option<(Kijk, usize, f64)> {
    let len = gezien.len();
    if len < 8 {
        return None;
    }
    let (b, h) = (beeld.breedte, beeld.hoogte);
    let (half_b, half_h) = (b as f64 / 2.0, h as f64 / 2.0);
    let mut kijk = *begin;
    if opstelling == Opstelling::Statief {
        kijk.positie = statief;
    }
    let vrij = if opstelling == Opstelling::Statief { 4 } else { N };

    // Hergebruik dezelfde buffers om per-stap allocaties te vermijden.
    let mut buf = Vec::with_capacity(len);
    let mut scratch = Vec::with_capacity(len);

    // Rijden zie je aan het verschil tussen dichtbij en ver weg. Er zijn altijd meer punten op de wand
    // dan op de tafel: laat beide groepen even zwaar tellen.
    buf.extend(gezien.iter().map(|g| (g.plek - kijk.positie).length()));
    scratch.extend_from_slice(&buf);
    let grens_dichtbij = 0.8 * middelste_in_plaats(&mut scratch);
    let mut dichtbij = Vec::with_capacity(len);
    let mut aantal_dichtbij = 0usize;
    for &a in &buf {
        let d = a < grens_dichtbij;
        if d {
            aantal_dichtbij += 1;
        }
        dichtbij.push(d);
    }
    let zwaarder = if opstelling == Opstelling::Rijdt {
        ((len - aantal_dichtbij) as f64 / aantal_dichtbij.max(1) as f64).clamp(1.0, 8.0)
    } else {
        1.0
    };

    let vul_fouten = |k: &Kijk, uit: &mut Vec<f64>| {
        uit.clear();
        let naar = k.draaiing.transpose();
        let brandpunt = half_h / k.half;
        let pos = k.positie;
        for g in gezien {
            let p = naar * (g.plek - pos);
            let e = if p.z > -0.05 {
                1e3
            } else {
                let inv_z = 1.0 / p.z;
                let dx = half_b - brandpunt * p.x * inv_z - g.pixel.x;
                let dy = half_h + brandpunt * p.y * inv_z - g.pixel.y;
                (dx * dx + dy * dy).sqrt()
            };
            uit.push(e);
        }
    };

    // van ruim naar streng: eerst mag elk punt meedoen, dan alleen wat bij de rest past
    vul_fouten(&kijk, &mut buf);
    let mut maat = middelste_in_plaats(&mut buf).clamp(2.0, 60.0);
    for ronde in 0..24 {
        let (mut a, mut r) = ([[0.0f64; N]; N], [0.0f64; N]);
        let naar = kijk.draaiing.transpose();
        let brandpunt = half_h / kijk.half;
        let pos = kijk.positie;
        let inv_maat2 = 1.0 / (maat * maat);
        for (g, &dicht) in gezien.iter().zip(&dichtbij) {
            let Some((afgeleide, u, v)) = afgeleiden_met(g.plek, &naar, pos, brandpunt, vrij) else { continue };
            let (eu, ev) = (half_b + u - g.pixel.x, half_h + v - g.pixel.y);
            let e2 = (eu * eu + ev * ev) * inv_maat2;
            let inv = 1.0 / (1.0 + e2);
            let gewicht = if dicht { zwaarder } else { 1.0 } * g.gelijkenis * g.gelijkenis * inv * inv;
            for i in 0..vrij {
                let (di0, di1) = (afgeleide[i][0], afgeleide[i][1]);
                let wdi0 = gewicht * di0;
                let wdi1 = gewicht * di1;
                r[i] -= wdi0 * eu + wdi1 * ev;
                for j in i..vrij {
                    a[i][j] += wdi0 * afgeleide[j][0] + wdi1 * afgeleide[j][1];
                }
            }
        }
        // `a` is symmetrisch: spiegel de bovendriehoek naar onder.
        for i in 0..vrij {
            for j in i + 1..vrij {
                a[j][i] = a[i][j];
            }
            // zonder houvast blijft een richting staan waar hij was
            a[i][i] += if i >= 4 { 40.0 } else { 1e-3 };
        }
        if verwacht && vrij == N {
            // inzoomen en naar voren rijden lijken op elkaar. Een camera doet geen van beide met een
            // ruk, dus bij twijfel blijft hij bij wat de beweging van de vorige beelden voorspelt.
            let zoom = (kijk.half / begin.half).ln();
            a[3][3] += ZOOM_VAST;
            r[3] -= ZOOM_VAST * zoom;
            let weg = naar * (pos - begin.positie);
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
    vul_fouten(&kijk, &mut buf);
    let max_fout = grens * 2.0;
    // past de tafel niet, dan klopt de plek van de camera niet, hoe goed de wand ook past
    let mut tafel = 0usize;
    scratch.clear();
    for (&e, &d) in buf.iter().zip(&dichtbij) {
        if e < max_fout {
            scratch.push(e);
            if d {
                tafel += 1;
            }
        }
    }
    if keur && opstelling == Opstelling::Rijdt && aantal_dichtbij >= 8 && tafel * 5 < aantal_dichtbij * 2 {
        return None;
    }
    if scratch.is_empty() || !kijk.positie.is_finite() || !(0.01..3.0).contains(&kijk.half) {
        return None;
    }
    let n = scratch.len();
    let fout = middelste_in_plaats(&mut scratch);
    // zonder vorige beelden moeten de punten zelf zeggen waar de camera staat
    if keur && vrij == N && !verwacht {
        let passend: Vec<&Gezien> = gezien.iter().zip(&buf).filter(|(_, e)| **e < max_fout).map(|(g, _)| g).collect();
        if onzekerheid(&passend, &kijk, half_h)? * fout.max(0.1) > PLEK_ONZEKER {
            return None;
        }
    }
    Some((kijk, n, fout))
}

/// Hoeveel meter de plek van de camera ernaast kan zitten per pixel fout in de punten. Groot als
/// alle punten ongeveer even ver weg zijn: dan lijken rijden, draaien en inzoomen op elkaar.
fn onzekerheid(gezien: &[&Gezien], kijk: &Kijk, half_h: f64) -> Option<f64> {
    let naar = kijk.draaiing.transpose();
    let brandpunt = half_h / kijk.half;
    let pos = kijk.positie;
    let mut a = [[0.0f64; N]; N];
    for g in gezien {
        let (d, _, _) = afgeleiden_met(g.plek, &naar, pos, brandpunt, N)?;
        for i in 0..N {
            let (di0, di1) = (d[i][0], d[i][1]);
            for j in i..N {
                a[i][j] += di0 * d[j][0] + di1 * d[j][1];
            }
        }
    }
    for i in 0..N {
        for j in i + 1..N {
            a[j][i] = a[i][j];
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
#[inline]
fn afgeleiden_met(plek: DVec3, naar: &DMat3, pos: DVec3, brandpunt: f64, vrij: usize) -> Option<([[f64; 2]; N], f64, f64)> {
    let c = *naar * (plek - pos);
    if c.z > -0.05 {
        return None;
    }
    let inv_z = 1.0 / c.z;
    let fz = brandpunt * inv_z;
    let cx_iz = c.x * inv_z;
    let cy_iz = c.y * inv_z;
    let (u, v) = (-brandpunt * cx_iz, brandpunt * cy_iz);
    let mut uit = [[0.0; 2]; N];
    // d = -as × c:
    //   X: (0, c.z, -c.y)
    //   Y: (-c.z, 0, c.x)
    //   Z: (c.y, -c.x, 0)
    uit[0] = [fz * cx_iz * (-c.y), fz * (c.z + cy_iz * c.y)];
    uit[1] = [-fz * (-c.z - cx_iz * c.x), fz * (-cy_iz * c.x)];
    uit[2] = [-fz * c.y, -fz * c.x];
    uit[3] = [-u, -v];
    if vrij > 4 {
        // d = -as:
        //   X: (-1, 0, 0), Y: (0, -1, 0), Z: (0, 0, -1)
        uit[4] = [fz, 0.0];
        uit[5] = [0.0, -fz];
        uit[6] = [-fz * cx_iz, fz * cy_iz];
    }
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

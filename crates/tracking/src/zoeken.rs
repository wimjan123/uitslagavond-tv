//! Herkenbare punten kiezen in de referentie en ze terugvinden in een videobeeld.

use glam::{DMat3, DVec2, DVec3};

use crate::{Beeld, Kijk, Referentie};

/// Een punt in de studio dat goed te herkennen is.
pub struct Punt {
    /// Zijn plaats in de lijst van de tracker.
    pub nummer: usize,
    /// Uit welke referentie het komt.
    pub referentie: usize,
    pub plek: DVec3,
    /// Twee punten ernaast op hetzelfde vlak, voor hoe het stukje beeld vervormt.
    naast: [DVec3; 2],
    /// De plek in de referentie.
    pub pixel: DVec2,
    /// Of het er in de buurt maar één keer is.
    uniek: bool,
}

/// Een punt dat in het videobeeld is teruggevonden.
#[derive(Clone)]
pub struct Gezien {
    pub nummer: usize,
    pub plek: DVec3,
    pub pixel: DVec2,
    /// Hoe goed het stukje beeld lijkt, 0 tot 1.
    pub gelijkenis: f64,
}

/// Halve breedte van het stukje beeld rond een punt.
const HALF: i32 = 6;
const ZIJDE: usize = (2 * HALF + 1) as usize;
const VAK: usize = 48;
const PER_VAK: usize = 3;
const STAP: f64 = 6.0;
const LIJKT: f32 = 0.72;

/// Voegt de herkenbare punten van een referentie toe aan de lijst.
pub fn kies_punten(r: &Referentie, referentie: usize, punten: &mut Vec<Punt>) {
    let (b, h) = (r.beeld.breedte, r.beeld.hoogte);
    let marge = HALF as usize + 4;
    let diepte = |x: usize, y: usize| r.diepte[y * b + x];
    for vy in (marge..h - marge).step_by(VAK) {
        for vx in (marge..b - marge).step_by(VAK) {
            let mut beste: Vec<(f32, usize, usize)> = Vec::new();
            for y in (vy..(vy + VAK).min(h - marge)).step_by(2) {
                for x in (vx..(vx + VAK).min(b - marge)).step_by(2) {
                    if diepte(x, y) <= 0.0 {
                        continue;
                    }
                    let hoek = hoekigheid(&r.beeld, x, y);
                    if hoek > 20.0 {
                        beste.push((hoek, x, y));
                    }
                }
            }
            beste.sort_by(|a, b| b.0.total_cmp(&a.0));
            let mut gekozen: Vec<(usize, usize)> = Vec::new();
            for (_, x, y) in beste {
                if gekozen.len() == PER_VAK {
                    break;
                }
                if gekozen.iter().any(|&(p, q)| p.abs_diff(x) + q.abs_diff(y) < 14) || !vast_en_vlak(r, x, y) {
                    continue;
                }
                gekozen.push((x, y));
                let pixel = DVec2::new(x as f64 + 0.5, y as f64 + 0.5);
                let op = |dx: i32, dy: i32| {
                    let (i, j) = ((x as i32 + dx) as usize, (y as i32 + dy) as usize);
                    r.kijk.punt(DVec2::new(i as f64 + 0.5, j as f64 + 0.5), f64::from(diepte(i, j)), b, h)
                };
                let s = STAP as i32;
                punten.push(Punt { nummer: punten.len(), referentie, plek: op(0, 0), naast: [op(s, 0), op(0, s)], pixel, uniek: !herhaalt(&r.beeld, x, y) });
            }
        }
    }
}

/// De kleinste eigenwaarde van de structuur rond een pixel: hoog bij een hoek, laag langs een lijn.
fn hoekigheid(g: &Beeld, x: usize, y: usize) -> f32 {
    let (mut a, mut b, mut c) = (0.0, 0.0, 0.0);
    for j in y - 4..=y + 4 {
        for i in x - 4..=x + 4 {
            let dx = (g.op(i + 1, j) - g.op(i - 1, j)) * 0.5;
            let dy = (g.op(i, j + 1) - g.op(i, j - 1)) * 0.5;
            a += dx * dx;
            b += dx * dy;
            c += dy * dy;
        }
    }
    let (a, b, c) = (a / 81.0, b / 81.0, c / 81.0);
    ((a + c) - ((a - c) * (a - c) + 4.0 * b * b).sqrt()) * 0.5
}

/// Of hetzelfde stukje vlakbij nog eens voorkomt, zoals bij rijen lampjes: dan klopt een punt ook
/// als de camera een lampje verder kijkt.
fn herhaalt(g: &Beeld, x: usize, y: usize) -> bool {
    let mut stuk = [0.0f32; ZIJDE * ZIJDE];
    for (k, w) in stuk.iter_mut().enumerate() {
        *w = g.op(x + k % ZIJDE - HALF as usize, y + k / ZIJDE - HALF as usize);
    }
    if normaliseer(&mut stuk).is_none() {
        return true;
    }
    let ver = 44i32;
    (-ver..=ver).step_by(2).any(|dy| {
        (-ver..=ver).step_by(2).any(|dx| {
            let (i, j) = (x as i32 + dx, y as i32 + dy);
            dx.abs().max(dy.abs()) > 5
                && i >= HALF && j >= HALF && i < g.breedte as i32 - HALF && j < g.hoogte as i32 - HALF
                && lijkt(&stuk, g, i, j) > 0.9
        })
    })
}

/// Of het hele stukje rond de pixel vaststaat en op ongeveer één vlak ligt. Een hoek van twee
/// dingen op verschillende afstand verandert van vorm als de camera rijdt.
fn vast_en_vlak(r: &Referentie, x: usize, y: usize) -> bool {
    let d = |dx: i32, dy: i32| r.diepte[(y as i32 + dy) as usize * r.beeld.breedte + (x as i32 + dx) as usize];
    let m = d(0, 0);
    let s = HALF;
    [(-s, -s), (0, -s), (s, -s), (-s, 0), (s, 0), (-s, s), (0, s), (s, s)].iter().all(|&(i, j)| d(i, j) > 0.0)
        // aan weerszijden even veel dichterbij als verder weg
        && [(s, 0), (0, s), (s, s), (s, -s)].iter().all(|&(i, j)| (d(i, j) + d(-i, -j) - 2.0 * m).abs() < 0.012 * m)
}

/// Zoekt elk zichtbaar punt binnen `straal` pixels van waar het bij deze camera hoort te staan.
/// Hooguit `hoeveel` punten, gelijk verdeeld. Geeft ook hoeveel punten er te zien hadden moeten zijn.
pub fn zoek_punten<'a>(punten: &'a [Punt], r: &[Referentie], beeld: &Beeld, kijk: &Kijk, straal: i32, hoeveel: usize, uniek: bool) -> (Vec<Gezien>, usize) {
    let te_zien: Vec<&'a Punt> = punten
        .iter()
        .filter(|p| p.uniek || !uniek)
        .filter(|p| kijk.in_beeld(p.plek, beeld.breedte, beeld.hoogte).is_some_and(|q| {
            q.x > 9.0 && q.y > 9.0 && q.x < beeld.breedte as f64 - 9.0 && q.y < beeld.hoogte as f64 - 9.0
        }))
        .collect();
    // wat dichtbij is, zegt het meest over de plek van de camera: neem daar tot de helft van
    let ver = |p: &&'a Punt| (p.plek - kijk.positie).length();
    let gemiddeld = te_zien.iter().map(ver).sum::<f64>() / te_zien.len().max(1) as f64;
    let (dichtbij, verweg): (Vec<&'a Punt>, Vec<&'a Punt>) = te_zien.into_iter().partition(|p| ver(p) < 0.8 * gemiddeld);
    let kies = |p: &[&'a Punt], n: usize| -> Vec<&'a Punt> { p.iter().step_by(p.len().div_ceil(n.max(1)).max(1)).copied().collect() };
    let mut gekozen = kies(&dichtbij, hoeveel.div_ceil(2));
    gekozen.extend(kies(&verweg, hoeveel - gekozen.len()));
    let draden = std::thread::available_parallelism().map_or(1, |n| n.get().min(4));
    let deel = gekozen.len().div_ceil(draden).max(1);
    let gezien = std::thread::scope(|s| {
        let taken: Vec<_> = gekozen
            .chunks(deel)
            .map(|deel| s.spawn(move || deel.iter().filter_map(|p| zoek(p, r, beeld, kijk, straal)).collect::<Vec<_>>()))
            .collect();
        taken.into_iter().flat_map(|t| t.join().expect("zoektaak")).collect()
    });
    (gezien, gekozen.len())
}

fn zoek(p: &Punt, r: &[Referentie], beeld: &Beeld, kijk: &Kijk, straal: i32) -> Option<Gezien> {
    let (b, h) = (beeld.breedte, beeld.hoogte);
    let midden = kijk.in_beeld(p.plek, b, h)?;
    let marge = f64::from(HALF + 3);
    if midden.x < marge || midden.y < marge || midden.x > b as f64 - marge || midden.y > h as f64 - marge {
        return None;
    }
    // hoe een stap in het videobeeld eruitziet in de referentie
    let u = (kijk.in_beeld(p.naast[0], b, h)? - midden) / STAP;
    let v = (kijk.in_beeld(p.naast[1], b, h)? - midden) / STAP;
    let det = u.x * v.y - u.y * v.x;
    if !(0.08..12.0).contains(&det) {
        return None;
    }
    let (ix, iy) = (DVec2::new(v.y, -u.y) / det, DVec2::new(-v.x, u.x) / det);
    let mut stuk = [0.0f32; ZIJDE * ZIJDE];
    for (k, w) in stuk.iter_mut().enumerate() {
        let (dx, dy) = ((k % ZIJDE) as f64 - f64::from(HALF), (k / ZIJDE) as f64 - f64::from(HALF));
        let q = p.pixel + ix * dx + iy * dy;
        *w = r[p.referentie].beeld.tussen(q.x as f32, q.y as f32)?;
    }
    let kracht = normaliseer(&mut stuk)?;
    if kracht < 3.0 {
        return None;
    }

    // eerst grof over hele pixels
    let (cx, cy) = ((midden.x - 0.5).round() as i32, (midden.y - 0.5).round() as i32);
    let stap = if straal > 12 { 2 } else { 1 };
    let mut beste = (-1.0f32, 0, 0);
    let grof = |stap: i32, van: (i32, i32), straal: i32, beste: &mut (f32, i32, i32)| {
        for dy in (-straal..=straal).step_by(stap as usize) {
            for dx in (-straal..=straal).step_by(stap as usize) {
                let (x, y) = (van.0 + dx, van.1 + dy);
                if x < HALF || y < HALF || x >= b as i32 - HALF || y >= h as i32 - HALF {
                    continue;
                }
                let s = lijkt(&stuk, beeld, x, y);
                if s > beste.0 {
                    *beste = (s, x, y);
                }
            }
        }
    };
    grof(stap, (cx, cy), straal, &mut beste);
    if stap > 1 && beste.0 > 0.3 {
        let van = (beste.1, beste.2);
        grof(1, van, 1, &mut beste);
    }
    if beste.0 < LIJKT * 0.9 {
        return None;
    }
    // dan tussen de pixels in
    let mut plek = DVec2::new(f64::from(beste.1) + 0.5, f64::from(beste.2) + 0.5);
    let gelijkenis = verfijn(&stuk, beeld, &mut plek)?;
    (gelijkenis > LIJKT && (plek - midden).length() < f64::from(straal) * 1.5 + 1.5)
        .then_some(Gezien { nummer: p.nummer, plek: p.plek, pixel: plek, gelijkenis: f64::from(gelijkenis) })
}

/// Trekt het gemiddelde eraf en maakt de lengte 1. Geeft de spreiding.
fn normaliseer(s: &mut [f32]) -> Option<f32> {
    let n = s.len() as f32;
    let m = s.iter().sum::<f32>() / n;
    let l = s.iter_mut().map(|v| { *v -= m; *v * *v }).sum::<f32>().sqrt();
    if l < 1e-3 {
        return None;
    }
    s.iter_mut().for_each(|v| *v /= l);
    Some(l / n.sqrt())
}

/// De genormaliseerde gelijkenis met het beeld rond een hele pixel. Licht en contrast tellen niet.
fn lijkt(stuk: &[f32], g: &Beeld, x: i32, y: i32) -> f32 {
    let (mut som, mut kwadraat, mut kruis) = (0.0f32, 0.0f32, 0.0f32);
    for j in 0..ZIJDE {
        let begin = (y as usize - HALF as usize + j) * g.breedte + x as usize - HALF as usize;
        for (w, p) in stuk[j * ZIJDE..(j + 1) * ZIJDE].iter().zip(&g.grijs[begin..begin + ZIJDE]) {
            let p = f32::from(*p);
            som += p;
            kwadraat += p * p;
            kruis += p * w;
        }
    }
    let n = (ZIJDE * ZIJDE) as f32;
    kruis / (kwadraat - som * som / n).max(1.0).sqrt()
}

/// Schuift het stukje met Gauss-Newton naar de beste plek tussen de pixels.
fn verfijn(stuk: &[f32], g: &Beeld, plek: &mut DVec2) -> Option<f32> {
    let begin = *plek;
    let mut gelijk = 0.0;
    for ronde in 0..8 {
        let mut nu = [0.0f32; ZIJDE * ZIJDE];
        let (mut dx, mut dy) = ([0.0f32; ZIJDE * ZIJDE], [0.0f32; ZIJDE * ZIJDE]);
        for k in 0..nu.len() {
            let x = plek.x as f32 + (k % ZIJDE) as f32 - HALF as f32;
            let y = plek.y as f32 + (k / ZIJDE) as f32 - HALF as f32;
            nu[k] = g.tussen(x, y)?;
            dx[k] = g.tussen(x + 0.5, y)? - g.tussen(x - 0.5, y)?;
            dy[k] = g.tussen(x, y + 0.5)? - g.tussen(x, y - 0.5)?;
        }
        let n = nu.len() as f32;
        let m = nu.iter().sum::<f32>() / n;
        let l = nu.iter().map(|v| (v - m) * (v - m)).sum::<f32>().sqrt().max(1e-3);
        gelijk = nu.iter().zip(stuk).map(|(v, w)| (v - m) * w).sum::<f32>() / l;
        if ronde == 7 {
            break;
        }
        let (mx, my) = (dx.iter().sum::<f32>() / n, dy.iter().sum::<f32>() / n);
        let (mut a, mut b, mut c, mut p, mut q) = (0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32);
        for k in 0..nu.len() {
            let (gx, gy) = (dx[k] - mx, dy[k] - my);
            let e = stuk[k] * l * gelijk.max(0.5) - (nu[k] - m);
            a += gx * gx;
            b += gx * gy;
            c += gy * gy;
            p += gx * e;
            q += gy * e;
        }
        let det = a * c - b * b;
        if det < 1e-3 * (a + c) * (a + c) {
            return None;
        }
        let stap = DVec2::new(f64::from((c * p - b * q) / det), f64::from((a * q - b * p) / det));
        *plek += stap.clamp_length_max(1.0);
        if (*plek - begin).length() > 2.5 {
            return None;
        }
        if stap.length() < 0.01 && ronde > 0 {
            break;
        }
    }
    Some(gelijk)
}

// ======================= opnieuw vinden =======================

/// De referentie als een paar duizend punten met hun grijswaarde, om de camera zonder vorige stand
/// terug te vinden.
pub struct Klein {
    punten: Vec<(DVec3, f32)>,
}

/// Een camera als verschil met de referentie: opzij en omhoog kijken, zoom en verplaatsing.
#[derive(Clone, Copy)]
struct Gok([f64; 6]);

impl Gok {
    fn kijk(&self, r: &Kijk) -> Kijk {
        let [draai, helling, zoom, x, y, z] = self.0;
        Kijk {
            positie: r.positie + r.draaiing * DVec3::new(x, y, z),
            draaiing: r.draaiing * DMat3::from_rotation_y(draai) * DMat3::from_rotation_x(helling),
            half: r.half * zoom,
        }
    }
}

impl Klein {
    pub fn van(r: &Referentie) -> Self {
        let deel = (r.beeld.breedte / 432).max(1);
        let klein = r.beeld.verklein(deel);
        let mut punten = Vec::new();
        for y in (0..klein.hoogte).step_by(2) {
            for x in (y / 2 % 2..klein.breedte).step_by(2) {
                let (i, j) = (x * deel + deel / 2, y * deel + deel / 2);
                let d = r.diepte[j * r.beeld.breedte + i];
                if d > 0.0 {
                    let pixel = DVec2::new(i as f64 + 0.5, j as f64 + 0.5);
                    punten.push((r.kijk.punt(pixel, f64::from(d), r.beeld.breedte, r.beeld.hoogte), klein.op(x, y)));
                }
            }
        }
        Klein { punten }
    }

    /// Hoe goed het videobeeld bij deze camera past, -1 tot 1.
    fn score(&self, video: &Beeld, k: &Kijk, elke: usize) -> f32 {
        let (b, h) = (video.breedte, video.hoogte);
        let brandpunt = h as f64 / 2.0 / k.half;
        let naar = k.draaiing.transpose();
        let (mut n, mut a, mut c, mut aa, mut cc, mut ac) = (0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32);
        for (punt, t) in self.punten.iter().step_by(elke) {
            let p = naar * (*punt - k.positie);
            if p.z > -0.1 {
                continue;
            }
            let Some(s) = video.tussen((b as f64 / 2.0 - brandpunt * p.x / p.z) as f32, (h as f64 / 2.0 + brandpunt * p.y / p.z) as f32) else {
                continue;
            };
            n += 1.0;
            a += s;
            c += t;
            aa += s * s;
            cc += t * t;
            ac += s * t;
        }
        // een klein hoekje dat toevallig klopt, telt niet
        if n < 0.05 * (self.punten.len() / elke) as f32 || n < 60.0 {
            return -1.0;
        }
        (ac - a * c / n) / ((aa - a * a / n) * (cc - c * c / n)).max(1.0).sqrt()
    }

    /// Probeert richtingen en zoomstanden binnen de referentie en geeft de best passende camera's,
    /// de beste eerst.
    pub fn zoek(&self, video: &Beeld, r: &Kijk, punten: &[Punt], rijdt: bool) -> Vec<Kijk> {
        let verhouding = video.breedte as f64 / video.hoogte as f64;
        let grof = video.verklein((video.breedte / 96).max(1));
        let fijn = video.verklein((video.breedte / 240).max(1));
        let mut gokken = Vec::new();
        for i in 0..15 {
            let zoom = 1.0 * 0.9f64.powi(i);
            let half = r.half * zoom;
            // zover kan de camera draaien tot het midden van zijn beeld de referentie uit is
            let (opzij, op) = ((r.half * verhouding).atan(), r.half.atan());
            let (sx, sy) = (half * verhouding * 0.10, half * 0.12);
            let (nx, ny) = ((opzij * 0.8 / sx) as i32, (op * 0.8 / sy) as i32);
            for y in -ny..=ny {
                for x in -nx..=nx {
                    gokken.push(Gok([f64::from(x) * sx, f64::from(y) * sy, zoom, 0.0, 0.0, 0.0]));
                }
            }
        }
        let draden = std::thread::available_parallelism().map_or(1, |n| n.get().min(8));
        let samen = |gokken: Vec<Gok>, werk: &(dyn Fn(Gok) -> (f32, Gok) + Sync)| -> Vec<(f32, Gok)> {
            let deel = gokken.len().div_ceil(draden).max(1);
            let mut uit: Vec<(f32, Gok)> = std::thread::scope(|s| {
                let taken: Vec<_> = gokken.chunks(deel).map(|g| s.spawn(move || g.iter().map(|g| werk(*g)).collect::<Vec<_>>())).collect();
                taken.into_iter().flat_map(|t| t.join().expect("zoektaak")).collect()
            });
            uit.sort_by(|a, b| b.0.total_cmp(&a.0));
            uit
        };
        let elke = (self.punten.len() / 700).max(1);
        // Een egaal stuk wand lijkt overal op. Een stand telt pas mee als er genoeg herkenbare punten
        // in beeld zijn om hem straks ook te kunnen controleren.
        let genoeg = |k: &Kijk| {
            let te_zien = |p: &&Punt| {
                k.in_beeld(p.plek, video.breedte, video.hoogte)
                    .is_some_and(|q| q.x > 0.0 && q.y > 0.0 && q.x < video.breedte as f64 && q.y < video.hoogte as f64)
            };
            punten.iter().filter(te_zien).take(crate::MIN_PUNTEN * 3 / 2).count() == crate::MIN_PUNTEN * 3 / 2
        };
        let gescoord = samen(gokken, &|g| {
            let k = g.kijk(r);
            (if genoeg(&k) { self.score(&grof, &k, elke) } else { -1.0 }, g)
        });
        // de beste, maar geen vijf keer bijna dezelfde
        let mut kandidaten: Vec<(f32, Gok)> = Vec::new();
        for (s, g) in gescoord {
            let half = r.half * g.0[2];
            let nieuw = |k: &(f32, Gok)| {
                (k.1.0[0] - g.0[0]).abs() > 0.15 * half * verhouding || (k.1.0[1] - g.0[1]).abs() > 0.2 * half || (k.1.0[2] / g.0[2]).ln().abs() > 0.15
            };
            if s > 0.0 && kandidaten.iter().all(nieuw) {
                kandidaten.push((s, g));
                if kandidaten.len() == 24 {
                    break;
                }
            }
        }
        // de beste stap voor stap beter, eerst in het grove beeld en dan in het fijnere
        let assen = if rijdt { 6 } else { 3 };
        let mut begin: Vec<Gok> = kandidaten.into_iter().map(|k| k.1).collect();
        if rijdt {
            // dezelfde richting, bekeken vanaf plekken eromheen
            let midden = 1.0 / 7.0;
            begin.truncate(12);
            begin = begin
                .iter()
                .flat_map(|g| {
                    let g = *g;
                    [-0.6, -0.3, 0.0, 0.3, 0.6].into_iter().flat_map(move |x| {
                        [-0.6, 0.0].into_iter().map(move |z| {
                            let [draai, helling, zoom, ..] = g.0;
                            Gok([draai + x * midden, helling, zoom * (1.0 - z * midden), x, 0.0, z])
                        })
                    })
                })
                .collect();
        }
        let beste = samen(begin, &|g| {
            let mut g = g;
            let mut s = -1.0;
            for (beeld, elke, begin, eind) in [(&grof, elke, 1.0, 0.24), (&fijn, elke / 2 + 1, 0.4, 0.06)] {
                s = self.score(beeld, &g.kijk(r), elke);
                let mut maat = begin;
                while maat > eind {
                    let mut beter = false;
                    for as_ in 0..assen {
                        let half = r.half * g.0[2];
                        let stap = maat * [half * verhouding * 0.06, half * 0.06, g.0[2] * 0.06, 0.25, 0.12, 0.25][as_];
                        for kant in [stap, -stap] {
                            let mut p = g;
                            p.0[as_] += kant;
                            // opzij rijden en opzij kijken lijken op elkaar: verander ze ook samen
                            if as_ == 3 {
                                p.0[0] += kant / 6.0;
                            }
                            let t = self.score(beeld, &p.kijk(r), elke);
                            if t > s {
                                (s, g, beter) = (t, p, true);
                            }
                        }
                    }
                    if !beter {
                        maat *= 0.6;
                    }
                }
            }
            (s, g)
        });
        // ook hier: verschillende standen, zodat één verkeerde top niet alles vult
        let mut anders: Vec<(f32, Gok)> = Vec::new();
        for b in beste {
            let ver = |k: &(f32, Gok)| (k.1.0[0] - b.1.0[0]).abs() + (k.1.0[1] - b.1.0[1]).abs() > 0.01 || (k.1.0[2] / b.1.0[2]).ln().abs() > 0.02 || (3..6).any(|i| (k.1.0[i] - b.1.0[i]).abs() > 0.15);
            if anders.iter().all(ver) {
                anders.push(b);
            }
        }
        let mut beste = anders;
        beste.truncate(if rijdt { 8 } else { 4 });
        beste.into_iter().filter(|(s, _)| *s > 0.4).map(|(_, g)| g.kijk(r)).filter(|k| genoeg(k)).collect()
    }
}

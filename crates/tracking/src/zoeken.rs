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
const N_PATCH: usize = ZIJDE * ZIJDE;

/// Klein venster met vooraf berekende structuurtensorcomponenten voor hoekdetectie.
/// Gebruikt alleen de rijen die de lopende `vy..vy+VAK` strook nodig heeft, zodat het geheugen
/// in L2-cache past in plaats van het hele beeld drie keer als `f32` op te slaan.
struct GradientStrook {
    breedte: usize,
    y_begin: usize,
    a: Vec<f32>,
    b: Vec<f32>,
    c: Vec<f32>,
}

impl GradientStrook {
    fn leeg(breedte: usize, max_rijen: usize) -> Self {
        let cap = breedte * max_rijen;
        Self {
            breedte,
            y_begin: 0,
            a: Vec::with_capacity(cap),
            b: Vec::with_capacity(cap),
            c: Vec::with_capacity(cap),
        }
    }

    fn vul(&mut self, g: &Beeld, y_begin: usize, y_eind: usize) {
        let br = g.breedte;
        let rijen = y_eind - y_begin;
        let len = br * rijen;
        self.y_begin = y_begin;
        self.a.clear();
        self.b.clear();
        self.c.clear();
        self.a.resize(len, 0.0);
        self.b.resize(len, 0.0);
        self.c.resize(len, 0.0);
        let grijs = &g.grijs;
        for (ry, y) in (y_begin..y_eind).enumerate() {
            let r_boven = (y - 1) * br;
            let r = y * br;
            let r_onder = (y + 1) * br;
            let dst = ry * br;
            for x in 1..br - 1 {
                let dx = (f32::from(grijs[r + x + 1]) - f32::from(grijs[r + x - 1])) * 0.5;
                let dy = (f32::from(grijs[r_onder + x]) - f32::from(grijs[r_boven + x])) * 0.5;
                self.a[dst + x] = dx * dx;
                self.b[dst + x] = dx * dy;
                self.c[dst + x] = dy * dy;
            }
        }
    }

    /// De kleinste eigenwaarde van de structuur rond een pixel: hoog bij een hoek, laag langs een lijn.
    #[inline]
    fn hoekigheid(&self, x: usize, y: usize) -> f32 {
        let br = self.breedte;
        let (mut sa, mut sb, mut sc) = (0.0f32, 0.0f32, 0.0f32);
        let start_y = y - 4 - self.y_begin;
        for j in start_y..=start_y + 8 {
            let start = j * br + (x - 4);
            let ra = &self.a[start..start + 9];
            let rb = &self.b[start..start + 9];
            let rc = &self.c[start..start + 9];
            for k in 0..9 {
                sa += ra[k];
                sb += rb[k];
                sc += rc[k];
            }
        }
        let inv = 1.0 / 81.0;
        let (sa, sb, sc) = (sa * inv, sb * inv, sc * inv);
        ((sa + sc) - ((sa - sc) * (sa - sc) + 4.0 * sb * sb).sqrt()) * 0.5
    }
}

/// Voegt de herkenbare punten van een referentie toe aan de lijst.
pub fn kies_punten(r: &Referentie, referentie: usize, punten: &mut Vec<Punt>) {
    let (b, h) = (r.beeld.breedte, r.beeld.hoogte);
    let marge = HALF as usize + 4;
    let diepte = |x: usize, y: usize| r.diepte[y * b + x];
    let mut grads = GradientStrook::leeg(b, VAK + 8);
    let mut beste: Vec<(f32, usize, usize)> = Vec::new();
    let mut gekozen: Vec<(usize, usize)> = Vec::with_capacity(PER_VAK);
    for vy in (marge..h - marge).step_by(VAK) {
        let vy_eind = (vy + VAK).min(h - marge);
        grads.vul(&r.beeld, vy - 4, vy_eind + 4);
        for vx in (marge..b - marge).step_by(VAK) {
            beste.clear();
            for y in (vy..vy_eind).step_by(2) {
                for x in (vx..(vx + VAK).min(b - marge)).step_by(2) {
                    if diepte(x, y) <= 0.0 {
                        continue;
                    }
                    let hoek = grads.hoekigheid(x, y);
                    if hoek > 20.0 {
                        beste.push((hoek, x, y));
                    }
                }
            }
            beste.sort_by(|a, b| b.0.total_cmp(&a.0));
            gekozen.clear();
            for &(_, x, y) in &beste {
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

/// Of hetzelfde stukje vlakbij nog eens voorkomt, zoals bij rijen lampjes: dan klopt een punt ook
/// als de camera een lampje verder kijkt.
fn herhaalt(g: &Beeld, x: usize, y: usize) -> bool {
    let mut stuk = [0.0f32; N_PATCH];
    let half = HALF as usize;
    for j in 0..ZIJDE {
        let start = (y + j - half) * g.breedte + (x - half);
        let rij = &g.grijs[start..start + ZIJDE];
        for i in 0..ZIJDE {
            stuk[j * ZIJDE + i] = f32::from(rij[i]);
        }
    }
    if normaliseer(&mut stuk).is_none() {
        return true;
    }
    let ver = 44i32;
    let (bi, hi) = (g.breedte as i32, g.hoogte as i32);
    (-ver..=ver).step_by(2).any(|dy| {
        let j = y as i32 + dy;
        if j < HALF || j >= hi - HALF {
            return false;
        }
        (-ver..=ver).step_by(2).any(|dx| {
            let i = x as i32 + dx;
            dx.abs().max(dy.abs()) > 5
                && i >= HALF && i < bi - HALF
                && lijkt(&stuk, g, i as usize, j as usize) > 0.9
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
    let (b, h) = (beeld.breedte, beeld.hoogte);
    let (bm9, hm9) = (b as f64 - 9.0, h as f64 - 9.0);
    let naar = kijk.draaiing.transpose();
    let brandpunt = h as f64 / 2.0 / kijk.half;
    let pos = kijk.positie;
    let (hb, hh) = (b as f64 / 2.0, h as f64 / 2.0);
    let mut te_zien: Vec<(&'a Punt, f64)> = Vec::new();
    let mut dist_sum = 0.0f64;
    for p in punten {
        if uniek && !p.uniek {
            continue;
        }
        let dvec = p.plek - pos;
        let cp = naar * dvec;
        if cp.z > -0.05 {
            continue;
        }
        let inv_z = brandpunt / cp.z;
        let qx = hb - cp.x * inv_z;
        let qy = hh + cp.y * inv_z;
        if qx > 9.0 && qy > 9.0 && qx < bm9 && qy < hm9 {
            let d = dvec.length();
            dist_sum += d;
            te_zien.push((p, d));
        }
    }
    // wat dichtbij is, zegt het meest over de plek van de camera: neem daar tot de helft van
    let drempel = 0.8 * (dist_sum / te_zien.len().max(1) as f64);
    let mut dichtbij = Vec::new();
    let mut verweg = Vec::new();
    for (p, d) in te_zien {
        if d < drempel {
            dichtbij.push(p);
        } else {
            verweg.push(p);
        }
    }
    let kies_in = |src: &[&'a Punt], n: usize, dst: &mut Vec<&'a Punt>| {
        if n == 0 || src.is_empty() {
            return;
        }
        let stap = src.len().div_ceil(n).max(1);
        dst.extend(src.iter().step_by(stap).copied());
    };
    let mut gekozen = Vec::with_capacity(hoeveel);
    kies_in(&dichtbij, hoeveel.div_ceil(2), &mut gekozen);
    let rest = hoeveel.saturating_sub(gekozen.len());
    kies_in(&verweg, rest, &mut gekozen);
    let aantal = gekozen.len();
    // Vermijd thread-spawn overhead bij heel kleine zoekstralen.
    if straal <= 2 || aantal < 40 {
        let gezien = gekozen.iter().filter_map(|p| zoek(p, r, beeld, kijk, straal)).collect();
        return (gezien, aantal);
    }
    let draden = std::thread::available_parallelism().map_or(1, |n| n.get().min(4));
    let deel = aantal.div_ceil(draden).max(1);
    let gezien = std::thread::scope(|s| {
        let taken: Vec<_> = gekozen
            .chunks(deel)
            .map(|deel| s.spawn(move || deel.iter().filter_map(|p| zoek(p, r, beeld, kijk, straal)).collect::<Vec<_>>()))
            .collect();
        taken.into_iter().flat_map(|t| t.join().expect("zoektaak")).collect()
    });
    (gezien, aantal)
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
    let inv_det = 1.0 / det;
    let (ix, iy) = (DVec2::new(v.y, -u.y) * inv_det, DVec2::new(-v.x, u.x) * inv_det);
    let half_f = f64::from(HALF);
    let ref_beeld = &r[p.referentie].beeld;
    let mut rij_q = p.pixel - ix * half_f - iy * half_f;
    let mut stuk = [0.0f32; N_PATCH];
    for j in 0..ZIJDE {
        let mut q = rij_q;
        let row = j * ZIJDE;
        for i in 0..ZIJDE {
            stuk[row + i] = ref_beeld.tussen(q.x as f32, q.y as f32)?;
            q += ix;
        }
        rij_q += iy;
    }
    let kracht = normaliseer(&mut stuk)?;
    if kracht < 3.0 {
        return None;
    }

    // eerst grof over hele pixels
    let (cx, cy) = ((midden.x - 0.5).round() as i32, (midden.y - 0.5).round() as i32);
    let stap = if straal > 12 { 2 } else { 1 };
    let mut beste = (-1.0f32, 0i32, 0i32);
    let (bi, hi) = (b as i32, h as i32);
    let grof = |stap: i32, van: (i32, i32), straal: i32, beste: &mut (f32, i32, i32)| {
        let binnen = van.0 - straal >= HALF && van.1 - straal >= HALF
            && van.0 + straal < bi - HALF && van.1 + straal < hi - HALF;
        if binnen {
            let mut dy = -straal;
            while dy <= straal {
                let y = (van.1 + dy) as usize;
                let mut dx = -straal;
                while dx <= straal {
                    let x = (van.0 + dx) as usize;
                    let s = lijkt(&stuk, beeld, x, y);
                    if s > beste.0 {
                        *beste = (s, x as i32, y as i32);
                    }
                    dx += stap;
                }
                dy += stap;
            }
        } else {
            let mut dy = -straal;
            while dy <= straal {
                let y = van.1 + dy;
                if y >= HALF && y < hi - HALF {
                    let mut dx = -straal;
                    while dx <= straal {
                        let x = van.0 + dx;
                        if x >= HALF && x < bi - HALF {
                            let s = lijkt(&stuk, beeld, x as usize, y as usize);
                            if s > beste.0 {
                                *beste = (s, x, y);
                            }
                        }
                        dx += stap;
                    }
                }
                dy += stap;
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
#[inline]
fn normaliseer(s: &mut [f32; N_PATCH]) -> Option<f32> {
    let n = N_PATCH as f32;
    let m = s.iter().sum::<f32>() / n;
    let mut kw = 0.0f32;
    for v in s.iter_mut() {
        *v -= m;
        kw += *v * *v;
    }
    let l = kw.sqrt();
    if l < 1e-3 {
        return None;
    }
    let inv = 1.0 / l;
    for v in s.iter_mut() {
        *v *= inv;
    }
    Some(l / n.sqrt())
}

/// De genormaliseerde gelijkenis met het beeld rond een hele pixel. Licht en contrast tellen niet.
#[inline]
fn lijkt(stuk: &[f32; N_PATCH], g: &Beeld, x: usize, y: usize) -> f32 {
    let half = HALF as usize;
    let br = g.breedte;
    let grijs = &g.grijs;
    let mut som = 0u32;
    let mut kwadraat = 0u32;
    let mut kruis = 0.0f32;
    for j in 0..ZIJDE {
        let begin = (y - half + j) * br + (x - half);
        let p_rij: &[u8; ZIJDE] = grijs[begin..begin + ZIJDE].try_into().unwrap();
        let s_begin = j * ZIJDE;
        let w_rij: &[f32; ZIJDE] = stuk[s_begin..s_begin + ZIJDE].try_into().unwrap();
        for i in 0..ZIJDE {
            let p_u = u32::from(p_rij[i]);
            som += p_u;
            kwadraat += p_u * p_u;
            kruis += f32::from(p_rij[i]) * w_rij[i];
        }
    }
    let inv_n = 1.0 / (N_PATCH as f32);
    let s = som as f32;
    kruis / (kwadraat as f32 - s * s * inv_n).max(1.0).sqrt()
}

/// Berekent de 4 bilineaire gewichten en linkerboven-index voor een vast fractioneel deel.
#[inline]
fn bilineaire_setup(x: f32, y: f32, max_x: f32, max_y: f32) -> Option<(usize, usize, f32, f32, f32, f32)> {
    let (x, y) = (x - 0.5, y - 0.5);
    if !(x >= 0.0 && y >= 0.0 && x < max_x && y < max_y) {
        return None;
    }
    let (i, j) = (x as usize, y as usize);
    let (fx, fy) = (x - i as f32, y - j as f32);
    let (mx, my) = (1.0 - fx, 1.0 - fy);
    Some((i, j, mx * my, fx * my, mx * fy, fx * fy))
}

/// Schuift het stukje met Gauss-Newton naar de beste plek tussen de pixels.
fn verfijn(stuk: &[f32; N_PATCH], g: &Beeld, plek: &mut DVec2) -> Option<f32> {
    let begin = *plek;
    let br = g.breedte;
    let grijs = &g.grijs;
    let (bm1, hm1) = ((g.breedte - 1) as f32, (g.hoogte - 1) as f32);
    let mut gelijk = 0.0;
    let n = N_PATCH as f32;
    let inv_n = 1.0 / n;
    let half_f = HALF as f32;

    for ronde in 0..8 {
        let x0 = plek.x as f32 - half_f;
        let y0 = plek.y as f32 - half_f;
        let (ci, cj, cw00, cw10, cw01, cw11) = bilineaire_setup(x0, y0, bm1 - (ZIJDE - 1) as f32, hm1 - (ZIJDE - 1) as f32)?;
        // `hx` wordt op een 13×14 rooster gesampled: dx[i] = hx[i+1] - hx[i] (scheelt bijna de helft aan samples).
        let (xi, xj, xw00, xw10, xw01, xw11) = bilineaire_setup(x0 - 0.5, y0, bm1 - ZIJDE as f32, hm1 - (ZIJDE - 1) as f32)?;
        // `hy` wordt op een 14×13 rooster gesampled: dy[j] = hy[j+1] - hy[j].
        let (yi, yj, yw00, yw10, yw01, yw11) = bilineaire_setup(x0, y0 - 0.5, bm1 - (ZIJDE - 1) as f32, hm1 - ZIJDE as f32)?;

        let mut nu = [0.0f32; N_PATCH];
        let mut som = 0.0f32;
        let mut kruis = 0.0f32;
        for j in 0..ZIJDE {
            let r0 = (cj + j) * br + ci;
            let r1 = r0 + br;
            let dst = j * ZIJDE;
            for i in 0..ZIJDE {
                let v = f32::from(grijs[r0 + i]) * cw00
                    + f32::from(grijs[r0 + i + 1]) * cw10
                    + f32::from(grijs[r1 + i]) * cw01
                    + f32::from(grijs[r1 + i + 1]) * cw11;
                nu[dst + i] = v;
                som += v;
                kruis += v * stuk[dst + i];
            }
        }
        let m = som * inv_n;
        let mut kw = 0.0f32;
        for &v in &nu {
            let d = v - m;
            kw += d * d;
        }
        let l = kw.sqrt().max(1e-3);
        // stuk heeft som 0, dus sum((v - m) * w) == sum(v * w)
        gelijk = kruis / l;
        if ronde == 7 {
            break;
        }

        let mut dx = [0.0f32; N_PATCH];
        let mut som_x = 0.0f32;
        for j in 0..ZIJDE {
            let r0 = (xj + j) * br + xi;
            let r1 = r0 + br;
            let dst = j * ZIJDE;
            let mut prev = f32::from(grijs[r0]) * xw00
                + f32::from(grijs[r0 + 1]) * xw10
                + f32::from(grijs[r1]) * xw01
                + f32::from(grijs[r1 + 1]) * xw11;
            for i in 0..ZIJDE {
                let curr = f32::from(grijs[r0 + i + 1]) * xw00
                    + f32::from(grijs[r0 + i + 2]) * xw10
                    + f32::from(grijs[r1 + i + 1]) * xw01
                    + f32::from(grijs[r1 + i + 2]) * xw11;
                let d = curr - prev;
                dx[dst + i] = d;
                som_x += d;
                prev = curr;
            }
        }

        let mut dy = [0.0f32; N_PATCH];
        let mut som_y = 0.0f32;
        let mut prev_rij = [0.0f32; ZIJDE];
        {
            let r0 = yj * br + yi;
            let r1 = r0 + br;
            for i in 0..ZIJDE {
                prev_rij[i] = f32::from(grijs[r0 + i]) * yw00
                    + f32::from(grijs[r0 + i + 1]) * yw10
                    + f32::from(grijs[r1 + i]) * yw01
                    + f32::from(grijs[r1 + i + 1]) * yw11;
            }
        }
        for j in 0..ZIJDE {
            let r0 = (yj + j + 1) * br + yi;
            let r1 = r0 + br;
            let dst = j * ZIJDE;
            for i in 0..ZIJDE {
                let curr = f32::from(grijs[r0 + i]) * yw00
                    + f32::from(grijs[r0 + i + 1]) * yw10
                    + f32::from(grijs[r1 + i]) * yw01
                    + f32::from(grijs[r1 + i + 1]) * yw11;
                let d = curr - prev_rij[i];
                dy[dst + i] = d;
                som_y += d;
                prev_rij[i] = curr;
            }
        }

        let (mx, my) = (som_x * inv_n, som_y * inv_n);
        let schaal = l * gelijk.max(0.5);
        let (mut a, mut b, mut c, mut p, mut q) = (0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32);
        for k in 0..N_PATCH {
            let (gx, gy) = (dx[k] - mx, dy[k] - my);
            let e = stuk[k] * schaal - (nu[k] - m);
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
        let inv_det = 1.0 / det;
        let stap = DVec2::new(f64::from((c * p - b * q) * inv_det), f64::from((a * q - b * p) * inv_det));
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
    #[inline]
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
    #[inline]
    fn score(&self, video: &Beeld, k: &Kijk, elke: usize) -> f32 {
        let (b, h) = (video.breedte, video.hoogte);
        let (hb, hh) = (b as f64 / 2.0, h as f64 / 2.0);
        let (bm1, hm1) = ((b - 1) as f32, (h - 1) as f32);
        let brandpunt = hh / k.half;
        let naar = k.draaiing.transpose();
        let t_pos = -(naar * k.positie);
        let grijs = &video.grijs;
        let (mut n, mut a, mut c, mut aa, mut cc, mut ac) = (0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32);
        let mut i = 0usize;
        let len = self.punten.len();
        while i < len {
            let (punt, t) = self.punten[i];
            i += elke;
            let p = naar * punt + t_pos;
            if p.z > -0.1 {
                continue;
            }
            let inv_z = brandpunt / p.z;
            let x = (hb - p.x * inv_z) as f32 - 0.5;
            let y = (hh + p.y * inv_z) as f32 - 0.5;
            if !(x >= 0.0 && y >= 0.0 && x < bm1 && y < hm1) {
                continue;
            }
            let (ix, iy) = (x as usize, y as usize);
            let (fx, fy) = (x - ix as f32, y - iy as f32);
            let rij = iy * b + ix;
            let boven = f32::from(grijs[rij]) * (1.0 - fx) + f32::from(grijs[rij + 1]) * fx;
            let onder = f32::from(grijs[rij + b]) * (1.0 - fx) + f32::from(grijs[rij + b + 1]) * fx;
            let s = boven * (1.0 - fy) + onder * fy;
            n += 1.0;
            a += s;
            c += t;
            aa += s * s;
            cc += t * t;
            ac += s * t;
        }
        // een klein hoekje dat toevallig klopt, telt niet
        if n < 0.05 * (len / elke) as f32 || n < 60.0 {
            return -1.0;
        }
        let inv_n = 1.0 / n;
        (ac - a * c * inv_n) / ((aa - a * a * inv_n) * (cc - c * c * inv_n)).max(1.0).sqrt()
    }

    /// Probeert richtingen en zoomstanden binnen de referentie en geeft de best passende camera's,
    /// de beste eerst.
    pub fn zoek(&self, video: &Beeld, r: &Kijk, punten: &[Punt], rijdt: bool) -> Vec<Kijk> {
        let verhouding = video.breedte as f64 / video.hoogte as f64;
        let grof = video.verklein((video.breedte / 96).max(1));
        let fijn = video.verklein((video.breedte / 240).max(1));
        let (vb, vh) = (video.breedte as f64, video.hoogte as f64);
        let (hb, hh) = (vb / 2.0, vh / 2.0);
        let genoeg_aantal = crate::MIN_PUNTEN * 3 / 2;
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
            let naar = k.draaiing.transpose();
            let t_pos = -(naar * k.positie);
            let brandpunt = hh / k.half;
            let mut tel = 0usize;
            for p in punten {
                let q = naar * p.plek + t_pos;
                if q.z > -0.05 {
                    continue;
                }
                let inv_z = brandpunt / q.z;
                let qx = hb - q.x * inv_z;
                let qy = hh + q.y * inv_z;
                if qx > 0.0 && qy > 0.0 && qx < vb && qy < vh {
                    tel += 1;
                    if tel == genoeg_aantal {
                        return true;
                    }
                }
            }
            false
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
            let mut huidig_k = g.kijk(r);
            for (beeld, elke, begin, eind) in [(&grof, elke, 1.0, 0.24), (&fijn, elke / 2 + 1, 0.4, 0.06)] {
                s = self.score(beeld, &huidig_k, elke);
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
                            let pk = if as_ <= 1 || as_ == 3 {
                                p.kijk(r)
                            } else {
                                Kijk {
                                    positie: r.positie + r.draaiing * DVec3::new(p.0[3], p.0[4], p.0[5]),
                                    draaiing: huidig_k.draaiing,
                                    half: r.half * p.0[2],
                                }
                            };
                            let t = self.score(beeld, &pk, elke);
                            if t > s {
                                (s, g, huidig_k, beter) = (t, p, pk, true);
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

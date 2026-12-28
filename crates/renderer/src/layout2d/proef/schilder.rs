//! Een klein schilderprogramma op de processor, alleen voor de proeven: vlakken, verlopen, beelden, letters en groepen,
//! gemengd als licht zoals de Renderer dat doet.

use glam::{Affine2, Vec2, Vec4, vec2};
use heaven_asset::{Clip, Fill, Fonts, Ink, Rect, Stroke};
use image::{Rgb, RgbImage};

use super::super::{Glas, Letterkast};
use super::gegevens::PORTRET;

fn licht(c: f32) -> f32 {
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

fn scherm(c: f32) -> u8 {
    let c = if c <= 0.0031308 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 };
    (c.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// Hoe ver `p` buiten een vlak met ronde hoeken ligt; negatief is erin.
fn afstand(p: Vec2, r: Rect, radii: [f32; 4]) -> f32 {
    let (half, bij) = (r.size() / 2.0, p - r.middle());
    let radius = radii[match (bij.x > 0.0, bij.y > 0.0) {
        (false, false) => 0,
        (true, false) => 1,
        (true, true) => 2,
        (false, true) => 3,
    }];
    let q = bij.abs() - half + radius;
    q.max(Vec2::ZERO).length() + q.max_element().min(0.0) - radius
}

struct Groep {
    turn: Affine2,
    share: f32,
    clips: Vec<(Affine2, Clip)>,
}

pub struct Doek {
    maat: [u32; 2],
    pixels: Vec<[f32; 3]>,
}

impl Doek {
    /// Een doek met een rustig verloop als plaatsvervanger van de Zaal.
    pub fn zaal(maat: [u32; 2]) -> Self {
        let pixels = (0..maat[1]).flat_map(|y| {
            let f = y as f32 / maat[1] as f32;
            std::iter::repeat_n([0.10 + 0.10 * f, 0.13 + 0.08 * f, 0.20 + 0.02 * f], maat[0] as usize)
        });
        Self { maat, pixels: pixels.collect() }
    }

    /// Een doek in één kleur van het scherm.
    pub fn effen(maat: [u32; 2], kleur: Ink) -> Self {
        let [r, g, b, _] = kleur.map(licht);
        Self { maat, pixels: vec![[r, g, b]; (maat[0] * maat[1]) as usize] }
    }

    pub fn beeld(&self) -> RgbImage {
        RgbImage::from_fn(self.maat[0], self.maat[1], |x, y| Rgb(self.pixels[(y * self.maat[0] + x) as usize].map(scherm)))
    }

    pub fn teken(&mut self, streken: &[Stroke], kast: &Letterkast) {
        let mut fonts = kast.fonts().clone();
        self.groep(streken, &mut fonts, &Groep { turn: Affine2::IDENTITY, share: 1.0, clips: Vec::new() });
    }

    fn stip(&mut self, x: i32, y: i32, ink: Ink, dekking: f32, g: &Groep) {
        if x < 0 || y < 0 || x >= self.maat[0] as i32 || y >= self.maat[1] as i32 {
            return;
        }
        let p = vec2(x as f32 + 0.5, y as f32 + 0.5);
        let geknipt: f32 = g
            .clips
            .iter()
            .map(|(terug, c)| (0.5 - afstand(terug.transform_point2(p), c.rect, c.radii)).clamp(0.0, 1.0))
            .product();
        let a = (ink[3] * dekking * g.share * geknipt).clamp(0.0, 1.0);
        let onder = &mut self.pixels[y as usize * self.maat[0] as usize + x as usize];
        for i in 0..3 {
            onder[i] = onder[i] * (1.0 - a) + licht(ink[i]) * a;
        }
    }

    /// Elke pixel die `rect` in deze groep raakt, met zijn plek binnen de groep en hoe ver hij erbuiten ligt.
    fn vlak(&mut self, rect: Rect, radii: [f32; 4], g: &Groep, kleur: impl Fn(Vec2, f32) -> Ink) {
        let hoeken = [rect.low, vec2(rect.high.x, rect.low.y), rect.high, vec2(rect.low.x, rect.high.y)];
        let hoeken = hoeken.map(|p| g.turn.transform_point2(p));
        let low = hoeken.into_iter().fold(Vec2::INFINITY, Vec2::min).max(Vec2::ZERO).floor();
        let high = hoeken.into_iter().fold(Vec2::NEG_INFINITY, Vec2::max).min(vec2(self.maat[0] as f32, self.maat[1] as f32));
        let terug = g.turn.inverse();
        let schaal = g.turn.matrix2.determinant().abs().sqrt();
        for y in low.y as i32..high.y.ceil() as i32 {
            for x in low.x as i32..high.x.ceil() as i32 {
                let p = terug.transform_point2(vec2(x as f32 + 0.5, y as f32 + 0.5));
                let d = afstand(p, rect, radii);
                let dekking = (0.5 - d * schaal).clamp(0.0, 1.0);
                if dekking > 0.0 {
                    self.stip(x, y, kleur(p, d), dekking, g);
                }
            }
        }
    }

    fn groep(&mut self, streken: &[Stroke], fonts: &mut Fonts, g: &Groep) {
        for s in streken {
            match s {
                Stroke::Group { place, strokes } => {
                    let turn = g.turn * place.turn;
                    let mut clips = g.clips.clone();
                    clips.extend(place.clip.map(|c| (turn.inverse(), c)));
                    self.groep(strokes, fonts, &Groep { turn, share: g.share * place.share, clips });
                }
                Stroke::Card { rect, radii, fill, border } => {
                    self.vlak(*rect, *radii, g, |p, d| match border {
                        Some(b) if d > -b.wide => b.ink,
                        _ => vulling(fill, *rect, p),
                    });
                }
                Stroke::Write { text, font, em, at, ink, .. } => {
                    let schaal = g.turn.matrix2.determinant().abs().sqrt();
                    let at = g.turn.transform_point2(*at).round();
                    let mut stippen = Vec::new();
                    fonts.paint(text, *font, em * schaal, |x, y, d| stippen.push((x, y, d)));
                    for (x, y, d) in stippen {
                        self.stip(at.x as i32 + x, at.y as i32 + y, *ink, d, g);
                    }
                }
                Stroke::Own { rect, data, .. } => {
                    let glas: Glas = bytemuck::pod_read_unaligned(data);
                    self.vlak(*rect, [0.0; 4], g, |p, _| platen(&glas, (p - rect.middle()) / rect.size()));
                }
                s => panic!("onverwachte streek: {s:?}"),
            }
        }
    }
}

/// De Glasplaten zonder onscherpte: een vulling met de glans en een rand, waar de straal van het oog een plaat raakt.
/// `uv` loopt van -0,5 tot 0,5.
fn platen(glas: &Glas, uv: Vec2) -> Ink {
    let straal = (uv * vec2(glas.maat[2], glas.maat[3])).extend(1500.0);
    let bij = |v: [f32; 4]| straal.dot(Vec4::from(v).truncate());
    let mut dekking = 0.0;
    for p in &glas.platen {
        let t = p.normaal[3] / bij(p.normaal);
        let op_plaat = vec2(p.u_as[3] + t * bij(p.u_as), p.v_as[3] + t * bij(p.v_as));
        let buiten = (op_plaat.abs() - vec2(p.maat_waas_glans[0], p.maat_waas_glans[1])).max_element();
        if t > 0.0 && buiten < 0.0 {
            let a = if buiten > -3.0 { 0.6 } else { 0.05 + p.maat_waas_glans[3] };
            dekking += a * (1.0 - dekking);
        }
    }
    let [r, g, b, _] = glas.kleur.map(|c| f32::from(scherm(c)) / 255.0);
    [r, g, b, dekking * glas.stand[0]]
}

fn vulling(fill: &Fill, r: Rect, p: Vec2) -> Ink {
    match fill {
        Fill::Ink(k) => *k,
        Fill::Gradient(v) => {
            let (sin, cos) = v.angle.sin_cos();
            let lengte = (r.size().x * sin).abs() + (r.size().y * cos).abs();
            let bij = p - r.middle();
            let t = (bij.x * sin - bij.y * cos) / lengte + 0.5;
            let na = v.stops.iter().position(|(punt, _)| t < *punt);
            match na {
                Some(0) => v.stops[0].1,
                None => v.stops[v.stops.len() - 1].1,
                Some(i) => {
                    let ((a, van), (b, naar)) = (v.stops[i - 1], v.stops[i]);
                    let f = (t - a) / (b - a);
                    std::array::from_fn(|i| van[i] + (naar[i] - van[i]) * f)
                }
            }
        }
        // een portret: een hoofd met schouders; een ander beeld: schuine banen
        Fill::Image { image, part, ink } => {
            let uv = part.low + (p - r.low) / r.size() * part.size();
            if *image == PORTRET {
                let hoofd = ((uv - vec2(0.5, 0.35)) / vec2(0.2, 0.22)).length() < 1.0;
                let schouders = ((uv - vec2(0.5, 1.0)) / vec2(0.46, 0.38)).length() < 1.0;
                match (hoofd, schouders) {
                    (true, _) => [0.80, 0.62, 0.52, ink[3]],
                    (_, true) => [0.16, 0.20, 0.34, ink[3]],
                    _ => [0.0; 4],
                }
            } else {
                let baan = ((uv.x * 3.0 + uv.y * 2.0) * 2.0) as i32 % 2 == 0;
                if baan { [0.95, 0.66, 0.0, ink[3]] } else { [0.83, 0.13, 0.17, ink[3]] }
            }
        }
    }
}

//! De Stand, het camerabeeld en de beeldklok bepalen alle veranderlijke delen van de Zaal.
//! De GPU krijgt een Frame en de bijbehorende materiaalwaarden.
use crate::{
    camera::{assen, camera, lens, verloop},
    kleurgolf::{self, Opbouw, Opbouwdeel, zacht},
    klok::{Beeldklok, Beeldtijd},
    layout2d::Zaalopbouw,
    licht,
};
use gedeeld::{
    Graphic, Kleur, Rol, Stand, Uitzendmodus,
    camera::Camerapunt,
    sjabloon::{Overgangsvorm, Stijlkleur},
    zaalprofiel::Zaalprofiel,
};
use glam::{Vec2, Vec3};
use heaven_render::{Camera, Curve, Finish, Frame, Lamp, Thing};
use std::sync::Arc;

pub struct Zaal {
    pub profiel: Arc<Zaalprofiel>,
    pub dingen: Vec<Thing>,
    pub schil: Vec<usize>,
    pub scherp: Vec<Vec3>,
    pub lampen: Vec<Lamp>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Leer {
    pub kleur: Vec3,
    pub straling: Vec3,
}

impl Leer {
    fn meng(self, andere: Self, t: f32) -> Self {
        Self { kleur: self.kleur.lerp(andere.kleur, t), straling: self.straling.lerp(andere.straling, t) }
    }
}

fn lineair(k: Kleur) -> Vec3 {
    Vec3::from([k.r, k.g, k.b].map(|x| {
        let c = x as f32 / 255.;
        if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    }))
}

// OKLCH, met de tint als eenheidsvector in het a,b-vlak. Bij een kleur buiten
// sRGB zoeken we de grootste chroma die op deze lichtheid nog past.
fn variant(rgb: Vec3, licht: f32, verzadiging: f32) -> Vec3 {
    if rgb.max_element() - rgb.min_element() < 1e-6 {
        return Vec3::splat((rgb.x * licht.powi(3)).clamp(0., 1.));
    }
    let rij = |a, b, c| rgb.dot(Vec3::new(a, b, c)).cbrt();
    let l = rij(0.41222146, 0.53633255, 0.051445995);
    let m = rij(0.2119035, 0.6806995, 0.10739696);
    let s = rij(0.08830246, 0.28171885, 0.6299787);
    let held = ((0.21045426 * l + 0.7936178 * m - 0.004072047 * s) * licht).clamp(0., 1.);
    let a = 1.9779985 * l - 2.4285922 * m + 0.4505937 * s;
    let b = 0.025904037 * l + 0.78277177 * m - 0.80867577 * s;
    let terug = |c: f32| {
        let l = (held + c * (0.39633778 * a + 0.21580376 * b)).powi(3);
        let m = (held - c * (0.105561346 * a + 0.06385417 * b)).powi(3);
        let s = (held - c * (0.08948418 * a + 1.2914855 * b)).powi(3);
        Vec3::new(
            4.0767417 * l - 3.3077116 * m + 0.23096994 * s,
            -1.268438 * l + 2.6097574 * m - 0.34131938 * s,
            -0.0041960863 * l - 0.7034186 * m + 1.7076147 * s,
        )
    };
    let past = |v: Vec3| v.min_element() >= -1e-6 && v.max_element() <= 1. + 1e-6;
    let doel = terug(verzadiging);
    if past(doel) {
        return doel.clamp(Vec3::ZERO, Vec3::ONE);
    }
    let (mut laag, mut hoog) = (0., verzadiging);
    for _ in 0..10 {
        let c = (laag + hoog) * 0.5;
        if past(terug(c)) { laag = c } else { hoog = c }
    }
    terug(laag).clamp(Vec3::ZERO, Vec3::ONE)
}

fn gekleurd(k: Kleur, kracht: f32, nabij: f32) -> Leer {
    let rgb = lineair(k);
    // Verander alleen de lichtheid en chroma. De tint blijft gelijk, ook bij vol rood.
    let kleur = variant(rgb, 1.04 + kracht * 0.045, 0.91 + kracht * 0.09) * 1.22;
    let lamp = if k == gedeeld::sjabloon::GRIJS { 0. } else { (0.68 + 0.6 * kracht) * (1. - 0.65 * nabij) };
    Leer { kleur: kleur * 0.49, straling: kleur * lamp }
}

#[derive(Default)]
pub struct Volging {
    pub(crate) avond: crate::avond::Avond,
    wissel: bool,
    kleurknip: bool,
    coalitie: bool,
    accent: Vec3,
    snelheid: f32,
    kracht: f32,
    laatste_nabij: f32,
    van: Vec<Leer>,
    naar: Vec<Option<Kleur>>,
    rang: Vec<usize>,
    begin: Option<Beeldtijd>,
    duur: f32,
    vorm: Option<Overgangsvorm>,
    toon: Option<u64>,
    boog: bool,
    opbouw: Option<(Opbouw, Beeldtijd, Option<Beeldtijd>)>,
    dim: Overloop,
    neutraal: Overloop,
    titel: Overloop,
    persoon: Overloop,
    uitgelicht: Option<(usize, Option<Kleur>)>,
    lijn: f32,
    stil: f32,
    vorig: Option<(Camera, u32, Beeldtijd)>,
}

#[derive(Default)]
struct Overloop {
    van: f32,
    naar: f32,
    begin: Option<Beeldtijd>,
    duur: f32,
}
impl Overloop {
    fn op(&self, nu: Beeldtijd) -> f32 {
        if self.duur <= 0. {
            return self.naar;
        }
        let f = zacht((nu.sinds(self.begin.unwrap_or(nu)) / self.duur).clamp(0., 1.));
        self.van + (self.naar - self.van) * f
    }
    fn volg(&mut self, nu: Beeldtijd, naar: f32, duur: f32) {
        if self.naar != naar {
            *self = Self { van: self.op(nu), naar, begin: Some(nu), duur };
        }
    }
}

#[derive(Default, Debug, PartialEq, Clone)]
pub struct Vloer {
    pub lijn: [f32; 4],
    pub accent: Vec3,
    pub titel: Vec3,
    pub opbouw: Vec3,
    pub voeten: Vec<Vec2>,
}

pub struct Beeld {
    pub frame: Frame,
    pub stoelen: Vec<Leer>,
    pub vloer: Vloer,
    pub dim: f32,
    pub neutraal: f32,
    pub nabij: f32,
}

impl Volging {
    pub fn opbouw(&self) -> Option<Zaalopbouw<'_>> {
        self.opbouw.as_ref().map(|(opbouw, begin, over)| Zaalopbouw { opbouw, begin: *begin, overgeslagen: *over })
    }

    /// Eén keer per nieuwe Stand. Een onderbroken Golf begint bij de kleur die nu zichtbaar is.
    pub fn volg(&mut self, p: &Zaalprofiel, s: &Stand, rol: Rol, klok: &Beeldklok) {
        let nu = klok.nu();
        self.avond.volg(s, rol, klok);
        let voorbeeld = rol == Rol::Voorbeeld;
        let direct = self.naar.is_empty() || voorbeeld;
        let stijl = if voorbeeld { &s.stijl } else { s.stijl_van_ether() };
        let over = s.kleurovergang;
        let duur = if direct { 0. } else { kleurgolf::duur(over, stijl.snelheid) };
        let graphic =
            if voorbeeld { s.graphic_voor_voorbeeld().map(|g| &g.graphic) } else { s.ether.as_ref().map(|e| &e.graphic) };
        let eigen = if voorbeeld {
            if let Some(sb) = s.stoelbeeld_voor_voorbeeld() {
                Some(if matches!(sb.bron, gedeeld::Stoelbron::Uit) { Vec::new() } else { s.klaar_stoelkleuren.clone() })
            } else {
                graphic.and_then(|g| g.stoelkleuren_voor(p))
            }
        } else {
            None
        };
        let kleuren = eigen.as_deref().unwrap_or(&s.stoelkleuren);
        let naar: Vec<_> = (0..p.stoelaantal).map(|i| kleuren.get(i).copied()).collect();
        let toon = s.ether.as_ref().map(|e| e.getoond);
        let titel = matches!(graphic, Some(Graphic::Titelkaart { .. })) && p.titellicht.is_some();
        let kracht =
            if voorbeeld { stijl.kleurkracht } else { s.ether_kleurkracht.unwrap_or(stijl.kleurkracht) }.min(100) as f32 / 100.;
        let dim = p.omgevingslicht(!kleuren.is_empty(), kracht) * if titel { 0.5 } else { 1. };
        self.dim.volg(nu, dim, duur);
        self.neutraal.volg(nu, if kleuren.is_empty() { 0. } else { 1. }, duur);
        self.titel.volg(nu, if titel { 1. } else { 0. }, if direct { 0. } else { 0.8 });
        let stoel = graphic.and_then(Graphic::uitgelichte_stoel).and_then(|s| p.index(s));
        if let Some(i) = stoel {
            let partij = match graphic {
                Some(Graphic::Persoonskaart { gegevens: Some(g), .. }) => {
                    g.partij.as_deref().and_then(|naam| s.cijfers.partij(naam)).and_then(|v| v.kleur.parse().ok())
                }
                _ => None,
            };
            if self.uitgelicht.map(|v| v.0) != Some(i) {
                self.persoon = Overloop::default();
            }
            self.uitgelicht = Some((i, partij));
        }
        self.persoon.volg(
            nu,
            if stoel.is_some() { 1. } else { 0. },
            if direct { 0. } else { 50. / stijl.snelheid.max(10) as f32 },
        );
        self.coalitie = matches!(graphic, Some(Graphic::Coalitie { .. } | Graphic::Kabinetsstand { .. }));
        self.accent = lineair(stijl.kleur(Stijlkleur::Accent));
        self.snelheid = stijl.snelheid.max(10) as f32 / 100.;
        let opnieuw = over.vorm == Overgangsvorm::Opbouw && toon.is_some() && self.toon != toon && !kleuren.is_empty();
        let overslaan = self.vorm == Some(Overgangsvorm::Opbouw) && over.vorm != Overgangsvorm::Opbouw;
        self.toon = toon;
        if direct || naar != self.naar || opnieuw || overslaan {
            if !direct {
                self.van = self.leer(p, nu, self.laatste_nabij);
            }
            self.wissel = !direct && self.avond.verschuiving == Some(nu) && s.ether_stoelbeeld.is_none();
            // Een Golf of vervaging heeft doorlopende belichting. Wis de historie bij een harde kleurwissel.
            self.kleurknip |= duur == 0. && self.naar != naar;
            self.naar = naar;
            self.rang = vec![0; p.stoelaantal];
            for (r, &i) in p.stoelvolgorde.iter().enumerate() {
                self.rang[i] = r;
            }
            self.begin = Some(nu);
            self.duur = if self.wissel { 1.25 / self.snelheid } else { duur };
            self.vorm = if self.wissel {
                Some(Overgangsvorm::Vervagen)
            } else {
                (duur > 0.).then_some(over.vorm)
            };
            self.boog = s.uitzendmodus == Uitzendmodus::ProvincialeStaten;
            if let Some((_, _, eind)) = &mut self.opbouw {
                eind.get_or_insert(nu);
            }
            if self.vorm == Some(Overgangsvorm::Opbouw) {
                let op = if self.boog {
                    Opbouw::langs_boog(&self.naar, &self.rang, &p.stoelvolgorde, duur, over.opbouw)
                } else {
                    Opbouw::nieuw(&self.naar, &self.rang, duur, over.opbouw)
                };
                self.opbouw = Some((op, nu, None));
            }
        }
        self.kracht = kracht;
    }

    fn leer(&self, p: &Zaalprofiel, nu: Beeldtijd, nabij: f32) -> Vec<Leer> {
        let t = nu.sinds(self.begin.unwrap_or(nu)).max(0.);
        // Zonder uitslag zie je alleen het licht dat de stof of het leer weerkaatst.
        let gewoon = Leer { kleur: lineair(p.materialen.basiskleur), straling: Vec3::ZERO };
        // Houd ook in de schaduw de wachtkleur van het profiel zichtbaar.
        let basis = lineair(p.materialen.opbouwkleur.unwrap_or(p.materialen.basiskleur));
        let wacht = Leer { kleur: basis, straling: basis * 0.72 };
        self.naar
            .iter()
            .enumerate()
            .map(|(i, k)| {
                let doel = k.map_or(gewoon, |k| gekleurd(k, self.kracht, nabij));
                let Some(vorm) = self.vorm else { return doel };
                if self.wissel {
                    let f = zacht(((t * self.snelheid - 0.35) / 0.9).clamp(0., 1.));
                    return self.van[i].meng(doel, f);
                }
                if vorm == Overgangsvorm::Opbouw {
                    let (op, _, over) = self.opbouw.as_ref().unwrap();
                    if over.is_some() || t >= op.duur() {
                        return doel;
                    }
                    match op.deel(i, t) {
                        Opbouwdeel::Donker(f) => self.van[i].meng(if k.is_some() { wacht } else { gewoon }, f),
                        Opbouwdeel::Oplichten(f) => {
                            let mut leer = wacht.meng(doel, f);
                            leer.straling += doel.kleur * (0.25 * op.actief(i, t) + 0.4 * op.gloed(i, t));
                            leer
                        }
                    }
                } else {
                    if t >= self.duur {
                        return doel;
                    }
                    let laatste = p.stoelaantal - 1;
                    let f = if self.boog && vorm == Overgangsvorm::Vervagen {
                        kleurgolf::vervaag_langs_boog(self.rang[i], laatste, t, self.duur)
                    } else {
                        kleurgolf::voortgang(vorm, self.rang[i], laatste, t, self.duur)
                    };
                    self.van[i].meng(doel, f)
                }
            })
            .collect()
    }

    fn vloer(&mut self, p: &Zaalprofiel, cam: Camera, nu: Beeldtijd) -> Vloer {
        let mut v = Vloer::default();
        if let Some(t) = &p.titellicht {
            v.titel = assen(t.vloerplek).with_z(self.titel.op(nu) * 0.32)
        }
        if let Some(op) = self.opbouw().filter(|o| o.overgeslagen.is_none() && nu.sinds(o.begin) < o.opbouw.duur())
            && let Some((k, t)) = op.opbouw.stap(nu.sinds(op.begin))
        {
            let x = t / op.opbouw.lengte(k).max(0.001);
            let f = |a: f32| zacht(a.clamp(0., 1.));
            let top = f(x / 0.2) * (1. - 0.15 * f((x - 0.2) / 0.3)) * (1. - f((x - 0.88) / 0.12));
            v.opbouw = Vec3::new(1., 0.93, 0.82).lerp(lineair(op.opbouw.stappen[k]), 0.25) * top * 0.26;
            for (i, s) in op.opbouw.stap_van.iter().enumerate() {
                if *s == Some(k) {
                    let voet = assen(p.stoelen[i].positie).truncate();
                    v.voeten.push(voet - voet.normalize_or_zero() * p.stoelvoet_voor.unwrap_or(0.3));
                }
            }
        }
        if let Some((oud, _, tijd)) = self.vorig {
            let dt = nu.sinds(tijd).max(0.);
            let (m, r) = if cam.eye.z >= p.schil.studio_stil_y.unwrap_or(p.schil.plafond_y) { (2., 0.25) } else { (0.15, 0.05) };
            if !self.coalitie || cam.eye.distance(oud.eye) > dt * m || cam.turn.angle_between(oud.turn) > dt * r {
                self.stil = 0.
            } else {
                self.stil += dt
            }
            let stap = dt * self.snelheid / 0.6;
            if !self.coalitie {
                self.lijn = (self.lijn - stap).max(0.)
            } else if self.stil >= 0.25 || self.lijn > 0. {
                self.lijn = (self.lijn + stap).min(1.)
            }
        }
        if let [a, .., b] = p.meerderheidslijn.as_slice()
            && self.lijn > 0.
        {
            let van = assen(*a).truncate();
            let naar = van.lerp(assen(*b).truncate(), 1. - (1. - self.lijn).powi(3));
            v.lijn = [van.x, van.y, naar.x, naar.y];
            v.accent = self.accent.lerp(Vec3::ONE, 0.12) * (self.lijn * 3.).min(1.) * 2.;
        }
        v
    }

    pub fn beeld(&mut self, z: &Zaal, punt: Camerapunt, maat: [u32; 2], klok: &Beeldklok) -> Beeld {
        let nu = klok.nu();
        let p = &z.profiel;
        let mut cam = camera(punt.stand, maat);
        let sterkte = self.persoon.op(nu);
        let persoon = self.uitgelicht.filter(|_| sterkte > 0.);
        let nabij = lens(&mut cam, p, &z.scherp, punt.stand.beeldhoek, persoon.map(|v| (v.0, sterkte)));
        if let Some(lens) = &mut cam.lens {
            // De mediaan van de zichtbare rugleuningen kan bij één nieuwe buur verspringen.
            // Bij een knip is het vorige focusvlak niet meer van belang.
            if let Some((oud, snede, tijd)) = self.vorig
                && snede == punt.snede
                && let Some(vorig) = oud.lens
            {
                let dt = nu.sinds(tijd);
                let doel = lens.focus;
                lens.focus = vorig.focus + (doel - vorig.focus) * (1. - (-dt * 6.).exp());
                if (doel - lens.focus).abs() < 0.001 {
                    lens.focus = doel;
                }
            }
        }
        self.laatste_nabij = nabij;
        let dim = self.dim.op(nu) * (1. - 0.7 * nabij);
        let mut vloer = self.vloer(p, cam, nu);
        let neutraal = self.neutraal.op(nu);
        let interieur = (1. - neutraal) * (1. - nabij);
        let mut frame = Frame {
            camera: cam,
            seconds: nu.sinds(Beeldklok::default().nu()),
            cut: std::mem::take(&mut self.kleurknip) || self.vorig.is_none_or(|(_, snede, _)| snede != punt.snede),
            things: z.dingen.clone(),
            lamps: z.lampen.clone(),
            // Laat de kleurcorrectie van het interieur uitlopen vóór de partijkleuren op volle sterkte zijn.
            finish: Finish {
                exposure: 0.68,
                curve: Curve::Film,
                bloom: 0.04 + 0.055 * interieur,
                saturation: 1. + 0.085 * interieur,
                contrast: 1. - 0.025 * interieur,
                vignette: 0.034 * interieur,
                grain: 0.018 * interieur,
                ..Default::default()
            },
            words: verloop(&cam, p, maat, self.lijn).into_iter().collect(),
            ..Default::default()
        };
        // De schil is volledig weg als de camera het plafond of de voorwand bereikt.
        let [_, y, diepte] = punt.stand.positie;
        let plafond = p.schil.plafond_y - y;
        let wand = p.schil.voor_z - diepte;
        let weg = if p.schil.studioverloop.is_some() {
            // De studio begint pas boven de voorwand. Laat de schil bij een
            // lage camera tegen de wand intact, anders verdwijnt ook het dak.
            if plafond <= 0. || wand <= 0. {
                1.
            } else {
                let omhoog = zacht((1. + (y - p.vliegruimte.studio.vloer) / 0.9).clamp(0., 1.));
                omhoog * zacht((1. - wand / 0.9).clamp(0., 1.))
            }
        } else {
            zacht((1. - plafond.min(wand) / 0.9).clamp(0., 1.))
        };
        for &i in &z.schil {
            let ding = &frame.things[i];
            // seen blijft aan voor indirecte stralen. fades bepaalt alleen het camerabeeld.
            if weg > 0. {
                frame.fades.push((ding.id..ding.id + 1, weg));
            }
        }
        for l in &mut frame.lamps {
            l.power *= dim;
        }
        frame.lamps.extend(licht::sleutel(p, &cam, nabij, sterkte));
        if self.titel.op(nu) > 0. {
            frame.lamps.extend(licht::titel(p, self.titel.op(nu)))
        }
        let mut stoelen = self.leer(p, nu, nabij);
        if let Some(begin) = self.avond.grens
            && let Some(&i) = p.stoelvolgorde.get(p.meerderheid.saturating_sub(1) as usize)
        {
            let [aanloop, rust] = self.avond.stijl.accenttijden();
            let t = nu.sinds(begin) * self.snelheid - aanloop;
            let f = zacht((t / 0.3).clamp(0., 1.)) * (1. - zacht(((t - 0.3 - rust) / 0.4).clamp(0., 1.)));
            stoelen[i].straling += self.accent * f * 0.6;
            vloer.accent *= 1. + 0.5 * f;
        }
        for (i, s) in stoelen.iter_mut().enumerate() {
            s.kleur *= 1. - 0.65 * self.titel.op(nu);
            if let Some((j, partij)) = persoon {
                if i == j {
                    let mut doel = partij.map_or(*s, |k| gekleurd(k, self.kracht, nabij));
                    doel.straling += doel.kleur * 0.4;
                    *s = s.meng(doel, sterkte);
                } else {
                    s.kleur *= 1. - 0.35 * sterkte;
                    s.straling *= 1. - 0.35 * sterkte;
                }
            }
        }
        self.vorig = Some((cam, punt.snede, nu));
        Beeld { frame, stoelen, vloer, dim, neutraal, nabij }
    }
}

#[cfg(test)]
mod tests;

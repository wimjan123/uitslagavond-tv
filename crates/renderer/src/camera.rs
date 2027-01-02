//! De camera's volgen de server (ADR 0002): die stuurt 100 camerastanden per seconde, de
//! Renderer vult de beelden ertussen vloeiend in.
//!
//! De Renderer tekent een paar tikken achter de nieuwste stand, zodat er bijna altijd een stand
//! voor en na het beeld is. Hoe laat het bij de server is, schat hij uit de snelst aangekomen
//! standen; zo tekenen Ether en Reserve op hetzelfde moment dezelfde camera.

use std::collections::VecDeque;
use std::time::Instant;

use gedeeld::camera::{Camerabeeld, Camerapunt, Camerastand, TIKKEN_PER_SECONDE};
/// Hoeveel tikken de Renderer achter de geschatte tijd van de server tekent (40 ms).
const VERTRAGING: f64 = 4.0;
/// Hoeveel tikken per binnengekomen stand de schatting van de klok mag zakken: zo past hij zich
/// aan als het netwerk trager wordt, en springt hij terug als een stand snel aankomt.
const KLOK_ZAKT: f64 = 0.002;
/// Hoeveel standen de Renderer bewaart (2 seconden).
const BEWAAR: usize = 200;

/// De laatste camerastanden van de server.
pub struct Camerabeelden {
    begin: Instant,
    reeks: VecDeque<Camerabeeld>,
    /// Geschat verschil tussen het tiknummer van de server en onze klok in tikken.
    klok: Option<f64>,
}

impl Default for Camerabeelden {
    fn default() -> Self {
        Camerabeelden { begin: Instant::now(), reeks: VecDeque::new(), klok: None }
    }
}

impl Camerabeelden {
    fn tikken(&self, moment: Instant) -> f64 {
        moment.saturating_duration_since(self.begin).as_secs_f64() * f64::from(TIKKEN_PER_SECONDE)
    }

    /// Volg dezelfde gebufferde tikken als de camera. Ook het glas blijft bij
    /// de laatste ontvangen tik staan als de verbinding wegvalt.
    pub fn uitzendtijd(&self, moment: Instant) -> Option<f64> {
        let (a, b, f) = self.rond(moment)?;
        let tik = a.tik as f64 + (b.tik - a.tik) as f64 * f64::from(f);
        Some(tik / f64::from(TIKKEN_PER_SECONDE))
    }

    /// Neemt een stand aan die op `ontvangen` binnenkwam.
    pub fn neem(&mut self, beeld: Camerabeeld, ontvangen: Instant) {
        let verschil = beeld.tik as f64 - self.tikken(ontvangen);
        self.klok = Some(match self.klok {
            Some(k) if beeld.tik + 1 >= self.reeks.back().map_or(0, |b| b.tik) => verschil.max(k - KLOK_ZAKT),
            // de server is opnieuw gestart: opnieuw beginnen
            _ => {
                self.reeks.clear();
                verschil
            }
        });
        if self.reeks.back().is_some_and(|b| b.tik >= beeld.tik) {
            return;
        }
        self.reeks.push_back(beeld);
        while self.reeks.len() > BEWAAR {
            self.reeks.pop_front();
        }
    }

    /// De twee standen van de server rond dit moment en hoe ver het ertussen is (0 tot 1).
    fn rond(&self, moment: Instant) -> Option<(&Camerabeeld, &Camerabeeld, f32)> {
        let r = self.tikken(moment) + self.klok? - VERTRAGING;
        let i = self.reeks.partition_point(|b| (b.tik as f64) <= r);
        if i == self.reeks.len() {
            self.reeks.back().map(|l| (l, l, 1.0))
        } else if i == 0 {
            self.reeks.front().map(|e| (e, e, 0.0))
        } else {
            let (a, b) = (&self.reeks[i - 1], &self.reeks[i]);
            Some((a, b, ((r - a.tik as f64) / (b.tik - a.tik) as f64).clamp(0.0, 1.0) as f32))
        }
    }

    /// De camera's van de Ether, het Voorbeeld en de Videowand op dit moment in één opzoeking.
    pub fn alle_op(&self, moment: Instant) -> Option<(Camerapunt, Camerapunt, Option<Camerapunt>)> {
        let (a, b, f) = self.rond(moment)?;
        let wand = match (&a.videowand, &b.videowand) {
            (Some(x), Some(y)) => Some(tussen(x, y, f)),
            _ => b.videowand,
        };
        Some((tussen(&a.ether, &b.ether, f), tussen(&a.voorbeeld, &b.voorbeeld, f), wand))
    }
}
/// Een stand tussen twee standen in. Over een knip heen vult hij niets in.
fn tussen(a: &Camerapunt, b: &Camerapunt, f: f32) -> Camerapunt {
    if a.snede != b.snede || a.wereld != b.wereld {
        return if f < 1.0 { *a } else { *b };
    }
    Camerapunt { stand: tussen_stand(a.stand, b.stand, f), ..*b }
}

fn tussen_stand(a: Camerastand, b: Camerastand, f: f32) -> Camerastand {
    let hoek = |x: f32, y: f32| {
        use std::f32::consts::{PI, TAU};
        x + ((y - x + PI).rem_euclid(TAU) - PI) * f
    };
    Camerastand {
        positie: [0, 1, 2].map(|i| a.positie[i] + (b.positie[i] - a.positie[i]) * f),
        draai: hoek(a.draai, b.draai),
        helling: hoek(a.helling, b.helling),
        beeldhoek: a.beeldhoek + (b.beeldhoek - a.beeldhoek) * f,
    }
}

use gedeeld::zaalprofiel::Zaalprofiel;
use glam::{Quat, Vec2, Vec3};
use heaven_asset::{Camera, Fill, Gradient, Lens, Mix, Rect, Stroke};

pub fn assen([x, y, z]: [f32; 3]) -> Vec3 {
    Vec3::new(x, -z, y)
}

pub fn camera(c: Camerastand, maat: [u32; 2]) -> Camera {
    Camera {
        eye: assen(c.positie),
        turn: Quat::from_rotation_z(c.draai) * Quat::from_rotation_x(c.helling),
        width: 2. * ((c.beeldhoek * 0.5).tan() * maat[0] as f32 / maat[1] as f32).atan(),
        lens: None,
    }
}

/// Het midden van de rugleuning in beeldcoördinaten en de afstand langs de optische as.
pub fn projecteer(cam: &Camera, maat: [u32; 2], p: Vec3) -> Option<(Vec2, f32)> {
    let v = cam.turn.inverse() * (p - cam.eye);
    let half = Vec2::new(maat[0] as f32, maat[1] as f32) * 0.5;
    (v.y > 0.01).then(|| (half + Vec2::new(v.x, -v.z) * half.x / (v.y * (cam.width * 0.5).tan()), v.y))
}

pub(crate) fn lens(cam: &mut Camera, profiel: &Zaalprofiel, scherp: &[Vec3], hoek: f32, stoel: Option<(usize, f32)>) -> f32 {
    if cam.eye.z >= profiel.schil.plafond_y {
        return 0.;
    }
    let sterkte = crate::kleurgolf::zacht(((46. - hoek.to_degrees()) / 6.).clamp(0., 1.));
    let met_wapen = profiel.materialen.stoelwapen.is_some();
    if sterkte == 0. && !met_wapen {
        return 0.;
    }
    let mut voorgrond = 0f32;
    let mut afstand = 0.;
    let mut midden = vec![];
    let mut doel = None;
    let half_breed = (cam.width * 0.5).tan();
    let half_hoog = (hoek * 0.5).tan();
    for (i, s) in scherp.iter().enumerate() {
        let v = cam.turn.inverse() * (*s - cam.eye);
        if v.y <= 0.3 {
            continue;
        }
        let x = v.x.abs() / v.y / half_breed;
        let y = v.z.abs() / v.y / half_hoog;
        // Ook met een groothoek kan een rugleuning het beeld vullen. Laat het
        // wapen (20 cm) geleidelijk meetellen vanaf 13% van de beeldhoogte.
        if met_wapen && v.y < 2. && x < 1. && y < 1. {
            let groot = (0.10 / (v.y * half_hoog) - 0.13) / 0.09;
            let rand = (1. - x.max(y)) / 0.34;
            let gewicht = crate::kleurgolf::zacht(groot.min(rand).min((2. - v.y) / 0.6).clamp(0., 1.));
            if gewicht > voorgrond || (gewicht == voorgrond && v.y < afstand) {
                voorgrond = gewicht;
                afstand = v.y;
            }
        }
        if let Some((j, sterkte)) = stoel
            && i == j
            && x < 1.
            && y < 1.
        {
            doel = Some((v.y, sterkte));
        }
        if x < 0.5 && y < 0.6 {
            midden.push(v.y)
        }
    }
    if sterkte == 0. && voorgrond == 0. {
        return 0.;
    }
    midden.sort_by(f32::total_cmp);
    let normaal = midden.get(midden.len() / 2).copied();
    // Stel in dioptrieën scherp. Op een wijde opname blijft de belichting
    // van de hele zaal gelijk, ook als de camera langs één stoel glijdt.
    let normaal = if voorgrond > 0. {
        let ver = normaal.unwrap_or(afstand);
        Some(1. / ((1. - voorgrond) / ver + voorgrond / afstand))
    } else {
        normaal
    };
    let (focus, persoon) = match (doel, normaal) {
        (Some((y, t)), Some(m)) => (m + t * (y - m), t),
        (Some(d), None) => d,
        (None, Some(m)) => (m, 0.),
        (None, None) => return 0.,
    };
    let opening = (sterkte / (2.8 - 0.8 * persoon)).max(voorgrond / 1.8);
    cam.lens = Some(Lens { focus, fstop: opening.recip() });
    sterkte
}

pub(crate) fn verloop(cam: &Camera, p: &Zaalprofiel, maat: [u32; 2], lijn: f32) -> Option<Stroke> {
    let [van, tot] = p.schil.studioverloop?;
    let sterkte = crate::kleurgolf::zacht(((cam.eye.z - van) / (tot - van)).clamp(0., 1.));
    // De bovenrand van de studio neemt het plafond al vóór de passage over.
    // Laat daarna geleidelijk weer de tribune door het normale verloop heen zien.
    let grens = p.schil.plafond_y;
    // Houd het daklicht zichtbaar vanaf de tribune. Waar het vrije plafond
    // zelf boven de schil ligt, blijft de gewone aanloop van één meter nodig.
    let aanloop = if p.vliegruimte.plafond < grens { (grens - p.vliegruimte.plafond).clamp(0.3, 1.) } else { 1. };
    let overgang = crate::kleurgolf::zacht(((cam.eye.z - grens + aanloop) / (aanloop - 0.1)).clamp(0., 1.))
        * (1. - crate::kleurgolf::zacht(((cam.eye.z - grens - 0.15) / (tot - grens).max(0.1)).clamp(0., 1.)));
    if sterkte <= 0. && overgang <= 0. {
        return None;
    }
    let mut boven = 1f32;
    let mut onder = 0f32;
    for s in &p.stoelen {
        for dz in [0., p.stoelhoogte.unwrap_or(0.8)] {
            // Een rug achter de camera mag het hele verloop niet uitzetten.
            let Some((plek, _)) = projecteer(cam, maat, assen(s.positie) - Vec3::Z * dz) else {
                continue;
            };
            let y = plek.y / maat[1] as f32;
            boven = boven.min((y - 0.005).max(0.));
            onder = onder.max((y + 0.005).min(1.));
        }
    }
    if boven > onder {
        return None;
    }
    // Laat het verloop tijdens de groei van de lijn onder de cijfers zakken.
    if let Some(plek) = p.meerderheidsgetal
        && let Some((xy, _)) = projecteer(cam, maat, assen(plek) - Vec3::Y)
    {
        onder += (xy.y / maat[1] as f32 - onder).clamp(0., 1. - onder) * lijn;
    }
    let mut stops = vec![];
    let mut rij = |y, a| stops.push((y, [11. / 255., 15. / 255., 26. / 255., a]));
    for (t, a) in [(0., 0.9), (0.24, 0.85), (0.46, 0.72), (0.65, 0.5), (0.81, 0.24), (0.93, 0.07), (1., 0.)] {
        let dekking = overgang * (1. - crate::kleurgolf::zacht(((t - 0.46_f32) / 0.54).clamp(0., 1.)));
        rij(t * boven, dekking + (1. - dekking) * sterkte * a)
    }
    for (t, a) in [(0., 0.), (0.18, 0.3), (0.45, 0.62), (0.75, 0.8), (1., 0.88)] {
        rij(onder + (1. - onder) * t, a * sterkte)
    }
    Some(Stroke::Card {
        rect: Rect::new(Vec2::ZERO, Vec2::from_array(maat.map(|x| x as f32))),
        radii: [0.; 4],
        border: None,
        fill: Fill::Gradient(Gradient { angle: std::f32::consts::PI, stops, mix: Mix::Screen }),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use gedeeld::kaart::Wereld;
    use std::time::Duration;

    fn punt(x: f32, snede: u32) -> Camerapunt {
        Camerapunt {
            stand: Camerastand { positie: [x, 2.0, 0.0], draai: 0.0, helling: 0.0, beeldhoek: 1.0 },
            snede,
            wereld: Wereld::Zaal,
            provincie: None,
            feed: None,
        }
    }

    fn beeld(tik: u64, x: f32, snede: u32) -> Camerabeeld {
        Camerabeeld { tik, ether: punt(x, snede), voorbeeld: punt(-x, 0), opname: None, voorbeeld_rit: None, videowand: None }
    }

    #[test]
    fn de_videowand_volgt_de_camera_die_de_server_uitrekent() {
        let mut c = Camerabeelden::default();
        let t0 = c.begin;
        let ms = |n: u64| t0 + Duration::from_millis(n);
        for n in 0..10u64 {
            c.neem(Camerabeeld { videowand: Some(punt(100.0 + n as f32, 3)), ..beeld(n, 0.0, 0) }, ms(n * 10));
        }
        // net als de Ether vier tikken terug, vloeiend ingevuld
        let w = c.alle_op(ms(95)).unwrap().2.unwrap();
        assert!((w.stand.positie[0] - 105.5).abs() < 1e-3, "{:?}", w.stand.positie);
        // buiten Provinciale Staten stuurt de server geen wandcamera
        c.neem(beeld(10, 0.0, 0), ms(100));
        assert_eq!(c.alle_op(ms(500)).unwrap().2, None);
    }

    #[test]
    fn tussen_twee_tikken_vult_de_renderer_vloeiend_in() {
        let mut c = Camerabeelden::default();
        let t0 = c.begin;
        let ms = |n: u64| t0 + Duration::from_millis(n);
        // tik n komt binnen op n * 10 ms; de camera schuift 1 m per tik
        for n in 0..10u64 {
            c.neem(beeld(n, n as f32, 0), ms(n * 10));
        }
        // op 95 ms tekent hij 4 tikken eerder: tik 5,5
        let (e, v, _) = c.alle_op(ms(95)).unwrap();
        let (e, v) = (e.stand, v.stand);
        assert!((e.positie[0] - 5.5).abs() < 1e-3, "{:?}", e.positie);
        assert!((v.positie[0] + 5.5).abs() < 1e-3);
        // voorbij de laatste stand houdt hij die vast
        let e = c.alle_op(ms(500)).unwrap().0.stand;
        assert_eq!(e.positie[0], 9.0);
    }

    #[test]
    fn achtergrond_volgt_de_camera_ook_bij_uitval_en_herstel() {
        let mut c = Camerabeelden::default();
        let begin = c.begin;
        let ms = |n| begin + Duration::from_millis(n);
        c.neem(beeld(100, 0.0, 0), ms(0));
        assert_eq!(c.uitzendtijd(ms(500)), Some(1.0));
        c.neem(beeld(110, 0.0, 0), ms(100));
        assert!((c.uitzendtijd(ms(100)).unwrap() - 1.06).abs() < 1e-6);
        assert_eq!(c.uitzendtijd(ms(200)), Some(1.1));
        assert_eq!(c.uitzendtijd(ms(5000)), Some(1.1));
        c.neem(beeld(601, 0.0, 0), ms(5010));
        assert!((c.uitzendtijd(ms(5010)).unwrap() - 5.97).abs() < 1e-6);
    }

    #[test]
    fn een_laat_aangekomen_stand_verschuift_de_klok_niet() {
        let mut c = Camerabeelden::default();
        let t0 = c.begin;
        let ms = |n: u64| t0 + Duration::from_millis(n);
        c.neem(beeld(0, 0.0, 0), ms(0));
        c.neem(beeld(1, 1.0, 0), ms(10));
        c.neem(beeld(2, 2.0, 0), ms(60)); // 40 ms te laat
        c.neem(beeld(3, 3.0, 0), ms(61));
        let e = c.alle_op(ms(60)).unwrap().0.stand;
        assert!((e.positie[0] - 2.0).abs() < 0.01, "{:?}", e.positie);
    }

    #[test]
    fn over_een_knip_heen_vult_de_renderer_niets_in() {
        let mut c = Camerabeelden::default();
        let t0 = c.begin;
        let ms = |n: u64| t0 + Duration::from_millis(n);
        c.neem(beeld(0, 0.0, 0), ms(0));
        c.neem(beeld(1, 0.0, 0), ms(10));
        c.neem(beeld(2, 8.0, 1), ms(20));
        c.neem(beeld(3, 8.0, 1), ms(30));
        // tik 1,5: nog de oude plek, niet halverwege
        let e = c.alle_op(ms(55)).unwrap().0.stand;
        assert_eq!(e.positie[0], 0.0);
        let e = c.alle_op(ms(62)).unwrap().0.stand;
        assert_eq!(e.positie[0], 8.0);
    }

    #[test]
    fn over_een_wereldwissel_heen_vult_de_renderer_niets_in() {
        let mut c = Camerabeelden::default();
        let t0 = c.begin;
        let ms = |n: u64| t0 + Duration::from_millis(n);
        c.neem(beeld(0, 0.0, 0), ms(0));
        let mut kaart = beeld(1, 300.0, 0);
        kaart.ether.wereld = Wereld::Kaart;
        c.neem(kaart, ms(10));
        c.neem(Camerabeeld { tik: 2, ..kaart }, ms(20));
        let (e, _, _) = c.alle_op(ms(45)).unwrap();
        assert_eq!((e.wereld, e.stand.positie[0]), (Wereld::Zaal, 0.0), "halverwege nog de Zaal");
        let (e, _, _) = c.alle_op(ms(52)).unwrap();
        assert_eq!((e.wereld, e.stand.positie[0]), (Wereld::Kaart, 300.0));
    }

    #[test]
    fn zonder_server_houdt_de_camera_stil_en_na_een_herstart_staat_hij_meteen_op_de_nieuwe_plek() {
        let mut c = Camerabeelden::default();
        let t0 = c.begin;
        let ms = |n: u64| t0 + Duration::from_millis(n);
        // midden in een rit: tik 5000 en verder, de camera schuift 1 m per tik
        for n in 0..10u64 {
            c.neem(beeld(5000 + n, n as f32, 0), ms(n * 10));
        }
        // de server valt weg: het laatste beeld blijft staan
        let e = c.alle_op(ms(3000)).unwrap().0.stand;
        assert_eq!(e.positie[0], 9.0);

        // de server komt terug en telt opnieuw vanaf tik 0, met de camera ergens anders
        c.neem(beeld(0, 40.0, 0), ms(4000));
        for t in [4000, 4005, 4030] {
            let e = c.alle_op(ms(t)).unwrap().0.stand;
            assert_eq!(e.positie[0], 40.0, "op {t} ms: geen overgang vanaf de oude plek");
        }
        c.neem(beeld(1, 41.0, 0), ms(4010));
        let e = c.alle_op(ms(4100)).unwrap().0.stand;
        assert_eq!(e.positie[0], 41.0);
    }

    #[test]
    fn een_wijde_lens_volgt_het_wapen_op_de_voorste_rij_zonder_de_zaal_te_dimmen() {
        let mut p = gedeeld::zaalprofiel::standaard();
        std::sync::Arc::make_mut(&mut p).materialen.stoelwapen = Some("wapen".into());
        let mut stand = punt(0., 0).stand;
        stand.beeldhoek = 60f32.to_radians();
        let mut cam = camera(stand, [1920, 1080]);
        let rij = [0.7, 3., 4., 5., 6.].map(|d| cam.eye + Vec3::Y * d);
        assert_eq!(lens(&mut cam, &p, &rij, stand.beeldhoek, None), 0.);
        assert!((cam.lens.unwrap().focus - 0.7).abs() < 1e-5);
        lens(&mut cam, &p, &rij, stand.beeldhoek, Some((2, 1.)));
        assert!((cam.lens.unwrap().focus - 4.).abs() < 1e-5);
        let mut totaal = camera(stand, [1920, 1080]);
        lens(&mut totaal, &p, &rij[1..], stand.beeldhoek, None);
        assert!(totaal.lens.is_none());
    }

    #[test]
    fn een_close_up_houdt_de_rij_scherp_en_volgt_de_gekozen_stoel() {
        let p = gedeeld::zaalprofiel::standaard();
        let mut stand = punt(0., 0).stand;
        stand.beeldhoek = 30f32.to_radians();
        let mut cam = camera(stand, [1920, 1080]);
        let rij = [3., 4., 5.].map(|d| cam.eye + Vec3::Y * d);
        lens(&mut cam, &p, &rij, stand.beeldhoek, None);
        let totaal = cam.lens.unwrap();
        assert_eq!(totaal.focus, 4.);
        assert_eq!(totaal.fstop, 2.8);
        lens(&mut cam, &p, &rij, stand.beeldhoek, Some((0, 1.)));
        let gekozen = cam.lens.unwrap();
        assert_eq!(gekozen.focus, 3.);
        assert_eq!(gekozen.fstop, 2.);
    }

    #[test]
    fn de_camera_kijkt_zoals_de_server_rekent() {
        // draai 0: langs -z; positief: naar links (-x); helling positief: omhoog
        let vooruit = |d: f32, h: f32| {
            let s = Camerastand { positie: [0.0; 3], draai: d, helling: h, beeldhoek: 1.0 };
            (camera(s, [1920, 1080]).turn * Vec3::Y, assen(s.vooruit()))
        };
        for (d, h) in [(0.0, 0.0), (1.0, 0.0), (-0.7, 0.3), (2.5, -1.2)] {
            let (engine, server) = vooruit(d, h);
            assert!((engine - server).length() < 1e-5, "{d} {h}: {engine} tegen {server}");
        }
        let (engine, _) = vooruit(std::f32::consts::FRAC_PI_2, 0.0);
        assert!((engine - Vec3::NEG_X).length() < 1e-5);
    }
}

//! De camera's volgen de server (ADR 0002): die stuurt 100 camerastanden per seconde, de
//! Renderer vult de beelden ertussen vloeiend in.
//!
//! De Renderer tekent een paar tikken achter de nieuwste stand, zodat er bijna altijd een stand
//! voor en na het beeld is. Hoe laat het bij de server is, schat hij uit de snelst aangekomen
//! standen; zo tekenen Ether en Reserve op hetzelfde moment dezelfde camera.

use std::collections::VecDeque;
use std::time::Instant;

use bevy::prelude::*;
use gedeeld::Rol;
use gedeeld::camera::{Camerabeeld, Camerapunt, Camerastand, TIKKEN_PER_SECONDE};
use gedeeld::kaart::Wereld;

use crate::Rolinfo;
use crate::beeld::HoofdCamera;
use crate::volging::Standen;

/// Hoeveel tikken de Renderer achter de geschatte tijd van de server tekent (40 ms).
const VERTRAGING: f64 = 4.0;
/// Hoeveel tikken per binnengekomen stand de schatting van de klok mag zakken: zo past hij zich
/// aan als het netwerk trager wordt, en springt hij terug als een stand snel aankomt.
const KLOK_ZAKT: f64 = 0.002;
/// Hoeveel standen de Renderer bewaart (2 seconden).
const BEWAAR: usize = 200;

pub struct CameraPlugin;

impl Plugin for CameraPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<crate::zaal::Profiel>()
            .init_resource::<Camerabeelden>()
            .init_resource::<Cameraplekken>()
            .add_systems(PostUpdate, zet_camera.in_set(ZetCamera).before(TransformSystems::Propagate));
    }
}

/// Het systeem dat de camera's op hun plek zet; de Kaart volgt daarna.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ZetCamera;

/// Een camera die het Voorbeeld meetekent, naast de hoofdcamera: die volgt de Ether.
#[derive(Component)]
pub struct EtherCamera;

/// Waar de camera's van de Ether en het Voorbeeld nu staan, met hun wereld (Zaal of Kaart).
/// De Kaart ([`crate::kaart`]) tekent hiermee zijn eigen camera's.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct Cameraplekken {
    pub ether: Option<Camerapunt>,
    pub voorbeeld: Option<Camerapunt>,
    /// De camera van de Videowand, die de server uitrekent zoals die van de Ether (ADR 0002).
    pub videowand: Option<Camerapunt>,
}

impl Cameraplekken {
    /// De camera die een beeld met deze Bron toont.
    pub fn voor(&self, bron: crate::graphic::Bron) -> Option<Camerapunt> {
        match bron {
            crate::graphic::Bron::Ether => self.ether,
            crate::graphic::Bron::Klaar => self.voorbeeld,
            crate::graphic::Bron::Videowand => self.videowand,
        }
    }
}

/// De laatste camerastanden van de server.
#[derive(Resource)]
pub struct Camerabeelden {
    begin: Instant,
    reeks: VecDeque<Camerabeeld>,
    /// Geschat verschil tussen het tiknummer van de server en onze klok in tikken.
    klok: Option<f64>,
}

impl Default for Camerabeelden {
    fn default() -> Self {
        Camerabeelden {
            begin: Instant::now(),
            reeks: VecDeque::new(),
            klok: None,
        }
    }
}

impl Camerabeelden {
    fn tikken(&self, moment: Instant) -> f64 {
        moment.saturating_duration_since(self.begin).as_secs_f64() * f64::from(TIKKEN_PER_SECONDE)
    }

    /// Volg dezelfde gebufferde tikken als de camera. Ook het glas blijft bij
    /// de laatste ontvangen tik staan als de verbinding wegvalt.
    pub(crate) fn uitzendtijd(&self, moment: Instant) -> Option<f64> {
        let (a, b, f) = self.rond(moment)?;
        let tik = a.tik as f64 + (b.tik - a.tik) as f64 * f64::from(f);
        Some(tik / f64::from(TIKKEN_PER_SECONDE))
    }

    /// Herhaal de laatste camerastand op de klok van een beeldproef van 50 Hz.
    /// Eén sample per beeld maakt de proef onafhankelijk van de snelheid van de GPU.
    #[cfg(test)]
    pub(crate) fn proefstap(&mut self, tik: &mut u64) {
        self.proefstap_met(tik, 1);
    }

    /// Zoals [`Self::proefstap`], maar voor `beelden` beelden van 20 ms ineens (2 tikken per beeld).
    #[cfg(test)]
    pub(crate) fn proefstap_met(&mut self, tik: &mut u64, beelden: u32) {
        let laatste = *self.reeks.back().expect("een camerastand voor de beeldproef");
        *tik += 2 * u64::from(beelden);
        self.reeks.clear();
        self.neem(Camerabeeld { tik: *tik, ..laatste }, Instant::now());
    }

    /// Neemt een stand aan die op `ontvangen` binnenkwam.
    pub fn neem(&mut self, beeld: Camerabeeld, ontvangen: Instant) {
        let verschil = beeld.tik as f64 - self.tikken(ontvangen);
        self.klok = Some(match self.klok {
            Some(k) if beeld.tik + 1 >= self.reeks.back().map_or(0, |b| b.tik) => {
                verschil.max(k - KLOK_ZAKT)
            }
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

    /// De camera's van de Ether en het Voorbeeld op dit moment, of `None` zonder standen.
    #[cfg(test)]
    pub fn op(&self, moment: Instant) -> Option<(Camerapunt, Camerapunt)> {
        let (a, b, f) = self.rond(moment)?;
        Some((tussen(&a.ether, &b.ether, f), tussen(&a.voorbeeld, &b.voorbeeld, f)))
    }

    /// De camera van de Videowand op dit moment, zoals de server hem uitrekent (ADR 0002).
    #[cfg(test)]
    pub fn videowand(&self, moment: Instant) -> Option<Camerapunt> {
        let (a, b, f) = self.rond(moment)?;
        match (&a.videowand, &b.videowand) {
            (Some(x), Some(y)) => Some(tussen(x, y, f)),
            _ => b.videowand,
        }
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

/// Plek en lens van een Bevy-camera bij een camerastand.
pub fn transform(stand: &Camerastand) -> Transform {
    Transform::from_translation(Vec3::from(stand.positie)).with_rotation(Quat::from_euler(
        EulerRot::YXZ,
        stand.draai,
        stand.helling,
        0.0,
    ))
}

pub fn projectie(stand: &Camerastand) -> Projection {
    Projection::Perspective(PerspectiveProjection {
        fov: stand.beeldhoek,
        near: 0.05,
        far: 200.0,
        ..default()
    })
}

/// Waar de camera staat zolang er nog geen stand van de server is: het gekozen Standpunt (of het
/// begin van de gekozen Camerarit) uit de Stand, of anders Totaal vanaf voorzitter.
fn zonder_server(standen: &Standen, rol: Rol, profiel: &gedeeld::zaalprofiel::Zaalprofiel) -> Camerapunt {
    let totaal = || profiel.standpunt("A").expect("vast Standpunt A").stand;
    let punt = |stand| Camerapunt { stand, snede: 0, wereld: Default::default(), provincie: None, feed: None };
    let Some(s) = standen.huidig.as_ref().map(|s| &s.stand) else {
        return punt(totaal());
    };
    let letter = match (&s.klaar, rol) {
        (Some(k), Rol::Voorbeeld) => k.standpunt(),
        _ => std::borrow::Cow::Borrowed(s.camera.standpunt.as_str()),
    };
    let (wereld, provincie) = s.wereld_en_provincie_van(&letter);
    let feed = gedeeld::ar::camera_van_sleutel(&letter);
    Camerapunt { wereld, provincie, feed, ..punt(s.camerastand_van(&letter).unwrap_or_else(totaal)) }
}

/// Waar de camera van de Videowand staat zolang er nog geen stand van de server is: op zijn
/// Kaart-Standpunt (in Meerderheid heel Nederland). Buiten Provinciale Staten geen.
fn wand_zonder_server(standen: &Standen) -> Option<Camerapunt> {
    let s = &standen.huidig.as_ref()?.stand;
    if s.uitzendmodus != gedeeld::Uitzendmodus::ProvincialeStaten {
        return None;
    }
    let w = &s.videowand;
    let letter = if w.stand == gedeeld::videowand::Wandstand::Meerderheid { gedeeld::kaart::NEDERLAND } else { w.standpunt.as_str() };
    let p = s.standpunt(letter).filter(|p| p.wereld == Wereld::Kaart).or_else(|| s.standpunt(gedeeld::kaart::NEDERLAND))?;
    Some(Camerapunt { stand: p.stand, snede: 0, wereld: Wereld::Kaart, provincie: p.provincie, feed: None })
}

fn zet(stand: &Camerastand, t: &mut Transform, p: &mut Projection) {
    let nieuw = transform(stand);
    if *t != nieuw {
        *t = nieuw;
    }
    let nieuw = projectie(stand);
    if !matches!((&*p, &nieuw), (Projection::Perspective(a), Projection::Perspective(b)) if a.fov == b.fov)
    {
        *p = nieuw;
    }
}

pub(crate) fn zet_camera(
    profiel: Res<crate::zaal::Profiel>,
    beelden: Res<Camerabeelden>,
    standen: Res<Standen>,
    rolinfo: Res<Rolinfo>,
    mut plekken: ResMut<Cameraplekken>,
    mut hoofd: Query<(&mut Transform, &mut Projection), (With<HoofdCamera>, Without<EtherCamera>)>,
    mut ether: Query<(&mut Transform, &mut Projection), (With<EtherCamera>, Without<HoofdCamera>)>,
) {
    let nu = Instant::now();
    let (e, v, videowand) = match beelden.alle_op(nu) {
        Some(alle) => alle,
        None => (
            zonder_server(&standen, Rol::Ether, &profiel.0),
            zonder_server(&standen, Rol::Voorbeeld, &profiel.0),
            wand_zonder_server(&standen),
        ),
    };
    plekken.set_if_neq(Cameraplekken { ether: Some(e), voorbeeld: Some(v), videowand });
    let eigen = if rolinfo.rol == Rol::Voorbeeld { v } else { e };
    // op de Kaart blijft de camera van de Zaal staan waar hij was; de Kaart tekent zijn eigen
    for (mut t, mut p) in &mut hoofd {
        if eigen.wereld == Wereld::Zaal {
            zet(&eigen.stand, &mut t, &mut p);
        }
    }
    for (mut t, mut p) in &mut ether {
        if e.wereld == Wereld::Zaal {
            zet(&e.stand, &mut t, &mut p);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn punt(x: f32, snede: u32) -> Camerapunt {
        Camerapunt {
            stand: Camerastand {
                positie: [x, 2.0, 0.0],
                draai: 0.0,
                helling: 0.0,
                beeldhoek: 1.0,
            },
            snede,
            wereld: Wereld::Zaal,
            provincie: None,
            feed: None,
        }
    }

    fn beeld(tik: u64, x: f32, snede: u32) -> Camerabeeld {
        Camerabeeld {
            tik,
            ether: punt(x, snede),
            voorbeeld: punt(-x, 0),
            opname: None,
            voorbeeld_rit: None,
            videowand: None,
        }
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
        let w = c.videowand(ms(95)).unwrap();
        assert!((w.stand.positie[0] - 105.5).abs() < 1e-3, "{:?}", w.stand.positie);
        // buiten Provinciale Staten stuurt de server geen wandcamera
        c.neem(beeld(10, 0.0, 0), ms(100));
        assert_eq!(c.videowand(ms(500)), None);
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
        let (e, v) = c.op(ms(95)).unwrap();
        let (e, v) = (e.stand, v.stand);
        assert!((e.positie[0] - 5.5).abs() < 1e-3, "{:?}", e.positie);
        assert!((v.positie[0] + 5.5).abs() < 1e-3);
        // voorbij de laatste stand houdt hij die vast
        let e = c.op(ms(500)).unwrap().0.stand;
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
        let e = c.op(ms(60)).unwrap().0.stand;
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
        let e = c.op(ms(55)).unwrap().0.stand;
        assert_eq!(e.positie[0], 0.0);
        let e = c.op(ms(62)).unwrap().0.stand;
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
        let (e, _) = c.op(ms(45)).unwrap();
        assert_eq!((e.wereld, e.stand.positie[0]), (Wereld::Zaal, 0.0), "halverwege nog de Zaal");
        let (e, _) = c.op(ms(52)).unwrap();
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
        let e = c.op(ms(3000)).unwrap().0.stand;
        assert_eq!(e.positie[0], 9.0);

        // de server komt terug en telt opnieuw vanaf tik 0, met de camera ergens anders
        c.neem(beeld(0, 40.0, 0), ms(4000));
        for t in [4000, 4005, 4030] {
            let e = c.op(ms(t)).unwrap().0.stand;
            assert_eq!(e.positie[0], 40.0, "op {t} ms: geen overgang vanaf de oude plek");
        }
        c.neem(beeld(1, 41.0, 0), ms(4010));
        let e = c.op(ms(4100)).unwrap().0.stand;
        assert_eq!(e.positie[0], 41.0);
    }

    #[test]
    fn de_camera_kijkt_zoals_de_server_rekent() {
        // draai 0: langs -z; positief: naar links (-x); helling positief: omhoog
        let vooruit = |d: f32, h: f32| {
            let s = Camerastand {
                positie: [0.0; 3],
                draai: d,
                helling: h,
                beeldhoek: 1.0,
            };
            (transform(&s).forward().as_vec3(), Vec3::from(s.vooruit()))
        };
        for (d, h) in [(0.0, 0.0), (1.0, 0.0), (-0.7, 0.3), (2.5, -1.2)] {
            let (bevy, server) = vooruit(d, h);
            assert!(
                (bevy - server).length() < 1e-5,
                "{d} {h}: {bevy} tegen {server}"
            );
        }
        let (bevy, _) = vooruit(std::f32::consts::FRAC_PI_2, 0.0);
        assert!((bevy - Vec3::NEG_X).length() < 1e-5);
    }
}

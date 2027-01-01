//! Eén boog op het podium, twee gescheiden uitzendingen. Provincies krijgen
//! de kaart met Statenzetels. Alleen de Eerste Kamer krijgt de 75 zetels.
mod boog;
mod inhoud;
mod letters;

use super::bord::uv;
use super::net::{Rij, licht};
use super::opzet::{Ding, Nieuw, Opzet, Soort, Vlakbeeld};
use super::pakket::Pakket;
use super::ruimte::{vloei, zacht};
use super::set::Invoer;
use super::vlucht::kadreer_in;
use crate::kaart::Landstaat;
use crate::layout2d::{Letterkast, vel::Vel};
use boog::Boog;
use gedeeld::ar::Arbeeld;
use gedeeld::doorrekening::EK_ZETELS;
use gedeeld::onderdeel::Onderdeel;
use glam::{Affine3A, Quat, Vec3, Vec4};
use inhoud::{Beeld, Inhoud};
use letters::{DICHT, OPEN, WIT};

const AANTAL: usize = EK_ZETELS as usize;
const DREMPEL: usize = AANTAL / 2 + 1;
const STAP: f32 = 22.4;
const VLUCHT: f32 = 1.36;

#[derive(Default)]
pub struct Zetellijn {
    versie: Option<u64>,
    ar: Option<Arbeeld>,
    van: Option<Inhoud>,
    naar: Option<Inhoud>,
    tijd: f32,
    vlucht: f32,
}

impl Zetellijn {
    pub fn bouw(&mut self, i: &Invoer, ar: &Arbeeld, letters: &mut Letterkast, nieuw: &mut Nieuw) {
        if self.versie == Some(i.versie) && self.ar.as_ref() == Some(ar) {
            return;
        }
        self.versie = Some(i.versie);
        self.ar = Some(ar.clone());
        let inhoud = Inhoud::van(i.stand, ar);
        if self.naar != inhoud {
            self.van = std::mem::replace(&mut self.naar, inhoud);
            self.tijd = 0.;
        }
        if let Some(inhoud) = &self.naar {
            let mut vel = Vel::nieuw(letters, i.beelden, None);
            letters::teken(&mut vel, inhoud, self.van.as_ref(), &i.stand.stijl);
            nieuw.bord = Some(vel.streken);
        }
    }

    pub fn teken(&mut self, i: &Invoer, pakket: &Pakket, opzet: &mut Opzet, direct: bool, aan: f32) {
        let Some(nu) = &self.naar else { return };
        let dt = i.dt * f32::from(i.stand.stijl.snelheid.max(1)) / 100.;
        self.tijd = if direct { 5. } else { self.tijd + dt };
        // Een tweede druk op M keert de beweging om vanaf de huidige positie.
        // Ook een nieuwe uitslag of een wissel van camera laat de vlucht doorlopen.
        let vol = i.stand.zetellijn_volledig;
        self.vlucht = if direct {
            f32::from(u8::from(vol))
        } else if !i.stand.ether_ar.as_ref().is_some_and(Arbeeld::is_zetellijn) {
            // Uit beeld laat de huidige uitslag op haar plek verdwijnen.
            self.vlucht
        } else {
            (self.vlucht + if vol { dt / VLUCHT } else { -dt / VLUCHT }).clamp(0., 1.)
        };
        let t = self.tijd;
        let indeling = i.indeling.0;
        let boog = Boog::nieuw(
            opzet.kijk,
            indeling.ring.straal,
            indeling.vloer,
            pakket.plek.positie[1],
            self.vlucht,
            i.stand.stijl.zetellijnstijl(),
        );
        let aan_podium = 1. - boog.vol;
        // De onderrand blijft op het hout. Eerst de dunne lijn, dan het
        // oppervlak. Geen half leesbare cijfers onder de podiumrand.
        let open = 1. - aan_podium * (1. - vloei((aan - 0.08) / 0.56));
        let vlak = boog.maat(vloei(aan / 0.1), aan);
        let aan = boog.maat(vloei((aan - 0.58) / 0.39), aan);
        let mut rijen = Vec::with_capacity(840);
        let accent = licht(i.stand.stijl.kleuren.accent);
        let hoofd = licht(i.stand.stijl.kleuren.hoofd);
        let hoogte = boog.maat(520., 1110.);
        let breedte = boog.maat(2020., 1950.);
        let h = 16. + (hoogte - 16.) * open;
        let onder = -hoogte * 0.5;
        let boven = onder + h;
        boog.strook(&mut rijen, Vec3::new(0., onder + h * 0.5, 0.), [breedte, h], letters::VLAK, Vec4::splat(vlak));
        boog.rand(&mut rijen, boven, breedte, hoofd.extend(1.) * (vlak * open));
        // De randen volgen de ronding van het hout. In volledig beeld lopen ze
        // door tot net buiten het tv-kader.
        for (y, dikte, kleur) in [
            (boven - 2., 4., hoofd),
            (boven - 9., 9., hoofd * 0.18),
            (onder + 6., 12., licht(i.stand.stijl.kleuren.achtergrond) * 2.5),
            (onder + 14., 3., hoofd),
        ] {
            boog.strook(&mut rijen, Vec3::new(0., y, 1.), [breedte, dikte], WIT, kleur.extend(1.) * vlak);
        }
        if aan <= 0.001 {
            opzet.dingen.push(Ding { soort: Soort::Vlakken(Vlakbeeld::Bord), rijen, gespiegeld: false });
            return;
        }
        // Halverwege een wissel is het hele vorige opschrift weg. Ook bij
        // een directe Take van provincie naar Kamer mogen ze nooit mengen.
        let van = self.van.as_ref();
        let oud = van.is_some() && t < 0.12;
        let op = if van.is_none() {
            1.
        } else if oud {
            1. - vloei(t / 0.12)
        } else {
            vloei((t - 0.12) / 0.19)
        };
        let toon = if oud { van.unwrap_or(nu) } else { nu };
        let wissel = van.is_some_and(|v| v.zetels.is_empty() != nu.zetels.is_empty());
        let dekking = aan * if wissel { op } else { 1. };
        opschrift(&boog, toon, &mut rijen, oud, aan * op);
        if toon.zetels.is_empty() {
            opzet.dingen.push(Ding { soort: Soort::Vlakken(Vlakbeeld::Bord), rijen, gespiegeld: false });
            relief(&boog, van, toon, zacht((t - 0.12) / 0.42), dekking, &mut opzet.dingen);
        } else {
            // Binnen de Eerste Kamer begint de balk direct te bewegen, ook
            // terwijl de oude kop nog verdwijnt. De grens blijft zichtbaar.
            let begin = van.filter(|_| !wissel || oud);
            let doel = if wissel { toon } else { nu };
            let hoogte = balkhoogte(&boog, begin, doel, t);
            let breed = boog.maat(630., 732.);
            let plek = Vec3::new(STAP / 2., hoogte - boog.maat(89., 140.), 3.);
            let mut grens = letters::GRENS;
            if oud {
                grens[0] += letters::OUD;
            }
            boog.strook(&mut rijen, plek, [breed, breed * grens[3] / grens[2]], grens, Vec4::splat(dekking));
            zetelbalk(&boog, &mut rijen, begin, doel, t, hoogte, accent.extend(dekking));
            opzet.dingen.push(Ding { soort: Soort::Vlakken(Vlakbeeld::Bord), rijen, gespiegeld: false });
        }
    }
}

fn opschrift(boog: &Boog, toon: &Inhoud, rijen: &mut Vec<Rij>, oud: bool, aan: f32) {
    let m = |a, b| boog.maat(a, b);
    let mut tekst = |mut bron: [f32; 4], links: f32, y: f32, b: f32, h: f32, op: f32| {
        if aan * op <= 0. {
            return;
        }
        if oud {
            bron[0] += letters::OUD;
        }
        let hoogte = if h > 0. { h } else { b * bron[3] / bron[2] };
        boog.strook(rijen, Vec3::new(links + b / 2., y, 3.), [b, hoogte], bron, Vec4::splat(aan * op));
    };
    // De korte score maakt op dezelfde plek ruimte voor de hele verdeling.
    let klein = 1. - vloei((boog.vol - 0.26) / 0.22);
    let open = vloei((boog.vol - 0.48) / 0.51);
    let groot = vloei((boog.vol - 0.48) / 0.23);
    match toon.beeld {
        Beeld::Staten { sinds, .. } => staten(boog, toon, rijen, oud, aan, sinds.is_some()),
        Beeld::Overzicht(_) => {
            let x = m(-338., -265.);
            let b = m(1180., 1120.);
            let kop = m(91., 354.);
            tekst(letters::KOP, x, kop, b, 0., 1.);
            tekst(letters::CIJFERS, x, kop - 173., b, 0., klein);
            let mut tabel = letters::TABEL;
            tabel[3] *= open;
            let h = 655. * open;
            tekst(tabel, x, kop - 102. - h / 2., b, h, groot);
        }
        Beeld::Kamer(_) => {
            let x = m(-822., -856.);
            let b = -2. * x;
            let kop = m(141., 384.);
            tekst(letters::KOP, x, kop, b, 0., 1.);
            tekst(letters::CIJFERS, x, m(-4., 112.), m(1370., 1580.), 0., klein);
            let mut tabel = letters::KAMER;
            tabel[3] *= open;
            let h = 510. * open;
            tekst(tabel, x, kop - 102. - h / 2., b, h, groot);
        }
        Beeld::Kabinet(_) | Beeld::Onvolledig(_) => {
            let x = m(-822., -856.);
            tekst(letters::BRON, x, m(184., 364.), m(1280., 1390.), 0., 1.);
            tekst(letters::TOTAAL, x, m(44., 128.), -2. * x, 0., 1.);
        }
    }
}

/// Hetzelfde zetsel op het podium en voor de lens. De zetels en de namen
/// blijven bij elkaar terwijl de rechterkant van elke kolom ruimte maakt.
fn staten(boog: &Boog, toon: &Inhoud, rijen: &mut Vec<Rij>, oud: bool, aan: f32, vergelijking: bool) {
    if aan <= 0. {
        return;
    }
    let m = |a, b| boog.maat(a, b);
    let druk = |rijen: &mut Vec<Rij>, mut bron: [f32; 4], x: f32, y: f32, breed: f32, op: f32| {
        if op <= 0. {
            return;
        }
        if oud {
            bron[0] += letters::OUD;
        }
        boog.strook(rijen, Vec3::new(x + breed * 0.5, y, 3.), [breed, breed * bron[3] / bron[2]], bron, Vec4::splat(aan * op));
    };
    let midden = m(-676., -636.);
    let breed = m(536., 512.);
    druk(rijen, letters::PROVINCIE, midden - breed * 0.5, m(186., 385.), breed, 1.);
    let status = m(397., 410.);
    druk(rijen, letters::STATUS, midden - status * 0.5, m(99., 282.), status, 1.);
    let extra = if vergelijking { vloei((boog.vol - 0.48) / 0.48) } else { 0. };
    druk(rijen, letters::SINDS, midden - 211., m(-184., -397.), 422., extra);
    let Some(eerste) = toon.cijfers.first() else {
        return;
    };
    let kolommen = letters::Kolommen::nieuw(&toon.cijfers);
    let regels = kolommen.hoogte as f32;
    let stap = m((444. / regels).min(98.), (854. / regels).min(152.));
    let boven = (regels - 1.) * stap * 0.5;
    let links = m(-366., -330.);
    let tekstmaat = m(0.47, 0.54);
    let einde = m(216., 245.);
    let begin = einde + 24.;
    // De kortere balken rechts laten op een breed beeld wat ruimte aan de
    // linkerkolom. De schaal blijft identiek, ook bij een gedeelde koppositie.
    let max_links = f32::from(eerste.zetels.max(3));
    let max_rechts = toon.cijfers.get(kolommen.links()).map_or(0., |p| f32::from(p.zetels));
    let reserve = if vergelijking { 114. } else { 0. };
    let ruimte = 1194. - 64. - 2. * (269. + reserve);
    let vol = (ruimte / (max_links + max_rechts)).min((411. - reserve) / max_links);
    let stap_x = m(226. / max_links, vol);
    let tussen = m(641., 269. + max_links * vol + reserve + 64.);
    // Ook één zetel leest als een kort streepje. Houd bij een grote
    // koploper genoeg dikte over om de partijkleur op tv te herkennen.
    let hoogte = (stap_x * 0.68).clamp(m(11., 16.), m(14., 22.)).min(stap * 0.3);
    for (i, p) in toon.cijfers.iter().enumerate() {
        let (kolom, rij) = kolommen.plek(i);
        let x = links + kolom as f32 * tussen;
        let y = boven - rij as f32 * stap;
        let op = if p.zetels == 0 { extra } else { 1. };
        let [naam, getal, verschil] = kolommen.vakken(i);
        if rij > 0 {
            let vakbreedte = if kolom == 0 { tussen - m(85., 64.) } else { m(860., 864.) - x };
            boog.strook(
                rijen,
                Vec3::new(x + vakbreedte / 2., y + stap * 0.5, 2.),
                [vakbreedte, 1.65],
                WIT,
                Vec4::new(0.44, 0.68, 0.99, 1.) * (aan * op * 0.18),
            );
        }
        druk(rijen, naam, x, y, naam[2] * tekstmaat, op);
        druk(rijen, getal, x + einde - getal[2] * tekstmaat, y, getal[2] * tekstmaat, op);
        let lengte = f32::from(p.zetels) * stap_x;
        if p.zetels > 0 {
            boog.statenbalk(rijen, x + begin, y, [lengte, hoogte], licht(p.kleur).extend(1.) * aan);
        }
        if p.verschil.is_some_and(|d| d != 0) {
            druk(rijen, verschil, x + begin + lengte + 18., y, verschil[2] * 0.49, extra);
        }
    }
}

#[cfg(test)]
pub(super) fn is_statenbalk(r: &Rij) -> bool {
    let balk = uv(letters::BALK);
    r.uv[1] == balk[1] && r.uv[3] == balk[3]
}

#[cfg(test)]
pub(super) fn is_zetel(r: &Rij) -> bool {
    r.uv == uv(OPEN) || r.uv == uv(DICHT)
}

fn balkhoogte(boog: &Boog, vorige: Option<&Inhoud>, nu: &Inhoud, t: f32) -> f32 {
    // De balk, de streep en het bijschrift schuiven samen omhoog zodra de
    // partijtabel plaatsmaakt voor het kabinet.
    let ruimte = |inhoud: &Inhoud| f32::from(u8::from(matches!(inhoud.beeld, Beeld::Kabinet(_))));
    let van = vorige.map_or(ruimte(nu), ruimte);
    let overgang = if ruimte(nu) > van { vloei((t - 0.1) / 0.42) } else { vloei(t / 0.12) };
    let lift = (van + (ruimte(nu) - van) * overgang) * boog.vol * 138.;
    boog.maat(-111., -302.) + lift
}

fn zetelbalk(boog: &Boog, rijen: &mut Vec<Rij>, vorige: Option<&Inhoud>, nu: &Inhoud, t: f32, hoogte: f32, accent: Vec4) {
    let aan = accent.w;
    let h = boog.maat(70., 113.);
    // Een zetel houdt zijn plaats ten opzichte van de grens. Bij een
    // scenario vullen alleen de veranderde vakken van links naar rechts.
    // Bij verlies lopen ze in omgekeerde volgorde weer leeg.
    let oud = vorige.map(|v| v.zetels.as_slice()).unwrap_or_default();
    let verschil = |(a, b): (&inhoud::Zetel, &inhoud::Zetel)| a.kleur != b.kleur || a.open != b.open;
    let mut wissels = oud.iter().zip(&nu.zetels);
    let eerste = wissels.clone().position(verschil).unwrap_or(0);
    let laatste = wissels.rposition(verschil).unwrap_or(eerste);
    let terug = matches!((vorige.map(|v| &v.beeld), &nu.beeld), (Some(Beeld::Kabinet(a)), Beeld::Kabinet(b)) if a > b);
    for (n, nieuw) in nu.zetels.iter().enumerate() {
        let stap = if terug { laatste.saturating_sub(n) } else { n.saturating_sub(eerste) };
        let tijd = 0.12 + 0.28 * stap as f32 / (laatste - eerste).max(1) as f32;
        let zetel = if t < tijd { oud.get(n).unwrap_or(nieuw) } else { nieuw };
        let inkomst = if vorige.is_none() { vloei((t - 0.006 * n as f32) / 0.43) } else { 1. };
        let x = (n as f32 - (AANTAL / 2) as f32) * STAP + if n < DREMPEL { -6. } else { 6. };
        let plek = boog.op(x, hoogte - h * 0.5 * (1. - inkomst), 9.);
        let vorm = plek.groot(plek.maat * Vec3::new(STAP * 0.88, h * inkomst, 1.)).vorm();
        let kleur = licht(zetel.kleur).extend(1.) * (aan * inkomst);
        rijen.push(Rij::nieuw(vorm, kleur).met_uv(uv(if zetel.open { OPEN } else { DICHT })));
    }
    let grens = boog.op(STAP * 0.5, hoogte, 13.);
    let vorm = grens.groot(grens.maat * Vec3::new(boog.maat(6., 9.), boog.maat(111., 198.), 1.));
    rijen.push(Rij::nieuw(vorm.vorm(), accent.truncate().extend(1.) * aan).met_uv(uv(WIT)));
}

fn relief(boog: &Boog, van: Option<&Inhoud>, nu: &Inhoud, f: f32, aan: f32, dingen: &mut Vec<Ding>) {
    const DIKTE: f32 = 1.15;
    let vorig = van.filter(|v| v.zetels.is_empty()).unwrap_or(nu);
    let klein = |inhoud: &Inhoud| f32::from(u8::from(inhoud.provincie().is_some()));
    let compact = klein(vorig) + (klein(nu) - klein(vorig)) * f;
    let h = boog.maat(352., 562.) - compact * boog.maat(123., 78.);
    let (midden, schaal, _) = kadreer_in(&Arbeeld::Nederland, [0., 0., h, h]);
    let extra = (std::f32::consts::PI * boog.vol).sin();
    let plek = boog.op(
        -574. - compact * boog.maat(65., 10.),
        boog.maat(18., 5.) - compact * boog.maat(68., 38.),
        boog.maat(54., 40.) + 38. * extra,
    );
    let s = schaal * plek.maat.x;
    let draai = plek.draai * Quat::from_rotation_y(boog.maat(0.27, 0.06)) * Quat::from_rotation_x(boog.maat(1.4, 1.46));
    let vorm = Affine3A::from_scale_rotation_translation(Vec3::splat(s), draai, plek.plek - draai * (midden * s));
    let mut land = Landstaat::default();
    let vorm = boog.relief(plek.plek, vorm);
    land.plaats(vorm.into());
    let lift = |o| {
        let eerst = f32::from(u8::from(vorig.provincie() == Some(o)));
        let laatst = f32::from(u8::from(nu.provincie() == Some(o)));
        (eerst + (laatst - eerst) * f) * aan
    };
    for o in Onderdeel::PROVINCIES {
        let nieuw = licht(nu.kaartkleur(o, boog.stijl.land));
        let kleur = licht(vorig.kaartkleur(o, boog.stijl.land)).lerp(nieuw, f);
        let op = lift(o);
        land.hoogte(o, DIKTE, 25. * op);
        land.provincie(o, kleur, kleur.lerp(Vec3::ONE, 0.08 + 0.78 * op), kleur * 0.45);
    }
    dingen.push(Ding { soort: Soort::Relief(Box::new(land), aan), rijen: vec![], gespiegeld: false });

    // Projecteer de omtrek van de geheven provincie op het maaiveld.
    // Tijdens een wissel wordt de ene schaduw korter terwijl de andere groeit.
    for provincie in Onderdeel::PROVINCIES {
        let op = lift(provincie);
        if op < 0.01 {
            continue;
        }
        let mut schaduw = Landstaat::default();
        for ander in Onderdeel::PROVINCIES {
            if ander != provincie {
                schaduw.verberg(ander);
            }
        }
        schaduw.hoogte(provincie, 0., gedeeld::kaart::DIKTE * DIKTE + 0.1);
        let verschuiving = Affine3A::from_translation(Vec3::new(2., 0., 4.) * op);
        schaduw.plaats((vorm * verschuiving).into());
        dingen.push(Ding { soort: Soort::Relief(Box::new(schaduw), 0.47 * op), rijen: vec![], gespiegeld: false });
    }
}

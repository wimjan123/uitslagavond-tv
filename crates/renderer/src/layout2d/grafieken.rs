//! De grafieken: Uitslag per Partij en Winst en verlies (liggende balken), de Kolommengrafiek (los en op glas), de
//! Verloopgrafiek en de Duidingsgrafiek.

use gedeeld::Kleur;
use gedeeld::sjabloon::{Getalwaarde, Inhoud, Uitlijning, Zeteldeel};
use heaven_asset::{Fill, Ink};

use super::animatie::zacht_uit;
use super::blokken::{Vorig, deelkleur, leesbaar_op, tel};
use super::kabinetsteller::schaal_van;
use super::vel::{Letter, Vel, WIT, deel, inkt, met_dekking, vak};
use super::zetelbalk::{Onderweg, onderweg};

/// Waar de as van de Uitslaggrafiek begint: de korte namen staan ervoor, rechts uitgelijnd.
const AS_X: f32 = 300.0;
/// Waar de baan van de Winst-en-verliesgrafiek begint, met de korte namen ervoor.
const AS_X_MIDDEN: f32 = 200.0;
/// Tussen de korte naam en de as.
const NAAM_TOT_AS: f32 = 22.0;
/// Ruimte aan beide kanten van de baan van de Winst-en-verliesgrafiek voor het getal naast de langste balk, zoals
/// "−20 nu 0" en "+12 nieuw".
const GETALRUIMTE: f32 = 110.0;
/// Hoe dik een balk is.
const BALK: f32 = 32.0;

/// Winst of verlies als tekst: "+17", "0" of "−20" met een echt minteken.
fn winsttekst(verschil: i64) -> String {
    Getalwaarde::Getal { waarde: verschil, plus: true, achter: String::new() }.tekst()
}

/// Liggende balken. Bij Bijwerken schuift elke rij naar zijn nieuwe plek en groeien of krimpen de balken.
pub(super) fn teken_uitslag(vel: &mut Vel, inhoud: &Inhoud, b: f32, h: f32, vorig: Option<Vorig>) {
    let Inhoud::Uitslaggrafiek { rijen, as_in_het_midden, schaal, stap, letter, naamletter, tekstkleur, rasterkleur } = inhoud
    else {
        return;
    };
    if rijen.is_empty() {
        return;
    }
    let midden = *as_in_het_midden;
    let schaal = (*schaal).max(1) as f32;
    // De korte namen staan voor `as_x`. Rechts daarvan de baan; met de as in het midden houdt de baan aan beide kanten
    // ruimte voor het getal naast de langste balk.
    let as_x = if midden { AS_X_MIDDEN } else { AS_X };
    let baan = b - as_x;
    let (nul, lengte) = if midden {
        let half = ((baan - 2.0 * GETALRUIMTE) / 2.0).floor();
        (as_x + GETALRUIMTE + half, half)
    } else {
        (as_x, baan)
    };
    let rij_van = |n: usize| (h / n.max(1) as f32).min(45.0).floor();
    let rij = rij_van(rijen.len());
    let tekst = inkt(*tekstkleur, 1.0);
    let raster_hoog = (rij * rijen.len() as f32 + 16.0).min(h);
    let mut raster = |x: f32, kl: Ink| vel.vlak(vak(x.round(), 0.0, 2.0, raster_hoog), kl);
    let rasterinkt = inkt(*rasterkleur, 0.22);
    for z in (0..schaal as u32).step_by((*stap).max(1) as usize) {
        let x = lengte * z as f32 / schaal;
        if !midden {
            raster(nul + x, rasterinkt);
        } else if z == 0 {
            // de as zelf, in Tekst op 70 procent
            raster(nul, met_dekking(tekst, 0.7));
        } else {
            raster(nul - x, rasterinkt);
            raster(nul + x, rasterinkt);
        }
    }

    let oude = vorig.and_then(|v| match v.inhoud {
        Inhoud::Uitslaggrafiek { rijen, .. } => Some((rijen.as_slice(), v.voortgang)),
        _ => None,
    });
    let te_zien = |d: &&Zeteldeel| d.zetels > 0 || d.winst.is_some();
    // Bij Bijwerken: waar elke rij stond, zodat hij naar zijn nieuwe plek schuift.
    let hoogte = |d: &Zeteldeel, nu: f32| {
        let Some((oude, f)) = oude else { return nu };
        let stond = oude.iter().filter(te_zien).position(|o| o.partij == d.partij);
        let was = stond.map_or(nu, |i| 8.0 + rij_van(oude.iter().filter(te_zien).count()) * i as f32);
        was + (nu - was) * f
    };
    let naam = vel.letter(naamletter, 32.0, tekst);
    let getal = vel.letter(letter, 34.0, tekst);
    let zacht = inkt(*rasterkleur, 1.0);
    // met de as in het midden staat elke rij er, ook met nul verschil; een rij die weggaat verdwijnt meteen
    let delen: Vec<Onderweg> = if midden {
        onderweg(rijen, None, |_| 0.0)
    } else {
        onderweg(rijen, oude, |d| f32::from(d.zetels) / schaal).into_iter().filter(|d| d.naar > 0.0).collect()
    };
    for (i, Onderweg { deel: d, breed, zetels, .. }) in delen.into_iter().enumerate() {
        let y = hoogte(d, 8.0 + rij * i as f32);
        let l = vel.passend(&d.kort, naam, as_x - NAAM_TOT_AS);
        vel.schrijf_in(vak(0.0, y, as_x - NAAM_TOT_AS, rij), &d.kort, l, Uitlijning::Rechts);
        let balk_y = y + (rij - BALK) / 2.0;
        let Some(w) = d.winst else {
            vel.vlak(vak(nul, balk_y, lengte * breed, BALK), deelkleur(d));
            vel.schrijf_in(vak(nul + lengte * breed + 16.0, y, 0.0, rij), &zetels.to_string(), getal, Uitlijning::Links);
            continue;
        };
        // Winst naar rechts, verlies naar links: twee balken vanaf de as, waarvan er hooguit één te zien is. Bij
        // Bijwerken krimpt de ene en groeit de andere.
        let (was, f) = match oude {
            Some((oude, f)) => (oude.iter().find(|o| o.partij == d.partij).and_then(|o| o.winst).map_or(0, |o| o.verschil), f),
            None => (w.verschil, 1.0),
        };
        let kant = |v: i32| v.unsigned_abs() as f32 / schaal * lengte;
        let tussen = |van: f32, naar: f32| van + (naar - van) * f;
        let links = tussen(kant(was.min(0)), kant(w.verschil.min(0)));
        let rechts = tussen(kant(was.max(0)), kant(w.verschil.max(0)));
        vel.vlak(vak(nul - links, balk_y, links, BALK), deelkleur(d));
        vel.vlak(vak(nul, balk_y, rechts, BALK), deelkleur(d));
        // een nieuwe Partij: "nieuw"; een Partij die verdwijnt: "nu 0"
        let erbij = if w.nieuw { Some("nieuw") } else { (d.zetels == 0 && w.verschil < 0).then_some("nu 0") };
        let winst = winsttekst(tel(was.into(), w.verschil.into(), f));
        let mut stukken = vec![(winst.as_str(), if w.verschil == 0 { getal.in_inkt(zacht) } else { getal })];
        stukken.extend(erbij.map(|e| (e, naam.op(30.0).in_inkt(zacht))));
        let x = if w.verschil < 0 { nul - links - 16.0 - vel.rijmaat(&stukken, 8.0).x } else { nul + rechts + 14.0 };
        vel.schrijf_rij_midden(x, y, rij, &stukken, 8.0);
    }
}

/// Hoe ver een kolom is die `start` seconden na het begin in `duur` seconden groeit.
fn gegroeid(groei: f32, start: f32, duur: f32) -> f32 {
    zacht_uit((groei - start) / duur)
}

/// Een kolom die op `basis` staat en tot `doel` pixels groeit, met zijn Zetels erboven die meetellen.
struct Kolom {
    midden: f32,
    basis: f32,
    breed: f32,
    doel: f32,
    zetels: u16,
    gegroeid: f32,
    /// Tussen de kolom en het getal.
    gat: f32,
}

impl Kolom {
    /// Tekent de kolom en geeft de bovenkant van het getal.
    fn teken(&self, vel: &mut Vel, kleur: Ink, getal: Letter) -> f32 {
        let hoog = (self.doel * self.gegroeid).round();
        vel.vlak(vak(self.midden - self.breed / 2.0, self.basis - hoog, self.breed, hoog), kleur);
        let boven = self.basis - hoog - self.gat - getal.regel();
        let nu = (f32::from(self.zetels) * self.gegroeid).round() as u16;
        vel.schrijf_in(vak(self.midden, boven, 0.0, getal.regel()), &nu.to_string(), getal, Uitlijning::Midden);
        boven
    }
}

/// Hoe ver een stippellijn om een kolom loopt en hoe groot de gaten zijn, in pixels.
const STIP: f32 = 8.0;
const STIP_GAT: f32 = 6.0;

/// Een gestippelde lijn van 2 px van (`x`, `y`) over `lengte` pixels, liggend of staand.
fn stippellijn(vel: &mut Vel, x: f32, y: f32, lengte: f32, liggend: bool, kl: Ink) {
    let mut a = 0.0;
    while a < lengte {
        let l = STIP.min(lengte - a);
        vel.vlak(if liggend { vak(x + a, y, l, 2.0) } else { vak(x, y + a, 2.0, l) }, kl);
        a += STIP + STIP_GAT;
    }
}

/// De Kolommengrafiek: per Partij een staande kolom die vanaf de basislijn groeit, met de Zetels erboven, de korte naam
/// eronder en met een vergelijkingsset haar Zetels daarin als gestippelde omtrek en het verschil onder de naam.
pub(super) fn teken_kolommen(vel: &mut Vel, inhoud: &Inhoud, b: f32, h: f32, groei: f32) {
    let Inhoud::Kolommengrafiek { kolommen, vergelijking, logos, letter, naamletter, tekstkleur, naamkleur } = inhoud else {
        return;
    };
    if kolommen.is_empty() {
        return;
    }
    let naamkleur = inkt(*naamkleur, 1.0);
    if let Some(logos) = logos {
        let cijfers = vel.letter(letter, 0.0, naamkleur);
        return teken_staven_op_glas(vel, kolommen, logos, cijfers, b, h, groei);
    }
    let vorige = |d: &Zeteldeel| d.winst.map(|w| (i32::from(d.zetels) - w.verschil).max(0) as f32);
    let basis = h - 104.0;
    let boven = if vergelijking.is_some() { 64.0 } else { 16.0 };
    let hoogste = kolommen.iter().map(|d| f32::from(d.zetels).max(vorige(d).unwrap_or(0.0))).fold(1.0, f32::max);
    // ruimte voor het getal boven de hoogste kolom; een te laag Blok laat geen ruimte voor kolommen: dan blijven ze
    // plat, niet negatief
    let schaal = ((basis - boven - 66.0) / hoogste).clamp(0.0, 18.0);
    let cw = b / kolommen.len() as f32;
    let bw = (cw * 0.6).min(74.0).round();
    let getal_g = if cw >= 100.0 { 46.0 } else { (cw * 0.44).floor().max(24.0) };
    let naam_g = if cw >= 100.0 { 28.0 } else { (cw * 0.27).floor().max(20.0) };
    let getal = vel.letter(letter, getal_g, inkt(*tekstkleur, 1.0));
    let naam = vel.letter(naamletter, naam_g, naamkleur);
    // de uitleg bij de omtrek, rechtsboven
    if let Some(tekst) = vergelijking {
        let l = naam.op(28.0);
        let (breed, hoog) = (vel.breed(tekst, l), l.regel());
        let (x, y) = (b - breed - 40.0, (hoog - 30.0) / 2.0);
        stippellijn(vel, x, y, 30.0, false, naamkleur);
        stippellijn(vel, x + 24.0, y, 30.0, false, naamkleur);
        stippellijn(vel, x, y, 26.0, true, naamkleur);
        vel.schrijf(b - breed, 0.0, tekst, l);
    }
    vel.vlak(vak(0.0, basis, b, 2.0), met_dekking(WIT, 0.35));
    for (i, d) in kolommen.iter().enumerate() {
        let midden = (i as f32 + 0.5) * cw;
        let pk = deelkleur(d);
        // de omtrek van de vergelijkingsset, achter de kolom en iets breder
        if let Some(v) = vorige(d).filter(|v| *v > 0.0) {
            let oh = (v * schaal).round();
            let (x0, x1) = ((midden - bw / 2.0 - 7.0).round(), (midden + bw / 2.0 + 5.0).round());
            let lijn = met_dekking(pk, 0.9);
            stippellijn(vel, x0, basis - oh, oh, false, lijn);
            stippellijn(vel, x1, basis - oh, oh, false, lijn);
            stippellijn(vel, x0, basis - oh, x1 - x0 + 2.0, true, lijn);
        }
        let kolom = Kolom {
            midden,
            basis,
            breed: bw,
            doel: (f32::from(d.zetels) * schaal).round(),
            zetels: d.zetels,
            gegroeid: gegroeid(groei, 0.35 + i as f32 * 0.06, 1.1),
            gat: 6.0,
        };
        kolom.teken(vel, pk, getal);
        // de naam en het verschil onder de basislijn
        let onder = basis + 14.0;
        let l = vel.passend(&d.kort, naam, cw - 8.0);
        vel.schrijf_in(vak(midden, onder, 0.0, l.regel()), &d.kort, l, Uitlijning::Midden);
        if let Some(w) = d.winst {
            let (tekst, kl) = if w.nieuw {
                ("nieuw".to_string(), naamkleur)
            } else if w.verschil > 0 {
                (winsttekst(w.verschil.into()), getal.inkt)
            } else {
                (winsttekst(w.verschil.into()), met_dekking(naamkleur, 0.8))
            };
            let l2 = vel.passend(&tekst, getal.op(naam_g).in_inkt(kl), cw - 8.0);
            vel.schrijf_in(vak(midden, onder + l.regel() + 2.0, 0.0, l2.regel()), &tekst, l2, Uitlijning::Midden);
        }
    }
}

/// De kleuren van winst en verlies boven een staaf: licht genoeg voor de donkere plaat.
const WINST_OP_GLAS: Ink = [0.36, 0.82, 0.55, 1.0];
const VERLIES_OP_GLAS: Ink = [1.0, 0.36, 0.42, 1.0];

/// De Kolommengrafiek op een glazen plaat: per Partij een staaf op een as met haar logo erop, de Zetels erboven en
/// daarboven het verschil met de vergelijkingsset.
fn teken_staven_op_glas(
    vel: &mut Vel,
    kolommen: &[Zeteldeel],
    logos: &[Option<String>],
    cijfers: Letter,
    b: f32,
    h: f32,
    groei: f32,
) {
    let naamkleur = cijfers.inkt;
    let rand = 24.0;
    let cw = (b - 2.0 * rand) / kolommen.len() as f32;
    let bw = (cw * 0.56).min(96.0).round();
    let logo = (cw * 0.98).min(84.0).round();
    let g = (cw * 0.62).clamp(24.0, 46.0).round();
    // onder de as steekt het logo uit; boven de hoogste staaf passen de Zetels en het verschil
    let as_y = (h - 34.0 - logo * 0.8).round();
    let top = 30.0 + 2.5 * g;
    let hoogste = kolommen.iter().map(|d| d.zetels).max().unwrap_or(1).max(1);
    let schaal = ((as_y - top) / f32::from(hoogste)).max(0.0);
    for i in 1..=3 {
        let y = as_y - (as_y - top) * i as f32 / 3.0;
        vel.vlak(vak(rand * 0.5, y.round(), b - rand, 2.0), met_dekking(naamkleur, 0.22));
    }
    vel.vlak(vak(rand * 0.5, as_y, b - rand, 3.0), naamkleur);
    let getal = Letter { regelhoogte: 1.12, ..cijfers.op(g) };
    for (i, d) in kolommen.iter().enumerate() {
        let midden = rand + (i as f32 + 0.5) * cw;
        let pk = deelkleur(d);
        // het verschil, de Zetels en de staaf staan samen op de as en groeien samen
        let kolom = Kolom {
            midden,
            basis: as_y,
            breed: bw,
            doel: (f32::from(d.zetels) * schaal).round(),
            zetels: d.zetels,
            gegroeid: gegroeid(groei, 0.35 + i as f32 * 0.03, 0.8),
            gat: 0.0,
        };
        let boven = kolom.teken(vel, pk, getal);
        if let Some(w) = d.winst.filter(|w| w.verschil != 0) {
            let l = getal.in_inkt(if w.verschil > 0 { WINST_OP_GLAS } else { VERLIES_OP_GLAS });
            let tekst = winsttekst(w.verschil.into());
            vel.schrijf_in(vak(midden, boven - l.regel(), 0.0, l.regel()), &tekst, l, Uitlijning::Midden);
        }
        let cirkel = vak((midden - logo / 2.0).round(), (as_y - logo * 0.2).round(), logo, logo);
        if let Some(beeld) = vel.beeld(logos.get(i).and_then(Option::as_deref)) {
            vel.passend_beeld(cirkel, beeld, Uitlijning::Midden, 1.0);
        } else {
            // zonder logo: de korte naam in een cirkel in de partijkleur
            vel.rond(cirkel, logo / 2.0, Fill::Ink(pk));
            let l = cijfers.op((logo * 0.30).round()).in_inkt(leesbaar_op(d.kleur));
            let l = vel.passend(&d.kort, l, logo * 0.84);
            vel.schrijf_in(cirkel, &d.kort, l, Uitlijning::Midden);
        }
    }
}

/// Maten van de Verloopgrafiek binnen haar Plek, in pixels van het 1080p-beeld (zonder ronding, `docs/vormgeving.md`).
/// De letters groeien mee met de kleinste letter van de Stijl ([`schaal_van`]); de kolommen passen zich aan.
const VERLOOP_RAND: f32 = 24.0;
const VERLOOP_KOP: f32 = 22.0;
const VERLOOP_GETAL: f32 = 34.0;
const VERLOOP_JAAR: f32 = 24.0;
/// Hoe zichtbaar een historische kolom is tegen de gekozen set (1).
const VERLOOP_GEDIMD: f32 = 0.5;

/// De Verloopgrafiek: een kop, per verkiezing een compacte kolom in de partijkleur die vanaf de basislijn groeit met de
/// Zetels erboven en het jaartal eronder; de historische kolommen gedimd, de gekozen set rechts vol. De kleur van het
/// Blok is die van de basislijn.
pub(super) fn teken_verloop(vel: &mut Vel, inhoud: &Inhoud, k: Ink, b: f32, h: f32, groei: f32) {
    let Inhoud::Verloopgrafiek {
        kolommen,
        partijkleur,
        letter,
        naamletter,
        tekstkleur,
        naamkleur,
        vlakkleur,
        dekking,
        kleinste_letter,
    } = inhoud
    else {
        return;
    };
    if kolommen.is_empty() {
        return;
    }
    vel.vlak(vak(0.0, 0.0, b, h), inkt(*vlakkleur, deel(*dekking)));
    let s = schaal_van(f32::from(*kleinste_letter));
    let (tekst, zacht) = (inkt(*tekstkleur, 1.0), inkt(*naamkleur, 1.0));
    let kop = vel.letter(naamletter, VERLOOP_KOP * s, zacht);
    let breedte = b - 2.0 * VERLOOP_RAND;
    let titel = "Zetels per verkiezing";
    let l = vel.passend(titel, kop, breedte);
    vel.schrijf(VERLOOP_RAND, 18.0, titel, l);
    let basis = h - VERLOOP_RAND - VERLOOP_JAAR * s - 10.0;
    let boven = 18.0 + kop.grootte + 14.0;
    let hoogste = kolommen.iter().map(|k| f32::from(k.zetels)).fold(1.0, f32::max);
    let schaal = ((basis - boven - VERLOOP_GETAL * s - 8.0) / hoogste).max(0.0);
    let cw = breedte / kolommen.len() as f32;
    vel.vlak(vak(VERLOOP_RAND, basis, breedte, 2.0), met_dekking(k, 0.35));
    for (i, kolom) in kolommen.iter().enumerate() {
        let midden = VERLOOP_RAND + (i as f32 + 0.5) * cw;
        let kleur = if kolom.nu { tekst } else { zacht };
        let staaf = Kolom {
            midden,
            basis,
            breed: (cw * 0.56).min(64.0).round(),
            doel: (f32::from(kolom.zetels) * schaal).round(),
            zetels: kolom.zetels,
            gegroeid: gegroeid(groei, 0.45 + i as f32 * 0.08, 0.9),
            gat: 4.0,
        };
        let getal = vel.letter(letter, VERLOOP_GETAL * s, kleur);
        staaf.teken(vel, inkt(*partijkleur, if kolom.nu { 1.0 } else { VERLOOP_GEDIMD }), getal);
        let jaar = vel.passend(&kolom.jaar, kop.op(VERLOOP_JAAR * s).in_inkt(kleur), cw);
        vel.schrijf_in(vak(midden, basis + 8.0, 0.0, jaar.regel()), &kolom.jaar, jaar, Uitlijning::Midden);
    }
}

/// Meer rijen dan dit staan in twee kolommen.
const DUIDING_ONDER_ELKAAR: usize = 8;
const DUIDING_KOLOMRUIMTE: f32 = 96.0;
const DUIDING_NAAM: f32 = 270.0;
const DUIDING_GETAL: f32 = 300.0;
/// Ruimte voor het getal boven de streep.
const DUIDING_STREEP: f32 = 48.0;

/// De rijen van een Duiding: links de naam, een balk op een lichte baan en rechts het getal met de noot eronder. Het
/// neutrale begin van de balk is het deel dat er al was.
pub(super) fn teken_duiding(vel: &mut Vel, inhoud: &Inhoud, k: Ink, b: f32, h: f32) {
    let Inhoud::Duidingsgrafiek { rijen, streep, letter, naamletter, tekstkleur, naamkleur, accentkleur } = inhoud else {
        return;
    };
    if rijen.is_empty() {
        return;
    }
    let (tekst, zacht, accent) = (inkt(*tekstkleur, 1.0), inkt(*naamkleur, 1.0), inkt(*accentkleur, 1.0));
    let kolommen = if rijen.len() > DUIDING_ONDER_ELKAAR { 2 } else { 1 };
    let per_kolom = rijen.len().div_ceil(kolommen);
    let breed = (b - (kolommen - 1) as f32 * DUIDING_KOLOMRUIMTE) / kolommen as f32;
    let baan = breed - DUIDING_NAAM - DUIDING_GETAL;
    let boven = if streep.is_some() { DUIDING_STREEP } else { 0.0 };
    let rij = ((h - boven) / per_kolom as f32).min(136.0).floor();
    let balk = (rij * 0.42).round();
    let naam = vel.letter(naamletter, 34.0, tekst);
    let cijfers = vel.letter(letter, 40.0, tekst);
    // in de cijferletter is elke komma zo breed als een cijfer: alleen voor hele getallen
    let getalletter = |t: &str| if t.chars().all(|c| c.is_ascii_digit()) { cijfers } else { naam.op(40.0) };
    for (i, r) in rijen.iter().enumerate() {
        let links = (i / per_kolom) as f32 * (breed + DUIDING_KOLOMRUIMTE);
        let y = boven + (i % per_kolom) as f32 * rij;
        let l = vel.passend(&r.naam, naam, DUIDING_NAAM - 16.0);
        vel.schrijf_in(vak(links, y, DUIDING_NAAM - 16.0, rij), &r.naam, l, Uitlijning::Links);
        let (x, top) = (links + DUIDING_NAAM, y + (rij - balk) / 2.0);
        let duizendsten = |d: u16| baan * f32::from(d) / 1000.0;
        vel.vlak(vak(x, top, baan, balk), met_dekking(zacht, 0.14));
        if r.basis > 0 {
            vel.vlak(vak(x, top, duizendsten(r.basis) - 3.0, balk), met_dekking(zacht, 0.62));
        }
        if r.tot > r.basis {
            let eigen = r.kleur.as_deref().and_then(|k| k.parse::<Kleur>().ok()).map(|k| inkt(k, 1.0));
            let kl = eigen.unwrap_or(if r.nadruk { tekst } else { met_dekking(k, 0.7) });
            vel.vlak(vak(x + duizendsten(r.basis), top, duizendsten(r.tot - r.basis), balk), kl);
        }
        // de markering is er voor een Partij die het haalt; een Provincie met een uitslag is gewoon wit
        let kl = if r.nadruk && r.kleur.is_some() { accent } else { tekst };
        let (getal_x, ruimte) = (links + breed - DUIDING_GETAL + 24.0, DUIDING_GETAL - 24.0);
        let getal = vel.passend(&r.getal, getalletter(&r.getal).in_inkt(kl), ruimte);
        let noot = vel.passend(&r.noot, naam.op(24.0).in_inkt(zacht), ruimte);
        let noot_h = if r.noot.is_empty() { 0.0 } else { noot.regel() };
        let getal_y = y + (rij - getal.regel() - noot_h) / 2.0;
        vel.schrijf(getal_x, getal_y, &r.getal, getal);
        vel.schrijf(getal_x, getal_y + getal.regel(), &r.noot, noot);
    }
    if let Some((plek, tekst)) = streep {
        let x = DUIDING_NAAM + baan * f32::from(*plek) / 1000.0;
        vel.vlak(vak(x - 2.0, boven - 6.0, 4.0, rij * per_kolom as f32 + 6.0), accent);
        let l = getalletter(tekst).op(32.0).in_inkt(accent);
        vel.schrijf_in(vak(x, 0.0, 0.0, l.regel()), tekst, l, Uitlijning::Midden);
    }
}

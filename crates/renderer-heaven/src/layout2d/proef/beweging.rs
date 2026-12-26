//! Komen, gaan en Bijwerken: elke animatie op 0, halverwege en aan het eind, en de Opbouw in de Zaal.

use std::collections::BTreeMap;

use gedeeld::sjabloon::*;
use gedeeld::{Graphic, Opdracht, Stand};
use glam::{Affine2, Mat2};
use heaven_asset::{Rect, Stroke};

use super::super::animatie::Tijden;
use super::super::glasplaten::Glas;
use super::super::{Laag, Moment, Wens, Wereldbeeld, Zaalopbouw, teken, teken_blokken};
use super::blokken::elke_inhoud;
use super::gegevens::{BEGIN, Beeldbuis, GLASPLATEN, Proefstand, stijl_in, titelkaart, zetelverdeling};
use super::{los, teksten, vind};
use crate::kleurgolf::Opbouw;

const EIGEN: &str = "eigen-proef";

fn sjabloon(blokken: Vec<Blok>, achtergrond: Achtergrond) -> Sjabloon {
    Sjabloon { id: EIGEN.into(), blokken, achtergrond, ..vast_sjabloon("titelkaart").unwrap() }
}

fn tekstblok(erin: Erin, eruit: Eruit) -> Blok {
    Blok {
        plek: plek(400, 450, 1200, 120),
        soort: tekst(Tekstbron::Veld("kop".into()), Stijlletter::Tekst, 64),
        kleur: Kleurkeuze::Stijl(Stijlkleur::Tekst),
        animatie: animatie(erin, eruit, 0),
    }
}

/// Een Wens met een eigen Sjabloon, met deze kop en dit getal als invulveld.
fn wens(sjabloon: &Sjabloon, toon: u64, versie: u64, kop: &str, getal: i64) -> Wens {
    let velden: BTreeMap<_, _> = [("kop".into(), kop.into()), ("getal".into(), getal.to_string())].into();
    Wens {
        toon,
        versie,
        invulling: Invulling { sjabloon: EIGEN.into(), velden, ..Default::default() },
        cijfers: None,
        stijl: Stijl::default(),
        sjabloon: sjabloon.met_achtergrond(),
    }
}

impl Beeldbuis {
    fn toon(&mut self, wens: Option<Wens>, t: f64) {
        let stand = Stand::default();
        self.laag.toon(wens, &stand.cijfers, &stand.zaalprofiel, BEGIN + t);
    }

    fn teksten(&mut self, t: f64) -> Vec<(String, super::Los)> {
        teksten(&self.op(t), &mut self.kast.fonts().clone())
    }

    fn wereld(&mut self, t: f64) -> Wereldbeeld {
        let m = Moment { nu: BEGIN + t, breedte: 1920, beelden: &self.beelden, glasplaten: Some(GLASPLATEN), opbouw: None };
        teken(&self.laag, &mut self.kast, &m).wereld
    }
}

/// De Blokken van elk soort, met deze animatie, elk als een eigen Vlak, Tekst en Getal in een Sjabloon.
fn drie_soorten(erin: Erin, eruit: Eruit) -> Sjabloon {
    let tekst = tekstblok(erin, eruit);
    let vlak =
        Blok { plek: plek(380, 440, 1300, 140), soort: vlak(90), kleur: Kleurkeuze::Stijl(Stijlkleur::Vlak), ..tekst.clone() };
    let getal = Blok {
        plek: plek(400, 700, 400, 120),
        soort: Bloksoort::Getal {
            bron: Getalbron::Veld("getal".into()),
            letter: Letterkeuze::Stijl(Stijlletter::Cijfers),
            grootte: 100,
            uitlijning: Uitlijning::Rechts,
        },
        ..tekst.clone()
    };
    sjabloon(vec![vlak, tekst, getal], Achtergrond::Zaal)
}

#[test]
fn elke_animatie_begint_en_eindigt_goed_en_het_eindbeeld_is_dat_zonder_animatie() {
    let tijden = Tijden::new(&Beweging::default(), 100, 100);
    for erin in Erin::ALLE.into_iter().chain([Erin::Geen]) {
        for eruit in Eruit::ALLE {
            let sj = drie_soorten(erin, eruit);
            let mut b = Beeldbuis::ether();
            let w = wens(&sj, 1, 1, "Eén reünie", 41);
            b.toon(Some(w.clone()), 0.0);
            let klaar = f64::from(tijden.erin_klaar(&[animatie(erin, eruit, 0)]));

            // hetzelfde Sjabloon zonder animatie: los getekend
            let stand = Stand::default();
            let blokken = sj.met_achtergrond().vul_in_voor(&w.invulling, &stand.cijfers, &w.stijl, &stand.zaalprofiel);
            let los_getekend = teken_blokken(&blokken, &mut b.kast.clone(), &b.moment(0.0));
            assert_eq!(los_getekend.len(), 3);

            if erin != Erin::Geen {
                assert_eq!(b.op(0.0), [], "{erin:?}: op 0 is er niets te zien");
                let half = b.op(klaar * 0.4);
                assert!(!half.is_empty() && half != los_getekend, "{erin:?}: onderweg");
            }
            assert_eq!(b.op(klaar), los_getekend, "{erin:?}: het eindbeeld");
            assert_eq!(b.op(1000.0), los_getekend, "{erin:?}: en het blijft staan");

            b.toon(None, 10.0);
            assert_eq!(b.op(10.0), los_getekend, "{eruit:?}: gaat weg vanuit het eindbeeld");
            let weg = f64::from(tijden.eruit_klaar(3));
            let half = b.op(10.0 + weg * 0.5);
            assert!(!half.is_empty() && half != los_getekend, "{eruit:?}: onderweg");
            assert_eq!(b.op(10.0 + weg), [], "{eruit:?}: weg");
        }
    }
}

/// Hoe dekkend de eerste streek is en welk deel ervan na het knippen in beeld is. `None`: er is niets te zien.
fn zichtbaar(streken: &[Stroke]) -> Option<(f32, Rect)> {
    fn zoek(s: &Stroke, turn: Affine2, share: f32, knip: Rect) -> Option<(f32, Rect)> {
        let in_beeld = |r: Rect| Rect::new(turn.transform_point2(r.low), turn.transform_point2(r.high));
        match s {
            Stroke::Group { place, strokes } => {
                let turn = turn * place.turn;
                let knip = place.clip.map_or(knip, |c| {
                    Rect::new(turn.transform_point2(c.rect.low), turn.transform_point2(c.rect.high)).within(&knip)
                });
                zoek(&strokes[0], turn, share * place.share, knip)
            }
            Stroke::Card { rect, .. } => Some((share, in_beeld(*rect).within(&knip))),
            Stroke::Write { at, em, .. } => {
                Some((share, in_beeld(Rect::new(*at - glam::vec2(0.0, *em), *at + *em)).within(&knip)))
            }
            s => panic!("{s:?}"),
        }
    }
    let alles = Rect::new(glam::Vec2::splat(-1e6), glam::Vec2::splat(1e6));
    let gevonden = zoek(streken.first()?, Affine2::IDENTITY, 1.0, alles)?;
    (gevonden.0 > 0.0 && gevonden.1.size().min_element() > 0.0).then_some(gevonden)
}

/// Loopt met 50 beelden per seconde door een beweging die in `beeld` op 0 niets toont en op `duur` alles. Verandert per
/// beeld nooit te veel: de dekking, de maat (alleen van een Vlak) en de plek. Verdwijnen en verschijnen gaan via de
/// dekking, behalve als de animatie juist de maat vanaf nul laat groeien.
fn loopt_vloeiend(naam: &str, duur: f64, vlak: bool, via_maat: bool, mut beeld: impl FnMut(f64) -> Vec<Stroke>) {
    const STAP: f32 = 0.35;
    let vol = zichtbaar(&beeld(duur)).unwrap_or_else(|| panic!("{naam}: geen eindbeeld")).1.size();
    // vier keer een andere plek tussen de beelden
    for begin in [0.0, 0.005, 0.010, 0.015] {
        let mut vorige: Option<(f32, Rect)> = None;
        let mut i = 0;
        while begin + f64::from(i) * 0.02 <= duur + 0.04 {
            let t = begin + f64::from(i) * 0.02;
            let nu = zichtbaar(&beeld(t));
            match (vorige, nu) {
                (Some((a, van)), Some((b, naar))) => {
                    assert!(b >= a - 1e-4 && b - a <= STAP, "{naam} op {t:.3}: dekking {a} naar {b}");
                    let groei = (naar.size() - van.size()) / vol;
                    let past = groei.min_element() >= -0.01 && groei.max_element() <= STAP;
                    assert!(!vlak || past, "{naam} op {t:.3}: maat {:?} naar {:?}", van.size(), naar.size());
                    let schuif = (naar.low - van.low).abs().max_element();
                    assert!(schuif <= 50.0, "{naam} op {t:.3}: schuift {schuif} pixels in een beeld");
                }
                (None, Some((dekking, r))) => {
                    let maat = (r.size() / vol).min_element();
                    // een kort woord valt soms in één beeld binnen het vak dat opengaat; het vak zelf toetst het Vlak
                    let zacht = if via_maat { !vlak || maat <= STAP } else { dekking <= STAP };
                    assert!(zacht, "{naam} op {t:.3}: ineens in beeld met dekking {dekking} en maat {maat}");
                }
                (Some(_), None) => panic!("{naam} op {t:.3}: onderweg ineens weg"),
                (None, None) => {}
            }
            vorige = nu;
            i += 1;
        }
        assert!(vorige.is_some_and(|(dekking, _)| dekking == 1.0), "{naam}: eindigt niet in het eindbeeld");
    }
}

#[test]
fn elke_animatie_verloopt_beeld_voor_beeld_zonder_sprong() {
    let tijden = Tijden::new(&Beweging::default(), 100, 100);
    let los_blok = |erin, eruit, soort: usize| sjabloon(vec![drie_soorten(erin, eruit).blokken.remove(soort)], Achtergrond::Zaal);
    // het getal is één cijfer: een cijfer erbij verplaatst terecht het begin van een rechts uitgelijnd getal
    for (soort, naam) in ["Vlak", "Tekst", "Getal"].into_iter().enumerate() {
        for erin in Erin::ALLE {
            let mut b = Beeldbuis::ether();
            b.toon(Some(wens(&los_blok(erin, Eruit::Vervagen, soort), 1, 1, "Kop", 8)), 0.0);
            let klaar = f64::from(tijden.erin_klaar(&[animatie(erin, Eruit::Vervagen, 0)]));
            loopt_vloeiend(&format!("{naam} {erin:?}"), klaar, soort == 0, erin == Erin::Opbouwen, |t| b.op(t));
        }
        for eruit in Eruit::ALLE {
            let mut b = Beeldbuis::ether();
            b.toon(Some(wens(&los_blok(Erin::Geen, eruit, soort), 1, 1, "Kop", 8)), 0.0);
            b.toon(None, 10.0);
            // achterstevoren is weggaan een beweging naar het eindbeeld
            let weg = f64::from(tijden.eruit_klaar(1));
            let beeld = |t: f64| b.op(10.0 + (weg - t).max(0.0));
            loopt_vloeiend(&format!("{naam} {eruit:?}"), weg, soort == 0, eruit == Eruit::Inklappen, beeld);
        }
    }
}

#[test]
fn openen_en_sluiten_tonen_de_lijn_zolang_het_vlak_dicht_is() {
    let sj = sjabloon(vec![drie_soorten(Erin::OpenenVanuitLijn, Eruit::SluitenNaarLijn).blokken.remove(0)], Achtergrond::Zaal);
    let (mut komt, mut gaat) = (Beeldbuis::ether(), Beeldbuis::ether());
    komt.toon(Some(wens(&sj, 1, 1, "", 0)), 0.0);
    gaat.toon(Some(wens(&sj, 1, 1, "", 0)), 0.0);
    gaat.toon(None, 10.0);
    let lijn = Beweging::default().lijn;
    // de lijn verschijnt voor het vlak opengaat, en verdwijnt nadat het dicht is
    let weg = f64::from(Tijden::new(&Beweging::default(), 100, 100).eruit_klaar(1));
    let dicht = weg * f64::from(lijn.vlak_dicht_pct) / 100.0;
    let opent = f64::from(lijn.verschijnt_ms) / 1000.0;
    for i in 1..20 {
        let f = f64::from(i) / 20.0;
        for (streken, verwacht) in [(komt.op(opent * f), f), (gaat.op(10.0 + dicht + (weg - dicht) * f), 1.0 - f)] {
            let (dekking, r) = zichtbaar(&streken).expect("de lijn");
            assert_eq!(r.size(), glam::vec2(1300.0, f32::from(lijn.dikte_px)));
            assert!((r.middle().y - 510.0).abs() <= 1.0, "midden in het vlak: {r:?}");
            assert!((f64::from(dekking) - verwacht).abs() < 0.01, "dekking {dekking} in plaats van {verwacht}");
        }
    }
}

#[test]
fn elke_beweging_verloopt_zonder_sprong_in_dekking() {
    // de som van alle dekkingen verandert per beeld van 5 ms maar weinig
    for erin in [Erin::Vervagen, Erin::VanLinks, Erin::Groeien, Erin::Optellen] {
        let mut b = Beeldbuis::ether();
        b.toon(Some(wens(&drie_soorten(erin, Eruit::Vervagen), 1, 1, "Kop", 41)), 0.0);
        b.toon(None, 2.0);
        let mut vorige: f32 = 3.0;
        for i in 0..200 {
            let t = 2.0 + f64::from(i) * 0.005;
            let som: f32 = los(&b.op(t), &mut b.kast.fonts().clone()).iter().map(|l| l.inkt[3]).sum();
            assert!(som <= vorige + 1e-3 && vorige - som < 0.2 || i == 0, "{erin:?} op {t}: {vorige} naar {som}");
            vorige = som;
        }
        assert_eq!(vorige, 0.0);
    }
}

#[test]
fn tekst_met_e_trema_en_e_accent_glijdt_op_hele_pixels_en_alleen_door_zijn_groep() {
    let sj = sjabloon(vec![tekstblok(Erin::VanLinks, Eruit::Vervagen)], Achtergrond::Zaal);
    let mut b = Beeldbuis::ether();
    b.toon(Some(wens(&sj, 1, 1, "Één reünie: ë é è ï ó", 0)), 0.0);
    let eind = b.op(5.0);
    let [Stroke::Write { .. }] = &eind[..] else { panic!("{eind:?}") };
    let mut onderweg = 0;
    for i in 1..25 {
        let streken = b.op(f64::from(i) * 0.02);
        if let [Stroke::Group { place, strokes }] = &streken[..] {
            assert_eq!(strokes, &eind, "de letters zelf staan stil");
            assert_eq!(place.turn.matrix2, Mat2::IDENTITY);
            assert_eq!(place.turn.translation, place.turn.translation.round(), "beeld {i}");
            onderweg += usize::from(place.turn.translation.x != 0.0);
        }
    }
    assert!(onderweg >= 5, "te weinig beelden onderweg: {onderweg}");
}

#[test]
fn opbouwen_toont_ook_de_labels_onder_de_balk_van_links_naar_rechts() {
    let mut p = Proefstand::tweede_kamer();
    let mut b = Beeldbuis::ether();
    b.volg(&p.toon(super::gegevens::zetelbalk("tk2025", false)), 0.0);
    // de Zetelbalk begint na 0,2 seconde en doet er een halve over
    let streken = b.op(0.35);
    let knip = streken.iter().find_map(|s| match s {
        Stroke::Group { place, .. } => place.clip.filter(|c| c.rect.high.x > 96.0 && c.rect.high.x < 1824.0),
        _ => None,
    });
    let knip = knip.expect("een Blok dat van links naar rechts verschijnt").rect;
    assert!(knip.low.y < 700.0 && knip.high.y > 1000.0, "de labels onder de balk worden niet afgeknipt: {knip:?}");
}

#[test]
fn bijwerken_telt_een_getal_schuift_een_balk_en_wisselt_een_tekst() {
    let mut p = Proefstand::tweede_kamer();
    let duur = f64::from(Tijden::new(&Beweging::default(), 100, 100).bijwerken());
    // een Getal telt, een Tekst vervaagt en komt terug
    let sj = drie_soorten(Erin::Vervagen, Eruit::Vervagen);
    let mut b = Beeldbuis::ether();
    b.toon(Some(wens(&sj, 1, 1, "Oud", 10)), 0.0);
    b.toon(Some(wens(&sj, 1, 2, "Nieuw", 90)), 5.0);
    let namen = |b: &mut Beeldbuis, t: f64| b.teksten(t).into_iter().map(|(t, _)| t).collect::<Vec<_>>();
    assert_eq!(namen(&mut b, 5.0), ["Oud", "10"]);
    let half = namen(&mut b, 5.0 + duur * 0.25);
    let getal: i64 = half[1].parse().unwrap();
    assert!(half[0] == "Oud" && getal > 10 && getal < 90, "{half:?}");
    assert_eq!(namen(&mut b, 5.0 + duur), ["Nieuw", "90"]);
    assert_eq!(b.op(5.0 + duur).len(), 3, "zonder groepen: alles staat er weer");
    // het Vlak veranderde niet en beweegt dus niet
    assert!(matches!(b.op(5.0 + duur * 0.3)[0], Stroke::Card { .. }));

    // de Zetelbalk schuift van de ene naar de andere set, met evenveel totaal
    let mut b = Beeldbuis::ether();
    let balk = |p: &mut Proefstand, set: &str| p.toon(super::gegevens::zetelbalk(set, false));
    b.volg(&balk(&mut p, "vorige"), 0.0);
    let mut straks = balk(&mut p, "tk2025");
    straks.ether.as_mut().unwrap().getoond = b.laag_toon();
    b.volg(&straks, 5.0);
    let mut breedtes = |t: f64| -> Vec<f32> {
        let losse = los(&b.op(t), &mut b.kast.fonts().clone());
        losse
            .iter()
            .filter(|l| l.tekst.is_none() && l.vak.low.y == 838.0 && l.vak.size().y == 52.0)
            .map(|l| l.vak.size().x)
            .collect()
    };
    let (van, midden, naar) = (breedtes(5.0), breedtes(5.0 + duur * 0.3), breedtes(5.0 + duur));
    assert_eq!((van.len(), midden.len()), (naar.len(), naar.len()));
    assert_ne!(van, naar);
    for ((v, m), n) in van.iter().zip(&midden).zip(&naar) {
        assert!(*m >= v.min(*n) - 1.0 && *m <= v.max(*n) + 1.0, "{v} {m} {n}");
    }
}

impl Beeldbuis {
    /// Het volgnummer van de Toon die nu in beeld is.
    fn laag_toon(&self) -> u64 {
        self.laag.getoonde_toon().expect("een Graphic")
    }
}

#[test]
fn snel_achter_elkaar_bijwerken_flitst_niet() {
    let sj = sjabloon(vec![tekstblok(Erin::Geen, Eruit::Vervagen)], Achtergrond::Zaal);
    let mut b = Beeldbuis::ether();
    b.toon(Some(wens(&sj, 1, 1, "Een", 0)), 0.0);
    let wissel = f64::from(Tijden::new(&Beweging::default(), 100, 100).bijwerken()) * 0.6;
    b.toon(Some(wens(&sj, 1, 2, "Twee", 0)), 1.0);
    let zicht = |b: &mut Beeldbuis, t: f64| b.teksten(t).first().map_or(("".to_string(), 0.0), |(t, l)| (t.clone(), l.inkt[3]));
    // nog aan het vervagen: "Twee" is nooit te zien
    let tussen = 1.0 + wissel * 0.3;
    let voor = zicht(&mut b, tussen);
    b.toon(Some(wens(&sj, 1, 3, "Drie", 0)), tussen);
    assert_eq!(zicht(&mut b, tussen), voor);
    // al aan het terugkomen: vervaagt vanaf hoe zichtbaar het is
    let tussen = 1.0 + wissel * 0.8;
    let voor = zicht(&mut b, tussen);
    assert_eq!(voor.0, "Drie");
    b.toon(Some(wens(&sj, 1, 4, "Vier", 0)), tussen);
    let na = zicht(&mut b, tussen);
    assert!(na.0 == "Drie" && (na.1 - voor.1).abs() < 0.01, "{voor:?} {na:?}");
    assert_eq!(zicht(&mut b, 3.0), ("Vier".to_string(), 1.0));
}

#[test]
fn de_naambalk_schuift_mee_als_de_tekst_verandert() {
    let sj = sjabloon(
        vec![naambalk(plek(96, 744, 1728, 210), vec![1]), kop(plek(140, 768, 1640, 104), Tekstbron::Veld("kop".into()), 92)],
        Achtergrond::Zaal,
    );
    let mut b = Beeldbuis::ether();
    b.toon(Some(wens(&sj, 1, 1, "Kort", 0)), 0.0);
    b.toon(Some(wens(&sj, 1, 2, "Een veel langere kop", 0)), 5.0);
    let mut breed = |t: f64| match &b.op(t)[0] {
        Stroke::Card { rect, .. } => rect.size().x,
        s => panic!("{s:?}"),
    };
    let (van, naar) = (breed(5.0), breed(8.0));
    assert!(naar > van + 300.0);
    // de tekst wisselt halverwege de wissel; vanaf dan schuift de balk
    let helft = f64::from(Tijden::new(&Beweging::default(), 100, 100).bijwerken()) * 0.3;
    assert_eq!(breed(5.0 + helft - 0.01), van);
    let mut vorige = van;
    for i in 1..40 {
        let nu = breed(5.0 + helft + f64::from(i) * 0.02);
        assert!(nu >= vorige && nu <= naar && nu - vorige < 0.3 * (naar - van), "sprong van {vorige} naar {nu}");
        vorige = nu;
    }
    assert_eq!(vorige, naar);
}

#[test]
fn haalt_de_coalitie_een_meerderheid_dan_pulseert_de_teller_na_het_tellen() {
    let mut p = Proefstand::tweede_kamer();
    let coalitie = |partijen: &[&str]| Graphic::Coalitie {
        set: "tk2025".into(),
        zonder_tk_context: false,
        partijen: partijen.iter().map(|p| (*p).into()).collect(),
        cijfers: None,
    };
    let mut b = Beeldbuis::ether();
    b.volg(&p.toon(coalitie(&["d66", "vvd", "cda"])), 0.0);
    let toon = b.laag_toon();
    let mut stand = p.toon(coalitie(&["d66", "vvd", "cda", "gl-pvda", "ja21"]));
    stand.ether.as_mut().unwrap().getoond = toon;
    b.volg(&stand, 5.0);
    let duur = f64::from(Tijden::new(&Beweging::default(), 100, 100).bijwerken());
    let schaal = |b: &mut Beeldbuis, t: f64| {
        fn grootste(s: &[Stroke]) -> f32 {
            s.iter()
                .map(|s| {
                    if let Stroke::Group { place, strokes } = s {
                        place.turn.matrix2.x_axis.x.max(grootste(strokes))
                    } else {
                        1.0
                    }
                })
                .fold(1.0, f32::max)
        }
        grootste(&b.op(t))
    };
    assert_eq!(schaal(&mut b, 5.0 + duur * 0.9), 1.0, "eerst telt hij");
    assert!(schaal(&mut b, 5.0 + duur * 1.33) > 1.15, "dan de puls");
    assert_eq!(schaal(&mut b, 5.0 + duur * 1.7), 1.0);
}

#[test]
fn een_renderer_die_halverwege_start_toont_meteen_het_eindbeeld_en_houdt_het_bij_herverbinden() {
    let mut p = Proefstand::tweede_kamer();
    let stand = p.toon(titelkaart("Al in beeld"));
    // geen Stand vooraf: dit is de eerste die de Renderer ziet
    let mut b = Beeldbuis { laag: Laag::ether(), ..Beeldbuis::ether() };
    b.volg(&stand, 0.0);
    let eerst = b.op(0.0);
    assert!(!eerst.is_empty());
    assert_eq!(eerst, b.op(100.0));
    let laag = b.laag.clone();
    b.volg(&stand, 200.0);
    assert_eq!(b.laag, laag, "dezelfde Stand nog eens verandert niets");
    // een nieuwe Toon animeert wel: eerst gaat de oude weg, dan komt de nieuwe
    b.volg(&p.toon(titelkaart("Nieuw")), 300.0);
    let namen = |b: &mut Beeldbuis, t: f64| b.teksten(t).into_iter().map(|(t, _)| t).collect::<Vec<_>>();
    assert!(namen(&mut b, 300.1).contains(&"Al in beeld".to_string()) && !namen(&mut b, 300.1).contains(&"Nieuw".to_string()));
    assert!(namen(&mut b, 303.0).contains(&"Nieuw".to_string()) && !namen(&mut b, 303.0).contains(&"Al in beeld".to_string()));
}

#[test]
fn wat_nog_op_zijn_beurt_wacht_is_bij_een_nieuwe_toon_nooit_te_zien() {
    let sj = sjabloon(vec![tekstblok(Erin::Vervagen, Eruit::Vervagen)], Achtergrond::Zaal);
    let mut b = Beeldbuis::ether();
    b.toon(Some(wens(&sj, 1, 1, "Een", 0)), 0.0);
    b.toon(Some(wens(&sj, 2, 2, "Twee", 0)), 5.0);
    b.toon(Some(wens(&sj, 3, 3, "Drie", 0)), 5.1);
    let mut gezien = std::collections::BTreeSet::new();
    for i in 0..100 {
        gezien.extend(b.teksten(5.0 + f64::from(i) * 0.02).into_iter().map(|(t, _)| t));
    }
    assert_eq!(gezien.into_iter().collect::<Vec<_>>(), ["Drie", "Een"]);
}

/// Een Graphic met alles wat een eigen klok heeft: Zaal donker, Glasplaten, een naambalk om een kop, en een Getal.
fn alles_met_een_klok() -> Sjabloon {
    let platen = Blok {
        plek: plek(0, 0, 1900, 700),
        soort: Bloksoort::Glasplaten { dekking: 40, vervaag_rechts: 0 },
        kleur: Kleurkeuze::Stijl(Stijlkleur::Accent),
        animatie: animatie(Erin::Vervagen, Eruit::Vervagen, 100),
    };
    let getal = drie_soorten(Erin::Optellen, Eruit::Vervagen).blokken.remove(2);
    // de achtergrond is het eerste Blok; `naambalk` telt zonder
    let balk = naambalk(plek(96, 744, 1728, 210), vec![2]);
    let kop = kop(plek(140, 768, 1640, 104), Tekstbron::Veld("kop".into()), 92);
    sjabloon(vec![platen, balk, kop, getal], Achtergrond::ZaalDonker)
}

/// Alles wat de laag op dit moment tekent en van de wereld vraagt.
fn beeld(b: &mut Beeldbuis, t: f64) -> (Vec<Stroke>, Wereldbeeld) {
    (b.op(t), b.wereld(t))
}

/// Een Renderer die op dit moment start met deze Graphic: meteen het eindbeeld.
fn vers(w: &Option<Wens>, t: f64) -> Beeldbuis {
    let mut b = Beeldbuis { laag: Laag::ether(), ..Beeldbuis::ether() };
    b.toon(w.clone(), t);
    b
}

/// Wat er achter elkaar gebeurt: Toon, Bijwerken, nog eens Bijwerken midden in de wissel, een nieuwe Toon, Bijwerken en
/// Uit beeld.
fn verloop() -> Vec<(f64, Option<Wens>)> {
    let sj = alles_met_een_klok();
    let w = |toon, versie, kop, getal| Some(wens(&sj, toon, versie, kop, getal));
    vec![
        (100.0, w(1, 1, "Een", 1)),
        (110.0, w(1, 2, "Een veel langere kop", 20)),
        (110.1, w(1, 3, "Kort", 30)),
        (120.0, w(2, 4, "Nieuw", 40)),
        (130.0, w(2, 5, "Nieuw en langer", 50)),
        (140.0, None),
    ]
}

/// Springt de uitzendtijd terug tot voor een Toon of Bijwerken, dan is wat toen begon klaar: hetzelfde beeld als van een
/// Renderer die nu start.
#[test]
fn springt_de_tijd_terug_dan_staat_alles_in_zijn_eindbeeld() {
    let verloop = verloop();
    for n in 1..=verloop.len() {
        let mut b = Beeldbuis::ether();
        for (t, w) in &verloop[..n] {
            b.toon(w.clone(), *t);
        }
        let laatste = &verloop[n - 1].1;
        for terug in [50.0, 99.9] {
            assert_eq!(beeld(&mut b, terug), beeld(&mut vers(laatste, terug), terug), "na stap {n} terug naar {terug}");
        }
        // en ook tot tussen twee stappen, als de vorige al klaar is
        if n >= 4 {
            let terug = verloop[n - 1].0 - 4.0;
            assert_eq!(beeld(&mut b, terug), beeld(&mut vers(laatste, terug), terug), "na stap {n} terug naar {terug}");
        }
    }
}

#[test]
fn na_spring_terug_speelt_niets_nog_eens_af_als_de_tijd_er_weer_langskomt() {
    let verloop = verloop();
    for n in 1..=verloop.len() {
        let mut b = Beeldbuis::ether();
        for (t, w) in &verloop[..n] {
            b.toon(w.clone(), *t);
        }
        b.laag.spring_terug(BEGIN + 50.0);
        let mut start = vers(&verloop[n - 1].1, 50.0);
        for (t, _) in &verloop {
            for t in [*t, t + 0.1, t + 0.3, t + 0.6] {
                assert_eq!(beeld(&mut b, t), beeld(&mut start, t), "na stap {n} op {t}");
            }
        }
    }
}

#[test]
fn na_een_sprong_terug_gaat_alles_vanaf_dat_moment_gewoon_verder() {
    let sj = alles_met_een_klok();
    let verloop = verloop();
    let nieuw =
        [Some(wens(&sj, 1, 9, "Later", 90)), Some(wens(&sj, 2, 9, "Later", 90)), Some(wens(&sj, 9, 9, "Later", 90)), None];
    for n in 1..verloop.len() {
        for volgende in &nieuw {
            let mut b = Beeldbuis::ether();
            for (t, w) in &verloop[..n] {
                b.toon(w.clone(), *t);
            }
            let mut start = vers(&verloop[n - 1].1, 50.0);
            for b in [&mut b, &mut start] {
                b.toon(volgende.clone(), 51.0);
            }
            for t in [51.0, 51.1, 51.25, 51.4, 51.8, 53.0, 60.0] {
                assert_eq!(beeld(&mut b, t), beeld(&mut start, t), "na stap {n} op {t}");
            }
        }
    }
}

#[test]
fn de_graphic_in_de_ether_houdt_haar_vorm_tot_de_volgende_toon() {
    let mut p = Proefstand::tweede_kamer();
    let (wit, geel) = ([1.0; 4], [1.0, 212.0 / 255.0, 0.0, 1.0]);
    let mut b = Beeldbuis::ether();
    b.volg(&p.toon(titelkaart("Vorm")), 0.0);
    let kleur = |b: &mut Beeldbuis, t: f64| vind(&b.teksten(t), "Vorm").inkt;
    p.doe(Opdracht::ZetStijl { stijl: stijl_in("#ffd400") });
    b.volg(&p.stand.clone(), 5.0);
    assert_eq!(kleur(&mut b, 9.0), wit, "de Ether houdt de Stijl van het moment van Toon");
    // ook een Renderer die nu pas start
    let mut later = Beeldbuis { laag: Laag::ether(), ..Beeldbuis::ether() };
    later.volg(&p.stand.clone(), 0.0);
    assert_eq!(kleur(&mut later, 1.0), wit);
    b.volg(&p.toon(titelkaart("Vorm")), 10.0);
    assert_eq!(kleur(&mut b, 15.0), geel);

    // het Voorbeeld toont altijd de nieuwste vorm, meteen
    let mut voorbeeld = Beeldbuis { laag: Laag::voorbeeld(), ..Beeldbuis::ether() };
    p.doe(Opdracht::ZetKlaar { graphic: titelkaart("Vorm"), standpunt: None });
    voorbeeld.volg(&p.stand.clone(), 0.0);
    assert_eq!(kleur(&mut voorbeeld, 0.0), geel);
    p.doe(Opdracht::ZetStijl { stijl: Stijl::default() });
    voorbeeld.volg(&p.stand.clone(), 1.0);
    assert_eq!(kleur(&mut voorbeeld, 1.0), wit);
}

#[test]
fn achter_zaal_donker_wordt_de_zaal_onscherp_grijs_en_donker() {
    let donker = sjabloon(vec![tekstblok(Erin::Vervagen, Eruit::Vervagen)], Achtergrond::ZaalDonker);
    let scherp = Wereldbeeld { onscherp_px: 0.0, verzadiging: 1.0, stops: -0.0 };
    let mut b = Beeldbuis::ether();
    assert_eq!(b.wereld(0.0), scherp);
    b.toon(Some(wens(&donker, 1, 1, "Een", 0)), 1.0);
    let half = b.wereld(1.2);
    assert!(half.onscherp_px > 0.0 && half.onscherp_px < 40.0, "{half:?}");
    let vol = b.wereld(1.5);
    assert_eq!((vol.onscherp_px, vol.stops), (40.0, -3.5));
    assert!((vol.verzadiging - 0.12).abs() < 1e-6, "bijna grijs: {}", vol.verzadiging);
    // bij een wissel tussen twee van zulke Graphics blijft de Zaal onscherp
    b.toon(Some(wens(&donker, 2, 2, "Twee", 0)), 5.0);
    assert_eq!((b.wereld(5.1), b.wereld(5.6)), (vol, vol));
    b.toon(None, 10.0);
    assert!(b.wereld(10.2).onscherp_px < 40.0);
    assert_eq!(b.wereld(10.5), scherp);
    // het Voorbeeld en een Renderer die later start: meteen
    for laag in [Laag::voorbeeld(), Laag::ether()] {
        let mut b = Beeldbuis { laag, ..Beeldbuis::ether() };
        b.toon(Some(wens(&donker, 1, 1, "Een", 0)), 0.0);
        assert_eq!(b.wereld(0.0), vol);
        // het donkere vlak van de achtergrond ligt onder de tekst
        assert!(matches!(&b.op(0.0)[0], Stroke::Card { rect, .. } if rect.size() == glam::vec2(1920.0, 1080.0)));
    }
}

#[test]
fn kolommen_groeien_door_als_de_blokken_al_staan_en_hun_getal_telt_mee() {
    let mut p = Proefstand::provinciale_staten();
    let set = "ps2027-0400-PV28".to_string();
    let mut b = Beeldbuis::ether();
    b.volg(&p.toon(Graphic::UitslagPerPartij { restzetel_voetnoot: false, set, grootste: None, cijfers: None }), 0.0);
    let hoogste = |b: &mut Beeldbuis, t: f64| {
        let losse = los(&b.op(t), &mut b.kast.fonts().clone());
        losse
            .iter()
            .filter(|l| l.tekst.is_none() && l.vak.size().x < 100.0 && l.vak.size().x > 20.0)
            .map(|l| l.vak.size().y)
            .fold(0.0, f32::max)
    };
    let (vroeg, midden, eind) = (hoogste(&mut b, 0.5), hoogste(&mut b, 0.8), hoogste(&mut b, 10.0));
    assert!(vroeg < midden && midden < eind, "{vroeg} {midden} {eind}");
    // wie later start, ziet ze meteen op hun hoogte
    let mut later = Beeldbuis { laag: Laag::ether(), ..Beeldbuis::ether() };
    later.volg(&p.stand.clone(), 0.0);
    assert_eq!(hoogste(&mut later, 0.0), eind);
}

#[test]
fn de_zetelstrook_loopt_mee_met_de_opbouw_van_20_seconden_in_de_eerste_kamer() {
    let mut p = Proefstand::provinciale_staten();
    let stand = p.toon(zetelverdeling("ek2023"));
    let profiel = &stand.zaalprofiel;
    let naar: Vec<_> = stand.stoelkleuren.iter().copied().map(Some).collect();
    let mut rang = vec![0; naar.len()];
    for (r, &i) in profiel.stoelvolgorde.iter().enumerate() {
        rang[i] = r;
    }
    let vol = |streken: &[Stroke], b: &Beeldbuis| {
        // een vol vakje is dekkend en 16 hoog; de strook staat 96 pixels onder de bovenkant van zijn Blok
        let losse = los(streken, &mut b.kast.fonts().clone());
        losse.iter().filter(|l| l.tekst.is_none() && l.vak.size().y == 16.0 && l.inkt[3] == 1.0).count()
    };
    for wijze in [Opbouwwijze::Samen, Opbouwwijze::Vullen, Opbouwwijze::Vloeiend] {
        let opbouw = Opbouw::langs_boog(&naar, &rang, &profiel.stoelvolgorde, 1.5, wijze);
        assert!((opbouw.duur() - 20.0).abs() < 0.01);
        let mut b = Beeldbuis::ether();
        b.volg(&stand, 0.0);
        let leeg = b.op(0.6);
        assert_eq!(vol(&leeg, &b), 0, "tot de Opbouw begint is de strook leeg");
        let zaal = Zaalopbouw { opbouw: &opbouw, begin: BEGIN, eind: BEGIN + f64::from(opbouw.duur()) };
        let half = b.met_opbouw(8.0, Some(zaal));
        assert!((1..74).contains(&vol(&half, &b)), "{wijze:?}: {}", vol(&half, &b));
        let klaar = b.met_opbouw(21.0, Some(zaal));
        assert_eq!(vol(&klaar, &b), 75, "{wijze:?}");
        assert_eq!(klaar, b.op(21.0), "daarna is er geen verschil met een strook zonder Opbouw");
        // overslaan: meteen vol
        let gestopt = b.met_opbouw(8.0, Some(Zaalopbouw { eind: BEGIN + 7.0, ..zaal }));
        assert_eq!(vol(&gestopt, &b), 75);
        // het Voorbeeld wacht niet op de Zaal
        let mut voorbeeld = Beeldbuis { laag: Laag::voorbeeld(), ..Beeldbuis::ether() };
        p.doe(Opdracht::ZetKlaar { graphic: zetelverdeling("ek2023"), standpunt: None });
        voorbeeld.volg(&p.stand.clone(), 0.0);
        let streken = voorbeeld.met_opbouw(1.0, Some(zaal));
        assert_eq!(vol(&streken, &voorbeeld), 75);
    }
}

#[test]
fn de_partijlabels_wachten_op_het_eind_van_de_opbouw_en_het_grote_label_toont_de_partij_aan_de_beurt() {
    // de Opbouw kleurt eerst Partij 1 en dan Partij 2; de labels zijn die van `elke_inhoud`
    let blokken = elke_inhoud();
    let labels = |i: &Inhoud| matches!(i, Inhoud::Partijlabels { kaartjes: true, .. });
    let label = |i: &Inhoud| matches!(i, Inhoud::Opbouwlabel { .. });
    let Some(Inhoud::Opbouwlabel { labels: partijen, .. }) = blokken.iter().map(|b| &b.inhoud).find(|i| label(i)) else {
        panic!()
    };
    let naar: Vec<_> =
        partijen.iter().take(2).flat_map(|l| std::iter::repeat_n(Some(l.kleur), l.zetels.unwrap().into())).collect();
    let opbouw = Opbouw::nieuw(&naar, &(0..naar.len()).collect::<Vec<_>>(), 1.5, Opbouwwijze::Vullen);
    let eind = f64::from(opbouw.duur());

    let mut p = Proefstand::tweede_kamer();
    let stand = p.toon(titelkaart("Drager"));
    let mut b = Beeldbuis::ether();
    b.volg(&stand, 0.0);
    b.laag.vervang_blokken(blokken.iter().filter(|b| labels(&b.inhoud) || label(&b.inhoud)).cloned().collect());
    let zaal = Zaalopbouw { opbouw: &opbouw, begin: BEGIN, eind: BEGIN + eind };
    let mut namen = |t: f64| {
        let streken = b.met_opbouw(t, Some(zaal));
        teksten(&streken, &mut b.kast.fonts().clone())
    };
    let tijdens = namen(f64::from(opbouw.begin(0)) + 1.0);
    let eerste = partijen[0].kort.clone().unwrap();
    assert_eq!(tijdens.iter().map(|(t, _)| t.as_str()).collect::<Vec<_>>(), ["41", eerste.as_str(), "zetels"]);
    assert_eq!(namen(f64::from(opbouw.begin(0)) - 0.1).len(), 0, "in de inleiding niets");
    let na = namen(eind + 0.25);
    assert!(na.len() == 2 * partijen.len() && na.iter().all(|(_, l)| (l.inkt[3] - 0.5).abs() < 0.01), "de labels komen op");
    assert!(namen(eind + 0.5).iter().all(|(_, l)| l.inkt[3] == 1.0));
}

#[test]
fn glasplaten_komen_tuimelend_op_hun_plek_en_draaien_op_de_uitzendtijd() {
    let blok = Blok {
        plek: plek(100, 100, 1200, 700),
        soort: Bloksoort::Glasplaten { dekking: 40, vervaag_rechts: 20 },
        kleur: Kleurkeuze::Stijl(Stijlkleur::Accent),
        animatie: animatie(Erin::Vervagen, Eruit::Vervagen, 200),
    };
    let sj = sjabloon(vec![blok], Achtergrond::Zaal);
    let mut b = Beeldbuis::ether();
    let glas = |b: &Beeldbuis, t: f64| -> Option<Glas> {
        let m = b.moment(t);
        fn zoek(s: &[Stroke]) -> Option<Glas> {
            s.iter().find_map(|s| match s {
                Stroke::Own { data, pass, .. } if *pass == GLASPLATEN => Some(bytemuck::pod_read_unaligned(data)),
                Stroke::Group { strokes, .. } => zoek(strokes),
                _ => None,
            })
        }
        zoek(&teken(&b.laag, &mut b.kast.clone(), &m).streken)
    };
    b.toon(Some(wens(&sj, 1, 1, "", 0)), 0.0);
    assert_eq!(glas(&b, 0.1), None, "wacht nog 0,2 seconde");
    let onderweg = glas(&b, 1.0).unwrap();
    assert!((onderweg.stand[1] - 0.5).abs() < 0.01, "een halve van 1,6 seconde: {:?}", onderweg.stand);
    let klaar = glas(&b, 5.0).unwrap();
    assert_eq!((klaar.stand[1], klaar.stand[2], klaar.stand[3]), (1.0, 0.0, 0.2));
    assert!((klaar.stand[0] - 0.4).abs() < 1e-6 && klaar.maat[2..] == [1200.0, 700.0]);
    // elke plaat houdt zijn assen loodrecht en even lang
    for p in &klaar.platen {
        let (u, v) = (glam::Vec4::from(p.u_as).truncate(), glam::Vec4::from(p.v_as).truncate());
        assert!((u.length() - 1.0).abs() < 1e-3 && u.dot(v).abs() < 1e-3);
    }
    // de beweging hangt alleen aan de uitzendtijd: na een lus van 240 seconden staat alles weer hetzelfde
    let mut later = Beeldbuis { laag: Laag::ether(), ..Beeldbuis::ether() };
    later.toon(Some(wens(&sj, 1, 1, "", 0)), 3.0);
    assert_eq!(glas(&later, 5.0), Some(klaar), "de Reserve toont hetzelfde als de Ether");
    let rond = glas(&b, 245.0).unwrap();
    assert!(rond.platen.iter().zip(&klaar.platen).all(|(a, b)| (a.normaal[0] - b.normaal[0]).abs() < 1e-2));
    // weggaan gaat verder vanaf waar de platen zijn
    b.toon(None, 245.0);
    let weg = glas(&b, 245.1).unwrap();
    assert!((weg.stand[2] - 0.2).abs() < 0.01 && weg.stand[1] == 1.0);
}

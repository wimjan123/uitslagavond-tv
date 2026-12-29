//! De Kaart zelf (#67): kleuren, optillen, overvloeien, de opbouw en de tekst.

use gedeeld::Kleur;
use gedeeld::kaart::{DIKTE, LIFT, NEDERLAND, WERELDWISSEL_OVERVLOEI_MS, ZOOM_S, indeling, omvang_in_beeld, tussen};
use gedeeld::kaartbeeld::LEGENDA_MARGE;
use gedeeld::sjabloon::Kaartstijl;
use glam::Vec3;

use super::super::vormen::Soort as Deel;
use super::super::{eindkleur, lineair};
use super::*;

const STIJL: Kaartstijl = Kaartstijl::STANDAARD;

fn k(hex: &str) -> Kleur {
    hex.parse().unwrap()
}

fn vol(hex: &str) -> Vec3 {
    lineair(k(hex))
}

fn meng(a: &str, b: &str, t: f32) -> Vec3 {
    let (a, b) = (k(a), k(b));
    let m = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t).round() as u8;
    lineair(Kleur { r: m(a.r, b.r), g: m(a.g, b.g), b: m(a.b, b.b) })
}

/// Een gemeente in Groningen, Gelderland, Utrecht, Noord-Holland en Limburg.
const GRONINGEN: &str = "GM0014";
const ARNHEM: &str = "GM0202";
const UTRECHT: &str = "GM0344";
const AMSTERDAM: &str = "GM0363";
const MAASTRICHT: &str = "GM0935";

fn is(p: &Proef, code: &str, kleur: Vec3) {
    let hier = p.staat().kleur_van_gemeente(code);
    assert!((hier - kleur).abs().max_element() < 0.004, "{code}: {hier} tegen {kleur}");
}

#[test]
fn heel_nederland_toont_de_grootste_partij_op_volle_kleurkracht() {
    let p = Proef::ether(&ps_stand(Kaartbeeld::default()), NEDERLAND);
    assert_eq!(p.kaart.dekking(), 1.0);
    for (code, kleur) in [(GRONINGEN, BBB), (ARNHEM, BBB), (AMSTERDAM, VVD), (UTRECHT, GL)] {
        assert_eq!(p.staat().kleur_van_gemeente(code), vol(kleur), "{code}: precies de partijkleur");
    }
    is(&p, MAASTRICHT, eindkleur(None, false, &STIJL));
    let s = p.staat();
    assert!(Onderdeel::PROVINCIES.iter().all(|q| s.lift_van(*q) == 0.0));
    assert!((0..12).all(|i| s.dekking_van(i, Deel::Groeven) == 0.0), "geen gemeentegrenzen in het totaal");
    assert_eq!(s.dekking_van(12, Deel::Rand), 0.0, "geen buurlanden in het totaal");
}

#[test]
fn een_provinciezoom_tilt_de_provincie_op_en_dimt_de_rest() {
    let p = Proef::ether(&ps_stand(Kaartbeeld::default()), "kaart-PV26");
    is(&p, UTRECHT, vol(GL));
    is(&p, "GM0307", vol(VVD));
    is(&p, "GM1581", eindkleur(None, false, &STIJL));
    is(&p, ARNHEM, eindkleur(None, true, &STIJL));
    let s = p.staat();
    for (i, q) in Onderdeel::PROVINCIES.into_iter().enumerate() {
        let (lift, groef) = if q == Onderdeel::PV26 { (LIFT, 0.62) } else { (0.0, 0.0) };
        assert_eq!((s.lift_van(q), s.dekking_van(i, Deel::Groeven)), (lift, groef), "{q:?}");
    }
    assert_eq!(s.dekking_van(12, Deel::Boven), 0.45, "de buurlanden");
}

#[test]
fn alle_vier_kleurmodi_kleuren_heel_nederland_en_de_gemeenten() {
    let bekijk = |modus, partij, letter| Proef::ether(&ps_stand(in_modus(modus, partij)), letter);
    // de sterkte van GL: Utrecht 60% (de top van de schaal), Noord-Holland 48%, Gelderland 0%
    let p = bekijk(Kaartmodus::Partijsterkte, Some("gl"), NEDERLAND);
    is(&p, UTRECHT, vol(GL));
    is(&p, ARNHEM, meng("#d9dce3", GL, 0.12));
    let nh = p.staat().kleur_van_gemeente(AMSTERDAM);
    assert!(nh.y > vol(GL).y + 0.01 && nh.y < vol("#d9dce3").y * 0.6, "Noord-Holland ertussen: {nh}");
    is(&p, MAASTRICHT, eindkleur(None, false, &STIJL));
    let p = bekijk(Kaartmodus::Partijsterkte, Some("gl"), "kaart-PV26");
    is(&p, UTRECHT, vol(GL));
    is(&p, "GM0307", meng("#d9dce3", GL, 0.12));

    // winst en verlies van GL tegen 2023: Noord-Holland +5 (vol groen), Groningen -3, Utrecht 0,
    // Gelderland zonder uitslag van 2023 neutraal
    let p = bekijk(Kaartmodus::WinstEnVerlies, Some("gl"), NEDERLAND);
    is(&p, AMSTERDAM, lineair(STIJL.winst));
    is(&p, GRONINGEN, meng("#d9dce3", "#d8343a", 0.6));
    is(&p, UTRECHT, lineair(STIJL.binnen));
    is(&p, ARNHEM, eindkleur(None, false, &STIJL));
    // de stad +50 procentpunt (de top van de schaal), Amersfoort 0
    let p = bekijk(Kaartmodus::WinstEnVerlies, Some("gl"), "kaart-PV26");
    is(&p, UTRECHT, lineair(STIJL.winst));
    is(&p, "GM0307", lineair(STIJL.binnen));

    let p = bekijk(Kaartmodus::Binnen, None, NEDERLAND);
    for code in [GRONINGEN, ARNHEM, UTRECHT, AMSTERDAM] {
        is(&p, code, lineair(STIJL.binnen));
    }
    is(&p, MAASTRICHT, eindkleur(None, false, &STIJL));
}

/// Een Take naar dit Standpunt op Bewegen: automatisch Overvloeien van 0,8 s.
fn vloei_over(p: &mut Proef, stand: &mut Stand, letter: &str, punt: Camerapunt) {
    stand.camera.standpunt = letter.into();
    stand.camera.overvloei_sinds += 1;
    stand.camera.overvloei_nu_ms = Some(WERELDWISSEL_OVERVLOEI_MS);
    p.volg(stand);
    p.camera(punt);
}

#[test]
fn de_kaart_en_haar_tekst_vloeien_over_met_de_zaal() {
    let mut stand = ps_stand(Kaartbeeld::default());
    let mut p = Proef::nieuw(Rol::Ether, &stand, zaalpunt(0));
    assert_eq!(p.kaart.dekking(), 0.0);
    assert_eq!(p.tekst(), Bijschriften::default());

    vloei_over(&mut p, &mut stand, NEDERLAND, kaartpunt(NEDERLAND, 1));
    p.stappen(20);
    assert!((p.kaart.dekking() - 0.5).abs() < 0.01);
    assert_eq!(p.tekst().dekking, p.kaart.dekking(), "de tekst vloeit mee");
    assert_eq!(p.tekst().labels.len(), 12);
    p.stappen(40);
    assert_eq!(p.tekst().dekking, 1.0);
    assert!(p.label(Onderdeel::PV20).uitslag > 0.9);
    assert_eq!(p.label(Onderdeel::PV26).uitslag, 0.0, "de volgende partij wacht op de eerste");
    p.stappen(140);
    assert_eq!(p.label(Onderdeel::PV26).uitslag, 1.0);

    // en terug: de Kaart schuift van de Zaal af, met de tekst waar hij stond
    let stond = p.label(Onderdeel::PV26).midden;
    vloei_over(&mut p, &mut stand, "A", zaalpunt(2));
    p.stappen(20);
    assert!((p.tekst().dekking - 0.5).abs() < 0.01);
    assert_eq!(p.label(Onderdeel::PV26).midden, stond);
    p.stappen(20);
    assert_eq!(p.kaart.dekking(), 0.0);
    assert_eq!(p.tekst(), Bijschriften::default());

    // knippen: meteen voluit, en meteen weg
    p.camera(kaartpunt(NEDERLAND, 3));
    p.stappen(1);
    assert_eq!((p.kaart.dekking(), p.label(Onderdeel::PV26).uitslag), (1.0, 1.0));
    is(&p, UTRECHT, vol(GL));
    p.camera(zaalpunt(4));
    p.stappen(1);
    assert_eq!(p.kaart.dekking(), 0.0);
}

#[test]
fn buiten_provinciale_staten_en_in_een_ander_beeld_is_er_geen_overvloeier() {
    let mut p = Proef::nieuw(Rol::Ether, &Stand::default(), kaartpunt(NEDERLAND, 0));
    assert_eq!(p.kaart.dekking(), 0.0);
    // het Voorbeeld toont meteen het eindbeeld
    let mut stand = ps_stand(Kaartbeeld::default());
    p = Proef::nieuw(Rol::Voorbeeld, &stand, zaalpunt(0));
    vloei_over(&mut p, &mut stand, NEDERLAND, kaartpunt(NEDERLAND, 1));
    p.stappen(1);
    assert_eq!(p.kaart.dekking(), 1.0);
}

#[test]
fn labels_met_naam_en_waarde_en_de_legenda_als_kolomkoppen() {
    let mut p = Proef::ether(&ps_stand(Kaartbeeld::default()), NEDERLAND);
    let t = p.tekst();
    assert_eq!(t.labels.len(), 12, "alle twaalf Provincies");
    let van = |q| t.labels.iter().find(|l| l.provincie == q).unwrap();
    let groningen = van(Onderdeel::PV20);
    assert_eq!((groningen.partij.as_str(), groningen.waarde.as_str()), ("BBB", "15"));
    let limburg = van(Onderdeel::PV31);
    assert_eq!((limburg.partij.as_str(), limburg.waarde.as_str()), ("", ""), "zonder cijfers alleen de naam");
    let (legenda, plek) = t.legenda.clone().expect("legenda");
    assert_eq!(legenda.titel, "Grootste partij · Geteld · Uitslag", "met de bron van de cijfers");
    assert!(plek.onder() as f32 <= groningen.midden[1] - groningen.maat[1] / 2.0 && plek.x > 0);

    // los uit te zetten
    p = Proef::ether(&ps_stand(Kaartbeeld { labels: false, ..Default::default() }), NEDERLAND);
    assert!(p.tekst().labels.is_empty() && p.tekst().legenda.is_some());
    p = Proef::ether(&ps_stand(Kaartbeeld { legenda: false, ..Default::default() }), NEDERLAND);
    assert!(p.tekst().legenda.is_none());

    // ingezoomd: alleen het label van de opgetilde Provincie, en de legenda over haar gemeenten
    p = Proef::ether(&ps_stand(Kaartbeeld::default()), "kaart-PV26");
    let t = p.tekst();
    assert_eq!(t.labels.iter().map(|l| (l.provincie, l.waarde.as_str())).collect::<Vec<_>>(), [(Onderdeel::PV26, "20 zetels")]);
    assert_eq!(t.stoelen, 20);
    let legenda = t.legenda.unwrap().0;
    assert_eq!(legenda.titel, "Grootste partij per gemeente");
    assert_eq!(legenda.vakken.iter().map(|v| v.tekst.as_str()).collect::<Vec<_>>(), ["GL", "BBB", "VVD"]);
}

/// Geen twee labels raken elkaar, en geen label raakt de legenda of de rand van het beeld.
fn staan_los(t: &Bijschriften) {
    let legenda = t.legenda.iter().map(|(_, p)| {
        let maat = [p.breedte as f32, p.hoogte as f32];
        ("legenda".to_string(), [p.x as f32 + maat[0] / 2.0, p.y as f32 + maat[1] / 2.0], maat)
    });
    let alles: Vec<_> = t.labels.iter().map(|l| (format!("{:?}", l.provincie), l.midden, l.maat)).chain(legenda).collect();
    for (i, (a, ma, sa)) in alles.iter().enumerate() {
        assert!((0..2).all(|j| ma[j] - sa[j] / 2.0 >= 0.0 && ma[j] + sa[j] / 2.0 <= [1920.0, 1080.0][j]), "{a} buiten beeld");
        for (b, mb, sb) in &alles[i + 1..] {
            assert!(
                (0..2).any(|j| (ma[j] - mb[j]).abs() >= (sa[j] + sb[j]) / 2.0 - 0.01),
                "{a} {ma:?} {sa:?} raakt {b} {mb:?} {sb:?}"
            );
        }
    }
}

#[test]
fn de_labels_en_de_legenda_raken_elkaar_niet_ook_met_kleinste_letter_30() {
    for letter in [22, 30] {
        for modus in Kaartmodus::ALLE {
            let mut stand = ps_stand(in_modus(modus, modus.met_partij().then_some("gl")));
            stand.stijl.kleinste_letter = letter;
            stand.videowand.kaartbeeld = stand.ether_kaartbeeld.clone().unwrap();
            // op de Videowand staan de labels op het land, in de Ether ernaast
            for rol in [Rol::Ether, Rol::Videowand] {
                let mut p = Proef::nieuw(rol, &stand, kaartpunt(NEDERLAND, 0));
                let t = p.tekst();
                assert_eq!(t.labels.len(), 12, "{modus:?}");
                staan_los(&t);
                for q in Onderdeel::PROVINCIES {
                    staan_los(&Proef::nieuw(rol, &stand, kaartpunt(&land::provinciesleutel(q), 0)).tekst());
                }
            }
        }
    }
}

#[test]
fn de_balk_van_de_legenda_past_in_zijn_geschatte_plek() {
    for modus in Kaartmodus::ALLE {
        let mut p = Proef::ether(&ps_stand(in_modus(modus, modus.met_partij().then_some("gl"))), "kaart-PV26");
        let t = p.tekst();
        let (_, plek) = t.legenda.expect("legenda");
        for s in &t.streken {
            if let heaven_asset::Stroke::Write { at, text, .. } = s
                && at.y > plek.y as f32
                && at.y < plek.onder() as f32
            {
                assert!(at.x >= plek.x as f32 && at.x < (plek.x + plek.breedte as i32) as f32, "{modus:?}: {text} op {at}");
            }
        }
    }
}

#[test]
fn de_legenda_wijkt_uit_voor_een_graphic_bovenin() {
    let mut stand = ps_stand(Kaartbeeld { labels: false, ..Default::default() });
    // een Titelkaart met de kop bovenin, in plaats van onderin
    let mut sjabloon = gedeeld::sjabloon::vast_sjabloon("titelkaart").unwrap();
    sjabloon.blokken.retain(|b| b.plek.y > 700);
    for b in &mut sjabloon.blokken {
        b.plek.y -= 770;
    }
    let bovenste = sjabloon.blokken.iter().map(|b| b.plek.onder()).max().unwrap();
    stand.ether = Some(gedeeld::GraphicInBeeld {
        id: 1,
        versie: 1,
        graphic: Graphic::Titelkaart { kop: "Provinciale Staten".into(), regel: "Uitslagen".into() },
        standpunt: None,
        getoond: 2,
        sinds_ms: 0,
        getoond_door: "Proef".into(),
        stijl: stand.stijl.clone(),
        sjabloon: Some(sjabloon),
    });
    let mut p = Proef::ether(&stand, NEDERLAND);
    assert_eq!(p.tekst().legenda.expect("legenda").1.y, bovenste + LEGENDA_MARGE);
}

#[test]
fn een_correctie_en_een_extra_provincie_onderbreken_de_opbouw_niet() {
    let mut stand = ps_stand(Kaartbeeld::default());
    let mut leeg = stand.clone();
    leeg.cijfers.sets.clear();
    let mut p = Proef::ether(&leeg, NEDERLAND);
    p.stappen(10);
    p.volg(&stand);
    p.stappen(15);
    let voor = p.label(Onderdeel::PV20).uitslag;
    assert!((0.3..0.7).contains(&voor), "{voor}");
    let kleur = p.staat().kleur_van_gemeente(GRONINGEN);
    stand.cijfers.sets[0].zetels.insert("bbb".into(), 16);
    stand.cijfers.sets.push(Cijferset {
        id: "friesland".into(),
        onderdeel: Onderdeel::PV21,
        soort: Soort::Uitslag,
        zetels: [("bbb".to_string(), 9)].into(),
        ..Default::default()
    });
    p.volg(&stand);
    p.stappen(1);
    let na = p.label(Onderdeel::PV20);
    assert!(na.uitslag > voor && na.uitslag < voor + 0.1);
    assert_eq!(na.waarde, "16");
    let verder = p.staat().kleur_van_gemeente(GRONINGEN);
    assert!((verder - kleur).abs().max_element() < 0.05, "de kleur springt niet: {kleur} {verder}");
    assert_eq!(p.label(Onderdeel::PV26).uitslag, 0.0);
    assert_eq!(p.label(Onderdeel::PV21).uitslag, 0.0);
    p.stappen(40);
    assert!((0.05..0.35).contains(&p.label(Onderdeel::PV26).uitslag), "Utrecht start volgens plan");
    assert_eq!(p.label(Onderdeel::PV21).uitslag, 0.0);
    p.stappen(77);
    assert!((0.05..0.35).contains(&p.label(Onderdeel::PV21).uitslag), "de nieuwe provincie volgt");
    p.camera(kaartpunt(NEDERLAND, 2));
    p.stappen(1);
    assert_eq!(p.label(Onderdeel::PV21).uitslag, 1.0, "een knip toont alles meteen");
}

#[test]
fn een_afgebroken_rit_laat_geen_tekst_terugflitsen() {
    let mut p = Proef::ether(&ps_stand(Kaartbeeld::default()), NEDERLAND);
    p.stappen(10);
    let ga = |p: &mut Proef, letter| {
        p.camera(kaartpunt(letter, 0));
        p.stappen(1);
        p.tekst().dekking
    };
    ga(&mut p, "kaart-PV26");
    p.stappen(4);
    let begin = p.tekst().dekking;
    assert!((0.2..0.9).contains(&begin), "{begin}");
    assert!(ga(&mut p, NEDERLAND) <= begin);
    assert_eq!(p.tekst().labels.len(), 12);
    p.stappen(95);
    ga(&mut p, "kaart-PV26");
    p.stappen(24);
    assert_eq!(p.tekst().dekking, 0.0);
    assert_eq!(ga(&mut p, NEDERLAND), 0.0);
    p.stappen(95);
    assert_eq!(p.tekst().dekking, 1.0);
}

#[test]
fn de_partijnaam_blijft_vrij_van_de_zetels_en_de_tabel_vrij_van_het_land() {
    let mut stand = ps_stand(Kaartbeeld::default());
    stand.stijl.kleinste_letter = 30;
    stand.cijfers.partijen[0].kort = "GROENLINKS/PVDA".into();
    let mut nl = kaartpunt(NEDERLAND, 0);
    let mut p = Proef::nieuw(Rol::Ether, &stand, nl);
    let l = p.label(Onderdeel::PV20);
    assert!(l.partij.starts_with("GROEN") && l.partij.ends_with('…'), "{}", l.partij);
    let land = omvang_in_beeld(&nl.stand, indeling().bbox, DIKTE).unwrap();
    assert!(l.midden[0] + l.maat[0] / 2.0 < (land[0] + 1.0) * 960.0);
    // de camera schuift: het land komt over de tabel, dus terug naar de labels op het land
    nl.stand.positie[0] += 79.0;
    p.camera(nl);
    p.stappen(1);
    let l = p.label(Onderdeel::PV20);
    assert_eq!((l.partij.as_str(), l.waarde.as_str()), ("", "GROENLINKS/PVDA 15"));
}

/// Een complete rit op uitzendtempo, met de fictieve repetitiecijfers.
#[test]
fn van_nederland_naar_utrecht_en_terug() {
    let stand = repetitie();
    let mut leeg = stand.clone();
    leeg.cijfers.sets.clear();
    let (nl, ut) = (kaartpunt(NEDERLAND, 0), kaartpunt("kaart-PV26", 0));
    let mut p = Proef::nieuw(Rol::Ether, &leeg, nl);
    p.stappen(30);
    for i in 0..770 {
        if i == 25 {
            p.volg(&stand);
        }
        p.camera(rit(i, nl, ut));
        let voor = p.staat();
        p.stappen(1);
        // geen enkele kleur of hoogte springt
        for (q, code) in [(Onderdeel::PV20, GRONINGEN), (Onderdeel::PV26, UTRECHT)] {
            let (a, b) = (voor.kleur_van_gemeente(code), p.staat().kleur_van_gemeente(code));
            assert!((a - b).abs().max_element() < 0.08, "beeld {i}: {code} springt van {a} naar {b}");
            assert!((voor.lift_van(q) - p.staat().lift_van(q)).abs() < 0.3, "beeld {i}: {q:?}");
        }
        let t = p.tekst();
        match i {
            85 => {
                let uitslag = |q| t.labels.iter().find(|l| l.provincie == q).unwrap().uitslag;
                assert_eq!(uitslag(Onderdeel::PV20), 1.0, "eerste partij op kleur");
                assert_eq!(uitslag(Onderdeel::PV21), 0.0, "tweede partij wacht");
            }
            250 | 730 => {
                assert_eq!((t.labels.len(), t.dekking), (12, 1.0));
                let naast = |l: &Label| l.midden[0] + l.maat[0] / 2.0 < 700.0 && l.uitslag == 1.0;
                assert!(t.labels.iter().all(naast), "alle namen naast het land");
            }
            330 | 640 => assert_eq!(t.dekking, 0.0, "beeld {i}"),
            535 => {
                assert_eq!((t.stoelen, t.labels.len(), t.dekking), (49, 1, 1.0));
                assert!(t.labels[0].midden[1] > 700.0, "de gemeenten blijven vrij");
            }
            _ => {}
        }
    }
}

/// De uitslag van alle provincies uit de repetitie.
pub(super) fn repetitie() -> Stand {
    let map = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../cijfers/repetitie-ps-2027");
    let mut s = ps_stand(Kaartbeeld::default());
    s.cijfers = Cijfers::default();
    for naam in ["10-partijen.json", "04-00-volledig/20-stand.json"] {
        let tekst = std::fs::read_to_string(map.join(naam)).unwrap();
        s.cijfers.lees_invoer(naam, "2027-03-18T04:00:00+01:00", &Invoer::uit_json(&tekst));
    }
    s
}

/// Waar de camera in beeld `i` staat: eerst Nederland, vanaf 285 naar Utrecht en vanaf 600 terug.
pub(super) fn rit(i: usize, nl: Camerapunt, ut: Camerapunt) -> Camerapunt {
    let (van, naar, begin) = match i {
        0..285 => (nl, nl, 0),
        285..600 => (nl, ut, 285),
        _ => (ut, nl, 600),
    };
    let s = gedeeld::camera::zachte_voortgang((i - begin) as f32 * 0.02 / ZOOM_S, 1.0, 1.0);
    Camerapunt { stand: tussen(&van.stand, &naar.stand, s), ..naar }
}

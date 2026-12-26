//! De vaste Sjablonen met cijfers: geen tekst over elkaar, dezelfde invoer geeft dezelfde streken, en wat elk Sjabloon
//! met zijn cijfers hoort te tonen.

use std::collections::BTreeMap;

use gedeeld::duiding::Duidingsoort;
use gedeeld::sjabloon::*;
use gedeeld::{Graphic, Opdracht, Stand};
use heaven_asset::{Ink, Stroke};

use super::super::{Laag, Letterkast, Moment, nodige_bestanden, teken};
use super::gegevens::{
    Beeldbuis, Proefstand, UITZENDTIJD, beelden, elke_graphic, klok_op, stijl_in, stil, titelkaart, zetelbalk, zetelverdeling,
};
use super::{Los, los, teksten, vind};

/// Het eindbeeld van deze Stand.
fn eindbeeld(stand: &Stand) -> (Vec<Stroke>, Letterkast) {
    let mut b = Beeldbuis::ether();
    b.volg(stand, 0.0);
    (b.op(30.0), b.kast)
}

fn losse(stand: &Stand) -> Vec<Los> {
    let (streken, kast) = eindbeeld(stand);
    los(&streken, &mut kast.fonts().clone())
}

fn losse_teksten(stand: &Stand) -> Vec<(String, Los)> {
    losse(stand).into_iter().filter_map(|l| Some((l.tekst.clone()?, l))).collect()
}

/// De vlakken die precies zo hoog zijn en op deze hoogte beginnen.
fn vlakken(losse: &[Los], y: f32, hoog: f32) -> Vec<&Los> {
    losse.iter().filter(|l| l.tekst.is_none() && l.vak.low.y == y && l.vak.size().y == hoog).collect()
}

fn is_grijs(k: Ink) -> bool {
    let [r, g, b, _] = k;
    r.max(g).max(b) - r.min(g).min(b) < 0.1
}

#[test]
fn in_geen_vast_sjabloon_staat_tekst_over_tekst() {
    let (mut fout, mut bekend) = (Vec::new(), 0);
    for (naam, stand) in elke_graphic() {
        let t = losse_teksten(&stand);
        assert!(!t.is_empty(), "{naam}: geen tekst");
        for (i, (a, een)) in t.iter().enumerate() {
            for (b, ander) in &t[i + 1..] {
                let samen = een.vak.within(&ander.vak).size();
                // Bekend in het Sjabloon zelf (`gedeeld`): de labels onder de balk van de Eerste Kamer staan op de regel
                // van de Tweede Kamer. Hersteld in `gedeeld`? Haal dan deze uitzondering weg.
                if naam == "ek-meerderheidsbalk" && b.starts_with("Tweede Kamer · ") {
                    bekend += usize::from(samen.x > 0.5 && samen.y > 0.5);
                    continue;
                }
                if samen.x > 0.5 && samen.y > 0.5 {
                    fout.push(format!("{naam}: {a:?} {:?} over {b:?} {:?}", een.vak, ander.vak));
                }
            }
        }
    }
    assert!(fout.is_empty(), "{fout:#?}");
    assert!(bekend > 0, "de uitzondering voor de Meerderheidsbalk is niet meer nodig");
}

#[test]
fn dezelfde_invoer_geeft_dezelfde_streken() {
    for (naam, stand) in elke_graphic() {
        let (mut een, mut twee) = (Beeldbuis::ether(), Beeldbuis::ether());
        een.volg(&stand, 0.0);
        twee.volg(&stand, 0.0);
        // de tweede heeft andere momenten en andere teksten gezien, en onthoudt dus andere maten
        let ander = Proefstand::tweede_kamer().toon(titelkaart("Iets anders"));
        let mut elders = Beeldbuis { laag: Laag::ether(), kast: twee.kast.clone(), beelden: beelden() };
        elders.volg(&ander, 0.0);
        elders.op(3.0);
        twee.kast = elders.kast;
        twee.op(9.0);
        for t in [0.3, 1.1, 4.0] {
            let eerst = een.op(t);
            assert_eq!(eerst, een.op(t), "{naam} op {t}: twee keer hetzelfde");
            assert_eq!(eerst, twee.op(t), "{naam} op {t}: ook na andere beelden");
        }
    }
}

#[test]
fn een_kleiner_beeld_heeft_dezelfde_opbouw_op_hele_pixels() {
    for (naam, stand) in elke_graphic() {
        let mut b = Beeldbuis::ether();
        b.volg(&stand, 0.0);
        let groot = b.op(0.4);
        let klok = klok_op(0.4);
        let m = Moment { breedte: 1280, uitzendtijd: UITZENDTIJD + 0.4, ..stil(&klok, &b.beelden) };
        let klein = teken(&b.laag, &mut b.kast.clone(), &m).streken;
        let mut fonts = b.kast.fonts().clone();
        let (groot, klein) = (los(&groot, &mut fonts), los(&klein, &mut fonts));
        assert_eq!(groot.len(), klein.len(), "{naam}");
        for (g, k) in groot.iter().zip(&klein) {
            // de randen en de verschuiving zijn elk op hele pixels afgerond
            let verschil = (g.vak.low * (2.0 / 3.0) - k.vak.low).abs().max_element();
            assert!(verschil <= 1.6, "{naam}: {g:?} en {k:?}");
            assert_eq!(k.em, g.em * (1280.0 / 1920.0));
        }
    }
}

#[test]
fn de_titelkaart_neemt_de_kleur_en_de_letter_van_de_stijl() {
    let mut p = Proefstand::tweede_kamer();
    let tekst = "Wie wint de verkiezing?";
    let kop = |b: &mut Beeldbuis, stand: &Stand| {
        b.volg(stand, 0.0);
        b.op(30.0).into_iter().find_map(|s| match s {
            Stroke::Write { text, font, ink, .. } if text == tekst => Some((font, ink)),
            _ => None,
        })
    };
    let (letter, inkt) = kop(&mut Beeldbuis::ether(), &p.toon(titelkaart(tekst))).unwrap();
    assert_eq!((letter, inkt), (Letterkast::ingebouwd().nummer(LETTER_KOP), [1.0; 4]));

    let mut stijl = stijl_in("#e000e0");
    stijl.lettertypes.kop = "Eigen.ttf".into();
    p.doe(Opdracht::ZetStijl { stijl });
    let stand = p.toon(titelkaart(tekst));
    let mut b = Beeldbuis::ether();
    let (reserve, inkt) = kop(&mut b, &stand).unwrap();
    assert_eq!(reserve, b.kast.nummer(LETTER_VET), "de ingebouwde letter tot de eigen letter binnen is");
    assert_eq!(inkt, [224.0 / 255.0, 0.0, 224.0 / 255.0, 1.0]);
    b.kast.leg_erbij("Eigen.ttf", include_bytes!("../../../../renderer/assets/fonts/DejaVuSerif-Bold.ttf").to_vec()).unwrap();
    let mut later = Beeldbuis { laag: Laag::ether(), ..b };
    let (eigen, _) = kop(&mut later, &stand).unwrap();
    assert!(eigen != reserve && eigen == later.kast.nummer("Eigen.ttf"));
    assert!(later.kast.leg_erbij("Kapot.ttf", vec![1, 2, 3]).is_err());
}

#[test]
fn de_naambalk_past_om_de_tekst() {
    let sjabloon = Sjabloon {
        blokken: vec![
            naambalk(plek(96, 744, 1728, 210), vec![1, 2]),
            kop(plek(140, 768, 1640, 104), Tekstbron::Veld("kop".into()), 92),
            regel(plek(140, 876, 1640, 54), Tekstbron::Veld("regel".into()), 40, Stijlkleur::Tekst, Uitlijning::Links),
        ],
        id: "eigen-naambalk".into(),
        ..vast_sjabloon("titelkaart").unwrap()
    };
    let balk = |tekst: &str| {
        let mut p = Proefstand::tweede_kamer();
        p.doe(Opdracht::ZetSjabloon { sjabloon: sjabloon.clone() });
        let velden: BTreeMap<_, _> =
            [("kop".to_string(), tekst.to_string()), ("regel".to_string(), "Voorbeeld".to_string())].into();
        let stand = p.toon(Graphic::Eigen { id: "eigen-naambalk".into(), velden, set: None, partij: None, cijfers: None });
        let losse = losse(&stand);
        let rechts = losse.iter().filter(|l| l.tekst.is_some()).map(|l| l.vak.high.x.ceil()).fold(0.0, f32::max);
        let vlak = losse.iter().find(|l| l.tekst.is_none() && l.vak.low.y == 744.0).unwrap();
        (vlak.vak.high.x, rechts)
    };
    let (balk_kort, tekst_kort) = balk("Kort en krachtig");
    assert_eq!(balk_kort - tekst_kort, 48.0, "de marge achter de tekst");
    // een te lange kop krimpt op één regel; de balk komt niet verder dan zijn Plek
    let (balk_lang, tekst_lang) = balk("Een heel lange kop die niet op één regel past bij deze letter");
    assert!(balk_lang <= 1824.0 && tekst_lang <= 1780.0, "{balk_lang} {tekst_lang}");
    assert_eq!(balk_lang - tekst_lang, 48.0);
}

/// Regel uit `AGENTS.md`: het Sjabloon gebruikt het actieve zaalprofiel. De Eerste Kamer heeft 75 vakjes en haar streep
/// na de 38e.
#[test]
fn de_zetelstrook_van_de_eerste_kamer_heeft_75_vakjes_met_de_streep_na_38() {
    let mut p = Proefstand::provinciale_staten();
    let stand = p.toon(zetelverdeling("ek2023"));
    let losse = losse(&stand);
    let strook = blok_van(&stand, |i| matches!(i, Inhoud::Zetelstrook { .. }));
    let vakjes = vlakken(&losse, strook.y as f32 + 96.0, 16.0);
    let vol: Vec<_> = vakjes.iter().filter(|l| l.inkt[3] == 1.0).collect();
    assert_eq!(vol.len(), 75);
    assert_eq!(vakjes.len(), 150, "onder elk vol vakje een leeg vakje");
    let streep = vlakken(&losse, strook.y as f32 + 84.0, 40.0);
    let [streep] = streep[..] else { panic!("{streep:?}") };
    assert!(streep.vak.low.x >= vol[37].vak.high.x - 1.0 && streep.vak.high.x <= vol[38].vak.low.x + 1.0, "{streep:?}");
}

fn blok_van(stand: &Stand, soort: impl Fn(&Inhoud) -> bool) -> Plek {
    super::gegevens::blokken(stand).into_iter().find(|b| soort(&b.inhoud)).expect("dit Blok").plek
}

#[test]
fn een_onbesliste_zetel_van_de_doorrekening_is_neutraal() {
    use gedeeld::cijfers::Onderdeel;
    use gedeeld::doorrekening::{DOORREKENING, KcniUitslag};
    let provincies = Onderdeel::PROVINCIES;
    let sets: Vec<_> = provincies
        .iter()
        .map(|o| {
            serde_json::json!({ "id": format!("{o:?}"), "onderdeel": o, "label": "Voorbeeldcijfers", "soort": "uitslag",
                                "zetels": {"a": 1, "b": 1} })
        })
        .collect();
    let onderdelen: BTreeMap<_, _> = provincies.iter().map(|&o| (o, serde_json::json!({ "zetelaantal": 2 }))).collect();
    let json = serde_json::json!({
        "partijen": [
            {"sleutel": "a", "naam": "Alfa", "kleur": "#d4202c", "doet_mee_in": provincies},
            {"sleutel": "b", "naam": "Beta", "kleur": "#00ae41", "doet_mee_in": provincies}
        ],
        "sets": sets, "onderdelen": onderdelen,
    });
    let mut p = Proefstand::alleen_met(&json.to_string());
    let balk = |restzetel_voetnoot| Graphic::Zetelbalk {
        set: DOORREKENING.into(),
        grootste: None,
        restzetel_voetnoot,
        kabinetsteller: false,
        cijfers: None,
    };
    let stand = p.toon(balk(false));
    let plaats = blok_van(&stand, |i| matches!(i, Inhoud::Zetelbalk { .. }));
    let beeld = losse(&stand);
    let delen = vlakken(&beeld, plaats.y as f32, 52.0);
    assert!(!is_grijs(delen[delen.len() - 2].inkt) && is_grijs(delen[delen.len() - 1].inkt), "{delen:?}");
    let melding = |stand: &Stand| losse_teksten(stand).into_iter().filter(|(_, l)| l.vak.low.y < 140.0).count();
    assert_eq!(melding(&stand), 1, "de melding over de onbesliste zetel");

    let stand = p.toon(zetelverdeling(DOORREKENING));
    let strook = blok_van(&stand, |i| matches!(i, Inhoud::Zetelstrook { .. }));
    let beeld = losse(&stand);
    let vakjes = vlakken(&beeld, strook.y as f32 + 96.0, 16.0);
    let laatste = vakjes.iter().map(|l| l.vak.low.x).fold(0.0, f32::max);
    assert!(vakjes.iter().filter(|l| l.vak.low.x == laatste).all(|l| is_grijs(l.inkt)), "de 75e zetel is neutraal");

    p.doe(Opdracht::ZetKcniUitslag { uitslag: Some(KcniUitslag { stemwaarde: 20, zetels: [("a".into(), 1)].into() }) });
    let (zonder, met) = (p.toon(balk(false)), p.toon(balk(true)));
    let beeld = losse(&met);
    assert!(vlakken(&beeld, plaats.y as f32, 52.0).iter().all(|l| !is_grijs(l.inkt)), "elke zetel is toegewezen");
    assert_eq!((melding(&zonder), melding(&met)), (0, 1), "de restzetelvoetnoot alleen als hij aan staat");
}

#[test]
fn de_meerderheidsbalk_toont_de_tweede_kamer_als_aparte_balk() {
    let mut p = Proefstand::provinciale_staten();
    let partijen = ["vvd", "cda", "d66"].map(String::from).to_vec();
    let mut stand = p.toon(Graphic::Coalitiebalk { set: "ek2023".into(), partijen, zonder_tk_context: false, cijfers: None });
    let id = stand.ether.as_ref().unwrap().id;
    // de balk van de Tweede Kamer is 26 hoog op 988
    let mut balken = |aan: Option<bool>| {
        if let Some(aan) = aan {
            p.doe(Opdracht::ZetCoalitieTkContext { id, aan });
            stand = p.stand.clone();
        }
        !vlakken(&losse(&stand), 988.0, 26.0).is_empty()
    };
    assert!(balken(None));
    assert!(!balken(Some(false)), "de balk van de Tweede Kamer gaat uit beeld");
    assert!(balken(Some(true)), "en komt terug");
}

#[test]
fn de_kleine_kabinetsteller_staat_rechtsboven_en_groeit_met_de_kleinste_letter() {
    let mut p = Proefstand::provinciale_staten();
    let kop = |stand: &Stand| losse_teksten(stand).into_iter().find(|(t, _)| t == "Kabinet").map(|(_, l)| l);
    assert!(kop(&p.toon(zetelbalk("ek2023", false))).is_none(), "zonder schakelaar staat er niets");
    let p0 = KABINETSTELLER_KLEIN;
    let stand = p.toon(zetelbalk("ek2023", true));
    let t = losse_teksten(&stand);
    assert_eq!(vind(&t, "Kabinet").vak.low.x, p0.x as f32);
    let drempel = vind(&t, "/ 38");
    assert!((drempel.vak.high.x - (p0.x + p0.breedte as i32) as f32).abs() <= 1.0, "rechts uitgelijnd: {drempel:?}");
    let gewoon = drempel.em;
    assert_eq!(gewoon, f32::from(KLEINSTE_LETTER));

    let mut stijl = p.stand.stijl.clone();
    stijl.kleinste_letter = 30;
    p.doe(Opdracht::ZetStijl { stijl });
    let t = losse_teksten(&p.toon(zetelbalk("ek2023", true)));
    assert!((vind(&t, "/ 38").em - 30.0).abs() < 1e-3);
    assert!((vind(&t, "Kabinet").em - 24.0 * 30.0 / 22.0).abs() < 1e-3);
}

#[test]
fn de_kabinetsstand_toont_beide_kamers_met_hun_streep() {
    let mut p = Proefstand::provinciale_staten();
    let stand = p.toon(Graphic::Kabinetsstand { set: "ek2023".into(), cijfers: None });
    let kamers = super::gegevens::blokken(&stand)
        .into_iter()
        .find_map(|b| match b.inhoud {
            Inhoud::Kabinetsteller { kamers, .. } => Some(kamers),
            _ => None,
        })
        .unwrap();
    let losse = losse(&stand);
    let p0 = KABINETSTELLER_GROOT;
    let kolom = 816.0;
    for (i, k) in kamers.iter().enumerate() {
        let x = p0.x as f32 + i as f32 * (kolom + 96.0);
        let deel = |n: u32| (kolom * n as f32 / k.totaal as f32).round();
        let balk: Vec<_> = vlakken(&losse, p0.y as f32 + 200.0, 10.0).into_iter().filter(|l| l.vak.low.x == x).collect();
        assert_eq!(balk.iter().map(|l| l.vak.size().x).collect::<Vec<_>>(), [kolom, deel(k.zetels)], "{}", k.naam);
        let strepen = vlakken(&losse, p0.y as f32 + 192.0, 26.0);
        assert!(strepen.iter().any(|l| l.vak.middle().x == x + deel(k.drempel)), "{}: de streep bij {}", k.naam, k.drempel);
    }
    assert_eq!(kamers.len(), 2);
}

#[test]
fn elke_duiding_toont_al_haar_rijen() {
    let mut p = Proefstand::provinciale_staten();
    for soort in Duidingsoort::ALLE {
        let stand = p.toon(Graphic::Duiding { soort, inhoud: None });
        let t = losse_teksten(&stand);
        let rijen = p.stand.duiding(soort).unwrap().rijen;
        assert!(!rijen.is_empty());
        for r in &rijen {
            vind(&t, &r.naam);
        }
        vind(&t, soort.naam());
    }
}

#[test]
fn de_nodige_bestanden_staan_klaar_voor_toon() {
    let mut p = Proefstand::tweede_kamer();
    let mut stijl = Stijl::default();
    stijl.lettertypes.kop = "Eigen.ttf".into();
    p.doe(Opdracht::ZetStijl { stijl });
    let wie = gedeeld::persoonskaart::Wie::Kamerlid { id: "k1".into() };
    p.doe(Opdracht::ZetKlaar {
        graphic: Graphic::Persoonskaart { wie, regel: String::new(), extra: Default::default(), gegevens: None },
        standpunt: None,
    });
    let namen = nodige_bestanden(&p.stand);
    for naam in ["Eigen.ttf", PROGRAMMALOGO, "fotos/open-data/k1"] {
        assert!(namen.contains(naam), "{naam} niet in {namen:?}");
    }
    assert!(!namen.contains(LETTER_TEKST), "een ingebouwde letter is er al");
}

#[test]
fn een_onbekend_sjabloon_meldt_zich_en_laat_het_beeld_leeg() {
    let mut p = Proefstand::tweede_kamer();
    let mut b = Beeldbuis::ether();
    b.volg(&p.toon(titelkaart("Weg ermee")), 0.0);
    let mut stand = p.toon(titelkaart("Nieuw"));
    let ether = stand.ether.as_mut().unwrap();
    ether.graphic = Graphic::Eigen { id: "eigen-weg".into(), velden: BTreeMap::new(), set: None, partij: None, cijfers: None };
    ether.sjabloon = None;
    let fout = b.laag.volg(&stand, &stand.zaalprofiel, &klok_op(5.0)).unwrap_err();
    assert_eq!(fout.0, "eigen-weg");
    assert!(teksten(&b.op(5.1), &mut b.kast.fonts().clone()).len() > 1, "de oude gaat gewoon weg");
    assert_eq!(b.op(9.0), []);
}

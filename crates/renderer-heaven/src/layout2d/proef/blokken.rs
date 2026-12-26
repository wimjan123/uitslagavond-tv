//! Elk soort Blok los: het blijft in zijn vak, en tekst die krimpt is nooit breder dan zijn vak.

use gedeeld::Kleur;
use gedeeld::duiding::Duidingsrij;
use gedeeld::sjabloon::*;
use gedeeld::zetelbalk::Pijl;
use heaven_asset::{ImageId, Stroke};

use super::super::{Letterkast, Moment, teken_blokken};
use super::gegevens::{beelden, blokken, elke_graphic};
use super::{los, teksten};

fn kleur(hex: &str) -> Kleur {
    hex.parse().unwrap()
}

fn blok(breedte: u32, hoogte: u32, inhoud: Inhoud) -> IngevuldBlok {
    IngevuldBlok {
        plek: plek(200, 200, breedte, hoogte),
        kleur: kleur("#ffffff"),
        animatie: animatie(Erin::Geen, Eruit::Vervagen, 0),
        inhoud,
    }
}

fn deel(partij: &str, kort: &str, zetels: u16, winst: i32) -> Zeteldeel {
    Zeteldeel {
        partij: Some(partij.into()),
        kort: kort.into(),
        kleur: kleur(["#d4202c", "#00ae41", "#2f6fd6", "#f2a900"][kort.len() % 4]),
        dekking: 100,
        zetels,
        pijl: Some(if winst > 0 { Pijl::Omhoog(winst as u32) } else { Pijl::Gelijk }),
        winst: Some(Winst { verschil: winst, nieuw: i32::from(zetels) == winst }),
    }
}

fn delen() -> Vec<Zeteldeel> {
    vec![
        deel("a", "Eendracht", 41, 7),
        deel("b", "PvdNoël", 30, 30),
        deel("c", "GL-PvdA", 25, 0),
        deel("d", "CL", 4, -6),
        deel("e", "Weg", 0, -9),
    ]
}

fn labels() -> Vec<Partijlabel> {
    let l = |d: Zeteldeel| Partijlabel { partij: d.partij.unwrap(), kort: Some(d.kort), zetels: Some(d.zetels), kleur: d.kleur };
    delen().into_iter().map(l).collect()
}

fn fracties(stemmen: u16) -> Vec<Fractielabel> {
    ["D66", "Groep Markuszower", "GL-PvdA", "Lid Keijzer", "ChristenUnie"]
        .iter()
        .enumerate()
        .map(|(i, kort)| Fractielabel {
            kort: (*kort).into(),
            kleur: kleur("#00ae41"),
            tekstkleur: kleur("#ffffff"),
            logo: (i == 2).then(|| "logos/a.png".into()),
            aantal: (i == 1).then_some(3),
            stemmen,
            zetels: 5,
        })
        .collect()
}

/// Van elk soort Blok minstens één voorbeeld met ongemakkelijke inhoud (VOORBEELDGEGEVENS).
pub fn elke_inhoud() -> Vec<IngevuldBlok> {
    let (cijfers, naam, vet) = (|| LETTER_CIJFERS.to_string(), || LETTER_TEKST.to_string(), || LETTER_KOP.to_string());
    let (wit, grijs, vlakkleur) = (kleur("#ffffff"), kleur("#c9d2e0"), kleur("#070b14"));
    let verloop =
        IngevuldVerloop { begin: vlakkleur, begin_dekking: 90, eind: wit, eind_dekking: 0, richting: 120, van: 10, tot: 80 };
    let groep = |namen: &[&str], f: Fractielabel| Naamgroep { fractie: f, namen: namen.iter().map(|n| (*n).into()).collect() };
    let kamers = |verschil: Option<(i32, String)>| {
        [("Eerste Kamer", 41, 75, 38), ("Tweede Kamer", 66, 150, 76)].map(|(naam, zetels, totaal, drempel)| Kamerteller {
            naam: naam.into(),
            zetels,
            totaal,
            drempel,
            verschil: verschil.clone(),
        })
    };
    let duiding = |naam: &str, getal: &str, noot: &str| Duidingsrij {
        naam: naam.into(),
        kleur: Some("#d4202c".into()),
        basis: 400,
        tot: 700,
        getal: getal.into(),
        noot: noot.into(),
        nadruk: true,
    };
    let teller = |formaat, verschil| Inhoud::Kabinetsteller {
        formaat,
        kamers: kamers(verschil).into(),
        letter: cijfers(),
        naamletter: naam(),
        tekstkleur: grijs,
        accentkleur: kleur("#ffc94d"),
        kleinste_letter: 22,
    };
    let kolommen = |logos, vergelijking| Inhoud::Kolommengrafiek {
        kolommen: delen(),
        vergelijking,
        logos,
        letter: cijfers(),
        naamletter: naam(),
        tekstkleur: wit,
        naamkleur: grijs,
    };
    let kaartjes = |kaartjes| Inhoud::Partijlabels {
        labels: labels(),
        letter: cijfers(),
        naamletter: naam(),
        grootte: 30,
        tekstkleur: grijs,
        naamkleur: wit,
        kaartjes,
    };
    let fractielijst = |onder_balk| Inhoud::Fractielijst {
        voor: fracties(5),
        tegen: fracties(12),
        aantal_voor: 25,
        aantal_tegen: 60,
        letter: cijfers(),
        tekstletter: naam(),
        grootte: 40,
        onder_balk,
        tekstkleur: grijs,
    };
    let zonder_winst = || delen().into_iter().map(|d| Zeteldeel { winst: None, ..d }).filter(|d| d.zetels > 0).collect();
    let zonder_pijl = || delen().into_iter().map(|d| Zeteldeel { pijl: None, ..d }).collect();
    let uitslag = |midden| Inhoud::Uitslaggrafiek {
        rijen: if midden { delen() } else { zonder_winst() },
        as_in_het_midden: midden,
        schaal: 45,
        stap: 5,
        letter: cijfers(),
        naamletter: naam(),
        tekstkleur: wit,
        rasterkleur: grijs,
    };
    let zetelbalk = |twee_labelrijen| Inhoud::Zetelbalk {
        delen: if twee_labelrijen { zonder_pijl() } else { delen() },
        letter: cijfers(),
        meerderheidslijn: Some(51),
        totaal_zetels: 100,
        naamletter: naam(),
        labels: true,
        twee_labelrijen,
        tekstkleur: grijs,
        naamkleur: wit,
    };
    let tekst = |tekst: &str, een_regel, uitlijning| Inhoud::Tekst {
        tekst: tekst.into(),
        letter: vet(),
        grootte: 60,
        uitlijning,
        een_regel,
    };
    vec![
        blok(
            600,
            300,
            Inhoud::Vlak { hoek: 16, dekking: 80, verloop: Some(verloop), draaiing: 0, rand: Some((wit, 60, 4)), om_tekst: None },
        ),
        blok(700, 80, tekst("Een lange kop met één reünie die krimpt", true, Uitlijning::Rechts)),
        blok(700, 240, tekst("Een lange kop met één reünie die over twee regels loopt", false, Uitlijning::Midden)),
        blok(
            90,
            100,
            Inhoud::Getal {
                waarde: Getalwaarde::Getal { waarde: 150, plus: true, achter: String::new() },
                letter: cijfers(),
                grootte: 80,
                uitlijning: Uitlijning::Rechts,
                meerderheid: false,
            },
        ),
        blok(1500, 60, zetelbalk(true)),
        blok(1500, 60, zetelbalk(false)),
        blok(1500, 400, uitslag(false)),
        blok(1500, 400, uitslag(true)),
        blok(200, 100, Inhoud::Partijlogo { logo: Some("logos/a.png".into()), kort: "A".into(), kleur: wit, hoek: 8 }),
        blok(150, 150, Inhoud::Partijlogo { logo: None, kort: "ChristenUnie".into(), kleur: kleur("#00ae41"), hoek: 8 }),
        blok(
            400,
            480,
            Inhoud::Foto {
                foto: Some("fotos/open-data/k1".into()),
                naam: "N".into(),
                hoek: 12,
                voorletters: "NB".into(),
                vlakkleur: grijs,
                letter: vet(),
            },
        ),
        blok(
            400,
            480,
            Inhoud::Foto {
                foto: None,
                naam: "N".into(),
                hoek: 12,
                voorletters: "WWW".into(),
                vlakkleur: kleur("#d4202c"),
                letter: vet(),
            },
        ),
        blok(
            600,
            50,
            Inhoud::Partijregel {
                logo: None,
                kort: "GL-PvdA".into(),
                partijkleur: kleur("#d4202c"),
                letter: vet(),
                grootte: 30,
                tekst: "Fractievoorzitter in de Tweede Kamer der Staten-Generaal".into(),
                tekstletter: naam(),
                tekstgrootte: 30,
            },
        ),
        blok(1200, 700, Inhoud::Glasplaten { dekking: 40, vervaag_rechts: 20 }),
        blok(500, 4, Inhoud::Lijn { dekking: 70 }),
        blok(
            300,
            90,
            Inhoud::Programmalogo { logo: None, tekst: "Uitslagavond in heel Nederland".into(), letter: vet(), dekking: 80 },
        ),
        blok(800, 800, Inhoud::Afbeelding { bestand: "logos/a.png".into(), dekking: 90 }),
        IngevuldBlok { kleur: vlakkleur, ..blok(1500, 130, kaartjes(true)) },
        IngevuldBlok { kleur: vlakkleur, ..blok(1500, 130, kaartjes(false)) },
        blok(
            1500,
            130,
            Inhoud::Opbouwlabel {
                labels: labels(),
                letter: cijfers(),
                naamletter: naam(),
                grootte: 40,
                tekstkleur: wit,
                naamkleur: grijs,
            },
        ),
        blok(
            1600,
            72,
            Inhoud::Stemmingsbalk {
                voor: 90,
                tegen: 60,
                algemene_stemmen: false,
                letter: cijfers(),
                tekstletter: naam(),
                tekstkleur: grijs,
            },
        ),
        blok(500, 80, Inhoud::Uitkomst { tekst: "AANGENOMEN".into(), achter: STEM_VOOR, letter: vet(), grootte: 40 }),
        blok(1600, 160, fractielijst(true)),
        blok(1600, 500, fractielijst(false)),
        blok(
            1600,
            300,
            Inhoud::Zetelstrook {
                meerderheid: 51,
                totaal_zetels: 100,
                delen: delen(),
                labels: labels(),
                letter: cijfers(),
                naamletter: naam(),
                tekstkleur: wit,
                naamkleur: grijs,
                vlakkleur,
            },
        ),
        blok(1500, 700, kolommen(None, Some("Vorige keer".into()))),
        blok(900, 700, kolommen(Some(vec![Some("logos/a.png".into()), None]), None)),
        blok(
            520,
            292,
            Inhoud::Verloopgrafiek {
                kolommen: [("2019", 3), ("2023", 24), ("2025", 26)]
                    .map(|(jaar, zetels)| Verloopkolom { jaar: jaar.into(), zetels, nu: jaar == "2025" })
                    .into(),
                partijkleur: kleur("#00ae41"),
                letter: cijfers(),
                naamletter: naam(),
                tekstkleur: wit,
                naamkleur: grijs,
                vlakkleur,
                dekking: 82,
                kleinste_letter: 30,
            },
        ),
        blok(420, 136, teller(Tellerformaat::Klein, None)),
        blok(1728, 226, teller(Tellerformaat::Groot, Some((3, "2023".into())))),
        blok(
            1700,
            700,
            Inhoud::Duidingsgrafiek {
                rijen: vec![
                    duiding("Noord-Brabant", "12,5", "van de stemwaarde"),
                    duiding("Een heel lange provincienaam", "38", "een noot die eigenlijk te lang is voor dit vak"),
                ],
                streep: Some((506, "38".into())),
                letter: cijfers(),
                naamletter: naam(),
                tekstkleur: wit,
                naamkleur: grijs,
                accentkleur: kleur("#ffc94d"),
            },
        ),
        blok(
            1600,
            500,
            Inhoud::Namenlijst {
                voor: fracties(5)
                    .into_iter()
                    .map(|f| groep(&["Bénard", "Van den Voorbeeldenberg", "Tegenstem", "Derde", "Vierde-Zonder"], f))
                    .collect(),
                tegen: fracties(12).into_iter().map(|f| groep(&[], f)).collect(),
                aantal_voor: 25,
                aantal_tegen: 60,
                letter: cijfers(),
                naamletter: naam(),
                grootte: 40,
            },
        ),
    ]
}

/// Hoeveel een Blok met opzet buiten zijn Plek tekent: links en rechts, boven, en onder.
fn buiten(inhoud: &Inhoud) -> [f32; 3] {
    match inhoud {
        // de streep en het getal van de Meerderheid steken boven uit, de labels staan eronder
        Inhoud::Zetelbalk { twee_labelrijen, .. } => [0.0, 44.0, if *twee_labelrijen { 98.0 } else { 90.0 }],
        Inhoud::Stemmingsbalk { .. } => [0.0, 50.0, 14.0],
        // de streep bij de Meerderheid steekt 6 pixels onder de onderste balk uit
        Inhoud::Kabinetsteller { .. } => [0.0, 0.0, 6.0],
        _ => [0.0; 3],
    }
}

/// Wat van dit Blok buiten zijn Plek valt.
fn uitstekers(blok: &IngevuldBlok, kast: &mut Letterkast) -> Vec<String> {
    let beelden = beelden();
    let m = Moment { nu: 0.0, breedte: 1920, beelden: &beelden, glasplaten: Some(heaven_asset::PassId(0)), opbouw: None };
    let mut fonts = kast.fonts().clone();
    // een Vlak om Tekst kijkt naar andere Blokken; dat heeft een eigen proef
    let streken = teken_blokken(std::slice::from_ref(blok), kast, &m);
    let [zij, boven, onder] = buiten(&blok.inhoud);
    let p = blok.plek;
    let (x0, y0) = (p.x as f32 - zij - 0.5, p.y as f32 - boven - 0.5);
    let (x1, y1) = ((p.x + p.breedte as i32) as f32 + zij + 0.5, (p.y + p.hoogte as i32) as f32 + onder + 0.5);
    los(&streken, &mut fonts)
        .into_iter()
        .filter(|l| l.vak.low.x < x0 || l.vak.low.y < y0 || l.vak.high.x > x1 || l.vak.high.y > y1)
        .map(|l| format!("{:?} {:?} buiten {p:?}", l.tekst, l.vak))
        .collect()
}

#[test]
fn elk_soort_blok_blijft_in_zijn_vak() {
    let mut kast = Letterkast::ingebouwd();
    let mut gezien = std::collections::BTreeSet::new();
    let mut fout = Vec::new();
    for blok in elke_inhoud() {
        // een nieuw soort Blok hoort in `elke_inhoud`: zonder deze tak bouwt de proef niet
        gezien.insert(match &blok.inhoud {
            Inhoud::Vlak { .. } => 0,
            Inhoud::Tekst { .. } => 1,
            Inhoud::Getal { .. } => 2,
            Inhoud::Zetelbalk { .. } => 3,
            Inhoud::Uitslaggrafiek { .. } => 4,
            Inhoud::Partijlogo { .. } => 5,
            Inhoud::Foto { .. } => 6,
            Inhoud::Partijregel { .. } => 7,
            Inhoud::Glasplaten { .. } => 8,
            Inhoud::Lijn { .. } => 9,
            Inhoud::Programmalogo { .. } => 10,
            Inhoud::Afbeelding { .. } => 11,
            Inhoud::Partijlabels { .. } => 12,
            Inhoud::Opbouwlabel { .. } => 13,
            Inhoud::Stemmingsbalk { .. } => 14,
            Inhoud::Uitkomst { .. } => 15,
            Inhoud::Fractielijst { .. } => 16,
            Inhoud::Zetelstrook { .. } => 17,
            Inhoud::Kolommengrafiek { .. } => 18,
            Inhoud::Verloopgrafiek { .. } => 19,
            Inhoud::Kabinetsteller { .. } => 20,
            Inhoud::Duidingsgrafiek { .. } => 21,
            Inhoud::Namenlijst { .. } => 22,
        });
        fout.extend(uitstekers(&blok, &mut kast));
    }
    assert_eq!(gezien.len(), 23, "elk soort Blok heeft een voorbeeld");
    assert!(fout.is_empty(), "{fout:#?}");
}

#[test]
fn ook_in_de_vaste_sjablonen_met_cijfers_blijft_elk_blok_in_zijn_vak() {
    let mut kast = Letterkast::ingebouwd();
    let mut fout = Vec::new();
    for (naam, stand) in elke_graphic() {
        for blok in blokken(&stand) {
            fout.extend(uitstekers(&blok, &mut kast).into_iter().map(|f| format!("{naam}: {f}")));
        }
    }
    assert!(fout.is_empty(), "{fout:#?}");
}

#[test]
fn een_tekst_die_niet_past_krimpt_op_een_regel_tot_hij_past() {
    let mut kast = Letterkast::ingebouwd();
    let beelden = beelden();
    let mut grootte = |breedte: u32, tekst: &str| {
        let inhoud = Inhoud::Tekst {
            tekst: tekst.into(),
            letter: LETTER_KOP.into(),
            grootte: 92,
            uitlijning: Uitlijning::Links,
            een_regel: true,
        };
        let m = Moment { nu: 0.0, breedte: 1920, beelden: &beelden, glasplaten: None, opbouw: None };
        let streken = teken_blokken(&[blok(breedte, 104, inhoud)], &mut kast, &m);
        let mut fonts = kast.fonts().clone();
        let t = teksten(&streken, &mut fonts).remove(0).1;
        assert!(t.vak.size().x <= breedte as f32, "{} breder dan {breedte}", t.vak.size().x);
        t.em
    };
    let lang = "Een heel lange kop die niet op één regel past bij deze letter";
    assert_eq!(grootte(1640, "Kort"), 92.0, "wat past, houdt zijn grootte");
    let krimp = grootte(1640, lang);
    assert!(krimp < 92.0 && krimp > 40.0 && krimp.fract() == 0.0, "{krimp}");
    let mut vorige = 0.0;
    for breedte in (100..1800).step_by(37) {
        let g = grootte(breedte, lang);
        assert!(g >= vorige, "meer ruimte geeft nooit een kleinere letter");
        vorige = g;
    }
}

#[test]
fn een_verloop_heeft_de_kleuren_de_hoek_en_de_punten_van_het_sjabloon() {
    let verloop = IngevuldVerloop {
        begin: kleur("#141c2e"),
        begin_dekking: 97,
        eind: kleur("#ffffff"),
        eind_dekking: 0,
        richting: 90,
        van: 10,
        tot: 80,
    };
    let inhoud = Inhoud::Vlak { hoek: 0, dekking: 97, verloop: Some(verloop.clone()), draaiing: 0, rand: None, om_tekst: None };
    let beelden = beelden();
    let m = Moment { nu: 0.0, breedte: 1920, beelden: &beelden, glasplaten: None, opbouw: None };
    let streken = teken_blokken(&[blok(400, 100, inhoud)], &mut Letterkast::ingebouwd(), &m);
    let [Stroke::Card { fill: heaven_asset::Fill::Gradient(g), .. }] = &streken[..] else { panic!("{streken:?}") };
    // een kwartslag is van links naar rechts, en gemengd wordt zoals in CSS
    assert_eq!((g.angle, g.mix), (std::f32::consts::FRAC_PI_2, heaven_asset::Mix::Screen));
    for (punt, inkt) in &g.stops {
        let verwacht = verloop.op(*punt);
        assert!(inkt.iter().zip(verwacht).all(|(a, b)| (a - b).abs() < 1e-5), "op {punt}: {inkt:?} in plaats van {verwacht:?}");
    }
    assert_eq!(g.stops.iter().map(|s| s.0).collect::<Vec<_>>(), [0.1, 0.8]);
}

#[test]
fn een_beeld_past_in_zijn_vak_of_vult_het_zonder_vervorming() {
    let beelden = beelden();
    let mut kast = Letterkast::ingebouwd();
    let mut teken = |inhoud: Inhoud, b, h| {
        let m = Moment { nu: 0.0, breedte: 1920, beelden: &beelden, glasplaten: None, opbouw: None };
        match teken_blokken(&[blok(b, h, inhoud)], &mut kast, &m).remove(0) {
            Stroke::Card { rect, fill: heaven_asset::Fill::Image { image, part, .. }, .. } => (rect, image, part),
            s => panic!("{s:?}"),
        }
    };
    let verhouding = |r: heaven_asset::Rect, part: heaven_asset::Rect, [b, h]: [f32; 2]| {
        let maat = r.size() / (part.size() * glam::vec2(b, h));
        (maat.x / maat.y - 1.0).abs() < 0.01
    };
    // een logo van 300 bij 200 in een vierkant: heel, in het midden
    let (r, id, part) =
        teken(Inhoud::Partijlogo { logo: Some("logos/a.png".into()), kort: "A".into(), kleur: GRIJS, hoek: 0 }, 150, 150);
    assert_eq!((id, r.size(), r.middle()), (ImageId(2), glam::vec2(150.0, 100.0), glam::vec2(275.0, 275.0)));
    assert!(verhouding(r, part, [300.0, 200.0]));
    // een achtergrond vult het hele vak, met links en rechts even veel eraf
    let (r, _, part) = teken(Inhoud::Afbeelding { bestand: "logos/a.png".into(), dekking: 100 }, 400, 400);
    assert_eq!(r.size(), glam::vec2(400.0, 400.0));
    assert!(verhouding(r, part, [300.0, 200.0]));
    assert!((part.low.x - (1.0 - part.high.x)).abs() < 1e-5 && part.low.x > 0.1);
    // een portret staat bovenaan en valt onderaan weg
    let foto = Inhoud::Foto {
        foto: Some("fotos/open-data/k1".into()),
        naam: String::new(),
        hoek: 0,
        voorletters: String::new(),
        vlakkleur: GRIJS,
        letter: LETTER_KOP.into(),
    };
    let (r, id, part) = teken(foto, 480, 480);
    assert_eq!((id, r.low.y, r.size().y), (ImageId(1), 200.0, 480.0));
    assert!((part.high.y - 0.8).abs() < 0.01 && part.low.y == 0.0, "{part:?}");
    assert!(verhouding(r, part, [480.0, 600.0]));
}

#[test]
fn een_fractie_waarvan_het_logo_nog_niet_binnen_is_past_met_haar_naam_in_haar_tegel() {
    let lang = |f: Fractielabel| Fractielabel {
        kort: if f.kort == "D66" { f.kort } else { "Partijvoordedierenendeboeren".into() },
        logo: Some("logos/nog-niet-binnen.png".into()),
        ..f
    };
    let inhoud = Inhoud::Fractielijst {
        voor: fracties(5).into_iter().map(lang).collect(),
        tegen: Vec::new(),
        aantal_voor: 25,
        aantal_tegen: 0,
        letter: LETTER_CIJFERS.into(),
        tekstletter: LETTER_TEKST.into(),
        grootte: 40,
        onder_balk: false,
        tekstkleur: GRIJS,
    };
    let beelden = beelden();
    let mut kast = Letterkast::ingebouwd();
    let m = Moment { nu: 0.0, breedte: 1920, beelden: &beelden, glasplaten: None, opbouw: None };
    let streken = teken_blokken(&[blok(1600, 500, inhoud)], &mut kast, &m);
    // een tegel is (1600 - 48) / 2 breed, gedeeld door drie met twee keer 24 ertussen, min 12 aan elke kant
    let ruimte = 218.0;
    for (tekst, l) in teksten(&streken, &mut kast.fonts().clone()) {
        assert!(l.vak.size().x <= ruimte, "{tekst:?} is {} breed", l.vak.size().x);
    }
}

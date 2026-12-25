//! De vijf uitslag-Sjablonen generiek op de Eerste Kamer (over de Zaal) en op elke Provincie (over
//! de Kaart), Partij uitgelicht met Partijsterkte op de Kaart en het Blok Verloopgrafiek (#70).
//! Alle cijfers hier zijn voorbeeldgegevens.

use gedeeld::camera::CameraProfiel;
use gedeeld::cijfers::Invoer;
use gedeeld::kaart::provinciesleutel;
use gedeeld::onderdeel::Onderdeel;
use gedeeld::sjabloon::{
    Bloksoort, Inhoud, PARTIJ_UITGELICHT, Tekstbron, Verloopkolom, vast_sjabloon,
};
use gedeeld::{Graphic, Herkomst, Kaartbeeld, Kaartmodus, Opdracht, Stand, Uitzendmodus, Weigering};

struct Proef {
    stand: Stand,
    volgnummer: u64,
}

/// VOORBEELDGEGEVENS: Utrecht (49 Zetels) met uitslagen van 2011 tot en met 2023 en een
/// prognose voor 2027, waarin GL-PvdA de opvolger is van GL en PvdA; en de Eerste Kamer.
const CIJFERS: &str = r##"{
  "partijen": [
    {"sleutel":"bbb","naam":"BBB","kort":"BBB","kleur":"#94c11f","doet_mee_in":["PV26","EersteKamer"]},
    {"sleutel":"gl","naam":"GroenLinks","kort":"GL","kleur":"#39a935","doet_mee_in":[]},
    {"sleutel":"pvda","naam":"PvdA","kort":"PvdA","kleur":"#e3101c","doet_mee_in":[]},
    {"sleutel":"glpvda","naam":"GroenLinks-PvdA","kort":"GL-PvdA","kleur":"#d0302b","doet_mee_in":["PV26","EersteKamer"],"voorgangers":["gl","pvda"]},
    {"sleutel":"vvd","naam":"VVD","kort":"VVD","kleur":"#1f3c88","doet_mee_in":["PV26","EersteKamer"]}
  ],
  "sets": [
    {"id":"ps2011-PV26","onderdeel":"PV26","jaar":2011,"historisch":true,"soort":"uitslag","label":"Utrecht 2011","zetels":{"vvd":13,"gl":5,"pvda":8}},
    {"id":"ps2015-PV26","onderdeel":"PV26","jaar":2015,"historisch":true,"soort":"uitslag","label":"Utrecht 2015","zetels":{"vvd":10,"gl":6,"pvda":4}},
    {"id":"ps2019-PV26","onderdeel":"PV26","jaar":2019,"historisch":true,"soort":"uitslag","label":"Utrecht 2019","zetels":{"vvd":9,"gl":10,"pvda":4}},
    {"id":"ps2023-PV26","onderdeel":"PV26","jaar":2023,"historisch":true,"soort":"uitslag","label":"Utrecht 2023","zetels":{"bbb":9,"vvd":7,"gl":7,"pvda":4}},
    {"id":"ps2027-PV26","onderdeel":"PV26","jaar":2027,"soort":"prognose","label":"Utrecht prognose","zetels":{"bbb":6,"vvd":8,"glpvda":14}},
    {"id":"ps2027-PV29","onderdeel":"PV29","jaar":2027,"soort":"prognose","label":"Zeeland prognose","zetels":{"bbb":10,"vvd":6}},
    {"id":"ek2023","onderdeel":"EersteKamer","jaar":2023,"historisch":true,"soort":"uitslag","label":"Eerste Kamer 2023","zetels":{"bbb":16,"vvd":10,"gl":7,"pvda":7}},
    {"id":"ek2027","onderdeel":"EersteKamer","jaar":2027,"soort":"prognose","label":"Eerste Kamer prognose","zetels":{"bbb":12,"vvd":11,"glpvda":16}}
  ]
}"##;

impl Proef {
    fn ps() -> Self {
        let mut p = Proef { stand: Stand::default(), volgnummer: 0 };
        p.doe(Opdracht::ZetUitzendmodus { modus: Uitzendmodus::ProvincialeStaten }).unwrap();
        p.doe(Opdracht::LeesInvoer {
            bestand: "cijfers.json".into(),
            ontvangen: "21.00".into(),
            invoer: Invoer::uit_json(CIJFERS),
        })
        .unwrap();
        p
    }

    fn doe(&mut self, o: Opdracht) -> Result<(), Weigering> {
        self.volgnummer += 1;
        let h = Herkomst { door: "Regie", volgnummer: self.volgnummer, tijd_ms: self.volgnummer * 1000 };
        self.stand.voer_uit(&o, &h)
    }

    fn klaar(&mut self, graphic: Graphic) -> Result<(), Weigering> {
        self.doe(Opdracht::ZetKlaar { graphic, standpunt: None })
    }

    fn toon(&mut self, graphic: Graphic) {
        self.klaar(graphic).unwrap();
        self.doe(Opdracht::Toon { versie: None }).unwrap();
    }

    /// De ingevulde Blokken van de klaargezette Graphic, zoals de Renderer ze tekent.
    fn blokken(&self) -> Vec<Inhoud> {
        let k = self.stand.klaar.as_ref().unwrap();
        let sjabloon = self.stand.sjabloon(&k.graphic.sjabloon_id()).unwrap();
        let cijfers = k.graphic.cijfers().unwrap();
        sjabloon
            .vul_in_voor(&k.graphic.invulling(), &cijfers, &self.stand.stijl, &self.stand.zaalprofiel)
            .into_iter()
            .map(|b| b.inhoud)
            .collect()
    }
}

fn zetelbalk(set: &str) -> Graphic {
    Graphic::Zetelbalk { set: set.into(), grootste: None, cijfers: None, restzetel_voetnoot: false, kabinetsteller: false }
}

fn de_vijf(set: &str) -> [Graphic; 5] {
    [
        zetelbalk(set),
        Graphic::TweeSets { set: "ps2023-PV26".into(), tweede: set.into(), grootste: None, cijfers: None },
        Graphic::UitslagPerPartij { set: set.into(), grootste: None, cijfers: None, restzetel_voetnoot: false },
        Graphic::WinstEnVerlies { set: set.into(), vergelijk_met: None, cijfers: None },
        partij_uitgelicht(set, "glpvda"),
    ]
}

fn partij_uitgelicht(set: &str, partij: &str) -> Graphic {
    Graphic::PartijUitgelicht { set: set.into(), partij: partij.into(), cijfers: None, zonder_verloopgrafiek: false }
}

fn zaalzetels(blokken: &[Inhoud]) -> Vec<String> {
    blokken
        .iter()
        .filter_map(|b| match b {
            Inhoud::Tekst { tekst, .. } if tekst.contains("meerderheid") => Some(tekst.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn de_vijf_uitslag_sjablonen_gaan_bij_een_provincie_naar_haar_kaart_standpunt() {
    let mut p = Proef::ps();
    for g in de_vijf("ps2027-PV26") {
        let id = g.sjabloon_id().into_owned();
        p.klaar(g).unwrap_or_else(|w| panic!("{id}: {w}"));
        let k = p.stand.klaar.as_ref().unwrap();
        assert_eq!(k.graphic.provincie(), Some(Onderdeel::PV26), "{id}");
        assert_eq!(k.standpunt(), provinciesleutel(Onderdeel::PV26), "{id}: naar de Kaart, niet naar de Zaal");
        assert_eq!(p.stand.camera_profiel(&k.graphic), CameraProfiel::Kaart, "{id}");
    }
    // de Zetelbalk gaat met Toon de Ether in, de camera vloeit over naar de Kaart
    p.toon(zetelbalk("ps2027-PV26"));
    assert_eq!(p.stand.camera.standpunt, "kaart-PV26");
    // de Stoelen van de Eerste Kamer krijgen geen Zetels van Utrecht
    assert!(p.stand.stoelkleuren.is_empty());
}

#[test]
fn de_meerderheid_volgt_het_onderdeel_van_de_set() {
    let mut p = Proef::ps();
    p.klaar(zetelbalk("ps2027-PV26")).unwrap();
    assert_eq!(zaalzetels(&p.blokken()), ["49 zetels · meerderheid 25"]);
    let balk = p.blokken().into_iter().find_map(|b| match b {
        Inhoud::Zetelbalk { meerderheidslijn, totaal_zetels, .. } => Some((meerderheidslijn, totaal_zetels)),
        _ => None,
    });
    assert_eq!(balk, Some((Some(25), 49)));
    p.klaar(zetelbalk("ps2027-PV29")).unwrap();
    assert_eq!(zaalzetels(&p.blokken()), ["39 zetels · meerderheid 20"]);
    p.klaar(zetelbalk("ek2027")).unwrap();
    assert_eq!(zaalzetels(&p.blokken()), ["75 zetels · meerderheid 38"]);
}

#[test]
fn de_eerste_kamer_blijft_in_de_zaal_en_kleurt_de_stoelen() {
    let mut p = Proef::ps();
    p.klaar(zetelbalk("ek2027")).unwrap();
    let k = p.stand.klaar.as_ref().unwrap();
    assert_eq!(k.graphic.provincie(), None);
    assert_eq!(k.standpunt(), gedeeld::camera::BOVEN_HET_PANEEL);
    assert_eq!(p.stand.camera_profiel(&k.graphic), CameraProfiel::BovenPaneel);
    p.doe(Opdracht::Toon { versie: None }).unwrap();
    assert_eq!(p.stand.stoelkleuren.len(), 75);
    // een Kaart-Standpunt past niet bij een Graphic van de Eerste Kamer
    let w = p.doe(Opdracht::ZetKlaar { graphic: zetelbalk("ek2027"), standpunt: Some("kaart-PV26".into()) });
    assert!(matches!(w, Err(Weigering::StandpuntPastNiet { .. })), "{w:?}");
}

#[test]
fn bij_een_provincie_past_alleen_een_kaart_standpunt() {
    let mut p = Proef::ps();
    let w = p.doe(Opdracht::ZetKlaar { graphic: zetelbalk("ps2027-PV26"), standpunt: Some("A".into()) });
    assert!(matches!(w, Err(Weigering::StandpuntPastNiet { .. })), "{w:?}");
    p.doe(Opdracht::ZetKlaar { graphic: zetelbalk("ps2027-PV26"), standpunt: Some("kaart-NL".into()) }).unwrap();
    assert_eq!(p.stand.klaar.as_ref().unwrap().standpunt(), "kaart-NL");
    p.doe(Opdracht::ZetKlaar { graphic: zetelbalk("ps2027-PV26"), standpunt: Some(gedeeld::camera::BLIJF.into()) })
        .unwrap();
}

#[test]
fn partij_uitgelicht_op_een_provincie_kleurt_de_kaart_op_de_sterkte_van_die_partij() {
    let mut p = Proef::ps();
    let sterkte = Kaartbeeld { modus: Kaartmodus::Partijsterkte, partij: Some("glpvda".into()), ..Default::default() };
    p.klaar(partij_uitgelicht("ps2027-PV26", "glpvda")).unwrap();
    // het Voorbeeld toont het al voor Toon
    assert_eq!(p.stand.kaartbeeld_voor_voorbeeld(), Some(sterkte.clone()));
    assert_eq!(p.stand.ether_kaartbeeld, None);
    p.doe(Opdracht::Toon { versie: None }).unwrap();
    assert_eq!(p.stand.ether_kaartbeeld, Some(sterkte));
    assert_eq!(p.stand.camera.standpunt, "kaart-PV26");

    // een los klaargezet Kaartbeeld gaat voor, net als een Stoelbeeld voor de Stoelen
    let binnen = Kaartbeeld { modus: Kaartmodus::Binnen, ..Default::default() };
    p.klaar(partij_uitgelicht("ps2027-PV26", "vvd")).unwrap();
    p.doe(Opdracht::ZetKaartbeeldKlaar { kaartbeeld: Some(binnen.clone()) }).unwrap();
    assert_eq!(p.stand.kaartbeeld_voor_voorbeeld(), Some(binnen.clone()));
    p.doe(Opdracht::Toon { versie: None }).unwrap();
    assert_eq!(p.stand.ether_kaartbeeld, Some(binnen.clone()));

    // in de Eerste Kamer blijft het Kaartbeeld wat het was
    p.toon(partij_uitgelicht("ek2027", "vvd"));
    assert_eq!(p.stand.ether_kaartbeeld, Some(binnen));
}

fn verloop(blokken: &[Inhoud]) -> Option<Vec<Verloopkolom>> {
    blokken.iter().find_map(|b| match b {
        Inhoud::Verloopgrafiek { kolommen, .. } => Some(kolommen.clone()),
        _ => None,
    })
}

fn kolom(jaar: &str, zetels: u16, nu: bool) -> Verloopkolom {
    Verloopkolom { jaar: jaar.into(), zetels, nu }
}

#[test]
fn de_verloopgrafiek_toont_de_laatste_drie_verkiezingen_via_voorgangers_plus_de_gekozen_set() {
    let mut p = Proef::ps();
    p.klaar(partij_uitgelicht("ps2027-PV26", "glpvda")).unwrap();
    let blokken = p.blokken();
    assert_eq!(
        verloop(&blokken),
        Some(vec![kolom("2015", 10, false), kolom("2019", 14, false), kolom("2023", 11, false), kolom("2027", 14, true)]),
        "2011 valt af; GL en PvdA samen"
    );
    let kleur = blokken.iter().find_map(|b| match b {
        Inhoud::Verloopgrafiek { partijkleur, .. } => Some(*partijkleur),
        _ => None,
    });
    assert_eq!(kleur, Some("#d0302b".parse().unwrap()));

    // ook in de Eerste Kamer, met de historische sets daar
    p.klaar(partij_uitgelicht("ek2027", "bbb")).unwrap();
    assert_eq!(verloop(&p.blokken()), Some(vec![kolom("2023", 16, false), kolom("2027", 12, true)]));
}

#[test]
fn zonder_historische_sets_of_uitgezet_is_de_verloopgrafiek_leeg() {
    let mut p = Proef::ps();
    p.klaar(partij_uitgelicht("ps2027-PV29", "bbb")).unwrap();
    assert_eq!(verloop(&p.blokken()), Some(vec![]), "Zeeland heeft geen historische sets");
    p.klaar(Graphic::PartijUitgelicht {
        set: "ps2027-PV26".into(),
        partij: "glpvda".into(),
        cijfers: None,
        zonder_verloopgrafiek: true,
    })
    .unwrap();
    assert_eq!(verloop(&p.blokken()), Some(vec![]));
}

#[test]
fn partij_uitgelicht_heeft_de_verloopgrafiek_standaard_linksonder() {
    let s = vast_sjabloon(PARTIJ_UITGELICHT).unwrap();
    let blok = s.blokken.iter().find(|b| matches!(b.soort, Bloksoort::Verloopgrafiek { .. })).expect("Verloopgrafiek");
    assert!(blok.plek.x < 400 && blok.plek.y > 600, "{:?}", blok.plek);
    assert!(blok.plek.y + blok.plek.hoogte as i32 <= 1080 - 40, "binnen de titelveilige rand");
    // de rest van het Sjabloon is zoals het was
    assert!(s.blokken.iter().any(|b| matches!(b.soort, Bloksoort::Tekst { bron: Tekstbron::Partijnaam, .. })));
}

#[test]
fn een_oude_partij_uitgelicht_zonder_veld_toont_de_verloopgrafiek() {
    let g: Graphic = serde_json::from_str(r#"{"sjabloon":"PartijUitgelicht","set":"s","partij":"p"}"#).unwrap();
    assert!(matches!(g, Graphic::PartijUitgelicht { zonder_verloopgrafiek: false, .. }));
    let json = serde_json::to_value(&g).unwrap();
    assert!(json.get("zonder_verloopgrafiek").is_none(), "{json}");
}

#[test]
fn een_eigen_sjabloon_kan_de_verloopgrafiek_gebruiken() {
    let mut p = Proef::ps();
    let mut s = vast_sjabloon(PARTIJ_UITGELICHT).unwrap();
    s.id = "eigen-verloop".into();
    s.naam = "Verloop".into();
    s.blokken.retain(|b| matches!(b.soort, Bloksoort::Verloopgrafiek { .. }));
    p.doe(Opdracht::ZetSjabloon { sjabloon: s }).unwrap();
    p.klaar(Graphic::Eigen {
        id: "eigen-verloop".into(),
        velden: Default::default(),
        set: Some("ps2027-PV26".into()),
        partij: Some("vvd".into()),
        cijfers: None,
    })
    .unwrap();
    assert_eq!(
        verloop(&p.blokken()),
        Some(vec![kolom("2015", 10, false), kolom("2019", 9, false), kolom("2023", 7, false), kolom("2027", 8, true)])
    );
    // een eigen Sjabloon met een set van een Provincie gaat ook naar de Kaart
    assert_eq!(p.stand.klaar.as_ref().unwrap().standpunt(), "kaart-PV26");
}

#[test]
fn het_kaartprofiel_kent_precies_de_vaste_kaart_standpunten() {
    let letters: Vec<&str> = gedeeld::kaart::standpunten().iter().map(|s| s.letter.as_str()).collect();
    assert_eq!(letters, gedeeld::camera::KAART_STANDPUNTEN);
    assert_eq!(CameraProfiel::Kaart.vaste_standpunten(), gedeeld::camera::KAART_STANDPUNTEN);
}

#[test]
fn de_zetelverdeling_en_de_kabinetsstand_weigeren_een_provincie() {
    // Provinciale Staten hebben geen eigen Zaal: een Provincie kleurt de Eerste Kamerzaal niet.
    let mut p = Proef::ps();
    let verdeling = |set: &str| Graphic::Zetelverdeling {
        set: set.into(),
        namen: true,
        zetels: true,
        indeling: Default::default(),
        cijfers: None,
        restzetel_voetnoot: false,
        kabinetsteller: false,
    };
    assert_eq!(p.klaar(verdeling("ps2027-PV26")), Err(Weigering::ZetelverdelingNietOpDeKaart));
    assert!(p.stand.klaar.is_none());
    p.klaar(verdeling("ek2027")).unwrap();

    p.doe(Opdracht::ZetKabinet { partijen: vec!["vvd".into()] }).unwrap();
    let stand = Graphic::Kabinetsstand { set: "ps2027-PV26".into(), cijfers: None };
    assert_eq!(p.klaar(stand), Err(Weigering::KabinetAlleenEersteKamer));
}

/// De plekken van de Blokken die echt iets tonen in de klaargezette Graphic.
fn zichtbare_plekken(p: &Proef) -> Vec<gedeeld::sjabloon::Plek> {
    let k = p.stand.klaar.as_ref().unwrap();
    let sjabloon = p.stand.sjabloon(&k.graphic.sjabloon_id()).unwrap();
    let cijfers = k.graphic.cijfers().unwrap();
    gedeeld::sjabloon::zichtbare_plekken(
        &sjabloon.vul_in_voor(&k.graphic.invulling(), &cijfers, &p.stand.stijl, &p.stand.zaalprofiel),
    )
}

#[test]
fn de_kaartlegenda_wijkt_niet_uit_voor_een_kabinetsteller_die_uit_staat() {
    let mut p = Proef::ps();
    p.klaar(zetelbalk("ps2027-PV26")).unwrap();
    let plek = gedeeld::kaartbeeld::legendaplek_bij_provincie(700, &zichtbare_plekken(&p)).unwrap();
    assert_eq!(plek.y, gedeeld::kaartbeeld::LEGENDA_BOVEN, "bovenin, niet over het label van de Provincie");
}

#[test]
fn bij_partij_uitgelicht_op_een_provincie_staat_de_legenda_naast_de_provincie() {
    let mut p = Proef::ps();
    p.klaar(partij_uitgelicht("ps2027-PV26", "glpvda")).unwrap();
    let plek = gedeeld::kaartbeeld::legendaplek_bij_provincie(700, &zichtbare_plekken(&p)).unwrap();
    // het vak van de Provincie loopt tot 64% van de beeldhoogte
    let [_, boven, _, hoogte] = gedeeld::kaart::VAK_PROVINCIE;
    assert!(plek.y as f32 >= (boven + hoogte) * 1080.0, "{plek:?}");
}

/// Het vaste Kaart-Standpunt van Utrecht en dat wat de server voor dit beeld rekent, en waar
/// Utrecht dan in beeld staat.
fn utrecht_in_beeld(stand: &Stand, voorbeeld: bool) -> (gedeeld::sjabloon::Plek, gedeeld::sjabloon::Plek) {
    let vast = stand.standpunt("kaart-PV26").unwrap().clone();
    let vrij = stand.vrij_kaartstandpunt(vast.clone(), voorbeeld);
    let in_beeld = |s: &gedeeld::camera::Camerastand| gedeeld::kaart::provincie_in_beeld(s, Onderdeel::PV26).unwrap();
    (in_beeld(&vast.stand), in_beeld(&vrij.stand))
}

#[test]
fn partij_uitgelicht_op_een_provincie_staat_vrij_van_de_blokken_bovenin() {
    let mut p = Proef::ps();
    // de standaard-Stijl: de naam van de Partij en de set staan bovenin
    p.toon(partij_uitgelicht("ps2027-PV26", "glpvda"));
    let bezet = p.stand.bezet_bij_provincie(false, Onderdeel::PV26);
    let (vast, vrij) = utrecht_in_beeld(&p.stand, false);
    assert!(bezet.iter().any(|b| vast.raakt(b, 0)), "het vaste Standpunt ligt onder de naam: {vast:?}");
    for b in &bezet {
        assert!(!vrij.raakt(b, 0), "{vrij:?} raakt {b:?}");
    }
    assert!(vrij.y >= 0 && vrij.onder() <= 1080, "{vrij:?}");

    // een Stijl met grotere Plekken (zoals NvdD): een naambalk van 1300 bij 212 bovenin
    let mut sjabloon = vast_sjabloon(PARTIJ_UITGELICHT).unwrap();
    let naambalk: gedeeld::sjabloon::Blok = serde_json::from_str(
        r#"{"plek": {"x": 96, "y": 54, "breedte": 1300, "hoogte": 212},
            "soort": {"blok": "Vlak", "hoek": 0, "dekking": 93, "verloop": null, "draaiing": 0, "rand": null, "om_tekst": null},
            "kleur": {"Stijl": "Vlak"}, "animatie": {"erin": "OpenenVanuitLijn", "eruit": "SluitenNaarLijn", "start_na_ms": 0}}"#,
    )
    .unwrap();
    sjabloon.blokken.insert(0, naambalk);
    p.doe(Opdracht::ZetSjabloon { sjabloon }).unwrap();
    p.klaar(partij_uitgelicht("ps2027-PV26", "glpvda")).unwrap();
    let bezet = p.stand.bezet_bij_provincie(true, Onderdeel::PV26);
    let balk = gedeeld::sjabloon::Plek { x: 96, y: 54, breedte: 1300, hoogte: 212 };
    assert!(bezet.contains(&balk), "{bezet:?}");
    let (vast, vrij) = utrecht_in_beeld(&p.stand, true);
    assert!(vast.raakt(&balk, 0), "het vaste Standpunt ligt onder de naambalk: {vast:?}");
    for b in &bezet {
        assert!(!vrij.raakt(b, 0), "{vrij:?} raakt {b:?}");
    }
}

#[test]
fn een_legenda_bovenin_telt_ook_als_bezet() {
    let mut p = Proef::ps();
    p.toon(zetelbalk("ps2027-PV26"));
    p.doe(Opdracht::ZetKaartbeeldDirect { kaartbeeld: Some(Kaartbeeld::default()) }).unwrap();
    let bezet = p.stand.bezet_bij_provincie(false, Onderdeel::PV26);
    let legenda = bezet.iter().find(|b| b.y == gedeeld::kaartbeeld::LEGENDA_BOVEN).expect("legenda bovenin");
    let (_, vrij) = utrecht_in_beeld(&p.stand, false);
    assert!(!vrij.raakt(legenda, 0), "{vrij:?} onder de legenda {legenda:?}");
    // zonder Graphic en Kaartbeeld geldt het vaste Standpunt
    p.doe(Opdracht::AllesUit).unwrap();
    assert!(p.stand.bezet_bij_provincie(false, Onderdeel::PV26).is_empty());
    let (vast, vrij) = utrecht_in_beeld(&p.stand, false);
    assert_eq!(vast, vrij);
}

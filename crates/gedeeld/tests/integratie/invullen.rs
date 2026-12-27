//! Van wat de Regie stuurt tot wat er getekend wordt: elke Opdracht die een Graphic klaarzet of
//! bewaart, controleert en vult haar op dezelfde manier in. Alle cijfers zijn voorbeeldgegevens.

use gedeeld::cijfers::{CijferWeigering, Invoer};
use gedeeld::persoonskaart::Wie;
use gedeeld::sjabloon::{Achtergrond, IngevuldBlok, Inhoud, Sjabloon, ZETELBALK, vast_sjabloon};
use gedeeld::{Conceptvraag, Graphic, Herkomst, Opdracht, Stand, Uitzendmodus, Weigering};

struct Proef(Stand, u64);

impl Proef {
    fn leeg(modus: Uitzendmodus) -> Proef {
        let mut p = Proef(Stand::default(), 0);
        if modus != p.0.uitzendmodus {
            p.doe(Opdracht::ZetUitzendmodus { modus }).unwrap();
        }
        p
    }

    /// Provinciale Staten met Utrecht (PV26) en de Eerste Kamer, zonder Kabinet.
    fn ps() -> Proef {
        let mut p = Proef::leeg(Uitzendmodus::ProvincialeStaten);
        let invoer = Invoer::uit_json(
            r##"{
            "partijen": [
                {"sleutel":"bbb","naam":"BBB","kort":"BBB","kleur":"#94c11f","doet_mee_in":["PV26","EersteKamer"]},
                {"sleutel":"vvd","naam":"VVD","kort":"VVD","kleur":"#1f3c88","doet_mee_in":["PV26","EersteKamer"]}
            ],
            "sets": [
                {"id":"utrecht-2023","onderdeel":"PV26","jaar":2023,"historisch":true,"soort":"uitslag","label":"Utrecht 2023","zetels":{"bbb":9,"vvd":7}},
                {"id":"utrecht","onderdeel":"PV26","jaar":2027,"soort":"prognose","label":"Utrecht","zetels":{"bbb":6,"vvd":8}},
                {"id":"ek","onderdeel":"EersteKamer","jaar":2027,"soort":"prognose","label":"Eerste Kamer","zetels":{"bbb":12,"vvd":11}}
            ]}"##,
        );
        p.doe(Opdracht::LeesInvoer { bestand: "proef.json".into(), ontvangen: "nu".into(), invoer }).unwrap();
        p
    }

    fn doe(&mut self, o: Opdracht) -> Result<(), Weigering> {
        self.1 += 1;
        self.0.voer_uit(&o, &Herkomst { door: "Regie", volgnummer: self.1, tijd_ms: 1000 })
    }
}

fn titel(kop: &str) -> Graphic {
    Graphic::Titelkaart { kop: kop.into(), regel: String::new() }
}

/// Een Graphic zoals het dashboard haar stuurt: zonder cijfers.
fn graphic(json: serde_json::Value) -> Graphic {
    serde_json::from_value(json).unwrap()
}

fn staven(set: &str) -> Graphic {
    graphic(serde_json::json!({"sjabloon": "UitslagPerPartij", "set": set}))
}

fn eigen() -> Graphic {
    graphic(serde_json::json!({"sjabloon": "Eigen", "id": "eigen-weg", "set": "bestaat-niet"}))
}

/// Alle Opdrachten die een Graphic van de Regie aannemen, met waar zij terechtkomt.
type Uitkomst = fn(&Stand) -> Graphic;
fn ingangen(graphic: &Graphic, standpunt: Option<&str>) -> Vec<(Opdracht, Uitkomst)> {
    let klaar: Uitkomst = |s| s.klaar.as_ref().unwrap().graphic.clone();
    let preset: Uitkomst = |s| s.presets.last().unwrap().graphic.clone();
    let (g, l) = (graphic.clone(), standpunt.map(String::from));
    vec![
        (Opdracht::ZetKlaar { graphic: g.clone(), standpunt: l.clone() }, klaar),
        (Opdracht::WijzigKlaar { id: 100, graphic: g.clone(), standpunt: l.clone() }, klaar),
        (Opdracht::BewaarPreset { graphic: g.clone(), standpunt: l.clone() }, preset),
        (
            Opdracht::BewaarPresetUitgebreid {
                naam: None,
                graphic: Some(g.clone()),
                standpunt: l.clone(),
                stoelbeeld: None,
                kaartbeeld: None,
                ar: None,
                nieuwste_cijfers: false,
                overgang: None,
                overvloei_ms: None,
            },
            preset,
        ),
        (
            Opdracht::BewerkPreset {
                nummer: 1,
                naam: None,
                graphic: Some(g),
                zonder_graphic: false,
                standpunt: l,
                stoelbeeld: None,
                kaartbeeld: None,
                ar: None,
                nieuwste_cijfers: false,
                overgang: None,
                overvloei_ms: None,
            },
            preset,
        ),
    ]
}

/// Er staat een Graphic klaar (id 100) en er is een Preset 1, zodat elke ingang iets te wijzigen heeft.
fn met_klaar_en_preset() -> Proef {
    let mut p = Proef::ps();
    p.doe(Opdracht::BewaarPreset { graphic: titel("Preset"), standpunt: None }).unwrap();
    p.1 = 99;
    p.doe(Opdracht::ZetKlaar { graphic: titel("Klaar"), standpunt: None }).unwrap();
    p
}

#[test]
fn elke_ingang_vult_dezelfde_cijfers_in() {
    let basis = met_klaar_en_preset();
    for g in [staven("utrecht"), graphic(serde_json::json!({"sjabloon": "PartijUitgelicht", "set": "ek", "partij": "vvd"}))] {
        let mut uit = Vec::new();
        for (opdracht, uitkomst) in ingangen(&g, None) {
            let mut p = Proef(basis.0.clone(), basis.1);
            p.doe(opdracht).unwrap();
            uit.push(uitkomst(&p.0));
        }
        let mut p = Proef(basis.0.clone(), basis.1);
        p.doe(Opdracht::KiesGraphic { graphic: g }).unwrap();
        uit.push(p.0.klaar.unwrap().graphic);
        assert!(uit[0].cijfers().is_some());
        assert!(uit.iter().all(|g| *g == uit[0]), "{uit:?}");
    }
}

/// Bij twee fouten tegelijk noemt elke ingang dezelfde. Pas na het invullen is bekend dat een set van
/// een Provincie is, en dus welke Standpunten passen.
#[test]
fn elke_ingang_weigert_in_dezelfde_volgorde() {
    let basis = met_klaar_en_preset();
    let onbekend_standpunt = Weigering::OnbekendStandpunt("P".into());
    let gevallen = [
        (titel(""), Some("P"), Weigering::KopLeeg),
        (eigen(), Some("P"), Weigering::OnbekendSjabloon("eigen-weg".into())),
        (staven("bestaat-niet"), Some("P"), onbekend_standpunt.clone()),
        (staven("bestaat-niet"), Some("coalitie-grens"), CijferWeigering::OnbekendeSet("bestaat-niet".into()).into()),
    ];
    for (g, standpunt, verwacht) in gevallen {
        for (opdracht, _) in ingangen(&g, standpunt) {
            let mut p = Proef(basis.0.clone(), basis.1);
            // een Preset met meer lagen controleert zijn Standpunt vóór de Graphic: dat kan ook een eigen laag zijn
            let eerst_standpunt = matches!(opdracht, Opdracht::BewaarPresetUitgebreid { .. } | Opdracht::BewerkPreset { .. });
            let verwacht = if eerst_standpunt && standpunt == Some("P") { &onbekend_standpunt } else { &verwacht };
            assert_eq!(p.doe(opdracht.clone()).as_ref(), Err(verwacht), "{opdracht:?}");
            assert!(p.0 == basis.0, "een weigering verandert niets: {opdracht:?}");
        }
    }
    // A staat in de Zaal en past bij de Eerste Kamer, maar niet bij een Provincie op de Kaart
    for (opdracht, _) in ingangen(&staven("utrecht"), Some("A")) {
        let mut p = Proef(basis.0.clone(), basis.1);
        assert!(matches!(p.doe(opdracht.clone()), Err(Weigering::StandpuntPastNiet { .. })), "{opdracht:?}");
    }
    for (opdracht, _) in ingangen(&staven("ek"), Some("G")) {
        Proef(basis.0.clone(), basis.1).doe(opdracht).unwrap();
    }
}

#[test]
fn wijzig_klaar_weigert_eerst_de_graphic_en_dan_pas_dat_er_iets_anders_klaarstaat() {
    let mut p = Proef::ps();
    let wijzig = |graphic| Opdracht::WijzigKlaar { id: 5, graphic, standpunt: None };
    assert_eq!(p.doe(wijzig(titel(""))), Err(Weigering::KopLeeg));
    assert_eq!(p.doe(wijzig(titel("Goed"))), Err(Weigering::NietsKlaar));
}

/// Terug in beeld laat zien wat er stond: de cijfers van toen, en niets wordt opnieuw ingevuld.
#[test]
fn terug_in_beeld_vult_niets_in() {
    let mut p = Proef::ps();
    let leeg = staven("ek");
    p.doe(Opdracht::TerugInBeeld { graphic: leeg.clone(), standpunt: None }).unwrap();
    assert_eq!(p.0.ether.as_ref().unwrap().graphic, leeg);
    p.doe(Opdracht::UitBeeld).unwrap();
    p.doe(Opdracht::TerugInBeeld { graphic: persoon("weg"), standpunt: None }).unwrap();
}

fn persoon(id: &str) -> Graphic {
    Graphic::Persoonskaart { wie: Wie::Eigen { id: id.into() }, regel: String::new(), extra: Default::default(), gegevens: None }
}

fn teksten(blokken: &[IngevuldBlok]) -> Vec<&str> {
    blokken
        .iter()
        .filter_map(|b| match &b.inhoud {
            Inhoud::Tekst { tekst, .. } => Some(tekst.as_str()),
            _ => None,
        })
        .collect()
}

/// Het Conceptbeeld is wat er na Zet klaar in het Voorbeeld staat, of dezelfde weigering.
#[test]
fn het_conceptbeeld_is_wat_er_na_zet_klaar_staat() {
    let mut p = Proef::ps();
    let noor = serde_json::from_value(serde_json::json!({"id": "", "naam": "Noor de Boer"})).unwrap();
    p.doe(Opdracht::BewaarPersoon { persoon: noor }).unwrap();
    let noor = persoon(&p.0.personen[0].id);
    let gevallen = [
        (titel("Goedenavond"), true),
        (noor.clone(), true),
        (staven("utrecht"), true),
        (staven("ek"), true),
        (graphic(serde_json::json!({"sjabloon": "WinstEnVerlies", "set": "utrecht", "vergelijk_met": "utrecht-2023"})), true),
        (graphic(serde_json::json!({"sjabloon": "Duiding", "soort": "Provinciegewicht"})), true),
        (graphic(serde_json::json!({"sjabloon": "Coalitie", "set": "ek", "partijen": ["vvd"]})), true),
        (titel(""), false),
        (persoon("weg"), false),
        (staven("bestaat-niet"), false),
        (staven("doorrekening"), false),
        (eigen(), false),
        (graphic(serde_json::json!({"sjabloon": "Kabinetsstand", "set": "ek"})), false),
        (graphic(serde_json::json!({"sjabloon": "Zetelverdeling", "set": "utrecht", "namen": true, "zetels": true})), false),
    ];
    for (g, kan) in gevallen {
        let voor = p.0.clone();
        let vraag = Conceptvraag { graphic: Some(g.clone()), ..Default::default() };
        let concept = p.0.conceptbeeld(&vraag, 1000).map(|c| c.blokken);
        assert!(p.0 == voor, "het Conceptbeeld raakt de Stand niet");
        let mut na = Proef(voor, p.1);
        let klaar = na
            .doe(Opdracht::ZetKlaar { graphic: g.clone(), standpunt: None })
            .map(|()| na.0.vertoning(true).unwrap().unwrap().met_achtergrond().blokken(&na.0.zaalprofiel));
        assert_eq!(concept, klaar, "{g:?}");
        assert_eq!(concept.is_ok(), kan, "{g:?}: {:?}", concept.err());
    }
    let vraag = Conceptvraag { graphic: Some(noor), ..Default::default() };
    assert!(teksten(&p.0.conceptbeeld(&vraag, 1000).unwrap().blokken).contains(&"Noor de Boer"));
}

#[test]
fn het_conceptbeeld_toont_een_sjabloon_en_stijl_die_nog_niet_bewaard_zijn() {
    let mut p = Proef::ps();
    let mut stijl = p.0.stijl.clone();
    stijl.kleuren.vlak = "#123456".parse().unwrap();
    let mut sjabloon = vast_sjabloon("titelkaart").unwrap();
    sjabloon.id = "eigen-weg".into();
    sjabloon.achtergrond = Achtergrond::ZaalDonker;
    let g = graphic(serde_json::json!({"sjabloon": "Eigen", "id": "eigen-weg", "velden": {"kop": "Opkomst"}}));
    let vraag = Conceptvraag { graphic: Some(g.clone()), sjabloon: Some(sjabloon.clone()), stijl: Some(stijl.clone()), stoelbeeld: None };
    let concept = p.0.conceptbeeld(&vraag, 1000).unwrap();
    assert!(teksten(&concept.blokken).contains(&"Opkomst"));
    assert_eq!(concept.blokken.len(), sjabloon.blokken.len() + 1, "de achtergrond telt mee");

    p.doe(Opdracht::ZetSjabloon { sjabloon }).unwrap();
    p.doe(Opdracht::ZetStijl { stijl }).unwrap();
    p.doe(Opdracht::ZetKlaar { graphic: g, standpunt: None }).unwrap();
    let na = p.0.vertoning(true).unwrap().unwrap().met_achtergrond();
    assert_eq!(concept.blokken, na.blokken(&p.0.zaalprofiel));
}

#[test]
fn het_conceptbeeld_van_een_los_sjabloon_volgt_de_zaal_van_de_uitzendmodus() {
    for (modus, zetels) in [
        (Uitzendmodus::ProvincialeStaten, "75 zetels · meerderheid 38"),
        (Uitzendmodus::TweedeKamer, "150 zetels · meerderheid 76"),
    ] {
        let vraag = Conceptvraag { sjabloon: vast_sjabloon(ZETELBALK), ..Default::default() };
        let concept = Proef::leeg(modus).0.conceptbeeld(&vraag, 1000).unwrap();
        assert!(teksten(&concept.blokken).contains(&zetels), "{:?}", teksten(&concept.blokken));
    }
}

/// De Ether houdt de vorm van het moment van Toon, het Voorbeeld toont de nieuwste.
#[test]
fn een_vertoning_hoort_bij_de_stijl_en_het_sjabloon_van_haar_kant() {
    let mut p = Proef::ps();
    assert_eq!((p.0.vertoning(true), p.0.vertoning(false)), (Ok(None), Ok(None)));
    p.doe(Opdracht::ZetKlaar { graphic: titel("Goedenavond"), standpunt: None }).unwrap();
    p.doe(Opdracht::Toon { versie: None }).unwrap();
    let (toon, oude_stijl) = (p.1, p.0.stijl.clone());

    let mut stijl = oude_stijl.clone();
    stijl.kleuren.vlak = "#123456".parse().unwrap();
    p.doe(Opdracht::ZetStijl { stijl: stijl.clone() }).unwrap();
    let oud_sjabloon = vast_sjabloon("titelkaart").unwrap();
    let sjabloon = Sjabloon { achtergrond: Achtergrond::ZaalDonker, ..oud_sjabloon.clone() };
    p.doe(Opdracht::ZetSjabloon { sjabloon: sjabloon.clone() }).unwrap();

    let ether = p.0.vertoning(false).unwrap().unwrap();
    assert_eq!((ether.toon, ether.versie, ether.stijl), (toon, toon - 1, &oude_stijl));
    assert_eq!(*ether.sjabloon, oud_sjabloon);
    let klaar = p.0.vertoning(true).unwrap().unwrap();
    assert_eq!((klaar.toon, klaar.versie, klaar.stijl), (0, p.1, &stijl));
    assert_eq!(*klaar.sjabloon, sjabloon);
}

#[test]
fn een_verdwenen_sjabloon_is_een_weigering_en_geeft_geen_blokken() {
    let mut p = Proef::ps();
    p.doe(Opdracht::ZetKlaar { graphic: titel("Weg"), standpunt: None }).unwrap();
    p.0.klaar.as_mut().unwrap().graphic = eigen();
    assert_eq!(p.0.vertoning(true), Err(Weigering::OnbekendSjabloon("eigen-weg".into())));
    assert!(p.0.blokken_in_beeld(true, &p.0.zaalprofiel).is_empty());
}

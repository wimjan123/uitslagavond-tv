//! De Kaart als tweede 3D-wereld naast de Zaal (#67, ADR 0005): de vaste Kaart-Standpunten, de
//! wereldwissel bij Toon en de laag Kaartbeeld naast Stoelbeeld.

use gedeeld::camera::{Camerastand, OvergangSoort};
use gedeeld::kaart::{self, Wereld, NEDERLAND, NEDERLAND_PANEEL, WERELDWISSEL_OVERVLOEI_MS};
use gedeeld::stoelbeeld::{Stoelbeeld, Stoelbron};
use gedeeld::{Graphic, Herkomst, Kaartbeeld, Kaartmodus, Kleur, Opdracht, Stand, Uitzendmodus, Weigering};

struct Proef {
    stand: Stand,
    volgnummer: u64,
}

impl Proef {
    /// Een Stand in Provinciale Staten met de camera op Standpunt A in de Zaal.
    fn ps() -> Self {
        let mut p = Proef { stand: Stand::default(), volgnummer: 0 };
        p.doe(Opdracht::ZetUitzendmodus { modus: Uitzendmodus::ProvincialeStaten }).unwrap();
        p
    }

    fn doe(&mut self, o: Opdracht) -> Result<(), Weigering> {
        self.volgnummer += 1;
        let h = Herkomst { door: "Regie", volgnummer: self.volgnummer, tijd_ms: self.volgnummer * 1000 };
        self.stand.voer_uit(&o, &h)
    }

    fn toon_camera(&mut self, letter: &str) {
        self.doe(Opdracht::ZetCameraKlaar { letter: Some(letter.into()) }).unwrap();
        self.doe(Opdracht::Toon { versie: None }).unwrap();
    }

    fn stoelbeeld(&mut self) {
        let kleuren = vec![Kleur { r: 200, g: 10, b: 10 }; self.stand.zaalprofiel.stoelaantal];
        self.doe(Opdracht::ZetStoelbeeldDirect {
            stoelbeeld: Stoelbeeld { bron: Stoelbron::Los { kleuren }, overgang: None, kleurkracht: None, label: None },
        })
        .unwrap();
    }
}

fn binnen() -> Kaartbeeld {
    Kaartbeeld { modus: Kaartmodus::Binnen, label: Some("Binnen".into()), ..Default::default() }
}

#[test]
fn in_provinciale_staten_staan_de_veertien_kaart_standpunten_na_de_vaste_van_de_zaal() {
    let p = Proef::ps();
    let kaart: Vec<_> = p.stand.standpunten.iter().filter(|s| s.wereld == Wereld::Kaart).collect();
    assert_eq!(kaart.len(), 14);
    assert_eq!(kaart[0].letter, NEDERLAND);
    assert_eq!(kaart[1].letter, NEDERLAND_PANEEL);
    assert_eq!(p.stand.standpunt("kaart-PV26").unwrap().naam, "Utrecht");
    // de Zaal-Standpunten blijven vooraan en houden hun toets; Kaart-Standpunten hebben er geen
    let eerste_kaart = p.stand.standpunten.iter().position(|s| s.wereld == Wereld::Kaart).unwrap();
    assert!(p.stand.standpunten[..eerste_kaart].iter().all(|s| s.vast && s.wereld == Wereld::Zaal));
    assert!(kaart.iter().all(|s| s.toets().is_none()));
    // in de Tweede Kamer is er geen Kaart
    let tk = Stand::default();
    assert!(tk.standpunten.iter().all(|s| s.wereld == Wereld::Zaal));
}

#[test]
fn een_ronde_tweede_kamer_en_terug_geeft_dezelfde_kaart_standpunten_zonder_dubbelen() {
    let mut p = Proef::ps();
    let voor = p.stand.standpunten.clone();
    p.doe(Opdracht::ZetUitzendmodus { modus: Uitzendmodus::TweedeKamer }).unwrap();
    assert!(p.stand.standpunten.iter().all(|s| s.wereld == Wereld::Zaal));
    p.doe(Opdracht::ZetUitzendmodus { modus: Uitzendmodus::ProvincialeStaten }).unwrap();
    assert_eq!(p.stand.standpunten, voor);
    // en na opslaan en opnieuw laden ook
    let mut geladen: Stand = serde_json::from_value(serde_json::to_value(&p.stand).unwrap()).unwrap();
    geladen.gebruik_zaalprofiel(p.stand.zaalprofiel.clone());
    assert_eq!(geladen.standpunten.iter().filter(|s| s.wereld == Wereld::Kaart).count(), 14);
}

#[test]
fn toon_van_zaal_naar_kaart_op_bewegen_vloeit_automatisch_over() {
    let mut p = Proef::ps();
    assert_eq!(p.stand.camera.overgang, None, "de transportbalk staat op Bewegen");
    p.toon_camera(NEDERLAND);
    let c = &p.stand.camera;
    assert_eq!(c.standpunt, NEDERLAND);
    assert!(c.knip, "tussen twee werelden beweegt de camera niet");
    assert_eq!(c.overvloei_sinds, p.volgnummer, "Toon vloeit over");
    assert_eq!(c.overvloei_nu_ms, Some(WERELDWISSEL_OVERVLOEI_MS));
    assert_eq!(c.wereldwissel_sinds, p.volgnummer, "het dashboard kan de automatische Fade melden");

    // binnen de Kaart beweegt de camera gewoon
    p.toon_camera("kaart-PV26");
    let c = &p.stand.camera;
    assert!(!c.knip);
    assert!(c.overvloei_sinds < p.volgnummer);

    // en terug naar de Zaal vloeit hij weer over
    p.doe(Opdracht::ZetOvergang { overgang: Some(OvergangSoort::Bewegen), overvloei_ms: None }).unwrap();
    p.toon_camera("A");
    assert!(p.stand.camera.knip);
    assert_eq!(p.stand.camera.overvloei_sinds, p.volgnummer);
}

#[test]
fn knippen_blijft_knippen_en_een_gekozen_fade_houdt_zijn_eigen_duur() {
    let mut p = Proef::ps();
    p.doe(Opdracht::ZetOvergang { overgang: Some(OvergangSoort::Knippen), overvloei_ms: None }).unwrap();
    p.toon_camera(NEDERLAND);
    assert!(p.stand.camera.knip);
    assert_eq!(p.stand.camera.overvloei_sinds, 0, "Knippen is geen Fade");
    assert_eq!(p.stand.camera.wereldwissel_sinds, 0);

    p.doe(Opdracht::ZetOvergang { overgang: Some(OvergangSoort::Overvloeien), overvloei_ms: Some(1200) }).unwrap();
    p.toon_camera("A");
    assert_eq!(p.stand.camera.overvloei_sinds, p.volgnummer);
    assert_eq!(p.stand.camera.overvloei_nu_ms, None, "de Fade van de Regie duurt overvloei_ms");
    assert_eq!(p.stand.camera.overvloei_ms, 1200);
    assert_eq!(p.stand.camera.wereldwissel_sinds, 0);
}

#[test]
fn ook_direct_een_kaart_standpunt_kiezen_vloeit_over_vanuit_de_zaal() {
    let mut p = Proef::ps();
    p.doe(Opdracht::KiesStandpunt { letter: "kaart-PV20".into(), knip: false }).unwrap();
    assert!(p.stand.camera.knip);
    assert_eq!(p.stand.camera.overvloei_sinds, p.volgnummer);
    // Shift (knip) knipt
    p.doe(Opdracht::KiesStandpunt { letter: "A".into(), knip: true }).unwrap();
    assert!(p.stand.camera.overvloei_sinds < p.volgnummer);
}

#[test]
fn kaartbeeld_staat_los_klaar_en_gaat_met_toon_de_ether_in() {
    let mut p = Proef::ps();
    p.doe(Opdracht::ZetKaartbeeldKlaar { kaartbeeld: Some(binnen()) }).unwrap();
    assert_eq!(p.stand.klaar_kaartbeeld, Some(binnen()));
    assert_eq!(p.stand.ether_kaartbeeld, None);
    p.doe(Opdracht::Toon { versie: None }).unwrap();
    assert_eq!(p.stand.ether_kaartbeeld, Some(binnen()));
    assert_eq!(p.stand.klaar_kaartbeeld, None);
    assert_eq!(p.doe(Opdracht::Toon { versie: None }), Err(Weigering::NietsKlaar));

    p.doe(Opdracht::ZetKaartbeeldKlaar { kaartbeeld: Some(Kaartbeeld::default()) }).unwrap();
    p.doe(Opdracht::WisKlaar).unwrap();
    assert_eq!(p.stand.klaar_kaartbeeld, None);

    p.doe(Opdracht::ZetKaartbeeldDirect { kaartbeeld: None }).unwrap();
    assert_eq!(p.stand.ether_kaartbeeld, None);
}

#[test]
fn stoelbeeld_en_kaartbeeld_blijven_bewaard_bij_een_wereldwissel_en_kleur_uit_raakt_alleen_de_stoelen() {
    let mut p = Proef::ps();
    p.stoelbeeld();
    p.doe(Opdracht::ZetKaartbeeldDirect { kaartbeeld: Some(binnen()) }).unwrap();
    let stoelen = p.stand.stoelkleuren.clone();
    assert!(!stoelen.is_empty());

    p.toon_camera("kaart-PV27");
    p.toon_camera("A");
    p.toon_camera(NEDERLAND);
    assert_eq!(p.stand.stoelkleuren, stoelen, "het Stoelbeeld blijft");
    assert!(p.stand.ether_stoelbeeld.is_some());
    assert_eq!(p.stand.ether_kaartbeeld, Some(binnen()), "het Kaartbeeld blijft");

    p.doe(Opdracht::KleurUit).unwrap();
    assert!(p.stand.stoelkleuren.is_empty());
    assert!(p.stand.ether_stoelbeeld.is_none());
    assert_eq!(p.stand.ether_kaartbeeld, Some(binnen()), "Kleur uit raakt het Kaartbeeld niet");
}

#[test]
fn een_preset_bewaart_en_zet_een_kaartbeeld_klaar() {
    let mut p = Proef::ps();
    p.doe(Opdracht::BewaarPresetUitgebreid {
        naam: Some("Utrecht binnen".into()),
        graphic: None,
        standpunt: Some("kaart-PV26".into()),
        stoelbeeld: None,
        kaartbeeld: Some(binnen()),
        ar: None,
        nieuwste_cijfers: false,
        overgang: None,
        overvloei_ms: None,
    })
    .unwrap();
    assert_eq!(p.stand.presets[0].kaartbeeld, Some(binnen()));
    p.doe(Opdracht::ZetPresetKlaar { nummer: 1 }).unwrap();
    assert_eq!(p.stand.klaar_kaartbeeld, Some(binnen()));
    assert_eq!(p.stand.camera.klaar_standpunt.as_deref(), Some("kaart-PV26"));
    p.doe(Opdracht::Toon { versie: None }).unwrap();
    assert_eq!(p.stand.ether_kaartbeeld, Some(binnen()));
    assert_eq!(p.stand.camera.standpunt, "kaart-PV26");

    // alleen een Kaartbeeld is ook een Preset
    p.doe(Opdracht::BewaarPresetUitgebreid {
        naam: None,
        graphic: None,
        standpunt: None,
        stoelbeeld: None,
        kaartbeeld: Some(Kaartbeeld::default()),
        ar: None,
        nieuwste_cijfers: false,
        overgang: None,
        overvloei_ms: None,
    })
    .unwrap();
    assert_eq!(p.stand.presets.len(), 2);

    // een Preset met Graphic zonder Kaartbeeld haalt een klaargezet Kaartbeeld weg
    p.doe(Opdracht::ZetKaartbeeldKlaar { kaartbeeld: Some(binnen()) }).unwrap();
    p.doe(Opdracht::BewaarPreset {
        graphic: Graphic::Titelkaart { kop: "Welkom".into(), regel: String::new() },
        standpunt: None,
    })
    .unwrap();
    p.doe(Opdracht::ZetPresetKlaar { nummer: 3 }).unwrap();
    assert_eq!(p.stand.klaar_kaartbeeld, None);
}

#[test]
fn een_eigen_standpunt_op_de_kaart_hoort_bij_de_kaart_en_vaste_kaart_standpunten_zijn_niet_te_verplaatsen() {
    let mut p = Proef::ps();
    p.toon_camera("kaart-PV22");
    let stand = Camerastand::uit_graden([10.0, 300.0, 200.0], -12.0, -46.0, 28.0);
    p.doe(Opdracht::BewaarStandpunt { naam: "Drenthe dichtbij".into(), stand: Some(stand) }).unwrap();
    let eigen = p.stand.standpunten.last().unwrap();
    assert_eq!(eigen.wereld, Wereld::Kaart);
    assert_eq!(eigen.provincie, Some(gedeeld::onderdeel::Onderdeel::PV22));
    assert!((eigen.overgang.duur() - kaart::ZOOM_S).abs() < 1e-6);

    assert_eq!(
        p.doe(Opdracht::OverschrijfStandpunt { letter: NEDERLAND.into(), stand: Some(stand) }),
        Err(Weigering::VastStandpunt(NEDERLAND.into()))
    );
}

#[test]
fn een_kaartbeeld_in_de_ether_blokkeert_de_uitzendmodus_tot_alles_uit() {
    let mut p = Proef::ps();
    p.doe(Opdracht::ZetKaartbeeldKlaar { kaartbeeld: Some(binnen()) }).unwrap();
    p.doe(Opdracht::ZetKaartbeeldDirect { kaartbeeld: Some(binnen()) }).unwrap();
    assert!(!p.stand.ether_is_leeg());
    assert_eq!(
        p.doe(Opdracht::ZetUitzendmodus { modus: Uitzendmodus::TweedeKamer }),
        Err(Weigering::UitzendmodusEtherNietLeeg),
    );
    assert_eq!(p.stand.uitzendmodus, Uitzendmodus::ProvincialeStaten);

    // Kleur uit laat het Kaartbeeld staan; Alles uit (Take out van alles) haalt het weg
    p.doe(Opdracht::AllesUit).unwrap();
    assert_eq!(p.stand.ether_kaartbeeld, None);
    assert!(p.stand.ether_is_leeg());
    p.doe(Opdracht::ZetUitzendmodus { modus: Uitzendmodus::TweedeKamer }).unwrap();
    assert_eq!(p.stand.klaar_kaartbeeld, None, "de wissel wist ook wat klaarstond");
    assert_eq!(p.stand.ether_kaartbeeld, None);
}

#[test]
fn alleen_een_kaartbeeld_in_de_ether_is_genoeg_voor_alles_uit() {
    let mut p = Proef::ps();
    assert_eq!(p.doe(Opdracht::AllesUit), Err(Weigering::NietsInBeeld));
    p.doe(Opdracht::ZetKaartbeeldDirect { kaartbeeld: Some(binnen()) }).unwrap();
    p.doe(Opdracht::AllesUit).unwrap();
    assert_eq!(p.stand.ether_kaartbeeld, None);
}

fn partijen() -> Vec<gedeeld::cijfers::Partij> {
    ["bbb", "gl"]
        .map(|s| gedeeld::cijfers::Partij { sleutel: s.into(), naam: s.into(), kort: s.into(), kleur: "#94c11f".into(), ..Default::default() })
        .into()
}

#[test]
fn partijsterkte_en_winst_en_verlies_vragen_een_bekende_partij() {
    let mut p = Proef::ps();
    p.stand.cijfers.partijen = partijen();
    for modus in [Kaartmodus::Partijsterkte, Kaartmodus::WinstEnVerlies] {
        let zonder = Kaartbeeld { modus, ..Default::default() };
        assert_eq!(p.doe(Opdracht::ZetKaartbeeldKlaar { kaartbeeld: Some(zonder.clone()) }), Err(Weigering::KaartbeeldZonderPartij));
        assert_eq!(p.doe(Opdracht::ZetKaartbeeldDirect { kaartbeeld: Some(zonder.clone()) }), Err(Weigering::KaartbeeldZonderPartij));
        let onbekend = Kaartbeeld { partij: Some("xyz".into()), ..zonder.clone() };
        assert_eq!(
            p.doe(Opdracht::ZetKaartbeeldKlaar { kaartbeeld: Some(onbekend) }),
            Err(Weigering::KaartbeeldOnbekendePartij("xyz".into())),
        );
        assert_eq!(
            p.doe(Opdracht::BewaarPresetUitgebreid {
                naam: Some("Sterkte".into()),
                graphic: None,
                standpunt: None,
                stoelbeeld: None,
                kaartbeeld: Some(zonder.clone()),
                ar: None,
                nieuwste_cijfers: false,
                overgang: None,
                overvloei_ms: None,
            }),
            Err(Weigering::KaartbeeldZonderPartij),
        );
        let goed = Kaartbeeld { partij: Some("gl".into()), legenda: false, ..zonder };
        p.doe(Opdracht::ZetKaartbeeldKlaar { kaartbeeld: Some(goed.clone()) }).unwrap();
        p.doe(Opdracht::Toon { versie: None }).unwrap();
        assert_eq!(p.stand.ether_kaartbeeld, Some(goed));
    }
    // Grootste Partij en Binnen hebben geen Partij nodig
    p.doe(Opdracht::ZetKaartbeeldKlaar { kaartbeeld: Some(binnen()) }).unwrap();
}

#[test]
fn het_kaartbeeld_rekent_alle_vier_de_kleurmodi_uit_de_stand() {
    let mut p = Proef::ps();
    p.stand.cijfers.partijen = partijen();
    let mut set = gedeeld::cijfers::Cijferset {
        id: "ps2027-PV26".into(),
        onderdeel: gedeeld::onderdeel::Onderdeel::PV26,
        soort: gedeeld::cijfers::Soort::Uitslag,
        zetels: [("gl".to_string(), 12), ("bbb".to_string(), 8)].into(),
        ..Default::default()
    };
    set.gemeenten.insert("GM0344".into(), [("gl".to_string(), 10), ("bbb".to_string(), 30)].into());
    p.stand.cijfers.sets.push(set);
    for modus in Kaartmodus::ALLE {
        let kb = Kaartbeeld { modus, partij: Some("bbb".into()), vergelijk_jaar: Some(2023), ..Default::default() };
        let kk = kb.kleuren(&p.stand.cijfers, &p.stand.stijl.kaart);
        if modus == Kaartmodus::WinstEnVerlies {
            assert!(kk.provincies.is_empty(), "geen uitslag van 2023: neutraal");
            continue;
        }
        assert!(kk.provincies.contains_key(&gedeeld::onderdeel::Onderdeel::PV26), "{modus:?}");
        assert!(kk.gemeenten.contains_key("GM0344"), "{modus:?}");
        assert!(kb.legenda(&p.stand.cijfers, Some(gedeeld::onderdeel::Onderdeel::PV26), &p.stand.stijl.kaart).is_some(), "{modus:?}");
    }
}

#[test]
fn een_stand_zonder_wereld_is_de_zaal() {
    let json = r#"{"letter":"E1","naam":"Oud","vast":false,"stand":{"positie":[0,1,2],"draai":0,"helling":0,"beeldhoek":1}}"#;
    let s: gedeeld::camera::Standpunt = serde_json::from_str(json).unwrap();
    assert_eq!(s.wereld, Wereld::Zaal);
    assert_eq!(s.provincie, None);
}

#[test]
fn de_svg_kaart_heeft_de_twaalf_provincies_met_naam_pad_en_labelpunt_in_de_viewbox() {
    let svg = kaart::svgkaart();
    assert_eq!(svg.provincies.len(), 12);
    let [x, y, b, h] = svg.view_box;
    for p in &svg.provincies {
        assert!(p.pad.starts_with('M'), "{:?}", p.code);
        let [lx, ly] = p.labelpunt;
        assert!(lx > x && lx < x + b && ly > y && ly < y + h, "{:?} {:?}", p.code, p.labelpunt);
    }
    assert_eq!(svg.provincies[6].naam, "Utrecht");
    assert_eq!(svg.provincies[6].code, gedeeld::onderdeel::Onderdeel::PV26);
    // het labelpunt staat ook in de indeling, in RD
    assert_eq!(kaart::indeling().provincies[6].labelpunt[1], -svg.provincies[6].labelpunt[1]);
}

use gedeeld::{Graphic, Herkomst, Opdracht, Stand};

const HERKOMST: Herkomst<'static> = Herkomst { door: "Regie", volgnummer: 1, tijd_ms: 0 };

#[test]
fn uitzendmodus_wisselt_pas_als_ook_de_stoelkleuren_uit_zijn() {
    let mut stand = Stand::default();
    let wissel = || serde_json::from_str::<Opdracht>(
        r#"{"soort":"ZetUitzendmodus","modus":"ProvincialeStaten"}"#,
    ).expect("de modus is instelbaar via een Opdracht");

    stand.voer_uit(&Opdracht::ZetKlaar {
        graphic: Graphic::Titelkaart { kop: "Uitslagavond".into(), regel: String::new() },
        standpunt: None,
    }, &HERKOMST).unwrap();
    stand.voer_uit(&Opdracht::Toon { versie: None }, &HERKOMST).unwrap();
    let voor = stand.clone();
    assert!(stand.voer_uit(&wissel(), &HERKOMST).unwrap_err().to_string().contains("Ether"));
    assert_eq!(stand, voor);

    stand.voer_uit(&Opdracht::UitBeeld, &HERKOMST).unwrap();
    stand.voer_uit(&Opdracht::ZetStoelkleuren { kleuren: vec!["#cc0000".parse().unwrap(); 150] }, &HERKOMST).unwrap();
    assert!(stand.voer_uit(&wissel(), &HERKOMST).unwrap_err().to_string().contains("Ether"));
    stand.voer_uit(&Opdracht::KleurUit, &HERKOMST).unwrap();
    stand.voer_uit(&wissel(), &HERKOMST).unwrap();
    assert_eq!(stand.zaalprofiel.stoelaantal, 75);
    assert_eq!(stand.zaalprofiel.meerderheid, 38);
    assert!(stand.klaar.is_none());
    assert_eq!(serde_json::to_value(stand).unwrap()["uitzendmodus"], "ProvincialeStaten");
}

#[test]
fn beide_partijvolgordes_vullen_de_u_boog_tot_en_met_de_voorzitter() {
    use gedeeld::cijfers::Invoer;
    use gedeeld::Indeling;
    let mut stand = Stand::default();
    let mut doe = |opdracht| stand.voer_uit(&opdracht, &HERKOMST).unwrap();
    doe(Opdracht::ZetUitzendmodus { modus: gedeeld::Uitzendmodus::ProvincialeStaten });
    doe(Opdracht::LeesInvoer {
        bestand: "voorbeeld.json".into(),
        ontvangen: "nu".into(),
        invoer: Invoer::uit_json(r##"{
          "partijen": [
            {"sleutel":"a","naam":"Partij A","kort":"A","kleur":"#cc0000"},
            {"sleutel":"b","naam":"Partij B","kort":"B","kleur":"#0044cc"},
            {"sleutel":"c","naam":"Partij C","kort":"C","kleur":"#00cc00"}
          ],
          "sets":[{"id":"ek","onderdeel":"EersteKamer","soort":"uitslag","label":"Eerste Kamer","zetels":{"a":1,"b":38,"c":36}}]
        }"##),
    });
    let profiel = stand.zaalprofiel.clone();
    let boog: Vec<_> = profiel.stoelvolgorde.iter().map(|&i| &profiel.stoelen[i]).collect();
    for (zij, vak, omgekeerd) in [(&boog[..38], 1, true), (&boog[38..74], 2, false)] {
        assert!(zij.iter().all(|plek| plek.stoel.vak == vak));
        assert!(zij.windows(2).all(|w| {
            let (a, b) = (w[0].stoel, w[1].stoel);
            if a.nummer == b.nummer { a.rij < b.rij }
            else if omgekeerd { a.nummer > b.nummer }
            else { a.nummer < b.nummer }
        }));
    }
    assert_eq!(boog[74].stoel.vak, 3);
    assert!(profiel.meerderheidslijn.iter().all(|punt| punt[0] == 0.0));

    for (indeling, links, laatste) in [
        (Indeling::VasteUitslagvolgorde, "#cc0000", "#00cc00"),
        (Indeling::Uitslagindeling, "#0044cc", "#cc0000"),
    ] {
        stand.voer_uit(&Opdracht::ZetKlaar {
            graphic: Graphic::Zetelverdeling {
                set: "ek".into(), indeling, namen: true, zetels: true, restzetel_voetnoot: false, kabinetsteller: false, cijfers: None,
            },
            standpunt: None,
        }, &HERKOMST).unwrap();
        stand.voer_uit(&Opdracht::Toon { versie: None }, &HERKOMST).unwrap();
        assert_eq!(stand.stoelkleuren.len(), 75);
        assert_eq!(stand.stoelkleuren[profiel.stoelvolgorde[0]], links.parse().unwrap());
        assert_eq!(stand.stoelkleuren[profiel.stoelvolgorde[74]], laatste.parse().unwrap());
        assert!(stand.stoelkleuren.iter().all(|kleur| *kleur != gedeeld::sjabloon::GRIJS));
        stand.voer_uit(&Opdracht::AllesUit, &HERKOMST).unwrap();
    }
}

#[test]
fn eigen_persoon_kan_in_beeld_zonder_kamerleden_of_stoel() {
    use gedeeld::persoonskaart::{EigenPersoon, Wie};
    let mut stand = Stand::default();
    stand.voer_uit(&Opdracht::ZetUitzendmodus { modus: gedeeld::Uitzendmodus::ProvincialeStaten }, &HERKOMST).unwrap();
    stand.voer_uit(&Opdracht::BewaarPersoon {
        persoon: EigenPersoon {
            id: String::new(), naam: "Noor de Boer".into(), partij: None, foto: false,
            geboorteplaats: None, geboortedatum: None, woonplaats: None, regel: String::new(),
        },
    }, &HERKOMST).unwrap();
    stand.voer_uit(&Opdracht::ZetKlaar {
        graphic: Graphic::Persoonskaart {
            wie: Wie::Eigen { id: stand.personen[0].id.clone() },
            regel: "Lijsttrekker".into(), extra: Default::default(), gegevens: None,
        },
        standpunt: None,
    }, &HERKOMST).unwrap();
    stand.voer_uit(&Opdracht::Toon { versie: None }, &HERKOMST).unwrap();
    let graphic = stand.ether.unwrap().graphic;
    assert!(stand.kamer.kamerleden.is_empty());
    assert_eq!(graphic.uitgelichte_stoel(), None);
    assert_eq!(graphic.invulling().persoon.unwrap().naam, "Noor de Boer");
}

#[test]
fn een_oude_stand_is_tweede_kamer_en_een_ronde_wisselen_bewaart_de_camera_en_preset() {
    let mut stand: Stand = serde_json::from_str("{}").unwrap();
    assert_eq!(stand.uitzendmodus, gedeeld::Uitzendmodus::TweedeKamer);
    let naam = "Mijn Tweede Kamer-camera";
    stand.standpunten[0].naam = naam.into();
    stand.voer_uit(&Opdracht::BewaarPreset {
        graphic: Graphic::Titelkaart { kop: "Tweede Kamer".into(), regel: String::new() },
        standpunt: None,
    }, &HERKOMST).unwrap();
    stand.voer_uit(&Opdracht::ZetUitzendmodus { modus: gedeeld::Uitzendmodus::ProvincialeStaten }, &HERKOMST).unwrap();
    assert_ne!(stand.standpunten[0].naam, naam);
    assert!(stand.presets.is_empty());
    stand.voer_uit(&Opdracht::ZetUitzendmodus { modus: gedeeld::Uitzendmodus::TweedeKamer }, &HERKOMST).unwrap();
    assert_eq!(stand.standpunten[0].naam, naam);
    assert_eq!(stand.presets.len(), 1);
}

#[test]
fn de_plattegrond_noemt_de_bewegingen_naar_de_meerderheid_van_de_zaal() {
    let mut stand = Stand::default();
    stand.voer_uit(&Opdracht::ZetUitzendmodus { modus: gedeeld::Uitzendmodus::ProvincialeStaten }, &HERKOMST).unwrap();
    let plattegrond = stand.zaalplattegrond.as_ref().expect("in PS staat de plattegrond op de draad");
    let naam = |sleutel: &str| plattegrond.bewegingen.iter().find(|b| b.sleutel == sleutel).map(|b| b.naam.as_str());
    assert_eq!(naam("coalitie-grens"), Some("Coalitie richting de 38-grens"));
    assert_eq!(naam("coalitie-bovenaf"), Some("Hoog op coalitie en 38-lijn"));
    assert!(plattegrond.bewegingen.iter().all(|b| !b.toelichting.contains("76") && !b.toelichting.contains("150")));
    // oude JSON zonder bewegingen blijft leesbaar
    let oud: gedeeld::uitzendmodus::Zaalplattegrond =
        serde_json::from_str(r#"{"stoelen":[],"stoelvolgorde":[],"meerderheid":38}"#).unwrap();
    assert!(oud.bewegingen.is_empty());
}

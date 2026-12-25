//! De tablet van de Presentator (besluit #10, T2): hij zet een Preset klaar die de Regie op de
//! tablet zette en tikt Partijen aan in de Coalitiebouwer. Hij zet zelf niets in de Ether. De
//! server controleert dat met `Stand::controleer_afzender` vóór `Stand::voer_uit`; deze proef
//! doet hetzelfde. De Graphics hier zijn voorbeeldgegevens.

use gedeeld::cijfers::Invoer;
use gedeeld::kaart::NEDERLAND;
use gedeeld::{Afzender, Graphic, Herkomst, Kaartbeeld, Kaartmodus, Opdracht, Stand, Uitzendmodus, Weigering};

struct Proef {
    stand: Stand,
    volgnummer: u64,
}

fn regie() -> Afzender {
    Afzender::Werkplek { naam: "Regie".into() }
}

fn tablet() -> Afzender {
    Afzender::Tablet { naam: "Tablet".into() }
}

impl Proef {
    /// Twee Presets (voorbeeldgegevens): 1 staat op de tablet, 2 niet.
    fn nieuw() -> Proef {
        let mut p = Proef { stand: Stand::default(), volgnummer: 0 };
        for kop in ["Op de tablet", "Alleen voor de Regie"] {
            let graphic = Graphic::Titelkaart { kop: kop.into(), regel: "Voorbeeldgegevens".into() };
            p.doe(&regie(), Opdracht::BewaarPreset { graphic, standpunt: None }).unwrap();
        }
        p.doe(&regie(), Opdracht::ZetPresetOpTablet { nummer: 1, aan: true }).unwrap();
        p
    }

    /// Zoals de server: eerst de afzender controleren, dan uitvoeren.
    fn doe(&mut self, afzender: &Afzender, o: Opdracht) -> Result<(), Weigering> {
        self.stand.controleer_afzender(afzender, &o)?;
        self.volgnummer += 1;
        let naam = afzender.naam();
        let h = Herkomst { door: &naam, volgnummer: self.volgnummer, tijd_ms: self.volgnummer * 1000 };
        self.stand.voer_uit(&o, &h)
    }
}

#[test]
fn de_tablet_zet_een_preset_klaar_maar_toont_niets() {
    let mut p = Proef::nieuw();
    p.doe(&tablet(), Opdracht::ZetPresetKlaar { nummer: 1 }).unwrap();
    let klaar = p.stand.klaar.clone().expect("de Preset staat klaar");
    assert_eq!(klaar.klaargezet_door, "Tablet");

    assert_eq!(p.doe(&tablet(), Opdracht::Toon { versie: Some(klaar.versie) }), Err(Weigering::NietVanafTablet));
    assert_eq!(p.doe(&tablet(), Opdracht::Toon { versie: None }), Err(Weigering::NietVanafTablet));
    assert!(p.stand.ether.is_none(), "de tablet zet niets in de Ether");

    // De Regie drukt op Toon.
    p.doe(&regie(), Opdracht::Toon { versie: Some(klaar.versie) }).unwrap();
    assert_eq!(p.stand.ether.as_ref().map(|e| e.getoond_door.as_str()), Some("Regie"));
}

#[test]
fn de_tablet_mag_niets_buiten_klaarzetten_en_de_coalitiebouwer() {
    let mut p = Proef::nieuw();
    p.doe(&regie(), Opdracht::ZetPresetKlaar { nummer: 2 }).unwrap();
    p.doe(&regie(), Opdracht::Toon { versie: None }).unwrap();
    let verboden = [
        Opdracht::UitBeeld,
        Opdracht::TerugInBeeld { graphic: Graphic::Titelkaart { kop: "Oud".into(), regel: String::new() }, standpunt: None },
        Opdracht::Bijwerken,
        Opdracht::KiesStandpunt { letter: "A".into(), knip: false },
        Opdracht::ZetVrijeCamera { aan: true },
        Opdracht::ZetKlaar { graphic: Graphic::Titelkaart { kop: "Eigen".into(), regel: String::new() }, standpunt: None },
        Opdracht::ZetPresetOpTablet { nummer: 2, aan: true },
        Opdracht::WisPreset { nummer: 1 },
        Opdracht::ZetStijl { stijl: p.stand.stijl.clone() },
    ];
    let voor = p.stand.clone();
    for o in verboden {
        assert_eq!(p.doe(&tablet(), o.clone()), Err(Weigering::NietVanafTablet), "{o:?}");
    }
    assert_eq!(p.stand, voor, "de Stand blijft gelijk");
}

#[test]
fn de_tablet_zet_alleen_presets_klaar_die_op_de_tablet_staan() {
    let mut p = Proef::nieuw();
    assert_eq!(p.doe(&tablet(), Opdracht::ZetPresetKlaar { nummer: 2 }), Err(Weigering::NietOpTablet(2)));
    assert_eq!(p.doe(&tablet(), Opdracht::ZetPresetKlaar { nummer: 9 }), Err(Weigering::OnbekendePreset(9)));
    assert!(p.stand.klaar.is_none());

    // De Regie haalt Preset 1 van de tablet: daarna kan de tablet hem niet meer klaarzetten.
    p.doe(&regie(), Opdracht::ZetPresetOpTablet { nummer: 1, aan: false }).unwrap();
    assert_eq!(p.doe(&tablet(), Opdracht::ZetPresetKlaar { nummer: 1 }), Err(Weigering::NietOpTablet(1)));
}

#[test]
fn de_tablet_tikt_partijen_aan_in_de_coalitie_in_beeld() {
    let mut p = Proef::nieuw();
    // Voorbeeldgegevens: twee Partijen en een set "Exitpoll".
    let json = r##"{ "partijen": [
        { "sleutel": "alfa", "naam": "Alfa", "kort": "ALFA", "kleur": "#1f6fb2" },
        { "sleutel": "beta", "naam": "Beta", "kort": "BETA", "kleur": "#d33b2c" } ],
      "sets": [ { "id": "exitpoll", "soort": "peiling", "label": "Exitpoll", "zetels": { "alfa": 80, "beta": 70 } } ] }"##;
    let invoer = Opdracht::LeesInvoer { bestand: "cijfers.json".into(), ontvangen: "21.00".into(), invoer: Invoer::uit_json(json) };
    p.doe(&regie(), invoer).unwrap();
    let coalitie = Graphic::Coalitie { zonder_tk_context: false, set: "exitpoll".into(), partijen: vec![], cijfers: None };
    p.doe(&regie(), Opdracht::ZetKlaar { graphic: coalitie, standpunt: None }).unwrap();
    p.doe(&regie(), Opdracht::Toon { versie: None }).unwrap();

    p.doe(&tablet(), Opdracht::ZetCoalitie { partijen: vec!["alfa".into()] }).unwrap();
    let Some(Graphic::Coalitie { partijen, .. }) = p.stand.ether.as_ref().map(|e| &e.graphic) else {
        panic!("de Coalitie staat in de Ether");
    };
    assert_eq!(partijen, &["alfa"], "een Coalitie in beeld werkt direct bij");
}

#[test]
fn een_werkplek_van_de_regie_mag_alles() {
    let mut p = Proef::nieuw();
    p.doe(&regie(), Opdracht::ZetPresetKlaar { nummer: 2 }).unwrap();
    p.doe(&regie(), Opdracht::Toon { versie: None }).unwrap();
    p.doe(&regie(), Opdracht::UitBeeld).unwrap();
}

/// Provinciale Staten met twee Partijen en een Kabinet (voorbeeldgegevens).
fn ps() -> Proef {
    let mut p = Proef::nieuw();
    p.doe(&regie(), Opdracht::ZetUitzendmodus { modus: Uitzendmodus::ProvincialeStaten }).unwrap();
    let json = r##"{ "partijen": [
        { "sleutel": "alfa", "naam": "Alfa", "kort": "ALFA", "kleur": "#1f6fb2" },
        { "sleutel": "beta", "naam": "Beta", "kort": "BETA", "kleur": "#d33b2c" } ] }"##;
    let invoer = Opdracht::LeesInvoer { bestand: "cijfers.json".into(), ontvangen: "21.00".into(), invoer: Invoer::uit_json(json) };
    p.doe(&regie(), invoer).unwrap();
    p.doe(&regie(), Opdracht::ZetKabinet { partijen: vec!["alfa".into()] }).unwrap();
    p
}

fn sterkte(partij: &str) -> Kaartbeeld {
    Kaartbeeld { modus: Kaartmodus::Partijsterkte, partij: Some(partij.into()), ..Default::default() }
}

#[test]
fn de_tablet_zet_een_provincie_en_kleurmodus_klaar_zonder_de_ether_te_raken() {
    let mut p = ps();
    let ether_voor = (p.stand.ether.clone(), p.stand.ether_kaartbeeld.clone(), p.stand.camera.standpunt.clone());
    p.doe(&tablet(), Opdracht::ZetKaartKlaar { standpunt: "kaart-PV26".into(), kaartbeeld: sterkte("beta") }).unwrap();
    assert_eq!(p.stand.camera.klaar_standpunt.as_deref(), Some("kaart-PV26"));
    assert_eq!(p.stand.klaar_kaartbeeld, Some(sterkte("beta")));
    assert_eq!((p.stand.ether.clone(), p.stand.ether_kaartbeeld.clone(), p.stand.camera.standpunt.clone()), ether_voor);

    // Heel Nederland met een andere kleurmodus vervangt wat klaarstaat.
    let binnen = Kaartbeeld { modus: Kaartmodus::Binnen, ..Default::default() };
    p.doe(&tablet(), Opdracht::ZetKaartKlaar { standpunt: NEDERLAND.into(), kaartbeeld: binnen.clone() }).unwrap();
    assert_eq!(p.stand.camera.klaar_standpunt.as_deref(), Some(NEDERLAND));
    assert_eq!(p.stand.klaar_kaartbeeld, Some(binnen.clone()));

    // Take blijft bij de Regie.
    assert_eq!(p.doe(&tablet(), Opdracht::Toon { versie: None }), Err(Weigering::NietVanafTablet));
    assert_eq!(p.stand.ether_kaartbeeld, ether_voor.1);
    p.doe(&regie(), Opdracht::Toon { versie: None }).unwrap();
    assert_eq!(p.stand.ether_kaartbeeld, Some(binnen));
    assert_eq!(p.stand.camera.standpunt, NEDERLAND);
}

#[test]
fn zet_kaart_klaar_weigert_een_standpunt_buiten_de_kaart_en_een_onvolledig_kaartbeeld() {
    let mut p = ps();
    let voor = p.stand.clone();
    assert_eq!(
        p.doe(&tablet(), Opdracht::ZetKaartKlaar { standpunt: "A".into(), kaartbeeld: Kaartbeeld::default() }),
        Err(Weigering::GeenKaartstandpunt("A".into())),
    );
    assert_eq!(
        p.doe(&tablet(), Opdracht::ZetKaartKlaar { standpunt: "kaart-PV99".into(), kaartbeeld: Kaartbeeld::default() }),
        Err(Weigering::GeenKaartstandpunt("kaart-PV99".into())),
    );
    let zonder = Kaartbeeld { modus: Kaartmodus::WinstEnVerlies, ..Default::default() };
    assert_eq!(
        p.doe(&tablet(), Opdracht::ZetKaartKlaar { standpunt: NEDERLAND.into(), kaartbeeld: zonder }),
        Err(Weigering::KaartbeeldZonderPartij),
    );
    assert_eq!(p.stand, voor, "een weigering laat het Voorbeeld zoals het was");

    // In de Tweede Kamer is er geen Kaart.
    let mut tk = Proef::nieuw();
    assert_eq!(
        tk.doe(&tablet(), Opdracht::ZetKaartKlaar { standpunt: NEDERLAND.into(), kaartbeeld: Kaartbeeld::default() }),
        Err(Weigering::GeenKaartstandpunt(NEDERLAND.into())),
    );
}

#[test]
fn de_tablet_mag_de_losse_camera_en_kaartopdrachten_van_de_regie_niet() {
    let mut p = ps();
    let voor = p.stand.clone();
    for o in [
        Opdracht::ZetCameraKlaar { letter: Some("kaart-PV26".into()) },
        Opdracht::ZetKaartbeeldKlaar { kaartbeeld: Some(Kaartbeeld::default()) },
        Opdracht::ZetKaartbeeldDirect { kaartbeeld: Some(Kaartbeeld::default()) },
        Opdracht::ZetKabinet { partijen: vec!["beta".into()] },
        Opdracht::ZetCoalitieTkContext { id: 1, aan: true },
        Opdracht::VerversOpenData,
        Opdracht::WisKlaar,
    ] {
        assert_eq!(p.doe(&tablet(), o.clone()), Err(Weigering::NietVanafTablet), "{o:?}");
    }
    assert_eq!(p.stand, voor);
}

#[test]
fn de_tablet_tikt_partijen_aan_in_de_meerderheidsbouwer_en_herstelt_het_kabinet() {
    let mut p = ps();
    p.doe(&tablet(), Opdracht::WisselCoalitiePartij { partij: "beta".into() }).unwrap();
    assert_eq!(p.stand.coalitie_keuze.as_deref(), Some(&["alfa".to_string(), "beta".to_string()][..]));
    p.doe(&tablet(), Opdracht::HerstelKabinet).unwrap();
    assert_eq!(p.stand.coalitie_keuze, None, "terug naar het Kabinet");
    assert!(p.stand.ether.is_none());
}

#[test]
fn een_kaarttik_vervangt_een_klaargezette_graphic_zodat_take_alleen_de_kaart_toont() {
    let mut p = ps();
    let titel = Graphic::Titelkaart { kop: "Klaar bij de Regie".into(), regel: "Voorbeeldgegevens".into() };
    p.doe(&regie(), Opdracht::ZetKlaar { graphic: titel, standpunt: None }).unwrap();
    assert!(p.stand.klaar.is_some());

    p.doe(&tablet(), Opdracht::ZetKaartKlaar { standpunt: "kaart-PV26".into(), kaartbeeld: sterkte("beta") }).unwrap();
    assert!(p.stand.klaar.is_none(), "de tik vervangt het Voorbeeld, de oude Graphic gaat niet mee de Ether in");
    assert!(p.stand.klaar_stoelbeeld.is_none());

    p.doe(&regie(), Opdracht::Toon { versie: None }).unwrap();
    assert!(p.stand.ether.is_none(), "Take zet alleen de kaartzoom in de Ether");
    assert_eq!(p.stand.ether_kaartbeeld, Some(sterkte("beta")));
    assert_eq!(p.stand.camera.standpunt, "kaart-PV26");
}

#[test]
fn een_vertraagde_take_van_een_graphic_zet_geen_tabletzoom_in_de_ether() {
    let mut p = ps();
    let graphic = Graphic::Titelkaart { kop: "Regie".into(), regel: String::new() };
    p.doe(&regie(), Opdracht::ZetKlaar { graphic, standpunt: None }).unwrap();
    let gezien = p.stand.klaar.as_ref().unwrap().versie;
    p.doe(&tablet(), Opdracht::ZetKaartKlaar { standpunt: "kaart-PV26".into(), kaartbeeld: sterkte("beta") }).unwrap();
    let voor = p.stand.clone();
    assert_eq!(p.doe(&regie(), Opdracht::Toon { versie: Some(gezien) }), Err(Weigering::GewijzigdDoor("Tablet".into())));
    assert_eq!(p.stand, voor);
}

#[test]
fn ook_zonder_graphic_geldt_take_alleen_voor_de_bekeken_kaart() {
    let mut p = ps();
    p.doe(&tablet(), Opdracht::ZetKaartKlaar { standpunt: "kaart-PV26".into(), kaartbeeld: sterkte("alfa") }).unwrap();
    let gezien = p.stand.voorbeeldversie;
    p.doe(&tablet(), Opdracht::ZetKaartKlaar { standpunt: "kaart-PV26".into(), kaartbeeld: sterkte("beta") }).unwrap();
    let voor = p.stand.clone();
    assert_eq!(p.doe(&regie(), Opdracht::Toon { versie: Some(gezien) }), Err(Weigering::GewijzigdDoor("Tablet".into())));
    assert_eq!(p.stand, voor);

    let gezien = p.stand.voorbeeldversie;
    p.doe(&regie(), Opdracht::VergrendelVideowand { aan: true }).unwrap();
    p.doe(&regie(), Opdracht::Toon { versie: Some(gezien) }).unwrap();
    assert_eq!(p.stand.ether_kaartbeeld, Some(sterkte("beta")));
}

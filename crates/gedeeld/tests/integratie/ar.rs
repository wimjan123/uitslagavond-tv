//! AR in de virtuele studio: klaarzetten, Take, een andere camera en weer weg.

use gedeeld::ar::{Arbeeld, LEDWAND_PX, Studio, Studiobeweging, Studiotempo, camera_van_sleutel, op_statief, studiobeweging, studiobeweging_duur};
use gedeeld::camera::{Camerastand, NaAankomst, OvergangSoort};
use gedeeld::cijfers::Invoer;
use gedeeld::kaart::{NEDERLAND, SPRONG_MS, WERELDWISSEL_OVERVLOEI_MS, Wereld};
use gedeeld::onderdeel::Onderdeel;
use gedeeld::sjabloon::Inhoud;
use gedeeld::{Graphic, Herkomst, Opdracht, Stand, Uitzendmodus, Weigering};

const CIJFERS: &str = include_str!("../../../../cijfers/repetitie-ps-2027/04-00-volledig/20-stand.json");
const STEMWAARDEN: &str = include_str!("../../../../cijfers/repetitie-ps-2027/15-stemwaarden.json");
const PARTIJEN: &str = include_str!("../../../../cijfers/repetitie-ps-2027/10-partijen.json");

fn studio() -> Studio {
    serde_json::from_value(serde_json::json!({
        "naam": "Proefstudio",
        "standen": [
            {"nummer": 3, "naam": "Totaal", "overscan": 1.15, "stand": {"positie": [0.0, 2.0, 8.0], "draai": 0.0, "helling": 0.0, "beeldhoek": 0.6}},
            {"nummer": 6, "naam": "Tafel", "overscan": 1.15, "stand": {"positie": [2.0, 1.7, 6.5], "draai": 0.3, "helling": 0.0, "beeldhoek": 0.26}}
        ],
        "cameras": [{"nummer": 1, "naam": "Proefcamera", "stand": {"positie": [2.0, 1.7, 6.5], "draai": 0.3, "helling": 0.0, "beeldhoek": 0.26}}],
        "ledwand": {"positie": [0.0, 1.75, -4.4], "breedte": 3.0, "hoogte": 2.0}
    }))
    .unwrap()
}

struct Proef(Stand, u64);

impl Proef {
    fn nieuw() -> Proef {
        let mut p = Proef(Stand::default(), 0);
        p.doe(Opdracht::ZetUitzendmodus { modus: Uitzendmodus::ProvincialeStaten }).unwrap();
        p.0.gebruik_studio(Some(studio()));
        for json in [PARTIJEN, STEMWAARDEN, CIJFERS] {
            let invoer: Invoer = serde_json::from_str(json).unwrap();
            p.0.cijfers.lees_invoer("proef.json", "20:00", &invoer);
        }
        p.0.herbereken_doorrekening(1);
        p
    }

    fn doe(&mut self, o: Opdracht) -> Result<(), Weigering> {
        self.1 += 1;
        self.0.voer_uit(&o, &Herkomst { door: "Regie", volgnummer: self.1, tijd_ms: 0 })
    }

    fn take(&mut self, ar: Arbeeld, standpunt: Option<&str>) {
        self.doe(Opdracht::ZetArKlaar { ar, standpunt: standpunt.map(Into::into) }).unwrap();
        self.doe(Opdracht::Toon { versie: None }).unwrap();
    }
}

const NH: Arbeeld = Arbeeld::Provincie { provincie: Onderdeel::PV27 };

#[test]
fn ar_gaat_pas_met_take_live_en_uit_beeld_haalt_alleen_het_paneel_weg() {
    let mut p = Proef::nieuw();
    p.doe(Opdracht::ZetArKlaar { ar: Arbeeld::Nederland, standpunt: Some("studio-6".into()) }).unwrap();
    assert_eq!((p.0.ar_in_beeld(true), p.0.ar_in_beeld(false)), (Some(Arbeeld::Nederland), None));
    assert_ne!(p.0.camera.standpunt, "studio-6");
    p.doe(Opdracht::Toon { versie: None }).unwrap();
    assert_eq!((p.0.ar_in_beeld(false), p.0.camera.standpunt.as_str()), (Some(Arbeeld::Nederland), "studio-6"));
    p.doe(Opdracht::UitBeeld).unwrap();
    assert_eq!((p.0.ether_ar.clone(), p.0.camera.standpunt.as_str()), (None, "studio-6"));
    assert!(matches!(p.doe(Opdracht::UitBeeld), Err(Weigering::NietsInBeeld)));
}

#[test]
fn zonder_keuze_blijft_de_studiocamera_en_leeg_haalt_het_paneel_weg() {
    let mut p = Proef::nieuw();
    p.take(Arbeeld::Nederland, Some("studio-6"));
    p.take(NH, None);
    assert_eq!((p.0.ether_ar.clone(), p.0.camera.standpunt.as_str()), (Some(NH), "studio-6"));
    p.take(NH, Some("studio-3"));
    assert_eq!((p.0.ether_ar.clone(), p.0.camera.standpunt.as_str()), (Some(NH), "studio-3"));
    p.take(Arbeeld::Leeg, None);
    assert_eq!((p.0.ether_ar.clone(), p.0.camera.standpunt.as_str()), (None, "studio-3"));
}

#[test]
fn een_graphic_en_het_paneel_staan_niet_over_elkaar() {
    let mut p = Proef::nieuw();
    p.doe(Opdracht::ZetProvincieKlaar { provincie: Some(Onderdeel::PV27) }).unwrap();
    p.doe(Opdracht::Toon { versie: None }).unwrap();
    assert!(p.0.ether.is_some());
    p.take(Arbeeld::Nederland, None);
    assert!(p.0.ether.is_none());
    // van de studio naar de Kaart: het paneel blijft niet stiekem klaarstaan voor later
    p.doe(Opdracht::ZetProvincieKlaar { provincie: Some(Onderdeel::PV27) }).unwrap();
    p.doe(Opdracht::Toon { versie: None }).unwrap();
    assert_eq!((p.0.ether_ar.clone(), p.0.wereld_van(&p.0.camera.standpunt)), (None, Wereld::Kaart));
}

#[test]
fn het_paneel_rekent_met_de_laatste_cijfers() {
    let p = Proef::nieuw();
    let nl = p.0.paneeltekst(&Arbeeld::Nederland);
    assert_eq!(
        nl.regels.iter().map(|r| r.getal).sum::<u16>(),
        10,
        "twee provincies hebben een gedeelde eerste plaats"
    );
    let nh = p.0.paneeltekst(&NH);
    assert_eq!(nh.kop, "Noord-Holland");
    let set = p.0.cijfers.hoogste_set(Onderdeel::PV27).unwrap();
    assert_eq!(Some(nh.regels[0].getal), set.zetels.values().max().copied());
    assert!(nh.regels.windows(2).all(|w| w[0].getal >= w[1].getal));
}

#[test]
fn zonder_studio_of_in_de_tweede_kamer_is_er_geen_ar() {
    let mut p = Proef::nieuw();
    p.take(Arbeeld::Nederland, None);
    p.0.gebruik_studio(None);
    assert!(p.0.ether_ar.is_none() && p.0.standpunten.iter().all(|s| s.wereld != Wereld::Studio));
    assert_eq!(p.0.wereld_van(&p.0.camera.standpunt), Wereld::Kaart, "de camera blijft niet achter in een studio die er niet is");
    let klaar = Opdracht::ZetArKlaar { ar: Arbeeld::Nederland, standpunt: None };
    assert_eq!(p.doe(klaar.clone()), Err(Weigering::GeenStudio));
    let mut tk = Proef(Stand::default(), 0);
    tk.0.gebruik_studio(Some(studio()));
    assert!(tk.doe(klaar).is_err() && tk.0.standpunten.iter().all(|s| s.wereld != Wereld::Studio));
}

#[test]
fn een_klik_op_een_provincie_geeft_staven_en_haar_partijkleur() {
    let mut p = Proef::nieuw();
    p.doe(Opdracht::ZetProvincieKlaar { provincie: Some(Onderdeel::PV27) }).unwrap();
    let klaar = p.0.klaar.as_ref().unwrap();
    assert!(matches!(klaar.graphic, Graphic::UitslagPerPartij { .. }));
    assert_eq!(klaar.graphic.sjabloon_id(), gedeeld::sjabloon::PROVINCIE_IN_STAVEN);
    assert_eq!(p.0.klaar_kaartbeeld.as_ref().map(|k| (k.labels, k.legenda)), Some((false, false)));
    p.doe(Opdracht::Toon { versie: None }).unwrap();
    p.doe(Opdracht::ZetProvincieKlaar { provincie: None }).unwrap();
    assert_eq!(p.0.klaar_kaartbeeld.as_ref().map(|k| (k.labels, k.legenda)), Some((true, true)));
}

/// Of het beeld van deze camera binnen het grotere beeld uit het pakket valt.
fn binnen(statief: Camerastand, overscan: f32, s: Camerastand) -> bool {
    let vol = (statief.beeldhoek / 2.0).tan() * overscan;
    let half = (s.beeldhoek / 2.0).tan();
    let past = |hoek: f32, half: f32, vol: f32| hoek.abs() + half.atan() <= vol.atan() + 1e-4;
    past(s.draai - statief.draai, half * 16.0 / 9.0, vol * 16.0 / 9.0) && past(s.helling - statief.helling, half, vol)
}

fn beeldmaat(s: Camerastand) -> f32 {
    (s.beeldhoek / 2.0).tan()
}

#[test]
fn de_studiocamera_blijft_op_zijn_plek_en_binnen_het_beeld() {
    for s in studio().standen {
        let ver = Camerastand { positie: [9.0; 3], draai: 2.0, helling: -1.0, beeldhoek: 0.05 };
        let v = op_statief(s.stand, s.overscan, ver);
        assert!(v.positie == s.stand.positie && binnen(s.stand, s.overscan, v));
        let wijd = op_statief(s.stand, s.overscan, Camerastand { beeldhoek: 2.0, ..s.stand });
        assert!(wijd.beeldhoek > s.stand.beeldhoek && binnen(s.stand, s.overscan, wijd));
    }
}

/// Zoals een cameraman het doet: één kant op, nergens een ruk, en daarna blijft het kader staan.
#[test]
fn de_studiocamera_zoomt_langzaam_een_kant_op_en_blijft_dan_staan() {
    for s in studio().standen {
        for (beweging, richting) in [(Studiobeweging::In, -1.0), (Studiobeweging::Uit, 1.0)] {
            let duur = studiobeweging_duur(s.stand, s.overscan, s.stand, beweging, Studiotempo::Gewoon);
            let op = |t: f32| studiobeweging(s.stand, s.overscan, s.stand, beweging, Studiotempo::Gewoon, t);
            assert!((8.0..40.0).contains(&duur), "{duur}");
            assert_eq!(op(0.0), s.stand, "begint in het vaste kader");
            assert_eq!(op(duur + 60.0), op(duur), "blijft staan");
            // de snelheid in procent per seconde, tien keer per seconde
            let v: Vec<f32> = (0..=(duur * 10.0) as usize + 5)
                .map(|i| richting * (beeldmaat(op((i + 1) as f32 * 0.1)) / beeldmaat(op(i as f32 * 0.1))).ln() * 1000.0)
                .collect();
            assert!(v.iter().all(|v| (-0.01..0.75).contains(v)), "nooit terug en nooit snel: {v:?}");
            assert!(v.windows(2).all(|w| (w[1] - w[0]).abs() < 0.06), "geen ruk: {v:?}");
            assert!(v[0] < 0.02 && v.last().unwrap().abs() < 0.02, "zachte start en stop");
            for i in 0..=(duur * 10.0) as usize {
                let z = op(i as f32 * 0.1);
                assert!((z.positie, z.draai, z.helling) == (s.stand.positie, s.stand.draai, s.stand.helling));
                assert!(binnen(s.stand, s.overscan, z));
            }
        }
        assert_eq!(studiobeweging(s.stand, s.overscan, s.stand, Studiobeweging::Stil, Studiotempo::Gewoon, 9.0), s.stand);
    }
}

#[test]
fn een_andere_beweging_begint_waar_de_studiocamera_is() {
    let s = &studio().standen[0];
    let halverwege = studiobeweging(s.stand, s.overscan, s.stand, Studiobeweging::In, Studiotempo::Gewoon, 10.0);
    for beweging in [Studiobeweging::Stil, Studiobeweging::In, Studiobeweging::Uit] {
        let verder = studiobeweging(s.stand, s.overscan, halverwege, beweging, Studiotempo::Gewoon, 0.0);
        assert!((verder.beeldhoek - halverwege.beeldhoek).abs() < 1e-6, "{beweging:?}");
    }
    // vanuit elk kader eindigt hij op dezelfde plek
    let einde = |van| studiobeweging(s.stand, s.overscan, van, Studiobeweging::Uit, Studiotempo::Gewoon, 999.0).beeldhoek;
    assert!((einde(halverwege) - einde(s.stand)).abs() < 1e-5);
}

#[test]
fn een_beweging_kiezen_geldt_ook_voor_de_camera_van_live() {
    let mut p = Proef::nieuw();
    p.take(Arbeeld::Nederland, Some("studio-6"));
    let sinds = p.0.camera.sinds;
    p.doe(Opdracht::ZetStudiobeweging { beweging: Studiobeweging::In, tempo: None }).unwrap();
    assert!(p.0.camera.sinds > sinds && p.0.ether_ar.is_some());
    assert!(matches!(p.0.standpunt("studio-6").unwrap().na_aankomst, NaAankomst::Statief { beweging: Studiobeweging::In, .. }));
    // na een herstart van de server blijft de keuze staan
    p.0.gebruik_studio(Some(studio()));
    assert_eq!(p.0.studio.as_ref().unwrap().beweging, Studiobeweging::In);
}

#[test]
fn een_stand_van_voor_de_langzame_zoom_opent_met_stille_cameras() {
    let mut p = Proef::nieuw();
    p.take(NH, Some("studio-6"));
    let mut oud = serde_json::to_value(&p.0).unwrap();
    oud["studio"].as_object_mut().unwrap().remove("beweging");
    oud["studio"]["beweegt"] = true.into();
    for s in oud["standpunten"].as_array_mut().unwrap() {
        if s["na_aankomst"]["soort"] == "Statief" {
            s["na_aankomst"] = serde_json::json!({ "soort": "Statief", "overscan": 1.15, "zweeft": true });
        }
    }
    let nu: Stand = serde_json::from_value(oud).unwrap();
    assert_eq!(nu.studio.as_ref().unwrap().beweging, Studiobeweging::Stil);
    assert_eq!(nu.camera.standpunt, "studio-6");
}

#[test]
fn een_camera_met_bewegend_beeld_gaat_live_zoals_een_vaste() {
    let mut p = Proef::nieuw();
    p.take(NH, Some("camera-1"));
    assert_eq!((p.0.ether_ar.clone(), p.0.camera.standpunt.as_str()), (Some(NH), "camera-1"));
    assert_eq!((camera_van_sleutel("camera-1"), camera_van_sleutel("studio-6")), (Some(1), None));
    // de tracking bepaalt de stand: vanzelf bewegen is er alleen voor de vaste camera's
    p.doe(Opdracht::ZetStudiobeweging { beweging: Studiobeweging::In, tempo: None }).unwrap();
    assert_eq!(p.0.standpunt("camera-1").unwrap().na_aankomst, NaAankomst::Stil);
    // zonder dat pakket blijft Live niet op een camera staan die er niet meer is
    p.0.gebruik_studio(Some(Studio { cameras: Vec::new(), ..studio() }));
    assert!(p.0.standpunt(&p.0.camera.standpunt).is_some());
}

#[test]
fn de_ledwand_toont_de_eerste_kamer_met_de_laatste_cijfers() {
    let mut p = Proef::nieuw();
    assert!(p.0.ledwandblokken().is_empty(), "uit tot de Regie hem aanzet");
    p.doe(Opdracht::ZetLedwand { aan: true }).unwrap();
    let blokken = p.0.ledwandblokken();
    assert!(blokken.iter().all(|b| b.plek.x >= 0 && b.plek.x + b.plek.breedte as i32 <= LEDWAND_PX.0 as i32 && b.plek.onder() <= LEDWAND_PX.1 as i32));
    let kolommen = blokken.iter().find_map(|b| match &b.inhoud {
        Inhoud::Kolommengrafiek { kolommen, logos: Some(_), .. } => Some(kolommen),
        _ => None,
    });
    let set = p.0.cijfers.set("doorrekening").or_else(|| p.0.cijfers.hoogste_set(Onderdeel::EersteKamer)).unwrap();
    assert_eq!(kolommen.unwrap().iter().map(|k| k.zetels).sum::<u16>(), set.zetels.values().sum::<u16>());
    p.0.gebruik_studio(Some(Studio { ledwand: None, ..studio() }));
    assert_eq!(p.doe(Opdracht::ZetLedwand { aan: true }), Err(Weigering::GeenLedwand));
}

#[test]
fn het_paneel_gaat_in_een_keer_naar_volledig_beeld_en_terug_op_dezelfde_camera() {
    let mut p = Proef::nieuw();
    p.take(NH, Some("studio-6"));
    p.doe(Opdracht::ZetArVolledig { aan: true }).unwrap();
    let nh = p.0.standpunt(&p.0.camera.standpunt).unwrap();
    assert_eq!((nh.wereld, nh.provincie), (Wereld::Kaart, Some(Onderdeel::PV27)));
    assert_eq!(p.0.ether.as_ref().unwrap().graphic.sjabloon_id(), gedeeld::sjabloon::PROVINCIE_IN_STAVEN);
    assert_eq!((p.0.ether_ar.clone(), p.0.camera.sprong, p.0.camera.overvloei_nu_ms), (None, true, Some(SPRONG_MS)));
    assert_eq!(p.doe(Opdracht::ZetArVolledig { aan: true }), Err(Weigering::GeenArLive));
    p.doe(Opdracht::ZetArVolledig { aan: false }).unwrap();
    assert_eq!((p.0.ether_ar.clone(), p.0.camera.standpunt.as_str()), (Some(NH), "studio-6"));
    assert!(p.0.camera.sprong && p.0.camera.overvloei_sinds == p.1, "ook terug springt het land");
    assert!(p.0.ether.is_none());
    assert_eq!(p.doe(Opdracht::ZetArVolledig { aan: false }), Err(Weigering::GeenKaartLive));
    p.take(Arbeeld::Nederland, None);
    p.doe(Opdracht::ZetArVolledig { aan: true }).unwrap();
    assert_eq!((p.0.camera.standpunt.as_str(), p.0.ether.is_none()), (NEDERLAND, true));
    assert_eq!(p.0.ether_kaartbeeld.as_ref().map(|k| (k.labels, k.legenda)), Some((true, true)));
}

#[test]
fn wat_klaarstaat_en_de_gekozen_overgang_blijven_bij_volledig_beeld() {
    let mut p = Proef::nieuw();
    p.take(NH, Some("studio-6"));
    let gelderland = Arbeeld::Provincie { provincie: Onderdeel::PV25 };
    p.doe(Opdracht::ZetOvergang { overgang: Some(gedeeld::camera::OvergangSoort::Knippen), overvloei_ms: None }).unwrap();
    p.doe(Opdracht::ZetArKlaar { ar: gelderland.clone(), standpunt: Some("studio-3".into()) }).unwrap();
    p.doe(Opdracht::ZetArVolledig { aan: true }).unwrap();
    assert!(p.0.camera.sprong && p.0.ether.is_some());
    assert_eq!((p.0.klaar_ar.clone(), p.0.camera.klaar_standpunt.as_deref()), (Some(gelderland.clone()), Some("studio-3")));
    assert_eq!(p.0.camera.overgang, Some(gedeeld::camera::OvergangSoort::Knippen));
}

#[test]
fn alleen_met_een_paneel_springt_het_land_tussen_studio_en_kaart() {
    let mut p = Proef::nieuw();
    p.take(Arbeeld::Leeg, Some("studio-6"));
    p.doe(Opdracht::ZetProvincieKlaar { provincie: None }).unwrap();
    p.doe(Opdracht::Toon { versie: None }).unwrap();
    assert_eq!((p.0.camera.sprong, p.0.camera.overvloei_nu_ms), (false, Some(WERELDWISSEL_OVERVLOEI_MS)));
    // een gewone Take van de Kaart naar het paneel springt ook, en met Fade juist niet
    p.take(NH, None);
    assert!(p.0.camera.sprong && p.0.camera.overvloei_sinds == p.1);
    p.doe(Opdracht::ZetOvergang { overgang: Some(gedeeld::camera::OvergangSoort::Overvloeien), overvloei_ms: None }).unwrap();
    p.doe(Opdracht::ZetProvincieKlaar { provincie: None }).unwrap();
    p.doe(Opdracht::Toon { versie: None }).unwrap();
    assert!(!p.0.camera.sprong);
}

#[test]
fn een_fade_op_dezelfde_studiocamera_gaat_niet_via_donker() {
    let mut p = Proef::nieuw();
    p.doe(Opdracht::ZetOvergang { overgang: Some(OvergangSoort::Overvloeien), overvloei_ms: None }).unwrap();
    p.take(NH, Some("studio-3"));
    let eerst = p.0.camera.overvloei_sinds;
    assert!(eerst > 0);
    p.take(Arbeeld::Nederland, Some("studio-3"));
    p.take(NH, None);
    assert_eq!((p.0.camera.overvloei_sinds, p.0.ar_in_beeld(false)), (eerst, Some(NH)), "alleen de Provincie wisselt");
    p.take(NH, Some("studio-6"));
    assert!(p.0.camera.overvloei_sinds > eerst, "een andere camera vloeit wel over");
}

#[test]
fn een_wandkeuze_blijft_bij_de_bron_en_wacht_op_de_juiste_take() {
    let mut p = Proef::nieuw();
    p.doe(Opdracht::TikVideowandProvincie {
        provincie: Some(Onderdeel::PV27),
    })
    .unwrap();
    let sinds = p.0.videowand.sinds;
    let versie = p.0.voorbeeldversie;
    p.doe(Opdracht::WandNaarVoorbeeld {
        standpunt: "studio-3".into(),
        partij: None,
        balk: false,
        sinds,
    })
    .unwrap();
    let klaar = p.0.avond.klaar.clone().unwrap();
    assert_eq!(klaar.inhoud.kop, "Noord-Holland");
    assert!(p.0.ether_ar.is_none());
    assert!(p.doe(Opdracht::Toon { versie: Some(versie) }).is_err());
    let versie = p.0.voorbeeldversie;
    p.doe(Opdracht::Toon { versie: Some(versie) }).unwrap();
    assert_eq!(p.0.avond.ether.as_ref(), Some(&klaar));
    p.doe(Opdracht::TikVideowandProvincie { provincie: None }).unwrap();
    assert!(
        p.doe(Opdracht::WandNaarVoorbeeld {
            standpunt: "studio-3".into(),
            partij: None,
            balk: false,
            sinds
        })
        .is_err()
    );
    assert_eq!(p.0.avond.ether.as_ref(), Some(&klaar));
    p.doe(Opdracht::UitBeeld).unwrap();
    assert!(p.0.avond.ether.is_none());
}

#[test]
fn zetellijn_ontvouwt_zonder_de_camera_of_het_voorbeeld_te_wijzigen() {
    let mut p = Proef::nieuw();
    p.take(Arbeeld::Zetellijn, Some("studio-3"));
    let gr = Arbeeld::ZetellijnProvincie { provincie: Onderdeel::PV20 };
    p.doe(Opdracht::ZetArKlaar { ar: gr.clone(), standpunt: Some("studio-6".into()) }).unwrap();
    let camera = p.0.camera.clone();
    p.doe(Opdracht::ZetArVolledig { aan: true }).unwrap();
    assert!(p.0.zetellijn_volledig);
    assert_eq!(p.0.camera, camera);
    assert_eq!(p.0.klaar_ar.as_ref(), Some(&gr));
    p.doe(Opdracht::Toon { versie: None }).unwrap();
    assert!(p.0.zetellijn_volledig);
    assert_eq!(p.0.ether_ar, Some(gr));
    p.doe(Opdracht::ZetArVolledig { aan: false }).unwrap();
    assert!(!p.0.zetellijn_volledig);
    assert_eq!(p.0.camera.standpunt, "studio-6");
    p.doe(Opdracht::ZetArVolledig { aan: true }).unwrap();
    p.doe(Opdracht::UitBeeld).unwrap();
    assert!(!p.0.zetellijn_volledig);
    p.take(Arbeeld::Zetellijn, Some("studio-3"));
    assert!(!p.0.zetellijn_volledig);
    p.doe(Opdracht::ZetArVolledig { aan: true }).unwrap();
    p.take(Arbeeld::Nederland, None);
    assert!(!p.0.zetellijn_volledig);
}

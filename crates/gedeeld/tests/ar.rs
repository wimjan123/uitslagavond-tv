//! AR in de virtuele studio: klaarzetten, Take, een andere camera en weer weg.

use gedeeld::ar::{Arbeeld, LEDWAND_PX, Studio, camera_van_sleutel, op_statief, zweef};
use gedeeld::camera::{Camerastand, NaAankomst};
use gedeeld::cijfers::Invoer;
use gedeeld::kaart::Wereld;
use gedeeld::onderdeel::Onderdeel;
use gedeeld::sjabloon::Inhoud;
use gedeeld::{Graphic, Herkomst, Opdracht, Stand, Uitzendmodus, Weigering};

const CIJFERS: &str = include_str!("../../../cijfers/repetitie-ps-2027/04-00-volledig/20-stand.json");
const STEMWAARDEN: &str = include_str!("../../../cijfers/repetitie-ps-2027/15-stemwaarden.json");
const PARTIJEN: &str = include_str!("../../../cijfers/repetitie-ps-2027/10-partijen.json");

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
    assert_eq!((p.0.ether_ar, p.0.camera.standpunt.as_str()), (None, "studio-6"));
    assert!(matches!(p.doe(Opdracht::UitBeeld), Err(Weigering::NietsInBeeld)));
}

#[test]
fn zonder_keuze_blijft_de_studiocamera_en_leeg_haalt_het_paneel_weg() {
    let mut p = Proef::nieuw();
    p.take(Arbeeld::Nederland, Some("studio-6"));
    p.take(NH, None);
    assert_eq!((p.0.ether_ar, p.0.camera.standpunt.as_str()), (Some(NH), "studio-6"));
    p.take(NH, Some("studio-3"));
    assert_eq!((p.0.ether_ar, p.0.camera.standpunt.as_str()), (Some(NH), "studio-3"));
    p.take(Arbeeld::Leeg, None);
    assert_eq!((p.0.ether_ar, p.0.camera.standpunt.as_str()), (None, "studio-3"));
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
    assert_eq!((p.0.ether_ar, p.0.wereld_van(&p.0.camera.standpunt)), (None, Wereld::Kaart));
}

#[test]
fn het_paneel_rekent_met_de_laatste_cijfers() {
    let p = Proef::nieuw();
    let nl = p.0.paneeltekst(Arbeeld::Nederland);
    assert_eq!(nl.regels.iter().map(|r| r.getal).sum::<u16>(), 12, "elke Provincie heeft één grootste Partij");
    let nh = p.0.paneeltekst(NH);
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

#[test]
fn de_studiocamera_blijft_op_zijn_plek_en_binnen_het_beeld() {
    for s in studio().standen {
        assert_eq!(zweef(s.stand, s.overscan, 0.0), s.stand, "begint vanuit stilstand");
        for i in 0..1200 {
            let z = zweef(s.stand, s.overscan, i as f32 * 0.1);
            assert!(z.positie == s.stand.positie && binnen(s.stand, s.overscan, z), "{i}");
        }
        let ver = Camerastand { positie: [9.0; 3], draai: 2.0, helling: -1.0, beeldhoek: 0.05 };
        let v = op_statief(s.stand, s.overscan, ver);
        assert!(v.positie == s.stand.positie && binnen(s.stand, s.overscan, v));
        let wijd = op_statief(s.stand, s.overscan, Camerastand { beeldhoek: 2.0, ..s.stand });
        assert_eq!(wijd.beeldhoek, s.stand.beeldhoek);
    }
}

#[test]
fn bewegen_aan_laat_ook_de_camera_van_live_bewegen() {
    let mut p = Proef::nieuw();
    p.take(Arbeeld::Nederland, Some("studio-6"));
    let sinds = p.0.camera.sinds;
    p.doe(Opdracht::ZetStudiobeweging { aan: true }).unwrap();
    assert!(p.0.camera.sinds > sinds && p.0.ether_ar.is_some());
    assert!(matches!(p.0.standpunt("studio-6").unwrap().na_aankomst, NaAankomst::Statief { zweeft: true, .. }));
    // na een herstart van de server blijft de keuze staan
    p.0.gebruik_studio(Some(studio()));
    assert!(p.0.studio.as_ref().unwrap().beweegt);
}

#[test]
fn een_camera_met_bewegend_beeld_gaat_live_zoals_een_vaste() {
    let mut p = Proef::nieuw();
    p.take(NH, Some("camera-1"));
    assert_eq!((p.0.ether_ar, p.0.camera.standpunt.as_str()), (Some(NH), "camera-1"));
    assert_eq!((camera_van_sleutel("camera-1"), camera_van_sleutel("studio-6")), (Some(1), None));
    // de tracking bepaalt de stand: vanzelf bewegen is er alleen voor de vaste camera's
    p.doe(Opdracht::ZetStudiobeweging { aan: true }).unwrap();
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

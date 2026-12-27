//! Het Provincierondje: vanzelf langs de Provincies, in een eigen volgorde.

use gedeeld::ar::{Arbeeld, Studio};
use gedeeld::cijfers::Invoer;
use gedeeld::kaart::{NEDERLAND, provinciesleutel};
use gedeeld::onderdeel::Onderdeel::{self, PV20, PV25, PV27};
use gedeeld::{Graphic, Herkomst, Kaartbeeld, Opdracht, Stand, Stoelbeeld, Stoelbron, Uitzendmodus, Weigering};

const CIJFERS: &str = include_str!("../../../../cijfers/repetitie-ps-2027/04-00-volledig/20-stand.json");
const STEMWAARDEN: &str = include_str!("../../../../cijfers/repetitie-ps-2027/15-stemwaarden.json");
const PARTIJEN: &str = include_str!("../../../../cijfers/repetitie-ps-2027/10-partijen.json");

struct Proef(Stand, u64);

impl Proef {
    fn nieuw() -> Proef {
        let mut p = Proef(Stand::default(), 0);
        p.doe(Opdracht::ZetUitzendmodus { modus: Uitzendmodus::ProvincialeStaten }).unwrap();
        let studio: Studio = serde_json::from_value(serde_json::json!({
            "naam": "Proefstudio",
            "standen": [{"nummer": 6, "naam": "Tafel", "overscan": 1.15, "stand": {"positie": [2.0, 1.7, 6.5], "draai": 0.3, "helling": 0.0, "beeldhoek": 0.26}}]
        })).unwrap();
        p.0.gebruik_studio(Some(studio));
        for json in [PARTIJEN, STEMWAARDEN, CIJFERS] {
            p.0.cijfers.lees_invoer("proef.json", "20:00", &serde_json::from_str::<Invoer>(json).unwrap());
        }
        p.0.herbereken_doorrekening(1);
        p.doe(Opdracht::ZetRonde { volgorde: vec![PV27, PV20, PV25], seconden: 8, herhaal: false }).unwrap();
        p
    }

    /// Elke Opdracht komt een seconde na de vorige.
    fn doe(&mut self, o: Opdracht) -> Result<(), Weigering> {
        self.1 += 1;
        self.0.voer_uit(&o, &Herkomst { door: "Regie", volgnummer: self.1, tijd_ms: self.1 * 1000 })
    }

    fn live(&self) -> &str {
        &self.0.camera.standpunt
    }
}

fn op_kaart(o: Onderdeel) -> String {
    provinciesleutel(o)
}

#[test]
fn het_rondje_gaat_in_de_gekozen_volgorde_en_eindigt_bij_nederland() {
    let mut p = Proef::nieuw();
    p.doe(Opdracht::StartRonde { op_tafel: false }).unwrap();
    for o in [PV27, PV20, PV25] {
        assert_eq!(p.live(), op_kaart(o));
        assert!(p.0.ether.is_some(), "met de uitslag erbij");
        let stap = p.0.ronde.loopt.unwrap();
        assert_eq!(p.0.ronde.is_om(stap.sinds_ms + 7_999), None);
        assert_eq!(p.0.ronde.is_om(stap.sinds_ms + 8_000), Some(stap.index));
        p.doe(Opdracht::RondeVerder { index: stap.index }).unwrap();
        // een tweede klok die te laat komt, slaat geen Provincie over
        assert_eq!(p.doe(Opdracht::RondeVerder { index: stap.index }), Err(Weigering::GeenRonde));
    }
    assert_eq!((p.live(), p.0.ether.is_none(), p.0.ronde.loopt), (NEDERLAND, true, None));
    p.doe(Opdracht::ZetRonde { volgorde: vec![PV27, PV20], seconden: 1, herhaal: true }).unwrap();
    assert_eq!(p.0.ronde.seconden, gedeeld::ronde::RONDE_MIN_S);
    p.doe(Opdracht::StartRonde { op_tafel: true }).unwrap();
    assert_eq!(p.0.ether_ar.clone(), Some(Arbeeld::Provincie { provincie: PV27 }));
    p.doe(Opdracht::StapRonde { vooruit: true }).unwrap();
    p.doe(Opdracht::StapRonde { vooruit: true }).unwrap();
    assert_eq!((p.0.ether_ar.clone(), p.0.ronde.loopt.unwrap().index), (Some(Arbeeld::Provincie { provincie: PV27 }), 0), "begint opnieuw");
}

#[test]
fn volledig_beeld_houdt_het_rondje_en_zelf_ingrijpen_stopt_het() {
    let mut p = Proef::nieuw();
    p.doe(Opdracht::StartRonde { op_tafel: true }).unwrap();
    p.doe(Opdracht::ZetArVolledig { aan: true }).unwrap();
    assert!(!p.0.ronde.loopt.unwrap().op_tafel);
    p.doe(Opdracht::StapRonde { vooruit: true }).unwrap();
    assert_eq!(p.live(), op_kaart(PV20));
    p.doe(Opdracht::PauzeerRonde { aan: true }).unwrap();
    assert_eq!(p.0.ronde.is_om(u64::MAX), None);
    p.doe(Opdracht::StapRonde { vooruit: false }).unwrap();
    assert!(p.0.ronde.loopt.unwrap().pauze, "stappen haalt de pauze er niet af");
    // iets klaarzetten mag, dat zie je nog niet; Take neemt het over
    p.doe(Opdracht::ZetProvincieKlaar { provincie: Some(PV25) }).unwrap();
    p.doe(Opdracht::StapRonde { vooruit: true }).unwrap();
    assert!(p.0.klaar.is_some() && p.0.ronde.loopt.is_some());
    assert_eq!(p.live(), op_kaart(PV20));
    p.doe(Opdracht::Toon { versie: None }).unwrap();
    assert_eq!((p.live().to_owned(), p.0.ronde.loopt), (op_kaart(PV25), None));
    assert_eq!(p.doe(Opdracht::StapRonde { vooruit: true }), Err(Weigering::GeenRonde));
}

#[test]
fn stoelen_of_kaart_direct_kleuren_en_kleur_uit_stoppen_het_rondje() {
    let los = || Stoelbeeld {
        bron: Stoelbron::Los { kleuren: vec!["#d4202c".parse().unwrap(); 75] },
        overgang: None,
        kleurkracht: None,
        label: None,
    };
    for opdracht in [
        Opdracht::ZetStoelbeeldDirect { stoelbeeld: los() },
        Opdracht::ZetKaartbeeldDirect { kaartbeeld: Some(Kaartbeeld::default()) },
        Opdracht::ZetKaartbeeldDirect { kaartbeeld: None },
        Opdracht::KleurUit,
    ] {
        let mut p = Proef::nieuw();
        p.doe(Opdracht::ZetStoelbeeldDirect { stoelbeeld: los() }).unwrap();
        p.doe(Opdracht::StartRonde { op_tafel: false }).unwrap();
        p.doe(Opdracht::StapRonde { vooruit: true }).unwrap();
        assert!(p.0.ronde.loopt.is_some(), "het rondje loopt door op zijn eigen stappen");
        p.doe(opdracht.clone()).unwrap();
        assert_eq!(p.0.ronde.loopt, None, "{opdracht:?}");
        assert_eq!(p.live(), op_kaart(PV20), "wat live is, blijft staan");
    }
    // een weigering stopt niets
    let mut p = Proef::nieuw();
    p.doe(Opdracht::StartRonde { op_tafel: false }).unwrap();
    assert_eq!(p.doe(Opdracht::KleurUit), Err(Weigering::KleurAlUit));
    assert!(p.0.ronde.loopt.is_some());
}

#[test]
fn een_andere_volgorde_tijdens_het_rondje_blijft_bij_dezelfde_provincie() {
    let mut p = Proef::nieuw();
    p.doe(Opdracht::StartRonde { op_tafel: false }).unwrap();
    p.doe(Opdracht::StapRonde { vooruit: true }).unwrap();
    p.doe(Opdracht::ZetRonde { volgorde: vec![PV25, PV27, PV20, PV25], seconden: 9, herhaal: false }).unwrap();
    assert_eq!((p.0.ronde.volgorde.len(), p.0.ronde.loopt.unwrap().index), (3, 2));
    assert_eq!(p.doe(Opdracht::ZetRonde { volgorde: vec![], seconden: 9, herhaal: false }), Err(Weigering::LegeRonde));
    assert_eq!(
        p.doe(Opdracht::ZetRonde { volgorde: vec![Onderdeel::EersteKamer], seconden: 9, herhaal: false }),
        Err(Weigering::GeenProvincieInRonde)
    );
}

#[test]
fn partijen_kiezen_werkt_door_in_live_en_in_de_presets() {
    let mut p = Proef::nieuw();
    let partijen = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    p.doe(Opdracht::KiesPartijen { partijen: partijen(&["d66", "cda"]) }).unwrap();
    let set = p.0.cijfers.set("doorrekening").or_else(|| p.0.cijfers.hoogste_set(Onderdeel::EersteKamer)).unwrap().id.clone();
    let balk = Graphic::Coalitiebalk { set: set.clone(), partijen: partijen(&["cda", "d66"]), cijfers: None, zonder_tk_context: false };
    p.doe(Opdracht::BewaarPresetUitgebreid {
        naam: None, graphic: Some(balk), standpunt: None, stoelbeeld: None, kaartbeeld: None, ar: None, nieuwste_cijfers: false,
        overgang: None, overvloei_ms: None,
    }).unwrap();
    p.doe(Opdracht::ZetKlaar { graphic: Graphic::Kabinetsstand { set, cijfers: None }, standpunt: None }).unwrap();
    p.doe(Opdracht::Toon { versie: None }).unwrap();
    let voor = p.0.ether.as_ref().unwrap().versie;
    p.doe(Opdracht::KiesPartijen { partijen: partijen(&["d66", "cda", "vvd"]) }).unwrap();
    let ether = p.0.ether.as_ref().unwrap();
    assert!(ether.versie > voor);
    assert_eq!(ether.graphic.zetelstand().unwrap().kabinet.as_ref().unwrap().len(), 3);
    assert!(p.0.staat_klaar_in_beeld(), "Volgende en Live blijven gelijk");
    assert!(matches!(&p.0.presets[0].graphic, Graphic::Coalitiebalk { partijen, .. } if partijen.len() == 3));
}

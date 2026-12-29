//! Miniaturen: het kleine beeld van een keuze hoort altijd bij de cijfers van nu, en verandert niet door iets wat er niet
//! op te zien is. De Partijen en sets hier zijn voorbeeldgegevens.

use gedeeld::cijfers::Invoer;
use gedeeld::kaart::Wereld;
use gedeeld::miniatuur::{FILMBEELDEN, dag, geldige_sleutel};
use gedeeld::{Graphic, Herkomst, Indeling, Kaartbeeld, Kaartmodus, Opdracht, Stand, Stoelbeeld, Stoelbron, Uitzendmodus};

struct Proef {
    stand: Stand,
    volgnummer: u64,
}

impl Proef {
    fn nieuw() -> Self {
        let mut p = Proef { stand: Stand::default(), volgnummer: 0 };
        p.cijfers(80);
        p
    }

    fn doe(&mut self, o: Opdracht) {
        self.volgnummer += 1;
        let h = Herkomst { door: "Regie links", volgnummer: self.volgnummer, tijd_ms: self.volgnummer * 60_000 };
        self.stand.voer_uit(&o, &h).unwrap_or_else(|e| panic!("{e}: {o:?}"));
    }

    fn cijfers(&mut self, alfa: u16) {
        let json = format!(
            r##"{{ "partijen": [
                {{ "sleutel": "alfa", "naam": "Alfa", "kort": "ALFA", "kleur": "#1155cc" }},
                {{ "sleutel": "beta", "naam": "Beta", "kort": "BETA", "kleur": "#d33b2c" }} ],
              "sets": [ {{ "id": "uitslag", "soort": "uitslag", "label": "Uitslag",
                "zetels": {{ "alfa": {alfa}, "beta": {} }} }} ] }}"##,
            150 - alfa
        );
        self.doe(Opdracht::LeesInvoer { bestand: "cijfers.json".into(), ontvangen: "21.00".into(), invoer: Invoer::uit_json(&json) });
    }

    fn sleutel(&self, o: &Opdracht) -> String {
        self.stand.miniatuur(o, 0).unwrap_or_else(|e| panic!("{e}: {o:?}")).sleutel
    }
}

fn zetelverdeling() -> Graphic {
    Graphic::Zetelverdeling {
        set: "uitslag".into(),
        namen: true,
        zetels: true,
        restzetel_voetnoot: false,
        indeling: Indeling::Uitslagindeling,
        kabinetsteller: false,
        cijfers: None,
    }
}

fn preset(graphic: Graphic, nieuwste_cijfers: bool) -> Opdracht {
    Opdracht::BewaarPresetUitgebreid {
        naam: None,
        graphic: Some(graphic),
        standpunt: None,
        stoelbeeld: None,
        kaartbeeld: None,
        ar: None,
        nieuwste_cijfers,
        overgang: None,
        overvloei_ms: None,
    }
}

fn titel(kop: &str) -> Graphic {
    Graphic::Titelkaart { kop: kop.into(), regel: String::new() }
}

const EERSTE: Opdracht = Opdracht::ZetPresetKlaar { nummer: 1 };

#[test]
fn andere_cijfers_geven_een_andere_miniatuur() {
    let mut p = Proef::nieuw();
    p.doe(preset(zetelverdeling(), true));
    let voor = p.sleutel(&EERSTE);
    assert!(geldige_sleutel(&voor), "{voor}");
    p.cijfers(81);
    let na = p.sleutel(&EERSTE);
    assert_ne!(voor, na, "één Zetel verschil is een ander beeld");
    assert_eq!(na, p.sleutel(&EERSTE), "zonder verandering blijft het dezelfde");
}

#[test]
fn een_favoriet_met_vaste_cijfers_houdt_haar_miniatuur() {
    let mut p = Proef::nieuw();
    p.doe(Opdracht::ZetKlaar { graphic: zetelverdeling(), standpunt: None });
    let vast = p.stand.klaar.clone().unwrap().graphic;
    p.doe(preset(vast, false));
    let voor = p.stand.miniatuur(&EERSTE, 0).unwrap();
    assert!(voor.stand.klaar.is_some());
    // of de Preset meegaat met nieuwe cijfers, beslist de Preset: de Miniatuur volgt wat klaarzetten doet
    p.cijfers(81);
    let na = p.stand.miniatuur(&EERSTE, 0).unwrap();
    assert_eq!(voor.sleutel == na.sleutel, voor.stand.klaar.unwrap().graphic == na.stand.klaar.unwrap().graphic);
}

#[test]
fn wat_er_live_of_klaar_staat_verandert_geen_miniatuur() {
    let mut p = Proef::nieuw();
    p.doe(preset(titel("Welkom"), false));
    let camera = Opdracht::ZetCameraKlaar { letter: Some("D".into()) };
    let voor = (p.sleutel(&EERSTE), p.sleutel(&camera));
    p.doe(Opdracht::ZetKlaar { graphic: zetelverdeling(), standpunt: None });
    p.doe(Opdracht::Toon { versie: None });
    p.doe(Opdracht::KiesStandpunt { letter: "G".into(), knip: false });
    p.doe(Opdracht::ZetStoelbeeldKlaar { stoelbeeld: Some(Stoelbeeld { bron: Stoelbron::Uit, label: None, overgang: None, kleurkracht: None }) });
    p.doe(preset(titel("Tweede"), false));
    assert_eq!((p.sleutel(&EERSTE), p.sleutel(&camera)), voor);
    // een camera laat een lege Zaal zien, dus ook nieuwe cijfers maken niets uit
    p.cijfers(90);
    assert_eq!(p.sleutel(&camera), voor.1);
}

#[test]
fn de_stand_zelf_verandert_niet_door_een_miniatuur() {
    let mut p = Proef::nieuw();
    p.doe(preset(zetelverdeling(), true));
    p.doe(EERSTE);
    let voor = p.stand.clone();
    p.sleutel(&Opdracht::KiesGraphic { graphic: titel("Proef") });
    assert_eq!(p.stand, voor);
}

#[test]
fn een_andere_vormgeving_telt_mee_maar_alleen_die_van_deze_graphic() {
    let mut p = Proef::nieuw();
    p.doe(preset(titel("Welkom"), false));
    p.doe(preset(zetelverdeling(), true));
    let tweede = Opdracht::ZetPresetKlaar { nummer: 2 };
    let voor = (p.sleutel(&EERSTE), p.sleutel(&tweede));
    let mut sjabloon = p.stand.sjabloon("titelkaart").unwrap().into_owned();
    sjabloon.snelheid += 5;
    p.doe(Opdracht::ZetSjabloon { sjabloon });
    assert_ne!(p.sleutel(&EERSTE), voor.0);
    assert_eq!(p.sleutel(&tweede), voor.1);
}

#[test]
fn een_beweging_krijgt_een_filmstrook_en_een_standpunt_een_beeld() {
    let p = Proef::nieuw();
    let bij = |letter: &str| p.stand.miniatuur(&Opdracht::ZetCameraKlaar { letter: Some(letter.into()) }, 0).unwrap();
    let vast = bij("A");
    assert_eq!((vast.punten.len(), vast.beelden()), (1, 1));
    let rit = bij("Q");
    assert_eq!(rit.beelden(), FILMBEELDEN);
    let baan = p.stand.camerarit("Q").unwrap().baan();
    assert_eq!((rit.punten[0].stand, rit.punten.last().unwrap().stand), (baan.standen[0], *baan.standen.last().unwrap()));
    // een favoriet met een beweging toont waar ze begint, net als het Voorbeeld
    let mut p = Proef::nieuw();
    p.doe(Opdracht::BewaarPresetUitgebreid {
        naam: None,
        graphic: None,
        standpunt: Some("Q".into()),
        stoelbeeld: None,
        kaartbeeld: None,
        ar: None,
        nieuwste_cijfers: false,
        overgang: None,
        overvloei_ms: None,
    });
    let favoriet = p.stand.miniatuur(&EERSTE, 0).unwrap();
    assert_eq!((favoriet.punten.len(), favoriet.punten[0].stand), (1, baan.standen[0]));
}

#[test]
fn op_de_kaart_telt_elk_cijfer_mee() {
    let mut p = Proef::nieuw();
    p.doe(Opdracht::ZetUitzendmodus { modus: Uitzendmodus::ProvincialeStaten });
    let kaart = |kaartbeeld| Opdracht::ZetKaartKlaar { standpunt: "kaart-NL".into(), kaartbeeld };
    let grootste = kaart(Kaartbeeld { modus: Kaartmodus::GrootstePartij, legenda: true, labels: true, ..Kaartbeeld::default() });
    let m = p.stand.miniatuur(&grootste, 0).unwrap();
    assert_eq!(m.punten[0].wereld, Wereld::Kaart);
    p.cijfers(81);
    assert_ne!(p.sleutel(&grootste), m.sleutel);
}

#[test]
fn alleen_iets_klaarzetten_heeft_een_miniatuur() {
    let p = Proef::nieuw();
    for o in [
        Opdracht::Toon { versie: None },
        Opdracht::AllesUit,
        Opdracht::WisPreset { nummer: 1 },
        Opdracht::ZetCameraKlaar { letter: None },
        EERSTE,
    ] {
        assert!(p.stand.miniatuur(&o, 0).is_err(), "{o:?}");
    }
}

#[test]
fn de_renderer_rekent_dezelfde_sleutel_uit_na_de_reis_over_de_draad() {
    let mut p = Proef::nieuw();
    p.doe(preset(zetelverdeling(), true));
    p.doe(Opdracht::ZetUitzendmodus { modus: Uitzendmodus::ProvincialeStaten });
    let mut terug: Stand = serde_json::from_str(&serde_json::to_string(&p.stand).unwrap()).unwrap();
    terug.zaalprofiel = p.stand.zaalprofiel.clone();
    for o in [
        Opdracht::ZetCameraKlaar { letter: Some("Q".into()) },
        Opdracht::ZetKaartKlaar { standpunt: "kaart-NL".into(), kaartbeeld: Kaartbeeld::default() },
    ] {
        assert_eq!(terug.miniatuur(&o, 0).unwrap().sleutel, p.sleutel(&o), "{o:?}");
    }
}

#[test]
fn een_dag_begint_om_middernacht_en_een_sleutel_is_een_veilige_bestandsnaam() {
    let uur = 3_600_000;
    assert_eq!((dag(23 * uur), dag(25 * uur)), (0, 24 * uur));
    for fout in ["", "../../etc/passwd", "ABCDEF0123456789", "0123456789abcde", "0123456789abcdefg"] {
        assert!(!geldige_sleutel(fout), "{fout}");
    }
}

//! Eén tabel met elke soort camerasleutel: of hij bestaat, waar hij past, hoe hij heet, waar hij
//! begint en wat elke Opdracht ermee doet. Een nieuwe soort beweging begint hier met een regel.

use gedeeld::camera::{self, CameraProfiel, Camerastand};
use gedeeld::cijfers::Invoer;
use gedeeld::kamer::{Foto, Fractie, Kamerlid};
use gedeeld::persoonskaart::{Extra, Wie};
use gedeeld::sjabloon::vast_sjabloon;
use gedeeld::stoelenplan::{Bezetting, Stoelenplan};
use gedeeld::{Graphic, Herkomst, Opdracht, Stand, Uitzendmodus, Weigering};

#[derive(Clone)]
struct Proef(Stand, u64);

impl Proef {
    /// Met een eigen Standpunt E1, een eigen Camerarit R1, een set van 150 Zetels en één Kamerlid
    /// op Stoel 2-3-1.
    fn new(modus: Uitzendmodus) -> Self {
        let mut p = Proef(Stand::default(), 0);
        p.doe(Opdracht::ZetUitzendmodus { modus }).unwrap();
        let invoer = Invoer::uit_json(
            r##"{
                "partijen": [
                    { "sleutel": "rood", "naam": "Rode Partij", "kort": "ROOD", "kleur": "#d4202c" },
                    { "sleutel": "blauw", "naam": "Blauwe Partij", "kort": "BLAUW", "kleur": "#1e64c8" }
                ],
                "sets": [
                    { "id": "exitpoll", "soort": "exitpoll", "label": "Exitpoll", "zetels": { "rood": 40, "blauw": 110 } }
                ]
            }"##,
        );
        p.doe(Opdracht::LeesInvoer { bestand: "proef.json".into(), ontvangen: "nu".into(), invoer }).unwrap();
        let sanne = Kamerlid {
            id: "sanne".into(),
            roepnaam: "Sanne".into(),
            initialen: "S.".into(),
            tussenvoegsel: None,
            achternaam: "Vries".into(),
            fractie: "rood-f".into(),
            zetel: "z".into(),
            fractievoorzitter: false,
            van: "2025-11-12".into(),
            geboortedatum: None,
            geboorteplaats: None,
            woonplaats: None,
            foto: Foto::Geen,
            in_de_kamer_sinds: None,
            kieslijst: None,
        };
        p.doe(Opdracht::LeesKamer {
            opgehaald: "nu".into(),
            peildatum: "2026-11-22".into(),
            kamerleden: vec![sanne],
            fracties: vec![Fractie { id: "rood-f".into(), afkorting: "ROOD".into(), naam: "Rode Partij".into(), zetels: 1 }],
        })
        .unwrap();
        let stoelenplan = Stoelenplan {
            kamerperiode: "2025".into(),
            bron: String::new(),
            stoelen: vec![Bezetting { vak: 2, rij: 3, nummer: 1, kamerlid: Some("sanne".into()), naam: "Sanne Vries".into() }],
        };
        p.doe(Opdracht::LeesStoelenplan { bestand: "proef.json".into(), stoelenplan }).unwrap();
        let stand = Some(Camerastand::uit_graden([1.0, 2.5, -4.0], 10.0, -8.0, 50.0));
        p.doe(Opdracht::BewaarStandpunt { naam: "Close-up".into(), stand }).unwrap();
        p.doe(Opdracht::ZetOefenen { aan: true }).unwrap();
        p.doe(Opdracht::ZetOpnemen { aan: true, voor: None, opname: None }).unwrap();
        let opname = Some((0..=200).map(|i| [i as f32 / 100.0, 2.0, -3.0, 0.0, 0.0, 0.9]).collect());
        p.doe(Opdracht::ZetOpnemen { aan: false, voor: None, opname }).unwrap();
        p.doe(Opdracht::ZetOefenen { aan: false }).unwrap();
        p
    }

    fn doe(&mut self, o: Opdracht) -> Result<(), Weigering> {
        self.1 += 1;
        let h = Herkomst { door: "Proef", volgnummer: self.1, tijd_ms: 0 };
        self.0.voer_uit(&o, &h)
    }

    /// Dezelfde Stand na nog een Opdracht, om te kijken wat er zou gebeuren.
    fn na(&self, o: Opdracht) -> Result<Stand, Weigering> {
        let mut p = self.clone();
        p.doe(o).map(|()| p.0)
    }

    fn met_klaar(mut self, g: Graphic) -> Self {
        self.doe(Opdracht::ZetKlaar { graphic: g, standpunt: Some(camera::BLIJF.into()) }).unwrap();
        self
    }

    fn met_ether(self, g: Graphic) -> Self {
        let mut p = self.met_klaar(g);
        p.doe(Opdracht::Toon { versie: None }).unwrap();
        p.doe(Opdracht::WisKlaar).unwrap();
        p
    }

    fn kies(&self, letter: &str) -> Result<String, Weigering> {
        self.na(Opdracht::KiesStandpunt { letter: letter.into(), knip: false }).map(|s| s.camera.standpunt)
    }

    fn zet_klaar(&self, letter: &str) -> Result<String, Weigering> {
        self.na(Opdracht::ZetCameraKlaar { letter: Some(letter.into()) }).map(|s| s.camera.klaar_standpunt.unwrap())
    }

    fn probeer(&self, letter: &str) -> Result<String, Weigering> {
        self.na(Opdracht::ProbeerInVoorbeeld { letter: letter.into() }).map(|s| s.camera.proef.unwrap().letter)
    }

    /// Of een Sjabloon met dit profiel de sleutel aanneemt, en hoe hij heet in de weigering.
    fn past(&self, letter: &str, sjabloon: &str) -> Result<(), String> {
        let mut s = vast_sjabloon(sjabloon).unwrap();
        s.standpunt = Some(letter.into());
        match self.na(Opdracht::ZetSjabloon { sjabloon: s }) {
            Ok(_) => Ok(()),
            Err(Weigering::StandpuntPastNiet { standpunt, .. }) => Err(standpunt),
            Err(e) => panic!("{letter} in {sjabloon}: {e}"),
        }
    }

    /// Sleutel, KiesStandpunt, ZetCameraKlaar, ProbeerInVoorbeeld, Sjablonen waar hij past, naam,
    /// wereld, en het begin (plek in centimeter, beeldhoek in graden).
    fn regel(&self, letter: &str) -> String {
        let doe = |uit: Result<String, Weigering>| match uit {
            Ok(l) if l == letter => "gaat".into(),
            Ok(l) => l,
            Err(Weigering::OnbekendStandpunt(l)) if l == letter => "onbekend".into(),
            Err(Weigering::NietsInBeeld) => "niets in beeld".into(),
            Err(Weigering::BewegingZonderDoel { .. }) => "zonder doel".into(),
            Err(e) => e.to_string(),
        };
        // elk profiel heeft een vast Sjabloon, behalve die van een Graphic: PersoonMetStoel,
        // PersoonZonderStoel, AlgemeenMetPartij en Kaart
        let sjablonen = [
            ("Pa", "partij-uitgelicht"), ("Pe", "persoonskaart"), ("He", "zetelverdeling"), ("Co", "coalitie"),
            ("Bo", "zetelbalk"), ("Gr", "uitslag-per-partij"), ("Al", "titelkaart"),
        ];
        let bestaat = !matches!(self.past_of_onbekend(letter), Err(Weigering::OnbekendStandpunt(_)));
        let (mut past, mut naam) = (Vec::new(), None);
        if bestaat {
            for (kort, id) in sjablonen {
                match self.past(letter, id) {
                    Ok(()) => past.push(kort),
                    Err(n) => naam = Some(n),
                }
            }
        }
        let (wereld, provincie) = self.0.wereld_en_provincie_van(letter);
        let begin = self.0.camerastand_van(letter).map_or("-".into(), |s| {
            let [x, y, z] = s.positie.map(|v| (v * 100.0).round() as i32);
            format!("{x},{y},{z} {}", s.beeldhoek.to_degrees().round())
        });
        [
            letter.into(),
            doe(self.kies(letter)),
            doe(self.zet_klaar(letter)),
            doe(self.probeer(letter)),
            past.join(" "),
            naam.unwrap_or("-".into()),
            provincie.map_or(format!("{wereld:?}"), |p| format!("{wereld:?} {p:?}")),
            begin,
        ]
        .join(" | ")
    }

    fn past_of_onbekend(&self, letter: &str) -> Result<Stand, Weigering> {
        let mut s = vast_sjabloon("titelkaart").unwrap();
        s.standpunt = Some(letter.into());
        self.na(Opdracht::ZetSjabloon { sjabloon: s })
    }

    #[track_caller]
    fn toets(&self, tabel: &str) {
        let verwacht: Vec<&str> = tabel.trim().lines().map(str::trim).collect();
        let kreeg: Vec<String> = verwacht.iter().map(|r| self.regel(r.split(" | ").next().unwrap())).collect();
        assert_eq!(kreeg.join("\n"), verwacht.join("\n"));
    }
}

fn partij_uitgelicht() -> Graphic {
    Graphic::PartijUitgelicht { set: "exitpoll".into(), partij: "rood".into(), cijfers: None, zonder_verloopgrafiek: false }
}

fn persoonskaart() -> Graphic {
    Graphic::Persoonskaart { wie: Wie::Kamerlid { id: "sanne".into() }, regel: String::new(), extra: Extra::default(), gegevens: None }
}

fn titelkaart() -> Graphic {
    Graphic::Titelkaart { kop: "Voorbeeldgegevens".into(), regel: String::new() }
}

#[test]
fn elke_sleutel_in_de_tweede_kamer() {
    Proef::new(Uitzendmodus::TweedeKamer).toets(
        "\
         A | gaat | gaat | gaat | Pa Pe He Co Gr Al | Totaal vanaf voorzitter | Zaal | 0,1300,1100 48
         G | gaat | gaat | gaat | Pa He Co Bo Gr Al | Bovenaf | Zaal | 0,1350,480 66
         E1 | gaat | gaat | gaat | Pe He Co Bo Gr Al | Close-up | Zaal | 100,250,-400 50
         Q | gaat | gaat | gaat | He Co Al | Onthulling | Zaal | 0,300,100 54
         R1 | gaat | gaat | gaat | Pe He Co Bo Gr Al | Camerarit 1 | Zaal | 0,200,-300 52
         blijf | onbekend | gaat | onbekend | Pa Pe He Co Bo Gr Al | - | Zaal | 0,1300,1100 48
         boven-het-paneel | gaat | gaat | gaat | Bo | Totaal boven het paneel | Zaal | 0,1060,1220 51
         aanschuiven | niets in beeld | zonder doel | onbekend | Pa | Aanschuiven naar de Partij | Zaal | -
         partij-boog | niets in beeld | zonder doel | onbekend | Pa | Boog om de Partij | Zaal | -
         partij-vast | niets in beeld | zonder doel | onbekend | Pa | Vast shot op de Partij | Zaal | -
         aanschuiven-40-65 | gaat | gaat | gaat | Pa | Aanschuiven naar de Partij | Zaal | -443,318,71 40
         partij-boog-40-65 | gaat | gaat | gaat | Pa | Boog om de Partij | Zaal | -107,323,16 40
         partij-langs-0-149 | gaat | gaat | gaat | Pa | Langs de banken van de Partij | Zaal | -226,255,109 38
         partij-boog-0-150 | onbekend | onbekend | onbekend |  | - | Zaal | -
         partij-boog-65-40 | onbekend | onbekend | onbekend |  | - | Zaal | -
         partij-boog-x | onbekend | onbekend | onbekend |  | - | Zaal | -
         stoel-shot | niets in beeld | zonder doel | onbekend | Pe | Shot op de eigen Stoel | Zaal | -
         stoel-langs | niets in beeld | zonder doel | onbekend | Pe | Langs de Stoel glijden | Zaal | -
         stoel-2-3-1 | gaat | gaat | gaat | Pe | Shot op de eigen Stoel | Zaal | 530,199,-205 22
         stoel-langs-2-3-1 | gaat | gaat | gaat | Pe | Langs de Stoel glijden | Zaal | 461,199,-248 22
         stoel-9-9-9 | onbekend | onbekend | onbekend |  | - | Zaal | -
         stoel-langs-9-9-9 | onbekend | onbekend | onbekend |  | - | Zaal | -
         stoel-shot-2-3-1 | onbekend | onbekend | onbekend |  | - | Zaal | -
         zaal-opbouw | gaat | gaat | gaat | He | Push-in met de Opbouw | Zaal | 0,1360,1360 48
         zaal-boog | gaat | gaat | gaat | He | Rustige totaalboog | Zaal | -280,1300,1140 49
         coalitie-grens | gaat | gaat | gaat | Co | Coalitie richting de 76-grens | Zaal | -426,1091,931 47
         coalitie-bovenaf | gaat | gaat | gaat | Co | Hoog op coalitie en 76-lijn | Zaal | 0,1350,480 66
         paneel-zweef | gaat | gaat | gaat | Bo | Rustig zweven boven het paneel | Zaal | -240,1080,1240 51
         kaart-PV26 | onbekend | onbekend | onbekend |  | - | Zaal | -
         studio-7 | onbekend | onbekend | onbekend |  | - | Zaal | -
         E2 | onbekend | onbekend | onbekend |  | - | Zaal | -
         onzin | onbekend | onbekend | onbekend |  | - | Zaal | -",
    );
}

#[test]
fn elke_sleutel_in_de_eerste_kamer() {
    Proef::new(Uitzendmodus::ProvincialeStaten).toets(
        "\
         A | gaat | gaat | gaat | Pa Pe He Co Gr Al | Totaal vanaf voorzitter | Zaal | 100,500,800 48
         E1 | gaat | gaat | gaat | Pe He Co Bo Gr Al | Close-up | Zaal | 100,250,-400 50
         Q | gaat | gaat | gaat | He Co Al | Onthulling | Zaal | 100,140,100 49
         blijf | onbekend | gaat | onbekend | Pa Pe He Co Bo Gr Al | - | Zaal | 100,500,800 48
         boven-het-paneel | gaat | gaat | gaat | Bo | Totaal boven het paneel | Zaal | 100,500,800 51
         partij-boog-0-74 | gaat | gaat | gaat | Pa | Boog om de Partij | Zaal | 154,205,-217 40
         partij-boog-0-75 | onbekend | onbekend | onbekend |  | - | Zaal | -
         stoel-1-1-1 | onbekend | onbekend | onbekend |  | - | Zaal | -
         zaal-opbouw | gaat | gaat | gaat | He | Push-in met de Opbouw | Zaal | 116,567,931 48
         coalitie-grens | gaat | gaat | gaat | Co | Coalitie richting de 38-grens | Zaal | -25,424,657 48
         paneel-indalen | gaat | gaat | gaat | Bo | Indalen boven het paneel | Zaal | 89,637,715 51
         kaart-NL | gaat | gaat | gaat |  | Nederland totaal | Kaart | -17000,75480,62987 18
         kaart-PV26 | gaat | gaat | gaat |  | Utrecht | Kaart PV26 | -3655,23753,21863 18",
    );
}

/// Waar een beweging zonder Partij of Stoel heen gaat, per Opdracht: kiezen, klaarzetten, proberen.
#[test]
fn een_gerichte_beweging_zoekt_haar_partij_of_stoel_bij_een_graphic() {
    let leeg = || Proef::new(Uitzendmodus::TweedeKamer);
    let gevallen = [
        ("niets", leeg()),
        ("Partij in Ether", leeg().met_ether(partij_uitgelicht())),
        ("Partij klaar", leeg().met_klaar(partij_uitgelicht())),
        ("Stoel in Ether", leeg().met_ether(persoonskaart())),
        ("Titelkaart klaar, Partij in Ether", leeg().met_ether(partij_uitgelicht()).met_klaar(titelkaart())),
        ("Stoel klaar, Partij in Ether", leeg().met_ether(partij_uitgelicht()).met_klaar(persoonskaart())),
        ("Titelkaart klaar", leeg().met_klaar(titelkaart())),
    ];
    let mut kreeg = Vec::new();
    for (naam, p) in gevallen {
        for letter in [camera::PARTIJ_BOOG, camera::STOEL_LANGS] {
            let tekst = |r: Result<String, Weigering>| r.unwrap_or_else(|e| format!("! {e}"));
            kreeg.push(format!("{naam} | {letter} | {} | {} | {}", tekst(p.kies(letter)), tekst(p.zet_klaar(letter)), tekst(p.probeer(letter))));
        }
    }
    let verwacht = [
        "niets | partij-boog | ! er staat geen Graphic in beeld | ! Boog om de Partij kan niet: er staat geen Graphic met een gekozen Partij klaar of in de Ether | ! er is geen Standpunt partij-boog",
        "niets | stoel-langs | ! er staat geen Graphic in beeld | ! Langs de Stoel glijden kan niet: er staat geen Graphic met een uitgelichte Stoel klaar of in de Ether | ! er is geen Standpunt stoel-langs",
        "Partij in Ether | partij-boog | partij-boog-0-39 | partij-boog-0-39 | partij-boog-0-39",
        "Partij in Ether | stoel-langs | ! Langs de Stoel glijden past niet bij deze Graphic: de Graphic in de Ether heeft geen uitgelichte Stoel | ! Langs de Stoel glijden kan niet: er staat geen Graphic met een uitgelichte Stoel klaar of in de Ether | aanschuiven-0-39",
        "Partij klaar | partij-boog | ! er staat geen Graphic in beeld | partij-boog-0-39 | partij-boog-0-39",
        "Partij klaar | stoel-langs | ! er staat geen Graphic in beeld | ! Langs de Stoel glijden kan niet: er staat geen Graphic met een uitgelichte Stoel klaar of in de Ether | aanschuiven-0-39",
        "Stoel in Ether | partij-boog | ! Boog om de Partij past niet bij deze Graphic: de Graphic in de Ether heeft geen gekozen Partij | ! Boog om de Partij kan niet: er staat geen Graphic met een gekozen Partij klaar of in de Ether | stoel-2-3-1",
        "Stoel in Ether | stoel-langs | stoel-langs-2-3-1 | stoel-langs-2-3-1 | stoel-langs-2-3-1",
        "Titelkaart klaar, Partij in Ether | partij-boog | partij-boog-0-39 | partij-boog-0-39 | A",
        "Titelkaart klaar, Partij in Ether | stoel-langs | ! Langs de Stoel glijden past niet bij deze Graphic: de Graphic in de Ether heeft geen uitgelichte Stoel | ! Langs de Stoel glijden kan niet: er staat geen Graphic met een uitgelichte Stoel klaar of in de Ether | A",
        "Stoel klaar, Partij in Ether | partij-boog | partij-boog-0-39 | partij-boog-0-39 | stoel-2-3-1",
        "Stoel klaar, Partij in Ether | stoel-langs | ! Langs de Stoel glijden past niet bij deze Graphic: de Graphic in de Ether heeft geen uitgelichte Stoel | stoel-langs-2-3-1 | stoel-langs-2-3-1",
        "Titelkaart klaar | partij-boog | ! er staat geen Graphic in beeld | ! Boog om de Partij kan niet: er staat geen Graphic met een gekozen Partij klaar of in de Ether | A",
        "Titelkaart klaar | stoel-langs | ! er staat geen Graphic in beeld | ! Langs de Stoel glijden kan niet: er staat geen Graphic met een uitgelichte Stoel klaar of in de Ether | A",
    ];
    assert_eq!(kreeg.join("\n"), verwacht.join("\n"));
}

/// De vier profielen zonder vast Sjabloon, met een sleutel uit elke familie.
#[test]
fn de_profielen_van_een_graphic_nemen_hun_eigen_families_aan() {
    let p = Proef::new(Uitzendmodus::TweedeKamer);
    let sleutels = [
        "A", "S", "G", "E1", "Q", "W", "R1", "blijf", "boven-het-paneel", "partij-boog", "partij-boog-40-65", "partij-boog-0-150",
        "stoel-langs", "stoel-2-3-1", "stoel-9-9-9", "zaal-boog", "coalitie-grens", "paneel-zweef", "onzin",
    ];
    let past = |profiel| sleutels.into_iter().filter(|l| p.0.cameradoel(l).is_some_and(|d| d.past_bij(profiel))).collect::<Vec<_>>().join(" ");
    let kreeg = [CameraProfiel::PersoonMetStoel, CameraProfiel::PersoonZonderStoel, CameraProfiel::AlgemeenMetPartij, CameraProfiel::Kaart].map(past);
    assert_eq!(kreeg, [
        "blijf stoel-langs stoel-2-3-1",
        "A S E1 W R1 blijf",
        "A S G E1 Q W R1 blijf partij-boog partij-boog-40-65",
        "blijf",
    ]);
}

/// Take stuurt de camera naar wat er klaarstaat: dat moet dus een echte plek zijn.
#[test]
fn een_klaargezette_beweging_gaat_naar_de_partij_of_stoel_van_de_graphic() {
    let leeg = || Proef::new(Uitzendmodus::TweedeKamer);
    let mut blauw = partij_uitgelicht();
    let Graphic::PartijUitgelicht { partij, .. } = &mut blauw else { unreachable!() };
    *partij = "blauw".into();
    // Take toont wat klaarstaat, dus dat gaat voor
    let mut p = leeg().met_ether(partij_uitgelicht()).met_klaar(blauw);
    p.doe(Opdracht::ZetCameraKlaar { letter: Some(camera::PARTIJ_BOOG.into()) }).unwrap();
    assert_eq!(p.0.camera.klaar_standpunt.as_deref(), Some("partij-boog-40-149"));
    p.doe(Opdracht::Toon { versie: None }).unwrap();
    assert_eq!(p.0.camera.standpunt, "partij-boog-40-149");

    // zonder Partij of Stoel verandert er niets
    let mut p = leeg().met_klaar(titelkaart());
    p.doe(Opdracht::ZetCameraKlaar { letter: Some("G".into()) }).unwrap();
    for (letter, tekst) in [
        (camera::PARTIJ_BOOG, "Boog om de Partij kan niet: er staat geen Graphic met een gekozen Partij klaar of in de Ether"),
        (camera::STOEL_LANGS, "Langs de Stoel glijden kan niet: er staat geen Graphic met een uitgelichte Stoel klaar of in de Ether"),
    ] {
        let fout = p.doe(Opdracht::ZetCameraKlaar { letter: Some(letter.into()) }).unwrap_err();
        assert_eq!(fout.to_string(), tekst);
        assert_eq!(p.0.camera.klaar_standpunt.as_deref(), Some("G"));
    }
    p.doe(Opdracht::ZetCameraKlaar { letter: None }).unwrap();
    assert_eq!(p.0.camera.klaar_standpunt, None);
}

/// Een Preset zonder Graphic haalt weg wat er klaarstond, dus Take gaat naar de Graphic die al live is.
#[test]
fn een_preset_zonder_graphic_vult_haar_beweging_in_bij_de_ether() {
    let mut p = Proef::new(Uitzendmodus::TweedeKamer).met_ether(partij_uitgelicht()).met_klaar(titelkaart());
    p.doe(Opdracht::BewaarPresetUitgebreid {
        naam: Some("Boog".into()),
        graphic: None,
        standpunt: Some(camera::PARTIJ_BOOG.into()),
        stoelbeeld: None,
        kaartbeeld: None,
        ar: None,
        nieuwste_cijfers: false,
        overgang: None,
        overvloei_ms: None,
    }).unwrap();
    let zet_klaar = Opdracht::ZetPresetKlaar { nummer: 1 };
    let na = p.na(zet_klaar.clone()).unwrap();
    assert!(na.klaar.is_none());
    let ingevuld = na.camera.klaar_standpunt.unwrap();
    assert!(ingevuld.starts_with("partij-boog-"), "{ingevuld}");

    // alleen wat klaarstaat heeft een Partij, en dat gaat weg
    p.doe(Opdracht::AllesUit).unwrap();
    let p = p.met_klaar(partij_uitgelicht());
    assert!(matches!(p.na(zet_klaar), Err(Weigering::BewegingZonderDoel { .. })));
}

#[test]
fn een_standpunt_of_camerarit_van_een_sjabloon_kan_niet_weg() {
    for letter in ["E1", "R1"] {
        let mut p = Proef::new(Uitzendmodus::TweedeKamer);
        let mut s = vast_sjabloon("titelkaart").unwrap();
        s.standpunt = Some(letter.into());
        p.doe(Opdracht::ZetSjabloon { sjabloon: s }).unwrap();
        let fout = p.doe(Opdracht::WisStandpunt { letter: letter.into() }).unwrap_err();
        assert!(fout.to_string().ends_with("wordt gebruikt door het Sjabloon Titelkaart"), "{fout}");
        p.doe(Opdracht::WisSjabloon { id: "titelkaart".into() }).unwrap();
        p.doe(Opdracht::WisStandpunt { letter: letter.into() }).unwrap();
    }
}

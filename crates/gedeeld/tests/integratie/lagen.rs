//! Elke overgang van Voorbeeld naar Ether, met alle lagen tegelijk (ADR 0005): wat de Opdracht
//! raakt verandert in zijn geheel, en de andere lagen lopen ongestoord door.
//!
//! Beide kanten beginnen vol. Een proef noemt alleen wat er verandert; [`Ether`] en [`Voorbeeld`]
//! vergelijken de rest mee.

use gedeeld::ar::{Arbeeld, Studio};
use gedeeld::camera::{BLIJF, OvergangSoort};
use gedeeld::cijfers::Invoer;
use gedeeld::kaart::{NEDERLAND, provinciesleutel};
use gedeeld::onderdeel::Onderdeel::{PV20, PV25, PV27};
use gedeeld::sjabloon::{Kleurovergang, Overgangsvorm};
use gedeeld::{Graphic, Herkomst, Indeling, Kaartbeeld, Kaartmodus, Kleur, Opdracht, Stand, Stoelbeeld, Stoelbron, Uitzendmodus, Weigering};

const CIJFERS: &str = include_str!("../../../../cijfers/repetitie-ps-2027/04-00-volledig/20-stand.json");
const STEMWAARDEN: &str = include_str!("../../../../cijfers/repetitie-ps-2027/15-stemwaarden.json");
const PARTIJEN: &str = include_str!("../../../../cijfers/repetitie-ps-2027/10-partijen.json");

/// De lagen in de Ether.
#[derive(Clone, Debug, PartialEq)]
struct Ether {
    graphic: Option<Graphic>,
    stoelen: Stoelen,
    kaartbeeld: Option<Kaartbeeld>,
    ar: Option<Arbeeld>,
    camera: String,
}

#[derive(Clone, Debug, PartialEq)]
struct Stoelen {
    kleuren: Vec<Kleur>,
    overgang: Kleurovergang,
    beeld: Option<Stoelbeeld>,
    kleurkracht: Option<u8>,
}

/// De lagen in het Voorbeeld.
#[derive(Clone, Debug, Default, PartialEq)]
struct Voorbeeld {
    graphic: Option<Graphic>,
    stoelbeeld: Option<Stoelbeeld>,
    kleuren: Vec<Kleur>,
    kaartbeeld: Option<Kaartbeeld>,
    ar: Option<Arbeeld>,
    camera: Option<String>,
}

struct Proef(Stand, u64);

impl Proef {
    /// Provinciale Staten met een studio: de enige Uitzendmodus met alle lagen.
    fn leeg() -> Proef {
        let mut p = Proef(Stand::default(), 0);
        p.doe(Opdracht::ZetUitzendmodus { modus: Uitzendmodus::ProvincialeStaten });
        let studio: Studio = serde_json::from_value(serde_json::json!({
            "naam": "Proefstudio",
            "standen": [
                {"nummer": 6, "naam": "Tafel", "overscan": 1.15, "stand": {"positie": [2.0, 1.7, 6.5], "draai": 0.3, "helling": 0.0, "beeldhoek": 0.26}},
                {"nummer": 7, "naam": "Totaal", "overscan": 1.15, "stand": {"positie": [0.0, 1.7, 9.0], "draai": 0.0, "helling": 0.0, "beeldhoek": 0.5}}
            ]
        })).unwrap();
        p.0.gebruik_studio(Some(studio));
        for json in [PARTIJEN, STEMWAARDEN, CIJFERS] {
            p.0.cijfers.lees_invoer("proef.json", "20:00", &serde_json::from_str::<Invoer>(json).unwrap());
        }
        p.0.herbereken_doorrekening(1);
        p
    }

    /// Alle lagen live, op camera 6 van de studio.
    fn vol() -> Proef {
        let mut p = Proef::leeg();
        p.doe(Opdracht::ZetArKlaar { ar: Arbeeld::Nederland, standpunt: Some("studio-6".into()) });
        p.toon();
        p.zet_klaar(titel("Live"), BLIJF);
        p.toon();
        p.doe(Opdracht::ZetStoelbeeldDirect { stoelbeeld: los("#d4202c", 85) });
        p.doe(Opdracht::ZetKaartbeeldDirect { kaartbeeld: Some(kaart(Kaartmodus::Binnen)) });
        let e = p.ether();
        assert!(e.graphic.is_some() && e.stoelen.beeld.is_some() && e.kaartbeeld.is_some() && e.ar.is_some(), "{e:?}");
        p
    }

    /// Zet in elke laag iets anders klaar dan er live is.
    fn vul_voorbeeld(&mut self) {
        self.doe(Opdracht::ZetArKlaar { ar: Arbeeld::Binnen, standpunt: Some("studio-7".into()) });
        self.zet_klaar(titel("Straks"), BLIJF);
        self.doe(Opdracht::ZetStoelbeeldKlaar { stoelbeeld: Some(los("#12357a", 40)) });
        self.doe(Opdracht::ZetKaartbeeldKlaar { kaartbeeld: Some(kaart(Kaartmodus::GrootstePartij)) });
        let v = self.voorbeeld();
        assert!(v.graphic.is_some() && v.stoelbeeld.is_some() && v.kaartbeeld.is_some() && v.ar.is_some() && v.camera.is_some(), "{v:?}");
    }

    fn probeer(&mut self, o: Opdracht) -> Result<(), Weigering> {
        self.1 += 1;
        self.0.voer_uit(&o, &Herkomst { door: "Regie", volgnummer: self.1, tijd_ms: self.1 * 1000 })
    }

    fn doe(&mut self, o: Opdracht) {
        self.probeer(o).unwrap();
    }

    fn zet_klaar(&mut self, graphic: Graphic, standpunt: &str) {
        self.doe(Opdracht::ZetKlaar { graphic, standpunt: Some(standpunt.into()) });
    }

    /// Een nieuwere versie van de Graphic die klaarstaat en live is.
    fn wijzig(&mut self, graphic: Graphic) {
        let id = self.0.klaar.as_ref().unwrap().id;
        self.doe(Opdracht::WijzigKlaar { id, graphic, standpunt: Some(BLIJF.into()) });
    }

    fn toon(&mut self) {
        self.doe(Opdracht::Toon { versie: None });
    }

    fn ether(&self) -> Ether {
        let s = &self.0;
        Ether {
            graphic: s.ether.as_ref().map(|e| e.graphic.clone()),
            stoelen: Stoelen {
                kleuren: s.stoelkleuren.clone(),
                overgang: s.kleurovergang,
                beeld: s.ether_stoelbeeld.clone(),
                kleurkracht: s.ether_kleurkracht,
            },
            kaartbeeld: s.ether_kaartbeeld.clone(),
            ar: s.ether_ar.clone(),
            camera: s.camera.standpunt.clone(),
        }
    }

    fn voorbeeld(&self) -> Voorbeeld {
        let s = &self.0;
        Voorbeeld {
            graphic: s.klaar.as_ref().map(|k| k.graphic.clone()),
            stoelbeeld: s.klaar_stoelbeeld.clone(),
            kleuren: s.klaar_stoelkleuren.clone(),
            kaartbeeld: s.klaar_kaartbeeld.clone(),
            ar: s.klaar_ar.clone(),
            camera: s.camera.klaar_standpunt.clone(),
        }
    }

    /// De kleuren en de Kleurovergang van de Graphic in de Ether, zonder los Stoelbeeld.
    fn stoelen_van_graphic(&self, overgang: Kleurovergang) -> Stoelen {
        let ether = self.0.ether.as_ref().unwrap();
        let kleuren = ether.stoelkleuren_in(&self.0.zaalprofiel).expect("deze Graphic kleurt de Stoelen");
        Stoelen { kleuren, overgang, beeld: None, kleurkracht: None }
    }

    fn stoelen_uit(&self) -> Stoelen {
        Stoelen { kleuren: Vec::new(), overgang: self.0.stijl.kleurovergang, beeld: None, kleurkracht: None }
    }
}

fn titel(kop: &str) -> Graphic {
    Graphic::Titelkaart { kop: kop.into(), regel: String::new() }
}

/// Kleurt de Stoelen uit haar eigen cijfers.
fn zetelverdeling(namen: bool) -> Graphic {
    Graphic::Zetelverdeling {
        set: "doorrekening".into(),
        indeling: Indeling::Uitslagindeling,
        namen,
        zetels: true,
        restzetel_voetnoot: false,
        kabinetsteller: true,
        cijfers: None,
    }
}

fn effen(hex: &str) -> Vec<Kleur> {
    vec![hex.parse().unwrap(); 75]
}

fn los(hex: &str, kleurkracht: u8) -> Stoelbeeld {
    Stoelbeeld {
        bron: Stoelbron::Los { kleuren: effen(hex) },
        overgang: Some(Kleurovergang { duur_ms: 700 + u16::from(kleurkracht), ..Kleurovergang::standaard(Overgangsvorm::Vervagen) }),
        kleurkracht: Some(kleurkracht),
        label: Some(format!("Los {hex}")),
    }
}

/// Zo staat [`los`] in de Ether.
fn los_live(hex: &str, kleurkracht: u8) -> Stoelen {
    let beeld = los(hex, kleurkracht);
    Stoelen { kleuren: effen(hex), overgang: beeld.overgang.unwrap(), kleurkracht: beeld.kleurkracht, beeld: Some(beeld) }
}

fn kaart(modus: Kaartmodus) -> Kaartbeeld {
    Kaartbeeld { modus, ..Kaartbeeld::default() }
}

#[test]
fn toon_neemt_elke_klaargezette_laag_in_haar_geheel_over() {
    let mut p = Proef::vol();
    p.vul_voorbeeld();
    let klaar = p.voorbeeld();
    p.toon();
    assert_eq!(p.ether(), Ether {
        graphic: Some(titel("Straks")),
        stoelen: los_live("#12357a", 40),
        kaartbeeld: Some(kaart(Kaartmodus::GrootstePartij)),
        ar: Some(Arbeeld::Binnen),
        camera: "studio-7".into(),
    });
    assert_eq!(p.voorbeeld(), Voorbeeld { graphic: klaar.graphic, ..Voorbeeld::default() }, "de losse lagen zijn verbruikt");
    assert_eq!(p.probeer(Opdracht::Toon { versie: None }), Err(Weigering::AlInBeeld));
}

#[test]
fn toon_van_een_laag_laat_de_andere_lopen() {
    type Verwacht = fn(Ether) -> Ether;
    let gevallen: [(Opdracht, Verwacht); 7] = [
        (
            Opdracht::ZetKlaar { graphic: titel("Straks"), standpunt: Some(BLIJF.into()) },
            |e| Ether { graphic: Some(titel("Straks")), ..e },
        ),
        (
            Opdracht::ZetStoelbeeldKlaar { stoelbeeld: Some(los("#12357a", 40)) },
            |e| Ether { stoelen: los_live("#12357a", 40), ..e },
        ),
        (
            Opdracht::ZetKaartbeeldKlaar { kaartbeeld: Some(kaart(Kaartmodus::GrootstePartij)) },
            |e| Ether { kaartbeeld: Some(kaart(Kaartmodus::GrootstePartij)), ..e },
        ),
        (Opdracht::ZetCameraKlaar { letter: Some("studio-7".into()) }, |e| Ether { camera: "studio-7".into(), ..e }),
        // een AR-beeld komt in plaats van de Graphic
        (
            Opdracht::ZetArKlaar { ar: Arbeeld::Binnen, standpunt: None },
            |e| Ether { graphic: None, ar: Some(Arbeeld::Binnen), ..e },
        ),
        (Opdracht::ZetArKlaar { ar: Arbeeld::Leeg, standpunt: None }, |e| Ether { graphic: None, ar: None, ..e }),
        // buiten de studio is er geen paneel
        (
            Opdracht::ZetKaartKlaar { standpunt: NEDERLAND.into(), kaartbeeld: kaart(Kaartmodus::GrootstePartij) },
            |e| Ether { kaartbeeld: Some(kaart(Kaartmodus::GrootstePartij)), ar: None, camera: NEDERLAND.into(), ..e },
        ),
    ];
    for (opdracht, verwacht) in gevallen {
        let mut p = Proef::vol();
        p.doe(Opdracht::WisKlaar);
        assert_eq!(p.voorbeeld(), Voorbeeld::default());
        let voor = p.ether();
        p.doe(opdracht.clone());
        assert_eq!(p.ether(), voor, "klaarzetten raakt de Ether niet: {opdracht:?}");
        p.toon();
        assert_eq!(p.ether(), verwacht(voor), "{opdracht:?}");
    }
}

#[test]
fn toon_van_een_graphic_die_de_stoelen_kleurt_vervangt_het_hele_stoelbeeld() {
    let mut p = Proef::vol();
    let voor = p.ether();
    p.zet_klaar(zetelverdeling(true), BLIJF);
    p.toon();
    let ether = p.0.ether.clone().unwrap();
    assert_eq!(p.ether(), Ether {
        graphic: Some(ether.graphic.clone()),
        stoelen: p.stoelen_van_graphic(ether.kleurovergang()),
        ..voor
    });

    // staat er ook een los Stoelbeeld klaar, dan gaat dat voor
    let mut p = Proef::vol();
    p.zet_klaar(zetelverdeling(true), BLIJF);
    p.doe(Opdracht::ZetStoelbeeldKlaar { stoelbeeld: Some(los("#12357a", 40)) });
    p.toon();
    assert_eq!(p.ether().stoelen, los_live("#12357a", 40));
}

#[test]
fn bijwerken_laat_een_los_stoelbeeld_lopen_en_kleurt_anders_de_stoelen_mee() {
    for met_stoelbeeld in [true, false] {
        let mut p = Proef::vol();
        p.zet_klaar(zetelverdeling(true), BLIJF);
        p.toon();
        if met_stoelbeeld {
            p.doe(Opdracht::ZetStoelbeeldDirect { stoelbeeld: los("#d4202c", 85) });
        } else {
            p.doe(Opdracht::KleurUit);
        }
        let voor = p.ether();
        p.wijzig(zetelverdeling(false));
        p.doe(Opdracht::Bijwerken);
        let ether = p.0.ether.clone().unwrap();
        assert!(matches!(ether.graphic, Graphic::Zetelverdeling { namen: false, .. }));
        let stoelen = if met_stoelbeeld { voor.stoelen.clone() } else { p.stoelen_van_graphic(ether.kleurovergang().bij_bijwerken()) };
        assert_eq!(p.ether(), Ether { graphic: Some(ether.graphic), stoelen, ..voor });
    }
}

#[test]
fn partijen_kiezen_laat_een_los_stoelbeeld_lopen() {
    let kies = |l: &[&str]| Opdracht::KiesPartijen { partijen: l.iter().map(|s| s.to_string()).collect() };
    for met_stoelbeeld in [true, false] {
        let mut p = Proef::vol();
        p.doe(kies(&["d66", "cda"]));
        p.zet_klaar(zetelverdeling(true), BLIJF);
        p.toon();
        if met_stoelbeeld {
            p.doe(Opdracht::ZetStoelbeeldDirect { stoelbeeld: los("#d4202c", 85) });
        }
        let voor = p.ether();
        p.doe(kies(&["d66", "cda", "vvd"]));
        let ether = p.0.ether.clone().unwrap();
        assert_ne!(Some(&ether.graphic), voor.graphic.as_ref(), "de Graphic werkt meteen bij");
        let stoelen = if met_stoelbeeld { voor.stoelen.clone() } else { p.stoelen_van_graphic(ether.kleurovergang().bij_bijwerken()) };
        assert_eq!(p.ether(), Ether { graphic: Some(ether.graphic), stoelen, ..voor });
    }
}

#[test]
fn direct_live_zetten_raakt_alleen_die_laag() {
    let mut p = Proef::vol();
    p.vul_voorbeeld();
    let (voor, klaar) = (p.ether(), p.voorbeeld());

    p.doe(Opdracht::ZetStoelbeeldDirect { stoelbeeld: los("#2dbe4f", 10) });
    assert_eq!(p.ether(), Ether { stoelen: los_live("#2dbe4f", 10), ..voor.clone() });

    // losse kleuren vervangen het Stoelbeeld, met zijn Kleurkracht
    p.doe(Opdracht::ZetStoelkleuren { kleuren: effen("#e8c21a") });
    let stoelen = Stoelen { kleuren: effen("#e8c21a"), ..p.stoelen_uit() };
    assert_eq!(p.ether(), Ether { stoelen: stoelen.clone(), ..voor.clone() });

    for kaartbeeld in [Some(kaart(Kaartmodus::GrootstePartij)), None] {
        p.doe(Opdracht::ZetKaartbeeldDirect { kaartbeeld: kaartbeeld.clone() });
        assert_eq!(p.ether(), Ether { stoelen: stoelen.clone(), kaartbeeld, ..voor.clone() });
    }
    assert_eq!(p.voorbeeld(), klaar);
}

#[test]
fn uit_beeld_kleur_uit_en_alles_uit_halen_hele_lagen_weg() {
    let mut p = Proef::vol();
    p.vul_voorbeeld();
    let (voor, klaar) = (p.ether(), p.voorbeeld());

    p.doe(Opdracht::UitBeeld);
    let zonder_graphic = Ether { graphic: None, ar: None, ..voor.clone() };
    assert_eq!(p.ether(), zonder_graphic);
    assert_eq!(p.probeer(Opdracht::UitBeeld), Err(Weigering::NietsInBeeld));

    p.doe(Opdracht::KleurUit);
    assert_eq!(p.ether(), Ether { stoelen: p.stoelen_uit(), ..zonder_graphic });
    assert_eq!(p.probeer(Opdracht::KleurUit), Err(Weigering::KleurAlUit));

    let mut p = Proef::vol();
    p.vul_voorbeeld();
    p.doe(Opdracht::AllesUit);
    assert!(p.0.ether_is_leeg());
    assert_eq!(p.ether(), Ether { graphic: None, stoelen: p.stoelen_uit(), kaartbeeld: None, ar: None, camera: voor.camera });
    assert_eq!(p.probeer(Opdracht::AllesUit), Err(Weigering::NietsInBeeld));
    assert_eq!(p.voorbeeld(), klaar, "wat klaarstaat blijft staan");
}

#[test]
fn terug_in_beeld_zet_alleen_de_graphic_terug() {
    let mut p = Proef::vol();
    p.vul_voorbeeld();
    let (voor, klaar) = (p.ether(), p.voorbeeld());
    let terug = || Opdracht::TerugInBeeld { graphic: titel("Live"), standpunt: Some(BLIJF.into()) };
    assert_eq!(p.probeer(terug()), Err(Weigering::EtherNietLeeg));
    p.doe(Opdracht::UitBeeld);
    p.doe(terug());
    // het AR-paneel ging met Uit beeld ook weg, en komt niet mee terug
    assert_eq!(p.ether(), Ether { ar: None, ..voor });
    assert_eq!(p.voorbeeld(), klaar);
}

#[test]
fn een_andere_uitzendmodus_begint_met_lege_lagen() {
    let mut p = Proef::vol();
    p.vul_voorbeeld();
    let wissel = || Opdracht::ZetUitzendmodus { modus: Uitzendmodus::TweedeKamer };
    // elke laag die nog live is, houdt de wissel tegen
    let weg = [
        Opdracht::UitBeeld,
        Opdracht::KleurUit,
        Opdracht::ZetKaartbeeldDirect { kaartbeeld: None },
    ];
    for opdracht in weg {
        assert!(!p.0.ether_is_leeg());
        assert_eq!(p.probeer(wissel()), Err(Weigering::UitzendmodusEtherNietLeeg));
        p.doe(opdracht);
    }
    assert!(p.0.ether_is_leeg());
    // Kleur uit als Stoelbeeld laat zijn Kleurkracht achter, ook al is er niets meer live
    p.doe(Opdracht::ZetStoelbeeldDirect { stoelbeeld: Stoelbeeld { bron: Stoelbron::Uit, ..los("#d4202c", 85) } });
    p.doe(wissel());
    let camera = Stand::default().camera.standpunt;
    assert_eq!(p.ether(), Ether { graphic: None, stoelen: p.stoelen_uit(), kaartbeeld: None, ar: None, camera });
    assert_eq!(p.voorbeeld(), Voorbeeld::default());
    assert!(!p.0.heeft_voorbeeld() && !p.0.kan_tonen());
}

#[test]
fn een_stap_van_het_rondje_bewaart_het_voorbeeld_en_de_stoelen() {
    for op_tafel in [true, false] {
        let mut p = Proef::vol();
        p.doe(Opdracht::ZetRonde { volgorde: vec![PV27, PV20], seconden: 8, herhaal: false });
        p.doe(Opdracht::ZetOvergang { overgang: Some(OvergangSoort::Knippen), overvloei_ms: None });
        p.vul_voorbeeld();
        let (voor, klaar) = (p.ether(), p.voorbeeld());
        let kaart_van = |provincie| Kaartbeeld { labels: false, legenda: false, ..Arbeeld::Provincie { provincie }.kaartbeeld().unwrap() };

        p.doe(Opdracht::StartRonde { op_tafel });
        for provincie in [PV27, PV20] {
            let ar = Arbeeld::Provincie { provincie };
            let na = p.ether();
            if op_tafel {
                assert_eq!(na, Ether { graphic: None, ar: Some(ar), ..voor.clone() });
            } else {
                assert!(matches!(na.graphic, Some(Graphic::UitslagPerPartij { .. })));
                let camera = provinciesleutel(provincie);
                assert_eq!(na, Ether { graphic: na.graphic.clone(), kaartbeeld: Some(kaart_van(provincie)), ar: None, camera, ..voor.clone() });
            }
            assert_eq!(p.voorbeeld(), klaar, "wat klaarstaat blijft staan");
            assert_eq!(p.0.camera.overgang, Some(OvergangSoort::Knippen));
            let index = p.0.ronde.loopt.unwrap().index;
            p.doe(Opdracht::RondeVerder { index });
        }
        // na de laatste Provincie: heel Nederland, zonder Graphic
        let na = p.ether();
        assert_eq!((na.graphic, na.stoelen, p.voorbeeld()), (None, voor.stoelen, klaar));
    }
}

#[test]
fn een_preset_en_een_provincie_vervangen_het_hele_voorbeeld() {
    let mut p = Proef::vol();
    p.doe(Opdracht::BewaarPresetUitgebreid {
        naam: None, graphic: None, standpunt: None, stoelbeeld: Some(los("#2dbe4f", 10)), kaartbeeld: None, ar: None,
        nieuwste_cijfers: false, overgang: None, overvloei_ms: None,
    });
    let live = p.ether();
    p.vul_voorbeeld();
    p.doe(Opdracht::ZetPresetKlaar { nummer: 1 });
    assert_eq!(p.voorbeeld(), Voorbeeld { stoelbeeld: Some(los("#2dbe4f", 10)), kleuren: effen("#2dbe4f"), ..Voorbeeld::default() });

    p.vul_voorbeeld();
    p.doe(Opdracht::ZetProvincieKlaar { provincie: Some(PV25) });
    let v = p.voorbeeld();
    assert!(matches!(v.graphic, Some(Graphic::UitslagPerPartij { .. })));
    assert_eq!(v, Voorbeeld { graphic: v.graphic.clone(), kaartbeeld: v.kaartbeeld.clone(), ..Voorbeeld::default() });
    assert_eq!(p.ether(), live);
}

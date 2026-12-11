//! Proeven met echte beelden van de uitslag-Sjablonen op een Provincie over de Kaart (#70): de
//! Zetelbalk als PS-zetelbalk, Zaal donker op de Kaart, Partij uitgelicht met en zonder
//! Verloopgrafiek en de labels op een lichte Kaart. Ze hebben Vulkan nodig (een GPU of lavapipe)
//! en staan daarom uit in `cargo test`:
//!
//!     cargo test -p renderer -- --ignored proef_provincie
//!
//! Met `UITSLAGAVOND_BEWIJS=<map>` slaan ze hun beelden op. De proef van de Zetelbalk van de
//! Eerste Kamer over de Zaal heeft ook `UITSLAGAVOND_ZAAL` nodig.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use bevy::post_process::dof::DepthOfField;
use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use gedeeld::camera::Camerapunt;
use gedeeld::cijfers::Invoer;
use gedeeld::kaart::{self, Wereld};
use gedeeld::onderdeel::Onderdeel;
use gedeeld::sjabloon::VERLOOPGRAFIEK_PLEK;
use gedeeld::{GenummerdeStand, Graphic, Herkomst, Kaartbeeld, Kaartmodus, Kleur, Opdracht, Rol, Stand, Uitzendmodus};

use crate::camera::{CameraPlugin, Camerabeelden};
use crate::graphic::Bron;
use crate::proef_gpu::{neem, stap};
use crate::volging::Standen;
use crate::{Instelling, maak_app};

type Rgb = image::RgbImage;

const GLPVDA: &str = "#d0302b";

/// VOORBEELDGEGEVENS: verzonnen uitslagen voor Utrecht (49 Zetels) van 2015 tot en met 2023 en
/// een verzonnen prognose voor 2027, waarin GL-PvdA de opvolger is van GL en PvdA; en een
/// verzonnen prognose voor de Eerste Kamer.
pub(crate) const CIJFERS: &str = r##"{
  "partijen": [
    {"sleutel":"bbb","naam":"BBB","kort":"BBB","kleur":"#94c11f","doet_mee_in":["PV26","EersteKamer"]},
    {"sleutel":"gl","naam":"GroenLinks","kort":"GL","kleur":"#39a935","doet_mee_in":[]},
    {"sleutel":"pvda","naam":"PvdA","kort":"PvdA","kleur":"#e3101c","doet_mee_in":[]},
    {"sleutel":"glpvda","naam":"GroenLinks-PvdA","kort":"GL-PvdA","kleur":"#d0302b","doet_mee_in":["PV26","EersteKamer"],"voorgangers":["gl","pvda"]},
    {"sleutel":"vvd","naam":"VVD","kort":"VVD","kleur":"#1f4e9c","doet_mee_in":["PV26","EersteKamer"]},
    {"sleutel":"d66","naam":"D66","kort":"D66","kleur":"#2bb673","doet_mee_in":["PV26","EersteKamer"]},
    {"sleutel":"cda","naam":"CDA","kort":"CDA","kleur":"#2a8b3c","doet_mee_in":["PV26","EersteKamer"]},
    {"sleutel":"pvv","naam":"PVV","kort":"PVV","kleur":"#1c2f5a","doet_mee_in":["PV26","EersteKamer"]},
    {"sleutel":"sp","naam":"SP","kort":"SP","kleur":"#e30613","doet_mee_in":["PV26","EersteKamer"]},
    {"sleutel":"pvdd","naam":"Partij voor de Dieren","kort":"PvdD","kleur":"#006b39","doet_mee_in":["PV26","EersteKamer"]},
    {"sleutel":"cu","naam":"ChristenUnie","kort":"CU","kleur":"#00a7eb","doet_mee_in":["PV26","EersteKamer"]},
    {"sleutel":"volt","naam":"Volt","kort":"Volt","kleur":"#502379","doet_mee_in":["PV26","EersteKamer"]}
  ],
  "sets": [
    {"id":"ps2015-PV26","onderdeel":"PV26","jaar":2015,"historisch":true,"soort":"uitslag","label":"Utrecht 2015","zetels":{"vvd":9,"d66":9,"cda":6,"gl":5,"pvda":4,"sp":5,"pvv":4,"cu":3,"pvdd":2,"bbb":0}},
    {"id":"ps2019-PV26","onderdeel":"PV26","jaar":2019,"historisch":true,"soort":"uitslag","label":"Utrecht 2019","zetels":{"vvd":8,"gl":9,"d66":6,"cda":5,"pvda":3,"pvv":2,"sp":3,"cu":3,"pvdd":3}},
    {"id":"ps2023-PV26","onderdeel":"PV26","jaar":2023,"historisch":true,"soort":"uitslag","label":"Utrecht 2023","zetels":{"bbb":9,"gl":7,"vvd":7,"d66":5,"pvda":4,"cda":3,"pvdd":3,"volt":3,"cu":2,"sp":2,"pvv":2}},
    {"id":"ps2027-PV26","onderdeel":"PV26","jaar":2027,"soort":"prognose","label":"Utrecht prognose","zetels":{"glpvda":12,"bbb":6,"vvd":8,"d66":7,"cda":5,"pvv":3,"volt":3,"pvdd":2,"cu":2,"sp":1}},
    {"id":"ek2023","onderdeel":"EersteKamer","jaar":2023,"historisch":true,"soort":"uitslag","label":"Eerste Kamer 2023","zetels":{"bbb":16,"vvd":10,"gl":7,"pvda":7,"cda":6,"d66":5,"pvv":4,"sp":3,"pvdd":3,"cu":3,"volt":2}},
    {"id":"ek2027","onderdeel":"EersteKamer","jaar":2027,"soort":"prognose","label":"Eerste Kamer prognose","zetels":{"glpvda":15,"bbb":10,"vvd":11,"d66":8,"cda":9,"pvv":6,"sp":3,"pvdd":3,"cu":3,"volt":3}}
  ]
}"##;

/// Een Stand in Provinciale Staten met de voorbeeldgegevens en gemeentecijfers voor GL-PvdA en
/// VVD in de gemeenten van Utrecht.
pub(crate) fn ps_stand() -> (Stand, u64) {
    let mut s = Stand::default();
    let h = Herkomst { door: "Proef", volgnummer: 1, tijd_ms: 0 };
    s.voer_uit(&Opdracht::ZetUitzendmodus { modus: Uitzendmodus::ProvincialeStaten }, &h).unwrap();
    s.voer_uit(&Opdracht::LeesInvoer { bestand: "proef.json".into(), ontvangen: "21.00".into(), invoer: Invoer::uit_json(CIJFERS) }, &h)
        .unwrap();
    let v: serde_json::Value = serde_json::from_str(kaart::KAARTBESTAND).unwrap();
    let utrecht = s.cijfers.sets.iter_mut().find(|s| s.id == "ps2027-PV26").unwrap();
    for (i, g) in v["gemeenten"].as_array().unwrap().iter().filter(|g| g["provincie"] == "PV26").enumerate() {
        let gl = 2000 + (i as u64 * 1733) % 5000;
        utrecht.gemeenten.insert(g["code"].as_str().unwrap().into(), [("glpvda".to_string(), gl), ("vvd".to_string(), 4000)].into());
    }
    (s, 2)
}

struct Proef {
    app: App,
    tik: u64,
    stand: Stand,
    volgnummer: u64,
}

impl Proef {
    fn nieuw(zaal: Option<std::path::PathBuf>) -> Self {
        let mut app = maak_app(&Instelling {
            rol: Rol::Ether,
            zonder_venster: true,
            info: false,
            zaal,
            kopie: std::env::temp_dir().join("uitslagavond-proef-provincie"),
            bron: None,
        });
        app.add_plugins(CameraPlugin);
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(20)));
        app.finish();
        app.cleanup();
        let (stand, volgnummer) = ps_stand();
        Proef { app, tik: 0, stand, volgnummer }
    }

    fn doe(&mut self, o: Opdracht) {
        self.volgnummer += 1;
        let h = Herkomst { door: "Proef", volgnummer: self.volgnummer, tijd_ms: self.volgnummer * 1000 };
        self.stand.voer_uit(&o, &h).unwrap_or_else(|w| panic!("{o:?}: {w}"));
    }

    /// Toont de Graphic op haar eigen Standpunt, en zet de camera van de Ether daar met een
    /// snede, vrij van de Graphic zoals de server rekent ([`Stand::vrij_kaartstandpunt`]).
    fn toon(&mut self, graphic: Graphic) {
        self.doe(Opdracht::ZetKlaar { graphic, standpunt: None });
        self.doe(Opdracht::Toon { versie: None });
        let mut standen = self.app.world_mut().resource_mut::<Standen>();
        let vorige = standen.huidig.replace(GenummerdeStand { volgnummer: self.volgnummer, stand: self.stand.clone() });
        standen.vorige = vorige;
        let letter = self.stand.camera.standpunt.clone();
        let punt = match kaart::standpunten().iter().find(|s| s.letter == letter) {
            Some(s) => {
                let s = self.stand.vrij_kaartstandpunt(s.clone(), false);
                Camerapunt { stand: s.stand, snede: self.tik as u32, wereld: Wereld::Kaart, provincie: s.provincie }
            }
            None => {
                let profiel = &self.app.world().resource::<crate::zaal::Profiel>().0;
                let stand = profiel.standpunt(&letter).expect("Standpunt in de Zaal").stand;
                Camerapunt { stand, snede: self.tik as u32, wereld: Wereld::Zaal, provincie: None }
            }
        };
        self.tik += 10;
        let beeld = gedeeld::camera::Camerabeeld { tik: self.tik, ether: punt, voorbeeld: punt, opname: None, voorbeeld_rit: None, videowand: None };
        self.app.world_mut().resource_mut::<Camerabeelden>().neem(beeld, Instant::now());
    }

    fn stappen(&mut self, n: usize) {
        for _ in 0..n {
            stap(&mut self.app);
        }
    }

    fn beeld(&mut self) -> Rgb {
        let vak = Arc::new(Mutex::new(None));
        neem(&mut self.app, &vak);
        stap(&mut self.app);
        for _ in 0..20 {
            if let Some(b) = vak.lock().unwrap().take() {
                return b.try_into_dynamic().unwrap().to_rgb8();
            }
            stap(&mut self.app);
        }
        panic!("geen opname")
    }

    /// Toont de Graphic en neemt het beeld als alles is opgebouwd.
    fn bekijk(&mut self, graphic: Graphic, naam: &str) -> Rgb {
        self.toon(graphic);
        self.stappen(150);
        let b = self.beeld();
        bewaar(&b, naam);
        b
    }

    /// Neemt Stijl en Sjablonen uit een stijlmap over (zoals `uitslagavond-stijl-nvdd`), met
    /// de lettertypes en het programmalogo in de eigen kopie van de Renderer.
    fn neem_stijl(&mut self, map: &std::path::Path) {
        let lees = |naam: &str| std::fs::read_to_string(map.join(naam)).unwrap_or_else(|e| panic!("{naam}: {e}"));
        let stijl: gedeeld::sjabloon::Stijl = serde_json::from_str(&lees("stijl.json")).unwrap();
        let sjablonen: Vec<gedeeld::sjabloon::Sjabloon> = serde_json::from_str(&lees("sjablonen.json")).unwrap();
        let kopie = std::env::temp_dir().join("uitslagavond-proef-provincie");
        for naam in stijl.bestanden().filter(|n| map.join(n).is_file()) {
            let doel = kopie.join(naam);
            std::fs::create_dir_all(doel.parent().unwrap()).unwrap();
            std::fs::copy(map.join(naam), doel).unwrap();
        }
        self.doe(Opdracht::ZetStijl { stijl });
        for sjabloon in sjablonen {
            self.doe(Opdracht::ZetSjabloon { sjabloon });
        }
    }

    fn kaartset(&mut self) -> &crate::kaart::Kaartset {
        let mut q = self.app.world_mut().query::<&crate::kaart::Kaartset>();
        q.iter(self.app.world()).find(|s| s.bron == Bron::Ether).expect("Kaartset van de Ether")
    }
}

pub(crate) fn bewaar(b: &Rgb, naam: &str) {
    if let Some(m) = std::env::var_os("UITSLAGAVOND_BEWIJS") {
        let m = std::path::PathBuf::from(m);
        std::fs::create_dir_all(&m).unwrap();
        b.save(m.join(naam)).unwrap();
    }
}

pub(crate) fn hex(k: &str) -> [u8; 3] {
    let k: Kleur = k.parse().unwrap();
    [k.r, k.g, k.b]
}

/// Een partijkleur met de sluier van cijfers die nog niet zeker zijn (zoals een prognose), zoals
/// de Kaart haar bij Grootste Partij toont.
pub(crate) fn besluierd(k: &str) -> [u8; 3] {
    let k: Kleur = k.parse().unwrap();
    let ontwerp = crate::kaart::Kaartontwerp::default();
    let s = crate::kaart::kleur_van(crate::kaart::eindkleur(Some(k), false, false, &Default::default(), &ontwerp)).to_srgba();
    [s.red, s.green, s.blue].map(|c| (c * 255.0).round() as u8)
}

/// Hoeveel pixels in een vak dicht bij deze kleur liggen.
pub(crate) fn pixels_als(b: &Rgb, (x0, y0, breed, hoog): (u32, u32, u32, u32), kleur: [u8; 3], marge: i32) -> usize {
    (x0..x0 + breed)
        .flat_map(|x| (y0..y0 + hoog).map(move |y| (x, y)))
        .filter(|&(x, y)| {
            let p = b.get_pixel(x, y).0;
            (0..3).all(|i| (i32::from(p[i]) - i32::from(kleur[i])).abs() <= marge)
        })
        .count()
}

/// De gemiddelde helderheid in een vak.
fn helderheid_in(b: &Rgb, (x0, y0, breed, hoog): (u32, u32, u32, u32)) -> f32 {
    let mut som = 0.0;
    for x in x0..x0 + breed {
        for y in y0..y0 + hoog {
            som += b.get_pixel(x, y).0.iter().map(|&c| f32::from(c)).sum::<f32>() / 3.0;
        }
    }
    som / (breed * hoog) as f32
}

fn zetelbalk(set: &str) -> Graphic {
    Graphic::Zetelbalk { set: set.into(), grootste: None, cijfers: None, restzetel_voetnoot: false, kabinetsteller: false }
}

fn partij_uitgelicht(zonder_verloopgrafiek: bool) -> Graphic {
    Graphic::PartijUitgelicht { set: "ps2027-PV26".into(), partij: "glpvda".into(), cijfers: None, zonder_verloopgrafiek }
}

/// Een strook boven de Zetelbalk links van het midden: daar staat de opgetilde Provincie
/// boven de waas, of de donkere Kaart achter een groot paneel.
const OPEN_KAART: (u32, u32, u32, u32) = (20, 300, 60, 200);

#[test]
#[ignore = "heeft Vulkan nodig (GPU of lavapipe)"]
fn proef_provincie_de_zetelbalk_staat_als_ps_zetelbalk_onderin_over_de_kaart() {
    let mut p = Proef::nieuw(None);
    p.doe(Opdracht::ZetKaartbeeldDirect {
        kaartbeeld: Some(Kaartbeeld { modus: Kaartmodus::GrootstePartij, ..Default::default() }),
    });
    let b = p.bekijk(zetelbalk("ps2027-PV26"), "provincie-zetelbalk-utrecht.png");
    let set = p.kaartset();
    assert_eq!(set.dekking, 1.0, "de Kaart is in beeld");
    let zichtbaar: Vec<_> = set.labels.iter().filter(|l| l.zichtbaar).map(|l| l.provincie).collect();
    assert_eq!(zichtbaar, [Onderdeel::PV26], "ingezoomd op Utrecht");
    // de Kabinetsteller staat uit: de legenda staat bovenin, niet over het label van Utrecht
    let legenda = set.legenda.as_ref().map(|(_, plek)| plek.y);
    assert_eq!(legenda, Some(gedeeld::kaartbeeld::LEGENDA_BOVEN), "de legenda bovenin");
    // de balk onderin in de partijkleuren: GL-PvdA vooraan
    let balk = pixels_als(&b, (96, 838, 1728, 52), hex(GLPVDA), 18);
    assert!(balk > 3000, "GL-PvdA in de Zetelbalk: {balk} pixels");
    // boven de waas de opgetilde Provincie in de kleur van de grootste Partij, met een sluier:
    // de cijfers zijn een prognose
    let provincie = pixels_als(&b, (0, 0, 1920, 640), besluierd(GLPVDA), 18);
    assert!(provincie > 20_000, "Utrecht boven de waas: {provincie} pixels GL-PvdA met sluier");
    // onder de legenda (die het vakje in volle kleur heeft) nergens de volle kleur van een uitslag
    assert_eq!(pixels_als(&b, (0, 120, 1920, 520), hex(GLPVDA), 18), 0, "niet in de volle kleur van een uitslag");
}

#[test]
#[ignore = "heeft Vulkan nodig (GPU of lavapipe)"]
fn proef_provincie_zaal_donker_maakt_de_ingezoomde_kaart_donker_en_onscherp() {
    let mut p = Proef::nieuw(None);
    let licht = p.bekijk(zetelbalk("ps2027-PV26"), "provincie-zetelbalk-zonder-kaartbeeld.png");
    let camera = p.kaartset().camera();
    assert!(p.app.world().get::<DepthOfField>(camera).is_none(), "bij de Zetelbalk is de Kaart scherp");
    let graphic = Graphic::UitslagPerPartij { set: "ps2027-PV26".into(), grootste: None, cijfers: None, restzetel_voetnoot: false };
    let donker = p.bekijk(graphic, "provincie-uitslag-per-partij-utrecht.png");
    assert!(p.app.world().get::<DepthOfField>(camera).is_some(), "achter Zaal donker is de Kaart onscherp");
    let (l, d) = (helderheid_in(&licht, OPEN_KAART), helderheid_in(&donker, OPEN_KAART));
    assert!(d < l * 0.3, "achter Zaal donker is de Kaart donker: {d} tegen {l}");
    assert_eq!(p.kaartset().dekking, 1.0, "maar nog steeds de Kaart, niet de Zaal");
    // terug naar een Graphic over de open Kaart: weer scherp
    p.bekijk(zetelbalk("ps2027-PV26"), "provincie-weer-scherp.png");
    assert!(p.app.world().get::<DepthOfField>(camera).is_none());
}

#[test]
#[ignore = "heeft Vulkan nodig (GPU of lavapipe)"]
fn proef_provincie_partij_uitgelicht_met_en_zonder_verloopgrafiek() {
    let mut p = Proef::nieuw(None);
    let vak = (
        VERLOOPGRAFIEK_PLEK.x as u32,
        VERLOOPGRAFIEK_PLEK.y as u32,
        VERLOOPGRAFIEK_PLEK.breedte,
        VERLOOPGRAFIEK_PLEK.hoogte,
    );
    let met = p.bekijk(partij_uitgelicht(false), "provincie-partij-uitgelicht-met-verloop.png");
    // de legenda gaat niet onder de naambalk over de opgetilde Provincie, maar rechtsonder
    let legenda = p.kaartset().legenda.as_ref().map(|(_, plek)| *plek).expect("legenda");
    assert!(legenda.y >= 700 && legenda.x > 960, "de legenda naast de Provincie: {legenda:?}");
    // de Kaart kleurt op de sterkte van GL-PvdA
    assert_eq!(
        p.stand.ether_kaartbeeld.as_ref().map(|kb| (kb.modus, kb.partij.clone())),
        Some((Kaartmodus::Partijsterkte, Some("glpvda".into())))
    );
    // de kolom van 2027 vol in de partijkleur, op het donkere vlak
    let vol = pixels_als(&met, vak, hex(GLPVDA), 18);
    assert!(vol > 1500, "de kolom van nu in de partijkleur: {vol} pixels");
    let vlak = pixels_als(&met, vak, hex("#070b14"), 30);
    assert!(vlak > 30_000, "het vlak achter de Verloopgrafiek: {vlak} pixels");

    // zonder Verloopgrafiek geen kolommen linksonder; op donkere pixels tellen gaat niet, want
    // daar kan het water van de Kaart liggen
    let zonder = p.bekijk(partij_uitgelicht(true), "provincie-partij-uitgelicht-zonder-verloop.png");
    let vol_zonder = pixels_als(&zonder, vak, hex(GLPVDA), 18);
    assert!(vol_zonder < vol / 10, "zonder Verloopgrafiek geen kolommen linksonder: {vol_zonder} tegen {vol}");

    // een Provincie zonder historische sets: de Verloopgrafiek verbergt zich vanzelf
    p.doe(Opdracht::LeesInvoer {
        bestand: "zeeland.json".into(),
        ontvangen: "21.30".into(),
        invoer: Invoer::uit_json(r#"{"sets":[{"id":"ps2027-PV29","onderdeel":"PV29","jaar":2027,"soort":"prognose","label":"Zeeland prognose","zetels":{"glpvda":9,"bbb":10,"vvd":6}}]}"#),
    });
    let zeeland = Graphic::PartijUitgelicht { set: "ps2027-PV29".into(), partij: "glpvda".into(), cijfers: None, zonder_verloopgrafiek: false };
    let b = p.bekijk(zeeland, "provincie-partij-uitgelicht-zonder-historie.png");
    assert!(pixels_als(&b, vak, hex(GLPVDA), 18) < vol / 10, "geen historische sets: geen Verloopgrafiek");
}

#[test]
#[ignore = "heeft Vulkan nodig (GPU of lavapipe)"]
fn proef_provincie_een_label_blijft_leesbaar_op_een_lichte_provincie() {
    let mut p = Proef::nieuw(None);
    p.doe(Opdracht::ZetKaartbeeldDirect {
        kaartbeeld: Some(Kaartbeeld { modus: Kaartmodus::Binnen, legenda: false, ..Default::default() }),
    });
    p.bekijk(zetelbalk("ps2027-PV26"), "provincie-label-binnen.png");
    let b = p.beeld();
    let label = p.kaartset().labels.iter().find(|l| l.provincie == Onderdeel::PV26).unwrap();
    let [x, y] = label.plek.expect("het label van Utrecht staat in beeld");
    assert_eq!(label.tekst.as_deref(), Some("binnen"));
    // het plaatje in Vlak achter naam en waarde: donker op de lichte kleur van Binnen, zodat
    // Accent er minstens 4,5:1 tegen staat
    let vak = ((x - 50.0) as u32, (y - 24.0) as u32, 100, 48);
    let donker: Vec<[u8; 3]> = (vak.0..vak.0 + vak.2)
        .flat_map(|px| (vak.1..vak.1 + vak.3).map(move |py| (px, py)))
        .map(|(px, py)| b.get_pixel(px, py).0)
        .filter(|p| p.iter().all(|&c| c < 110))
        .collect();
    assert!(donker.len() > 1500, "het label staat op een donker plaatje: {} pixels", donker.len());
    let lum = |p: [u8; 3]| {
        let l = |c: u8| {
            let c = f32::from(c) / 255.0;
            if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * l(p[0]) + 0.7152 * l(p[1]) + 0.0722 * l(p[2])
    };
    let plaatje = donker.iter().map(|p| lum(*p)).sum::<f32>() / donker.len() as f32;
    let contrast = (lum(hex("#ffc94d")) + 0.05) / (plaatje + 0.05);
    assert!(contrast >= 4.5, "Accent op het plaatje: {contrast:.1}:1");
}

#[test]
#[ignore = "heeft Vulkan nodig (GPU of lavapipe)"]
fn proef_provincie_de_vijf_sjablonen_over_de_kaart() {
    let mut p = Proef::nieuw(None);
    p.doe(Opdracht::ZetKaartbeeldDirect {
        kaartbeeld: Some(Kaartbeeld { modus: Kaartmodus::GrootstePartij, ..Default::default() }),
    });
    let set = "ps2027-PV26".to_string();
    for (naam, g) in [
        ("zetelbalk", zetelbalk(&set)),
        ("twee-sets", Graphic::TweeSets { set: "ps2023-PV26".into(), tweede: set.clone(), grootste: None, cijfers: None }),
        ("uitslag-per-partij", Graphic::UitslagPerPartij { set: set.clone(), grootste: None, cijfers: None, restzetel_voetnoot: false }),
        ("winst-en-verlies", Graphic::WinstEnVerlies { set: set.clone(), vergelijk_met: None, cijfers: None }),
        ("partij-uitgelicht", partij_uitgelicht(false)),
    ] {
        p.bekijk(g, &format!("provincie-sjabloon-{naam}.png"));
        assert_eq!(p.stand.camera.standpunt, "kaart-PV26", "{naam}");
        assert_eq!(p.kaartset().dekking, 1.0, "{naam}: over de Kaart");
    }
}

#[test]
#[ignore = "heeft een GPU en de Eerste Kamerzaal uit zaal/maak.sh nodig (UITSLAGAVOND_ZAAL)"]
fn proef_provincie_de_zetelbalk_van_de_eerste_kamer_staat_over_de_zaal() {
    let map = std::env::var_os("UITSLAGAVOND_ZAAL").map(std::path::PathBuf::from).expect("zet UITSLAGAVOND_ZAAL");
    let mut p = Proef::nieuw(Some(map));
    for _ in 0..3000 {
        stap(&mut p.app);
        if p.app.world().resource::<crate::zaal::ZaalKlaar>().0 {
            break;
        }
    }
    p.stappen(60);
    let b = p.bekijk(zetelbalk("ek2027"), "eerste-kamer-zetelbalk-zaal.png");
    assert_eq!(p.stand.camera.standpunt, gedeeld::camera::BOVEN_HET_PANEEL);
    assert_eq!(p.kaartset().dekking, 0.0, "de Zaal, niet de Kaart");
    assert_eq!(p.stand.stoelkleuren.len(), 75);
    let balk = pixels_als(&b, (96, 838, 1728, 52), hex(GLPVDA), 18);
    assert!(balk > 3000, "GL-PvdA in de Zetelbalk: {balk} pixels");
}

#[test]
#[ignore = "heeft Vulkan nodig (GPU of lavapipe)"]
fn proef_provincie_de_verloopgrafiek_groeit_mee_met_de_kleinste_letter() {
    let mut p = Proef::nieuw(None);
    let mut stijl = p.stand.stijl.clone();
    stijl.kleinste_letter = 30;
    p.doe(Opdracht::ZetStijl { stijl });
    let b = p.bekijk(partij_uitgelicht(false), "provincie-partij-uitgelicht-kleinste-letter-30.png");
    let vak = (
        VERLOOPGRAFIEK_PLEK.x as u32,
        VERLOOPGRAFIEK_PLEK.y as u32,
        VERLOOPGRAFIEK_PLEK.breedte,
        VERLOOPGRAFIEK_PLEK.hoogte,
    );
    assert!(pixels_als(&b, vak, hex(GLPVDA), 18) > 800, "de kolommen staan er nog, kleiner");
}

/// De opgetilde Provincie en haar label raken niets van wat er in de Ether over de Kaart ligt.
fn staat_vrij(p: &mut Proef, code: Onderdeel) {
    let bezet = p.stand.bezet_bij_provincie(false, code);
    assert!(!bezet.is_empty());
    let punt = p.app.world().resource::<crate::camera::Cameraplekken>().ether.expect("camera van de Ether");
    let provincie = kaart::provincie_in_beeld(&punt.stand, code).expect("in beeld");
    let set = p.kaartset();
    let label = set.labels.iter().find(|l| l.provincie == code && l.zichtbaar).expect("label van de Provincie");
    let [x, y] = label.plek.unwrap();
    let [b, h] = label.maat;
    assert!(b > 0.0 && h > 0.0, "label na de layout: {:?}", label.maat);
    let label = gedeeld::sjabloon::Plek { x: (x - b / 2.0) as i32, y: (y - h / 2.0) as i32, breedte: b as u32, hoogte: h as u32 };
    for blok in &bezet {
        assert!(!provincie.raakt(blok, 0), "Provincie {provincie:?} raakt {blok:?}");
        assert!(!label.raakt(blok, 0), "label {label:?} raakt {blok:?}");
    }
    assert!(provincie.y >= 0 && provincie.onder() <= 1080, "{provincie:?}");
}

#[test]
#[ignore = "heeft Vulkan nodig (GPU of lavapipe)"]
fn proef_provincie_partij_uitgelicht_staat_vrij_van_de_naam_bovenin() {
    let mut p = Proef::nieuw(None);
    p.bekijk(partij_uitgelicht(false), "partij-uitgelicht-utrecht-standaard.png");
    staat_vrij(&mut p, Onderdeel::PV26);
    // dezelfde Graphic in een Stijl met grotere Plekken, zoals NvdD
    let Some(map) = std::env::var_os("UITSLAGAVOND_STIJL") else { return };
    p.neem_stijl(std::path::Path::new(&map));
    p.bekijk(partij_uitgelicht(false), "partij-uitgelicht-utrecht-stijl.png");
    staat_vrij(&mut p, Onderdeel::PV26);
}

//! De studio in de tijd, zonder videokaart: wat staat er, waar komt het in beeld, en wanneer is het weg.

use std::path::Path;

use gedeeld::ar::{Arbeeld, Studio, Trackingstand};
use gedeeld::camera::Camerapunt;
use gedeeld::kaart::Wereld;
use gedeeld::onderdeel::Onderdeel;
use gedeeld::{Herkomst, Opdracht, Stand, Uitzendmodus};
use glam::{Vec2, Vec3};
use heaven_asset::ImageId;

use super::feed::proef::{hangende_feed, wacht_tot};
use super::net::Net;
use super::opzet::{Achter, Nieuw, Opzet, Soort, Vlakbeeld};
use super::pakket::{self, Pakket};
use super::podium::Indeling;
use super::ruimte::Kijk;
use super::set::{Bron, Invoer, Middelen, Set};
use super::{Lopend, Videovlakken, gewenste_platen, te_tonen};
use crate::layout2d::{Beeld, Beelden, Letterkast};

const BEELD: f32 = 0.02;
const VERHOUDING: f32 = 16.0 / 9.0;

/// De cijfers van de repetitie, met alle Provincies binnen.
const BESTANDEN: [&str; 4] = [
    include_str!("../../../../cijfers/repetitie-ps-2027/00-historie.json"),
    include_str!("../../../../cijfers/repetitie-ps-2027/10-partijen.json"),
    include_str!("../../../../cijfers/repetitie-ps-2027/15-stemwaarden.json"),
    include_str!("../../../../cijfers/repetitie-ps-2027/04-00-volledig/20-stand.json"),
];

/// Een camera schuin boven een podium, dezelfde camera met het paneel op een tafel, en een Bewegende camera.
fn schrijf_pakket(map: &Path) {
    let stand = serde_json::json!({"positie": [1.36, 1.56, 5.45], "draai": 0.273, "helling": -0.16, "beeldhoek": 0.61});
    let tafel = serde_json::json!({"positie": [0.0, 1.45, 4.0], "draai": 0.0, "helling": 0.0, "beeldhoek": 0.4});
    let studio = serde_json::json!({
        "naam": "Proefstudio", "diepte_stap_m": 0.001,
        "plek": {"positie": [0.0, 1.0, 0.0], "breedte": 0.8},
        "standen": [
            {"nummer": 1, "naam": "Podium", "beeld": "1.png", "diepte": "1-diepte.png", "overscan": 1.15, "podium": true, "stand": stand},
            {"nummer": 2, "naam": "Tafel", "beeld": "1.png", "diepte": "1-diepte.png", "overscan": 1.15, "stand": tafel}],
        "cameras": [{"nummer": 1, "naam": "Rijdt", "video": "geen.mp4", "fps": 50.0, "referenties": [], "stand": tafel}]
    });
    std::fs::write(map.join("studio.json"), studio.to_string()).unwrap();
}

struct Proef {
    set: Set,
    stand: Stand,
    pakket: Pakket,
    versie: u64,
    snede: u32,
    gevonden: Option<Kijk>,
    net: Net,
    letters: Letterkast,
    _map: tempfile::TempDir,
}

impl Proef {
    fn nieuw(bron: Bron) -> Self {
        let map = tempfile::tempdir().unwrap();
        schrijf_pakket(map.path());
        let mut p = Self {
            set: Set::nieuw(bron),
            stand: Stand::default(),
            pakket: pakket::lees(map.path()).unwrap(),
            versie: 0,
            snede: 0,
            gevonden: None,
            net: Net::default(),
            letters: Letterkast::ingebouwd(),
            _map: map,
        };
        p.doe(Opdracht::ZetUitzendmodus { modus: Uitzendmodus::ProvincialeStaten });
        p.stand.gebruik_studio(Some(Studio::laad(p._map.path()).unwrap()));
        for json in BESTANDEN {
            p.stand.cijfers.lees_invoer("proef.json", "20:00", &serde_json::from_str(json).unwrap());
        }
        p.stand.herbereken_doorrekening(1);
        p.doe(Opdracht::ZetKabinet { partijen: ["vvd", "cda", "d66"].map(String::from).to_vec() });
        p
    }

    fn doe(&mut self, o: Opdracht) {
        self.versie += 1;
        self.stand.voer_uit(&o, &Herkomst { door: "Proef", volgnummer: self.versie, tijd_ms: 0 }).unwrap();
    }

    fn toon(&mut self, ar: Arbeeld, camera: &str) {
        self.doe(Opdracht::ZetArKlaar { ar, standpunt: Some(camera.into()) });
        self.doe(Opdracht::Toon { versie: None });
        self.snede += 1;
    }

    fn beeld(&mut self, sprong: Option<f32>) -> (Opzet, Nieuw) {
        let letter = &self.stand.camera.standpunt;
        let s = self.stand.standpunt(letter).unwrap();
        let feed = gedeeld::ar::camera_van_sleutel(letter);
        let punt = Camerapunt { stand: s.stand, snede: self.snede, wereld: s.wereld, provincie: s.provincie, feed };
        let invoer = Invoer {
            stand: &self.stand,
            versie: self.versie,
            middelen: &Middelen::default(),
            eigen_ledwand: false,
            punt,
            sprong,
            dt: BEELD,
            pakket: Some(&self.pakket),
            gevonden: self.gevonden,
            indeling: (&Indeling::default(), 1),
            binnen: &|_| true,
            beelden: &Beelden::new(),
            wandkaart: Beeld { id: ImageId(0), maat: Vec2::ONE },
        };
        let (opzet, nieuw) = self.set.stap(&invoer, &mut self.letters);
        if let Some(net) = &nieuw.blokken {
            self.net.clone_from(net);
        }
        (opzet, nieuw)
    }

    fn na(&mut self, seconden: f32) -> Opzet {
        for _ in 1..(seconden / BEELD) as usize {
            self.beeld(None);
        }
        self.beeld(None).0
    }

    /// Alle punten van het paneel of het podium die te zien zijn, in beeld: 1 is de bovenrand. Zonder het land; dat blijft
    /// binnen het glas ([`super::podium`]).
    fn in_beeld(&self, o: &Opzet) -> Vec<Vec2> {
        let vlak = Net::vlakken(1);
        let mut uit = Vec::new();
        for d in &o.dingen {
            let punten: Vec<Vec3> = match d.soort {
                Soort::Blokken => {
                    let zichtbaar = self.net.punten.iter().filter(|p| d.rijen[p.rij as usize].zichtbaar());
                    zichtbaar.map(|p| d.rijen[p.rij as usize].punt(p.plek.into())).collect()
                }
                Soort::Glas(_) | Soort::Vlakken(Vlakbeeld::Bord | Vlakbeeld::Tekst | Vlakbeeld::Vlek) => {
                    d.rijen.iter().flat_map(|r| vlak.punten.iter().map(|p| r.punt(p.plek.into()))).collect()
                }
                _ => continue,
            };
            uit.extend(punten.into_iter().map(|p| o.kijk.in_beeld(p, VERHOUDING)));
        }
        uit
    }
}

fn arbeelden() -> [Arbeeld; 10] {
    let (vvd, provincie) = (String::from("vvd"), Onderdeel::PV27);
    [
        Arbeeld::Nederland,
        Arbeeld::EersteKamerZaal,
        Arbeeld::EersteKamerStaven,
        Arbeeld::Kabinet,
        Arbeeld::Provincie { provincie },
        Arbeeld::ProvincieVerschil { provincie },
        Arbeeld::Partijsterkte { partij: vvd.clone() },
        Arbeeld::Partijverschil { partij: vvd },
        Arbeeld::Binnen,
        Arbeeld::Nederland,
    ]
}

fn soorten(o: &Opzet) -> Vec<&Soort> {
    o.dingen.iter().map(|d| &d.soort).collect()
}

fn landen(o: &Opzet) -> usize {
    soorten(o).iter().filter(|s| matches!(s, Soort::Land(_))).count()
}

#[test]
fn elk_ar_beeld_staat_op_het_podium_onder_het_tafelblad() {
    // de rand van een tafelblad van 1,25 meter hoog en 0,83 meter naar voren, in beeldlijnen
    const TAFELRAND: f32 = 378.0;
    let mut p = Proef::nieuw(Bron::Ether);
    for ar in arbeelden() {
        p.toon(ar.clone(), "studio-1");
        // ook onderweg: de vormen groeien en schuiven
        for seconden in [0.3, 0.5, 2.5] {
            let o = p.na(seconden);
            let punten = p.in_beeld(&o);
            let hoogste = punten.iter().map(|q| (1.0 - q.y) * 540.0).fold(f32::MAX, f32::min);
            assert!(hoogste >= TAFELRAND, "{ar:?} na {seconden}: iets op lijn {hoogste}");
        }
        let o = p.na(BEELD);
        assert!(soorten(&o).iter().any(|s| matches!(s, Soort::Glas(_))), "{ar:?}: het glas staat er");
        assert!(soorten(&o).contains(&&Soort::Vlakken(Vlakbeeld::Bord)), "{ar:?}: met zijn tekst");
    }
}

#[test]
fn op_de_tafel_staan_de_blokken_op_het_paneel_en_nergens_dubbel() {
    let mut p = Proef::nieuw(Bron::Ether);
    for ar in arbeelden() {
        p.toon(ar.clone(), "studio-2");
        let o = p.na(3.0);
        assert_eq!(o.tafel, Some(1.0), "{ar:?} spiegelt in het blad");
        assert_eq!(landen(&o), usize::from(ar.kaartbeeld().is_some()), "{ar:?}");
        let rijen = |d: &super::opzet::Ding| d.rijen.iter().filter(|r| r.zichtbaar()).count();
        let blokken: Vec<usize> = o.dingen.iter().filter(|d| d.soort == Soort::Blokken).map(rijen).collect();
        // eerst de blokken voor het glas, dan de vier latten eromheen
        let hoort = match ar {
            Arbeeld::EersteKamerZaal => vec![76, 4],
            Arbeeld::EersteKamerStaven => vec![gedeeld::ar::STAVEN_OP_PANEEL, 4],
            Arbeeld::Kabinet => vec![5, 4],
            _ => vec![4],
        };
        assert_eq!(blokken, hoort, "{ar:?}");
        // elke rij die de vormen noemen, bestaat
        let laatste = p.net.punten.iter().map(|q| q.rij as usize).max().unwrap();
        assert!(o.dingen.iter().filter(|d| d.soort == Soort::Blokken).all(|d| d.rijen.len() > laatste), "{ar:?}");
    }
}

#[test]
fn zonder_houvast_van_de_tracking_is_het_paneel_meteen_weg_ook_na_een_knip() {
    let mut p = Proef::nieuw(Bron::Ether);
    p.toon(Arbeeld::Nederland, "camera-1");
    let kijk = Kijk { plek: Vec3::new(0.0, 1.45, 4.0), draai: glam::Quat::IDENTITY, hoek: 0.4 };
    assert!(p.na(1.0).dingen.is_empty(), "nog niet gevonden");
    p.gevonden = Some(kijk);
    assert_eq!(landen(&p.na(2.0)), 1);
    p.gevonden = None;
    let o = p.na(BEELD);
    assert!(o.dingen.is_empty(), "in hetzelfde beeld weg: {:?}", soorten(&o));
    assert_eq!(o.achter, Some(Achter::Camera(1)), "het videobeeld loopt door");
    // gevonden na een knip: het paneel komt opnieuw uit de tafel, gedraaid naar de nieuwe camera
    p.snede += 1;
    assert!(p.na(0.5).dingen.is_empty());
    p.gevonden = Some(Kijk { plek: Vec3::new(2.0, 1.45, 4.0), ..kijk });
    let o = p.na(BEELD);
    assert_eq!(o.kijk.plek.x, 2.0);
    assert_eq!(landen(&o), 0, "de plaat is nog onderweg");
    assert_eq!(landen(&p.na(2.0)), 1);
}

#[test]
fn het_land_vliegt_maar_een_keer_en_neemt_het_glas_niet_mee() {
    for camera in ["studio-1", "studio-2"] {
        for ar in [Arbeeld::Nederland, Arbeeld::Provincie { provincie: Onderdeel::PV27 }] {
            let mut p = Proef::nieuw(Bron::Ether);
            // de Kaart is al eens in beeld geweest, of komt met de sprong
            p.toon(ar.clone(), camera);
            p.na(3.0);
            p.doe(Opdracht::ZetArVolledig { aan: true });
            assert_eq!(p.stand.wereld_en_provincie_van(&p.stand.camera.standpunt).0, Wereld::Kaart);
            for i in 0..60 {
                let t = i as f32 * BEELD;
                let (o, _) = p.beeld(Some(t));
                assert_eq!(landen(&o), 1, "{camera} {ar:?} na {t}");
                assert!(o.scherven.is_some_and(|s| (s.dicht >= 1.0) == (t >= 0.58)), "{t}");
                let glas = soorten(&o).iter().any(|s| matches!(s, Soort::Glas(_)));
                assert!(!glas || t < 0.66, "{camera} {ar:?}: het glas hangt er nog na {t}");
            }
            // en terug: het staat er meteen al
            p.doe(Opdracht::ZetArVolledig { aan: false });
            p.snede += 1;
            let (o, _) = p.beeld(Some(1.2));
            assert_eq!(landen(&o), 1, "{camera} {ar:?} terug");
            let (o, _) = p.beeld(Some(0.0));
            assert!(soorten(&o).iter().any(|s| matches!(s, Soort::Glas(_))), "{camera} {ar:?} terug");
        }
    }
}

#[test]
fn het_voorbeeld_toont_meteen_wat_na_take_te_zien_is() {
    let mut p = Proef::nieuw(Bron::Klaar);
    p.toon(Arbeeld::Leeg, "studio-2");
    p.doe(Opdracht::ZetArKlaar { ar: Arbeeld::EersteKamerStaven, standpunt: None });
    let (o, nieuw) = p.beeld(None);
    assert!(nieuw.tekst.is_some() && nieuw.blokken.is_some());
    let later = p.na(2.0);
    assert_eq!(p.in_beeld(&o), p.in_beeld(&later), "en daarna beweegt er niets meer");
}

#[test]
fn tekst_en_vormen_gaan_alleen_naar_de_kaart_als_er_iets_verandert() {
    let mut p = Proef::nieuw(Bron::Ether);
    for camera in ["studio-1", "studio-2"] {
        p.toon(Arbeeld::EersteKamerStaven, camera);
        p.na(3.0);
        for _ in 0..50 {
            assert_eq!(p.beeld(None).1, Nieuw::default(), "{camera}");
        }
        // een nieuwe Stand met dezelfde cijfers ook niet
        p.doe(Opdracht::ZetArKlaar { ar: Arbeeld::Nederland, standpunt: None });
        assert_eq!(p.beeld(None).1, Nieuw::default(), "{camera}");
    }
}

#[test]
fn een_camera_zonder_nieuw_beeld_is_kwijt_en_neemt_het_paneel_mee() {
    let map = tempfile::tempdir().unwrap();
    let mut feed = hangende_feed(map.path());
    let mut eerste = None;
    wacht_tot("het eerste beeld", || {
        eerste = feed.nieuwste();
        eerste.is_some()
    });
    let vast = tracking::Meting { status: tracking::Status::Vast, punten: 200, ..eerste.unwrap().meting };
    let vlakken = Videovlakken { helder: ImageId(0), kleur: ImageId(1) };
    let mut l = Lopend { feed, vlakken, meting: Some(vast), ongebruikt: 0.0 };
    l.verval();
    assert_eq!(l.melding().unwrap().stand, Trackingstand::Vast, "een beeld later is hij er nog");
    let mut p = Proef::nieuw(Bron::Ether);
    p.toon(Arbeeld::Nederland, "camera-1");
    p.gevonden = l.gevonden();
    assert_eq!(landen(&p.na(2.0)), 1);
    std::thread::sleep(std::time::Duration::from_millis(550));
    l.verval();
    assert_eq!(l.melding().map(|m| (m.stand, m.punten)), Some((Trackingstand::Kwijt, 0)));
    p.gevonden = l.gevonden();
    let (o, _) = p.beeld(None);
    assert!(o.dingen.is_empty(), "het paneel is weg");
    assert_eq!(o.achter, Some(Achter::Camera(1)), "het laatste beeld blijft staan");
}

#[test]
fn een_camera_zonder_beeld_laat_staan_wat_live_is() {
    let p = Proef::nieuw(Bron::Ether);
    let punt = |letter: &str| {
        let s = p.stand.standpunt(letter).unwrap();
        let feed = gedeeld::ar::camera_van_sleutel(letter);
        Camerapunt { stand: s.stand, snede: 0, wereld: s.wereld, provincie: s.provincie, feed }
    };
    let (podium, tafel, camera) = (punt("studio-1"), punt("studio-2"), punt("camera-1"));
    let (geen, wel) = (|a| a != Achter::Camera(1), |_| true);
    assert_eq!(te_tonen(Some(&p.pakket), camera, Some(tafel), &geen), tafel);
    assert_eq!(te_tonen(Some(&p.pakket), camera, Some(tafel), &wel), camera);
    assert_eq!(te_tonen(Some(&p.pakket), camera, None, &geen), camera, "er was nog niets");
    // de studio vloeit weg naar de Kaart: haar beeld gaat voor wat klaarstaat, en er staan er nooit meer dan twee
    assert_eq!(gewenste_platen(&p.pakket, &[tafel, podium, tafel]), [1, 0]);
    assert_eq!(gewenste_platen(&p.pakket, &[camera, tafel, podium]), [1, 0]);
}

#[test]
fn een_camera_met_een_onmogelijk_tempo_wordt_geweigerd() {
    let mut p = Proef::nieuw(Bron::Ether);
    for fps in [0.0, -25.0, f64::NAN, f64::INFINITY] {
        p.pakket.cameras[0].fps = fps;
        let fout = pakket::lees_referenties(p._map.path(), &p.pakket, &p.pakket.cameras[0]).err().unwrap();
        assert!(fout.contains("beelden per seconde"), "{fout}");
    }
}

#[test]
fn zetellijn_houdt_de_zetels_en_de_grens_vast_bij_een_knip() {
    let mut p = Proef::nieuw(Bron::Ether);
    p.stand.studio.as_mut().unwrap().ledwand =
        Some(gedeeld::ar::Ledwand { positie: [0., 1.75, -4.455], breedte: 6., hoogte: 2.035 });
    let kabinet = Arbeeld::ZetellijnKabinet;
    p.toon(kabinet.clone(), "studio-2");
    let begin = p.na(1.6);
    let balk = |o: &Opzet| o.dingen.iter().find(|d| d.soort == Soort::Vlakken(Vlakbeeld::Bord)).unwrap().rijen.clone();
    assert!(p.beeld(None).1.bord.is_none());
    p.toon(kabinet, "studio-1");
    let na = p.beeld(None).0;
    assert_ne!(na.kijk.plek, begin.kijk.plek);
    // De boog volgt de zichtbare kant van het podium. Een knip mag de
    // opkomst of de verdeling van de zetels niet opnieuw starten.
    let rijen = balk(&na);
    for (a, b) in balk(&begin).iter().rev().zip(rijen.iter().rev()).take(76) {
        assert_eq!((a.kleur, a.uv), (b.kleur, b.uv));
    }
    assert!(p.in_beeld(&na).iter().all(|q| q.y < 1. - 378. / 540.));
    let pro = Arbeeld::ZetellijnMet { partij: "pro".into() };
    p.toon(pro.clone(), "studio-1");
    let (nu, nieuw) = p.beeld(None);
    assert!(nieuw.bord.is_some());
    assert_eq!(rijen.last(), balk(&nu).last());
    let onderweg = balk(&p.na(0.35));
    let einde = balk(&p.na(1.25));
    assert_ne!(onderweg, einde);
    assert_eq!(rijen.last(), einde.last());
    assert_ne!(rijen, einde);
    p.toon(Arbeeld::Nederland, "studio-1");
    p.na(0.24);
    assert!(p.beeld(None).1.bord.is_some());
    p.toon(pro, "studio-1");
    p.na(1.5);
    p.toon(Arbeeld::Leeg, "studio-1");
    assert!(p.na(1.).dingen.is_empty());
}

#[test]
fn bij_een_ander_scenario_blijft_elk_vak_op_zijn_plek() {
    let mut p = Proef::nieuw(Bron::Ether);
    p.stand.studio.as_mut().unwrap().ledwand =
        Some(gedeeld::ar::Ledwand { positie: [0., 1.75, -4.455], breedte: 6., hoogte: 2.035 });
    p.toon(Arbeeld::ZetellijnKabinet, "studio-1");
    p.doe(Opdracht::ZetArVolledig { aan: true });
    let balk =
        |beeld: Opzet| beeld.dingen.into_iter().flat_map(|d| d.rijen).filter(super::zetellijn::is_zetel).collect::<Vec<_>>();
    let basis = balk(p.na(1.6));
    assert_eq!(basis.len(), 75);
    for partij in ["bbb", "pro", "bbb"] {
        p.toon(Arbeeld::ZetellijnMet { partij: partij.into() }, "studio-1");
        for _ in 0..30 {
            let nu = balk(p.beeld(None).0);
            assert_eq!(nu.len(), 75);
            for (a, b) in basis.iter().zip(nu) {
                assert_eq!(a.vorm, b.vorm);
            }
        }
    }
}

#[test]
fn een_doorlopende_balk_per_partij_bij_uitklappen_omkeren_en_een_knip() {
    let mut p = Proef::nieuw(Bron::Ether);
    p.stand.studio.as_mut().unwrap().ledwand =
        Some(gedeeld::ar::Ledwand { positie: [0., 1.75, -4.455], breedte: 6., hoogte: 2.035 });
    for provincie in Onderdeel::PROVINCIES {
        let actueel = p.stand.cijfers.hoogste_set(provincie).unwrap();
        let mut per_partij = actueel.zetels.values().filter(|&&n| n > 0).copied().collect::<Vec<_>>();
        per_partij.sort_by_key(|&n| std::cmp::Reverse(n));
        let ar = Arbeeld::ZetellijnProvincie { provincie };
        p.toon(ar.clone(), "studio-1");
        let controle = |beeld: &Opzet| {
            let rijen = beeld.dingen.iter().flat_map(|d| &d.rijen);
            let vlakken = rijen.filter(|r| super::zetellijn::is_statenbalk(r)).collect::<Vec<_>>();
            // Elke balk gebruikt de hele textuur, verdeeld over de kromming.
            let balken = vlakken.chunk_by(|a, b| a.uv[0] < b.uv[0]).collect::<Vec<_>>();
            assert_eq!(balken.len(), per_partij.len(), "{provincie:?}");
            let mut schaal = None;
            for (balk, &zetels) in balken.iter().zip(&per_partij) {
                for paar in balk.windows(2) {
                    for y in [-0.5, 0.5] {
                        let rechts = paar[0].punt(Vec3::new(0.5, y, 0.));
                        let links = paar[1].punt(Vec3::new(-0.5, y, 0.));
                        assert!(rechts.distance(links) < 1e-5, "naad in {provincie:?}");
                    }
                }
                let mut lengte = 0.;
                for r in *balk {
                    assert_eq!(r.kleur, balk[0].kleur);
                    assert_eq!(r.kleur[3], 1.);
                    let links = r.punt(Vec3::NEG_X * 0.5);
                    let rechts = r.punt(Vec3::X * 0.5);
                    lengte += links.distance(rechts);
                    for kant in [links, rechts] {
                        let punt = beeld.kijk.in_beeld(kant, VERHOUDING);
                        assert!(punt.abs().max_element() < 1., "{provincie:?} {punt:?}");
                    }
                }
                // Meet langs de boog, vóór de perspectiefprojectie.
                let eenheid = lengte / f32::from(zetels);
                let basis = *schaal.get_or_insert(eenheid);
                assert!((eenheid / basis - 1.).abs() < 0.01, "{provincie:?}: {eenheid} vs {basis}");
            }
        };
        controle(&p.na(1.6));
        for (aan, beelden) in [(true, 40), (false, 13), (true, 50), (false, 70)] {
            p.doe(Opdracht::ZetArVolledig { aan });
            for _ in 0..beelden {
                controle(&p.beeld(None).0);
            }
            if beelden == 50 {
                p.toon(ar.clone(), "studio-2");
                controle(&p.beeld(None).0);
            }
        }
    }
}

#[test]
fn een_directe_wissel_tussen_staten_en_kamer_mengt_geen_uitslagen() {
    let mut p = Proef::nieuw(Bron::Ether);
    p.stand.studio.as_mut().unwrap().ledwand =
        Some(gedeeld::ar::Ledwand { positie: [0., 1.75, -4.455], breedte: 6., hoogte: 2.035 });
    let provincie = Arbeeld::ZetellijnProvincie { provincie: Onderdeel::PV29 };
    let controle = |beeld: Opzet| {
        let kaart = beeld.dingen.iter().any(|d| matches!(d.soort, Soort::Relief(..)));
        let zetels = beeld.dingen.iter().flat_map(|d| &d.rijen).filter(|r| super::zetellijn::is_zetel(r)).count();
        assert_eq!(zetels, if kaart { 0 } else { 75 });
        kaart
    };
    p.toon(provincie.clone(), "studio-1");
    p.doe(Opdracht::ZetArVolledig { aan: true });
    assert!(controle(p.na(1.6)));
    for (ar, kaart) in [(Arbeeld::ZetellijnEersteKamer, false), (provincie, true)] {
        p.toon(ar, "studio-1");
        assert!(p.stand.zetellijn_volledig);
        for _ in 0..25 {
            controle(p.na(BEELD));
        }
        assert_eq!(controle(p.na(1.)), kaart);
    }
}

#[test]
fn zetellijn_ontvouwt_keert_halverwege_en_vult_het_kader_op_elke_lens() {
    let mut p = Proef::nieuw(Bron::Ether);
    p.stand.studio.as_mut().unwrap().ledwand =
        Some(gedeeld::ar::Ledwand { positie: [0., 1.75, -4.455], breedte: 6., hoogte: 2.035 });
    let posities = |o: &Opzet| {
        assert_eq!(o.dingen.iter().filter(|d| matches!(d.soort, Soort::Relief(..))).count(), 1);
        let bord = o.dingen.iter().find(|d| d.soort == Soort::Vlakken(Vlakbeeld::Bord)).unwrap();
        // De boog zelf blijft staan terwijl de korte score en de tabel elkaar afwisselen.
        bord.rijen
            .iter()
            .take_while(|r| r.uv[1] == bord.rijen[0].uv[1])
            .map(|r| o.kijk.in_beeld(r.punt(Vec3::ZERO), VERHOUDING))
            .collect::<Vec<_>>()
    };
    p.toon(Arbeeld::Zetellijn, "studio-1");
    let lijn = p.na(0.1);
    let half = p.na(0.12);
    let start = p.na(1.6);
    let randen = |o: &Opzet| {
        let punten = p.in_beeld(o);
        punten.iter().fold((1_f32, -1_f32), |(min, max), q| (min.min(q.y), max.max(q.y)))
    };
    let (onder, boven) = randen(&start);
    assert!((randen(&lijn).0 - onder).abs() < 0.001);
    assert!((randen(&half).0 - onder).abs() < 0.001);
    assert!(randen(&lijn).1 < randen(&half).1 && randen(&half).1 < boven);
    assert!(lijn.dingen.iter().all(|d| !matches!(d.soort, Soort::Relief(..))));
    let begin = posities(&start);
    p.doe(Opdracht::ZetArVolledig { aan: true });
    let heen = posities(&p.na(0.6));
    assert_ne!(begin, heen);
    p.doe(Opdracht::ZetArVolledig { aan: false });
    let terug = posities(&p.beeld(None).0);
    assert!(heen[0].distance(terug[0]) < 0.06);
    assert_eq!(begin, posities(&p.na(1.)));
    p.doe(Opdracht::ZetArVolledig { aan: true });
    let vol = p.na(1.6);
    assert_eq!(start.kijk, vol.kijk);
    let rand = p.in_beeld(&vol);
    for x in [-1., 1.] {
        for y in [-1., 1.] {
            assert!(rand.iter().any(|q| x * q.x >= 1. && y * q.y >= 1.));
        }
    }
    p.toon(Arbeeld::Zetellijn, "studio-2");
    let na = p.beeld(None).0;
    for (a, b) in posities(&vol).iter().zip(posities(&na)) {
        assert!(a.distance(b) < 0.0001, "{a:?} {b:?}");
    }
    p.doe(Opdracht::ZetArVolledig { aan: false });
    p.toon(Arbeeld::Zetellijn, "studio-1");
    assert_eq!(start.dingen, p.na(1.6).dingen);
}

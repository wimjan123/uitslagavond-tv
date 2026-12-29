//! De uitslag-Sjablonen op een Provincie over de Kaart (#70), en de Videowand (#74).

use gedeeld::kaart::{NEDERLAND, provincie_in_beeld};
use gedeeld::kaartbeeld::LEGENDA_BOVEN;
use gedeeld::sjabloon::{Plek, Stijl, luminantie};
use gedeeld::videowand::Wandstand;
use heaven_asset::{Fill, Stroke};

use super::super::lineair;
use super::*;
use crate::layout2d::vel::inkt;
use crate::videowand::{HERSTEL_KNOP, Videowand, modusknop, tegel, tik};

pub(super) fn zetelbalk(set: &str) -> Graphic {
    Graphic::Zetelbalk { set: set.into(), grootste: None, cijfers: None, restzetel_voetnoot: false, kabinetsteller: false }
}

fn partij_uitgelicht() -> Graphic {
    Graphic::PartijUitgelicht { set: "ps2027-PV26".into(), partij: "glpvda".into(), cijfers: None, zonder_verloopgrafiek: false }
}

fn plek_van(l: &Label) -> Plek {
    let ([x, y], [b, h]) = (l.midden, l.maat);
    Plek { x: (x - b / 2.0) as i32, y: (y - h / 2.0) as i32, breedte: b as u32, hoogte: h as u32 }
}

/// Een Kaartbeeld in de Ether, los van een Graphic.
fn met_kaartbeeld() -> Stand {
    let mut s = utrecht_stand();
    doe(&mut s, &mut 50, Opdracht::ZetKaartbeeldDirect { kaartbeeld: Some(Kaartbeeld::default()) });
    s
}

#[test]
fn bij_de_zetelbalk_staat_de_legenda_bovenin_en_alleen_utrecht_heeft_een_label() {
    let mut s = met_kaartbeeld();
    let punt = toon(&mut s, zetelbalk("ps2027-PV26"));
    let mut p = Proef::nieuw(Rol::Ether, &s, punt);
    let t = p.tekst();
    assert_eq!(p.kaart.dekking(), 1.0);
    assert_eq!(t.labels.iter().map(|l| l.provincie).collect::<Vec<_>>(), [Onderdeel::PV26]);
    assert_eq!(t.legenda.expect("legenda").1.y, LEGENDA_BOVEN, "niet over het label van Utrecht");
    assert_eq!(t.stoelen, 0, "de zetels staan al in de Zetelbalk");
}

/// De opgetilde Provincie, haar label en de legenda raken niets van wat er in de Ether over de Kaart ligt.
#[test]
fn de_provincie_haar_label_en_de_legenda_staan_vrij_van_elke_graphic() {
    let set = "ps2027-PV26".to_string();
    for graphic in [
        zetelbalk(&set),
        partij_uitgelicht(),
        Graphic::TweeSets { set: "ps2023-PV26".into(), tweede: set.clone(), grootste: None, cijfers: None },
    ] {
        let mut s = met_kaartbeeld();
        let naam = format!("{graphic:?}");
        let punt = toon(&mut s, graphic);
        assert_eq!(s.camera.standpunt, "kaart-PV26");
        let bezet = s.bezet_bij_provincie(false, Onderdeel::PV26);
        assert!(!bezet.is_empty());
        let provincie = provincie_in_beeld(&punt.stand, Onderdeel::PV26).expect("in beeld");
        assert!(provincie.y >= 0 && provincie.onder() <= 1080, "{provincie:?}");
        let mut p = Proef::nieuw(Rol::Ether, &s, punt);
        let t = p.tekst();
        let label = plek_van(t.labels.first().expect("het label van Utrecht"));
        for blok in &bezet {
            assert!(!provincie.raakt(blok, 0), "{naam}: Provincie {provincie:?} raakt {blok:?}");
            assert!(!label.raakt(blok, 0), "{naam}: label {label:?} raakt {blok:?}");
        }
        if let Some((_, legenda)) = t.legenda {
            assert!(!legenda.raakt(&label, 0), "{naam}: de legenda raakt het label");
            // de server houdt de camera al vrij van de legenda: zij staat precies waar hij haar verwacht
            assert!(bezet.contains(&legenda), "{naam}: legenda {legenda:?} niet in {bezet:?}");
            let andere = bezet.iter().filter(|b| **b != legenda);
            assert!(andere.into_iter().all(|b| !legenda.raakt(b, 0)), "{naam}: legenda {legenda:?} raakt een Blok");
        }
    }
}

#[test]
fn partij_uitgelicht_kleurt_op_sterkte_met_de_legenda_ernaast() {
    let mut s = utrecht_stand();
    let punt = toon(&mut s, partij_uitgelicht());
    let mut p = Proef::nieuw(Rol::Ether, &s, punt);
    let kb = s.ether_kaartbeeld.as_ref().unwrap();
    assert_eq!((kb.modus, kb.partij.as_deref()), (Kaartmodus::Partijsterkte, Some("glpvda")));
    let t = p.tekst();
    let (_, plek) = t.legenda.expect("legenda");
    // met de bron erbij is hij breder dan het halve beeld: rechts onderin, en vrij van de Provincie
    assert!(plek.y >= 700 && plek.x + plek.breedte as i32 > 1700, "de legenda rechts onderin: {plek:?}");
    let provincie = provincie_in_beeld(&punt.stand, Onderdeel::PV26).expect("in beeld");
    assert!(!provincie.raakt(&plek, 0), "de legenda {plek:?} raakt de Provincie {provincie:?}");
    // en hij wordt ook echt daar getekend
    let titel = t.streken.iter().find_map(|s| match s {
        Stroke::Write { at, .. } if at.y > plek.y as f32 => Some(at.x),
        _ => None,
    });
    assert!(titel.expect("titel van de legenda") >= plek.x as f32);
}

#[test]
fn een_label_blijft_leesbaar_op_een_lichte_provincie() {
    let stijl = Stijl::default();
    let mut s = utrecht_stand();
    s.ether_kaartbeeld = Some(Kaartbeeld { legenda: false, ..in_modus(Kaartmodus::Binnen, None) });
    s.videowand.kaartbeeld = s.ether_kaartbeeld.clone().unwrap();
    let mut p = Proef::nieuw(Rol::Videowand, &s, kaartpunt("kaart-PV26", 0));
    let t = p.tekst();
    assert_eq!(t.labels[0].waarde, "binnen");
    let Some(Stroke::Card { fill: Fill::Ink(plaatje), .. }) = t.streken.first() else { panic!("geen plaatje: {:?}", t.streken) };
    assert_eq!(*plaatje, inkt(stijl.kleuren.vlak, plaatje[3]));
    // het plaatje over Binnen, gemengd als licht: Accent staat er minstens 4,5:1 tegen
    let onder = lineair(stijl.kaart.binnen).lerp(lineair(stijl.kleuren.vlak), plaatje[3]);
    let onder = onder.dot(glam::Vec3::new(0.2126, 0.7152, 0.0722));
    let contrast = (luminantie(stijl.kleuren.accent) + 0.05) / (onder + 0.05);
    assert!(contrast >= 4.5, "Accent op het plaatje: {contrast:.1}:1");
}

/// De wand met een verzonnen Kabinet en een verzonnen Tweede Kamer. De proef voert tikken uit zoals de server.
struct Wand {
    stand: Stand,
    nr: u64,
    proef: Proef,
}

impl Wand {
    fn nieuw() -> Self {
        let (mut stand, mut nr) = (utrecht_stand(), 10);
        zet_kamers(&mut stand, &mut nr);
        let proef = Proef::nieuw(Rol::Videowand, &stand, kaartpunt(NEDERLAND, 0));
        Wand { stand, nr, proef }
    }

    fn doe(&mut self, o: Opdracht) {
        doe(&mut self.stand, &mut self.nr, o);
        self.proef.volg(&self.stand);
    }

    fn tik(&mut self, punt: [f32; 2]) -> Option<Opdracht> {
        let o = tik(&self.stand, Some(&self.proef.punt.stand), punt)?;
        self.doe(o.clone());
        // de server zet de camera op het nieuwe Standpunt
        self.proef.camera(kaartpunt(&self.stand.videowand.standpunt.clone(), 0));
        self.proef.stappen(100);
        Some(o)
    }

    /// Alle vlakken in de laag met knoppen of tegels.
    fn bediening(&mut self) -> Vec<Stroke> {
        let mut w = Videowand::default();
        w.volg(&self.stand, &standaard(), &self.proef.klok);
        w.bediening(&mut self.proef.letters, 1920)
    }
}

pub(super) fn zet_kamers(stand: &mut Stand, nr: &mut u64) {
    doe(stand, nr, Opdracht::ZetKabinet { partijen: vec!["vvd".into(), "d66".into(), "cda".into()] });
    let fracties = [("v", "VVD", 34), ("d", "D66", 24), ("c", "CDA", 20), ("g", "GL-PvdA", 25), ("b", "BBB", 7)]
        .into_iter()
        .map(|(id, naam, zetels)| gedeeld::kamer::Fractie { id: id.into(), naam: naam.into(), afkorting: naam.into(), zetels })
        .collect();
    let kamer = Opdracht::LeesKamer { opgehaald: "nu".into(), peildatum: "2027-03-17".into(), kamerleden: vec![], fracties };
    doe(stand, nr, kamer);
}

#[test]
fn een_tik_op_utrecht_zoomt_de_wand_in_met_de_zetelbalk_en_naast_de_kaart_weer_uit() {
    let mut w = Wand::nieuw();
    assert_eq!(w.proef.tekst().labels.len(), 12, "heel Nederland met 12 labels");
    let kader = land::indeling().provincies.iter().find(|p| p.code == Onderdeel::PV26).unwrap();
    let [x, z] = land::naar_kaart(kader.labelpunt);
    let [nx, ny] = w.proef.punt.stand.in_beeld([x, land::DIKTE, z]).unwrap();
    let utrecht = [(nx + 1.0) * 960.0, (1.0 - ny) * 540.0];
    assert_eq!(w.tik(utrecht), Some(Opdracht::TikVideowandProvincie { provincie: Some(Onderdeel::PV26) }));
    let t = w.proef.tekst();
    assert_eq!(t.labels.iter().map(|l| l.provincie).collect::<Vec<_>>(), [Onderdeel::PV26]);
    assert_eq!(t.legenda.unwrap().1.y, LEGENDA_BOVEN, "de legenda staat bovenin, niet over Utrecht");
    assert!(crate::videowand::zetelbalk(&w.stand).is_some());

    // hoekknop Sterkte: de grootste Partij van Utrecht per gemeente
    assert_eq!(w.tik(modusknop(1).midden()), Some(Opdracht::TikVideowandKaartmodus { modus: Kaartmodus::Partijsterkte }));
    assert_eq!(w.stand.videowand.kaartbeeld.partij.as_deref(), Some("glpvda"));

    assert_eq!(w.tik([300.0, 200.0]), Some(Opdracht::TikVideowandProvincie { provincie: None }));
    assert_eq!(w.proef.tekst().labels.len(), 12);
    w.doe(Opdracht::VergrendelVideowand { aan: true });
    assert_eq!(w.tik(utrecht), None, "vergrendeld stuurt een tik niets");
}

#[test]
fn een_gekozen_tegel_krijgt_een_accentrand_en_blijft_op_zijn_plek() {
    let mut w = Wand::nieuw();
    w.doe(Opdracht::ZetVideowandStand { stand: Wandstand::Meerderheid });
    w.proef.stappen(1);
    assert!(w.proef.tekst().labels.is_empty(), "een neutrale Kaart achter de tegels");
    let v = tegel(0);
    let rand = |w: &mut Wand| {
        w.bediening().into_iter().find_map(|s| match s {
            Stroke::Card { rect, border, .. } if rect.low.to_array() == [v.x, v.y] => Some(border),
            _ => None,
        })
    };
    assert_eq!(rand(&mut w), Some(None));
    assert_eq!(w.tik(v.midden()), Some(Opdracht::TikVideowandPartij { partij: "glpvda".into() }));
    let m = w.stand.videowand_meerderheid();
    assert!(m.tegels[0].gekozen && m.ek.zetels >= m.ek.drempel, "met GL-PvdA een meerderheid: {}", m.ek.zetels);
    let accent = inkt(w.stand.stijl.kleuren.accent, 1.0);
    assert_eq!(rand(&mut w).flatten().map(|b| b.ink), Some(accent));
    assert_eq!(w.tik(HERSTEL_KNOP.midden()), Some(Opdracht::TikVideowandHerstelKabinet));
    assert!(w.stand.videowand.partijen.is_none());
}

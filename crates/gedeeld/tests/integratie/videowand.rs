//! De Videowand (#74, ADR 0001): een eigen onderdeel in de Stand, los van Ether en Voorbeeld.
//! De Presentator tikt op de wand; de Videowand-Renderer stuurt elke tik als gewone Opdracht.
//! De Regie kan beeld sturen en aanraking vergrendelen. De server controleert de afzender met
//! `Stand::controleer_afzender` vóór `Stand::voer_uit`; deze proef doet hetzelfde. De cijfers
//! zijn voorbeeldgegevens.

use gedeeld::cijfers::{Invoer, Soort};
use gedeeld::kaart::NEDERLAND;
use gedeeld::kamer::Fractie;
use gedeeld::onderdeel::Onderdeel;
use gedeeld::videowand::{Videowand, Wandstand};
use gedeeld::{Afzender, Graphic, Herkomst, Kaartbeeld, Kaartmodus, Opdracht, Rol, Stand, Uitzendmodus, Weigering};

/// VOORBEELDGEGEVENS: verzonnen prognoses voor Utrecht en de Eerste Kamer en een verzonnen
/// Tweede Kamer.
const CIJFERS: &str = r##"{
  "partijen": [
    {"sleutel":"bbb","naam":"BBB","kort":"BBB","kleur":"#94c11f","doet_mee_in":["PV26","EersteKamer"]},
    {"sleutel":"glpvda","naam":"GroenLinks-PvdA","kort":"GL-PvdA","kleur":"#d0302b","doet_mee_in":["PV26","EersteKamer"]},
    {"sleutel":"vvd","naam":"VVD","kort":"VVD","kleur":"#1f4e9c","doet_mee_in":["PV26","EersteKamer","TweedeKamer"]},
    {"sleutel":"d66","naam":"D66","kort":"D66","kleur":"#2bb673","doet_mee_in":["PV26","EersteKamer","TweedeKamer"]},
    {"sleutel":"cda","naam":"CDA","kort":"CDA","kleur":"#2a8b3c","doet_mee_in":["PV26","EersteKamer","TweedeKamer"]}
  ],
  "sets": [
    {"id":"ps2027-PV26","onderdeel":"PV26","jaar":2027,"soort":"prognose","label":"Utrecht prognose","zetels":{"glpvda":14,"bbb":9,"vvd":12,"d66":8,"cda":6}},
    {"id":"ps2027-PV20","onderdeel":"PV20","jaar":2027,"soort":"prognose","label":"Groningen prognose","zetels":{"bbb":20,"vvd":13,"d66":10,"cda":6}},
    {"id":"ek2027","onderdeel":"EersteKamer","jaar":2027,"soort":"prognose","label":"Eerste Kamer prognose","zetels":{"glpvda":20,"bbb":16,"vvd":18,"d66":12,"cda":9}}
  ],
  "kabinet":["vvd","d66","cda"]
}"##;

struct Proef {
    stand: Stand,
    volgnummer: u64,
}

fn regie() -> Afzender {
    Afzender::Werkplek { naam: "Regie".into() }
}

fn wand() -> Afzender {
    Afzender::Renderer { rol: Rol::Videowand, versie: gedeeld::VERSIE.into(), machine: "wand-pc".into() }
}

fn tablet() -> Afzender {
    Afzender::Tablet { naam: "Tablet".into() }
}

impl Proef {
    fn nieuw() -> Proef {
        let mut p = Proef { stand: Stand::default(), volgnummer: 0 };
        p.doe(&regie(), Opdracht::ZetUitzendmodus { modus: Uitzendmodus::ProvincialeStaten }).unwrap();
        let invoer = Invoer::uit_json(CIJFERS);
        p.doe(&regie(), Opdracht::LeesInvoer { bestand: "proef.json".into(), ontvangen: "21.00".into(), invoer }).unwrap();
        let fracties = [("v", "VVD", 40), ("d", "D66", 30), ("c", "CDA", 10)]
            .into_iter()
            .map(|(id, naam, zetels)| Fractie { id: id.into(), naam: naam.into(), afkorting: naam.into(), zetels })
            .collect();
        p.doe(&regie(), Opdracht::LeesKamer { opgehaald: "nu".into(), peildatum: "2027-03-17".into(), kamerleden: vec![], fracties })
            .unwrap();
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

    /// Wat buiten de Videowand ligt: Ether, Voorbeeld, camera en de keuze van de Regie.
    fn buiten_de_wand(&self) -> serde_json::Value {
        let mut v = serde_json::to_value(&self.stand).unwrap();
        v.as_object_mut().unwrap().remove("videowand");
        // De wand registreert zijn eigen vrijgegeven standen, los van de Ether.
        v["avond"]["momenten"]
            .as_array_mut()
            .unwrap()
            .retain(|m| m["wand"] != true);
        v
    }
}

fn tik(provincie: Option<Onderdeel>) -> Opdracht {
    Opdracht::TikVideowandProvincie { provincie }
}

#[test]
fn de_stand_heeft_een_eigen_videowand_die_na_een_herstart_terugkomt() {
    let p = Proef::nieuw();
    let w = &p.stand.videowand;
    assert_eq!(w.stand, Wandstand::Kaart);
    assert_eq!(w.standpunt, NEDERLAND);
    assert_eq!(w.kaartbeeld.modus, Kaartmodus::GrootstePartij);
    assert!(w.zetelbalk.is_none() && w.partijen.is_none() && !w.aanraking_vergrendeld);

    // Een oude Stand zonder videowand krijgt de standaard.
    let mut oud = serde_json::to_value(&p.stand).unwrap();
    oud.as_object_mut().unwrap().remove("videowand");
    let s: Stand = serde_json::from_value(oud).unwrap();
    assert_eq!(s.videowand, Videowand::default());

    // De Stand op schijf houdt alles van de wand vast.
    let mut p = Proef::nieuw();
    p.doe(&wand(), tik(Some(Onderdeel::PV26))).unwrap();
    p.doe(&regie(), Opdracht::VergrendelVideowand { aan: true }).unwrap();
    let terug: Stand = serde_json::from_str(&serde_json::to_string(&p.stand).unwrap()).unwrap();
    assert_eq!(terug.videowand, p.stand.videowand);
}

#[test]
fn een_tik_op_een_provincie_zoomt_in_met_de_ps_zetelbalk_zonder_de_ether_te_raken() {
    let mut p = Proef::nieuw();
    let buiten = p.buiten_de_wand();
    p.doe(&wand(), tik(Some(Onderdeel::PV26))).unwrap();
    let w = &p.stand.videowand;
    assert_eq!(w.standpunt, "kaart-PV26");
    assert_eq!(w.sinds, p.volgnummer);
    match w.zetelbalk.as_ref().expect("PS-zetelbalk") {
        Graphic::Zetelbalk { set, cijfers, .. } => {
            assert_eq!(set, "ps2027-PV26");
            assert!(cijfers.is_some(), "de server vult de cijfers in, zoals bij klaarzetten");
        }
        g => panic!("geen Zetelbalk: {g:?}"),
    }
    // Ether, Voorbeeld, camera en Kaartbeeld van de Ether blijven gelijk (los volgnummer daargelaten).
    let mut na = p.buiten_de_wand();
    na["camera"] = buiten["camera"].clone();
    assert_eq!(na, buiten);
    assert_eq!(p.stand.camera.standpunt, buiten["camera"]["standpunt"].as_str().unwrap());

    // naast de Kaart of NL: terug naar heel Nederland zonder zetelbalk
    p.doe(&wand(), tik(None)).unwrap();
    assert_eq!(p.stand.videowand.standpunt, NEDERLAND);
    assert!(p.stand.videowand.zetelbalk.is_none());

    // een Provincie zonder cijfers: wel inzoomen, geen zetelbalk
    p.doe(&wand(), tik(Some(Onderdeel::PV31))).unwrap();
    assert_eq!(p.stand.videowand.standpunt, "kaart-PV31");
    assert!(p.stand.videowand.zetelbalk.is_none());
}

#[test]
fn de_hoekknoppen_wisselen_tussen_de_vier_kleurmodi() {
    let mut p = Proef::nieuw();
    p.doe(&wand(), Opdracht::TikVideowandKaartmodus { modus: Kaartmodus::Partijsterkte }).unwrap();
    // zonder eerdere Partij: de grootste Partij over de Provincies (BBB 9 + 20)
    assert_eq!(p.stand.videowand.kaartbeeld.partij.as_deref(), Some("bbb"));
    // ingezoomd blijft de gekozen Partij staan
    p.doe(&wand(), tik(Some(Onderdeel::PV26))).unwrap();
    p.doe(&wand(), Opdracht::TikVideowandKaartmodus { modus: Kaartmodus::WinstEnVerlies }).unwrap();
    assert_eq!(p.stand.videowand.kaartbeeld.modus, Kaartmodus::WinstEnVerlies);
    assert_eq!(p.stand.videowand.kaartbeeld.partij.as_deref(), Some("bbb"));
    for modus in [Kaartmodus::Binnen, Kaartmodus::GrootstePartij] {
        p.doe(&wand(), Opdracht::TikVideowandKaartmodus { modus }).unwrap();
        assert_eq!(p.stand.videowand.kaartbeeld.modus, modus);
    }
    assert!(p.stand.ether_kaartbeeld.is_none() && p.stand.klaar_kaartbeeld.is_none());
}

#[test]
fn ingezoomd_zonder_partij_kiest_sterkte_de_grootste_partij_van_die_provincie() {
    let mut p = Proef::nieuw();
    p.doe(&wand(), tik(Some(Onderdeel::PV26))).unwrap();
    p.doe(&wand(), Opdracht::TikVideowandKaartmodus { modus: Kaartmodus::Partijsterkte }).unwrap();
    assert_eq!(p.stand.videowand.kaartbeeld.partij.as_deref(), Some("glpvda"));
}

#[test]
fn een_lege_ek_uitslag_verdringt_de_prognose_pas_bij_de_eerste_zetels() {
    let mut p = Proef::nieuw();
    p.doe(&regie(), Opdracht::MaakSet {
        setsoort: Soort::Uitslag,
        label: "Uitslag".into(),
        onderdeel: Some(Onderdeel::EersteKamer),
    }).unwrap();
    let m = p.stand.videowand_meerderheid();
    assert_eq!((m.set.as_deref(), m.ek.zetels), (Some("ek2027"), 39));

    p.doe(&regie(), Opdracht::ZetZetels { set: "uitslag".into(), partij: "vvd".into(), zetels: 22 }).unwrap();
    let m = p.stand.videowand_meerderheid();
    assert_eq!((m.set.as_deref(), m.ek.zetels), (Some("uitslag"), 22));
}

#[test]
fn zonder_actuele_ek_cijfers_telt_de_wand_geen_historische_zetels() {
    let mut p = Proef::nieuw();
    for set in &mut p.stand.cijfers.sets {
        set.historisch = true;
    }
    let m = p.stand.videowand_meerderheid();
    assert_eq!((m.set, m.ek.zetels, m.tk.map(|t| t.zetels)), (None, 0, Some(80)));
}

#[test]
fn een_kleine_lokale_zaal_verandert_de_zittende_tweede_kamer_niet() {
    let mut p = Proef::nieuw();
    p.doe(&regie(), Opdracht::ZetUitzendmodus { modus: Uitzendmodus::TweedeKamer }).unwrap();
    p.stand.gebruik_zaalprofiel(gedeeld::zaalprofiel::eerste_kamer_proef());
    assert_eq!(p.stand.cijfers.zaalzetels_tk, Some(75));
    p.doe(&regie(), Opdracht::ZetUitzendmodus { modus: Uitzendmodus::ProvincialeStaten }).unwrap();
    p.doe(&wand(), Opdracht::TikVideowandPartij { partij: "cda".into() }).unwrap();
    let m = p.stand.videowand_meerderheid();
    let tk = m.tk.unwrap();
    assert_eq!((tk.zetels, tk.drempel, tk.totaal), (70, 76, 150));
}

#[test]
fn meerderheid_heeft_een_eigen_selectie_met_ek_en_tk_tellers() {
    let mut p = Proef::nieuw();
    p.doe(&regie(), Opdracht::ZetVideowandStand { stand: Wandstand::Meerderheid }).unwrap();
    let m = p.stand.videowand_meerderheid();
    assert_eq!(m.set.as_deref(), Some("ek2027"));
    let tegels: Vec<_> = m.tegels.iter().map(|t| (t.sleutel.as_str(), t.ek, t.tk, t.gekozen)).collect();
    assert_eq!(
        tegels,
        [("glpvda", 20, 0, false), ("vvd", 18, 40, true), ("bbb", 16, 0, false), ("d66", 12, 30, true), ("cda", 9, 10, true)]
    );
    assert_eq!((m.ek.zetels, m.ek.drempel), (39, 38));
    let tk = m.tk.unwrap();
    assert_eq!((tk.zetels, tk.drempel), (80, 76));

    let buiten = p.buiten_de_wand();
    p.doe(&wand(), Opdracht::TikVideowandPartij { partij: "cda".into() }).unwrap();
    p.doe(&wand(), Opdracht::TikVideowandPartij { partij: "glpvda".into() }).unwrap();
    assert_eq!(p.stand.videowand.partijen.as_deref(), Some(&["vvd".to_string(), "d66".into(), "glpvda".into()][..]));
    let m = p.stand.videowand_meerderheid();
    assert_eq!((m.ek.zetels, m.tk.map(|t| t.zetels)), (50, Some(70)));
    assert_eq!(p.buiten_de_wand(), buiten, "de selectie van de wand raakt Preview en Live niet");

    p.doe(&wand(), Opdracht::TikVideowandHerstelKabinet).unwrap();
    assert!(p.stand.videowand.partijen.is_none());
    assert_eq!(p.stand.videowand_meerderheid().ek.zetels, 39);
    assert_eq!(
        p.doe(&wand(), Opdracht::TikVideowandPartij { partij: "onbekend".into() }),
        Err(Weigering::Cijfers(gedeeld::cijfers::CijferWeigering::OnbekendePartij("onbekend".into())))
    );
}

#[test]
fn vergrendeld_weigert_de_server_aanraking_maar_de_regie_gaat_door() {
    let mut p = Proef::nieuw();
    p.doe(&regie(), Opdracht::VergrendelVideowand { aan: true }).unwrap();
    assert!(p.stand.videowand.aanraking_vergrendeld);
    let voor = p.stand.videowand.clone();
    for o in [
        tik(Some(Onderdeel::PV26)),
        Opdracht::TikVideowandKaartmodus { modus: Kaartmodus::Binnen },
        Opdracht::TikVideowandPartij { partij: "vvd".into() },
        Opdracht::TikVideowandHerstelKabinet,
    ] {
        assert_eq!(p.doe(&wand(), o.clone()), Err(Weigering::VideowandVergrendeld), "{o:?}");
    }
    assert_eq!(p.stand.videowand, voor);

    // De Regie stuurt gewoon beeld naar de wand.
    p.doe(&regie(), tik(Some(Onderdeel::PV20))).unwrap();
    p.doe(&regie(), Opdracht::ZetVideowandStand { stand: Wandstand::Meerderheid }).unwrap();
    assert_eq!(p.stand.videowand.standpunt, "kaart-PV20");
    assert_eq!(p.stand.videowand.stand, Wandstand::Meerderheid);

    p.doe(&regie(), Opdracht::VergrendelVideowand { aan: false }).unwrap();
    p.doe(&wand(), Opdracht::TikVideowandPartij { partij: "bbb".into() }).unwrap();
}

#[test]
fn de_wand_stuurt_alleen_aanraking_en_de_tablet_niets_voor_de_wand() {
    let mut p = Proef::nieuw();
    for o in [
        Opdracht::VergrendelVideowand { aan: false },
        Opdracht::ZetVideowandStand { stand: Wandstand::Meerderheid },
        Opdracht::StuurPreviewNaarVideowand,
        Opdracht::Toon { versie: None },
        Opdracht::ZetKaartKlaar { standpunt: NEDERLAND.into(), kaartbeeld: Kaartbeeld::default() },
        Opdracht::HerstelKabinet,
    ] {
        assert_eq!(p.doe(&wand(), o.clone()), Err(Weigering::NietVanafVideowand), "{o:?}");
    }
    for o in [tik(None), Opdracht::VergrendelVideowand { aan: true }, Opdracht::StuurPreviewNaarVideowand] {
        assert_eq!(p.doe(&tablet(), o.clone()), Err(Weigering::NietVanafTablet), "{o:?}");
    }
    // Een andere Renderer doet niets voor de wand.
    let ether = Afzender::Renderer { rol: Rol::Ether, versie: gedeeld::VERSIE.into(), machine: "ether-pc".into() };
    assert_eq!(p.doe(&ether, tik(None)), Err(Weigering::NietVanafVideowand));
}

#[test]
fn stuur_preview_naar_videowand_neemt_kaart_of_meerderheid_uit_het_voorbeeld() {
    let mut p = Proef::nieuw();
    assert_eq!(p.doe(&regie(), Opdracht::StuurPreviewNaarVideowand), Err(Weigering::NietsKlaar));

    let kaartbeeld = Kaartbeeld { modus: Kaartmodus::Partijsterkte, partij: Some("glpvda".into()), ..Default::default() };
    p.doe(&regie(), Opdracht::ZetKaartKlaar { standpunt: "kaart-PV26".into(), kaartbeeld: kaartbeeld.clone() }).unwrap();
    p.doe(&regie(), Opdracht::ZetVideowandStand { stand: Wandstand::Meerderheid }).unwrap();
    let buiten = p.buiten_de_wand();
    p.doe(&regie(), Opdracht::StuurPreviewNaarVideowand).unwrap();
    let w = &p.stand.videowand;
    assert_eq!((w.stand, w.standpunt.as_str()), (Wandstand::Kaart, "kaart-PV26"));
    assert_eq!(w.kaartbeeld, kaartbeeld);
    assert!(matches!(&w.zetelbalk, Some(Graphic::Zetelbalk { set, .. }) if set == "ps2027-PV26"));
    assert_eq!(p.buiten_de_wand(), buiten, "Preview blijft staan");

    // Een Zetelbalk van een Provincie in Preview: die Provincie, met die set.
    p.doe(&regie(), Opdracht::WisKlaar).unwrap();
    let graphic: Graphic = serde_json::from_str(r#"{"sjabloon":"Zetelbalk","set":"ps2027-PV20"}"#).unwrap();
    p.doe(&regie(), Opdracht::ZetKlaar { graphic, standpunt: None }).unwrap();
    p.doe(&regie(), Opdracht::StuurPreviewNaarVideowand).unwrap();
    assert_eq!(p.stand.videowand.standpunt, "kaart-PV20");
    assert!(matches!(&p.stand.videowand.zetelbalk, Some(Graphic::Zetelbalk { set, .. }) if set == "ps2027-PV20"));

    // Een Meerderheidsgraphic in Preview: stand Meerderheid met haar Partijen.
    let graphic: Graphic =
        serde_json::from_str(r#"{"sjabloon":"Coalitiebalk","set":"ek2027","partijen":["glpvda","d66"]}"#).unwrap();
    p.doe(&regie(), Opdracht::ZetKlaar { graphic, standpunt: None }).unwrap();
    p.doe(&regie(), Opdracht::StuurPreviewNaarVideowand).unwrap();
    assert_eq!(p.stand.videowand.stand, Wandstand::Meerderheid);
    assert_eq!(p.stand.videowand.partijen.as_deref(), Some(&["glpvda".to_string(), "d66".into()][..]));
}

#[test]
fn in_de_tweede_kamer_doet_de_wand_niets() {
    let mut p = Proef { stand: Stand::default(), volgnummer: 0 };
    assert_eq!(p.doe(&wand(), tik(Some(Onderdeel::PV26))), Err(Weigering::AlleenProvincialeStaten));
    assert_eq!(p.doe(&regie(), Opdracht::ZetVideowandStand { stand: Wandstand::Meerderheid }), Err(Weigering::AlleenProvincialeStaten));
    // vergrendelen mag altijd
    p.doe(&regie(), Opdracht::VergrendelVideowand { aan: true }).unwrap();
}

// ======================= RD punt-in-veelhoek =======================

#[test]
fn een_rd_punt_valt_in_de_juiste_provincie_of_in_zee() {
    use gedeeld::kaart::provincie_op;
    let punten = [
        ([136_000.0, 455_900.0], Some(Onderdeel::PV26)), // Utrecht, Domtoren
        ([121_400.0, 487_400.0], Some(Onderdeel::PV27)), // Amsterdam, Dam
        ([233_800.0, 582_000.0], Some(Onderdeel::PV20)), // Groningen
        ([92_400.0, 437_400.0], Some(Onderdeel::PV28)),  // Rotterdam
        ([176_000.0, 317_800.0], Some(Onderdeel::PV31)), // Maastricht
        ([50_000.0, 500_000.0], None),                   // Noordzee
        ([150_000.0, 520_000.0], None),                  // IJsselmeer: open water is weggelaten
    ];
    for (rd, verwacht) in punten {
        assert_eq!(provincie_op(rd), verwacht, "{rd:?}");
    }
}

#[test]
fn de_gaten_van_baarle_nassau_horen_niet_bij_nederland() {
    use gedeeld::kaart::{KAARTBESTAND, binnen_ringen, provincie_op};
    let v: serde_json::Value = serde_json::from_str(KAARTBESTAND).unwrap();
    let baarle = v["gemeenten"].as_array().unwrap().iter().find(|g| g["code"] == "GM0744").unwrap();
    let ring = |r: &serde_json::Value| -> Vec<[f64; 2]> {
        r.as_array().unwrap().iter().map(|p| [p[0].as_f64().unwrap(), p[1].as_f64().unwrap()]).collect()
    };
    let hoofdvlak: Vec<Vec<[f64; 2]>> = baarle["polygonen"][0]["ringen"].as_array().unwrap().iter().map(ring).collect();
    let buiten = &hoofdvlak[0];
    let mut in_een_gat = 0;
    for gat in &hoofdvlak[1..] {
        // een punt net binnen het gat: het midden tussen het eerste punt en het zwaartepunt
        let n = gat.len() as f64;
        let z = [gat.iter().map(|p| p[0]).sum::<f64>() / n, gat.iter().map(|p| p[1]).sum::<f64>() / n];
        let p = [(gat[0][0] + z[0]) / 2.0, (gat[0][1] + z[1]) / 2.0];
        if binnen_ringen(p, std::slice::from_ref(gat)) && binnen_ringen(p, std::slice::from_ref(buiten)) && provincie_op(p).is_none() {
            in_een_gat += 1;
        }
    }
    assert!(in_een_gat >= 10, "maar {in_een_gat} van de {} gaten", hoofdvlak.len() - 1);
}

#[test]
fn een_provincieklik_vervangt_zoom_en_balk_samen_ook_zonder_cijfers() {
    let mut p = Proef::nieuw();
    let klik = |provincie| Opdracht::ZetProvincieKlaar { provincie };
    p.doe(&regie(), klik(Some(Onderdeel::PV26))).unwrap();
    let klaar = p.stand.klaar.as_ref().unwrap();
    assert_eq!(klaar.standpunt(), "kaart-PV26");
    assert_eq!(klaar.graphic.provincie(), Some(Onderdeel::PV26));
    let gezien = p.stand.voorbeeldversie;

    p.doe(&regie(), klik(Some(Onderdeel::PV31))).unwrap();
    assert!(p.stand.klaar.is_none());
    assert_eq!(p.stand.camera.klaar_standpunt.as_deref(), Some("kaart-PV31"));
    assert_eq!(p.doe(&regie(), Opdracht::Toon { versie: Some(gezien) }), Err(Weigering::GewijzigdDoor("Regie".into())));
    assert!(p.stand.ether.is_none());

    p.doe(&regie(), klik(Some(Onderdeel::PV20))).unwrap();
    let voor = p.stand.clone();
    assert!(p.doe(&regie(), klik(Some(Onderdeel::EersteKamer))).is_err());
    assert_eq!(p.stand, voor);
    p.doe(&regie(), Opdracht::Toon { versie: Some(voor.voorbeeldversie) }).unwrap();
    assert_eq!(p.stand.camera.standpunt, "kaart-PV20");
    assert_eq!(p.stand.ether.unwrap().graphic.provincie(), Some(Onderdeel::PV20));
}

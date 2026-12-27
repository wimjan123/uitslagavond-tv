//! Het Sjabloon Zetelverdeling in de Zaal: de Graphic houdt haar cijfers vast, Toon en Bijwerken
//! kleuren de Stoelen in de Uitslagindeling.

use gedeeld::cijfers::Invoer;
use gedeeld::uitslagindeling::{Uitslagvolgorde, Zetelstand};
use gedeeld::{Graphic, Herkomst, Indeling, Opdracht, Stand, Weigering};

struct Proef {
    stand: Stand,
    volgnummer: u64,
}

impl Proef {
    /// VOORBEELDGEGEVENS: twee verzonnen Partijen en twee sets.
    fn new() -> Self {
        let mut p = Proef { stand: Stand::default(), volgnummer: 0 };
        let invoer = Invoer::uit_json(
            r##"{
            "partijen": [
                { "sleutel": "rood", "naam": "Rode Partij", "kort": "ROOD", "kleur": "#d4202c" },
                { "sleutel": "blauw", "naam": "Blauwe Partij", "kort": "BLAUW", "kleur": "#12357a" }
            ],
            "sets": [
                { "id": "prognose", "soort": "prognose", "label": "Prognose 21.00",
                  "zetels": { "rood": 80, "blauw": 60 } },
                { "id": "uitslag", "soort": "uitslag", "label": "Uitslag",
                  "zetels": { "rood": 70, "blauw": 80 } }
            ]
        }"##,
        );
        p.doe(Opdracht::LeesInvoer { bestand: "proef.json".into(), ontvangen: "nu".into(), invoer })
            .unwrap();
        p.doe(Opdracht::ZetUitslagvolgorde {
            volgorde: Uitslagvolgorde { lijst: vec!["blauw".into(), "rood".into()], ..Default::default() },
        })
        .unwrap();
        p
    }

    fn doe(&mut self, opdracht: Opdracht) -> Result<(), Weigering> {
        let mut nieuw = self.stand.clone();
        let h = Herkomst { door: "Regie 1", volgnummer: self.volgnummer + 1, tijd_ms: 1_000 };
        nieuw.voer_uit(&opdracht, &h)?;
        self.stand = nieuw;
        self.volgnummer += 1;
        Ok(())
    }

    /// De Stoelen van een Zetelverdeling: de Partijen van groot naar klein, van links naar rechts.
    fn zaal(&self, set: &str) -> Vec<gedeeld::Kleur> {
        Zetelstand::van(&self.stand.uitslagindeling, &self.stand.cijfers, set).unwrap().op_grootte().stoelkleuren_in(&self.stand.zaalprofiel)
    }

    /// De Stoelen in de vaste volgorde van de Uitslagindeling.
    fn vaste_zaal(&self, set: &str) -> Vec<gedeeld::Kleur> {
        Zetelstand::van(&self.stand.uitslagindeling, &self.stand.cijfers, set).unwrap().stoelkleuren_in(&self.stand.zaalprofiel)
    }
}

fn zetelverdeling(set: &str) -> Graphic {
    Graphic::Zetelverdeling { set: set.into(), namen: true, zetels: true, indeling: Indeling::Uitslagindeling, restzetel_voetnoot: false, kabinetsteller: false, cijfers: None }
}

#[test]
fn toon_kleurt_de_stoelen_in_de_uitslagindeling() {
    let mut p = Proef::new();
    assert_eq!(p.stand.uitslagindeling.partijen, ["blauw", "rood"]);
    p.doe(Opdracht::ZetKlaar { graphic: zetelverdeling("prognose"), standpunt: None }).unwrap();
    assert!(p.stand.stoelkleuren.is_empty(), "klaarzetten kleurt de Ether nog niet");
    p.doe(Opdracht::Toon { versie: None }).unwrap();
    assert_eq!(p.stand.stoelkleuren, p.zaal("prognose"));
    // ROOD heeft in de prognose meer Zetels, dus staat links, ook al komt BLAUW eerst in de vaste volgorde
    assert_ne!(p.stand.stoelkleuren, p.vaste_zaal("prognose"));
    assert_eq!(p.stand.stoelkleuren[gedeeld::uitslagindeling::stoelen_van_links_naar_rechts()[0]], "#d4202c".parse().unwrap());
    assert_eq!(p.stand.camera.standpunt, gedeeld::camera::ZAAL_OPBOUW, "standaard de push-in met de Opbouw");

    // een Titelkaart erna laat de kleuren staan
    let kaart = Graphic::Titelkaart { kop: "Even pauze".into(), regel: String::new() };
    p.doe(Opdracht::ZetKlaar { graphic: kaart, standpunt: None }).unwrap();
    p.doe(Opdracht::Toon { versie: None }).unwrap();
    assert_eq!(p.stand.stoelkleuren, p.zaal("prognose"));
}

#[test]
fn de_graphic_in_de_ether_houdt_haar_cijfers_tot_bijwerken() {
    let mut p = Proef::new();
    p.doe(Opdracht::ZetKlaar { graphic: zetelverdeling("prognose"), standpunt: None }).unwrap();
    p.doe(Opdracht::Toon { versie: None }).unwrap();
    let ether = p.stand.ether.clone().unwrap();
    let voor = p.stand.stoelkleuren.clone();
    assert_eq!(ether.graphic.cijferset(), Some(("prognose", 1)));
    assert!(!p.stand.nieuwere_cijfers(&ether.graphic));

    // de set verandert, en de server start opnieuw: de Ether blijft gelijk
    p.doe(Opdracht::ZetZetels { set: "prognose".into(), partij: "rood".into(), zetels: 75 }).unwrap();
    p.stand = serde_json::from_str(&serde_json::to_string(&p.stand).unwrap()).unwrap();
    assert_eq!(p.stand.ether.as_ref(), Some(&ether));
    assert_eq!(p.stand.stoelkleuren, voor);
    assert!(p.stand.nieuwere_cijfers(&ether.graphic), "het dashboard toont: nieuwere cijfers");

    // Bijwerken neemt de nieuwe cijfers over
    assert!(p.stand.kan_bijwerken());
    p.doe(Opdracht::Bijwerken).unwrap();
    let ether = p.stand.ether.clone().unwrap();
    assert_eq!(ether.graphic.cijferset(), Some(("prognose", 2)));
    assert!(!p.stand.nieuwere_cijfers(&ether.graphic));
    assert_eq!(p.stand.stoelkleuren, p.zaal("prognose"));
    assert_ne!(p.stand.stoelkleuren, voor);
    assert_eq!(p.stand.klaar.as_ref().unwrap().graphic, ether.graphic, "het Voorbeeld ook");
    assert_eq!(p.doe(Opdracht::Bijwerken), Err(Weigering::NietsBijTeWerken));
}

#[test]
fn een_andere_set_klaarzetten_en_tonen_is_een_wissel() {
    let mut p = Proef::new();
    p.doe(Opdracht::ZetKlaar { graphic: zetelverdeling("prognose"), standpunt: None }).unwrap();
    p.doe(Opdracht::Toon { versie: None }).unwrap();
    p.doe(Opdracht::ZetKlaar { graphic: zetelverdeling("uitslag"), standpunt: None }).unwrap();
    p.doe(Opdracht::Toon { versie: None }).unwrap();
    assert_eq!(p.stand.stoelkleuren, p.zaal("uitslag"));
}

#[test]
fn een_zetelverdeling_van_een_onbekende_set_wordt_geweigerd() {
    let mut p = Proef::new();
    assert!(matches!(
        p.doe(Opdracht::ZetKlaar { graphic: zetelverdeling("bestaat-niet"), standpunt: None }),
        Err(Weigering::Cijfers(_))
    ));
}

#[test]
fn een_preset_houdt_de_cijfers_van_het_bewaren() {
    let mut p = Proef::new();
    p.doe(Opdracht::BewaarPreset { graphic: zetelverdeling("prognose"), standpunt: None }).unwrap();
    p.doe(Opdracht::ZetZetels { set: "prognose".into(), partij: "rood".into(), zetels: 75 }).unwrap();
    p.doe(Opdracht::ZetPresetKlaar { nummer: 1 }).unwrap();
    let klaar = p.stand.klaar.clone().unwrap();
    assert_eq!(klaar.graphic.cijferset(), Some(("prognose", 1)));
    assert!(p.stand.nieuwere_cijfers(&klaar.graphic));
}

#[test]
fn een_nieuwe_partij_in_de_partijlijst_komt_rechts_achteraan() {
    let mut p = Proef::new();
    let invoer = Invoer::uit_json(
        r#"{ "partijen": [ { "sleutel": "paars", "naam": "Paarse Partij" } ],
             "sets": [ { "id": "uitslag", "soort": "uitslag", "label": "Uitslag",
                         "zetels": { "rood": 70, "blauw": 75, "paars": 5 } } ] }"#,
    );
    p.doe(Opdracht::LeesInvoer { bestand: "proef.json".into(), ontvangen: "nu".into(), invoer })
        .unwrap();
    assert_eq!(p.stand.uitslagindeling.partijen, ["blauw", "rood", "paars"]);
    assert_eq!(p.stand.uitslagindeling.niet_op_lijst, ["paars"]);
}

/// De labels die de Zetelverdeling toont, zoals de Renderer ze invult: met de cijfers van de
/// Graphic zelf.
fn labels(graphic: &Graphic, stand: &Stand) -> Vec<(Option<String>, Option<u16>)> {
    use gedeeld::sjabloon::{Inhoud, vast_sjabloon};
    let invulling = graphic.invulling();
    let sjabloon = vast_sjabloon(&invulling.sjabloon).expect("vast Sjabloon");
    let cijfers = graphic.cijfers().expect("de Graphic houdt haar cijfers vast");
    sjabloon
        .vul_in_voor(&invulling, &cijfers, &stand.stijl, &stand.zaalprofiel)
        .into_iter()
        .find_map(|b| match b.inhoud {
            Inhoud::Zetelstrook { labels, .. } => {
                Some(labels.into_iter().map(|l| (l.kort, l.zetels)).collect())
            }
            _ => None,
        })
        .expect("de Zetelverdeling heeft een Zetelstrook")
}

#[test]
fn de_labels_voor_naam_en_zetels_staan_aan_of_uit_van_groot_naar_klein() {
    let mut p = Proef::new();
    let met = |namen, zetels| Graphic::Zetelverdeling { set: "prognose".into(), namen, zetels, indeling: Indeling::Uitslagindeling, restzetel_voetnoot: false, kabinetsteller: false, cijfers: None };
    p.doe(Opdracht::ZetKlaar { graphic: met(true, true), standpunt: None }).unwrap();
    let g = p.stand.klaar.clone().unwrap().graphic;
    assert_eq!(
        labels(&g, &p.stand),
        [(Some("ROOD".into()), Some(80)), (Some("BLAUW".into()), Some(60))]
    );

    p.doe(Opdracht::ZetKlaar { graphic: met(true, false), standpunt: None }).unwrap();
    let g = p.stand.klaar.clone().unwrap().graphic;
    assert_eq!(labels(&g, &p.stand), [(Some("ROOD".into()), None), (Some("BLAUW".into()), None)]);

    p.doe(Opdracht::ZetKlaar { graphic: met(false, false), standpunt: None }).unwrap();
    let g = p.stand.klaar.clone().unwrap().graphic;
    assert!(labels(&g, &p.stand).is_empty(), "beide uit: geen labels");
}

// --- de Opbouw ---

use gedeeld::sjabloon::{Kleurovergang, Overgangsvorm};

#[test]
fn toon_bouwt_de_zetelverdeling_op_en_bijwerken_gaat_als_golf() {
    let mut p = Proef::new();
    p.doe(Opdracht::ZetKlaar { graphic: zetelverdeling("prognose"), standpunt: None }).unwrap();
    p.doe(Opdracht::Toon { versie: None }).unwrap();
    assert_eq!(p.stand.kleurovergang, Kleurovergang::standaard(Overgangsvorm::Opbouw));

    // nieuwe cijfers: alleen de Stoelen die veranderen, als Golf
    p.doe(Opdracht::ZetZetels { set: "prognose".into(), partij: "rood".into(), zetels: 75 }).unwrap();
    p.doe(Opdracht::Bijwerken).unwrap();
    assert_eq!(p.stand.kleurovergang, Kleurovergang::default());
}

#[test]
fn de_opbouw_overslaan_kleurt_de_rest_kort_en_kan_maar_een_keer() {
    let mut p = Proef::new();
    assert_eq!(p.doe(Opdracht::SlaOpbouwOver), Err(Weigering::GeenOpbouw), "er staat nog niets");
    p.doe(Opdracht::ZetKlaar { graphic: zetelverdeling("prognose"), standpunt: None }).unwrap();
    p.doe(Opdracht::Toon { versie: None }).unwrap();
    let kleuren = p.stand.stoelkleuren.clone();

    p.doe(Opdracht::SlaOpbouwOver).unwrap();
    assert_eq!(p.stand.kleurovergang.vorm, Overgangsvorm::Vervagen);
    assert_eq!(p.stand.kleurovergang.duur_ms, gedeeld::OPBOUW_OVERSLAAN_MS);
    assert_eq!(p.stand.stoelkleuren, kleuren, "de kleuren blijven gelijk");
    assert_eq!(p.doe(Opdracht::SlaOpbouwOver), Err(Weigering::GeenOpbouw));
}

#[test]
fn de_opbouw_kan_niet_in_de_stijl() {
    let mut p = Proef::new();
    let mut stijl = p.stand.stijl.clone();
    stijl.kleurovergang = Kleurovergang::standaard(Overgangsvorm::Opbouw);
    assert!(p.doe(Opdracht::ZetStijl { stijl }).is_err());
}

/// De Zetelstrook zoekt zijn Partij op kleur: elke kleur die in de Zaal oplicht, hoort bij
/// precies één label en één deel van de strook, met evenveel Zetels als Stoelen, zodat de
/// vakjes gelijk met de Stoelen vullen.
#[test]
fn elk_label_van_de_opbouw_hoort_bij_een_kleur_in_de_zaal() {
    use gedeeld::sjabloon::{Inhoud, vast_sjabloon};
    let mut p = Proef::new();
    p.doe(Opdracht::ZetKlaar { graphic: zetelverdeling("prognose"), standpunt: None }).unwrap();
    p.doe(Opdracht::Toon { versie: None }).unwrap();
    let g = p.stand.ether.clone().unwrap().graphic;
    let invulling = g.invulling();
    let blokken = vast_sjabloon(&invulling.sjabloon).unwrap().vul_in_voor(&invulling, &g.cijfers().unwrap(), &p.stand.stijl, &p.stand.zaalprofiel);
    let (labels, delen) = blokken
        .into_iter()
        .find_map(|b| match b.inhoud {
            Inhoud::Zetelstrook { labels, delen, .. } => Some((labels, delen)),
            _ => None,
        })
        .expect("de Zetelverdeling heeft een Zetelstrook");
    assert_eq!(labels.len(), 2);
    for l in labels {
        let stoelen = p.stand.stoelkleuren.iter().filter(|k| **k == l.kleur).count();
        assert_eq!(Some(stoelen as u16), l.zetels, "{:?}", l.kort);
        let deel = delen.iter().find(|d| d.kleur == l.kleur).expect("een deel van de strook");
        assert_eq!(deel.zetels as usize, stoelen, "{:?}", l.kort);
    }
    assert_eq!(delen.iter().map(|d| u32::from(d.zetels)).sum::<u32>(), 150, "150 vakjes");
}

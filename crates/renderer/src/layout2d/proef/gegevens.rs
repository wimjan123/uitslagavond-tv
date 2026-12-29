//! Standen met cijfers voor de proeven, via dezelfde Opdrachten als de server. De Tweede Kamer heeft de uitslag van 2025
//! en een verzonnen vorige; Provinciale Staten heeft de repetitiecijfers.

use std::time::Duration;

use gedeeld::cijfers::Invoer;
use gedeeld::duiding::Duidingsoort;
use gedeeld::kamer::{Foto, Fractie, Kamerlid};
use gedeeld::persoonskaart::{EigenPersoon, Extra, Wie};
use gedeeld::sjabloon::{IngevuldBlok, Stijl};
use gedeeld::stemmingen::{AfwijkendeStem, GetikteFractie, Lijstpunt, Stem, Stemgedrag};
use gedeeld::{Graphic, Herkomst, Indeling, Opdracht, Stand};
use glam::vec2;
use heaven_asset::{ImageId, PassId};

use super::super::{Beeld, Beelden, Graphicbeeld, Laag, Letterkast, Moment, Zaalopbouw, teken};
use crate::klok::Beeldklok;

/// Een uitzendtijd ver van nul, om afronding te zien.
pub const UITZENDTIJD: f64 = 1_800_000_000.0;

/// Een klok die `t` seconden gelopen heeft. Een proef mag zo elk moment bekijken; een uitgang heeft er maar één.
pub fn klok_op(t: f64) -> Beeldklok {
    let mut klok = Beeldklok::default();
    klok.stap(Duration::from_secs_f64(t));
    klok
}

pub struct Proefstand {
    pub stand: Stand,
    volgnummer: u64,
}

impl Proefstand {
    fn nieuw() -> Self {
        Self { stand: Stand::default(), volgnummer: 0 }
    }

    pub fn doe(&mut self, o: Opdracht) {
        self.volgnummer += 1;
        let h = Herkomst { door: "Proef", volgnummer: self.volgnummer, tijd_ms: 1_795_348_800_000 };
        self.stand.voer_uit(&o, &h).unwrap_or_else(|e| panic!("{o:?}: {e}"));
    }

    fn lees(&mut self, json: &str) {
        self.doe(Opdracht::LeesInvoer { bestand: "proef.json".into(), ontvangen: "nu".into(), invoer: Invoer::uit_json(json) });
    }

    /// De Tweede Kamer met de uitslag van 2025, en 150 Zetels in de Kamer in dezelfde verdeling.
    pub fn tweede_kamer() -> Self {
        let mut p = Self::nieuw();
        let mut json: serde_json::Value =
            serde_json::from_str(include_str!("../../../../../cijfers/uitslag-tk2025.json")).unwrap();
        // VOORBEELDGEGEVENS: een verzonnen vorige uitslag, waarin de volgorde anders is
        let mut vorige = json["sets"][0].clone();
        vorige["id"] = "vorige".into();
        vorige["info"] = serde_json::Value::Null;
        vorige["bron"] = "Voorbeeldgegevens".into();
        vorige["label"] = "Vorige uitslag (voorbeeldgegevens)".into();
        let nu = json["sets"][0]["zetels"].as_object().unwrap().clone();
        let mut gedraaid: Vec<_> = nu.values().cloned().collect();
        gedraaid.rotate_right(1);
        vorige["zetels"] = nu.keys().cloned().zip(gedraaid).collect::<serde_json::Map<_, _>>().into();
        json["sets"].as_array_mut().unwrap().insert(0, vorige);
        json["vergelijk_met"] = "vorige".into();
        p.lees(&json.to_string());
        let kort = |sleutel: &str| p.stand.cijfers.partijen.iter().find(|p| p.sleutel == sleutel).unwrap().kort.clone();
        let fracties: Vec<Fractie> = nu
            .iter()
            .map(|(sleutel, zetels)| Fractie {
                id: format!("f-{sleutel}"),
                afkorting: kort(sleutel),
                naam: kort(sleutel),
                zetels: zetels.as_u64().unwrap() as u16,
            })
            .collect();
        let lid = |id: &str, achternaam: &str, fractie: &str| Kamerlid {
            id: id.into(),
            roepnaam: "Noëlle".into(),
            initialen: "N.".into(),
            tussenvoegsel: None,
            achternaam: achternaam.into(),
            fractie: fractie.into(),
            zetel: format!("zetel-{id}"),
            fractievoorzitter: true,
            van: "2025-11-12".into(),
            geboortedatum: Some("1984-11-23".into()),
            geboorteplaats: None,
            woonplaats: Some("Utrecht".into()),
            foto: Foto::OpenData,
            kieslijst: Some(1),
            in_de_kamer_sinds: None,
        };
        p.doe(Opdracht::LeesKamer {
            opgehaald: "nu".into(),
            peildatum: "2026-11-24".into(),
            kamerleden: vec![lid("k1", "Bénard", "f-d66"), lid("k2", "Voorbeeld", "f-pvv"), lid("k3", "Tegenstem", "f-vvd")],
            fracties,
        });
        p.doe(Opdracht::LeesStemmingslijst {
            dag: "2026-11-24".into(),
            ingelezen: "nu".into(),
            punten: vec![Lijstpunt {
                id: "m1".into(),
                soort: Some("Motie".into()),
                nummer: Some("37020-XX, nr. 1".into()),
                titel: "Motie van het lid Een over gratis schoolfruit".into(),
                indieners: None,
                agendapunt: None,
            }],
        });
        p
    }

    /// Provinciale Staten met de repetitiecijfers van de hele nacht en een Kabinet.
    pub fn provinciale_staten() -> Self {
        let mut p = Self::nieuw();
        p.doe(Opdracht::ZetUitzendmodus { modus: gedeeld::Uitzendmodus::ProvincialeStaten });
        for json in [
            include_str!("../../../../../cijfers/repetitie-ps-2027/00-historie.json"),
            include_str!("../../../../../cijfers/repetitie-ps-2027/10-partijen.json"),
            include_str!("../../../../../cijfers/repetitie-ps-2027/15-stemwaarden.json"),
            include_str!("../../../../../cijfers/repetitie-ps-2027/04-00-volledig/20-stand.json"),
        ] {
            p.lees(json);
        }
        let fractie = |(id, zetels): (&str, u16)| Fractie { id: id.into(), afkorting: id.into(), naam: id.into(), zetels };
        p.doe(Opdracht::LeesKamer {
            opgehaald: "nu".into(),
            peildatum: "2027-03-17".into(),
            kamerleden: vec![],
            fracties: [("VVD", 22), ("CDA", 18), ("D66", 26), ("PVV", 84)].map(fractie).into(),
        });
        p.doe(Opdracht::ZetKabinet { partijen: vec!["vvd".into(), "cda".into(), "d66".into()] });
        p
    }

    /// Dezelfde modus met alleen deze cijfers.
    pub fn alleen_met(json: &str) -> Self {
        let mut p = Self::nieuw();
        p.doe(Opdracht::ZetUitzendmodus { modus: gedeeld::Uitzendmodus::ProvincialeStaten });
        p.lees(json);
        p
    }

    /// Zet de Graphic live en geeft de Stand.
    pub fn toon(&mut self, graphic: Graphic) -> Stand {
        self.doe(Opdracht::ZetKlaar { graphic, standpunt: None });
        self.toon_klaar()
    }

    fn toon_klaar(&mut self) -> Stand {
        self.doe(Opdracht::Toon { versie: None });
        self.stand.clone()
    }

    /// Een Stemming waarin deze Fracties tegen stemmen en één Kamerlid anders dan de VVD.
    pub fn stemming(&mut self, tegen: &[&str], hoofdelijk: bool) -> Graphic {
        self.doe(Opdracht::ZetStemgedrag {
            stemming: "m1".into(),
            stemgedrag: Stemgedrag {
                getikt: tegen.iter().map(|f| GetikteFractie { fractie: format!("f-{f}"), stem: Stem::Tegen }).collect(),
                overige: Some(Stem::Voor),
                afwijkend: vec![AfwijkendeStem { kamerlid: "k3".into(), stem: Stem::Tegen }],
                hoofdelijk,
                ..Default::default()
            },
        });
        self.doe(Opdracht::LegStemmingVast { stemming: "m1".into() });
        self.stand.klaar.clone().expect("klaargezet").graphic
    }
}

pub fn zetelverdeling(set: &str) -> Graphic {
    Graphic::Zetelverdeling {
        set: set.into(),
        namen: true,
        zetels: true,
        indeling: Indeling::Uitslagindeling,
        restzetel_voetnoot: false,
        kabinetsteller: false,
        cijfers: None,
    }
}

pub fn zetelbalk(set: &str, kabinetsteller: bool) -> Graphic {
    Graphic::Zetelbalk { set: set.into(), grootste: None, restzetel_voetnoot: false, kabinetsteller, cijfers: None }
}

pub fn titelkaart(kop: &str) -> Graphic {
    Graphic::Titelkaart { kop: kop.into(), regel: "Voorbeeldgegevens".into() }
}

/// Elk vast Sjabloon in de Ether, met een naam voor in een foutmelding of een bestandsnaam.
pub fn elke_graphic() -> Vec<(String, Stand)> {
    let mut uit: Vec<(String, Stand)> = Vec::new();
    let mut p = Proefstand::tweede_kamer();
    p.doe(Opdracht::BewaarPersoon {
        persoon: EigenPersoon {
            id: String::new(),
            naam: "Jan-Willem van den Voorbeeldenberg".into(),
            foto: false,
            partij: Some("cda".into()),
            regel: "Lijsttrekker".into(),
            geboortedatum: None,
            woonplaats: Some("Zwolle".into()),
            geboorteplaats: None,
        },
    });
    let eigen = p.stand.personen.last().expect("een eigen persoon").id.clone();
    let set = || "tk2025".to_string();
    let coalitie = || ["d66", "vvd", "cda", "ja21"].map(String::from).to_vec();
    let persoon = |wie| Graphic::Persoonskaart {
        wie,
        regel: "Wil een nieuw kabinet voor kerst".into(),
        extra: Extra::default(),
        gegevens: None,
    };
    let graphics = [
        ("titelkaart", titelkaart("Wie wint de verkiezing?")),
        ("zetelverdeling", zetelverdeling("tk2025")),
        ("zetelbalk", zetelbalk("tk2025", false)),
        (
            "zetelbalk-grootste-zes",
            Graphic::Zetelbalk { set: set(), grootste: Some(6), restzetel_voetnoot: false, kabinetsteller: false, cijfers: None },
        ),
        ("twee-sets", Graphic::TweeSets { set: set(), tweede: "vorige".into(), grootste: None, cijfers: None }),
        (
            "uitslag-per-partij",
            Graphic::UitslagPerPartij { restzetel_voetnoot: false, set: set(), grootste: None, cijfers: None },
        ),
        ("winst-en-verlies", Graphic::WinstEnVerlies { set: set(), vergelijk_met: None, cijfers: None }),
        (
            "partij-uitgelicht",
            Graphic::PartijUitgelicht { set: set(), partij: "d66".into(), cijfers: None, zonder_verloopgrafiek: false },
        ),
        ("coalitie", Graphic::Coalitie { set: set(), zonder_tk_context: false, partijen: coalitie(), cijfers: None }),
        ("coalitiebalk", Graphic::Coalitiebalk { set: set(), zonder_tk_context: false, partijen: coalitie(), cijfers: None }),
        ("persoonskaart", persoon(Wie::Kamerlid { id: "k1".into() })),
        ("persoonskaart-zonder-foto", persoon(Wie::Eigen { id: eigen })),
    ];
    for (naam, graphic) in graphics {
        uit.push((naam.into(), p.toon(graphic)));
    }
    let tegen = ["pvv", "ja21", "fvd", "sgp", "bbb", "50plus"];
    let stemming = p.stemming(&tegen, false);
    uit.push(("uitslag-stemming".into(), p.toon_klaar()));
    let Graphic::UitslagStemming { uitslag } = stemming else { panic!("geen uitslag: {stemming:?}") };
    uit.push(("fracties-voor-en-tegen".into(), p.toon(Graphic::FractiesVoorEnTegen { uitslag })));
    p.stemming(&tegen, true);
    uit.push(("hoofdelijke-stemming".into(), p.toon_klaar()));

    let mut p = Proefstand::provinciale_staten();
    let ek = gedeeld::doorrekening::DOORREKENING;
    let provincie = "ps2027-0400-PV28".to_string();
    let kabinet = || ["vvd", "cda", "d66"].map(String::from).to_vec();
    let graphics = [
        ("ek-zetelverdeling", zetelverdeling(ek)),
        ("ek-zetelbalk-kabinetsteller", zetelbalk(ek, true)),
        ("ek-meerderheid", Graphic::Coalitie { set: ek.into(), zonder_tk_context: false, partijen: kabinet(), cijfers: None }),
        (
            "ek-meerderheidsbalk",
            Graphic::Coalitiebalk { set: ek.into(), zonder_tk_context: false, partijen: kabinet(), cijfers: None },
        ),
        ("kabinetsstand", Graphic::Kabinetsstand { set: ek.into(), cijfers: None }),
        (
            "provincie-in-staven",
            Graphic::UitslagPerPartij { restzetel_voetnoot: false, set: provincie.clone(), grootste: None, cijfers: None },
        ),
        (
            "provincie-partij-uitgelicht",
            Graphic::PartijUitgelicht {
                set: provincie.clone(),
                partij: "vvd".into(),
                cijfers: None,
                zonder_verloopgrafiek: false,
            },
        ),
        ("provincie-winst-en-verlies", Graphic::WinstEnVerlies { set: provincie, vergelijk_met: None, cijfers: None }),
    ];
    for (naam, graphic) in graphics {
        uit.push((naam.into(), p.toon(graphic)));
    }
    for soort in Duidingsoort::ALLE {
        uit.push((format!("duiding-{}", soort.sjabloon_id()), p.toon(Graphic::Duiding { soort, inhoud: None })));
    }
    uit
}

/// De ingevulde Blokken van de Graphic in de Ether, met de achtergrond van het Sjabloon voorop.
pub fn blokken(stand: &Stand) -> Vec<IngevuldBlok> {
    let w = super::super::wens_van(stand, false).unwrap().expect("een Graphic in de Ether");
    w.sjabloon.vul_in_voor(&w.invulling, w.cijfers.as_ref().unwrap_or(&stand.cijfers), &w.stijl, &stand.zaalprofiel)
}

/// Beelden die er in een proef zijn: een portret en een logo.
pub const PORTRET: ImageId = ImageId(1);
pub const LOGO: ImageId = ImageId(2);

pub fn beelden() -> Beelden {
    let portret = Beeld { id: PORTRET, maat: vec2(480.0, 600.0) };
    let logo = Beeld { id: LOGO, maat: vec2(300.0, 200.0) };
    [("fotos/open-data/k1".to_string(), portret), ("logos/a.png".to_string(), logo)].into()
}

/// De shader voor de Glasplaten.
pub const GLASPLATEN: PassId = PassId(3);

/// Een Ether met zijn lettertypes en beelden, waarin de tijd naar wens loopt.
pub struct Beeldbuis {
    pub laag: Laag,
    pub kast: Letterkast,
    pub beelden: Beelden,
}

impl Beeldbuis {
    /// Een uitgang die nog geen Stand zag: de eerste staat er meteen.
    pub fn nieuw(laag: Laag) -> Self {
        Self { laag, kast: Letterkast::ingebouwd(), beelden: beelden() }
    }

    /// Een Ether waarin al een Stand zonder Graphic binnen was: alles wat komt, animeert.
    pub fn ether() -> Self {
        let mut b = Self::nieuw(Laag::ether());
        b.volg(&Stand::default(), 0.0);
        b
    }

    /// Volgt de Stand op `t` seconden.
    pub fn volg(&mut self, stand: &Stand, t: f64) {
        self.laag.volg(stand, &stand.zaalprofiel, &klok_op(t)).unwrap();
    }

    pub fn beeld(&mut self, t: f64, uitzendtijd: f64, opbouw: Option<Zaalopbouw>) -> Graphicbeeld {
        let klok = &klok_op(t);
        let glasplaten = Some(GLASPLATEN);
        teken(
            &self.laag,
            &mut self.kast,
            &Moment { klok, uitzendtijd, breedte: 1920, beelden: &self.beelden, glasplaten, opbouw },
        )
    }

    pub fn op(&mut self, t: f64) -> Vec<heaven_asset::Stroke> {
        self.met_opbouw(t, None)
    }

    pub fn met_opbouw(&mut self, t: f64, opbouw: Option<Zaalopbouw>) -> Vec<heaven_asset::Stroke> {
        self.beeld(t, UITZENDTIJD + t, opbouw).streken
    }
}

/// Een beeld van 1920 breed zonder animatie en Opbouw.
pub fn stil<'a>(klok: &'a Beeldklok, beelden: &'a Beelden) -> Moment<'a> {
    Moment { klok, uitzendtijd: UITZENDTIJD, breedte: 1920, beelden, glasplaten: Some(GLASPLATEN), opbouw: None }
}

/// Een Stijl met een andere kleur Hoofd.
pub fn stijl_in(hoofd: &str) -> Stijl {
    let mut s = Stijl::default();
    s.kleuren.hoofd = hoofd.parse().unwrap();
    s
}

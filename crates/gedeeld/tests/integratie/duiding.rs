//! De Duidingen bij de Doorrekening, de extra AR-beelden en favorieten met de nieuwste cijfers.

use gedeeld::ar::{Arbeeld, Studio};
use gedeeld::cijfers::Invoer;
use gedeeld::doorrekening::DOORREKENING;
use gedeeld::duiding::Duidingsoort;
use gedeeld::kaart::Wereld;
use gedeeld::onderdeel::Onderdeel;
use gedeeld::podiumbeeld::{Bord, GELIJK, Kaarttekst, Posterinhoud, STIL, WACHT};
use gedeeld::sjabloon::Inhoud;
use gedeeld::{Graphic, Herkomst, Kaartmodus, Opdracht, Stand, Uitzendmodus, Weigering};

const PARTIJEN: &str = include_str!("../../../../cijfers/repetitie-ps-2027/10-partijen.json");
const HISTORIE: &str = include_str!("../../../../cijfers/repetitie-ps-2027/00-historie.json");
const STEMWAARDEN: &str = include_str!("../../../../cijfers/repetitie-ps-2027/15-stemwaarden.json");
const EXITPOLLS: &str = include_str!("../../../../cijfers/repetitie-ps-2027/21-00-exitpolls/20-stand.json");
const VOLLEDIG: &str = include_str!("../../../../cijfers/repetitie-ps-2027/04-00-volledig/20-stand.json");

struct Proef(Stand, u64);

impl Proef {
    fn leeg() -> Proef {
        let mut p = Proef(Stand::default(), 0);
        p.doe(Opdracht::ZetUitzendmodus { modus: Uitzendmodus::ProvincialeStaten }).unwrap();
        p.0.gebruik_studio(Some(serde_json::from_value::<Studio>(serde_json::json!({
            "naam": "Proefstudio",
            "standen": [
                {"nummer": 3, "naam": "Totaal", "overscan": 1.15, "stand": {"positie": [0.0, 2.0, 8.0], "draai": 0.0, "helling": 0.0, "beeldhoek": 0.6}},
                {"nummer": 6, "naam": "Tafel", "overscan": 1.15, "stand": {"positie": [2.0, 1.7, 6.5], "draai": 0.3, "helling": 0.0, "beeldhoek": 0.26}}
            ]
        })).unwrap()));
        p
    }

    fn met(bestanden: &[&str]) -> Proef {
        let mut p = Proef::leeg();
        for json in bestanden {
            p.lees(json);
        }
        p
    }

    fn vol() -> Proef {
        let mut p = Proef::met(&[HISTORIE, PARTIJEN, STEMWAARDEN, VOLLEDIG]);
        p.doe(Opdracht::ZetKabinet { partijen: vec!["vvd".into(), "cda".into()] }).unwrap();
        p
    }

    fn lees(&mut self, json: &str) {
        let invoer: Invoer = serde_json::from_str(json).unwrap();
        self.1 += 1;
        self.0.cijfers.lees_invoer("proef.json", "20:00", &invoer);
        self.0.herbereken_doorrekening(self.1);
    }

    fn doe(&mut self, o: Opdracht) -> Result<(), Weigering> {
        self.1 += 1;
        self.0.voer_uit(&o, &Herkomst { door: "Regie", volgnummer: self.1, tijd_ms: 0 })
    }

    fn take(&mut self, o: Opdracht) {
        self.doe(o).unwrap();
        self.doe(Opdracht::Toon { versie: None }).unwrap();
    }

    fn take_ar(&mut self, ar: Arbeeld) {
        self.take(Opdracht::ZetArKlaar { ar, standpunt: None });
    }
}

fn duiding(soort: Duidingsoort) -> Opdracht {
    Opdracht::ZetKlaar { graphic: Graphic::Duiding { soort, inhoud: None }, standpunt: None }
}

#[test]
fn de_laatste_zetel_noemt_dezelfde_winnaar_als_de_doorrekening() {
    let p = Proef::vol();
    let set = p.0.cijfers.set(DOORREKENING).unwrap();
    let details = set.doorrekening.as_ref().unwrap();
    let laatste = details.laatste_restzetel.as_ref().expect("de repetitie heeft een restzetel");
    let d = p.0.duiding(Duidingsoort::LaatsteZetel).unwrap();
    assert_eq!(d.rijen.len(), 5);
    assert_eq!((d.rijen[0].naam.as_str(), d.rijen[0].getal.as_str(), d.rijen[0].tot), (details.namen[&laatste.winnaar].as_str(), "Net wel", 1000));
    assert_eq!(d.rijen[1].naam, details.namen[&laatste.verliezer]);
    assert!(d.rijen[1].getal.ends_with("% tekort") && !d.rijen[1].nadruk);
    assert!(d.rijen.windows(2).all(|r| r[0].tot >= r[1].tot));
    assert!(d.rijen.iter().all(|r| r.tot >= 200), "ook de laatste heeft nog een balk");
    assert!(d.regel.contains("de laatste 5%"), "{}", d.regel);
}

#[test]
fn het_kabinet_met_een_partij_erbij_telt_op_tot_de_meerderheid() {
    let p = Proef::vol();
    let set = p.0.eerste_kamer_set().unwrap();
    let nu = set.zetels_van("vvd") + set.zetels_van("cda");
    let d = p.0.duiding(Duidingsoort::KabinetPlusEen).unwrap();
    assert_eq!(d.streep, Some((506, "38".into())));
    for r in &d.rijen {
        let samen: u32 = r.getal.parse().unwrap();
        assert!(samen > nu && r.naam != "VVD" && r.naam != "CDA");
        assert_eq!(r.nadruk, samen >= 38);
        assert_eq!(r.tot >= 506, samen >= 38, "de balk haalt de streep precies als er een meerderheid is");
    }
    let mut zonder = Proef::met(&[PARTIJEN, STEMWAARDEN, VOLLEDIG]);
    zonder.0.kabinet.clear();
    assert_eq!(zonder.0.duiding(Duidingsoort::KabinetPlusEen), Err(Weigering::GeenKabinet));
}

#[test]
fn gewicht_en_zekerheid_werken_ook_als_er_nog_provincies_ontbreken() {
    let mut p = Proef::met(&[PARTIJEN, STEMWAARDEN]);
    assert!(p.0.duiding(Duidingsoort::LaatsteZetel).is_err());
    let z = p.0.duiding(Duidingsoort::Zekerheid).unwrap();
    assert_eq!((z.rijen.len(), z.regel.as_str()), (12, "0 van 12 provincies met een uitslag"));
    assert!(z.rijen.iter().all(|r| r.getal == "Nog niets" && r.tot == 0));
    p.lees(EXITPOLLS);
    p.lees(VOLLEDIG);
    let z = p.0.duiding(Duidingsoort::Zekerheid).unwrap();
    assert!(z.rijen.iter().all(|r| r.nadruk), "{z:?}");
    let g = p.0.duiding(Duidingsoort::Provinciegewicht).unwrap();
    assert_eq!((g.rijen.len(), g.rijen[0].naam.as_str(), g.rijen[0].tot), (12, "Zuid-Holland", 1000));
}

#[test]
fn een_duiding_gaat_live_en_bijwerken_volgt_de_provincies() {
    let mut p = Proef::met(&[HISTORIE, PARTIJEN, STEMWAARDEN, EXITPOLLS]);
    let kleuren = p.0.stoelkleuren.clone();
    p.take(duiding(Duidingsoort::Zekerheid));
    let rijen = |p: &Proef| {
        p.0.blokken_in_beeld(false, &p.0.zaalprofiel).into_iter().find_map(|b| match b.inhoud {
            Inhoud::Duidingsgrafiek { rijen, .. } => Some(rijen),
            _ => None,
        }).unwrap()
    };
    assert!(rijen(&p).iter().all(|r| !r.nadruk));
    assert_eq!(p.0.stoelkleuren, kleuren, "een Duiding kleurt geen Stoelen");
    assert!(matches!(p.doe(Opdracht::Bijwerken), Err(Weigering::NietsBijTeWerken)));
    p.lees(VOLLEDIG);
    assert!(rijen(&p).iter().all(|r| !r.nadruk), "de Ether verandert nooit vanzelf");
    p.doe(Opdracht::Bijwerken).unwrap();
    assert!(rijen(&p).iter().all(|r| r.nadruk));
}

#[test]
fn een_duiding_kan_alleen_in_provinciale_staten() {
    let mut stand = Stand::default();
    let o = duiding(Duidingsoort::Zekerheid);
    assert_eq!(stand.voer_uit(&o, &Herkomst { door: "Regie", volgnummer: 1, tijd_ms: 0 }), Err(Weigering::AlleenProvincialeStaten));
}

#[test]
fn elk_ar_beeld_heeft_tekst_met_de_cijfers_van_nu() {
    let p = Proef::vol();
    let t = |ar: Arbeeld| p.0.paneeltekst(&ar);
    let v = t(Arbeeld::ProvincieVerschil { provincie: Onderdeel::PV27 });
    assert_eq!(v.kop, "Noord-Holland");
    let regels = p.0.cijfers.winst_en_verlies(&p.0.cijfers.hoogste_set(Onderdeel::PV27).unwrap().id).unwrap();
    for r in &v.regels {
        assert_ne!(r.tekst, "0", "zonder verschil geen staaf");
        let hoort = regels.iter().find(|q| q.partij == r.partij.sleutel).unwrap().verschil;
        assert_eq!(r.tekst.replace('−', "-").trim_start_matches('+').parse::<i32>().unwrap(), hoort);
    }
    let kamer = t(Arbeeld::EersteKamerZaal);
    assert_eq!(kamer.kop, "Eerste Kamer");
    assert!(kamer.onder.starts_with("Verwacht · Prognose Eerste Kamer"));
    assert_eq!(p.0.stoelen_op_paneel().len(), 75);
    assert_eq!(kamer.regels.iter().map(|r| r.getal).sum::<u16>(), 75, "elke Stoel hoort bij een regel, met overig");
    assert_eq!((kamer.regels.len(), kamer.regels.last().unwrap().partij.kort.as_str()), (8, "overig"));
    let k = t(Arbeeld::Kabinet);
    let balk = k.balk.unwrap();
    assert_eq!(u32::from(balk.zetels), k.regels.iter().map(|r| u32::from(r.getal)).sum::<u32>());
    assert_eq!((balk.drempel, balk.alle), (38, 75));
    let sterkte = t(Arbeeld::Partijsterkte { partij: "vvd".into() });
    let som: u32 = Onderdeel::PROVINCIES.iter().map(|o| p.0.cijfers.hoogste_set(*o).unwrap().zetels_van("vvd")).sum();
    assert_eq!((sterkte.kop.as_str(), sterkte.regels[0].tekst.as_str()), ("VVD", som.to_string().as_str()));
    assert_eq!(t(Arbeeld::Binnen).kop, "12 van 12 binnen");
}

/// Op een podiumcamera vertelt de hele studio hetzelfde verhaal: de titel, de poster, het glas en de streepjes op
/// de vloer komen uit dezelfde Zetels.
#[test]
fn het_podiumbeeld_telt_overal_dezelfde_zetels() {
    let p = Proef::vol();
    let beeld = |ar: Arbeeld| p.0.podiumbeeld(&ar);
    let provincie = Onderdeel::PV27;
    let set = p.0.cijfers.hoogste_set(provincie).unwrap();

    let b = beeld(Arbeeld::Provincie { provincie });
    let Bord::Staven { staven, rest } = &b.bord else { panic!("{:?}", b.bord) };
    let alle: Vec<_> = staven.iter().chain(rest).collect();
    assert_eq!(alle.iter().map(|s| u32::from(s.zetels)).sum::<u32>(), set.totaal(), "niemand valt weg");
    assert!(alle.windows(2).all(|s| s[0].zetels >= s[1].zetels) && staven.last().unwrap().zetels > rest[0].zetels);
    let eerste = staven[0].partij.clone();
    assert_eq!((b.titel, b.zeker.as_str()), (format!("{} grootste in Noord-Holland", eerste.kort), "Voorlopige uitslag"));
    let poster = b.poster.unwrap();
    assert_eq!((poster.partij, poster.inhoud), (Some(eerste), Posterinhoud::Getal(staven[0].zetels, "zetels".into())));
    assert!(b.ring.len() as u32 == set.totaal() && !b.in_de_kamer);

    let v = beeld(Arbeeld::ProvincieVerschil { provincie });
    let Bord::Verschil { verlies, winst } = &v.bord else { panic!() };
    assert_eq!(v.zeker, "Noord-Holland, voorlopig");
    assert!(verlies.iter().all(|s| s.verschil < Some(0)) && winst.iter().all(|s| s.verschil > Some(0)));
    let hoort: i32 = p.0.cijfers.winst_en_verlies(&set.id).unwrap().iter().map(|r| r.verschil).filter(|v| *v < 0).sum();
    assert_eq!(verlies.iter().filter_map(|s| s.verschil).sum::<i32>(), hoort, "ook wie alles verloor");

    let kamer = beeld(Arbeeld::EersteKamerZaal);
    let Bord::Wiggen(w) = &kamer.bord else { panic!() };
    assert_eq!((w.iter().map(|w| w.1).sum::<u16>(), kamer.ring.len(), kamer.in_de_kamer), (75, 75, true));
    assert!(w.last().unwrap().0.is_none() && w[..w.len() - 1].iter().all(|w| w.0.is_some() && w.1 >= 5));

    let k = beeld(Arbeeld::Kabinet);
    let Bord::Balk { partijen, zetels, drempel: 38 } = &k.bord else { panic!() };
    assert_eq!(partijen.iter().map(|r| r.getal).sum::<u16>(), *zetels);
    assert_eq!((k.ring.iter().flatten().count(), k.titel), (usize::from(*zetels), format!("Kabinet mist {} zetels", 38 - zetels)));
}

/// Beelden over het hele land noemen in de titel wat er op de kaart te zien is.
#[test]
fn het_podiumbeeld_van_het_land_zegt_wat_er_op_de_kaart_staat() {
    let p = Proef::vol();
    let bbb = || String::from("bbb");
    let n = p.0.podiumbeeld(&Arbeeld::Nederland);
    let Bord::Winnaars { land, partijen, gelijk: 2 } = &n.bord else { panic!() };
    assert_eq!((partijen.iter().map(|w| w.1).sum::<u16>(), land.len(), n.ring.iter().flatten().count()), (10, 12, 12));
    // in Zeeland en Limburg hebben BBB en PRO evenveel Zetels: daar is niemand de grootste
    let namen: Vec<_> = partijen.iter().map(|(p, n)| (p.kort.as_str(), *n)).collect();
    assert_eq!(namen, [("BBB", 5), ("PRO", 5)]);
    assert_eq!(n.titel, "Grootste partij per provincie");
    assert!(matches!(n.poster.unwrap().inhoud, Posterinhoud::Gelijk(r, w) if r.len() == 2 && w == "provincies"));
    let gelijk: Vec<_> = land.iter().filter(|l| l.1 == GELIJK).map(|l| l.0).collect();
    assert_eq!(gelijk, [Onderdeel::PV29, Onderdeel::PV31]);
    let zeeland = p.0.podiumbeeld(&Arbeeld::Provincie { provincie: Onderdeel::PV29 });
    let Posterinhoud::Gelijk(regels, _) = zeeland.poster.unwrap().inhoud else { panic!() };
    assert_eq!((zeeland.titel.as_str(), regels.len(), zeeland.wandkleur), ("Nek aan nek in Zeeland", 2, Some(GELIJK)));
    assert_eq!(regels[0].getal, regels[1].getal);

    let sterk = p.0.podiumbeeld(&Arbeeld::Partijsterkte { partij: bbb() });
    let Bord::Kaart { land, tekst: Kaarttekst::Aanwijzen(top, _) } = &sterk.bord else { panic!("{:?}", sterk.bord) };
    assert_eq!(land.iter().filter(|l| l.1 != STIL).map(|l| l.0).collect::<Vec<_>>(), top.iter().map(|t| t.0).collect::<Vec<_>>());
    assert_eq!(sterk.titel, "Hier is BBB het sterkst");

    let verschil = p.0.podiumbeeld(&Arbeeld::Partijverschil { partij: bbb() });
    let som: i32 = Onderdeel::PROVINCIES.iter().flat_map(|o| p.0.cijfers.winst_en_verlies(&p.0.cijfers.hoogste_set(*o).unwrap().id).unwrap())
        .filter(|r| r.partij == "bbb").map(|r| r.verschil).sum();
    let Bord::Kaart { tekst: Kaarttekst::Som(s, sinds), .. } = &verschil.bord else { panic!() };
    assert_eq!((*s, sinds.as_str(), verschil.titel.as_str()), (som, "sinds 2023", "BBB verliest overal"));
    let Posterinhoud::VanNaar(toen, nu) = verschil.poster.unwrap().inhoud else { panic!() };
    assert_eq!(i32::from(nu) - i32::from(toen), som);

    let binnen = p.0.podiumbeeld(&Arbeeld::Binnen);
    assert_eq!(binnen.titel, "Alle provincies binnen");
    let Bord::Kaart { land, .. } = binnen.bord else { panic!() };
    assert!(land.iter().all(|l| l.1 != WACHT));
    // zonder cijfers is er niets te tellen, en dat stopt de Renderer niet
    let leeg = Proef::leeg();
    for ar in [Arbeeld::Nederland, Arbeeld::Provincie { provincie: Onderdeel::PV27 }, Arbeeld::EersteKamerStaven, Arbeeld::Kabinet] {
        let b = leeg.0.podiumbeeld(&ar);
        assert!(b.ring.iter().flatten().count() == 0 && b.bord == Bord::Leeg, "{ar:?}");
    }
    let b = leeg.0.podiumbeeld(&Arbeeld::Binnen);
    assert_eq!((b.titel.as_str(), b.poster.unwrap().inhoud), ("Nog geen provincie binnen", Posterinhoud::Getal(0, "binnen".into())));
}

#[test]
fn ar_zonder_cijfers_of_met_een_onbekende_partij_wordt_geweigerd() {
    let mut p = Proef::leeg();
    let klaar = |ar| Opdracht::ZetArKlaar { ar, standpunt: None };
    assert_eq!(p.doe(klaar(Arbeeld::EersteKamerZaal)), Err(Weigering::GeenEersteKamercijfers));
    assert!(p.doe(klaar(Arbeeld::Partijsterkte { partij: "bestaat-niet".into() })).is_err());
    p.doe(klaar(Arbeeld::Binnen)).unwrap();
}

#[test]
fn volledig_beeld_houdt_de_kleuring_en_zonder_land_kan_het_niet() {
    let mut p = Proef::vol();
    let vvd = Arbeeld::Partijsterkte { partij: "vvd".into() };
    p.take_ar(vvd.clone());
    p.doe(Opdracht::ZetArVolledig { aan: true }).unwrap();
    let kb = p.0.ether_kaartbeeld.clone().unwrap();
    assert_eq!((kb.modus, kb.partij.as_deref()), (Kaartmodus::Partijsterkte, Some("vvd")));
    assert!(p.0.camera.sprong);
    p.doe(Opdracht::ZetArVolledig { aan: false }).unwrap();
    assert_eq!(p.0.ether_ar, Some(vvd));

    p.take_ar(Arbeeld::EersteKamerStaven);
    let voor = p.0.clone();
    assert_eq!(p.doe(Opdracht::ZetArVolledig { aan: true }), Err(Weigering::ArZonderLand));
    assert!(p.0 == voor, "een weigering verandert niets");
    // naar de Kaart zonder land op het paneel is een gewone Fade
    p.take(Opdracht::ZetProvincieKlaar { provincie: Some(Onderdeel::PV27) });
    assert_eq!((p.0.wereld_van(&p.0.camera.standpunt), p.0.camera.sprong), (Wereld::Kaart, false));
}

fn bewaar(graphic: Option<Graphic>, ar: Option<Arbeeld>, standpunt: Option<&str>) -> Opdracht {
    Opdracht::BewaarPresetUitgebreid {
        naam: Some("Favoriet".into()),
        graphic,
        standpunt: standpunt.map(Into::into),
        stoelbeeld: None,
        kaartbeeld: None,
        ar,
        nieuwste_cijfers: true,
        overgang: None,
        overvloei_ms: None,
    }
}

#[test]
fn een_favoriet_onthoudt_het_ar_beeld_met_zijn_camera() {
    let mut p = Proef::vol();
    p.doe(bewaar(None, Some(Arbeeld::Kabinet), Some("studio-6"))).unwrap();
    p.take(Opdracht::ZetPresetKlaar { nummer: 1001 });
    assert_eq!((p.0.ether_ar.clone(), p.0.camera.standpunt.as_str()), (Some(Arbeeld::Kabinet), "studio-6"));
    // met een ander Studiopakket zonder die camera werkt de favoriet nog
    p.0.presets[0].standpunt = Some("studio-99".into());
    p.take(Opdracht::ZetPresetKlaar { nummer: 1001 });
    assert_eq!(p.0.camera.standpunt, "studio-6");
}

#[test]
fn ar_en_uitzending_hebben_elk_hun_eigen_nummers() {
    let mut p = Proef::vol();
    let titel = || Some(Graphic::Titelkaart { kop: "Titel".into(), regel: String::new() });
    p.doe(bewaar(None, Some(Arbeeld::Kabinet), None)).unwrap();
    p.doe(bewaar(titel(), None, None)).unwrap();
    p.doe(bewaar(None, Some(Arbeeld::Nederland), None)).unwrap();
    let nummers = |p: &Proef| p.0.presets.iter().map(|x| x.nummer).collect::<Vec<_>>();
    assert_eq!(nummers(&p), [1, 1001, 1002]);

    // wordt een AR-beeld een gewone Graphic, dan hoort hij op het andere scherm
    p.doe(Opdracht::BewerkPreset {
        nummer: 1001,
        naam: None,
        graphic: titel(),
        zonder_graphic: false,
        standpunt: None,
        stoelbeeld: None,
        kaartbeeld: None,
        ar: None,
        nieuwste_cijfers: false,
        overgang: None,
        overvloei_ms: None,
    })
    .unwrap();
    assert_eq!(nummers(&p), [1, 2, 1002]);
}

#[test]
fn een_favoriet_met_de_nieuwste_cijfers_neemt_de_uitslag_over() {
    let mut p = Proef::met(&[HISTORIE, PARTIJEN, STEMWAARDEN, EXITPOLLS]);
    let id = |p: &Proef| p.0.cijfers.hoogste_set(Onderdeel::PV27).unwrap().id.clone();
    let exitpoll = id(&p);
    p.doe(bewaar(Some(Graphic::WinstEnVerlies { set: exitpoll.clone(), vergelijk_met: None, cijfers: None }), None, None)).unwrap();
    p.lees(VOLLEDIG);
    let uitslag = id(&p);
    p.doe(Opdracht::ZetPresetKlaar { nummer: 1 }).unwrap();
    let (set, versie) = p.0.klaar.as_ref().unwrap().graphic.cijferset().map(|(s, v)| (s.to_owned(), v)).unwrap();
    assert_eq!((set.as_str(), versie), (uitslag.as_str(), p.0.cijfers.set(&uitslag).unwrap().versie));
}

#[test]
fn een_gekozen_graphic_vervangt_een_klaargezet_ar_beeld() {
    let mut p = Proef::vol();
    p.doe(Opdracht::ZetArKlaar { ar: Arbeeld::Kabinet, standpunt: Some("studio-6".into()) }).unwrap();
    p.doe(Opdracht::KiesGraphic { graphic: Graphic::Duiding { soort: Duidingsoort::Provinciegewicht, inhoud: None } }).unwrap();
    assert!(p.0.klaar_ar.is_none() && p.0.camera.klaar_standpunt.is_none() && p.0.klaar.is_some());
    // een weigering laat staan wat er klaarstond
    p.doe(Opdracht::ZetArKlaar { ar: Arbeeld::Kabinet, standpunt: None }).unwrap();
    let fout = Graphic::PartijUitgelicht { set: "bestaat-niet".into(), partij: "vvd".into(), cijfers: None, zonder_verloopgrafiek: false };
    assert!(p.doe(Opdracht::KiesGraphic { graphic: fout }).is_err());
    assert_eq!(p.0.klaar_ar, Some(Arbeeld::Kabinet));
}

#[test]
fn beide_stemmenkaarten_werken_met_de_volledige_repetitie_en_niet_met_exitpolls() {
    use gedeeld::avond::Analysekeuze;
    let vroeg = Proef::met(&[HISTORIE, PARTIJEN, STEMWAARDEN, EXITPOLLS]);
    let laat = Proef::vol();
    for keuze in [Analysekeuze::Hoogte, Analysekeuze::Oppervlak] {
        assert!(vroeg.0.analyse(&keuze).is_err());
        let kaart = laat.0.analyse(&keuze).unwrap();
        assert_eq!(kaart.rijen.len(), 12);
        assert!(kaart.rijen.iter().all(|r| r.getal > 0));
    }
}

#[test]
fn de_zetellijn_blijft_in_de_studio() {
    let gr = Onderdeel::PV20;
    let mut p = Proef::vol();
    p.doe(Opdracht::ZetKabinet { partijen: ["vvd", "cda", "d66"].map(String::from).to_vec() }).unwrap();
    for ar in [
        Arbeeld::Zetellijn,
        Arbeeld::ZetellijnProvincie { provincie: gr },
        Arbeeld::ZetellijnEersteKamer,
        Arbeeld::ZetellijnKabinet,
        Arbeeld::ZetellijnMet {
            partij: "pro".into(),
        },
    ] {
        assert!(ar.kaartbeeld().is_none());
        p.take_ar(ar.clone());
        assert_eq!(p.0.ar_in_beeld(false).as_ref(), Some(&ar));
    }
}

#[test]
fn de_staten_kunnen_al_in_beeld_zonder_landelijke_prognose() {
    let mut p = Proef::met(&[PARTIJEN, VOLLEDIG]);
    // Limburg is nog niet binnen. De overige elf kunnen al op het podium.
    p.0.cijfers.sets.retain(|s| s.onderdeel != Onderdeel::PV31);
    p.0.herbereken_doorrekening(p.1 + 1);
    assert!(p.0.eerste_kamer_set().is_err());
    p.take_ar(Arbeeld::Zetellijn);
    for provincie in Onderdeel::PROVINCIES.into_iter().filter(|o| *o != Onderdeel::PV31) {
        let ar = Arbeeld::ZetellijnProvincie { provincie };
        p.take_ar(ar.clone());
        assert_eq!(p.0.ether_ar.as_ref(), Some(&ar));
    }
    for ar in [Arbeeld::ZetellijnEersteKamer, Arbeeld::ZetellijnKabinet] {
        assert_eq!(p.doe(Opdracht::ZetArKlaar { ar, standpunt: None }), Err(Weigering::GeenEersteKamercijfers));
    }
}

//! De Duidingen bij de Doorrekening, de extra AR-beelden en favorieten met de nieuwste cijfers.

use gedeeld::ar::{Arbeeld, Studio};
use gedeeld::cijfers::Invoer;
use gedeeld::doorrekening::DOORREKENING;
use gedeeld::duiding::Duidingsoort;
use gedeeld::kaart::Wereld;
use gedeeld::onderdeel::Onderdeel;
use gedeeld::podiumbeeld::{Bord, Wie};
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
    assert_eq!((kamer.kop.as_str(), kamer.onder.as_str()), ("Eerste Kamer", "Prognose"));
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

/// Op een podiumcamera vertelt de hele studio hetzelfde verhaal: de poster, het glas, de streepjes op de
/// vloer en de lijst op het grote scherm tellen allemaal dezelfde Zetels.
#[test]
fn het_podiumbeeld_telt_overal_dezelfde_zetels() {
    let p = Proef::vol();
    let beeld = |ar: Arbeeld| p.0.podiumbeeld(&ar);
    let provincie = Onderdeel::PV27;
    let set = p.0.cijfers.hoogste_set(provincie).unwrap();

    let b = beeld(Arbeeld::Provincie { provincie });
    assert_eq!((b.titel.as_str(), b.ring.len() as u32, b.grens), ("Noord-Holland", set.totaal(), None));
    let Bord::Staven(staven) = &b.bord else { panic!("{:?}", b.bord) };
    assert!(staven.windows(2).all(|s| s[0].zetels >= s[1].zetels), "de grootste links");
    assert!(staven.iter().all(|s| s.zetels > 0 && s.verschil.is_some()));
    let poster = b.poster.unwrap();
    assert_eq!((&Wie::Partij(poster.partij.unwrap()), poster.getal), (&staven[0].wie, staven[0].zetels.to_string()));
    assert_eq!(b.lijst[0].getal, staven[0].zetels.to_string());
    assert_eq!(b.lijst[0].balk, Some(1.0));

    let Bord::Verschil(v) = beeld(Arbeeld::ProvincieVerschil { provincie }).bord else { panic!() };
    assert!(v.iter().all(|s| s.verschil.is_some_and(|v| v != 0)));
    assert!(v.windows(2).all(|s| s[0].verschil >= s[1].verschil), "van winst naar verlies");
    let hoort: i32 = p.0.cijfers.winst_en_verlies(&set.id).unwrap().iter().map(|r| r.verschil).filter(|v| *v < 0).sum();
    assert_eq!(v.iter().filter_map(|s| s.verschil).filter(|v| *v < 0).sum::<i32>(), hoort, "ook wie alles verloor");

    let kamer = beeld(Arbeeld::EersteKamerZaal);
    assert_eq!((kamer.ring.len(), kamer.grens), (75, Some(38)));
    let Bord::Boog { stoelen, partijen } = &kamer.bord else { panic!() };
    assert_eq!(stoelen.len(), 75);
    assert_eq!(partijen.iter().map(|r| r.getal).sum::<u16>(), 75);
    assert!(partijen.len() <= gedeeld::podiumbeeld::STAVEN);

    let k = beeld(Arbeeld::Kabinet);
    let Bord::Ruiten { partijen, balk } = &k.bord else { panic!() };
    assert_eq!(k.ring.iter().flatten().count(), usize::from(balk.zetels));
    assert_eq!((k.ring.len(), k.lijst.len(), k.poster.unwrap().getal), (75, partijen.len(), balk.zetels.to_string()));
}

/// Heel Nederland telt Provincies in plaats van Zetels: twaalf streepjes, zoals de uren van een klok.
#[test]
fn het_podiumbeeld_van_nederland_heeft_twaalf_streepjes() {
    let p = Proef::vol();
    let vvd = || String::from("vvd");
    for ar in [Arbeeld::Nederland, Arbeeld::Binnen, Arbeeld::Partijsterkte { partij: vvd() }, Arbeeld::Partijverschil { partij: vvd() }] {
        let b = p.0.podiumbeeld(&ar);
        assert_eq!(b.ring.iter().flatten().count(), 12, "{ar:?}");
        assert!(!b.titel.is_empty() && b.poster.is_some() && b.bord != Bord::Leeg, "{ar:?}");
    }
    let Bord::Winnaars(w) = p.0.podiumbeeld(&Arbeeld::Nederland).bord else { panic!() };
    assert_eq!(w.iter().map(|w| w.1.len()).sum::<usize>(), 12);
    let som: i32 = Onderdeel::PROVINCIES.iter().flat_map(|o| p.0.cijfers.winst_en_verlies(&p.0.cijfers.hoogste_set(*o).unwrap().id).unwrap())
        .filter(|r| r.partij == "vvd").map(|r| r.verschil).sum();
    assert_eq!(p.0.podiumbeeld(&Arbeeld::Partijverschil { partij: vvd() }).poster.unwrap().getal, gedeeld::podiumbeeld::met_teken(som));
    // zonder cijfers is er niets te tellen, en dat stopt de Renderer niet
    let leeg = Proef::leeg();
    for ar in [Arbeeld::Nederland, Arbeeld::Provincie { provincie: Onderdeel::PV27 }, Arbeeld::EersteKamerStaven, Arbeeld::Kabinet] {
        let b = leeg.0.podiumbeeld(&ar);
        assert!(b.ring.iter().flatten().count() == 0 && b.bord == Bord::Leeg, "{ar:?}");
    }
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
    p.take(Opdracht::ZetPresetKlaar { nummer: 1 });
    assert_eq!((p.0.ether_ar.clone(), p.0.camera.standpunt.as_str()), (Some(Arbeeld::Kabinet), "studio-6"));
    // met een ander Studiopakket zonder die camera werkt de favoriet nog
    p.0.presets[0].standpunt = Some("studio-99".into());
    p.take(Opdracht::ZetPresetKlaar { nummer: 1 });
    assert_eq!(p.0.camera.standpunt, "studio-6");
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

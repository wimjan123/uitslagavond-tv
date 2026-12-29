//! Proeven op de pixels van de videokaart. Zonder kaart draait alleen het rekenwerk.
//!
//!     cargo test -- --ignored graphic::
//!
//! Bewijsbeelden, met naar keuze een Zaal en een stijlpakket (een map met `stijl.json` en `sjablonen.json`):
//!
//!     UITSLAGAVOND_BEWIJS=<map> [UITSLAGAVOND_ZAAL=<map>] [UITSLAGAVOND_STIJLPAKKET=<map>] \
//!         cargo test -- --ignored bewijsbeelden

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use gedeeld::sjabloon::*;
use gedeeld::{Graphic, Opdracht, Stand};
use glam::vec2;
use heaven_render::{Gradient, Mix, Place, Rect};
use image::{Rgb, RgbImage, Rgba, RgbaImage};

use super::*;
use crate::layout2d::Glas;
use crate::layout2d::proef::gegevens::{Proefstand, blokken, elke_graphic, titelkaart, zetelverdeling};
use crate::layout2d::proef::schilder::Doek;
use crate::opname::{BEELD, Draaiboek, Opname, Stap};

const MAAT: [u32; 2] = [1920, 1080];
const GRIJS: [f32; 4] = [0.30, 0.34, 0.42, 1.0];

/// Eén proef tegelijk op de kaart.
static BEURT: Mutex<()> = Mutex::new(());

/// Een Opname met een eigen map voor bestanden.
struct Bank {
    opname: Option<Opname>,
    map: PathBuf,
    _beurt: MutexGuard<'static, ()>,
}

impl Bank {
    fn open(zaal: Option<PathBuf>) -> Self {
        Self::met_kwaliteit(zaal, crate::kwaliteit::Kwaliteit::Live)
    }

    fn met_kwaliteit(zaal: Option<PathBuf>, kwaliteit: crate::kwaliteit::Kwaliteit) -> Self {
        let beurt = BEURT.lock().unwrap_or_else(PoisonError::into_inner);
        let map = std::env::temp_dir().join(format!("uitslagavond-graphic-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&map);
        std::fs::create_dir_all(&map).unwrap();
        let mut opname = Opname::met_kwaliteit(zaal, map.clone(), MAAT, kwaliteit).unwrap();
        opname.leeg(GRIJS);
        Self { opname: Some(opname), map, _beurt: beurt }
    }

    fn nieuw() -> Self {
        Self::open(None)
    }

    fn opname(&mut self) -> &mut Opname {
        self.opname.as_mut().unwrap()
    }

    fn leg(&self, naam: &str, beeld: &RgbaImage) {
        let pad = self.map.join(naam);
        std::fs::create_dir_all(pad.parent().unwrap()).unwrap();
        beeld.save_with_format(pad, image::ImageFormat::Png).unwrap();
    }

    fn beeld(&mut self) -> RgbImage {
        let o = self.opname();
        o.teken().unwrap();
        let rgba = RgbaImage::from_raw(MAAT[0], MAAT[1], o.lees().unwrap()).unwrap();
        image::DynamicImage::ImageRgba8(rgba).to_rgb8()
    }

    /// Het eindbeeld van deze Stand, als elke animatie voorbij is. Wat er stond, gaat eerst weg.
    fn eindbeeld(&mut self, stand: &Stand) -> RgbImage {
        let o = self.opname();
        for s in [&Stand::default(), stand] {
            o.volg(s).unwrap();
            o.klok.stap(BEELD * 1500);
        }
        self.beeld()
    }
}

impl Drop for Bank {
    fn drop(&mut self) {
        self.opname.take().unwrap().sluit();
        let _ = std::fs::remove_dir_all(&self.map);
    }
}

/// Hoeveel een pixel hooguit scheelt met een kleur van 0 tot 1, in stappen van 1 tot 255.
fn scheelt(a: Rgb<u8>, b: [f32; 3]) -> f32 {
    (0..3).map(|i| (f32::from(a.0[i]) - b[i] * 255.0).abs()).fold(0.0, f32::max)
}

/// Een eigen Sjabloon met deze Blokken, in de Ether.
fn eigen(blokken: Vec<Blok>, achtergrond: Achtergrond) -> Stand {
    let mut p = Proefstand::tweede_kamer();
    let sjabloon = Sjabloon {
        id: "eigen-proef".into(),
        naam: "Proef".into(),
        groep: "Proef".into(),
        snelheid: 100,
        achtergrond,
        stoelen: Stoelen::Houden,
        standpunt: None,
        blokken,
        kleurovergang: None,
    };
    p.doe(Opdracht::ZetSjabloon { sjabloon });
    let eigen = Graphic::Eigen { id: "eigen-proef".into(), velden: Default::default(), set: None, partij: None, cijfers: None };
    let mut stand = p.toon(eigen);
    // elke Proefstand telt opnieuw, en met hetzelfde nummer zou dit Bijwerken zijn in plaats van een nieuwe Toon
    static TOON: AtomicU64 = AtomicU64::new(100);
    stand.ether.as_mut().unwrap().getoond = TOON.fetch_add(1, Ordering::Relaxed);
    stand
}

fn blok(plek: Plek, soort: Bloksoort, kleur: &str, erin: Erin) -> Blok {
    Blok { plek, soort, kleur: Kleurkeuze::Eigen(kleur.parse().unwrap()), animatie: animatie(erin, Eruit::Vervagen, 0) }
}

/// Het grootste verschil tussen de gemiddelde kleur van twee beelden, over alle vakjes van 8 bij 8 pixels, en waar.
fn vakverschil(a: &RgbImage, b: &RgbImage) -> (f32, [u32; 2]) {
    const VAK: u32 = 8;
    let mut ergste = (0.0f32, [0; 2]);
    for (x, y) in (0..MAAT[1] / VAK).flat_map(|y| (0..MAAT[0] / VAK).map(move |x| (x * VAK, y * VAK))) {
        let mut som = [0i32; 3];
        for (dx, dy) in (0..VAK).flat_map(|dy| (0..VAK).map(move |dx| (dx, dy))) {
            let (p, q) = (a.get_pixel(x + dx, y + dy).0, b.get_pixel(x + dx, y + dy).0);
            (0..3).for_each(|i| som[i] += i32::from(p[i]) - i32::from(q[i]));
        }
        let verschil = som.iter().map(|s| s.abs()).max().unwrap() as f32 / (VAK * VAK) as f32;
        if verschil > ergste.0 {
            ergste = (verschil, [x, y]);
        }
    }
    ergste
}

/// Elk vast Sjabloon tegen het schilderprogramma op de processor, dat dezelfde streken op zijn eigen manier tekent. De
/// rand van een letter valt op de kaart iets anders uit; daarom telt het gemiddelde per vakje.
#[test]
#[ignore = "heeft Vulkan nodig"]
fn elk_vast_sjabloon_staat_op_de_kaart_zoals_zijn_streken_zeggen() {
    let mut bank = Bank::nieuw();
    let (mut fout, mut vorige) = (Vec::new(), None::<RgbImage>);
    for (naam, mut stand) in elke_graphic() {
        // Deze proef toetst alleen de 2D-streken op GRIJS, zonder 3D-Kaart eronder bij provinciale Sjablonen.
        stand.camera.standpunt = "A".into();
        let kaart = bank.eindbeeld(&stand);
        let o = bank.opname();
        let nu = Beeldmoment { klok: &o.klok, uitzendtijd: 0.0, maat: MAAT, opbouw: None, glasplaten: PassId(0) };
        let mut laag = Laag::voorbeeld();
        laag.volg(&stand, &stand.zaalprofiel, &o.klok).unwrap();
        let mut deel = teken(&laag, &mut o.middelen.bestanden, &nu);
        let mut avond = crate::avond::Avond::default();
        avond.volg(&stand, gedeeld::Rol::Ether, &o.klok);
        let mut extra = heaven_render::Frame {
            words: deel.streken,
            ..Default::default()
        };
        avond.teken(&mut extra, &mut o.middelen.bestanden.kast, MAAT[0], o.klok.nu(), false);
        deel.streken = extra.words;
        assert!(
            !deel.streken.iter().any(|s| matches!(s, Stroke::Own { .. })),
            "{naam}: het schilderprogramma kent geen waas"
        );
        let mut doek = Doek::effen(MAAT, GRIJS);
        doek.teken(&deel.streken, &o.middelen.bestanden.kast);
        let berekend = doek.beeld();
        let (verschil, plek) = vakverschil(&kaart, &berekend);
        println!("{naam:36} {verschil:5.1} op {plek:?}");
        if verschil > 16.0 {
            fout.push(format!("{naam}: {verschil:.1} op {plek:?}"));
        }
        // de maat moet twee verschillende Graphics uit elkaar houden
        if let Some(vorige) = &vorige {
            assert!(vakverschil(vorige, &berekend).0 > 48.0, "{naam} lijkt op het Sjabloon ervoor");
        }
        vorige = Some(kaart);
    }
    assert!(fout.is_empty(), "{fout:#?}");
}

#[test]
#[ignore = "heeft Vulkan nodig"]
fn een_kleurverloop_heeft_op_elk_punt_de_berekende_kleur() {
    let verloop = Verloop { naar: Kleurkeuze::Stijl(Stijlkleur::Hoofd), naar_dekking: 100, richting: 120, van: 10, tot: 80 };
    let (x0, y0, b, h) = (100, 200, 1600, 600);
    let vlak = vlak_met(100, Some(verloop), 0, None, None);
    let stand = eigen(vec![blok(plek(x0, y0, b, h), vlak, "#102040", Erin::Geen)], Achtergrond::Zaal);
    let blokken = blokken(&stand);
    let Inhoud::Vlak { verloop: Some(v), .. } = &blokken[0].inhoud else { panic!("geen verloop") };
    let beeld = Bank::nieuw().eindbeeld(&stand);
    for (x, y) in [(20, 20), (400, 100), (800, 300), (1000, 450), (1300, 500), (1580, 580)] {
        let k = v.op(v.positie(x as f32 + 0.5, y as f32 + 0.5, b as f32, h as f32));
        let p = *beeld.get_pixel((x0 + x) as u32, (y0 + y) as u32);
        assert!(scheelt(p, [k[0], k[1], k[2]]) <= 2.0, "op {x}, {y}: {p:?}, berekend {k:?}");
    }
}

#[test]
#[ignore = "heeft Vulkan nodig"]
fn tekst_met_trema_en_accent_blijft_scherp_tijdens_het_invliegen() {
    let tekst = Bloksoort::Tekst {
        bron: Tekstbron::Vast("Één reünie: ë é è ï ó".into()),
        letter: Letterkeuze::Stijl(Stijlletter::Tekst),
        grootte: 64,
        uitlijning: Uitlijning::Links,
        een_regel: false,
    };
    let stand = eigen(vec![blok(plek(400, 450, 1200, 120), tekst, "#ffffff", Erin::VanLinks)], Achtergrond::Zaal);
    let mut bank = Bank::nieuw();
    let o = bank.opname();
    o.leeg([0.0, 0.0, 0.0, 1.0]);
    o.volg(&Stand::default()).unwrap();
    o.volg(&stand).unwrap();
    let mut beelden = Vec::new();
    for _ in 0..60 {
        beelden.push(bank.beeld());
        bank.opname().klok.stap(BEELD);
    }
    let helderste = |b: &RgbImage| b.pixels().map(|p| p.0[0]).max().unwrap();
    let links = |b: &RgbImage| b.enumerate_pixels().filter(|(_, _, p)| p.0[0] > 60).map(|(x, ..)| x).min().unwrap();
    let eind = beelden.pop().unwrap();
    let x0 = links(&eind);
    assert!(helderste(&eind) == 255 && x0 >= 400);
    let mut onderweg = 0;
    // zodra de letters helemaal dekken, zijn het de letters van het eindbeeld, een aantal hele pixels verschoven
    for (i, b) in beelden.iter().enumerate().filter(|(_, b)| helderste(b) == 255) {
        let x1 = links(b);
        let grootst = (450..570)
            .flat_map(|y| (0..640).map(move |x| (x, y)))
            .map(|(x, y)| b.get_pixel(x1 + x, y).0[0].abs_diff(eind.get_pixel(x0 + x, y).0[0]))
            .max()
            .unwrap();
        assert!(grootst <= 2, "beeld {i}, vanaf {x1} in plaats van {x0}: {grootst}");
        onderweg += usize::from(x1 != x0);
    }
    assert!(onderweg >= 5, "te weinig beelden onderweg: {onderweg}");
}

#[test]
#[ignore = "heeft Vulkan nodig"]
fn een_kleur_of_een_afbeelding_dekt_het_beeld_af_en_een_doorzichtige_niet() {
    let kaartje = || vec![blok(plek(800, 400, 320, 280), vlak(100), "#00ff00", Erin::Geen)];
    let mut bank = Bank::nieuw();
    let effen = Achtergrond::Kleur { kleur: Kleurkeuze::Eigen("#204060".parse().unwrap()) };
    let beeld = bank.eindbeeld(&eigen(kaartje(), effen));
    for (x, y, wens) in [(5, 5, [0x20, 0x40, 0x60]), (1914, 1074, [0x20, 0x40, 0x60]), (960, 540, [0, 255, 0])] {
        assert_eq!(beeld.get_pixel(x, y).0, wens, "op {x}, {y}");
    }

    // 1200 bij 1200 vult de breedte: boven en onder valt 262,5 pixel van de afbeelding weg
    let foto = RgbaImage::from_fn(1200, 1200, |x, y| match (!(270..930).contains(&y), x < 600) {
        (true, _) => Rgba([255, 0, 255, 255]),
        (_, true) => Rgba([200, 30, 30, 255]),
        _ => Rgba([30, 30, 200, 255]),
    });
    bank.leg("afbeeldingen/vol.png", &foto);
    let beeld = bank.eindbeeld(&eigen(kaartje(), Achtergrond::Afbeelding { bestand: "afbeeldingen/vol.png".into() }));
    for (x, y, wens) in [(20, 40, [200, 30, 30]), (1900, 1040, [30, 30, 200]), (960, 2, [255, 0, 255]), (960, 540, [0, 255, 0])] {
        assert_eq!(beeld.get_pixel(x, y).0, wens, "op {x}, {y}");
    }

    bank.leg("afbeeldingen/half.png", &RgbaImage::from_pixel(64, 36, Rgba([255, 255, 255, 128])));
    let beeld = bank.eindbeeld(&eigen(kaartje(), Achtergrond::Afbeelding { bestand: "afbeeldingen/half.png".into() }));
    let samen = |onder: f32| {
        let a = 128.0 / 255.0;
        1.055 * (((onder + 0.055) / 1.055).powf(2.4) * (1.0 - a) + a).powf(1.0 / 2.4) - 0.055
    };
    let p = *beeld.get_pixel(20, 40);
    assert!(scheelt(p, [samen(GRIJS[0]), samen(GRIJS[1]), samen(GRIJS[2])]) <= 2.0, "door de afbeelding heen: {p:?}");
}

#[test]
#[ignore = "heeft Vulkan nodig"]
fn een_portret_staat_vrij_en_een_logo_houdt_zijn_kleur() {
    let mut p = Proefstand::tweede_kamer();
    p.doe(Opdracht::VulPartijAan {
        partij: "d66".into(),
        aanvulling: serde_json::from_value(serde_json::json!({ "logo": "logos/d66.png" })).unwrap(),
    });
    let mut bank = Bank::nieuw();
    bank.leg("logos/d66.png", &RgbaImage::from_pixel(400, 200, Rgba([255, 0, 255, 255])));
    let portret = RgbaImage::from_fn(480, 600, |x, y| {
        let hoofd = (140..340).contains(&x) && y >= 120;
        Rgba(if hoofd { [255, 0, 200, 255] } else { [250, 250, 250, 255] })
    });
    bank.leg("fotos/open-data/k1", &portret);
    let tel = |b: &RgbImage, k: [u8; 3]| b.pixels().filter(|p| (0..3).all(|i| p.0[i].abs_diff(k[i]) <= 3)).count();

    let persoon = Graphic::Persoonskaart {
        wie: gedeeld::persoonskaart::Wie::Kamerlid { id: "k1".into() },
        regel: String::new(),
        extra: Default::default(),
        gegevens: None,
    };
    let beeld = bank.eindbeeld(&p.toon(persoon));
    let (logo, hoofd, wit) = (tel(&beeld, [255, 0, 255]), tel(&beeld, [255, 0, 200]), tel(&beeld, [250, 250, 250]));
    println!("logo {logo}, portret {hoofd}, wit {wit}");
    assert!(logo > 2000 && hoofd > 10_000 && wit < 500);
}

fn platen(dekking: u8, vervaag_rechts: u8) -> Stand {
    let soort = Bloksoort::Glasplaten { dekking, vervaag_rechts };
    eigen(vec![blok(plek(0, 0, 1920, 1080), soort, "#93a2ee", Erin::Geen)], Achtergrond::Zaal)
}

#[test]
#[ignore = "heeft Vulkan nodig"]
fn glasplaten_vangen_licht_lopen_rechts_weg_en_komen_van_buiten() {
    /// Het grootste verschil met de lege achtergrond in deze kolommen, en hoeveel pixels anders zijn.
    fn anders(b: &RgbImage, van: u32, tot: u32) -> (f32, u32) {
        (van..tot)
            .flat_map(|x| (0..MAAT[1]).map(move |y| (x, y)))
            .map(|(x, y)| scheelt(*b.get_pixel(x, y), [GRIJS[0], GRIJS[1], GRIJS[2]]))
            .fold((0.0, 0), |(meest, aantal), d| (d.max(meest), aantal + u32::from(d > 6.0)))
    }
    let mut bank = Bank::nieuw();
    let vol = bank.eindbeeld(&platen(85, 0));
    let (links, rechts, alles) = (anders(&vol, 0, 960), anders(&vol, 1400, 1920), anders(&vol, 0, 1920));
    println!("vol: links {links:?}, rechts {rechts:?}, alles {alles:?}");
    assert!(links.0 > 60.0 && links.1 > 20_000 && rechts.1 > 10_000);
    assert!(alles.1 < 1_000_000, "tussen de platen blijft de achtergrond zichtbaar");

    let weg = bank.eindbeeld(&platen(85, 45));
    assert!(anders(&weg, 1915, 1920).0 <= 1.5, "aan de rechterrand is er niets meer");
    assert!(anders(&weg, 1400, 1920).1 < rechts.1);
    let zwak = anders(&bank.eindbeeld(&platen(20, 0)), 0, 1920);
    assert!(zwak.0 < alles.0 / 2.0, "minder dekking is zwakker: {zwak:?}");
    drop(bank);

    // in beeld: eerst niets, en daarna wel
    let mut bank = Bank::nieuw();
    bank.opname().volg(&Stand::default()).unwrap();
    bank.opname().volg(&platen(85, 0)).unwrap();
    assert!(anders(&bank.beeld(), 0, 1920).0 <= 1.5);
    bank.opname().klok.stap(BEELD * 20);
    assert!(anders(&bank.beeld(), 0, 1920).0 > 10.0);
}

/// De eis: alle 2D samen onder 1,2 ms op 1920 bij 1080, op de tijdstempels van de videokaart.
#[test]
#[ignore = "meet tijd op de videokaart: alleen zinvol als die verder niets doet"]
fn graphics_met_glasplaten_blijven_onder_1_2_ms() {
    let mut p = Proefstand::tweede_kamer();
    let mut sjabloon = vast_sjabloon("fracties-voor-en-tegen").unwrap();
    // achteraan, zodat verwijzingen tussen de andere Blokken blijven kloppen
    let glas = Bloksoort::Glasplaten { dekking: 85, vervaag_rechts: 45 };
    sjabloon.blokken.push(blok(plek(0, 0, 1920, 1080), glas, "#93a2ee", Erin::Vervagen));
    p.doe(Opdracht::ZetSjabloon { sjabloon });
    let Graphic::UitslagStemming { uitslag } = p.stemming(&["pvv", "ja21"], false) else { panic!("geen uitslag") };
    let stand = p.toon(Graphic::FractiesVoorEnTegen { uitslag });
    let mut bank = Bank::nieuw();
    let o = bank.opname();
    o.volg(&Stand::default()).unwrap();
    o.volg(&stand).unwrap();
    let mut alle = Vec::new();
    for ronde in 1..=3 {
        let mut ms = Vec::new();
        for i in 0..300 {
            let tijden = o.teken().unwrap();
            // de eerste tijden horen nog bij beelden van voor deze ronde
            if i >= 10 {
                ms.extend(tijden.iter().filter(|t| t.name == "words").map(|t| t.ms));
            }
            o.klok.stap(BEELD);
        }
        ms.sort_by(f32::total_cmp);
        let op = |deel: usize| ms[(ms.len() * deel / 100).min(ms.len() - 1)];
        println!("ronde {ronde}: {} beelden, p50 {:.3} p99 {:.3} max {:.3} ms", ms.len(), op(50), op(99), op(100));
        alle.push(op(99));
    }
    assert!(alle.iter().all(|p99| *p99 < 1.2), "{alle:?}");
}

/// Hoe lang een groot beeld de lus die tekent ophoudt; uitpakken en verkleinen gebeurt ernaast.
#[test]
#[ignore = "meet tijd: alleen zinvol zonder ander werk"]
fn een_afbeelding_overnemen_houdt_het_tekenen_nauwelijks_op() {
    let mut bank = Bank::nieuw();
    bank.beeld();
    for (naam, b, h) in [("logo.png", 1024, 512), ("vol.png", 1920, 1080), ("groot.png", 3840, 2160)] {
        bank.leg(naam, &RgbaImage::from_pixel(b, h, Rgba([20, 40, 90, 255])));
        let o = bank.opname();
        o.middelen.bestanden.vraag([naam.to_string()]);
        let mut langste = 0.0f64;
        while !o.middelen.bestanden.beelden.contains_key(naam) {
            let begin = std::time::Instant::now();
            o.teken().unwrap();
            langste = langste.max(begin.elapsed().as_secs_f64() * 1000.0);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        println!("{b} bij {h}: langste beeld {langste:.2} ms");
        assert!(langste < 20.0, "een beeld van de uitzending gemist");
    }
}

/// De gemiddelde helderheid, het gemiddelde verschil tussen buren op een regel, en de gemiddelde kleurigheid.
fn kenmerken(b: &RgbImage) -> [f32; 3] {
    let gemiddeld = |som: f64, n: usize| (som / n as f64) as f32;
    let n = b.pixels().len();
    let licht = b.pixels().map(|p| f64::from(p.0[1])).sum();
    let kleurig = b.pixels().map(|p| f64::from(p.0.iter().max().unwrap() - p.0.iter().min().unwrap())).sum();
    let mut scherp = 0.0;
    for (x, y) in (0..MAAT[1]).flat_map(|y| (1..MAAT[0]).map(move |x| (x, y))) {
        scherp += f64::from(b.get_pixel(x, y).0[1].abs_diff(b.get_pixel(x - 1, y).0[1]));
    }
    [gemiddeld(licht, n), gemiddeld(scherp, n), gemiddeld(kleurig, n)]
}

/// Vier dunne halzen voor het spreekgestoelte in het vaste shot van de Zetelbalk.
/// Meet tijdens het doorrekenen, voordat de uitgang het stilstaande beeld vasthoudt.
#[test]
#[ignore = "Vulkan en UITSLAGAVOND_ZAAL van de Tweede Kamer"]
fn microfoons_blijven_zichtbaar_en_stil_in_de_zetelbalk() {
    use crate::kwaliteit::Kwaliteit;
    use crate::layout2d::proef::gegevens::zetelbalk;

    let zaal = PathBuf::from(std::env::var_os("UITSLAGAVOND_ZAAL").expect("zet UITSLAGAVOND_ZAAL"));
    let stand = Proefstand::tweede_kamer().toon(zetelbalk("tk2025", false));
    let plekken = [(828, 373), (922, 359), (996, 363), (1090, 382)];
    for kwaliteit in [Kwaliteit::Live, Kwaliteit::Opname] {
        let mut bank = Bank::met_kwaliteit(Some(zaal.clone()), kwaliteit);
        let o = bank.opname();
        if o.stoelen() != Some(150) {
            return;
        }
        o.volg(&stand).unwrap();
        let mut vorig = Vec::new();
        let mut sprongen = 0;
        for i in 0..45 {
            o.teken_met_rust(false).unwrap();
            o.klok.stap(BEELD);
            if i < 24 {
                continue;
            }
            let rgba = o.lees().unwrap();
            assert_eq!(rgba.len(), 1920 * 1080 * 4);
            let licht = |x: usize, y: usize| {
                let p = &rgba[(y * 1920 + x) * 4..];
                ((66 * u32::from(p[0]) + 129 * u32::from(p[1]) + 25 * u32::from(p[2]) + 128) / 256) as u8
            };
            let mut nu = Vec::new();
            for (x, y) in plekken {
                for rij in y - 21..y + 19 {
                    nu.extend((x - 6..=x + 6).map(|kolom| licht(kolom, rij)));
                }
                let hals = licht(x, y).min(licht(x + 1, y));
                assert!(licht(x + 4, y).saturating_sub(hals) > 10, "{kwaliteit:?} mist de microfoon bij {x}, {y}");
            }
            sprongen += nu.iter().zip(&vorig).filter(|(a, b)| a.abs_diff(**b) > 20).count();
            vorig = nu;
        }
        println!("{kwaliteit:?} telt {sprongen} sterke helderheidssprongen in 20 beeldparen");
        assert!(sprongen <= 20, "{kwaliteit:?} flikkert");
    }
}

/// Achter Zaal donker is de Zaal onscherp, grijs en donker, en daarna weer zoals hij was.
#[test]
#[ignore = "heeft Vulkan en UITSLAGAVOND_ZAAL nodig"]
fn achter_zaal_donker_wordt_de_zaal_onscherp_grijs_en_donker() {
    let zaal = PathBuf::from(std::env::var_os("UITSLAGAVOND_ZAAL").expect("zet UITSLAGAVOND_ZAAL"));
    let mut bank = Bank::open(Some(zaal));
    let stoelkleuren = Proefstand::tweede_kamer().toon(zetelverdeling("tk2025")).stoelkleuren;
    // een Sjabloon met bijna alleen een achtergrond: de Zaal zelf is te zien
    let mut kaal = |achtergrond| {
        let mut stand = eigen(vec![blok(plek(0, 0, 8, 8), vlak(1), "#000000", Erin::Geen)], achtergrond);
        stand.stoelkleuren = stoelkleuren.clone();
        let o = bank.opname();
        o.volg(&stand).unwrap();
        for _ in 0..100 {
            o.teken().unwrap();
            o.klok.stap(BEELD);
        }
        let k = kenmerken(&bank.beeld());
        println!("helderheid, scherpte, kleurigheid: {k:?}");
        k
    };
    let (gewoon, donker, weer) = (kaal(Achtergrond::Zaal), kaal(Achtergrond::ZaalDonker), kaal(Achtergrond::Zaal));
    for i in 0..3 {
        assert!(donker[i] < 0.2 * gewoon[i], "kenmerk {i}");
        assert!((weer[i] - gewoon[i]).abs() < 0.1 * gewoon[i], "kenmerk {i} komt terug");
    }
}

/// Elk vast Sjabloon als PNG, met een stijlpakket ook in die vormgeving. `UITSLAGAVOND_ALLEEN` kiest er een paar.
#[test]
#[ignore = "maakt bewijsbeelden; heeft Vulkan en UITSLAGAVOND_BEWIJS nodig"]
fn bewijsbeelden() {
    let map = |naam: &str| std::env::var_os(naam).map(PathBuf::from);
    let uit = map("UITSLAGAVOND_BEWIJS").expect("zet UITSLAGAVOND_BEWIJS");
    std::fs::create_dir_all(&uit).unwrap();
    let zaal = map("UITSLAGAVOND_ZAAL");
    let in_zaal = zaal.is_some();
    let mut bank = Bank::open(zaal);
    let pakket = map("UITSLAGAVOND_STIJLPAKKET").map(|m| pakket(&m, &bank.map));
    let alleen = std::env::var("UITSLAGAVOND_ALLEEN").unwrap_or_default();
    bank.opname().volg(&Stand::default()).unwrap();
    for (naam, mut stand) in elke_graphic() {
        if !alleen.is_empty() && !alleen.split(',').any(|a| a == naam) {
            continue;
        }
        if let Some((stijl, sjablonen, logos)) = &pakket {
            let ether = stand.ether.as_mut().unwrap();
            let id = ether.graphic.sjabloon_id().to_string();
            ether.stijl = stijl.clone();
            stand.stijl = stijl.clone();
            ether.sjabloon = sjablonen.iter().find(|s| s.id == id).cloned().or_else(|| vast_sjabloon(&id));
            for partij in &mut stand.cijfers.partijen {
                partij.logo = logos.iter().find(|l| **l == format!("logos/{}.png", partij.sleutel)).cloned();
            }
        }
        let o = bank.opname();
        if o.stoelen().is_some_and(|n| n != stand.zaalprofiel.stoelaantal && !stand.stoelkleuren.is_empty()) {
            println!("{naam} overgeslagen: hoort bij een andere Zaal");
            continue;
        }
        o.volg(&stand).unwrap();
        // de Zaal heeft beelden nodig om tot rust te komen, de Graphics niet
        let (aantal, stap) = if in_zaal { (40, BEELD * 10) } else { (1, BEELD * 1500) };
        for _ in 0..aantal {
            o.klok.stap(stap);
            o.teken().unwrap();
        }
        bank.beeld().save(uit.join(format!("{naam}.png"))).unwrap();
        // hetzelfde in beweging: `renderer-heaven graphic reeks <dit bestand> <bestanden> <uitmap> [zaal]`
        let stappen = vec![Stap { op_s: 0.0, stand: Stand::default() }, Stap { op_s: 0.1, stand }];
        let boek = serde_json::to_vec(&Draaiboek { duur_s: 2.0, stappen }).unwrap();
        std::fs::write(uit.join(format!("{naam}.json")), boek).unwrap();
    }
}

/// De Stijl, de Sjablonen en de logo's van een stijlpakket; zijn bestanden gaan naar `kopie`, zoals de server ze geeft.
fn pakket(map: &Path, kopie: &Path) -> (Stijl, Vec<Sjabloon>, Vec<String>) {
    let lees = |naam: &str| std::fs::read(map.join(naam)).unwrap_or_else(|e| panic!("{naam}: {e}"));
    let mut stijl: Stijl = serde_json::from_slice(&lees("stijl.json")).unwrap();
    let sjablonen: Vec<Sjabloon> = serde_json::from_slice(&lees("sjablonen.json")).unwrap();
    let l = &mut stijl.lettertypes;
    for letter in [&mut l.kop, &mut l.tekst, &mut l.cijfers] {
        let pad = map.join(letter.as_str());
        if pad.is_file() {
            *letter = pad.file_name().unwrap().to_str().unwrap().to_string();
            std::fs::copy(&pad, kopie.join(letter.as_str())).unwrap();
        }
    }
    std::fs::create_dir_all(kopie.join("logos")).unwrap();
    let mut logos = Vec::new();
    for bestand in std::fs::read_dir(map.join("partijlogos")).into_iter().flatten().flatten() {
        let naam = bestand.file_name().into_string().unwrap();
        if naam.ends_with(".png") {
            std::fs::copy(bestand.path(), kopie.join("logos").join(&naam)).unwrap();
            logos.push(format!("logos/{naam}"));
        }
    }
    (stijl, sjablonen, logos)
}

fn heel(fill: Fill) -> Stroke {
    Stroke::Card { rect: Rect::new(Vec2::ZERO, vec2(1920.0, 1080.0)), radii: [0.0; 4], fill, border: None }
}

#[test]
fn alleen_een_dekkend_vlak_over_het_hele_beeld_dekt_af() {
    let dekkend = |id: ImageId| id == ImageId(1);
    let beeld = |id, a| Fill::Image { image: ImageId(id), part: Rect::new(Vec2::ZERO, Vec2::ONE), ink: [1.0, 1.0, 1.0, a] };
    for (fill, wens) in [
        (Fill::Ink([0.1, 0.2, 0.3, 1.0]), true),
        (Fill::Ink([0.0, 0.0, 0.0, 0.88]), false),
        (beeld(1, 1.0), true),
        (beeld(1, 0.5), false),
        (beeld(2, 1.0), false),
    ] {
        assert_eq!(dekt(&heel(fill.clone()), MAAT, dekkend), wens, "{fill:?}");
    }
    let vlak = heel(Fill::Ink([0.0, 0.0, 0.0, 1.0]));
    assert!(!dekt(&vlak, [2560, 1440], dekkend), "op een groter beeld niet");
    let groep = Stroke::Group { place: Place { share: 0.5, ..Default::default() }, strokes: vec![vlak] };
    assert!(!dekt(&groep, MAAT, dekkend), "nog aan het vervagen");
}

/// Dezelfde rekenregel als de engine: de vlek van een punt ver weg, in pixels van het hele beeld.
#[test]
fn de_lens_maakt_elk_shot_even_onscherp() {
    for graden in [5.0f32, 20.0, 60.0, 90.0] {
        for (maat, wens) in [(MAAT, 40.0), ([1280, 720], 40.0 * 2.0 / 3.0)] {
            let hoek = graden.to_radians();
            let lens = overal_onscherp(40.0, hoek, maat);
            let brandpunt = 18.0 / (hoek / 2.0).tan();
            let halve_vlek = brandpunt * brandpunt / (lens.fstop * (lens.focus * 1000.0 - brandpunt)) / 72.0;
            let breed = halve_vlek * maat[0] as f32 / 2.0 * 4.0;
            assert!((breed - wens).abs() < 0.1, "{graden} graden: {breed}");
            assert!(lens.focus < 0.5 && lens.fstop > 0.1, "{lens:?}");
        }
    }
}

#[test]
fn het_studioverloop_ziet_er_als_licht_gemengd_bijna_hetzelfde_uit() {
    let licht = |c: f32| if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) };
    let scherm = |c: f32| if c <= 0.0031308 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 };
    let kleur = 15.0 / 255.0;
    for a in [0.0, 0.07, 0.24, 0.5, 0.72, 0.9, 1.0] {
        let stops = vec![(0.0, [kleur, kleur, kleur, a])];
        let mut s = heel(Fill::Gradient(Gradient { angle: 0.0, stops, mix: Mix::Screen }));
        als_licht(&mut s);
        let Stroke::Card { fill: Fill::Gradient(v), .. } = s else { unreachable!() };
        let nieuw = v.stops[0].1[3];
        assert!((0.0..=1.0).contains(&nieuw));
        for zaal in [0.05, 0.2, 0.35, 0.5, 0.7] {
            let was = zaal * (1.0 - a) + kleur * a;
            let wordt = scherm(licht(zaal) * (1.0 - nieuw) + licht(kleur) * nieuw);
            assert!((was - wordt).abs() < 0.02, "zaal {zaal}, dekking {a}: {was} en {wordt}");
        }
    }
}

#[test]
fn de_shader_leest_glas_zoals_rust_het_schrijft() {
    assert_eq!(size_of::<Glas>(), 16 * 3 + 15 * 64);
}

#[test]
fn een_afgedekte_wereld_verdwijnt_en_een_gewone_graphic_laat_de_zaal_met_rust() {
    let deel = |bedekt| Graphicdeel {
        streken: vec![heel(Fill::Ink([1.0; 4]))],
        wereld: Wereldbeeld { onscherp_px: 40.0, verzadiging: 0.12, stops: -3.5 },
        bedekt,
    };
    let zaal = || Frame { words: vec![heel(Fill::Ink([0.0; 4]))], ..Default::default() };
    let was = zaal().finish;
    let mut frame = zaal();
    deel(true).over(&mut frame);
    assert!(matches!(frame.base, Base::Clear(_)) && frame.words.len() == 1);

    let mut frame = zaal();
    deel(false).over_zaal(&mut frame, MAAT);
    assert!(matches!(frame.base, Base::Trace) && frame.words.len() == 2 && frame.blending == Blending::Light);
    assert!(frame.camera.lens.is_some() && frame.finish.saturation == was.saturation * 0.12);
    assert!((frame.finish.exposure / was.exposure - 0.0884).abs() < 1e-3);

    let klok = Beeldklok::default();
    let stand = Proefstand::tweede_kamer().toon(titelkaart("Wie wint?"));
    let mut laag = Laag::voorbeeld();
    laag.volg(&stand, &stand.zaalprofiel, &klok).unwrap();
    let nu = Beeldmoment { klok: &klok, uitzendtijd: 0.0, maat: MAAT, opbouw: None, glasplaten: PassId(0) };
    let mut frame = zaal();
    teken(&laag, &mut Bestanden::new(std::env::temp_dir(), None), &nu).over_zaal(&mut frame, MAAT);
    assert!(frame.camera.lens.is_none() && frame.finish == was && frame.words.len() > 2);
}

#[test]
#[ignore = "Vulkan, UITSLAGAVOND_ZAAL en UITSLAGAVOND_BEWIJS"]
fn avond_kleurproef() {
    let map = PathBuf::from(std::env::var_os("UITSLAGAVOND_BEWIJS").unwrap());
    std::fs::create_dir_all(&map).unwrap();
    for var in ["UITSLAGAVOND_ZAAL", "UITSLAGAVOND_EK"] {
        let Some(pad) = std::env::var_os(var) else { continue };
        let mut bank = Bank::open(Some(pad.into()));
        let mut s = Stand::default();
        let n = bank.opname().stoelen().unwrap();
        let kleuren = ["#ee0011", "#00ae41", "#0a2cca", "#ff8c17", "#d0d0d0"];
        s.stoelkleuren = (0..n).map(|i| kleuren[i * 5 / n].parse().unwrap()).collect();
        // De opname neemt het profiel uit de gebakken Zaal over. Gebruik daar ook
        // de cameraposities van, zonder de standaardposities van de Tweede Kamer.
        s.standpunten.clear();
        for camera in ["A", "S"] {
            s.camera.standpunt = camera.into();
            for kracht in [0, 50, 100] {
                s.ether_kleurkracht = Some(kracht);
                let o = bank.opname();
                o.volg(&s).unwrap();
                o.klok.stap(BEELD * 200);
                let mut tijden = Vec::new();
                for i in 0..60 {
                    let ms = o.teken_met_rust(false).unwrap().iter().map(|t| t.ms).sum::<f32>();
                    if i >= 10 {
                        tijden.push(ms)
                    }
                    o.klok.stap(BEELD);
                }
                tijden.sort_by(f32::total_cmp);
                println!(
                    "{n} {camera} {kracht}% GPU mediaan {:.2} ms, {} van 50 boven 20 ms",
                    tijden[25],
                    tijden.iter().filter(|v| **v > 20.).count()
                );
                bank.beeld()
                    .save(map.join(format!("leer-{n}-{camera}-{kracht}.png")))
                    .unwrap();
                if kracht == 50 {
                    let o = bank.opname();
                    o.alleen_direct_licht(true);
                    for _ in 0..50 {
                        o.teken().unwrap();
                        o.klok.stap(BEELD)
                    }
                    bank.beeld().save(map.join(format!("direct-{n}-{camera}.png"))).unwrap();
                    bank.opname().alleen_direct_licht(false);
                }
            }
        }
    }
}

#[test]
#[ignore = "Vulkan en UITSLAGAVOND_BEWIJS"]
fn avond_analyses() {
    use gedeeld::avond::{Analysekeuze::*, Broninfo, Onderzoek};
    let map = PathBuf::from(std::env::var_os("UITSLAGAVOND_BEWIJS").unwrap());
    std::fs::create_dir_all(&map).unwrap();
    let mut bank = Bank::nieuw();
    let mut p = Proefstand::tweede_kamer();
    p.stand.avond.onderzoek = Some(Onderzoek {
        van: "2023".into(),
        naar: "2025".into(),
        bron: "Oefencijfers".into(),
        datum: "29 oktober".into(),
        methode: "Enquête".into(),
        eenheid: "kiezers".into(),
        volledig: true,
        stromen: vec![
            ("d66".into(), "vvd".into(), 100),
            ("vvd".into(), "d66".into(), 70),
            ("pvv".into(), "d66".into(), 60),
        ],
        ..Default::default()
    });
    let set = p.stand.cijfers.sets.iter_mut().find(|s| s.id == "tk2025").unwrap();
    set.soort = gedeeld::cijfers::Soort::Exitpoll;
    set.bron = Some("Oefencijfers".into());
    set.info = Some(Broninfo {
        kwantielen: [(
            "d66".into(),
            vec![
                23, 23, 24, 24, 24, 25, 25, 25, 25, 25, 25, 26, 26, 26, 26, 26, 27, 27, 28, 29,
            ],
        )]
        .into(),
        ..Default::default()
    });
    let mut ps = Proefstand::provinciale_staten();
    for (i, s) in ps
        .stand
        .cijfers
        .sets
        .iter_mut()
        .filter(|s| s.onderdeel.is_provincie() && !s.historisch)
        .enumerate()
    {
        s.soort = gedeeld::cijfers::Soort::Uitslag;
        s.info = Some(Broninfo {
            volledig: true,
            ..Default::default()
        });
        s.stemmen = Some([("d66".into(), (i as u64 + 1) * 10000)].into());
        s.bron = Some("Oefencijfers".into());
    }
    let onderzoek=p.stand.avond.onderzoek.as_mut().unwrap();
    onderzoek.assen=Some(("Economische positie".into(),"Culturele positie".into()));
    onderzoek.posities=[("d66".into(),[12,45]),("vvd".into(),[60,-8]),("pvv".into(),[20,-55])].into();
    for keuze in [
        Coalitiekaart{partijen:vec!["d66".into(),"vvd".into(),"pvv".into()]},
        Stromen { partij: "d66".into() },
        Marge {
            set: "tk2025".into(),
            partij: "d66".into(),
        },
        Oppervlak,
        Hoogte,
    ] {
        let naam = match keuze {
            Coalitiekaart { .. } => "coalitie",
            Stromen { .. } => "stromen",
            Marge { .. } => "marge",
            Oppervlak => "oppervlak",
            _ => "hoogte",
        };
        let proef = if matches!(keuze, Oppervlak | Hoogte) {
            &mut ps
        } else {
            &mut p
        };
        let stand = proef.toon(Graphic::Analyse { keuze, beeld: None });
        let beeld = bank.eindbeeld(&stand);
        assert!(beeld.pixels().any(|p| p.0.iter().all(|v| *v > 180)));
        beeld.save(map.join(format!("avond-{naam}.png"))).unwrap();
    }
    let graphic=serde_json::from_value(serde_json::json!({"sjabloon":"Zetelbalk","set":"tk2025"})).unwrap();
    let voor=p.toon(graphic);
    bank.eindbeeld(&voor);
    let set=p.stand.cijfers.sets.iter_mut().find(|s|s.id=="tk2025").unwrap();
    *set.zetels.get_mut("d66").unwrap()+=1;
    *set.zetels.get_mut("vvd").unwrap()-=1;
    set.versie+=1;
    set.info=Some(Broninfo{herkomst:Some(gedeeld::onderdeel::Onderdeel::PV26),..Default::default()});
    p.doe(Opdracht::Corrigeer);
    let o=bank.opname();
    o.volg(&p.stand).unwrap();
    o.klok.stap(BEELD*30);
    let tijdens=bank.beeld();
    tijdens.save(map.join("avond-correctie.png")).unwrap();
    bank.opname().klok.stap(BEELD*300);
    let na=bank.beeld();
    assert_ne!(image::imageops::crop_imm(&tijdens,130,48,1660,76).to_image(),image::imageops::crop_imm(&na,130,48,1660,76).to_image());
    na.save(map.join("avond-na-correctie.png")).unwrap();
}

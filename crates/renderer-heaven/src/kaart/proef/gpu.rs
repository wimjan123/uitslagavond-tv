//! Proeven met echte beelden. Ze hebben een videokaart en de Slang-SDK van de engine nodig, en staan daarom uit:
//!
//!     cargo test --lib -- --ignored --nocapture --test-threads 1 kaart::proef::gpu
//!
//! Met `UITSLAGAVOND_BEWIJS=<map>` slaan ze hun beelden op. De wissel met de echte Zaal heeft ook `UITSLAGAVOND_ZAAL`
//! nodig: een map die `renderer-heaven pak` heeft gemaakt.

use std::path::{Path, PathBuf};

use anyhow::Result;
use gedeeld::kaart::{DIKTE, LIFT, NEDERLAND, naar_kaart};
use gedeeld::videowand::Wandstand;
use heaven_asset::Blending;
use heaven_gpu::Gpu;
use heaven_render::{Base, Fill, Frame, ImageId, Quality, Rect, RenderConfig, Renderer, Settle, Stroke};
use image::RgbImage;

use super::super::{Kaartmiddelen, eindkleur};
use super::*;
use crate::layout2d::{Beelden, Moment};
use crate::videowand::Videowand;

const MAAT: [u32; 2] = [1920, 1080];

struct Scherm {
    gpu: Gpu,
    r: Renderer,
    m: Kaartmiddelen,
    doek: ImageId,
    letters: Letterkast,
    /// Hoeveel geheugen er in gebruik was zonder de Kaart, in bytes.
    zonder: u64,
}

impl Scherm {
    fn open() -> Result<Self> {
        let mut gpu = Gpu::new(None)?;
        let letters = Letterkast::ingebouwd();
        let config = RenderConfig::new(MAAT, Settle::Own(Quality::Quality))
            .with_fonts(letters.fonts().clone())
            .with_extra_shaders(Path::new(env!("CARGO_MANIFEST_DIR")).join("shaders"));
        let mut r = Renderer::with_config(&mut gpu, config)?;
        r.draw(&mut gpu, &Frame { base: Base::Clear(ONDER), ..Default::default() })?;
        let zonder = gpu.memory();
        let m = Kaartmiddelen::laad(&mut r, &gpu)?;
        let doek = r.canvas(&gpu, MAAT)?;
        Ok(Self { gpu, r, m, doek, letters, zonder })
    }

    fn beeld(&mut self, frame: &Frame, naam: &str) -> Result<RgbImage> {
        self.r.draw(&mut self.gpu, frame)?;
        let b = als_beeld(self.r.read(&mut self.gpu)?);
        bewaar(&b, naam);
        Ok(b)
    }

    /// De Kaart van de proef over een egale kleur.
    fn frame(&mut self, p: &Proef, onscherp_px: f32) -> Frame {
        let mut f = Frame { base: Base::Clear(ONDER), blending: Blending::Light, ..Default::default() };
        p.kaart.teken(&self.m, &mut self.letters, MAAT, onscherp_px).zet_in(&mut f, self.doek);
        f
    }

    fn toon(&mut self, p: &Proef, naam: &str) -> Result<RgbImage> {
        let f = self.frame(p, 0.0);
        self.beeld(&f, naam)
    }

    fn sluit(self) -> Result<()> {
        self.gpu.idle();
        self.r.close(&self.gpu);
        self.gpu.mistake()
    }
}

const ONDER: [f32; 4] = [0.1, 0.1, 0.1, 1.0];

fn als_beeld(rgba: Vec<u8>) -> RgbImage {
    let b = image::RgbaImage::from_raw(MAAT[0], MAAT[1], rgba).expect("een heel beeld");
    image::DynamicImage::ImageRgba8(b).to_rgb8()
}

fn bewaar(b: &RgbImage, naam: &str) {
    if let Some(m) = std::env::var_os("UITSLAGAVOND_BEWIJS").map(PathBuf::from) {
        std::fs::create_dir_all(&m).unwrap();
        b.save(m.join(naam)).unwrap();
    }
}

/// De pixel waar een punt van de Kaart in beeld komt.
fn pixel(p: &Proef, [x, z]: [f32; 2], y: f32) -> [u32; 2] {
    let [nx, ny] = p.punt.stand.in_beeld([x, y, z]).expect("voor de camera");
    [((nx + 1.0) * 960.0) as u32, ((1.0 - ny) * 540.0) as u32]
}

fn labelpunt(p: &Proef, q: Onderdeel, y: f32) -> [u32; 2] {
    pixel(p, naar_kaart(land::indeling().provincies.iter().find(|k| k.code == q).unwrap().labelpunt), y)
}

/// De gemiddelde kleur in een vakje van 7 bij 7 pixels.
fn kleur_bij(b: &RgbImage, [x, y]: [u32; 2]) -> [f32; 3] {
    let mut som = [0.0; 3];
    for (dx, dy) in (0..49).map(|i| (i % 7, i / 7)) {
        let p = b.get_pixel(x + dx - 3, y + dy - 3);
        (0..3).for_each(|i| som[i] += f32::from(p[i]) / 49.0);
    }
    som
}

fn hex(k: &str) -> [f32; 3] {
    let k: gedeeld::Kleur = k.parse().unwrap();
    [k.r, k.g, k.b].map(f32::from)
}

fn naar_scherm(k: glam::Vec3) -> [f32; 3] {
    k.to_array().map(|c| 255.0 * if c <= 0.0031308 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 })
}

fn verschil(a: [f32; 3], b: [f32; 3]) -> f32 {
    (0..3).map(|i| (a[i] - b[i]).abs()).fold(0.0, f32::max)
}

/// Hoeveel pixels in een vak dicht bij deze kleur liggen.
fn pixels_als(b: &RgbImage, (x0, y0, breed, hoog): (u32, u32, u32, u32), kleur: [f32; 3], marge: f32) -> usize {
    let punten = (y0..y0 + hoog).flat_map(|y| (x0..x0 + breed).map(move |x| (x, y)));
    punten.filter(|(x, y)| verschil(b.get_pixel(*x, *y).0.map(f32::from), kleur) <= marge).count()
}

fn zonder_tekst(modus: Kaartmodus) -> Stand {
    ps_stand(Kaartbeeld { labels: false, legenda: false, ..in_modus(modus, None) })
}

#[test]
#[ignore = "heeft een videokaart nodig"]
fn de_kaart_komt_precies_in_de_partijkleuren_op_de_verlichte_zee() -> Result<()> {
    let mut s = Scherm::open()?;
    let mut p = Proef::ether(&zonder_tekst(Kaartmodus::GrootstePartij), NEDERLAND);
    let b = s.toon(&p, "kaart-nederland-totaal.png")?;
    let zee = hex("#0f2740");
    assert!(verschil(kleur_bij(&b, [1000, 1060]), zee) < 4.0, "zee onderin: {:?}", kleur_bij(&b, [1000, 1060]));
    assert!(kleur_bij(&b, [300, 400])[2] > zee[2] + 20.0, "licht op de Noordzee");
    for (q, kleur) in [(Onderdeel::PV20, BBB), (Onderdeel::PV25, BBB), (Onderdeel::PV27, VVD), (Onderdeel::PV26, GL)] {
        let k = kleur_bij(&b, labelpunt(&p, q, DIKTE));
        assert!(verschil(k, hex(kleur)) < 1.0, "{q:?}: {k:?} tegen {kleur}");
    }
    let limburg = kleur_bij(&b, labelpunt(&p, Onderdeel::PV31, DIKTE));
    assert!(verschil(limburg, naar_scherm(eindkleur(None, false, &Default::default()))) < 1.0, "Limburg {limburg:?}");
    let licht = |p: &&image::Rgb<u8>| {
        let (min, max) = (p.0.iter().min().unwrap(), p.0.iter().max().unwrap());
        *min > 140 && max - min < 30
    };
    let rand = b.pixels().filter(licht).count();
    assert!(rand > 3000, "de lichte rand om elke Provincie: {rand} pixels");

    // de achtergrond beweegt op de uitzendtijd, ook bij een stilstaande camera
    p.klok.stap(BEELD);
    let m = Kaartmoment { klok: &p.klok, uitzendtijd: 4.0, punt: p.punt, wissel: Default::default() };
    p.kaart.stap(&m);
    let later = s.toon(&p, "kaart-later.png")?;
    let anders = (300..700).step_by(10).map(|x| verschil(kleur_bij(&b, [x, 400]), kleur_bij(&later, [x, 400])));
    assert!(anders.fold(0.0, f32::max) > 1.5);

    // ingezoomd: Utrecht per gemeente, 7 km hoger, en de rest gedimd
    let p = Proef::ether(&zonder_tekst(Kaartmodus::GrootstePartij), "kaart-PV26");
    let b = s.toon(&p, "kaart-provincie-utrecht.png")?;
    for (rd, kleur) in [([136_000.0, 456_000.0], GL), ([155_000.0, 463_000.0], VVD)] {
        let k = kleur_bij(&b, pixel(&p, naar_kaart(rd), DIKTE + LIFT));
        assert!(verschil(k, hex(kleur)) < 6.0, "{rd:?}: {k:?} tegen {kleur}");
    }
    let gelderland = kleur_bij(&b, labelpunt(&p, Onderdeel::PV25, DIKTE));
    let gedimd = naar_scherm(eindkleur(None, true, &Default::default()));
    assert!(verschil(gelderland, gedimd) < 4.0, "Gelderland {gelderland:?} tegen {gedimd:?}");
    s.sluit()
}

#[test]
#[ignore = "heeft een videokaart nodig"]
fn alle_teksten_en_kleurmodi_in_beeld() -> Result<()> {
    let mut s = Scherm::open()?;
    for (modus, naam) in Kaartmodus::ALLE.into_iter().zip(["grootste", "sterkte", "winst", "binnen"]) {
        let stand = ps_stand(in_modus(modus, modus.met_partij().then_some("gl")));
        for (letter, waar) in [(NEDERLAND, "nederland"), ("kaart-PV26", "utrecht")] {
            s.toon(&Proef::ether(&stand, letter), &format!("kaartmodus-{naam}-{waar}.png"))?;
        }
    }
    let mut p = Proef::ether(&kaart::repetitie(), "kaart-PV28");
    p.stappen(1);
    let b = s.toon(&p, "repetitie-zuid-holland.png")?;
    let t = p.tekst();
    assert!(t.stoelen > 40);
    // de namen van de Partijen staan er: bijna witte pixels onder het label
    assert!(pixels_als(&b, (300, 830, 1320, 80), [255.0; 3], 40.0) > 500);
    let mut p = Proef::ether(&kaart::repetitie(), NEDERLAND);
    p.stappen(1);
    s.toon(&p, "repetitie-nederland.png")?;
    s.sluit()
}

#[test]
#[ignore = "heeft een videokaart nodig"]
fn de_overvloeier_springt_nergens_en_zaal_donker_maakt_de_kaart_onscherp() -> Result<()> {
    let mut s = Scherm::open()?;
    let p = Proef::ether(&zonder_tekst(Kaartmodus::GrootstePartij), NEDERLAND);
    let direct = s.toon(&p, "overgang-direct.png")?;
    // hetzelfde beeld via het doek is op de pixel gelijk: aan het eind van de overvloeier springt er niets
    let heel = Rect::new(glam::Vec2::ZERO, glam::vec2(1920.0, 1080.0));
    let mut f = s.frame(&p, 0.0);
    let Base::Unlit(scene) = std::mem::replace(&mut f.base, Base::Clear(ONDER)) else { panic!("geen losse scène") };
    f.canvases.push(heaven_render::Canvas { image: s.doek, strokes: vec![] });
    f.canvas_scenes.insert(s.doek, scene);
    f.words.push(Stroke::Card { rect: heel, radii: [0.0; 4], fill: Fill::image(s.doek), border: None });
    let via_doek = s.beeld(&f, "overgang-via-doek.png")?;
    let grootste = direct.iter().zip(via_doek.iter()).map(|(a, b)| a.abs_diff(*b)).max().unwrap();
    assert!(grootste <= 1, "het doek verschilt {grootste}");

    // onscherp: even licht als geheel, maar zonder scherpe randen
    let f = s.frame(&p, 40.0);
    let vaag = s.beeld(&f, "kaart-onscherp.png")?;
    let gemiddeld = |b: &RgbImage| b.iter().map(|&c| f32::from(c)).sum::<f32>() / b.len() as f32;
    assert!((gemiddeld(&vaag) - gemiddeld(&direct)).abs() < 3.0);
    let scherpte = |b: &RgbImage| {
        let rij = |y| (1..1920).map(move |x| (x, y));
        let stap = |(x, y)| verschil(b.get_pixel(x, y).0.map(f32::from), b.get_pixel(x - 1, y).0.map(f32::from));
        (300..800).step_by(20).flat_map(rij).map(stap).fold(0.0, f32::max)
    };
    let (a, b) = (scherpte(&direct), scherpte(&vaag));
    assert!(b < 14.0 && a > 80.0, "de grootste stap tussen twee pixels: scherp {a}, onscherp {b}");
    s.sluit()
}

#[test]
#[ignore = "heeft een videokaart nodig"]
fn de_videowand_toont_de_kaart_de_zetelbalk_en_de_meerderheid() -> Result<()> {
    let mut s = Scherm::open()?;
    let (mut stand, mut nr) = (utrecht_stand(), 10);
    provincie::zet_kamers(&mut stand, &mut nr);
    let mut wand = Videowand::default();
    let mut klok = Beeldklok::default();
    let beelden = Beelden::new();
    let mut bekijk = |s: &mut Scherm, stand: &Stand, letter: &str, naam: &str| -> Result<RgbImage> {
        wand.volg(stand, &standaard(), &klok);
        for _ in 0..150 {
            klok.stap(BEELD);
            wand.stap(&Kaartmoment { klok: &klok, uitzendtijd: 0.0, punt: kaartpunt(letter, 0), wissel: Default::default() });
        }
        let moment = Moment { klok: &klok, uitzendtijd: 0.0, breedte: 1920, beelden: &beelden, glasplaten: None, opbouw: None };
        let mut f = Frame { blending: Blending::Light, ..Default::default() };
        wand.zet_in(&mut f, &s.m, &mut s.letters, &moment, MAAT, s.doek);
        s.beeld(&f, naam)
    };
    let nl = bekijk(&mut s, &stand, NEDERLAND, "videowand-kaart-nederland.png")?;
    assert!(pixels_als(&nl, (0, 0, 1920, 1080), hex(GLPVDA), 4.0) > 1500, "Utrecht kleurt naar GL-PvdA");
    doe(&mut stand, &mut nr, Opdracht::TikVideowandProvincie { provincie: Some(Onderdeel::PV26) });
    let ut = bekijk(&mut s, &stand, "kaart-PV26", "videowand-kaart-utrecht.png")?;
    assert!(pixels_als(&ut, (96, 838, 1728, 52), hex(GLPVDA), 18.0) > 3000, "GL-PvdA vooraan in de zetelbalk");
    assert!(pixels_als(&ut, (0, 0, 1920, 640), hex(GLPVDA), 18.0) > 20_000, "Utrecht groot in beeld");
    doe(&mut stand, &mut nr, Opdracht::ZetVideowandStand { stand: Wandstand::Meerderheid });
    doe(&mut stand, &mut nr, Opdracht::TikVideowandPartij { partij: "glpvda".into() });
    let m = bekijk(&mut s, &stand, NEDERLAND, "videowand-meerderheid.png")?;
    let accent = stand.stijl.kleuren.accent;
    let v = crate::videowand::tegel(0);
    let rand = (v.x as u32, v.y as u32, v.b as u32, 4);
    assert!(pixels_als(&m, rand, [accent.r, accent.g, accent.b].map(f32::from), 4.0) > 1000, "accentrand om GL-PvdA");
    doe(&mut stand, &mut nr, Opdracht::VergrendelVideowand { aan: true });
    bekijk(&mut s, &stand, NEDERLAND, "videowand-vergrendeld.png")?;
    s.sluit()
}

/// Het hele rondje op uitzendtempo: de tijd op de videokaart volgens de engine zelf, en het extra geheugen. Met
/// `UITSLAGAVOND_KAARTRIT` slaat hij elk vierde beeld op.
#[test]
#[ignore = "heeft een videokaart nodig"]
fn een_rit_blijft_binnen_de_tijd_en_het_geheugen() -> Result<()> {
    let mut s = Scherm::open()?;
    let uit = std::env::var_os("UITSLAGAVOND_KAARTRIT").map(PathBuf::from);
    let stand = kaart::repetitie();
    let (nl, ut) = (kaartpunt(NEDERLAND, 0), kaartpunt("kaart-PV26", 0));
    let mut p = Proef::nieuw(Rol::Ether, &stand, nl);
    let (mut gpu_ms, mut cpu_ms) = (Vec::new(), Vec::new());
    for i in 250..770 {
        let begin = std::time::Instant::now();
        p.camera(kaart::rit(i, nl, ut));
        p.stappen(1);
        // de laatste beelden via het doek, zoals bij een overvloeier
        let f = s.frame(&p, if i >= 750 { 40.0 } else { 0.0 });
        cpu_ms.push(begin.elapsed().as_secs_f32() * 1000.0);
        let (_, tijden) = s.r.draw(&mut s.gpu, &f)?;
        if i >= 260 {
            gpu_ms.push(tijden.iter().map(|t| t.ms).sum::<f32>());
        }
        if let Some(map) = uit.as_ref().filter(|_| i % 4 == 0) {
            std::fs::create_dir_all(map)?;
            als_beeld(s.r.read(&mut s.gpu)?).save(map.join(format!("{i:04}.png")))?;
        }
    }
    let deel = |v: &mut Vec<f32>, d: f32| {
        v.sort_by(f32::total_cmp);
        v[((v.len() - 1) as f32 * d) as usize]
    };
    let doek = gpu_ms.split_off(490);
    println!(
        "videokaart: p50 {:.2} p99 {:.2} max {:.2} ms",
        deel(&mut gpu_ms, 0.5),
        deel(&mut gpu_ms, 0.99),
        deel(&mut gpu_ms, 1.0)
    );
    println!("via het doek, onscherp: hoogste {:.2} ms", deel(&mut doek.clone(), 1.0));
    println!("processor: p50 {:.2} p99 {:.2} ms", deel(&mut cpu_ms, 0.5), deel(&mut cpu_ms, 0.99));
    for (naam, _, bytes) in s.gpu.holds().into_iter().filter(|h| h.2 > 500_000) {
        println!("{naam}: {:.1} MB", bytes as f64 / 1e6);
    }
    let extra = (s.gpu.memory() as f64 - s.zonder as f64) / 1e6;
    println!("extra geheugen: {extra:.1} MB");
    assert!(deel(&mut gpu_ms, 0.99) < 3.0, "te traag");
    assert!(extra < 80.0, "te veel geheugen: {extra:.1} MB");
    s.sluit()
}

/// De wissel met de echte Zaal in dezelfde uitgang: halverwege staan ze allebei half in beeld, en daarna is alleen de Kaart
/// er nog.
#[test]
#[ignore = "heeft een videokaart en een map met een Zaal nodig (UITSLAGAVOND_ZAAL)"]
fn de_echte_zaal_vloeit_over_in_de_kaart() -> Result<()> {
    let map = std::env::var_os("UITSLAGAVOND_ZAAL").expect("zet UITSLAGAVOND_ZAAL");
    let (mut uit, zaal) = crate::app::Uitgang::open(Path::new(&map), MAAT, Settle::Own(Quality::Quality))?;
    let mut stand = zonder_tekst(Kaartmodus::GrootstePartij);
    stand.zaalprofiel = zaal.profiel.clone();
    let a = Camerapunt { stand: zaal.profiel.standpunt("A").unwrap().stand, ..zaalpunt(0) };
    let mut p = Proef::nieuw(Rol::Ether, &stand, a);
    let mut volging = crate::zaal::Volging::default();
    volging.volg(&zaal.profiel, &stand, Rol::Ether, &p.klok);
    let voor = uit.geheugen();
    let (r, gpu) = uit.middelen();
    r.wear_fonts(p.letters.fonts().clone());
    let m = Kaartmiddelen::laad(r, gpu)?;
    let doek = r.canvas(gpu, MAAT)?;
    let mut opname = |p: &mut Proef, uit: &mut crate::app::Uitgang, naam: &str| -> Result<RgbImage> {
        let mut b = volging.beeld(&zaal, a, MAAT, &p.klok);
        b.frame.blending = Blending::Light;
        p.kaart.teken(&m, &mut p.letters, MAAT, 0.0).zet_in(&mut b.frame, doek);
        if matches!(b.frame.base, Base::Unlit(_)) {
            uit.ander_beeld(&b.frame)?;
        } else {
            uit.teken(&mut b, false)?;
        }
        let beeld = als_beeld(uit.lees()?);
        bewaar(&beeld, naam);
        Ok(beeld)
    };
    for _ in 0..12 {
        opname(&mut p, &mut uit, "zaal.png")?;
    }
    let zaalbeeld = opname(&mut p, &mut uit, "zaal.png")?;
    stand.camera.standpunt = NEDERLAND.into();
    stand.camera.overvloei_sinds += 1;
    stand.camera.overvloei_nu_ms = Some(land::WERELDWISSEL_OVERVLOEI_MS);
    p.volg(&stand);
    p.camera(kaartpunt(NEDERLAND, 1));
    p.stappen(20);
    let half = opname(&mut p, &mut uit, "zaal-half-kaart.png")?;
    p.stappen(80);
    let kaartbeeld = opname(&mut p, &mut uit, "zaal-weg.png")?;
    println!("extra geheugen naast de Zaal: {:.1} MB", (uit.geheugen() as f64 - voor as f64) / 1e6);
    let plek = labelpunt(&p, Onderdeel::PV26, DIKTE);
    let [z, h, k] = [&zaalbeeld, &half, &kaartbeeld].map(|b| kleur_bij(b, plek)[0]);
    assert!((k - hex(GL)[0]).abs() < 1.0, "daarna voluit: {k}");
    // gemengd als licht: de helft van allebei
    let licht = |c: f32| if c <= 10.3 { c / 255.0 / 12.92 } else { ((c / 255.0 + 0.055) / 1.055).powf(2.4) };
    let samen = (licht(z) + licht(k)) / 2.0;
    assert!((licht(h) - samen).abs() < 0.03, "halverwege {h}, met de Zaal {z} en de Kaart {k}");
    uit.wacht();
    uit.sluit();
    Ok(())
}

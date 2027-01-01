//! Beeldproef en meting van de studio, op een vaste beeldklok van 50 Hz en zonder venster.
//!
//! ```text
//! studio zetellijn PAKKET CIJFERS UITMAP CAMERA...  alle provincies en de Eerste Kamer
//! studio zetellijn PAKKET CIJFERS UITMAP provincies PODIUM TERUG  Statenzetels per provincie
//! studio zetellijn PAKKET CIJFERS UITMAP provincie NAAM PODIUM TERUG  één provincie
//! studio zetellijn PAKKET CIJFERS UITMAP landelijk PODIUM TERUG  zetels Eerste Kamer en kabinet
//! studio stil   PAKKET CIJFERS UITMAP [CAMERA...]   elk AR-beeld op elke camera (het nummer uit het pakket)
//! studio vlucht PAKKET CIJFERS UITMAP CAMERA BEELD  het land naar de Kaart en terug, elke 100 ms een beeld
//! studio camera PAKKET CIJFERS UITMAP CAMERA        300 videobeelden van een Bewegende camera, op ware snelheid
//! ```
//!
//! CIJFERS is een map met json-bestanden, zoals `cijfers/repetitie-ps-2027`. Met UITSLAGAVOND_STIJL komt de Stijl met de
//! partijlogo's uit een stijlpakket.
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail, ensure};
use gedeeld::ar::{Arbeeld, Studio, camerasleutel, studiosleutel};
use gedeeld::camera::Camerapunt;
use gedeeld::kaart::Wereld;
use gedeeld::onderdeel::Onderdeel;
use gedeeld::{GenummerdeStand, Herkomst, Opdracht, Rol, Stand, Uitzendmodus};
use glam::vec2;
use heaven_asset::{App, Blending};
use heaven_gpu::Gpu;
use heaven_render::{Base, Frame, ImageId, Quality, Renderer, Settle};
use renderer::app::instelling;
use renderer::ar::{Ar, Bron, Studiomoment, Uitzicht};
use renderer::kaart::{Kaart, Kaartmiddelen, Kaartmoment, Overvloei};
use renderer::klok::Beeldklok;
use renderer::layout2d::{Beeld, Beelden, Bestand, Letterkast, lees_bestand};

const MAAT: [u32; 2] = [1920, 1080];
const BEELD: Duration = Duration::from_millis(20);

struct Proef {
    gpu: Gpu,
    r: Renderer,
    ar: Ar,
    middelen: Kaartmiddelen,
    kaart: Kaart,
    letters: Letterkast,
    beelden: Beelden,
    stand: GenummerdeStand,
    klok: Beeldklok,
    overvloei: Overvloei,
    gevolgd: Option<u64>,
    /// Het Standpunt dat klaarstaat.
    volgende: Option<String>,
    doeken: [ImageId; 2],
    snede: u32,
    tijden: BTreeMap<&'static str, Vec<f32>>,
}

impl Proef {
    fn open(pakket: &Path, cijfers: &Path) -> Result<Self> {
        let mut gpu = Gpu::new(None)?;
        let mut r = Renderer::with_config(&mut gpu, instelling(MAAT, Settle::Own(Quality::Quality)))?;
        let mut letters = Letterkast::ingebouwd();
        let mut beelden = Beelden::new();
        let mut stand = Stand::default();
        let mut p = GenummerdeStand { volgnummer: 0, stand: Stand::default() };
        doe(&mut p, &mut stand, Opdracht::ZetUitzendmodus { modus: Uitzendmodus::ProvincialeStaten })?;
        stand.gebruik_studio(Some(Studio::laad(pakket).map_err(anyhow::Error::msg)?));
        for naam in ["00-historie.json", "10-partijen.json", "15-stemwaarden.json", "04-00-volledig/20-stand.json"] {
            let tekst = fs::read_to_string(cijfers.join(naam)).with_context(|| naam.to_string())?;
            stand.cijfers.lees_invoer("proef.json", "20:00", &serde_json::from_str(&tekst)?);
        }
        stand.herbereken_doorrekening(1);
        doe(&mut p, &mut stand, Opdracht::ZetKabinet { partijen: ["vvd", "cda", "d66"].map(String::from).to_vec() })?;
        if let Some(stijl) = std::env::var_os("UITSLAGAVOND_STIJL").map(PathBuf::from) {
            stand.stijl = serde_json::from_str(&fs::read_to_string(stijl.join("stijl.json"))?)?;
            for partij in &mut stand.cijfers.partijen {
                let Ok(inhoud) = fs::read(stijl.join("partijlogos").join(format!("{}.png", partij.sleutel))) else { continue };
                let naam = format!("logos/{}", partij.sleutel);
                if let Bestand::Beeld(b) = lees_bestand(&naam, inhoud)? {
                    let maat = vec2(b.size()[0] as f32, b.size()[1] as f32);
                    beelden.insert(naam.clone(), Beeld { id: r.image(&gpu, &b)?, maat });
                    partij.logo = Some(naam);
                }
            }
            for naam in [&stand.stijl.lettertypes.kop, &stand.stijl.lettertypes.tekst, &stand.stijl.lettertypes.cijfers] {
                if let Ok(inhoud) = fs::read(stijl.join(naam)) {
                    letters.leg_erbij(naam, inhoud)?;
                }
            }
        }
        r.wear_fonts(letters.fonts().clone());
        p.stand = stand;
        let middelen = Kaartmiddelen::laad(&mut r, &gpu)?;
        let ar = Ar::open(&mut r, &gpu, Some(pakket), middelen.land)?;
        let doeken = [r.canvas(&gpu, MAAT)?, r.canvas(&gpu, MAAT)?];
        Ok(Self {
            gpu,
            r,
            ar,
            middelen,
            kaart: Kaart::nieuw(Rol::Ether),
            letters,
            beelden,
            stand: p,
            klok: Beeldklok::default(),
            overvloei: Overvloei::default(),
            gevolgd: None,
            volgende: None,
            doeken,
            snede: 0,
            tijden: BTreeMap::new(),
        })
    }

    fn doe(&mut self, o: Opdracht) -> Result<()> {
        let mut stand = std::mem::take(&mut self.stand.stand);
        let uit = doe(&mut self.stand, &mut stand, o);
        self.stand.stand = stand;
        uit
    }

    fn punt(&self, letter: &str) -> Result<Camerapunt> {
        let s = self.stand.stand.standpunt(letter).with_context(|| format!("geen Standpunt {letter}"))?;
        let feed = gedeeld::ar::camera_van_sleutel(letter);
        Ok(Camerapunt { stand: s.stand, snede: self.snede, wereld: s.wereld, provincie: s.provincie, feed })
    }

    /// Eén beeld verder, met onder de studio de Kaart.
    fn beeld(&mut self, stap: Duration) -> Result<()> {
        self.klok.stap(stap);
        let punt = self.punt(&self.stand.stand.camera.standpunt.clone())?;
        let wissel = self.overvloei.nu(&self.klok);
        if self.gevolgd.replace(self.stand.volgnummer) != Some(self.stand.volgnummer) {
            self.kaart.volg(&self.stand.stand, &self.stand.stand.zaalprofiel);
        }
        self.kaart.stap(&Kaartmoment { klok: &self.klok, uitzendtijd: 0.0, punt, wissel });
        let mut frame = Frame { base: Base::Clear([0.0, 0.0, 0.0, 1.0]), blending: Blending::Light, ..Default::default() };
        self.kaart.teken(&self.middelen, &mut self.letters, MAAT, 0.0).zet_in(&mut frame, Some(self.doeken[0]));
        let dekking = wissel.dekking(Wereld::Studio, punt.wereld == Wereld::Studio);
        let uitzicht = Uitzicht { bron: Bron::Ether, punt, te_zien: dekking > 0.0, sprong: wissel.sprong(), maat: MAAT };
        let volgende = self.volgende.as_ref().map(|l| self.punt(l)).transpose()?;
        let moment = Studiomoment { stand: &self.stand, klok: &self.klok, beelden: &self.beelden, volgende };
        let studio = self.ar.teken(&mut self.r, &self.gpu, &mut self.letters, &moment, &[uitzicht])?.pop().flatten();
        if let Some(s) = studio {
            s.zet_in(&mut frame, Some(self.doeken[1]), dekking);
        }
        let (_, tijden) = self.r.draw(&mut self.gpu, &frame)?;
        for t in tijden {
            self.tijden.entry(t.name).or_default().push(t.ms);
        }
        Ok(())
    }

    fn bewaar(&mut self, pad: PathBuf) -> Result<()> {
        let rgba = self.r.read(&mut self.gpu)?;
        Ok(image::save_buffer(pad, &rgba, MAAT[0], MAAT[1], image::ColorType::Rgba8)?)
    }

    /// Wacht tot het pakket ingelezen is, en tot het beeld van deze camera er staat.
    fn wacht_op_pakket(&mut self) -> Result<()> {
        let begin = Instant::now();
        while !self.ar.geladen() {
            ensure!(begin.elapsed() < Duration::from_secs(20), "het Studiopakket komt niet binnen");
            self.beeld(BEELD)?;
            std::thread::sleep(BEELD);
        }
        Ok(())
    }

    fn toon(&mut self, ar: Arbeeld, camera: &str) -> Result<()> {
        self.doe(Opdracht::ZetArKlaar { ar, standpunt: Some(camera.into()) })?;
        self.doe(Opdracht::Toon { versie: None })?;
        self.snede += 1;
        Ok(())
    }

    /// Kaarttijd van de engine zelf, in milliseconden: per onderdeel de mediaan en het hoogste.
    fn meld_tijden(&mut self, naam: &str) {
        for (deel, mut ms) in std::mem::take(&mut self.tijden) {
            ms.sort_by(f32::total_cmp);
            println!("{naam}: {deel} p50 {:.2} ms, hoogste {:.2} ms ({} beelden)", ms[ms.len() / 2], ms[ms.len() - 1], ms.len());
        }
        println!("{naam}: {} MiB op de kaart", self.gpu.memory() >> 20);
    }
}

fn doe(p: &mut GenummerdeStand, stand: &mut Stand, o: Opdracht) -> Result<()> {
    p.volgnummer += 1;
    let h = Herkomst { door: "Proef", volgnummer: p.volgnummer, tijd_ms: 0 };
    stand.voer_uit(&o, &h).map(|_| ()).map_err(|e| anyhow::anyhow!("{o:?}: {e}"))
}

fn arbeelden() -> [(&'static str, Arbeeld); 11] {
    let vvd = || String::from("vvd");
    let provincie = Onderdeel::PV27;
    [
        ("nederland", Arbeeld::Nederland),
        ("provincie", Arbeeld::Provincie { provincie }),
        ("verschil", Arbeeld::ProvincieVerschil { provincie }),
        ("sterkte", Arbeeld::Partijsterkte { partij: vvd() }),
        ("partijverschil", Arbeeld::Partijverschil { partij: vvd() }),
        ("binnen", Arbeeld::Binnen),
        ("zaal", Arbeeld::EersteKamerZaal),
        ("staven", Arbeeld::EersteKamerStaven),
        ("kabinet", Arbeeld::Kabinet),
        ("kabinet-met", Arbeeld::KabinetMet { partij: "pro".into() }),
        ("leeg", Arbeeld::Leeg),
    ]
}

fn beeld_van(naam: &str) -> Result<Arbeeld> {
    arbeelden().into_iter().find(|b| b.0 == naam).map(|b| b.1).with_context(|| format!("geen AR-beeld {naam}"))
}

fn stil(p: &mut Proef, uit: &Path, cameras: &[String]) -> Result<()> {
    let nummers: Vec<u16> = if cameras.is_empty() {
        p.stand.stand.studio.iter().flat_map(|s| s.standen.iter().map(|s| s.nummer)).collect()
    } else {
        cameras.iter().map(|c| c.parse().context("een cameranummer")).collect::<Result<_>>()?
    };
    for nummer in nummers {
        for (naam, ar) in arbeelden() {
            p.toon(ar, &studiosleutel(nummer))?;
            for _ in 0..16 {
                p.beeld(Duration::from_millis(200))?;
            }
            p.bewaar(uit.join(format!("{nummer:02}-{naam}.png")))?;
        }
        p.meld_tijden(&format!("camera {nummer}"));
    }
    Ok(())
}

fn vlucht(p: &mut Proef, uit: &Path, camera: &str, naam: &str) -> Result<()> {
    p.toon(beeld_van(naam)?, &studiosleutel(camera.parse()?))?;
    let nu = p.klok.nu();
    p.overvloei.volg(&p.stand.stand, Wereld::Studio, &p.klok);
    for _ in 0..200 {
        p.beeld(BEELD)?;
    }
    ensure!(p.klok.nu() > nu, "de klok staat stil");
    p.tijden.clear();
    for (richting, aan, van) in [("heen", true, Wereld::Studio), ("terug", false, Wereld::Kaart)] {
        p.bewaar(uit.join(format!("{richting}-voor.png")))?;
        p.doe(Opdracht::ZetArVolledig { aan })?;
        p.snede += 1;
        p.overvloei.volg(&p.stand.stand, van, &p.klok);
        for i in 0..85 {
            p.beeld(BEELD)?;
            if i % 5 == 4 {
                p.bewaar(uit.join(format!("{richting}-{:04}ms.png", (i + 1) * 20)))?;
            }
        }
        p.meld_tijden(richting);
    }
    Ok(())
}

fn camera(p: &mut Proef, uit: &Path, nummer: &str) -> Result<()> {
    let nummer: u16 = nummer.parse()?;
    p.toon(Arbeeld::Nederland, &camerasleutel(nummer))?;
    let begin = Instant::now();
    while p.ar.uitpakker(nummer).is_none() {
        ensure!(begin.elapsed() < Duration::from_secs(20), "geen videobeeld");
        p.beeld(BEELD)?;
        std::thread::sleep(BEELD);
    }
    println!(
        "camera {nummer}: uitgepakt op {:?}, eerste beeld na {:.1} s",
        p.ar.uitpakker(nummer),
        begin.elapsed().as_secs_f32()
    );
    p.tijden.clear();
    let (mut geheugen, mut meldingen) = (Vec::new(), Vec::new());
    let start = Instant::now();
    for i in 0..300u32 {
        p.beeld(BEELD)?;
        meldingen.extend(p.ar.melding().flatten().map(|m| (i, m.stand, m.punten)));
        geheugen.push(p.gpu.memory());
        if i % 60 == 59 {
            p.bewaar(uit.join(format!("camera-{nummer}-{i:03}.png")))?;
        }
        std::thread::sleep((start + BEELD * (i + 1)).saturating_duration_since(Instant::now()));
    }
    let na_start = &geheugen[20..];
    let (laag, hoog) = (na_start.iter().min().unwrap(), na_start.iter().max().unwrap());
    println!("camera {nummer}: geheugen tussen {:.2} en {:.2} MiB", *laag as f64 / 1048576.0, *hoog as f64 / 1048576.0);
    let (mib, eind) = (|b: u64| b as f64 / 1048576.0, geheugen[geheugen.len() - 1]);
    let wissels: Vec<_> = geheugen
        .windows(2)
        .enumerate()
        .filter(|(_, w)| w[0] != w[1])
        .map(|(i, w)| (i + 1, format!("{:.2}", mib(w[1]))))
        .collect();
    println!("camera {nummer}: begin {:.2}, eind {:.2} MiB; anders vanaf beeld {wissels:?}", mib(geheugen[0]), mib(eind));
    println!("camera {nummer}: tracking {meldingen:?}");
    p.meld_tijden(&format!("camera {nummer}"));
    Ok(())
}

/// De films met de oefencijfers gebruiken dezelfde
/// Take en Volledig beeld als de Regie, op de gewone beeldklok van 50 Hz.
fn zetellijn(p: &mut Proef, uit: &Path, opties: &[String]) -> Result<()> {
    use std::io::Write;
    let staten = Onderdeel::PROVINCIES
        .into_iter()
        .map(|provincie| {
            let naam = gedeeld::ar::provincienaam(provincie).to_lowercase();
            (naam, Arbeeld::ZetellijnProvincie { provincie })
        })
        .chain([("overzicht".into(), Arbeeld::Zetellijn)])
        .collect::<Vec<_>>();
    let kamer = [
        ("kamer".to_owned(), Arbeeld::ZetellijnEersteKamer),
        ("kabinet".into(), Arbeeld::ZetellijnKabinet),
        ("bbb".into(), Arbeeld::ZetellijnMet { partij: "bbb".into() }),
        ("pro".into(), Arbeeld::ZetellijnMet { partij: "pro".into() }),
    ];
    let film = match opties {
        [soort, podium, tweede] if matches!(soort.as_str(), "provincies" | "landelijk") => {
            let reeks = if soort == "landelijk" { &kamer[..] } else { &staten };
            Some((reeks, podium, tweede))
        }
        [soort, naam, podium, tweede] if soort == "provincie" => {
            let naam = naam.to_lowercase();
            let stap = staten
                .iter()
                .find(|(n, ar)| n == &naam && ar.provincie().is_some())
                .with_context(|| format!("onbekende provincie {naam}"))?;
            Some((std::slice::from_ref(stap), podium, tweede))
        }
        _ => None,
    };
    if let Some((reeks, podium, tweede)) = film {
        let hoofd = studiosleutel(podium.parse()?);
        let wijd = studiosleutel(tweede.parse()?);
        let mut opname = fs::File::create(uit.join("zetellijn.rgba"))?;
        p.toon(Arbeeld::Leeg, &hoofd)?;
        p.volgende = Some(wijd.clone());
        for _ in 0..15 {
            p.beeld(BEELD)?;
        }
        let eerste = &reeks[0].1;
        let laatste = &reeks[reeks.len() - 1].1;
        let mut takes = vec![(&hoofd, &Arbeeld::Leeg, false, 20), (&hoofd, eerste, false, 135), (&hoofd, eerste, true, 295)];
        takes.extend(reeks.iter().skip(1).map(|(_, ar)| (&hoofd, ar, true, 220)));
        takes.push((&wijd, laatste, false, 165));
        takes.push((&wijd, &Arbeeld::Leeg, false, 45));
        for (camera, beeld, vol, duur) in takes {
            p.volgende = Some(if camera == &hoofd { wijd.clone() } else { hoofd.clone() });
            if p.stand.stand.ether_ar.as_ref() != Some(beeld) || camera != &p.stand.stand.camera.standpunt {
                p.toon(beeld.clone(), camera)?;
            }
            if p.stand.stand.zetellijn_volledig != vol {
                p.doe(Opdracht::ZetArVolledig { aan: vol })?;
            }
            for _ in 0..duur {
                p.beeld(BEELD)?;
                opname.write_all(&p.r.read(&mut p.gpu)?)?;
            }
        }
        p.meld_tijden("zetellijn");
    } else {
        for nummer in opties {
            let camera = studiosleutel(nummer.parse()?);
            for (naam, ar) in staten.iter().chain(&kamer) {
                p.toon(ar.clone(), &camera)?;
                for _ in 0..10 {
                    p.beeld(Duration::from_millis(200))?;
                }
                p.bewaar(uit.join(format!("{nummer}-{naam}.png")))?;
                p.doe(Opdracht::ZetArVolledig { aan: true })?;
                for n in 1..=8 {
                    p.beeld(Duration::from_millis(170))?;
                    if (naam == "groningen" || naam == "kamer") && (2..=6).contains(&n) {
                        p.bewaar(uit.join(format!("{nummer}-{naam}-vlucht-{n}.png")))?;
                    }
                }
                p.bewaar(uit.join(format!("{nummer}-{naam}-vol.png")))?;
                p.doe(Opdracht::ZetArVolledig { aan: false })?;
            }
        }
    }
    Ok(())
}

fn main() -> Result<()> {
    heaven_asset::configure(App::new("uitslagavond-tv", "Uitslagavond"));
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [modus, pakket, cijfers, uitmap, rest @ ..] = args.as_slice() else {
        bail!("gebruik: studio MODUS PAKKET CIJFERS UITMAP ...")
    };
    let uit = Path::new(uitmap);
    fs::create_dir_all(uit)?;
    let begin = Instant::now();
    let mut p = Proef::open(Path::new(pakket), Path::new(cijfers))?;
    let eerste = studiosleutel(p.stand.stand.studio.as_ref().context("geen studio")?.standen[0].nummer);
    p.toon(Arbeeld::Leeg, &eerste)?;
    p.wacht_op_pakket()?;
    p.tijden.clear();
    println!("klaar om te tekenen na {:.1} s", begin.elapsed().as_secs_f32());
    match (modus.as_str(), rest) {
        ("zetellijn", opties) if !opties.is_empty() => zetellijn(&mut p, uit, opties)?,
        ("stil", cameras) => stil(&mut p, uit, cameras)?,
        ("vlucht", [nummer, naam]) => vlucht(&mut p, uit, nummer, naam)?,
        ("camera", [nummer]) => camera(&mut p, uit, nummer)?,
        _ => bail!("onbekende proef"),
    }
    p.r.close(&p.gpu);
    Ok(())
}

/// Beeldproeven in een verzonnen studio. Ze hebben de videokaart nodig: `cargo test --bin studio -- --ignored`.
#[cfg(test)]
mod proeven {
    use super::*;
    use std::sync::Mutex;

    const ROOD: [u8; 3] = [200, 30, 30];
    const BLAUW: [u8; 3] = [30, 60, 200];
    static BEURT: Mutex<()> = Mutex::new(());

    /// Een studio met één camera, met links en rechts een vlak: de kleur en de afstand in millimeter.
    fn pakket(map: &Path, vlakken: [([u8; 3], u16); 2], stand: &serde_json::Value) {
        let (b, h) = (184, 104);
        let vlak = |x: u32| vlakken[usize::from(x >= b / 2)];
        image::RgbImage::from_fn(b, h, |x, _| image::Rgb(vlak(x).0)).save(map.join("1.png")).unwrap();
        let diepte = image::ImageBuffer::<image::Luma<u16>, _>::from_fn(b, h, |x, _| image::Luma([vlak(x).1]));
        diepte.save(map.join("1-diepte.png")).unwrap();
        let mut camera =
            serde_json::json!({"nummer": 1, "naam": "Proef", "beeld": "1.png", "diepte": "1-diepte.png", "overscan": 1.15});
        camera.as_object_mut().unwrap().extend(stand.as_object().unwrap().clone());
        let studio = serde_json::json!({"naam": "Proefstudio", "diepte_stap_m": 0.001,
            "plek": {"positie": [0.0, 1.0, 0.0], "breedte": 0.8}, "standen": [camera]});
        fs::write(map.join("studio.json"), studio.to_string()).unwrap();
    }

    fn proef(vlakken: [([u8; 3], u16); 2], stand: serde_json::Value, doe: impl FnOnce(&mut Proef) -> Result<()>) {
        let _beurt = BEURT.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let map = tempfile::tempdir().unwrap();
        pakket(map.path(), vlakken, &stand);
        let cijfers = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../cijfers/repetitie-ps-2027");
        let mut p = Proef::open(map.path(), &cijfers).unwrap();
        p.toon(Arbeeld::Leeg, "studio-1").unwrap();
        p.wacht_op_pakket().unwrap();
        doe(&mut p).unwrap();
        p.r.close(&p.gpu);
    }

    fn eindbeeld(p: &mut Proef) -> Result<image::RgbaImage> {
        for _ in 0..16 {
            p.beeld(Duration::from_millis(200))?;
        }
        opname(p)
    }

    fn opname(p: &mut Proef) -> Result<image::RgbaImage> {
        image::RgbaImage::from_raw(MAAT[0], MAAT[1], p.r.read(&mut p.gpu)?).context("een heel beeld")
    }

    /// Hoeveel van de punten in dit vak meer dan `marge` verschillen.
    fn anders(a: &image::RgbaImage, b: &image::RgbaImage, [x0, y0, x1, y1]: [u32; 4], marge: u8) -> usize {
        let punten = (x0..x1).step_by(4).flat_map(|x| (y0..y1).step_by(4).map(move |y| (x, y)));
        punten.filter(|&(x, y)| (0..3).any(|k| a.get_pixel(x, y)[k].abs_diff(b.get_pixel(x, y)[k]) > marge)).count()
    }

    #[test]
    #[ignore = "heeft de videokaart nodig"]
    fn glas_en_contact_alleen_waar_de_camera_ze_toelaat() {
        let mut beelden = Vec::new();
        for uit in [true, false] {
            let stand = serde_json::json!({"stand":{"positie":[0.0,1.8,4.0],"draai":0.0,"helling":-0.1,"beeldhoek":0.48},
                "zonder_reflectie":uit,"zonder_contact":uit});
            proef([(ROOD, 10000), (BLAUW, 10000)], stand, |p| {
                p.toon(
                    Arbeeld::Provincie {
                        provincie: gedeeld::onderdeel::Onderdeel::PV26,
                    },
                    "studio-1",
                )?;
                for _ in 0..150 {
                    p.beeld(Duration::from_millis(20))?
                }
                let beeld = opname(p)?;
                if let Some(map) = std::env::var_os("UITSLAGAVOND_BEWIJS") {
                    let naam = if uit { "glas-uit.png" } else { "glas-aan.png" };
                    fs::create_dir_all(&map)?;
                    beeld.save(Path::new(&map).join(naam))?;
                }
                beelden.push(beeld);
                Ok(())
            });
        }
        assert!(anders(&beelden[0], &beelden[1], [0, 0, 1920, 1080], 1) > 100);
    }

    #[test]
    #[ignore = "heeft de videokaart nodig"]
    fn wat_voor_het_paneel_staat_dekt_het_af() {
        // links een vlak op 2 meter, voor het paneel; rechts een op 10 meter, erachter
        let stand = serde_json::json!({"stand": {"positie": [0.0, 1.45, 4.0], "draai": 0.0, "helling": 0.0, "beeldhoek": 0.4}});
        proef([(ROOD, 2000), (BLAUW, 10000)], stand, |p| {
            let leeg = eindbeeld(p)?;
            // zonder paneel is het beeld precies dat van het pakket
            for (x, kleur) in [(800, ROOD), (1120, BLAUW)] {
                let gezien = leeg.get_pixel(x, 540).0;
                assert!((0..3).all(|k| gezien[k].abs_diff(kleur[k]) <= 2), "{gezien:?}");
            }
            p.toon(Arbeeld::Nederland, "studio-1")?;
            let vol = eindbeeld(p)?;
            // het paneel loopt over het midden
            assert_eq!(anders(&leeg, &vol, [0, 0, 950, 1080], 2), 0, "niets van het paneel over het voorste vlak");
            let ervoor = anders(&leeg, &vol, [970, 100, 1920, 980], 2);
            assert!(ervoor > 5000, "het paneel staat voor de achterwand: {ervoor}");
            Ok(())
        });
    }

    /// Bij de sprong neemt de Kaart het land over. Vlak daarvoor staat het op dezelfde plek in dezelfde kleur, dus je ziet
    /// geen wissel. En terug begint het daar ook.
    #[test]
    #[ignore = "heeft de videokaart nodig"]
    fn het_land_landt_precies_op_dat_van_de_kaart_en_vertrekt_daar_ook() {
        let camera = serde_json::json!({"positie": [1.36, 1.56, 5.45], "draai": 0.273, "helling": -0.16, "beeldhoek": 0.61});
        for podium in [false, true] {
            proef([(BLAUW, 10000); 2], serde_json::json!({"podium": podium, "stand": camera}), |p| {
                p.toon(Arbeeld::Nederland, "studio-1")?;
                p.overvloei.volg(&p.stand.stand, Wereld::Studio, &p.klok);
                let begin = eindbeeld(p)?;
                let vlieg = |p: &mut Proef, aan, van, beelden: usize| -> Result<image::RgbaImage> {
                    p.doe(Opdracht::ZetArVolledig { aan })?;
                    p.snede += 1;
                    p.overvloei.volg(&p.stand.stand, van, &p.klok);
                    (0..beelden).try_for_each(|_| p.beeld(BEELD))?;
                    opname(p)
                };
                // het land ligt vanaf 1,2 seconde stil; op 1,18 tekent de studio het nog
                let geland = vlieg(p, true, Wereld::Studio, 59)?;
                let kaart = eindbeeld(p)?;
                let vertrek = vlieg(p, false, Wereld::Kaart, 16)?;
                let land = [860, 100, 1400, 940];
                assert!(anders(&begin, &kaart, land, 40) > 1000, "hij begint in de studio");
                for (naam, beeld) in [("heen", &geland), ("terug", &vertrek)] {
                    let n = anders(beeld, &kaart, land, 40);
                    println!("podium {podium}, {naam}: {n} van de punten anders");
                    assert!(n < 500, "podium {podium}, {naam}: het land verspringt, {n}");
                }
                Ok(())
            });
        }
    }
}

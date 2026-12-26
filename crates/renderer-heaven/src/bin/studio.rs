//! Beeldproef en meting van de studio, op een vaste beeldklok van 50 Hz en zonder venster.
//!
//! ```text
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
use gedeeld::{GenummerdeStand, Herkomst, Opdracht, Stand, Uitzendmodus};
use glam::vec2;
use heaven_asset::{App, Blending};
use heaven_gpu::Gpu;
use heaven_render::{Base, Frame, ImageId, Quality, RenderConfig, Renderer, Scene, Settle};
use renderer_heaven::ar::{Ar, Bron, Studiomoment, Uitzicht};
use renderer_heaven::kaart::{self, Land, Landstaat, Overvloei};
use renderer_heaven::klok::Beeldklok;
use renderer_heaven::layout2d::{Beeld, Beelden, Bestand, Letterkast, lees_bestand};

const MAAT: [u32; 2] = [1920, 1080];
const BEELD: Duration = Duration::from_millis(20);

struct Proef {
    gpu: Gpu,
    r: Renderer,
    ar: Ar,
    land: Land,
    letters: Letterkast,
    beelden: Beelden,
    stand: GenummerdeStand,
    klok: Beeldklok,
    overvloei: Overvloei,
    laag: ImageId,
    snede: u32,
    tijden: BTreeMap<&'static str, Vec<f32>>,
}

impl Proef {
    fn open(pakket: &Path, cijfers: &Path) -> Result<Self> {
        let mut gpu = Gpu::new(None)?;
        let shaders = Path::new(env!("CARGO_MANIFEST_DIR")).join("shaders");
        let mut r = Renderer::with_config(&mut gpu, RenderConfig::new(MAAT, Settle::Own(Quality::Quality)).with_extra_shaders(shaders))?;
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
        let land = Land::laad(&mut r, &gpu)?;
        let ar = Ar::open(&mut r, &gpu, Some(pakket), land)?;
        let laag = r.canvas(&gpu, MAAT)?;
        Ok(Self {
            gpu,
            r,
            ar,
            land,
            letters,
            beelden,
            stand: p,
            klok: Beeldklok::default(),
            overvloei: Overvloei::default(),
            laag,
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

    /// Eén beeld verder, met onder de studio een eenvoudige Kaart.
    fn beeld(&mut self, stap: Duration) -> Result<()> {
        self.klok.stap(stap);
        let punt = self.punt(&self.stand.stand.camera.standpunt.clone())?;
        let wissel = self.overvloei.nu(&self.klok);
        let dekking = wissel.dekking(Wereld::Studio, punt.wereld == Wereld::Studio);
        let uitzicht = Uitzicht { bron: Bron::Ether, punt, te_zien: dekking > 0.0, sprong: wissel.sprong(), maat: MAAT };
        let moment = Studiomoment { stand: &self.stand, klok: &self.klok, beelden: &self.beelden, volgende: None };
        let studio = self.ar.teken(&mut self.r, &self.gpu, &mut self.letters, &moment, &[uitzicht])?.pop().flatten();
        let mut frame = Frame { base: Base::Clear([0.0, 0.0, 0.0, 1.0]), blending: Blending::Light, ..Default::default() };
        let kaart = if punt.wereld == Wereld::Kaart { Some(punt) } else { None };
        match studio {
            Some(s) if dekking >= 1.0 && wissel.sprong().is_none() => s.op_het_scherm(&mut frame),
            studio => {
                frame.base = Base::Unlit(self.kaart(kaart, wissel.kaart_bij_sprong().0)?);
                if let Some(s) = studio {
                    let streek = s.als_laag(self.laag, MAAT, dekking, &mut frame);
                    frame.words.push(streek);
                }
            }
        }
        let (_, tijden) = self.r.draw(&mut self.gpu, &frame)?;
        for t in tijden {
            self.tijden.entry(t.name).or_default().push(t.ms);
        }
        Ok(())
    }

    /// Alleen de zee en het land, om te zien of het land uit de studio er precies op landt.
    fn kaart(&self, punt: Option<Camerapunt>, zonder_land: bool) -> Result<Scene> {
        let punt = punt.map_or_else(|| self.punt(gedeeld::kaart::NEDERLAND), Ok)?;
        let stijl = &self.stand.stand.stijl.kaart;
        let mut staat = Landstaat::default();
        let kleuren = gedeeld::kaartbeeld::Kaartbeeld::default().kleuren(&self.stand.stand.cijfers, stijl).provincies;
        for o in Onderdeel::PROVINCIES {
            let kleur = kaart::eindkleur(kleuren.get(&o).copied(), punt.provincie.is_some_and(|p| p != o), stijl);
            staat.provincie(o, kleur, kaart::randkleur(kleur, stijl), kleur);
            staat.hoogte(o, 1.0, if punt.provincie == Some(o) { gedeeld::kaart::LIFT } else { 0.0 });
        }
        Ok(Scene {
            camera: kaart::camera(&punt.stand, MAAT[0] as f32 / MAAT[1] as f32),
            clear: kaart::lineair(stijl.zee).extend(1.0).to_array(),
            draws: if zonder_land { Vec::new() } else { vec![self.land.teken(&staat)] },
        })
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
    let h = Herkomst { door: "Proef".into(), volgnummer: p.volgnummer, tijd_ms: 0 };
    stand.voer_uit(&o, &h).map(|_| ()).map_err(|e| anyhow::anyhow!("{o:?}: {e}"))
}

fn arbeelden() -> [(&'static str, Arbeeld); 10] {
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
    println!("camera {nummer}: uitgepakt op {:?}, eerste beeld na {:.1} s", p.ar.uitpakker(nummer), begin.elapsed().as_secs_f32());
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
    println!("camera {nummer}: tracking {meldingen:?}");
    p.meld_tijden(&format!("camera {nummer}"));
    Ok(())
}

fn main() -> Result<()> {
    heaven_asset::configure(App::new("uitslagavond-tv", "Uitslagavond"));
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [modus, pakket, cijfers, uitmap, rest @ ..] = args.as_slice() else { bail!("gebruik: studio MODUS PAKKET CIJFERS UITMAP ...") };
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
        ("stil", cameras) => stil(&mut p, uit, cameras)?,
        ("vlucht", [nummer, naam]) => vlucht(&mut p, uit, nummer, naam)?,
        ("camera", [nummer]) => camera(&mut p, uit, nummer)?,
        _ => bail!("onbekende proef"),
    }
    p.r.close(&p.gpu);
    Ok(())
}

//! Een camera met bewegend beeld: leest de video, laat de tracker bij elk beeld de camera zoeken en
//! geeft beeld en camera samen door. Zo hoort de AR altijd bij precies het beeld eronder.
//!
//! De video komt nu uit een opname in het Studiopakket, gelezen door `ffmpeg`: op de videokaart als dat kan, en anders op
//! de processor. Een echte camera levert later dezelfde [`Feedbeeld`]en. Een beeld dat gebruikt is, gaat terug naar de
//! lezer en wordt opnieuw gevuld.

use std::io::Read;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::mpsc::{Receiver, Sender, SyncSender, channel, sync_channel};
use std::time::{Duration, Instant};

use tracking::{Beeld, Meting, Opstelling, Referentie, Tracker};

pub const BREEDTE: usize = 1920;
pub const HOOGTE: usize = 1080;

/// Eén videobeeld met de camera die erbij hoort. De kleur staat in twee vlakken, zoals video dat
/// doet: de helderheid per pixel en de kleur per blokje van twee bij twee.
pub struct Feedbeeld {
    pub helder: Vec<u8>,
    pub kleur: Vec<u8>,
    pub meting: Meting,
}

/// Waar `ffmpeg` de video uitpakt, de snelste eerst.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Uitpakker {
    Cuda,
    Vaapi,
    Processor,
}

impl Uitpakker {
    const ALLE: [Uitpakker; 3] = [Uitpakker::Cuda, Uitpakker::Vaapi, Uitpakker::Processor];

    /// De opties vóór de video, en het filter dat haar op maat en als NV12 aflevert. Met het uitvoerformaat van de kaart
    /// zelf stopt `ffmpeg` als de kaart het niet kan, in plaats van stil op de processor verder te gaan.
    fn opties(self) -> (&'static [&'static str], String) {
        let maat = format!("{BREEDTE}:{HOOGTE}");
        match self {
            Uitpakker::Cuda => (
                &["-hwaccel", "cuda", "-hwaccel_output_format", "cuda"],
                format!("scale_cuda={maat}:format=nv12,hwdownload,format=nv12"),
            ),
            Uitpakker::Vaapi => (
                &["-hwaccel", "vaapi", "-hwaccel_output_format", "vaapi"],
                format!("scale_vaapi={maat}:format=nv12,hwdownload,format=nv12"),
            ),
            Uitpakker::Processor => (&[], format!("scale={maat},format=nv12")),
        }
    }
}

/// Een lopende feed. Stopt als hij weggaat.
pub struct Feed {
    pub nummer: u16,
    ontvang: Receiver<Feedbeeld>,
    terug: Sender<Feedbeeld>,
    stop: Arc<AtomicBool>,
    uitpakker: Arc<AtomicU8>,
}

impl Drop for Feed {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

impl Feed {
    pub fn start(nummer: u16, video: &Path, fps: f64, referenties: Vec<Referentie>, opstelling: Opstelling) -> Feed {
        let (stuur, ontvang) = sync_channel(2);
        let (terug, leeg) = channel();
        let (stop, uitpakker) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicU8::new(0)));
        let mut lezer =
            Lezer { video: video.to_path_buf(), fps, stuur, leeg, gestopt: stop.clone(), uitpakker: uitpakker.clone() };
        std::thread::Builder::new()
            .name(format!("camera-{nummer}"))
            .spawn(move || {
                let mut tracker = Tracker::nieuw(referenties, opstelling);
                while !lezer.gestopt.load(Ordering::Relaxed) {
                    if let Err(e) = lezer.speel(&mut tracker) {
                        eprintln!("camera {nummer}: {e}");
                        std::thread::sleep(Duration::from_secs(2));
                    }
                }
            })
            .expect("thread voor de camera");
        Feed { nummer, ontvang, terug, stop, uitpakker }
    }

    /// Het nieuwste beeld, als er sinds de vorige keer een binnenkwam. Geef het terug met [`Feed::klaar`].
    pub fn nieuwste(&self) -> Option<Feedbeeld> {
        let mut nieuwste = None;
        for beeld in self.ontvang.try_iter() {
            if let Some(oud) = nieuwste.replace(beeld) {
                self.klaar(oud);
            }
        }
        nieuwste
    }

    /// Dit beeld mag opnieuw gevuld worden.
    pub fn klaar(&self, beeld: Feedbeeld) {
        // is de lezer gestopt, dan is het niet meer nodig
        let _ = self.terug.send(beeld);
    }

    /// Waar de video nu uitgepakt wordt.
    pub fn uitpakker(&self) -> Uitpakker {
        Uitpakker::ALLE[usize::from(self.uitpakker.load(Ordering::Relaxed))]
    }
}

/// Ruimt `ffmpeg` op, ook als de feed halverwege stopt.
struct Proces(Child);

impl Drop for Proces {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

struct Lezer {
    video: std::path::PathBuf,
    fps: f64,
    stuur: SyncSender<Feedbeeld>,
    leeg: Receiver<Feedbeeld>,
    gestopt: Arc<AtomicBool>,
    /// De plek in [`Uitpakker::ALLE`]; wat het hier niet doet, wordt niet opnieuw geprobeerd.
    uitpakker: Arc<AtomicU8>,
}

impl Lezer {
    fn start(&self, uitpakker: Uitpakker) -> Result<Proces, String> {
        let (vooraf, filter) = uitpakker.opties();
        // wat de kaart niet kan, is geen fout: dan komt de volgende
        let stil = if uitpakker == Uitpakker::Processor { "error" } else { "quiet" };
        Command::new("ffmpeg")
            .args(["-v", stil, "-nostdin"])
            .args(vooraf)
            .args(["-stream_loop", "-1", "-i"])
            .arg(&self.video)
            .args(["-an", "-vf", &filter, "-f", "rawvideo", "-pix_fmt", "nv12", "-"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .spawn()
            .map(Proces)
            .map_err(|e| format!("ffmpeg start niet: {e}"))
    }

    fn speel(&mut self, tracker: &mut Tracker) -> Result<(), String> {
        let nummer = self.uitpakker.load(Ordering::Relaxed);
        let mut proces = self.start(Uitpakker::ALLE[usize::from(nummer)])?;
        let mut uit = proces.0.stdout.take().expect("uitvoer van ffmpeg");
        let mut begin = Instant::now();
        let mut beelden = 0u32;
        let mut eerste = true;
        while !self.gestopt.load(Ordering::Relaxed) {
            let (mut helder, mut kleur) = match self.leeg.try_recv() {
                Ok(b) => (b.helder, b.kleur),
                Err(_) => (vec![0; BREEDTE * HOOGTE], vec![0; BREEDTE * HOOGTE / 2]),
            };
            if let Err(e) = uit.read_exact(&mut helder).and_then(|()| uit.read_exact(&mut kleur)) {
                if eerste && usize::from(nummer) + 1 < Uitpakker::ALLE.len() {
                    self.uitpakker.store(nummer + 1, Ordering::Relaxed);
                    return Ok(());
                }
                return Err(format!("{}: {e}", self.video.display()));
            }
            if std::mem::take(&mut eerste) {
                begin = Instant::now();
            }
            let beeld = Beeld::nieuw(BREEDTE, HOOGTE, helder);
            let meting = tracker.volg(&beeld);
            // op de klok van de video, zoals een echte camera
            let moment = begin + Duration::from_secs_f64(f64::from(beelden) / self.fps);
            let nu = Instant::now();
            if let Some(wacht) = moment.checked_duration_since(nu) {
                std::thread::sleep(wacht);
            } else if nu - moment > Duration::from_millis(200) {
                // te ver achter: vanaf hier verder in plaats van inhalen
                (begin, beelden) = (nu, 0);
            }
            beelden += 1;
            if self.stuur.send(Feedbeeld { helder: beeld.grijs, kleur, meting }).is_err() {
                return Ok(());
            }
        }
        Ok(())
    }
}

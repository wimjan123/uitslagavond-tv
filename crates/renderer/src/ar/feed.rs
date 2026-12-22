//! Een camera met bewegend beeld: leest de video, laat de tracker bij elk beeld de camera zoeken en
//! geeft beeld en camera samen door. Zo hoort de AR altijd bij precies het beeld eronder.
//!
//! De video komt nu uit een opname in het Studiopakket, gelezen door `ffmpeg`. Een echte camera
//! levert later dezelfde [`Feedbeeld`]en.

use std::io::Read;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::sync::Arc;
use std::time::{Duration, Instant};

use bevy::prelude::*;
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

/// Een lopende feed. Stopt als hij weggaat.
pub struct Feed {
    pub nummer: u16,
    ontvang: Mutex<Receiver<Feedbeeld>>,
    stop: Arc<AtomicBool>,
}

impl Drop for Feed {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

impl Feed {
    pub fn start(nummer: u16, video: &Path, fps: f64, referenties: Vec<Referentie>, opstelling: Opstelling) -> Feed {
        let (stuur, ontvang) = sync_channel(2);
        let stop = Arc::new(AtomicBool::new(false));
        let (video, gestopt) = (video.to_path_buf(), stop.clone());
        std::thread::Builder::new()
            .name(format!("camera-{nummer}"))
            .spawn(move || {
                let mut tracker = Tracker::nieuw(referenties, opstelling);
                info!("camera {nummer}: {} herkenbare punten", tracker.aantal_punten());
                while !gestopt.load(Ordering::Relaxed) {
                    if let Err(e) = speel(&video, fps, &mut tracker, &stuur, &gestopt) {
                        error!("camera {nummer}: {e}");
                        std::thread::sleep(Duration::from_secs(2));
                    }
                }
            })
            .expect("thread voor de camera");
        Feed { nummer, ontvang: Mutex::new(ontvang), stop }
    }

    /// Het nieuwste beeld, als er sinds de vorige keer een binnenkwam.
    pub fn nieuwste(&self) -> Option<Feedbeeld> {
        self.ontvang.lock().expect("feed").try_iter().last()
    }
}

/// Ruimt `ffmpeg` op, ook als de feed halverwege stopt.
struct Lezer(Child);

impl Drop for Lezer {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn speel(video: &Path, fps: f64, tracker: &mut Tracker, stuur: &SyncSender<Feedbeeld>, gestopt: &AtomicBool) -> Result<(), String> {
    let mut lezer = Lezer(
        Command::new("ffmpeg")
            .args(["-v", "error", "-nostdin", "-stream_loop", "-1", "-i"])
            .arg(video)
            .args(["-vf", &format!("scale={BREEDTE}:{HOOGTE}"), "-f", "rawvideo", "-pix_fmt", "nv12", "-"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|e| format!("ffmpeg start niet: {e}"))?,
    );
    let mut uit = lezer.0.stdout.take().expect("uitvoer van ffmpeg");
    let mut begin = Instant::now();
    let mut nummer = 0u32;
    while !gestopt.load(Ordering::Relaxed) {
        let mut helder = vec![0; BREEDTE * HOOGTE];
        let mut kleur = vec![0; BREEDTE * HOOGTE / 2];
        uit.read_exact(&mut helder).and_then(|()| uit.read_exact(&mut kleur)).map_err(|e| format!("{}: {e}", video.display()))?;
        let beeld = Beeld::nieuw(BREEDTE, HOOGTE, helder);
        let meting = tracker.volg(&beeld);
        // op de klok van de video, zoals een echte camera
        let moment = begin + Duration::from_secs_f64(f64::from(nummer) / fps);
        let nu = Instant::now();
        if let Some(wacht) = moment.checked_duration_since(nu) {
            std::thread::sleep(wacht);
        } else if nu - moment > Duration::from_millis(200) {
            // te ver achter: vanaf hier verder in plaats van inhalen
            (begin, nummer) = (nu, 0);
        }
        nummer += 1;
        if stuur.send(Feedbeeld { helder: beeld.grijs, kleur, meting }).is_err() {
            return Ok(());
        }
    }
    Ok(())
}

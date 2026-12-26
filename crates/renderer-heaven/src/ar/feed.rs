//! Een camera met bewegend beeld: leest de video, laat de tracker bij elk beeld de camera zoeken en
//! geeft beeld en camera samen door. Zo hoort de AR altijd bij precies het beeld eronder.
//!
//! De video komt nu uit een opname in het Studiopakket, gelezen door `ffmpeg`: op de videokaart als dat kan, en anders op
//! de processor. Een echte camera levert later dezelfde [`Feedbeeld`]en. Een beeld dat gebruikt is, gaat terug naar de
//! lezer en wordt opnieuw gevuld.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::mpsc::{Receiver, Sender, SyncSender, channel, sync_channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use tracking::{Beeld, Meting, Opstelling, Referentie, Tracker};

pub const BREEDTE: usize = 1920;
pub const HOOGTE: usize = 1080;

/// Komt er zo lang geen nieuw beeld, dan zegt het laatste niets meer over waar de camera nu staat.
const VERLOOPT: Duration = Duration::from_millis(500);
/// Komt er zo lang niets, dan hangt `ffmpeg` en begint de lezer opnieuw. Ruim langer dan een koude start duurt.
const HANGT: Duration = Duration::from_secs(12);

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

/// Een lopende feed. Stopt als hij weggaat, ook als `ffmpeg` hangt.
pub struct Feed {
    pub nummer: u16,
    ontvang: Receiver<Feedbeeld>,
    terug: Sender<Feedbeeld>,
    rem: Arc<Rem>,
    uitpakker: Arc<AtomicU8>,
    /// Wanneer het laatste beeld binnenkwam, of de lezer (opnieuw) begon.
    laatste: Instant,
}

impl Drop for Feed {
    fn drop(&mut self) {
        self.rem.stop.store(true, Ordering::SeqCst);
        self.rem.stop_proces();
    }
}

/// Stopt de lezer van buiten. Die wacht meestal op `ffmpeg`; met het proces houdt ook dat wachten op.
#[derive(Default)]
struct Rem {
    stop: AtomicBool,
    proces: Mutex<Option<Child>>,
}

impl Rem {
    fn gestopt(&self) -> bool {
        self.stop.load(Ordering::SeqCst)
    }

    /// Wacht niet tot het proces weg is: opruimen doet de lezer.
    fn stop_proces(&self) {
        if let Some(p) = self.proces.lock().unwrap_or_else(PoisonError::into_inner).as_mut() {
            let _ = p.kill();
        }
    }

    /// Start het proces, tenzij de feed al weg is. De kijk op `stop` en de start horen bij elkaar: anders mist
    /// [`Feed::drop`] een proces dat net begint.
    fn start(&self, opdracht: &mut Command) -> Result<Option<ChildStdout>, String> {
        let mut proces = self.proces.lock().unwrap_or_else(PoisonError::into_inner);
        if self.gestopt() {
            return Ok(None);
        }
        let mut p = opdracht.spawn().map_err(|e| format!("ffmpeg start niet: {e}"))?;
        let uit = p.stdout.take();
        *proces = Some(p);
        Ok(uit)
    }

    fn ruim_op(&self) {
        self.stop_proces();
        let proces = self.proces.lock().unwrap_or_else(PoisonError::into_inner).take();
        if let Some(mut p) = proces {
            let _ = p.wait();
        }
    }
}

impl Feed {
    /// `lees` haalt de beelden op waar de tracking mee vergelijkt. Dat duurt langer dan een beeld, dus het gebeurt op de
    /// thread van de camera.
    pub fn start(
        nummer: u16,
        video: &Path,
        fps: f64,
        opstelling: Opstelling,
        lees: impl FnOnce() -> Result<Vec<Referentie>, String> + Send + 'static,
    ) -> Feed {
        Self::start_met("ffmpeg".into(), nummer, video, fps, opstelling, lees)
    }

    fn start_met(
        programma: PathBuf,
        nummer: u16,
        video: &Path,
        fps: f64,
        opstelling: Opstelling,
        lees: impl FnOnce() -> Result<Vec<Referentie>, String> + Send + 'static,
    ) -> Feed {
        let (stuur, ontvang) = sync_channel(2);
        let (terug, leeg) = channel();
        let (rem, uitpakker) = (Arc::new(Rem::default()), Arc::new(AtomicU8::new(0)));
        let mut lezer =
            Lezer { programma, video: video.to_path_buf(), fps, stuur, leeg, rem: rem.clone(), uitpakker: uitpakker.clone() };
        std::thread::Builder::new()
            .name(format!("camera-{nummer}"))
            .spawn(move || {
                let mut tracker = match lees() {
                    Ok(referenties) => Tracker::nieuw(referenties, opstelling),
                    Err(e) => return eprintln!("camera {nummer}: {e}"),
                };
                while !lezer.rem.gestopt() {
                    let uitkomst = lezer.speel(&mut tracker);
                    lezer.rem.ruim_op();
                    // wie zelf stopt, hoeft geen fout te melden
                    if let Err(e) = uitkomst
                        && !lezer.rem.gestopt()
                    {
                        eprintln!("camera {nummer}: {e}");
                        std::thread::sleep(Duration::from_secs(2));
                    }
                }
            })
            .expect("thread voor de camera");
        Feed { nummer, ontvang, terug, rem, uitpakker, laatste: Instant::now() }
    }

    /// Het nieuwste beeld, als er sinds de vorige keer een binnenkwam. Geef het terug met [`Feed::klaar`].
    pub fn nieuwste(&mut self) -> Option<Feedbeeld> {
        let mut nieuwste = None;
        for beeld in self.ontvang.try_iter() {
            if let Some(oud) = nieuwste.replace(beeld) {
                self.klaar(oud);
            }
        }
        if nieuwste.is_some() {
            self.laatste = Instant::now();
        } else if self.laatste.elapsed() > HANGT {
            self.laatste = Instant::now();
            self.rem.stop_proces();
        }
        nieuwste
    }

    /// Of er al even geen nieuw beeld kwam.
    pub fn staat_stil(&self) -> bool {
        self.laatste.elapsed() > VERLOOPT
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

struct Lezer {
    programma: PathBuf,
    video: PathBuf,
    fps: f64,
    stuur: SyncSender<Feedbeeld>,
    leeg: Receiver<Feedbeeld>,
    rem: Arc<Rem>,
    /// De plek in [`Uitpakker::ALLE`]; wat het hier niet doet, wordt niet opnieuw geprobeerd.
    uitpakker: Arc<AtomicU8>,
}

impl Lezer {
    fn start(&self, uitpakker: Uitpakker) -> Result<Option<ChildStdout>, String> {
        let (vooraf, filter) = uitpakker.opties();
        // wat de kaart niet kan, is geen fout: dan komt de volgende
        let stil = if uitpakker == Uitpakker::Processor { "error" } else { "quiet" };
        let mut opdracht = Command::new(&self.programma);
        opdracht
            .args(["-v", stil, "-nostdin"])
            .args(vooraf)
            .args(["-stream_loop", "-1", "-i"])
            .arg(&self.video)
            .args(["-an", "-vf", &filter, "-f", "rawvideo", "-pix_fmt", "nv12", "-"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped());
        self.rem.start(&mut opdracht)
    }

    fn speel(&mut self, tracker: &mut Tracker) -> Result<(), String> {
        let nummer = self.uitpakker.load(Ordering::Relaxed);
        let Some(mut uit) = self.start(Uitpakker::ALLE[usize::from(nummer)])? else { return Ok(()) };
        let mut begin = Instant::now();
        let mut beelden = 0u32;
        let mut eerste = true;
        while !self.rem.gestopt() {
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

#[cfg(test)]
pub(super) mod proef {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    use tracking::glam::{DMat3, DVec3};

    fn referentie() -> Referentie {
        let (b, h) = (640, 360);
        // overal ander grijs, zodat er iets te herkennen valt
        let grijs = (0..b * h).map(|i: usize| (i.wrapping_mul(2_654_435_761) >> 13) as u8).collect();
        let kijk = tracking::Kijk { positie: DVec3::ZERO, draaiing: DMat3::IDENTITY, half: 0.2 };
        Referentie { beeld: Beeld::nieuw(b, h, grijs), diepte: vec![4.0; b * h], kijk }
    }

    /// Een camera met een `ffmpeg` die één beeld geeft en dan hangt. Zijn procesnummer komt in `pid`.
    pub fn hangende_feed(map: &Path) -> Feed {
        let script = map.join("ffmpeg");
        let pid = map.join("pid");
        let een_beeld = BREEDTE * HOOGTE * 3 / 2;
        let tekst = format!("#!/bin/sh\necho $$ > '{}'\nhead -c {een_beeld} /dev/zero\nexec sleep 600\n", pid.display());
        std::fs::write(&script, tekst).unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        Feed::start_met(script, 1, Path::new("geen.mp4"), 50.0, Opstelling::Statief, || Ok(vec![referentie()]))
    }

    /// Wacht hooguit tien seconden.
    pub fn wacht_tot(wat: &str, mut klaar: impl FnMut() -> bool) {
        let begin = Instant::now();
        while !klaar() {
            assert!(begin.elapsed() < Duration::from_secs(10), "{wat}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn de_referenties_komen_van_de_thread_van_de_camera() {
        let (stuur, ontvang) = channel();
        let (door, wacht) = channel::<()>();
        // het lezen gaat pas verder als `start` al terug is
        let _feed = Feed::start(1, Path::new("geen.mp4"), 50.0, Opstelling::Statief, move || {
            wacht.recv().unwrap();
            stuur.send(std::thread::current().id()).unwrap();
            Err("alleen een proef".into())
        });
        door.send(()).unwrap();
        assert_ne!(ontvang.recv_timeout(Duration::from_secs(10)).unwrap(), std::thread::current().id());
    }

    #[test]
    fn een_hangende_ffmpeg_stopt_met_de_feed() {
        let map = tempfile::tempdir().unwrap();
        let mut feed = hangende_feed(map.path());
        wacht_tot("het eerste beeld", || feed.nieuwste().is_some());
        let pid = std::fs::read_to_string(map.path().join("pid")).unwrap();
        let proces = Path::new("/proc").join(pid.trim());
        assert!(proces.exists());
        let rem = feed.rem.clone();
        drop(feed);
        wacht_tot("het proces is weg", || !proces.exists());
        wacht_tot("de thread is weg", || Arc::strong_count(&rem) == 1);
    }
}

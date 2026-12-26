//! Het venster van de Renderer op een beeldmachine (#64): randloos volledig scherm op een gekozen monitor, met vsync
//! (`Fifo`), zonder muispijl, en een controle of het scherm in het gekozen Beeldformaat staat. De verversing (50 Hz) zet je
//! in de scherminstellingen van het besturingssysteem; de Renderer meldt het in het logboek als die niet klopt.
//!
//! Het venster komt pas als het eerste beeld klaar is. Valt de monitor weg, dan gaat de uitzending door op het
//! hoofdscherm, en komt zij terug zodra de monitor er weer is.

use std::fmt;
use std::process::ExitCode;
use std::str::FromStr;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use gedeeld::Rol;
use heaven_gpu::{Swapchain, Turn};
use raw_window_handle::{HasDisplayHandle, HasWindowHandle};
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalSize;
use winit::event::{ElementState, MouseButton, TouchPhase, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::{Fullscreen, Window, WindowId};

use crate::uitzending::{Instelling, Uitzending, foutcode};
use crate::videowand::{Raak, Vingers, tik};

/// Het beeld dat de Renderer uitgeeft, zoals `1080p50`: hoogte in pixels (16:9) en beelden
/// per seconde. Standaard 1080p50 (#15); instelbaar voor een andere mixer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Beeldformaat {
    pub breedte: u32,
    pub hoogte: u32,
    /// Beelden per seconde maal duizend, zoals de monitor het meldt (59,94 Hz is 59940).
    pub millihertz: u32,
}

/// De hoogtes die een omroep gebruikt; de breedte is altijd 16:9.
const HOOGTES: [u32; 4] = [720, 1080, 1440, 2160];

/// Zoveel millihertz mag het scherm naast het Beeldformaat zitten (59,94 en 60 Hz verschillen 60).
const SPELING_MILLIHERTZ: u32 = 20;

impl FromStr for Beeldformaat {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let fout = || format!("{s:?} is geen Beeldformaat; schrijf het als 1080p50 of 720p59.94");
        let (hoogte, hz) = s
            .to_ascii_lowercase()
            .split_once('p')
            .map(|(h, f)| (h.to_owned(), f.to_owned()))
            .ok_or_else(fout)?;
        let hoogte: u32 = hoogte.parse().map_err(|_| fout())?;
        if !HOOGTES.contains(&hoogte) {
            return Err(format!("{s:?}: de hoogte moet een van {HOOGTES:?} zijn"));
        }
        let hz: f64 = hz.parse().map_err(|_| fout())?;
        if !(hz > 0.0 && hz <= 240.0) {
            return Err(fout());
        }
        Ok(Beeldformaat {
            breedte: hoogte * 16 / 9,
            hoogte,
            millihertz: (hz * 1000.0).round() as u32,
        })
    }
}

/// Millihertz als Hz, zonder overbodige nullen: 50000 is `50`, 59940 is `59.94`.
fn hz(millihertz: u32) -> String {
    let s = format!("{}.{:03}", millihertz / 1000, millihertz % 1000);
    s.trim_end_matches('0').trim_end_matches('.').to_owned()
}

impl fmt::Display for Beeldformaat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}p{}", self.hoogte, hz(self.millihertz))
    }
}

/// Op welke monitor de Renderer komt: het hoofdscherm, een nummer uit de lijst in het
/// logboek, of de naam van de aansluiting (zoals `HDMI-A-1`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Monitorkeuze {
    Hoofdscherm,
    Nummer(usize),
    Naam(String),
}

impl FromStr for Monitorkeuze {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let s = s.trim();
        if s.is_empty() {
            Err("kies een monitor: hoofdscherm, een nummer of een naam zoals HDMI-A-1".into())
        } else if s.eq_ignore_ascii_case("hoofdscherm") {
            Ok(Monitorkeuze::Hoofdscherm)
        } else if let Ok(n) = s.parse() {
            Ok(Monitorkeuze::Nummer(n))
        } else {
            Ok(Monitorkeuze::Naam(s.to_owned()))
        }
    }
}

impl fmt::Display for Monitorkeuze {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Monitorkeuze::Hoofdscherm => write!(f, "hoofdscherm"),
            Monitorkeuze::Nummer(n) => write!(f, "{n}"),
            Monitorkeuze::Naam(naam) => write!(f, "{naam}"),
        }
    }
}

/// Wat de Renderer van een monitor weet, in de volgorde van het logboek.
pub struct Monitorgegevens<'a> {
    pub naam: Option<&'a str>,
    pub hoofdscherm: bool,
}

/// Het nummer van de gekozen monitor in `monitors`, of `None` als hij er niet is.
/// Meldt het systeem geen hoofdscherm, dan is de eerste monitor het hoofdscherm.
pub fn kies_monitor(keuze: &Monitorkeuze, monitors: &[Monitorgegevens]) -> Option<usize> {
    match keuze {
        Monitorkeuze::Hoofdscherm => monitors
            .iter()
            .position(|m| m.hoofdscherm)
            .or((!monitors.is_empty()).then_some(0)),
        Monitorkeuze::Nummer(n) => (*n < monitors.len()).then_some(*n),
        Monitorkeuze::Naam(naam) => monitors
            .iter()
            .position(|m| m.naam.is_some_and(|m| m.eq_ignore_ascii_case(naam))),
    }
}

/// Waarin het scherm afwijkt van het Beeldformaat, als zinnen voor het logboek.
pub fn afwijkingen(
    formaat: Beeldformaat,
    breedte: u32,
    hoogte: u32,
    millihertz: Option<u32>,
) -> Vec<String> {
    let mut a = Vec::new();
    if (breedte, hoogte) != (formaat.breedte, formaat.hoogte) {
        a.push(format!(
            "het scherm is {breedte}x{hoogte}, het Beeldformaat {formaat} vraagt {}x{}",
            formaat.breedte, formaat.hoogte
        ));
    }
    match millihertz {
        None => a.push(format!(
            "het scherm meldt geen verversing; controleer {} Hz in de scherminstellingen",
            hz(formaat.millihertz)
        )),
        Some(m) if m.abs_diff(formaat.millihertz) > SPELING_MILLIHERTZ => a.push(format!(
            "het scherm ververst op {} Hz, het Beeldformaat {formaat} vraagt {} Hz",
            hz(m),
            hz(formaat.millihertz)
        )),
        Some(_) => {}
    }
    a
}

/// Waar het venster staat.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Plaats {
    /// Er is nog geen monitor.
    #[default]
    Nergens,
    /// Op de gekozen monitor.
    Thuis,
    /// De gekozen monitor is er niet.
    Hoofdscherm,
}

/// Houdt het venster op de gekozen monitor, ook als die wegvalt en terugkomt.
#[derive(Debug)]
struct Monitorwacht {
    keuze: Monitorkeuze,
    /// De naam van de gekozen monitor, zodra hij gevonden is: een nummer schuift op als een andere monitor wegvalt.
    thuis: Option<String>,
    plaats: Plaats,
}

impl Monitorwacht {
    fn nieuw(keuze: Monitorkeuze) -> Self {
        Self { keuze, thuis: None, plaats: Plaats::Nergens }
    }

    /// Geeft het nummer van de monitor waar het venster heen moet, als dat verandert.
    fn volg(&mut self, monitors: &[Monitorgegevens]) -> Option<usize> {
        let gevonden = match &self.thuis {
            Some(naam) => kies_monitor(&Monitorkeuze::Naam(naam.clone()), monitors),
            None => kies_monitor(&self.keuze, monitors),
        };
        let (plaats, doel) = match gevonden {
            Some(n) => (Plaats::Thuis, Some(n)),
            None => match kies_monitor(&Monitorkeuze::Hoofdscherm, monitors) {
                Some(n) => (Plaats::Hoofdscherm, Some(n)),
                None => (Plaats::Nergens, None),
            },
        };
        if let Some(n) = gevonden {
            self.thuis = monitors[n].naam.map(Into::into);
        }
        let anders = std::mem::replace(&mut self.plaats, plaats) != plaats;
        doel.filter(|_| anders)
    }
}

/// Een punt van het venster in pixels van 1920 breed, of `None` op de zwarte rand naast het beeld.
fn naar_beeld([x, y]: [f64; 2], [breed, hoog]: [u32; 2], maat: [u32; 2]) -> Option<[f32; 2]> {
    let [b, h] = maat.map(f64::from);
    let schaal = (f64::from(breed) / b).min(f64::from(hoog) / h);
    let (x, y) = ((x - (f64::from(breed) - b * schaal) / 2.0) / schaal, (y - (f64::from(hoog) - h * schaal) / 2.0) / schaal);
    let binnen = (0.0..b).contains(&x) && (0.0..h).contains(&y);
    binnen.then(|| [x, y].map(|v| (v * 1920.0 / b) as f32))
}

/// Wat het venster moet doen.
#[derive(Clone, Debug)]
pub struct Schermkeuze {
    pub formaat: Beeldformaat,
    pub monitor: Monitorkeuze,
    pub volledig_scherm: bool,
}

/// Zo vaak kijkt de Renderer of er een monitor bij kwam of wegviel.
const KIJK_NAAR_MONITORS: Duration = Duration::from_secs(1);
/// Zo lang wacht het venster bij de start op de Stand van de server, zodat er geen lege Zaal in beeld komt.
const WACHT_OP_STAND: Duration = Duration::from_secs(2);
/// Een venster zonder oppervlak, zoals een geminimaliseerd venster, vraagt niet om beelden.
const ZONDER_BEELD: Duration = Duration::from_millis(20);

/// Tekent in een venster tot het dichtgaat.
pub fn draai(i: &Instelling, keuze: Schermkeuze) -> Result<ExitCode> {
    let lus = EventLoop::new().context("geen grafische sessie")?;
    lus.set_control_flow(ControlFlow::Poll);
    let scherm = lus.display_handle()?.as_raw();
    let mut uitzending = Uitzending::open(i, Some(scherm))?;
    uitzending.wacht_op_stand(WACHT_OP_STAND)?;
    let mut app = Schermapp {
        rol: i.rol,
        maat: i.maat,
        wacht: Monitorwacht::nieuw(keuze.monitor.clone()),
        keuze,
        gekeken: None,
        keten: None,
        venster: None,
        uitzending: Some(uitzending),
        vingers: Vingers::default(),
        muis: [0.0; 2],
        fout: None,
    };
    lus.run_app(&mut app)?;
    Ok(app.fout.map_or(ExitCode::SUCCESS, |fout| foutcode(&fout)))
}

struct Schermapp {
    rol: Rol,
    maat: [u32; 2],
    keuze: Schermkeuze,
    wacht: Monitorwacht,
    gekeken: Option<Instant>,
    // De volgorde telt bij het opruimen: eerst de beelden van het venster, dan het venster.
    keten: Option<Swapchain>,
    venster: Option<Window>,
    uitzending: Option<Uitzending>,
    vingers: Vingers,
    muis: [f64; 2],
    fout: Option<anyhow::Error>,
}

impl Schermapp {
    fn open(&mut self, lus: &ActiveEventLoop) -> Result<()> {
        let f = self.keuze.formaat;
        let vorm = Window::default_attributes()
            .with_title(format!("Renderer: {:?}", self.rol))
            .with_inner_size(PhysicalSize::new(f.breedte, f.hoogte));
        let venster = lus.create_window(vorm)?;
        if self.keuze.volledig_scherm {
            venster.set_cursor_visible(false);
        }
        self.venster = Some(venster);
        self.kijk_naar_monitors(lus);
        self.maak_keten()
    }

    fn maak_keten(&mut self) -> Result<()> {
        self.keten = None;
        let (Some(venster), Some(u)) = (&self.venster, &mut self.uitzending) else { return Ok(()) };
        let maat = venster.inner_size();
        let (scherm, vlak) = (venster.display_handle()?.as_raw(), venster.window_handle()?.as_raw());
        // SAFETY: `keten` gaat altijd weg voor `venster`.
        self.keten = Some(unsafe { u.uit().venster(scherm, vlak, [maat.width, maat.height]) }?);
        Ok(())
    }

    /// Noemt de monitors in het logboek als er iets verandert, en zet het venster op de goede.
    fn kijk_naar_monitors(&mut self, lus: &ActiveEventLoop) {
        if !self.keuze.volledig_scherm || self.gekeken.is_some_and(|g| g.elapsed() < KIJK_NAAR_MONITORS) {
            return;
        }
        self.gekeken = Some(Instant::now());
        let Some(venster) = &self.venster else { return };
        let (lijst, hoofd): (Vec<_>, _) = (lus.available_monitors().collect(), lus.primary_monitor());
        let namen: Vec<_> = lijst.iter().map(|m| m.name()).collect();
        let is_hoofd = |n: usize| hoofd.as_ref() == Some(&lijst[n]);
        let gegevens: Vec<_> = namen
            .iter()
            .enumerate()
            .map(|(n, naam)| Monitorgegevens { naam: naam.as_deref(), hoofdscherm: is_hoofd(n) })
            .collect();
        let Some(doel) = self.wacht.volg(&gegevens) else { return };
        let naam = |n: usize| namen[n].as_deref().unwrap_or("zonder naam");
        for (n, m) in lijst.iter().enumerate() {
            let verversing = m.refresh_rate_millihertz().map_or("? Hz".into(), |v| format!("{} Hz", hz(v)));
            let merk = if is_hoofd(n) { " (hoofdscherm)" } else { "" };
            eprintln!("INFO monitor {n}: {}, {}x{}, {verversing}{merk}", naam(n), m.size().width, m.size().height);
        }
        if self.wacht.plaats == Plaats::Hoofdscherm {
            eprintln!("ERROR monitor {} is er niet; de Renderer staat op het hoofdscherm tot hij er is", self.keuze.monitor);
        }
        let (m, formaat) = (&lijst[doel], self.keuze.formaat);
        venster.set_fullscreen(Some(Fullscreen::Borderless(Some(m.clone()))));
        eprintln!("INFO volledig scherm op monitor {doel} ({}), Beeldformaat {formaat}, vsync Fifo", naam(doel));
        for a in afwijkingen(formaat, m.size().width, m.size().height, m.refresh_rate_millihertz()) {
            eprintln!("ERROR {a}");
        }
    }

    /// Eén beeld in het venster. Het wachten op het scherm bepaalt het tempo.
    fn beeld(&mut self) -> Result<()> {
        if self.keten.is_none() {
            self.maak_keten()?;
        }
        let (Some(venster), Some(keten), Some(u)) = (&self.venster, &mut self.keten, &mut self.uitzending) else {
            return Ok(());
        };
        let past = match keten.next(u.videokaart()) {
            Ok(Turn::Draw(plek)) => {
                // Ook als het tekenen mislukte: het vorige beeld blijft staan.
                u.beeld(Instant::now())?;
                u.uit().toon(keten, &plek)
            }
            // niemand ziet het venster nu; de Stand volgen gaat door
            Ok(Turn::Hidden) => Ok(true),
            Ok(Turn::Changed) => Ok(false),
            Err(fout) => Err(fout),
        };
        match past {
            Ok(true) => {}
            Ok(false) => {
                let maat = venster.inner_size();
                if !keten.resize(u.videokaart(), [maat.width, maat.height])? {
                    std::thread::sleep(ZONDER_BEELD);
                }
            }
            Err(fout) => {
                eprintln!("ERROR het venster is zijn beeld kwijt, opnieuw: {fout:#}");
                self.keten = None;
                std::thread::sleep(ZONDER_BEELD);
            }
        }
        Ok(())
    }

    /// Een tik op de Videowand wordt een Opdracht.
    fn raak(&mut self, vinger: u64, raak: Raak, plek: [f64; 2]) {
        let (Some(venster), Some(u)) = (&self.venster, &self.uitzending) else { return };
        if self.rol != Rol::Videowand {
            return;
        }
        let maat = venster.inner_size();
        let Some(punt) = naar_beeld(plek, [maat.width, maat.height], self.maat) else {
            self.vingers.raak(vinger, Raak::Afgebroken, [0.0; 2], 1920.0);
            return;
        };
        let Some(punt) = self.vingers.raak(vinger, raak, punt, 1920.0) else { return };
        let camera = u.ontvangst.punt(Rol::Videowand, Instant::now()).map(|p| p.stand);
        if let Some(opdracht) = u.ontvangst.huidig.as_ref().and_then(|s| tik(&s.stand, camera.as_ref(), punt)) {
            u.stuur(opdracht);
        }
    }
}

/// De muis telt als een eigen vinger, om de Videowand zonder aanraakscherm te proberen.
const MUIS: u64 = u64::MAX;

impl ApplicationHandler for Schermapp {
    fn resumed(&mut self, lus: &ActiveEventLoop) {
        if self.venster.is_none()
            && let Err(fout) = self.open(lus)
        {
            self.fout = Some(fout);
            lus.exit();
        }
    }

    fn window_event(&mut self, lus: &ActiveEventLoop, _: WindowId, wat: WindowEvent) {
        match wat {
            WindowEvent::CloseRequested => lus.exit(),
            WindowEvent::Touch(t) => {
                let raak = match t.phase {
                    TouchPhase::Started => Raak::Begin,
                    TouchPhase::Moved => Raak::Beweegt,
                    TouchPhase::Ended => Raak::Eind,
                    TouchPhase::Cancelled => Raak::Afgebroken,
                };
                self.raak(t.id, raak, t.location.into());
            }
            WindowEvent::CursorMoved { position, .. } => self.muis = position.into(),
            WindowEvent::MouseInput { state, button: MouseButton::Left, .. } => {
                let raak = if state == ElementState::Pressed { Raak::Begin } else { Raak::Eind };
                self.raak(MUIS, raak, self.muis);
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, lus: &ActiveEventLoop) {
        self.kijk_naar_monitors(lus);
        if let Err(fout) = self.beeld() {
            self.fout = Some(fout);
            lus.exit();
        }
    }

    fn exiting(&mut self, _: &ActiveEventLoop) {
        self.keten = None;
        if let Some(u) = self.uitzending.take() {
            u.sluit();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(s: &str) -> Beeldformaat {
        s.parse().unwrap()
    }

    #[test]
    fn beeldformaat_uit_de_korte_naam() {
        assert_eq!(
            f("1080p50"),
            Beeldformaat {
                breedte: 1920,
                hoogte: 1080,
                millihertz: 50_000
            }
        );
        assert_eq!(
            f("720p59.94"),
            Beeldformaat {
                breedte: 1280,
                hoogte: 720,
                millihertz: 59_940
            }
        );
        assert_eq!(
            f("2160p25"),
            Beeldformaat {
                breedte: 3840,
                hoogte: 2160,
                millihertz: 25_000
            }
        );
        assert_eq!(f("1080P50"), f("1080p50"));
    }

    #[test]
    fn beeldformaat_weigert_wat_geen_16_bij_9_of_geen_verversing_is() {
        for fout in [
            "1080",
            "1080i50",
            "1000p50",
            "1080p",
            "1080p0",
            "1080pvijftig",
            "p50",
        ] {
            assert!(
                fout.parse::<Beeldformaat>().is_err(),
                "{fout} hoort fout te zijn"
            );
        }
    }

    #[test]
    fn beeldformaat_schrijft_zich_terug_als_korte_naam() {
        assert_eq!(f("1080p50").to_string(), "1080p50");
        assert_eq!(f("720p59.94").to_string(), "720p59.94");
    }

    #[test]
    fn monitorkeuze_uit_tekst() {
        assert_eq!("hoofdscherm".parse(), Ok(Monitorkeuze::Hoofdscherm));
        assert_eq!("1".parse(), Ok(Monitorkeuze::Nummer(1)));
        assert_eq!(
            "HDMI-A-1".parse(),
            Ok(Monitorkeuze::Naam("HDMI-A-1".into()))
        );
        assert!("".parse::<Monitorkeuze>().is_err());
    }

    fn monitors() -> Vec<Monitorgegevens<'static>> {
        vec![
            Monitorgegevens {
                naam: Some("DP-1"),
                hoofdscherm: true,
            },
            Monitorgegevens {
                naam: Some("HDMI-A-1"),
                hoofdscherm: false,
            },
            Monitorgegevens {
                naam: None,
                hoofdscherm: false,
            },
        ]
    }

    #[test]
    fn kies_monitor_op_hoofdscherm_nummer_of_naam() {
        let m = monitors();
        assert_eq!(kies_monitor(&Monitorkeuze::Hoofdscherm, &m), Some(0));
        assert_eq!(kies_monitor(&Monitorkeuze::Nummer(2), &m), Some(2));
        assert_eq!(
            kies_monitor(&Monitorkeuze::Naam("hdmi-a-1".into()), &m),
            Some(1)
        );
    }

    #[test]
    fn kies_monitor_die_er_niet_is() {
        let m = monitors();
        assert_eq!(kies_monitor(&Monitorkeuze::Nummer(3), &m), None);
        assert_eq!(
            kies_monitor(&Monitorkeuze::Naam("HDMI-A-2".into()), &m),
            None
        );
        let zonder_hoofdscherm = [Monitorgegevens {
            naam: None,
            hoofdscherm: false,
        }];
        assert_eq!(
            kies_monitor(&Monitorkeuze::Hoofdscherm, &zonder_hoofdscherm),
            Some(0)
        );
    }

    #[test]
    fn scherm_in_het_beeldformaat_heeft_geen_afwijking() {
        assert!(afwijkingen(f("1080p50"), 1920, 1080, Some(50_000)).is_empty());
        // Een monitor meldt soms een paar millihertz naast de echte waarde.
        assert!(afwijkingen(f("1080p50"), 1920, 1080, Some(49_999)).is_empty());
    }

    #[test]
    fn scherm_op_60_hz_of_een_andere_maat_valt_op() {
        let a = afwijkingen(f("1080p50"), 1920, 1080, Some(60_000));
        assert_eq!(a.len(), 1);
        assert!(a[0].contains("60 Hz") && a[0].contains("50 Hz"), "{a:?}");

        let a = afwijkingen(f("1080p50"), 3840, 2160, Some(50_000));
        assert_eq!(a.len(), 1);
        assert!(
            a[0].contains("3840x2160") && a[0].contains("1920x1080"),
            "{a:?}"
        );

        assert_eq!(
            afwijkingen(f("1080p59.94"), 1920, 1080, Some(60_000)).len(),
            1
        );
        assert_eq!(afwijkingen(f("1080p50"), 1920, 1080, None).len(), 1);
    }

    /// Waar het venster heen moet als deze monitors er zijn; de eerste is het hoofdscherm.
    fn volg(w: &mut Monitorwacht, namen: &[&'static str]) -> Option<usize> {
        let m: Vec<_> =
            namen.iter().enumerate().map(|(n, naam)| Monitorgegevens { naam: Some(naam), hoofdscherm: n == 0 }).collect();
        w.volg(&m)
    }

    #[test]
    fn een_monitor_die_wegvalt_en_terugkomt_krijgt_de_uitzending_terug() {
        let mut w = Monitorwacht::nieuw(Monitorkeuze::Naam("HDMI-A-1".into()));
        assert_eq!(volg(&mut w, &["DP-1", "HDMI-A-1"]), Some(1));
        assert_eq!(volg(&mut w, &["DP-1", "HDMI-A-1"]), None, "blijft staan");
        assert_eq!(volg(&mut w, &["DP-1"]), Some(0), "naar het hoofdscherm");
        assert_eq!(volg(&mut w, &["DP-1"]), None);
        assert_eq!(volg(&mut w, &["DP-1", "HDMI-A-1"]), Some(1), "en terug");
        // alle monitors weg, zoals bij een omzetter die uit gaat
        assert_eq!(volg(&mut w, &[]), None);
        assert_eq!(volg(&mut w, &["HDMI-A-1"]), Some(0));
    }

    #[test]
    fn een_nummer_blijft_bij_dezelfde_monitor_als_een_andere_wegvalt() {
        let mut w = Monitorwacht::nieuw(Monitorkeuze::Nummer(1));
        assert_eq!(volg(&mut w, &["DP-1", "HDMI-A-1", "HDMI-A-2"]), Some(1));
        assert_eq!(volg(&mut w, &["HDMI-A-1", "HDMI-A-2"]), None, "het beeld blijft op HDMI-A-1");
        assert_eq!(volg(&mut w, &["HDMI-A-2"]), Some(0), "nood");
        assert_eq!(volg(&mut w, &["HDMI-A-2", "HDMI-A-1"]), Some(1));
    }

    #[test]
    fn een_tik_komt_op_dezelfde_plek_in_het_beeld() {
        let maat = [1920, 1080];
        assert_eq!(naar_beeld([960.0, 540.0], [1920, 1080], maat), Some([960.0, 540.0]));
        assert_eq!(naar_beeld([1920.0, 1080.0], [3840, 2160], maat), Some([960.0, 540.0]));
        assert_eq!(naar_beeld([960.0, 540.0], [1920, 1080], [1280, 720]), Some([960.0, 540.0]));
        // een scherm van 16:10 heeft boven en onder een rand
        assert_eq!(naar_beeld([960.0, 600.0], [1920, 1200], maat), Some([960.0, 540.0]));
        assert_eq!(naar_beeld([960.0, 30.0], [1920, 1200], maat), None);
    }
}

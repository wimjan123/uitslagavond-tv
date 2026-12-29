//! Lettertypes, logo's en foto's: de Renderer haalt ze bij de server en bewaart een eigen kopie.
//!
//! Een gevraagd bestand komt eerst uit de eigen kopie, als die er is, en daarna van de server (`GET /api/bestand/<naam>`).
//! Is dat anders dan de kopie, dan vervangt het de kopie. Zo tekent een Renderer die opnieuw start zonder server toch met
//! de goede letters en logo's. De ingebouwde lettertypes heeft hij altijd.
//!
//! Ophalen, uitpakken, vrijstaand maken en verkleinen gebeurt naast het tekenen. De lus die tekent geeft een beeld dat klaar
//! is alleen nog aan de videokaart, hooguit één per beeld van de uitzending.

use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use gedeeld::Stand;
use gedeeld::sjabloon::geldige_bestandsnaam;
use glam::vec2;
use heaven_asset::ImageId;
use heaven_gpu::Gpu;
use heaven_render::Renderer;

use crate::layout2d::{Beeld, Beelden, Bestand, Letterkast, lees_bestand, nodige_bestanden};

/// Hoe lang de Renderer wacht voordat hij het opnieuw bij de server probeert.
const OPNIEUW: Duration = Duration::from_secs(2);
/// Groter haalt de Renderer niet op.
const MAX_GROOTTE: usize = 32 << 20;

/// Zoveel geheugen van de videokaart mogen beelden houden die geen Graphic nu nodig heeft. De vorige Graphics komen zo
/// meteen terug, en een avond vol portretten (elk ruim 4 MB) past er toch in.
const VOORRAAD: u64 = 128 << 20;
/// Zo lang blijft een beeld in elk geval nadat de Stand het niet meer noemt: de oude Graphic gaat dan nog uit beeld.
const NABLIJVEN: Duration = Duration::from_secs(10);

/// Waar de server staat.
#[derive(Clone, Debug)]
pub struct Bron {
    pub adres: String,
    pub sleutel: String,
}

/// Een bestand dat klaar is voor gebruik.
struct Binnen {
    naam: String,
    bestand: Bestand,
    /// Een beeld zonder één doorzichtige pixel.
    dekkend: bool,
}

/// Haalt bestanden op en maakt ze klaar, elk op een eigen draad.
struct Ophaler {
    kopie: PathBuf,
    bron: Option<Bron>,
    zend: Sender<Binnen>,
    ontvang: Receiver<Binnen>,
    /// Een kloon per bestand dat nog onderweg is. Wie hem vastheeft, maakt een beeld klaar: één tegelijk, zodat twintig
    /// logo's niet alle processorkernen van de uitzending vragen.
    beurt: Arc<Mutex<()>>,
}

impl Ophaler {
    fn new(kopie: PathBuf, bron: Option<Bron>) -> Self {
        let (zend, ontvang) = channel();
        Self { kopie, bron, zend, ontvang, beurt: Arc::default() }
    }

    fn vraag(&self, naam: String) {
        if !geldige_bestandsnaam(&naam) {
            eprintln!("ongeldige bestandsnaam: {naam:?}");
            return;
        }
        let (pad, bron, zend, beurt) = (self.kopie.join(&naam), self.bron.clone(), self.zend.clone(), self.beurt.clone());
        std::thread::spawn(move || {
            let lever = |inhoud: Vec<u8>| {
                let _beurt = beurt.lock().unwrap_or_else(PoisonError::into_inner);
                match lees_bestand(&naam, inhoud) {
                    Ok(bestand) => {
                        let dekkend =
                            matches!(&bestand, Bestand::Beeld(b) if b.mips()[0].iter().skip(3).step_by(4).all(|a| *a == 255));
                        // de uitgang kan al gestopt zijn
                        let _ = zend.send(Binnen { naam: naam.clone(), bestand, dekkend });
                    }
                    Err(e) => eprintln!("{e}"),
                }
            };
            let kopie = std::fs::read(&pad).ok();
            if let Some(k) = &kopie {
                lever(k.clone());
            }
            let Some(bron) = bron else { return };
            loop {
                match haal(&bron, &naam) {
                    Ok(Some(inhoud)) => {
                        if kopie.as_ref() != Some(&inhoud) {
                            if let Err(e) = bewaar(&pad, &inhoud) {
                                eprintln!("geen kopie van {naam}: {e}");
                            }
                            lever(inhoud);
                        }
                        return;
                    }
                    Ok(None) => {
                        eprintln!("de server heeft geen bestand {naam}");
                        return;
                    }
                    Err(_) => std::thread::sleep(OPNIEUW),
                }
            }
        });
    }

    fn onderweg(&self) -> bool {
        Arc::strong_count(&self.beurt) > 1
    }
}

/// Eén GET bij de server, in HTTP/1.0: de server stuurt dan het hele bestand en sluit. `Ok(None)`: de server heeft dit
/// bestand niet.
fn haal(bron: &Bron, naam: &str) -> std::io::Result<Option<Vec<u8>>> {
    let fout = |m: String| std::io::Error::other(m);
    let mut s = TcpStream::connect(&bron.adres)?;
    s.set_read_timeout(Some(Duration::from_secs(20)))?;
    write!(s, "GET /api/bestand/{naam} HTTP/1.0\r\nHost: {}\r\nAuthorization: Bearer {}\r\n\r\n", bron.adres, bron.sleutel)?;
    let mut antwoord = Vec::new();
    s.take(MAX_GROOTTE as u64 + 64 * 1024).read_to_end(&mut antwoord)?;
    let kop_eind = antwoord.windows(4).position(|w| w == b"\r\n\r\n").ok_or_else(|| fout("geen volledig antwoord".into()))?;
    let kop = String::from_utf8_lossy(&antwoord[..kop_eind]);
    match kop.split_whitespace().nth(1).unwrap_or("") {
        "200" => Ok(Some(antwoord[kop_eind + 4..].to_vec())),
        "404" => Ok(None),
        status => Err(fout(format!("de server antwoordt {status}"))),
    }
}

/// Schrijft de kopie in één keer weg, zodat een halve kopie nooit blijft staan.
fn bewaar(pad: &Path, inhoud: &[u8]) -> std::io::Result<()> {
    if let Some(map) = pad.parent() {
        std::fs::create_dir_all(map)?;
    }
    // meer uitgangen, ook van een andere Renderer op deze pc, kunnen dezelfde kopie schrijven
    static NUMMER: AtomicU64 = AtomicU64::new(0);
    let tijdelijk = pad.with_extension(format!("deel-{}-{}", std::process::id(), NUMMER.fetch_add(1, Ordering::Relaxed)));
    std::fs::write(&tijdelijk, inhoud)?;
    std::fs::rename(tijdelijk, pad)
}

/// De standaardmap voor de kopie: `$XDG_CACHE_HOME/uitslagavond-tv/bestanden` of `~/.cache/uitslagavond-tv/bestanden`.
pub fn standaard_kopie() -> PathBuf {
    std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))
        .unwrap_or_else(std::env::temp_dir)
        .join("uitslagavond-tv/bestanden")
}

/// Een beeld op de videokaart.
#[derive(Clone, Copy, Debug)]
struct Plaats {
    bytes: u64,
    /// Sinds wanneer geen Graphic in de Ether of het Voorbeeld het nodig heeft.
    vrij: Option<Instant>,
}

/// Welke beelden weg mogen: de langst ongebruikte eerst, tot de rest binnen [`VOORRAAD`] past.
fn te_ruimen(plaatsen: &HashMap<String, Plaats>, nu: Instant) -> Vec<String> {
    let mut vrij: Vec<_> = plaatsen.iter().filter_map(|(naam, p)| Some((p.vrij?, naam, p.bytes))).collect();
    vrij.sort_unstable();
    let mut samen: u64 = vrij.iter().map(|v| v.2).sum();
    let mut weg = Vec::new();
    for (sinds, naam, bytes) in vrij {
        if samen <= VOORRAAD || nu.saturating_duration_since(sinds) < NABLIJVEN {
            break;
        }
        samen -= bytes;
        weg.push(naam.clone());
    }
    weg
}

/// De lettertypes en beelden van één renderer van de engine. Alle lagen van die renderer delen ze.
pub struct Bestanden {
    ophaler: Ophaler,
    gevraagd: HashSet<String>,
    /// Wat de laatste Stand noemt: dat blijft altijd op de videokaart.
    nodig: BTreeSet<String>,
    klaar: VecDeque<Binnen>,
    plaatsen: HashMap<String, Plaats>,
    pub(crate) kast: Letterkast,
    pub(crate) beelden: Beelden,
    dekkend: HashSet<ImageId>,
    /// De engine heeft nog niet alle lettertypes uit de kast.
    nieuwe_letters: bool,
}

impl Bestanden {
    pub fn new(kopie: PathBuf, bron: Option<Bron>) -> Self {
        Self {
            ophaler: Ophaler::new(kopie, bron),
            gevraagd: HashSet::new(),
            nodig: BTreeSet::new(),
            klaar: VecDeque::new(),
            plaatsen: HashMap::new(),
            kast: Letterkast::ingebouwd(),
            beelden: Beelden::new(),
            dekkend: HashSet::new(),
            nieuwe_letters: true,
        }
    }

    /// Vraagt op wat de Graphics van deze Stand nodig hebben. Roep hem aan bij elke nieuwe Stand.
    pub fn volg(&mut self, stand: &Stand) {
        self.nodig = nodige_bestanden(stand);
        let nu = Instant::now();
        for (naam, p) in &mut self.plaatsen {
            p.vrij = if self.nodig.contains(naam) { None } else { p.vrij.or(Some(nu)) };
        }
        self.vraag(self.nodig.clone());
    }

    /// Vraagt bestanden op waar nog niet om gevraagd is.
    pub fn vraag(&mut self, namen: impl IntoIterator<Item = String>) {
        for naam in namen {
            if self.gevraagd.insert(naam.clone()) {
                self.ophaler.vraag(naam);
            }
        }
    }

    /// Neemt over wat klaar is. Roep hem elk beeld aan, voor het tekenen: alle lettertypes die binnen zijn en hooguit één
    /// beeld gaan naar de videokaart. Een beeld dat er niet op past, komt in het logboek; de uitzending gaat door. Geeft of
    /// er iets nieuws is.
    pub fn ontvang(&mut self, gpu: &Gpu, renderer: &mut Renderer) -> bool {
        self.klaar.extend(self.ophaler.ontvang.try_iter());
        let mut nieuw = false;
        while let Some(Binnen { naam, bestand, dekkend }) = self.klaar.pop_front() {
            let beeld = match bestand {
                Bestand::Letter(inhoud) => {
                    match self.kast.leg_erbij(&naam, inhoud) {
                        Ok(()) => self.nieuwe_letters = true,
                        Err(e) => eprintln!("ERROR {e}"),
                    }
                    continue;
                }
                Bestand::Beeld(beeld) => beeld,
            };
            self.ruim_op(renderer);
            let id = match renderer.image(gpu, &beeld) {
                Ok(id) => id,
                Err(e) => {
                    eprintln!("ERROR {naam} staat niet op de videokaart: {e:#}");
                    continue;
                }
            };
            if dekkend {
                self.dekkend.insert(id);
            }
            let bytes = beeld.mips().iter().map(|m| m.len() as u64).sum();
            let vrij = (!self.nodig.contains(&naam)).then(Instant::now);
            self.plaatsen.insert(naam.clone(), Plaats { bytes, vrij });
            let maat = vec2(beeld.size()[0] as f32, beeld.size()[1] as f32);
            if let Some(oud) = self.beelden.insert(naam, Beeld { id, maat }) {
                self.dekkend.remove(&oud.id);
                renderer.drop_image(oud.id);
            }
            nieuw = true;
            break;
        }
        if std::mem::take(&mut self.nieuwe_letters) {
            renderer.wear_fonts(self.kast.fonts().clone());
            nieuw = true;
        }
        nieuw
    }

    /// Haalt van de videokaart wat er te veel is. Noemt een Stand het weer, dan komt het uit de eigen kopie terug.
    fn ruim_op(&mut self, renderer: &mut Renderer) {
        for naam in te_ruimen(&self.plaatsen, Instant::now()) {
            self.plaatsen.remove(&naam);
            self.gevraagd.remove(&naam);
            if let Some(oud) = self.beelden.remove(&naam) {
                self.dekkend.remove(&oud.id);
                renderer.drop_image(oud.id);
            }
        }
    }

    /// Wacht tot alles wat gevraagd is er staat, voor een opname. `false`: na `geduld` was er nog iets onderweg.
    pub fn wacht(&mut self, gpu: &Gpu, renderer: &mut Renderer, geduld: Duration) -> bool {
        let tot = Instant::now() + geduld;
        loop {
            // eerst kijken of er nog iets onderweg is, dan pas ophalen: wat ertussen binnenkomt, mist zo niet
            let onderweg = self.ophaler.onderweg();
            self.ontvang(gpu, renderer);
            if !onderweg && self.klaar.is_empty() {
                return true;
            }
            if Instant::now() > tot {
                return false;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// Of er nog iets gevraagd is dat niet op de videokaart staat.
    pub(crate) fn onderweg(&self) -> bool {
        self.ophaler.onderweg() || !self.klaar.is_empty()
    }

    pub(crate) fn is_dekkend(&self, beeld: ImageId) -> bool {
        self.dekkend.contains(&beeld)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    fn png(kleur: [u8; 4]) -> Vec<u8> {
        let mut uit = std::io::Cursor::new(Vec::new());
        image::RgbaImage::from_pixel(8, 4, image::Rgba(kleur)).write_to(&mut uit, image::ImageFormat::Png).unwrap();
        uit.into_inner()
    }

    /// Een server die één keer antwoordt met `inhoud`, en de aanvraag teruggeeft.
    fn server(inhoud: Vec<u8>) -> (String, std::thread::JoinHandle<String>) {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let adres = l.local_addr().unwrap().to_string();
        let t = std::thread::spawn(move || {
            let (mut s, _) = l.accept().unwrap();
            // Lees de hele aanvraag: sluiten met ongelezen bytes geeft een reset.
            let mut aanvraag = Vec::new();
            let mut stuk = [0u8; 256];
            while !aanvraag.windows(4).any(|w| w == b"\r\n\r\n") {
                let n = s.read(&mut stuk).unwrap();
                aanvraag.extend_from_slice(&stuk[..n]);
            }
            write!(s, "HTTP/1.0 200 OK\r\nContent-Length: {}\r\n\r\n", inhoud.len()).unwrap();
            s.write_all(&inhoud).unwrap();
            String::from_utf8_lossy(&aanvraag).into_owned()
        });
        (adres, t)
    }

    /// Wat er binnenkomt: de naam, de kleur van de eerste pixel en of het beeld dekkend is.
    fn wacht(o: &Ophaler, aantal: usize) -> Vec<(String, [u8; 4], bool)> {
        let binnen = (0..aantal).map(|_| o.ontvang.recv_timeout(Duration::from_secs(10)).expect("een bestand"));
        binnen
            .map(|b| {
                let Bestand::Beeld(beeld) = b.bestand else { panic!("geen beeld") };
                (b.naam, beeld.mips()[0][..4].try_into().unwrap(), b.dekkend)
            })
            .collect()
    }

    fn map(naam: &str) -> PathBuf {
        let map = std::env::temp_dir().join(format!("uitslagavond-heaven-{naam}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&map);
        map
    }

    #[test]
    fn een_bestand_komt_van_de_server_met_de_sleutel_en_blijft_als_kopie_zonder_server() {
        let kopie = map("kopie");
        let (rood, groen) = ([200, 0, 0, 255], [0, 200, 0, 255]);
        let naam = "logos/a.png".to_string();
        let (adres, eerste) = server(png(rood));
        let o = Ophaler::new(kopie.clone(), Some(Bron { adres, sleutel: "geheim".into() }));
        o.vraag(naam.clone());
        assert_eq!(wacht(&o, 1), [(naam.clone(), rood, true)]);
        let aanvraag = eerste.join().unwrap();
        assert!(aanvraag.starts_with("GET /api/bestand/logos/a.png "), "{aanvraag}");
        assert!(aanvraag.contains("Authorization: Bearer geheim\r\n"), "{aanvraag}");
        assert_eq!(std::fs::read(kopie.join(&naam)).unwrap(), png(rood));

        // Opnieuw gestart, en de server is weg: de kopie is er meteen.
        let weg = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().to_string();
        let o = Ophaler::new(kopie.clone(), Some(Bron { adres: weg, sleutel: "geheim".into() }));
        o.vraag(naam.clone());
        assert_eq!(wacht(&o, 1), [(naam.clone(), rood, true)]);

        // De server heeft een nieuwe versie: eerst de kopie, dan de nieuwe, die ook de kopie vervangt.
        let (adres, tweede) = server(png(groen));
        let o = Ophaler::new(kopie.clone(), Some(Bron { adres, sleutel: "geheim".into() }));
        o.vraag(naam.clone());
        assert_eq!(wacht(&o, 2), [(naam.clone(), rood, true), (naam.clone(), groen, true)]);
        tweede.join().unwrap();
        assert_eq!(std::fs::read(kopie.join(&naam)).unwrap(), png(groen));
        let _ = std::fs::remove_dir_all(&kopie);
    }

    #[test]
    fn ongebruikte_portretten_gaan_weg_en_wat_in_beeld_of_klaar_staat_nooit() {
        let nu = Instant::now() + Duration::from_secs(3600);
        let geleden = |s| Some(nu - Duration::from_secs(s));
        let foto = |vrij| Plaats { bytes: VOORRAAD / 4, vrij };
        let mut p = HashMap::new();
        for i in 0..20 {
            p.insert(format!("in-beeld-{i}"), foto(None));
        }
        assert_eq!(te_ruimen(&p, nu), Vec::<String>::new());
        for i in 1..=6 {
            p.insert(format!("oud-{i}"), foto(geleden(100 * i)));
        }
        assert_eq!(te_ruimen(&p, nu), ["oud-6", "oud-5"], "de langst ongebruikte eerst, en niet meer dan nodig");
        // een Graphic die nog uit beeld gaat, houdt haar beelden
        p.values_mut().filter(|p| p.vrij.is_some()).for_each(|p| p.vrij = geleden(1));
        assert_eq!(te_ruimen(&p, nu), Vec::<String>::new());
    }

    #[test]
    fn een_naam_buiten_de_map_wordt_niet_gevraagd() {
        let o = Ophaler::new(std::env::temp_dir(), None);
        o.vraag("../etc/passwd".into());
        assert!(!o.onderweg());
        assert!(o.ontvang.try_recv().is_err());
    }

    #[test]
    fn een_kapot_bestand_houdt_de_rest_niet_tegen_en_doorzicht_wordt_herkend() {
        let kopie = map("kapot");
        std::fs::create_dir_all(kopie.join("logos")).unwrap();
        std::fs::write(kopie.join("logos/kapot.png"), b"geen beeld").unwrap();
        std::fs::write(kopie.join("logos/glas.png"), png([255, 255, 255, 128])).unwrap();
        let o = Ophaler::new(kopie.clone(), None);
        o.vraag("logos/kapot.png".into());
        o.vraag("logos/glas.png".into());
        let binnen = wacht(&o, 1);
        assert_eq!((binnen[0].0.as_str(), binnen[0].2), ("logos/glas.png", false));
        let _ = std::fs::remove_dir_all(&kopie);
    }
}

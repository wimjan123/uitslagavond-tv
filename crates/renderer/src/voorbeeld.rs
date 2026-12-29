//! De rol Voorbeeld: draait op de regie-pc zonder venster en stuurt kleine beelden naar het dashboard. Hij heeft drie
//! beelden: de klaargezette Graphic (het Voorbeeld), de Graphic in de Ether zoals de Ether hem tekent, en het eigen beeld
//! van de Videowand (voor de Videowand-lade, #74).
//!
//! Hij tekent een beeld alleen als er iets aan verandert, en wacht niet tot het van de videokaart terug is. Staat alles
//! stil, dan doet de videokaart niets.
//!
//! Staat het Voorbeeld stil, dan tekent hij tussendoor de Miniaturen voor de keuzes op het dashboard ([`crate::miniatuur`]).
//!
//! De Ether en het Voorbeeld kunnen tegelijk door de Zaal bewegen, en de Zaal heeft voor een rustig beeld haar vorige
//! beelden nodig. Daarom heeft het Voorbeeld een eigen kant op de videokaart voor zijn Zaal.

use std::collections::VecDeque;
use std::sync::mpsc::{SyncSender, TrySendError, sync_channel};
use std::time::{Duration, Instant};

use anyhow::Result;
use gedeeld::camera::Camerapunt;
use gedeeld::kaart::Wereld;
use gedeeld::volger::{Beeldzender, Volger};
use gedeeld::{Monitor, Rol};
use heaven_render::Readbacks;

use crate::klok::{Beeldduur, Beeldklok};
use crate::miniatuur::{Maker, Stap};
use crate::opname::in_tempo;
use crate::samenstelling::{Getekend, Samensteller, Tijdstip, Werk};
use crate::uitzending::{Instelling, Kant, Mislukt, uitzendtijd};
use crate::volging::Ontvangst;

/// Grootte van de beelden voor het dashboard: scherp 720p (ADR 0005).
pub const KLEIN: [u32; 2] = [1280, 720];
/// Hoeveel beelden per seconde het Voorbeeld hooguit tekent en verstuurt: zoveel als een gewoon beeldscherm toont.
pub const PER_SECONDE: f64 = 60.0;
/// De Videowand staat meestal dicht in het dashboard. Dan is één op de zoveel beelden genoeg; na een wijziging op de wand
/// gaat hij [`WAND_VLOT`] lang op volle snelheid.
const WAND_DEELT: u32 = 12;
const WAND_VLOT: Duration = Duration::from_secs(4);
/// Zoveel beelden per Monitor mogen op hun JPEG wachten: meer, en het beeld loopt achter.
const WACHTRIJ: usize = 2;
/// Zoveel beelden per kant mogen onderweg zijn van de videokaart.
const TERUGWEG: usize = 6;
/// Kwaliteit van de JPEG (1 tot 100).
const KWALITEIT: u8 = 82;
/// Zo lang na de laatste verandering rekent hij nog elk beeld uit. Daarna kijkt hij alleen elke [`RUST_KIJKT`] of een
/// animatie verdergaat; alles wat van de server komt, begint meteen.
const DRUK: Duration = Duration::from_secs(2);
const RUST_KIJKT: Duration = Duration::from_millis(100);

/// Zo lang na het laatste nieuws van de server beweegt ook de achtergrond nog vloeiend. Daarna gaat wat eindeloos draait
/// (de zee, de Glasplaten) nog [`KALM_PER_S`] keer per seconde verder: elk beeld is weer een JPEG. Animaties, camera's en
/// video blijven op volle snelheid.
const KALM_NA: Duration = Duration::from_secs(5);
const KALM_PER_S: f64 = 12.0;

/// Tekent en verstuurt tot het programma stopt.
pub fn draai(i: &Instelling, tempo: f64) -> Result<()> {
    let mut v = Voorbeeld::open(i)?;
    in_tempo(tempo, |nu| v.beeld(nu).map(|_| true))
}

const HOOFD: usize = 0;
const ZAAL: usize = 1;

/// Een beeld op de weg terug dat geen monitor is maar een Miniatuur.
const MINIATUUR: usize = BEELDEN.len();
/// Zoveel beelden van een Miniatuur tekent hij hooguit per stap van de klok: genoeg om na nieuwe cijfers snel bij te zijn,
/// en de monitors houden hun tempo.
const MINIATUUR_STAPPEN: usize = 2;
/// Zo lang moet het Voorbeeld stilstaan voordat zijn Zaal even voor een Miniatuur is.
const ZAAL_VRIJ: Duration = Duration::from_millis(150);

struct Voorbeeld {
    volger: Volger,
    ontvangst: Ontvangst,
    klok: Beeldklok,
    duur: Beeldduur,
    /// [`HOOFD`] voor de Ether, de Videowand en alles van het Voorbeeld buiten de Zaal; [`ZAAL`] alleen met een zaalpakket.
    kanten: Vec<Leeskant>,
    /// In de volgorde van [`BEELDEN`].
    beelden: Vec<Kleinbeeld>,
    rust: Rust,
    wand: Wandtempo,
    mislukt: Mislukt,
    maker: Maker,
    /// Wanneer het Voorbeeld het laatst zijn eigen Zaal tekende.
    zaal_druk: Instant,
}

/// De plek van het Voorbeeld in [`BEELDEN`].
const VOORBEELD: usize = 0;
const BEELDEN: [(Rol, Monitor); 3] =
    [(Rol::Voorbeeld, Monitor::Voorbeeld), (Rol::Ether, Monitor::Ether), (Rol::Videowand, Monitor::Videowand)];

/// Een kant van de videokaart, met de beelden die nog terug moeten komen: welk beeld het is en zijn nummer.
struct Leeskant {
    kant: Kant,
    onderweg: VecDeque<(usize, u64)>,
}

struct Kleinbeeld {
    rol: Rol,
    samen: Samensteller,
    getekend: Getekend,
    /// Het nummer van het laatst getekende en het laatst doorgegeven beeld.
    nummer: u64,
    door: u64,
    pers: Pers,
}

impl Voorbeeld {
    fn open(i: &Instelling) -> Result<Self> {
        let volger = i.volg();
        let mut kanten = Vec::new();
        for n in HOOFD..=if i.zaal.is_some() { ZAAL } else { HOOFD } {
            let mut kant = Kant::open(i, None, n == HOOFD)?;
            let (gpu, renderer) = kant.uit.kaart();
            renderer.readbacks = Readbacks::new(gpu, KLEIN, TERUGWEG)?;
            kanten.push(Leeskant { kant, onderweg: VecDeque::new() });
        }
        let klok = Beeldklok::default();
        let leeg = kanten[HOOFD].kant.lege_stand();
        let beelden = BEELDEN.map(|(rol, monitor)| {
            let mut samen = Samensteller::nieuw(rol);
            samen.volg(&leeg, &klok);
            let pers = Pers::nieuw(monitor, volger.beeldzender());
            Kleinbeeld { rol, samen, getekend: Getekend::default(), nummer: 0, door: 0, pers }
        });
        let maker = Maker::nieuw(volger.miniatuurzender());
        Ok(Self {
            maker,
            zaal_druk: Instant::now(),
            volger,
            ontvangst: Ontvangst::default(),
            klok,
            duur: Beeldduur::default(),
            kanten,
            beelden: beelden.into(),
            rust: Rust::nieuw(Instant::now()),
            wand: Wandtempo::default(),
            mislukt: Mislukt::default(),
        })
    }

    /// Eén stap van de klok, en wat er dan te tekenen is.
    fn beeld(&mut self, nu: Instant) -> Result<()> {
        self.klok.stap(self.duur.tot(nu));
        self.haal_op();
        let eerste = self.ontvangst.huidig.is_none();
        let nieuw = self.ontvangst.ontvang(&self.volger.gebeurtenissen, self.kanten[HOOFD].kant.profiel())?;
        if let Some(vragen) = self.ontvangst.miniatuurvragen.take() {
            self.maker.volg_vragen(vragen);
        }
        if let Some(s) = self.ontvangst.huidig.as_ref().filter(|_| nieuw) {
            self.maker.nieuwe_stand();
            for k in &mut self.kanten {
                k.kant.middelen.bestanden.volg(&s.stand);
            }
            for b in &mut self.beelden {
                if eerste {
                    b.samen = Samensteller::nieuw(b.rol);
                }
                b.samen.volg(&s.stand, &self.klok);
            }
            self.wand.volg(s.stand.videowand.sinds, nu);
        }
        let mut anders = nieuw;
        for k in &mut self.kanten {
            let (gpu, renderer) = k.kant.uit.kaart();
            anders |= k.kant.middelen.bestanden.ontvang(gpu, renderer);
        }
        let punten = BEELDEN.map(|(rol, _)| self.ontvangst.punt(rol, nu));
        if !self.rust.kijk(nu, anders, punten) {
            return self.miniaturen(nu);
        }
        let mee = [true, true, self.wand.beurt(nu)];
        for kant in 0..self.kanten.len() {
            let hier: Vec<usize> = (0..BEELDEN.len()).filter(|n| mee[*n] && self.kant_van(*n, &punten) == kant).collect();
            let uitkomst = self.teken(kant, &hier, &punten, nu);
            if self.mislukt.vang(uitkomst)?.unwrap_or(true) {
                self.rust.druk(nu);
            }
        }
        self.miniaturen(nu)
    }

    /// Een paar beelden van een Miniatuur, als de kant die daarbij hoort vrij is.
    fn miniaturen(&mut self, nu: Instant) -> Result<()> {
        for _ in 0..MINIATUUR_STAPPEN {
            let Some(wereld) = self.maker.wereld(self.ontvangst.huidig.as_ref()) else { break };
            let in_zaal = wereld == Wereld::Zaal && self.kanten.len() > ZAAL;
            if in_zaal && nu.saturating_duration_since(self.zaal_druk) < ZAAL_VRIJ {
                self.maker.onderbroken();
                break;
            }
            let anderen = self.ontvangst.punt(Rol::Ether, nu);
            let Leeskant { kant, onderweg } = &mut self.kanten[if in_zaal { ZAAL } else { HOOFD }];
            if !Maker::past_erbij(&kant.uit.kaart().1.readbacks) {
                break;
            }
            let stap = match self.maker.stap(kant, &self.klok, anderen) {
                Ok(stap) => stap,
                Err(fout) => {
                    eprintln!("ERROR een Miniatuur is niet getekend: {fout:#}");
                    self.maker.mislukt();
                    if in_zaal {
                        self.beelden[VOORBEELD].getekend.geleend();
                    }
                    break;
                }
            };
            if stap != Stap::Niets && in_zaal {
                self.beelden[VOORBEELD].getekend.geleend();
            }
            match stap {
                Stap::Niets => break,
                Stap::Getekend => {}
                Stap::Terug(nummer) => onderweg.push_back((MINIATUUR, nummer)),
            }
        }
        Ok(())
    }

    fn kant_van(&self, n: usize, punten: &[Option<Camerapunt>; 3]) -> usize {
        let in_zaal = BEELDEN[n].0 == Rol::Voorbeeld && punten[n].is_none_or(|p| p.wereld == Wereld::Zaal);
        if in_zaal && self.kanten.len() > ZAAL { ZAAL } else { HOOFD }
    }

    /// Tekent van deze beelden, allemaal op deze kant, wat er veranderde. Geeft of er nog werk aan is.
    fn teken(&mut self, kant: usize, hier: &[usize], punten: &[Option<Camerapunt>; 3], nu: Instant) -> Result<bool> {
        let Leeskant { kant, onderweg } = &mut self.kanten[kant];
        if kant.uit.kaart().1.readbacks.available() < hier.len() {
            return Ok(true);
        }
        let uitzendtijd = self.rust.uitzendtijd(uitzendtijd(&self.ontvangst, nu), nu);
        let tijdstip = |n: usize| Tijdstip { klok: &self.klok, uitzendtijd, punt: punten[n] };
        let Kant { uit, zaal, middelen } = kant;
        let mut uitzichten = Vec::new();
        for &n in hier {
            uitzichten.push(self.beelden[n].samen.stap(&tijdstip(n), middelen, zaal.as_ref()));
        }
        let te_zien: Vec<_> = uitzichten.iter().flatten().copied().collect();
        let volgende = punten[BEELDEN.iter().position(|b| b.0 == Rol::Voorbeeld).unwrap_or(0)];
        let mut studios = middelen.studios(uit, self.ontvangst.huidig.as_ref(), &self.klok, volgende, &te_zien)?.into_iter();
        if let Some(melding) = middelen.trackingmelding() {
            self.volger.trackingzender().stuur(melding);
        }
        let mut werk_te_doen = false;
        for (&n, uitzicht) in hier.iter().zip(&uitzichten) {
            let b = &mut self.beelden[n];
            let studio = uitzicht.and_then(|_| studios.next()).flatten();
            let mut beeld = b.samen.beeld(&tijdstip(n), &mut kant.middelen, kant.zaal.as_ref(), studio);
            beeld.frame_mut().readbacks = vec![None];
            if kant.teken(&mut b.getekend, beeld, false)?.0 != Werk::Niets {
                b.nummer += 1;
                onderweg.push_back((n, b.nummer));
                werk_te_doen = true;
                if n == VOORBEELD {
                    self.zaal_druk = nu;
                }
            }
        }
        Ok(werk_te_doen)
    }

    /// Geeft door wat er van de videokaart terug is, zonder te wachten.
    fn haal_op(&mut self) {
        for Leeskant { kant, onderweg } in &mut self.kanten {
            let (gpu, renderer) = kant.uit.kaart();
            while let Some(terug) = renderer.readbacks.poll(gpu) {
                let Some((n, nummer)) = onderweg.pop_front() else { continue };
                if n == MINIATUUR {
                    self.maker.neem(nummer, terug.pixels.to_vec());
                    continue;
                }
                let b = &mut self.beelden[n];
                // van de andere kant kan al een nieuwer beeld binnen zijn
                if nummer > b.door {
                    b.door = nummer;
                    b.pers.neem(terug.pixels.to_vec());
                }
            }
        }
        for b in &mut self.beelden {
            b.pers.probeer();
        }
    }
}

/// Wanneer er gerekend moet worden: elk beeld zolang er iets beweegt, en anders bijna nooit.
struct Rust {
    nieuws: Instant,
    druk_tot: Instant,
    volgende: Instant,
    punten: [Option<Camerapunt>; 3],
}

impl Rust {
    fn nieuw(nu: Instant) -> Self {
        Self { nieuws: nu, druk_tot: nu + DRUK, volgende: nu, punten: [None; 3] }
    }

    fn druk(&mut self, nu: Instant) {
        self.druk_tot = nu + DRUK;
    }

    /// `anders`: er kwam iets nieuws binnen. Geeft of de beelden nu uitgerekend moeten worden.
    fn kijk(&mut self, nu: Instant, anders: bool, punten: [Option<Camerapunt>; 3]) -> bool {
        if std::mem::replace(&mut self.punten, punten) != punten || anders {
            self.nieuws = nu;
            self.druk(nu);
        }
        if nu >= self.druk_tot && nu < self.volgende {
            return false;
        }
        self.volgende = nu + RUST_KIJKT;
        true
    }

    /// De tijd voor wat eindeloos beweegt.
    fn uitzendtijd(&self, echt: f64, nu: Instant) -> f64 {
        let kalm = nu.saturating_duration_since(self.nieuws) >= KALM_NA;
        if kalm { (echt * KALM_PER_S).floor() / KALM_PER_S } else { echt }
    }
}

/// Of de Videowand dit beeld meedoet.
#[derive(Default)]
struct Wandtempo {
    sinds: Option<u64>,
    vlot_tot: Option<Instant>,
    teller: u32,
}

impl Wandtempo {
    fn volg(&mut self, sinds: u64, nu: Instant) {
        if self.sinds.replace(sinds) != Some(sinds) {
            self.vlot_tot = Some(nu + WAND_VLOT);
        }
    }

    fn beurt(&mut self, nu: Instant) -> bool {
        self.teller = (self.teller + 1) % WAND_DEELT;
        self.teller == 0 || self.vlot_tot.is_some_and(|tot| nu < tot)
    }
}

/// Maakt op een eigen draad JPEG's van de beelden van één Monitor, op volgorde.
struct Pers {
    werk: SyncSender<Vec<u8>>,
    /// Het nieuwste beeld dat nog niet in de wachtrij paste. Als er daarna niets meer beweegt, moet juist dat nog weg.
    wacht: Option<Vec<u8>>,
}

impl Pers {
    fn nieuw(monitor: Monitor, zender: Beeldzender) -> Self {
        Self::met(monitor, move |jpeg| zender.stuur(monitor, jpeg))
    }

    fn met(monitor: Monitor, stuur: impl Fn(Vec<u8>) + Send + 'static) -> Self {
        let (werk, binnen) = sync_channel::<Vec<u8>>(WACHTRIJ);
        std::thread::Builder::new()
            .name(format!("jpeg-{monitor:?}"))
            .spawn(move || {
                let mut vorige = None;
                for rgba in binnen {
                    if let Some(jpeg) = maak_jpeg(&rgba, KLEIN, &mut vorige) {
                        stuur(jpeg);
                    }
                }
            })
            .expect("een draad voor de kleine beelden");
        Self { werk, wacht: None }
    }

    fn neem(&mut self, rgba: Vec<u8>) {
        self.wacht = Some(rgba);
        self.probeer();
    }

    fn probeer(&mut self) {
        if let Some(rgba) = self.wacht.take()
            && let Err(TrySendError::Full(rgba)) = self.werk.try_send(rgba)
        {
            self.wacht = Some(rgba);
        }
    }
}

/// Een snelle vingerafdruk van de pixels: vier onafhankelijke banen (32 bytes per stap) voor
/// maximale instructie-parallelliteit op de CPU, met controle op elke byte.
fn vingerafdruk(bytes: &[u8]) -> u64 {
    const K: u64 = 0x517c_c1b7_2722_0a95;
    let meng = |h: u64, w: u64| (h.rotate_left(5) ^ w).wrapping_mul(K);
    let (blokken, staart) = bytes.as_chunks::<32>();
    let (mut h0, mut h1, mut h2, mut h3) = (0u64, 0x9e37_79b9_7f4a_7c15u64, 0xbf58_476d_1ce4_e5b9u64, 0x94d0_49bb_1331_11ebu64);
    for b in blokken {
        let w0 = u64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]);
        let w1 = u64::from_le_bytes([b[8], b[9], b[10], b[11], b[12], b[13], b[14], b[15]]);
        let w2 = u64::from_le_bytes([b[16], b[17], b[18], b[19], b[20], b[21], b[22], b[23]]);
        let w3 = u64::from_le_bytes([b[24], b[25], b[26], b[27], b[28], b[29], b[30], b[31]]);
        h0 = meng(h0, w0);
        h1 = meng(h1, w1);
        h2 = meng(h2, w2);
        h3 = meng(h3, w3);
    }
    let mut h = meng(meng(meng(h0, h1), h2), h3);
    let (delen, rest) = staart.as_chunks::<8>();
    for d in delen {
        h = meng(h, u64::from_le_bytes(*d));
    }
    for &b in rest {
        h = meng(h, u64::from(b));
    }
    h
}

/// Maakt van een vangst een JPEG, als het beeld anders is dan het vorige.
fn maak_jpeg(rgba: &[u8], [breedte, hoogte]: [u32; 2], vorige: &mut Option<u64>) -> Option<Vec<u8>> {
    let afdruk = vingerafdruk(rgba);
    if vorige.replace(afdruk) == Some(afdruk) {
        return None;
    }
    let mut jpeg = Vec::with_capacity(96 * 1024);
    let mut encoder = jpeg_encoder::Encoder::new(&mut jpeg, KWALITEIT);
    encoder.set_sampling_factor(jpeg_encoder::SamplingFactor::F_2_2);
    if let Err(e) = encoder.encode(rgba, breedte as u16, hoogte as u16, jpeg_encoder::ColorType::Rgba) {
        eprintln!("ERROR klein beeld niet te maken: {e}");
        return None;
    }
    Some(jpeg)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;

    #[test]
    fn alleen_een_ander_beeld_gaat_weg() {
        let beeld = |kleur: u8| [kleur, 0, 0, 255].repeat(32 * 16);
        let maat = [32, 16];
        let mut vorige = None;
        let jpeg = maak_jpeg(&beeld(10), maat, &mut vorige).expect("het eerste beeld");
        assert_eq!(jpeg[..2], [0xff, 0xd8]);
        assert!(maak_jpeg(&beeld(10), maat, &mut vorige).is_none(), "gelijk gebleven");
        assert!(maak_jpeg(&beeld(20), maat, &mut vorige).is_some(), "veranderd");
        assert!(maak_jpeg(&beeld(10), maat, &mut vorige).is_some(), "weer veranderd");
    }

    #[test]
    fn de_vingerafdruk_ziet_een_andere_pixel_ook_aan_het_eind() {
        let a = vec![7u8; 1003];
        for plek in [0, 500, 1002] {
            let mut b = a.clone();
            b[plek] ^= 1;
            assert_ne!(vingerafdruk(&a), vingerafdruk(&b), "{plek}");
        }
    }

    #[test]
    fn het_laatste_beeld_gaat_altijd_weg_ook_als_de_pers_achterloopt() {
        let (zend, binnen) = channel();
        let mut pers = Pers::met(Monitor::Ether, move |jpeg| {
            std::thread::sleep(Duration::from_millis(20));
            let _ = zend.send(jpeg);
        });
        let beeld = |i: u8| [i * 20, 0, 0, 255].repeat((KLEIN[0] * KLEIN[1]) as usize);
        for i in 0..10 {
            pers.neem(beeld(i));
        }
        let mut laatste = Vec::new();
        let tot = Instant::now() + Duration::from_secs(20);
        while pers.wacht.is_some() && Instant::now() < tot {
            pers.probeer();
            std::thread::sleep(Duration::from_millis(2));
        }
        drop(pers);
        while let Ok(jpeg) = binnen.recv() {
            laatste = jpeg;
        }
        assert_eq!(Some(laatste), maak_jpeg(&beeld(9), KLEIN, &mut None));
    }

    #[test]
    fn in_rust_rekent_hij_bijna_niets_en_iets_nieuws_begint_meteen() {
        let begin = Instant::now();
        let op = |ms| begin + Duration::from_millis(ms);
        let mut r = Rust::nieuw(begin);
        let geen = [None; 3];
        let beurten = |r: &mut Rust, van: u64| (0..60).filter(|i| r.kijk(op(van + i * 1000 / 60), false, geen)).count();
        assert_eq!(beurten(&mut r, 0), 60);
        assert!(beurten(&mut r, 5000) <= 10);
        assert!(r.kijk(op(6001), true, geen));
        assert_eq!(beurten(&mut r, 6010), 60);
    }

    #[test]
    fn de_achtergrond_gaat_pas_rustiger_lopen_als_er_een_tijd_niets_kwam() {
        let begin = Instant::now();
        let mut r = Rust::nieuw(begin);
        let anders = |r: &Rust, na: Duration| {
            let tijden: Vec<_> = (0..60).map(|i| r.uitzendtijd(1000.0 + f64::from(i) / 60.0, begin + na)).collect();
            tijden.windows(2).filter(|w| w[0] != w[1]).count()
        };
        assert_eq!(anders(&r, Duration::ZERO), 59);
        assert!(anders(&r, KALM_NA) <= 12);
        r.kijk(begin + KALM_NA, true, [None; 3]);
        assert_eq!(anders(&r, KALM_NA), 59);
    }

    #[test]
    fn de_videowand_gaat_na_een_wijziging_even_op_volle_snelheid() {
        let (mut w, nu) = (Wandtempo::default(), Instant::now());
        w.volg(3, nu);
        assert!((0..24).all(|_| w.beurt(nu)));
        let later = nu + WAND_VLOT;
        w.volg(3, later);
        assert_eq!((0..24).filter(|_| w.beurt(later)).count(), 2);
    }
}

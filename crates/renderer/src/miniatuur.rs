//! Miniaturen tekenen ([`gedeeld::miniatuur`]), op een kant van de videokaart die het Voorbeeld even niet gebruikt.
//!
//! De [`Maker`] werkt de vragen van de server één voor één af. Hij rekent de sleutel na met zijn eigen Stand: klopt die
//! niet, dan is de vraag of de Stand te oud, en wacht hij op een nieuwe. Een beeld van de Zaal heeft tientallen beelden
//! achter elkaar nodig voor het rustig is; wordt de kant intussen gevraagd, dan begint dat beeld later opnieuw.

use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{Sender, channel};
use std::time::{Duration, Instant};

use anyhow::Result;
use gedeeld::camera::Camerapunt;
use gedeeld::kaart::Wereld;
use gedeeld::miniatuur::{FILMMAAT, FILMSTAP, MAAT, Miniatuurvraag};
use gedeeld::volger::Miniatuurzender;
use gedeeld::{GenummerdeStand, Rol};
use heaven_render::Readbacks;

use crate::klok::Beeldklok;
use crate::layout2d::nodige_bestanden;
use crate::samenstelling::{Getekend, Samengesteld, Samensteller, Tijdstip};
use crate::uitzending::Kant;

/// Zoveel beelden moet de Zaal hetzelfde blijven voordat het beeld goed is.
const RUSTIG: u32 = 40;
/// De Kaart en de studio staan er meteen; alleen hun tekst en doeken komen een beeld later.
const ZONDER_ZAAL: u32 = 3;
/// Langer bouwt geen enkel beeld op.
const HOOGUIT: u32 = 240;
/// Elke stap telt voor zo lang op de klok, zodat wat nog groeit, zoals de meerderheidslijn, snel klaar is.
const STAP: Duration = Duration::from_millis(33);
/// Vraagt de server na zo lang nog om iets dat al verstuurd is, dan is het onderweg verloren gegaan.
const VERLOREN: Duration = Duration::from_secs(5);
/// Komt een opname zo lang niet verder, bijvoorbeeld door een beeld van de studio dat niet te lezen is, dan gaan de
/// andere voor.
const VAST: Duration = Duration::from_secs(10);

pub struct Maker {
    vragen: Vec<Miniatuurvraag>,
    /// Wat nu niet te tekenen is, tot er een nieuwe Stand of een nieuwe lijst is.
    past_niet: HashSet<String>,
    /// Wat al onderweg is naar de server, en sinds wanneer.
    af: HashMap<String, Instant>,
    nu: Option<Opname>,
    /// Telt de opnamen, zodat een beeld van een afgebroken opname niet bij de volgende komt.
    nummer: u64,
    pers: Sender<(String, Vec<Vec<u8>>)>,
}

/// Eén Miniatuur of Filmstrook in de maak.
struct Opname {
    sleutel: String,
    stand: GenummerdeStand,
    punten: Vec<Camerapunt>,
    samen: Samensteller,
    getekend: Getekend,
    klok: Beeldklok,
    /// Welk punt nu getekend wordt, en al hoeveel beelden.
    punt: usize,
    beelden: u32,
    /// Zoveel beelden komen er terug.
    aantal: usize,
    klaar: Vec<Vec<u8>>,
    /// Wanneer er het laatst iets getekend is.
    verder: Instant,
}

/// Wat een stap van de [`Maker`] deed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stap {
    Niets,
    Getekend,
    /// Er komt een beeld terug van de videokaart, voor de opname met dit nummer.
    Terug(u64),
}

impl Maker {
    pub fn nieuw(zender: Miniatuurzender) -> Self {
        let (pers, binnen) = channel::<(String, Vec<Vec<u8>>)>();
        std::thread::Builder::new()
            .name("jpeg-miniaturen".into())
            .spawn(move || {
                for (sleutel, beelden) in binnen {
                    match maak_jpeg(&beelden, crate::voorbeeld::KLEIN) {
                        Ok(jpeg) => zender.stuur(&sleutel, &jpeg),
                        Err(e) => eprintln!("ERROR Miniatuur {sleutel} niet te maken: {e}"),
                    }
                }
            })
            .expect("een draad voor de Miniaturen");
        Self { vragen: Vec::new(), past_niet: HashSet::new(), af: HashMap::new(), nu: None, nummer: 0, pers }
    }

    pub fn volg_vragen(&mut self, vragen: Vec<Miniatuurvraag>) {
        self.af.retain(|s, _| vragen.iter().any(|v| v.sleutel == *s));
        if self.nu.as_ref().is_some_and(|o| vragen.iter().all(|v| v.sleutel != o.sleutel)) {
            self.nu = None;
        }
        self.vragen = vragen;
        self.past_niet.clear();
    }

    pub fn nieuwe_stand(&mut self) {
        self.past_niet.clear();
    }

    /// In welke wereld de volgende stap tekent, of `None` als er niets te doen is. Begint zo nodig aan de volgende vraag.
    pub fn wereld(&mut self, stand: Option<&GenummerdeStand>) -> Option<Wereld> {
        if self.nu.as_ref().is_some_and(|o| o.verder.elapsed() > VAST) {
            self.mislukt();
        }
        if self.nu.is_none() {
            self.nu = self.begin(stand?);
            self.nummer += u64::from(self.nu.is_some());
        }
        let o = self.nu.as_ref()?;
        o.punten.get(o.punt).map(|p| p.wereld)
    }

    /// Bekijkt hooguit één vraag: na nieuwe cijfers past er tot de nieuwe lijst geen enkele, en ze allemaal narekenen zou
    /// de monitors laten haperen.
    fn begin(&mut self, stand: &GenummerdeStand) -> Option<Opname> {
        let onderweg = |s: &String| self.af.get(s).is_some_and(|sinds| sinds.elapsed() < VERLOREN);
        let v = self.vragen.iter().find(|v| !self.past_niet.contains(&v.sleutel) && !onderweg(&v.sleutel))?;
        let Some(m) = stand.stand.miniatuur(&v.opdracht, v.dag_ms).ok().filter(|m| m.sleutel == v.sleutel) else {
            self.past_niet.insert(v.sleutel.clone());
            return None;
        };
        let klok = Beeldklok::default();
        let mut samen = Samensteller::nieuw(Rol::Voorbeeld);
        samen.volg(&m.stand, &klok);
        // een nummer dat de server nooit geeft: de studio ziet dan dat dit een andere Stand is
        let volgnummer = u64::MAX - self.nummer;
        Some(Opname {
            aantal: m.beelden(),
            sleutel: m.sleutel,
            stand: GenummerdeStand { volgnummer, stand: m.stand },
            punten: m.punten,
            samen,
            getekend: Getekend::default(),
            klok,
            punt: 0,
            beelden: 0,
            klaar: Vec::new(),
            verder: Instant::now(),
        })
    }

    /// De kant was voor iets anders nodig: begin opnieuw aan deze opname.
    pub fn onderbroken(&mut self) {
        if let Some(o) = self.nu.as_mut().filter(|o| o.punt + o.beelden as usize > 0) {
            (o.punt, o.beelden) = (0, 0);
            o.verder = Instant::now();
            o.klaar.clear();
            o.getekend.vergeet();
            // wat nog onderweg is, hoort er niet meer bij
            self.nummer += 1;
        }
    }

    /// Tekent één beeld van de opname. `klok` en `anderen` zijn van de monitors op deze kant: de studio is van allemaal.
    pub fn stap(&mut self, kant: &mut Kant, klok: &Beeldklok, anderen: Option<Camerapunt>) -> Result<Stap> {
        let Some(o) = &mut self.nu else { return Ok(Stap::Niets) };
        let Some(punt) = o.punten.get(o.punt).copied() else { return Ok(Stap::Niets) };
        let Kant { uit, zaal, middelen } = kant;
        if o.beelden == 0 {
            middelen.bestanden.vraag(nodige_bestanden(&o.stand.stand));
        }
        if !middelen.compleet(punt.wereld) {
            return Ok(Stap::Niets);
        }
        if punt.wereld == Wereld::Zaal && zaal.is_none() {
            self.past_niet.insert(self.nu.take().expect("net gezien").sleutel);
            return Ok(Stap::Niets);
        }
        o.klok.stap(STAP);
        o.verder = Instant::now();
        o.beelden += 1;
        let nu = Tijdstip { klok: &o.klok, uitzendtijd: 0.0, punt: Some(punt) };
        let uitzicht = o.samen.stap(&nu, middelen, zaal.as_ref()).filter(|u| u.te_zien);
        let studio = match uitzicht {
            Some(u) => middelen.studios(uit, Some(&o.stand), klok, anderen, &[u])?.pop().flatten(),
            None => None,
        };
        let mut beeld = o.samen.beeld(&nu, middelen, zaal.as_ref(), studio);
        // onderweg langs een beweging is elk beeld meteen goed: het vorige lag er vlak naast
        let klaar = o.punt > 0
            || o.beelden >= HOOGUIT
            || match &beeld {
                Samengesteld::Zaal(_) => o.getekend.gelijk() + 1 >= RUSTIG,
                Samengesteld::Ander(_) => o.beelden >= ZONDER_ZAAL,
            };
        let bewaar = klaar && o.punt.is_multiple_of(FILMSTAP);
        beeld.frame_mut().readbacks = if bewaar { vec![None] } else { Vec::new() };
        kant.teken(&mut o.getekend, beeld, true)?;
        if klaar {
            o.punt += 1;
            o.beelden = 0;
        }
        Ok(if bewaar { Stap::Terug(self.nummer) } else { Stap::Getekend })
    }

    /// Een beeld van [`Stap::Terug`], op volgorde.
    pub fn neem(&mut self, nummer: u64, rgba: Vec<u8>) {
        let Some(o) = self.nu.as_mut().filter(|_| nummer == self.nummer) else { return };
        o.klaar.push(rgba);
        if o.klaar.len() == o.aantal {
            let o = self.nu.take().expect("net gezien");
            self.af.insert(o.sleutel.clone(), Instant::now());
            let _ = self.pers.send((o.sleutel, o.klaar));
        }
    }

    /// Tekenen lukte niet: sla deze over tot er iets nieuws is.
    pub fn mislukt(&mut self) {
        if let Some(o) = self.nu.take() {
            self.past_niet.insert(o.sleutel);
        }
    }

    /// Zoveel plek op de weg terug laat hij vrij voor de monitors.
    pub fn past_erbij(terugweg: &Readbacks) -> bool {
        terugweg.available() > 3
    }
}

/// Verkleint elk beeld en zet ze onder elkaar.
fn maak_jpeg(beelden: &[Vec<u8>], van: [u32; 2]) -> Result<Vec<u8>, jpeg_encoder::EncodingError> {
    let film = beelden.len() > 1;
    let naar = if film { FILMMAAT } else { MAAT };
    let rgb: Vec<u8> = beelden.iter().flat_map(|b| verklein(b, van, naar)).collect();
    let mut jpeg = Vec::with_capacity(96 * 1024);
    let mut encoder = jpeg_encoder::Encoder::new(&mut jpeg, if film { 74 } else { 86 });
    // de tekst en de Stoelen zijn klein: houd hun kleur scherp
    encoder.set_sampling_factor(if film { jpeg_encoder::SamplingFactor::F_2_2 } else { jpeg_encoder::SamplingFactor::F_1_1 });
    let hoogte = naar[1] as usize * beelden.len();
    encoder.encode(&rgb, naar[0] as u16, hoogte as u16, jpeg_encoder::ColorType::Rgb)?;
    Ok(jpeg)
}

/// Het gemiddelde van elk blok pixels. `van` is een heel aantal keer zo groot als `naar`.
fn verklein(rgba: &[u8], van: [u32; 2], naar: [u32; 2]) -> Vec<u8> {
    let deel = (van[0] / naar[0]) as usize;
    let breed = van[0] as usize;
    let mut uit = Vec::with_capacity((naar[0] * naar[1] * 3) as usize);
    for y in 0..naar[1] as usize {
        for x in 0..naar[0] as usize {
            let mut som = [0u32; 3];
            for rij in 0..deel {
                let begin = ((y * deel + rij) * breed + x * deel) * 4;
                for pixel in rgba[begin..begin + deel * 4].as_chunks::<4>().0 {
                    for k in 0..3 {
                        som[k] += u32::from(pixel[k]);
                    }
                }
            }
            let aantal = (deel * deel) as u32;
            uit.extend(som.map(|s| ((s + aantal / 2) / aantal) as u8));
        }
    }
    uit
}

#[cfg(test)]
mod tests {
    use super::*;
    use gedeeld::{Graphic, Opdracht, Stand};

    /// Een Maker zonder videokaart, en een Stand waarin titels klaar te zetten zijn. De server is er niet.
    fn proef() -> (Maker, GenummerdeStand) {
        let volger = gedeeld::volger::volg("127.0.0.1:1", "geheim", Rol::Voorbeeld);
        (Maker::nieuw(volger.miniatuurzender()), GenummerdeStand { volgnummer: 1, stand: Stand::default() })
    }

    fn vraag(stand: &GenummerdeStand, kop: &str) -> Miniatuurvraag {
        let opdracht = Opdracht::KiesGraphic { graphic: Graphic::Titelkaart { kop: kop.into(), regel: String::new() } };
        Miniatuurvraag { sleutel: stand.stand.miniatuur(&opdracht, 0).unwrap().sleutel, opdracht, dag_ms: 0 }
    }

    fn bezig(m: &Maker) -> Option<&str> {
        m.nu.as_ref().map(|o| o.sleutel.as_str())
    }

    #[test]
    fn een_vraag_die_niet_bij_deze_stand_past_wacht_en_houdt_de_rest_niet_op() {
        let (mut m, s) = proef();
        let (oud, goed) = (Miniatuurvraag { sleutel: "0".repeat(16), ..vraag(&s, "Oud") }, vraag(&s, "Goed"));
        m.volg_vragen(vec![oud, goed.clone()]);
        assert_eq!(m.wereld(Some(&s)), None, "één vraag per keer");
        assert_eq!(m.wereld(Some(&s)), Some(Wereld::Zaal));
        assert_eq!(bezig(&m), Some(goed.sleutel.as_str()));
        assert_eq!(m.wereld(None), Some(Wereld::Zaal), "wat bezig is, heeft zijn eigen Stand");
    }

    #[test]
    fn wat_niet_meer_gevraagd_wordt_stopt_en_wat_nog_gevraagd_wordt_gaat_door() {
        let (mut m, s) = proef();
        let (een, twee) = (vraag(&s, "Een"), vraag(&s, "Twee"));
        m.volg_vragen(vec![een.clone(), twee.clone()]);
        m.wereld(Some(&s));
        m.volg_vragen(vec![twee.clone(), een.clone()]);
        assert_eq!(bezig(&m), Some(een.sleutel.as_str()));
        m.volg_vragen(vec![twee.clone()]);
        assert_eq!(bezig(&m), None);
        m.wereld(Some(&s));
        assert_eq!(bezig(&m), Some(twee.sleutel.as_str()));
    }

    #[test]
    fn een_beeld_van_voor_de_onderbreking_telt_niet_mee() {
        let (mut m, s) = proef();
        m.volg_vragen(vec![vraag(&s, "Een")]);
        m.wereld(Some(&s));
        let nummer = m.nummer;
        m.nu.as_mut().unwrap().beelden = 3;
        m.onderbroken();
        let pixels = vec![0; (crate::voorbeeld::KLEIN[0] * crate::voorbeeld::KLEIN[1] * 4) as usize];
        m.neem(nummer, pixels.clone());
        assert!(m.nu.as_ref().is_some_and(|o| o.klaar.is_empty() && o.beelden == 0));
        m.neem(m.nummer, pixels);
        assert_eq!(bezig(&m), None, "klaar en verstuurd");
        assert_eq!(m.wereld(Some(&s)), None, "en niet meteen nog een keer");
    }

    #[test]
    fn verkleinen_middelt_elk_blok_en_laat_de_plek_kloppen() {
        // 4 x 2 pixels: links zwart en wit door elkaar, rechts rood
        let (z, w, r) = ([0, 0, 0, 255], [255, 255, 255, 255], [200, 0, 0, 255]);
        let beeld = [z, w, r, r, w, z, r, r].concat();
        assert_eq!(verklein(&beeld, [4, 2], [2, 1]), [128, 128, 128, 200, 0, 0]);
    }

    #[test]
    fn een_filmstrook_staat_onder_elkaar() {
        let van = [1280, 720];
        let beeld = |k: u8| [k, k, k, 255].repeat((van[0] * van[1]) as usize);
        let maat = |jpeg: &[u8]| {
            let b = image::load_from_memory(jpeg).unwrap();
            (b.width(), b.height())
        };
        assert_eq!(maat(&maak_jpeg(&[beeld(9)], van).unwrap()), (640, 360));
        assert_eq!(maat(&maak_jpeg(&[beeld(9), beeld(90), beeld(200)], van).unwrap()), (320, 540));
    }
}

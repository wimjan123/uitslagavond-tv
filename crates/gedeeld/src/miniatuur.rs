//! Miniaturen: kleine, echte beelden van wat een keuze op het dashboard klaarzet.
//!
//! Het dashboard noemt als [`Miniatuurwens`] de Opdracht achter een keuze. De server rekent met [`Stand::miniatuur`] uit
//! wat er dan klaarstaat, op een lege Zaal of Kaart: los van wat er nu in de Ether is, zodat een Miniatuur niet bij elke
//! Take verandert. De Renderer met rol Voorbeeld tekent haar als hij toch niets te doen heeft.
//!
//! De sleutel van een Miniatuur is een vingerafdruk van alles wat erop te zien is. Andere cijfers geven een andere
//! sleutel, dus een Miniatuur met oude cijfers past nooit bij de keuze van nu. De Renderer rekent de sleutel zelf na en
//! tekent alleen als hij klopt met zijn eigen Stand.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::ar::{camera_van_sleutel, studiosleutel};
use crate::camera::{BLIJF, Camerapunt, Camerastand};
use crate::cameradoel::Bestemming;
use crate::kaart::Wereld;
use crate::{Camerakeuze, Herkomst, Opdracht, Stand, VERSIE, Weigering};

/// Grootte van een Miniatuur, en van elk beeld onder elkaar in een Filmstrook.
pub const MAAT: [u32; 2] = [640, 360];
pub const FILMMAAT: [u32; 2] = [320, 180];
/// Zoveel beelden heeft de Filmstrook van een beweging, gelijk verdeeld over de hele beweging. Het dashboard speelt ze in
/// vier seconden af.
pub const FILMBEELDEN: usize = 48;
/// Van één beeld van de Filmstrook naar het volgende gaat de camera in zoveel stappen: zo blijft het beeld rustig zonder
/// dat elk beeld opnieuw hoeft op te bouwen.
pub const FILMSTAP: usize = 5;
/// Meer wensen per Werkplek neemt de server niet aan.
pub const MAX_WENSEN: usize = 80;
/// Grootste Miniatuur of Filmstrook die de server aanneemt, in bytes.
pub const MAX_BYTES: usize = 2 << 20;
/// De eerste byte van een Miniatuur over de WebSocket: na de nummers van [`crate::Monitor`]. Dan de sleutel, dan een JPEG.
pub const BYTE: u8 = 3;
const DAG_MS: u64 = 24 * 60 * 60 * 1000;

/// Een keuze waarvan de Werkplek een klein beeld wil. `id` is van de Werkplek zelf.
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq)]
#[ts(export)]
pub struct Miniatuurwens {
    pub id: String,
    pub opdracht: Opdracht,
}

/// Welke Miniatuur nu bij een wens hoort.
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq, Eq)]
#[ts(export)]
pub struct Miniatuurstatus {
    pub id: String,
    /// Voor `GET /api/miniatuur/<sleutel>`.
    pub sleutel: String,
    /// De Miniatuur is er. Anders is er nog geen Renderer die haar tekende.
    pub klaar: bool,
    /// Zoveel beelden staan er onder elkaar: 1, of meer bij een Filmstrook.
    pub beelden: u16,
}

/// Een Miniatuur die er nog niet is, voor de Renderer met rol Voorbeeld.
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq)]
#[ts(export)]
pub struct Miniatuurvraag {
    pub sleutel: String,
    pub opdracht: Opdracht,
    /// Het begin van de dag, voor een leeftijd op een Persoonskaart.
    #[ts(type = "number")]
    pub dag_ms: u64,
}

/// Wat er op een Miniatuur staat.
#[derive(Clone, Debug)]
pub struct Miniatuur {
    /// Een Stand met alleen deze keuze in het Voorbeeld.
    pub stand: Stand,
    /// Waar de camera staat. Bij een Filmstrook elke stap, en elke [`FILMSTAP`] stappen een beeld.
    pub punten: Vec<Camerapunt>,
    pub sleutel: String,
}

impl Miniatuur {
    /// Zoveel beelden staan er onder elkaar.
    pub fn beelden(&self) -> usize {
        self.punten.len().div_ceil(FILMSTAP)
    }
}

pub fn dag(tijd_ms: u64) -> u64 {
    tijd_ms - tijd_ms % DAG_MS
}

/// Een sleutel is ook een bestandsnaam: alleen kleine hexadecimale tekens.
pub fn geldige_sleutel(s: &str) -> bool {
    s.len() == 16 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

impl Stand {
    /// De Miniatuur van wat deze Opdracht klaarzet. Alleen voor Opdrachten die niets anders doen dan klaarzetten.
    pub fn miniatuur(&self, opdracht: &Opdracht, dag_ms: u64) -> Result<Miniatuur, Weigering> {
        let film = match opdracht {
            Opdracht::ZetCameraKlaar { letter: Some(_) } => true,
            Opdracht::ZetPresetKlaar { .. }
            | Opdracht::KiesGraphic { .. }
            | Opdracht::ZetKaartKlaar { .. }
            | Opdracht::ZetProvincieKlaar { .. }
            | Opdracht::ZetArKlaar { .. } => false,
            _ => return Err(Weigering::GeenMiniatuur),
        };
        let mut stand = self.clone();
        stand.wis_klaar();
        stand.wis_ether();
        stand.camera = Camerakeuze::default();
        stand.voer_uit(opdracht, &Herkomst { door: "", volgnummer: 1, tijd_ms: dag_ms })?;
        let punten = stand.miniatuurpunten(film)?;
        let sleutel = stand.miniatuursleutel(&punten);
        Ok(Miniatuur { stand, punten, sleutel })
    }

    /// Waar de camera van het Voorbeeld staat; bij `film` langs de hele beweging, als het er een is.
    fn miniatuurpunten(&self, film: bool) -> Result<Vec<Camerapunt>, Weigering> {
        let klaar = self.camera.klaar_standpunt.clone();
        let letter = klaar.or_else(|| self.klaar.as_ref().map(|k| k.standpunt().into_owned())).filter(|l| l != BLIJF);
        let letter = letter.as_deref().unwrap_or(&self.camera.standpunt);
        let punt = |stand, wereld, provincie| Camerapunt { stand, snede: 0, wereld, provincie, feed: None };
        let langs = |standen: &[Camerastand], wereld| -> Vec<Camerapunt> {
            let laatste = standen.len().saturating_sub(1);
            let stappen = (FILMBEELDEN - 1) * FILMSTAP;
            if !film || laatste < FILMBEELDEN {
                return vec![punt(standen[0], wereld, None)];
            }
            (0..=stappen).map(|i| punt(standen[laatste * i / stappen], wereld, None)).collect()
        };
        Ok(match self.cameradoel(letter).and_then(|d| d.bestemming(true)) {
            // Bewegend beeld is elke keer anders: een AR-beeld staat dan voor de eerste vaste camera.
            Some(Bestemming::Standpunt(s)) if s.wereld == Wereld::Studio && camera_van_sleutel(&s.letter).is_some() => {
                let vast = self.studio.as_ref().and_then(|t| t.standen.first()).filter(|_| !film);
                let vast = vast.and_then(|v| self.standpunt(&studiosleutel(v.nummer))).ok_or(Weigering::GeenMiniatuur)?;
                vec![punt(vast.stand, vast.wereld, None)]
            }
            Some(Bestemming::Standpunt(s)) => {
                let s = self.vrij_kaartstandpunt(s, true);
                vec![punt(s.stand, s.wereld, s.provincie)]
            }
            Some(Bestemming::Rit(r)) => langs(&r.baan().standen, r.wereld),
            Some(Bestemming::Baan { baan, .. }) => langs(&baan.standen, Wereld::Zaal),
            None => {
                let a = self.zaalprofiel.standpunt("A").ok_or(Weigering::GeenMiniatuur)?;
                vec![punt(a.stand, Wereld::Zaal, None)]
            }
        })
    }

    /// De vingerafdruk van wat er te zien is. Bij twijfel telt iets mee: dan wordt een Miniatuur hooguit een keer te veel
    /// getekend. Wat hier leeggemaakt wordt, staat al ingevuld in de Graphic, de kleuren of de camerapunten.
    fn miniatuursleutel(&self, punten: &[Camerapunt]) -> String {
        let mut s = self.clone();
        let graphic = s.klaar.as_ref().map(|k| &k.graphic);
        let eigen_cijfers = graphic.is_some_and(|g| g.cijfers().is_some());
        let zonder_iets = graphic.is_none() && s.klaar_kaartbeeld.is_none() && s.klaar_ar.is_none();
        if zonder_iets || (eigen_cijfers && punten.iter().all(|p| p.wereld == Wereld::Zaal)) {
            s.cijfers = Default::default();
            s.uitslagindeling = Default::default();
            s.kabinet.clear();
            s.coalitiecontext = None;
        }
        let sjabloon = graphic.map(|g| g.sjabloon_id().into_owned());
        s.sjablonen.retain(|b| Some(&b.sjabloon.id) == sjabloon.as_ref());
        s.studio = s.studio.filter(|_| punten.iter().any(|p| p.wereld == Wereld::Studio));
        if let Some(studio) = &mut s.studio {
            studio.laatste_camera = None;
        }
        s.avond = Default::default();
        s.kamer = Default::default();
        s.stemmingen = Default::default();
        s.stoelenplan = Default::default();
        s.zaalmelding = Default::default();
        s.uitslagvolgorde = Default::default();
        s.persoonskaart_extra = Default::default();
        s.videowand = Default::default();
        s.ronde = Default::default();
        s.camera = Default::default();
        s.coalitie_keuze = None;
        s.zaalplattegrond = None;
        s.instellingen_per_zaal.clear();
        s.presets.clear();
        s.personen.clear();
        s.standpunten.clear();
        s.cameraritten.clear();
        s.voorbeeldversie = 0;
        s.voorbeeld_door.clear();
        let wat = serde_json::to_vec(&(VERSIE, MAAT, FILMMAAT, punten, &s)).expect("de Stand is JSON");
        let afdruk = wat.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3));
        format!("{afdruk:016x}")
    }
}

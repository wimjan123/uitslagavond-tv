//! De camera in de Zaal: Standpunten, de keuze van de Regie en de camerastand die de server
//! 100 keer per seconde naar de Renderers stuurt (ADR 0002).
//!
//! Alles in de assen van Bevy, in meter: y omhoog, de Voorzitter aan de kant van +z, vak 1 aan
//! de kant van +x. De camera kantelt nooit opzij, dus draai, helling en beeldhoek zijn genoeg.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::kaart::Wereld;
use crate::onderdeel::Onderdeel;
use crate::{Graphic, Stand, Weigering};

/// Hoe vaak per seconde de server de camera uitrekent.
pub const TIKKEN_PER_SECONDE: u32 = 100;
/// Kortste en langste overgang naar een Standpunt, in seconden.
pub const DUUR_MIN: f32 = 0.5;
pub const DUUR_MAX: f32 = 6.0;
/// Na zoveel seconden stopt een Standpunt met langzaam schuiven.
pub const SCHUIVEN_S: f32 = 20.0;

/// De onzichtbare ruimte waarin de camera mag vliegen, zoals `zaal/ruimte.py` hem in Blender
/// tekende. De server rekent ermee; het dashboard tekent de wanden op de plattegrond.
pub const RUIMTE_JSON: &str = include_str!("ruimte.json");

use crate::zaalprofiel::{Cameraopstelling, Zaalprofiel, STANDAARD};

/// Waar een camera staat en waarheen hij kijkt.
#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, PartialEq)]
#[ts(export)]
pub struct Camerastand {
    /// Plek in meter.
    pub positie: [f32; 3],
    /// Draai om de verticale as in radialen. 0 kijkt langs -z (vanaf de Voorzitter de Zaal in),
    /// positief draait naar links.
    pub draai: f32,
    /// Helling in radialen, positief omhoog.
    pub helling: f32,
    /// Verticale beeldhoek in radialen, bij een beeld van 16:9.
    pub beeldhoek: f32,
}

impl Camerastand {
    /// Een stand uit graden, zoals de vaste Standpunten hieronder.
    pub fn uit_graden(positie: [f32; 3], draai: f32, helling: f32, beeldhoek: f32) -> Self {
        Camerastand {
            positie,
            draai: draai.to_radians(),
            helling: helling.to_radians(),
            beeldhoek: beeldhoek.to_radians(),
        }
    }

    /// De richting waarin de camera kijkt (lengte 1).
    pub fn vooruit(&self) -> [f32; 3] {
        let (sd, cd) = self.draai.sin_cos();
        let (sh, ch) = self.helling.sin_cos();
        [-sd * ch, sh, -cd * ch]
    }

    /// Waar een punt in beeld komt: x en y van -1 tot 1 (midden 0, rechts en boven positief) bij
    /// een beeld van 16:9. `None` als het punt achter de camera ligt.
    pub fn in_beeld(&self, punt: [f32; 3]) -> Option<[f32; 2]> {
        let v = self.vooruit();
        let (sd, cd) = self.draai.sin_cos();
        let rechts = [cd, 0.0, -sd];
        let boven = kruis(rechts, v);
        let d = [
            punt[0] - self.positie[0],
            punt[1] - self.positie[1],
            punt[2] - self.positie[2],
        ];
        let diepte = punt_maal(d, v);
        if diepte <= 0.01 {
            return None;
        }
        let th = (self.beeldhoek / 2.0).tan();
        let tw = th * 16.0 / 9.0;
        Some([
            punt_maal(d, rechts) / diepte / tw,
            punt_maal(d, boven) / diepte / th,
        ])
    }
}

fn punt_maal(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn kruis(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// Bewegen, knippen of overvloeien (Fade) naar een Standpunt of Camerarit.
#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[ts(export)]
pub enum OvergangSoort {
    #[default]
    Bewegen,
    Knippen,
    /// Zachte overvloeier (Fade) tussen het oude en nieuwe beeld (ADR 0005).
    Overvloeien,
}

/// Standaardduur van een overvloeier (Fade), in milliseconden.
pub const OVERVLOEI_STANDAARD_MS: u16 = 600;
/// Kortste en langste overvloeier, in milliseconden.
pub const OVERVLOEI_MIN_MS: u16 = 150;
pub const OVERVLOEI_MAX_MS: u16 = 3000;

/// Hoe de camera naar een Standpunt gaat.
#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, PartialEq)]
#[ts(export)]
pub struct CameraOvergang {
    pub soort: OvergangSoort,
    /// Duur in seconden, van [`DUUR_MIN`] tot [`DUUR_MAX`].
    pub duur_s: f32,
    /// 0 begint meteen op volle snelheid, 1 begint zo zacht mogelijk.
    pub zacht_starten: f32,
    /// 0 stopt abrupt, 1 komt zo zacht mogelijk tot stilstand.
    pub zacht_stoppen: f32,
}

impl Default for CameraOvergang {
    fn default() -> Self {
        CameraOvergang {
            soort: OvergangSoort::Bewegen,
            duur_s: 2.0,
            zacht_starten: 1.0,
            zacht_stoppen: 1.0,
        }
    }
}

impl CameraOvergang {
    /// De duur, binnen de grenzen.
    pub fn duur(&self) -> f32 {
        if self.duur_s.is_finite() {
            self.duur_s.clamp(DUUR_MIN, DUUR_MAX)
        } else {
            2.0
        }
    }

    /// Hoe ver de camera is (0 tot 1) na een deel `t` (0 tot 1) van de duur. Een kromme van
    /// Hermite: met zacht starten en stoppen op 1 is de snelheid aan begin en eind nul, op 0 is
    /// de beweging daar even snel als gemiddeld.
    pub fn voortgang(&self, t: f32) -> f32 {
        zachte_voortgang(t, self.zacht_starten, self.zacht_stoppen)
    }
}

/// Hoe ver een beweging is (0 tot 1) na een deel `t` (0 tot 1) van de duur, met zacht starten en
/// stoppen van 0 tot 1 (zie [`CameraOvergang::voortgang`]). Ook voor een Camerarit.
pub fn zachte_voortgang(t: f32, zacht_starten: f32, zacht_stoppen: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let m0 = 1.0 - zacht_starten.clamp(0.0, 1.0);
    let m1 = 1.0 - zacht_stoppen.clamp(0.0, 1.0);
    let (t2, t3) = (t * t, t * t * t);
    (t3 - 2.0 * t2 + t) * m0 + (-2.0 * t3 + 3.0 * t2) + (t3 - t2) * m1
}

/// Wat de camera doet als hij bij het Standpunt is.
#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, PartialEq, Default)]
#[serde(tag = "soort")]
#[ts(export)]
pub enum NaAankomst {
    /// Blijft stil staan.
    #[default]
    Stil,
    /// Schuift langzaam in één richting en stopt na [`SCHUIVEN_S`] seconden.
    Schuiven {
        /// De richting; de lengte telt niet.
        richting: [f32; 3],
        /// Snelheid in centimeter per seconde.
        cm_per_s: f32,
    },
    /// Op een statief in de virtuele studio: de camera draait en zoomt, maar gaat niet van zijn
    /// plek. Met een `beweging` zoomt hij vanzelf langzaam ([`crate::ar::studiobeweging`]).
    Statief {
        overscan: f32,
        #[serde(default)]
        beweging: crate::ar::Studiobeweging,
        #[serde(default)]
        tempo: crate::ar::Studiotempo,
    },
}

/// De toetsen voor eigen Standpunten, in de volgorde waarin een nieuw Standpunt ze krijgt.
pub const EIGEN_TOETSEN: [&str; 3] = ["J", "K", "L"];
/// Langste naam van een Standpunt, in tekens.
pub const MAX_STANDPUNTNAAM: usize = 40;

/// Een vooraf vastgelegde camerapositie in de Zaal, met een letter op het toetsenbord.
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq)]
#[ts(export)]
pub struct Standpunt {
    /// De sleutel waarmee een Sjabloon of Graphic het Standpunt kiest: "A" tot "H" voor de vaste,
    /// "E1", "E2" en verder voor eigen Standpunten. Verandert nooit.
    pub letter: String,
    pub naam: String,
    /// Een vast Standpunt kun je niet wissen of hernoemen, wel opnieuw opslaan.
    pub vast: bool,
    /// De toets van een eigen Standpunt (J, K of L), of geen: dan kies je het in de lijst of
    /// op de plattegrond. Een vast Standpunt heeft zijn letter als toets.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub toets: Option<String>,
    pub stand: Camerastand,
    #[serde(default)]
    pub overgang: CameraOvergang,
    #[serde(default)]
    pub na_aankomst: NaAankomst,
    /// De wereld van het Standpunt: de Zaal of de Kaart.
    #[serde(default)]
    #[ts(as = "Option<_>", optional)]
    pub wereld: Wereld,
    /// Op de Kaart: de Provincie die omhoog komt en de rest gedimd laat (variant B).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub provincie: Option<Onderdeel>,
}

impl Standpunt {
    /// De zes vaste Standpunten (A, S, D, F, G, H), gekozen met beelden uit de Zaal van
    /// `zaal/maak.sh`. Ze staan binnen de onzichtbare ruimte van de server.
    pub fn vaste() -> Vec<Standpunt> {
        crate::zaalprofiel::STANDAARD.standpunten.iter()
            .filter(|s| s.letter != BOVEN_HET_PANEEL).cloned().collect()
    }
}

/// Vroegere standaarden van de vaste Standpunten, als letter en stand in graden zoals in
/// [`Standpunt::vaste`]. Een Stand van een oudere versie bewaart zijn vaste Standpunten zelf;
/// staat er een nog op een vroegere standaard, dan krijgt hij die van nu
/// ([`ververs_vaste_standpunten`]).
const VORIGE_STANDAARDEN: [(&str, [f32; 3], f32, f32, f32); 5] = [
    ("A", [0.0, 4.5, 4.45], 0.0, -23.0, 99.0),
    ("A", [0.0, 4.56, 4.48], 0.0, -25.0, 96.5),
    ("A", [0.0, 10.0, 9.0], 0.0, -32.0, 58.3),
    ("A", [0.0, 10.5, 12.5], 0.0, -28.0, 48.0),
    ("G", [0.0, 4.5, -3.0], 0.0, -68.0, 80.0),
];

/// Totaal boven het paneel: de sleutel van een vast shot voor Sjablonen met een paneel onderin
/// (Twee sets vanaf y 412, Uitslag van een Stemming vanaf y 512, Zetelbalk vanaf y 646,
/// Coalitiebalk vanaf y 676). Alle 150 Stoelen staan boven elk paneel: van x 69 tot 1851 en van
/// y 79 tot 404. Bovenin staat bij die Sjablonen alleen het programmalogo. Je kiest het overal
/// waar je een Standpunt kiest; de overgang is die van een Standpunt.
pub const BOVEN_HET_PANEEL: &str = "boven-het-paneel";

/// De stand van [`BOVEN_HET_PANEEL`], in de studio zoals Standpunt A.
pub fn boven_het_paneel() -> Camerastand {
    crate::zaalprofiel::STANDAARD.standpunt(BOVEN_HET_PANEEL).expect("vast Standpunt boven het paneel").stand
}

/// Zet elk vast Standpunt dat nog op een vroegere standaard staat op de standaard van nu. Een vast
/// Standpunt dat de Regie zelf opnieuw opsloeg, blijft zoals het is.
pub fn ververs_vaste_standpunten(standpunten: &mut [Standpunt]) {
    let nu = Standpunt::vaste();
    let gelijk = |a: &Camerastand, b: &Camerastand| {
        (0..3).all(|i| (a.positie[i] - b.positie[i]).abs() < 1e-3)
            && (a.draai - b.draai).abs() < 1e-4
            && (a.helling - b.helling).abs() < 1e-4
            && (a.beeldhoek - b.beeldhoek).abs() < 1e-4
    };
    for s in standpunten.iter_mut().filter(|s| s.vast) {
        let oud = VORIGE_STANDAARDEN
            .iter()
            .any(|(l, p, d, h, b)| *l == s.letter && gelijk(&s.stand, &Camerastand::uit_graden(*p, *d, *h, *b)));
        if let Some(n) = nu.iter().find(|n| n.letter == s.letter).filter(|_| oud) {
            s.stand = n.stand;
        }
    }
}

/// Hoe ver de camera van een Stoel staat bij het shot van de Persoonskaart, in meter langs de
/// vloer, en hoeveel graden opzij van recht voor de Stoel.
const SHOT_AFSTAND: f32 = 3.3;
const SHOT_OPZIJ: f32 = 28.0;
/// Hoe hoog boven de rugleuning de camera staat, en waar hij naar kijkt (het wapen, onder de
/// bovenkant van de rugleuning). Van 0,95 m hoog, gericht op het hoofd en met de Stoel in het
/// midden, vulde het onscherpe bureaublad voor de Stoel ongeveer 40 procent van de linkerhelft
/// (council-ronde 7); van hoger (1,6 m) werd het blad alleen groter. Lager mag niet: de camera
/// blijft 30 cm boven banken en tafels (de onzichtbare ruimte van de server).
const SHOT_HOOGTE: f32 = 0.95;
const SHOT_HOOFD: f32 = -0.15;
/// Verticale beeldhoek van het shot, in graden: krap op de Stoel, met zijn buren half in beeld
/// (council-ronde 4; met 34 graden was de Stoel klein tussen veel bureaus; 26 tot ronde 7).
const SHOT_BEELDHOEK: f32 = 22.0;
/// Waar de Stoel in beeld komt: links van het midden, want de Persoonskaart staat rechts
/// (x -1 tot 1 over de breedte; de kaart begint bij 0,21).
const SHOT_PLEK_X: f32 = -0.42;
/// En hoe hoog (y -1 onderaan tot 1 bovenaan): het wapen staat lager in beeld, zodat het
/// bureaublad voor de Stoel er grotendeels onderuit valt en de onscherpe banken erachter het beeld
/// erboven vullen. Bij -0,8 kwamen de plafondspots bovenin beeld.
const SHOT_PLEK_Y: f32 = -0.65;

/// Aanschuiven: de keuze in een Sjabloon, Graphic of Preset. Bij het tonen wordt dat de sleutel
/// van het blok van de gekozen Partij ([`aanschuifsleutel`]); zonder Partij het Standpunt van de
/// soort Graphic.
pub const AANSCHUIVEN: &str = "aanschuiven";
/// Gerichte camerabewegingen naar het blok van een gekozen Partij.
pub const PARTIJ_BOOG: &str = "partij-boog";
pub const PARTIJ_INDALEN: &str = "partij-indalen";
pub const PARTIJ_LANGS: &str = "partij-langs";
pub const PARTIJ_UITZOOMEN: &str = "partij-uitzoomen";
pub const PARTIJ_VAST: &str = "partij-vast";

/// Gerichte camerabewegingen naar de Stoel van een Kamerlid op de Persoonskaart.
pub const STOEL_SHOT: &str = "stoel-shot";
pub const STOEL_AANSCHUIVEN: &str = "stoel-aanschuiven";
pub const STOEL_LANGS: &str = "stoel-langs";
pub const STOEL_INDALEN: &str = "stoel-indalen";
pub const STOEL_UITZOOMEN: &str = "stoel-uitzoomen";

/// Gerichte camerabewegingen voor de Zetelverdeling in de Zaal (alle zetels helder in beeld).
pub const ZAAL_OPBOUW: &str = "zaal-opbouw";
pub const ZAAL_VEEG: &str = "zaal-veeg";
pub const ZAAL_BOVENAF: &str = "zaal-bovenaf";
pub const ZAAL_BOOG: &str = "zaal-boog";
pub const ZAAL_ONTHULLING: &str = "zaal-onthulling";

/// Gerichte camerabewegingen voor Coalitie in de Zaal (coalitieblok en de meerderheidslijn).
pub const COALITIE_GRENS: &str = "coalitie-grens";
pub const COALITIE_LANGS: &str = "coalitie-langs";
pub const COALITIE_BOVENAF: &str = "coalitie-bovenaf";

/// Gerichte camerabewegingen voor Graphics met een breed paneel onderin (alle 150 Stoelen erboven).
pub const PANEEL_ZWEEF: &str = "paneel-zweef";
pub const PANEEL_INDALEN: &str = "paneel-indalen";

/// Camera blijft staan: de keuze in een Sjabloon, Graphic of Preset die de camera van de Ether
/// laat waar hij is bij Toon en Bijwerken, ook een Vrije camera of een lopende Camerarit. Het
/// Voorbeeld toont dan de camera van de Ether.
pub const BLIJF: &str = "blijf";

/// Zo lang duurt Aanschuiven, in seconden bij snelheid 100.
pub const AANSCHUIVEN_S: f32 = 8.0;

/// De overgang van Aanschuiven: langzaam en zacht.
pub fn aanschuif_overgang() -> CameraOvergang {
    CameraOvergang { duur_s: AANSCHUIVEN_S, ..CameraOvergang::default() }
}

/// Een camerabeweging die zich richt op het blok Stoelen van de gekozen Partij. Anders dan een
/// vaste Camerarit hangt de route af van waar die Partij in de uitslag zit.
#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, PartialEq, Eq)]
#[ts(export)]
pub enum Partijbeweging {
    /// Langzaam en zacht naar schuin voor het blok van de gekozen Partij schuiven.
    Aanschuiven,
    /// In een rustige boog voor het blok van de Partij langs draaien.
    Boog,
    /// Van hoog boven de Zaal rustig indalen op het blok van de Partij.
    Indalen,
    /// Laag langs de voorste banken van het blok glijden.
    Langs,
    /// Dichtbij beginnen op de Partij en uitzoomen tot het hele blok in beeld staat.
    Uitzoomen,
    /// Vlotte gewone overgang naar een stilstaand shot op het blok van de Partij.
    Vast,
}

impl Partijbeweging {
    pub const ALLE: [Partijbeweging; 6] = [
        Partijbeweging::Aanschuiven,
        Partijbeweging::Boog,
        Partijbeweging::Indalen,
        Partijbeweging::Langs,
        Partijbeweging::Uitzoomen,
        Partijbeweging::Vast,
    ];

    pub const fn sleutel(self) -> &'static str {
        match self {
            Partijbeweging::Aanschuiven => AANSCHUIVEN,
            Partijbeweging::Boog => PARTIJ_BOOG,
            Partijbeweging::Indalen => PARTIJ_INDALEN,
            Partijbeweging::Langs => PARTIJ_LANGS,
            Partijbeweging::Uitzoomen => PARTIJ_UITZOOMEN,
            Partijbeweging::Vast => PARTIJ_VAST,
        }
    }

    pub const fn naam(self) -> &'static str {
        match self {
            Partijbeweging::Aanschuiven => "Aanschuiven naar de Partij",
            Partijbeweging::Boog => "Boog om de Partij",
            Partijbeweging::Indalen => "Indalen op de Partij",
            Partijbeweging::Langs => "Langs de banken van de Partij",
            Partijbeweging::Uitzoomen => "Dichtbij en uitzoomen",
            Partijbeweging::Vast => "Vast shot op de Partij",
        }
    }

    pub const fn toelichting(self) -> &'static str {
        match self {
            Partijbeweging::Aanschuiven => "Schuift langzaam naar schuin voor het blok van de gekozen Partij",
            Partijbeweging::Boog => "Draait in een rustige boog voor het blok van de Partij langs",
            Partijbeweging::Indalen => "Begint hoog boven de Zaal en daalt in naar het blok van de Partij",
            Partijbeweging::Langs => "Glijdt laag langs de voorste banken van het blok",
            Partijbeweging::Uitzoomen => "Begint dicht op de Stoelen en trekt terug tot het hele blok",
            Partijbeweging::Vast => "Gaat vlot naar een stilstaand shot op het blok van de Partij",
        }
    }

    pub const fn duur_s(self) -> f32 {
        match self {
            Partijbeweging::Aanschuiven => AANSCHUIVEN_S,
            Partijbeweging::Boog => 12.0,
            Partijbeweging::Indalen => 10.0,
            Partijbeweging::Langs => 10.0,
            Partijbeweging::Uitzoomen => 10.0,
            Partijbeweging::Vast => 2.0,
        }
    }

    /// Of deze beweging een meerpuntsbaan rijdt (zoals een Camerarit) in plaats van een enkele
    /// overgang naar één eindstand.
    pub const fn is_rit(self) -> bool {
        matches!(
            self,
            Partijbeweging::Boog
                | Partijbeweging::Indalen
                | Partijbeweging::Langs
                | Partijbeweging::Uitzoomen
        )
    }

    /// De beweging bij een keuzesleutel (zoals `"aanschuiven"` of `"partij-boog"`).
    pub fn uit_sleutel(sleutel: &str) -> Option<Self> {
        Self::ALLE.into_iter().find(|b| b.sleutel() == sleutel)
    }

    /// De concrete sleutel voor het blok `van..=tot` van links naar rechts, zoals
    /// `"aanschuiven-40-65"` of `"partij-boog-40-65"`.
    pub fn doelsleutel(self, van: usize, tot: usize) -> String {
        format!("{}-{van}-{tot}", self.sleutel())
    }

    /// Beweging en plaatsen `van..=tot` bij een sleutel van [`Partijbeweging::doelsleutel`].
    pub fn uit_doelsleutel(sleutel: &str) -> Option<(Self, usize, usize)> {
        for b in Self::ALLE {
            if let Some(rest) = sleutel.strip_prefix(b.sleutel()).and_then(|r| r.strip_prefix('-')) {
                let (van, tot) = rest.split_once('-')?;
                let (van, tot) = (van.parse().ok()?, tot.parse().ok()?);
                return (van <= tot).then_some((b, van, tot));
            }
        }
        None
    }

    /// De camerastand op voortgang `t` (0 tot 1) voor het blok `van..=tot`.
    pub fn stand_op(self, van: usize, tot: usize, t: f32) -> Option<Camerastand> {
        self.stand_op_in(van, tot, t, &STANDAARD)
    }

    pub fn stand_op_in(self, van: usize, tot: usize, t: f32, profiel: &Zaalprofiel) -> Option<Camerastand> {
        let s = zachte_voortgang(t, 1.0, 1.0);
        match self {
            Partijbeweging::Aanschuiven | Partijbeweging::Vast => aanschuif_stand_in(van, tot, profiel),
            Partijbeweging::Boog => {
                let (midden, breed) = blok_midden_en_breedte(van, tot, profiel)?;
                let kant = if midden[0] >= 0.0 { -1.0 } else { 1.0 };
                let rand = (midden[0].abs() / 5.0).clamp(0.0, 1.0);
                let start = (-14.0 + 20.0 * rand) * kant;
                let eind = (14.0 + 14.0 * rand) * kant;
                Some(partij_stand_om(
                    profiel,
                    midden,
                    breed,
                    start + (eind - start) * s,
                    0.95,
                    0.50,
                    AANSCHUIF_BEELDHOEK,
                    2.5,
                    3.6,
                ))
            }
            Partijbeweging::Indalen => {
                let (midden, breed) = blok_midden_en_breedte(van, tot, profiel)?;
                let kant = if midden[0] >= 0.0 { -1.0 } else { 1.0 };
                Some(partij_stand_om(
                    profiel,
                    midden,
                    breed,
                    (18.0 + 6.0 * s) * kant,
                    2.4 - 1.5 * s,
                    0.34 + 0.16 * s,
                    48.0 - 8.0 * s,
                    2.5,
                    4.1,
                ))
            }
            Partijbeweging::Langs => partij_langs_stand(van, tot, s, profiel),
            Partijbeweging::Uitzoomen => {
                let (midden, breed) = blok_midden_en_breedte(van, tot, profiel)?;
                let kant = if midden[0] >= 0.0 { -1.0 } else { 1.0 };
                Some(partij_stand_om(
                    profiel,
                    midden,
                    breed,
                    (28.0 - 8.0 * s) * kant,
                    0.75 + 0.55 * s,
                    0.82 - 0.36 * s,
                    30.0 + 14.0 * s,
                    2.2 + 0.3 * s,
                    3.8,
                ))
            }
        }
    }

    /// De volledige baan van deze beweging (100 standen per seconde), voor ritten.
    pub fn baan(self, van: usize, tot: usize) -> Option<crate::camerarit::Ritbaan> {
        self.baan_in(van, tot, &STANDAARD)
    }

    pub fn baan_in(self, van: usize, tot: usize, profiel: &Zaalprofiel) -> Option<crate::camerarit::Ritbaan> {
        if !self.is_rit() {
            return None;
        }
        let tikken = (self.duur_s() * TIKKEN_PER_SECONDE as f32).round().max(1.0) as usize;
        let mut standen = Vec::with_capacity(tikken + 1);
        for i in 0..=tikken {
            standen.push(self.stand_op_in(van, tot, i as f32 / tikken as f32, profiel)?);
        }
        Some(crate::camerarit::Ritbaan::uit_standen(standen, false))
    }
}

/// Een camerabeweging die zich richt op de Stoel van het Kamerlid op de Persoonskaart, met de
/// Stoel steeds links van het zijpaneel.
#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, PartialEq, Eq)]
#[ts(export)]
pub enum Stoelbeweging {
    /// Vlotte overgang naar het vaste close-up shot op de Stoel, daarna stil.
    Shot,
    /// Langzaam en rustig richting de Stoel schuiven.
    Aanschuiven,
    /// Rustig zijdelings langs de Stoel glijden met diepte in de banken erachter.
    Langs,
    /// Van hoger boven de banken rustig indalen op de Stoel.
    Indalen,
    /// Dicht op de Stoel beginnen en iets terugtrekken zodat de rij eromheen zichtbaar wordt.
    Uitzoomen,
}

impl Stoelbeweging {
    pub const ALLE: [Stoelbeweging; 5] = [
        Stoelbeweging::Shot,
        Stoelbeweging::Aanschuiven,
        Stoelbeweging::Langs,
        Stoelbeweging::Indalen,
        Stoelbeweging::Uitzoomen,
    ];

    pub const fn sleutel(self) -> &'static str {
        match self {
            Stoelbeweging::Shot => STOEL_SHOT,
            Stoelbeweging::Aanschuiven => STOEL_AANSCHUIVEN,
            Stoelbeweging::Langs => STOEL_LANGS,
            Stoelbeweging::Indalen => STOEL_INDALEN,
            Stoelbeweging::Uitzoomen => STOEL_UITZOOMEN,
        }
    }

    pub const fn naam(self) -> &'static str {
        match self {
            Stoelbeweging::Shot => "Shot op de eigen Stoel",
            Stoelbeweging::Aanschuiven => "Aanschuiven naar de Stoel",
            Stoelbeweging::Langs => "Langs de Stoel glijden",
            Stoelbeweging::Indalen => "Indalen naar de Stoel",
            Stoelbeweging::Uitzoomen => "Uitzoomen vanaf de Stoel",
        }
    }

    pub const fn toelichting(self) -> &'static str {
        match self {
            Stoelbeweging::Shot => "Gaat in 2 s naar het vaste shot op de Stoel, links van de kaart",
            Stoelbeweging::Aanschuiven => "Schuift in 8 s rustig dichterbij richting de Stoel",
            Stoelbeweging::Langs => "Glijdt in 10 s zijdelings langs de Stoel met diepte in de banken",
            Stoelbeweging::Indalen => "Begint hoger boven de banken en daalt in 8 s naar de Stoel",
            Stoelbeweging::Uitzoomen => "Begint dicht op de Stoel en trekt in 8 s iets terug",
        }
    }

    pub const fn duur_s(self) -> f32 {
        match self {
            Stoelbeweging::Shot => 2.0,
            Stoelbeweging::Aanschuiven => 8.0,
            Stoelbeweging::Langs => 10.0,
            Stoelbeweging::Indalen => 8.0,
            Stoelbeweging::Uitzoomen => 8.0,
        }
    }

    pub const fn is_rit(self) -> bool {
        !matches!(self, Stoelbeweging::Shot)
    }

    /// De beweging bij een keuzesleutel (zoals `"stoel-shot"` of `"stoel-langs"`).
    pub fn uit_sleutel(sleutel: &str) -> Option<Self> {
        Self::ALLE.into_iter().find(|b| b.sleutel() == sleutel)
    }

    /// De concrete sleutel voor deze Stoel: voor [`Stoelbeweging::Shot`] blijft dat
    /// `"stoel-{vak}-{rij}-{nummer}"` ([`stoelsleutel`]), voor de andere
    /// `"{sleutel}-{vak}-{rij}-{nummer}"`.
    pub fn doelsleutel(self, stoel: crate::Stoel) -> String {
        match self {
            Stoelbeweging::Shot => stoelsleutel(stoel),
            _ => format!("{}-{}-{}-{}", self.sleutel(), stoel.vak, stoel.rij, stoel.nummer),
        }
    }

    /// Beweging en Stoel bij een sleutel van [`Stoelbeweging::doelsleutel`].
    pub fn uit_doelsleutel(sleutel: &str) -> Option<(Self, crate::Stoel)> {
        if let Some(stoel) = stoel_uit_sleutel(sleutel) {
            return Some((Stoelbeweging::Shot, stoel));
        }
        for b in Self::ALLE {
            if b == Stoelbeweging::Shot {
                continue;
            }
            if let Some(rest) = sleutel.strip_prefix(b.sleutel()).and_then(|r| r.strip_prefix('-')) {
                let stoel = parse_stoel_delen(rest)?;
                return Some((b, stoel));
            }
        }
        None
    }

    /// De camerastand op voortgang `t` (0 tot 1) gericht op deze Stoel.
    pub fn stand_op(self, stoel: crate::Stoel, t: f32) -> Option<Camerastand> {
        self.stand_op_in(stoel, t, &STANDAARD)
    }

    pub fn stand_op_in(self, stoel: crate::Stoel, t: f32, profiel: &Zaalprofiel) -> Option<Camerastand> {
        let plek = profiel.stoelen[profiel.index(stoel)?].positie;
        let s = zachte_voortgang(t, 1.0, 1.0);
        match self {
            Stoelbeweging::Shot => stand_op_stoel(plek, SHOT_AFSTAND, SHOT_OPZIJ, SHOT_HOOGTE, SHOT_BEELDHOEK, SHOT_PLEK_X, SHOT_PLEK_Y),
            Stoelbeweging::Aanschuiven => stand_op_stoel(
                plek,
                4.4 - 1.1 * s,
                24.0 + 4.0 * s,
                1.25 - 0.30 * s,
                30.0 - 8.0 * s,
                SHOT_PLEK_X,
                -0.50 - 0.15 * s,
            ),
            Stoelbeweging::Langs => stand_op_stoel(
                plek,
                SHOT_AFSTAND,
                14.0 + 26.0 * s,
                SHOT_HOOGTE,
                SHOT_BEELDHOEK,
                SHOT_PLEK_X,
                SHOT_PLEK_Y,
            ),
            Stoelbeweging::Indalen => stand_op_stoel(
                plek,
                4.3 - 1.0 * s,
                22.0 + 6.0 * s,
                2.20 - 1.25 * s,
                30.0 - 8.0 * s,
                SHOT_PLEK_X,
                -0.35 - 0.30 * s,
            ),
            Stoelbeweging::Uitzoomen => stand_op_stoel(
                plek,
                3.0 + 1.5 * s,
                30.0 - 8.0 * s,
                0.95 + 0.50 * s,
                19.0 + 13.0 * s,
                SHOT_PLEK_X,
                -0.65 + 0.20 * s,
            ),
        }
    }

    /// De volledige baan van deze beweging (100 standen per seconde), voor ritten.
    pub fn baan(self, stoel: crate::Stoel) -> Option<crate::camerarit::Ritbaan> {
        self.baan_in(stoel, &STANDAARD)
    }

    pub fn baan_in(self, stoel: crate::Stoel, profiel: &Zaalprofiel) -> Option<crate::camerarit::Ritbaan> {
        if !self.is_rit() {
            return None;
        }
        let tikken = (self.duur_s() * TIKKEN_PER_SECONDE as f32).round().max(1.0) as usize;
        let mut standen = Vec::with_capacity(tikken + 1);
        for i in 0..=tikken {
            standen.push(self.stand_op_in(stoel, i as f32 / tikken as f32, profiel)?);
        }
        Some(crate::camerarit::Ritbaan::uit_standen(standen, false))
    }
}

/// Stand gericht van `positie` op `doel` met `beeldhoek_graden`.
fn kijk_naar(positie: [f32; 3], doel: [f32; 3], beeldhoek_graden: f32) -> Camerastand {
    let d = [doel[0] - positie[0], doel[1] - positie[1], doel[2] - positie[2]];
    Camerastand {
        positie,
        draai: (-d[0]).atan2(-d[2]),
        helling: d[1].atan2(d[0].hypot(d[2])),
        beeldhoek: beeldhoek_graden.to_radians(),
    }
}

/// Vloeiende interpolatie tussen twee camerastanden (kortste hoek voor draai).
fn meng_stand(a: Camerastand, b: Camerastand, s: f32) -> Camerastand {
    use std::f32::consts::{PI, TAU};
    let draai_d = (b.draai - a.draai + PI).rem_euclid(TAU) - PI;
    Camerastand {
        positie: [0, 1, 2].map(|i| a.positie[i] + (b.positie[i] - a.positie[i]) * s),
        draai: a.draai + draai_d * s,
        helling: a.helling + (b.helling - a.helling) * s,
        beeldhoek: a.beeldhoek + (b.beeldhoek - a.beeldhoek) * s,
    }
}

impl Zaalprofiel {
    fn vorm_van_boven(&self) -> &'static str {
        match self.vliegruimte.achterwand {
            crate::zaalprofiel::Achterwand::Rond => "halve cirkel",
            crate::zaalprofiel::Achterwand::Recht => "Stoelen",
        }
    }

    fn stand_van_opstelling(&self, opstelling: &Cameraopstelling, deel: f32) -> Option<Camerastand> {
        Some(match opstelling {
            Cameraopstelling::Standpunt { letter } => self.standpunt(letter)?.stand,
            Cameraopstelling::Stand { positie, draai, helling, beeldhoek } =>
                Camerastand::uit_graden(*positie, *draai, *helling, *beeldhoek),
            Cameraopstelling::Richting { positie, doel, beeldhoek, variatie } => {
                let (positie, doel, beeldhoek) = if let Some((p, d, b)) = variatie {
                    (std::array::from_fn(|i| positie[i] + p[i] * deel),
                     std::array::from_fn(|i| doel[i] + d[i] * deel), beeldhoek + b * deel)
                } else {
                    (*positie, *doel, *beeldhoek)
                };
                kijk_naar(positie, doel, beeldhoek)
            }
        })
    }

    fn stand_op_baan(&self, sleutel: &str, t: f32, deel: f32, terugval: &str) -> Camerastand {
        if let Some(segmenten) = self.camerabewegingen.get(sleutel) {
            let t = t.clamp(0.0, 1.0);
            let mut begin = 0.0;
            for segment in segmenten {
                if t <= segment.tot
                    && let (Some(a), Some(b)) = (
                        self.stand_van_opstelling(&segment.begin, deel),
                        self.stand_van_opstelling(&segment.einde, deel),
                    )
                {
                    let [start, stop] = segment.zacht;
                    return meng_stand(a, b, zachte_voortgang((t - begin) / (segment.tot - begin), start, stop));
                }
                begin = segment.tot;
            }
        }
        self.eigen_baan(sleutel, t.clamp(0.0, 1.0), terugval)
    }

    /// Een rustige baan voor een Zaal die er zelf geen heeft, afgeleid van haar vaste Standpunten:
    /// de camera draait om het midden van de Stoelen of rijdt er langzaam heen, één kant op, en eindigt
    /// zacht.
    fn eigen_baan(&self, sleutel: &str, t: f32, eind: &str) -> Camerastand {
        let eind = self.standpunt(eind).expect("verplicht Standpunt in zaalprofiel").stand;
        let n = self.stoelen.len().max(1) as f32;
        let midden = [0, 1, 2].map(|i| self.stoelen.iter().map(|s| s.positie[i]).sum::<f32>() / n);
        // het eindkader, `graden` om de Stoelen heen gedraaid en `ver` keer zo ver weg
        let om = |graden: f32, ver: f32| {
            let hoek = graden.to_radians();
            let d = [0, 1, 2].map(|i| (eind.positie[i] - midden[i]) * ver);
            Camerastand {
                positie: [
                    midden[0] + d[0] * hoek.cos() + d[2] * hoek.sin(),
                    midden[1] + d[1],
                    midden[2] - d[0] * hoek.sin() + d[2] * hoek.cos(),
                ],
                draai: eind.draai + hoek,
                ..eind
            }
        };
        let s = zachte_voortgang(t, 1.0, 1.0);
        let van = |a: f32, b: f32| a + (b - a) * s;
        match sleutel {
            // begint meteen, tegelijk met de eerste kleuren
            ZAAL_OPBOUW => om(0.0, 1.16 - 0.16 * zachte_voortgang(t, 0.4, 1.0)),
            ZAAL_VEEG => om(van(-16.0, 0.0), 1.0),
            ZAAL_BOOG => om(van(-8.0, 8.0), 1.08),
            ZAAL_ONTHULLING => om(0.0, van(0.62, 1.0)),
            COALITIE_GRENS => om(van(-9.0, 0.0), van(0.82, 1.0)),
            COALITIE_LANGS => om(van(-20.0, 0.0), van(0.9, 1.0)),
            PANEEL_ZWEEF => om(van(-6.0, 6.0), 1.05),
            // van hoger, niet van verder weg: achter dit eindkader houdt de studio vaak meteen op
            PANEEL_INDALEN => {
                let d = [0, 1, 2].map(|i| eind.positie[i] - midden[i]);
                let (vlak, hoger) = (d[0].hypot(d[2]), van(10.0, 0.0).to_radians());
                let (hoek, straal) = (d[1].atan2(vlak) + hoger, vlak.hypot(d[1]));
                let k = straal * hoek.cos() / vlak.max(1e-3);
                Camerastand {
                    positie: [midden[0] + d[0] * k, midden[1] + straal * hoek.sin(), midden[2] + d[2] * k],
                    helling: eind.helling - hoger,
                    ..eind
                }
            }
            ZAAL_BOVENAF | COALITIE_BOVENAF => match self.standpunt("G") {
                // een Zaal zonder eigen bovenaanzicht heeft G vlak bij het eindpunt: dan zou hij stilstaan
                Some(g) if (0..3).map(|i| (g.stand.positie[i] - eind.positie[i]).powi(2)).sum::<f32>() > 1.0 => {
                    meng_stand(g.stand, eind, s)
                }
                _ => om(0.0, van(1.16, 1.0)),
            },
            _ => eind,
        }
    }
}

fn maak_gerichte_baan(duur_s: f32, stand: impl Fn(f32) -> Camerastand) -> crate::camerarit::Ritbaan {
    let tikken = (duur_s * TIKKEN_PER_SECONDE as f32).round().max(1.0) as usize;
    let standen = (0..=tikken).map(|i| stand(i as f32 / tikken as f32)).collect();
    crate::camerarit::Ritbaan::uit_standen(standen, false)
}

/// Een camerabeweging ontworpen voor de Zetelverdeling in de Zaal: alle 150 Stoelen blijven helder
/// leesbaar (tussen de kaartjes bovenin en het Opbouwlabel onderin) en links blijft altijd links.
#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, PartialEq, Eq)]
#[ts(export)]
pub enum Zaalbeweging {
    /// Een langzame push-in op het totaal, even lang als de Opbouw: begint iets verder naar achter
    /// en stopt zacht op Standpunt A als de laatste Partij haar kleur heeft.
    Opbouw,
    /// Glijdt hoog van de linkerflank naar de rechterflank en eindigt op totaaloverzicht (A).
    Veeg,
    /// Begint steil boven alle 150 Stoelen (halve cirkel) en kantelt naar totaaloverzicht (A).
    Bovenaf,
    /// Rustige studioboog waarbij alle 150 Stoelen de hele tijd volledig in beeld blijven.
    Boog,
    /// Begint lager bij de voorste banken en stijgt de studio in tot totaaloverzicht (A).
    Onthulling,
}

impl Zaalbeweging {
    pub const ALLE: [Zaalbeweging; 5] = [
        Zaalbeweging::Opbouw,
        Zaalbeweging::Veeg,
        Zaalbeweging::Bovenaf,
        Zaalbeweging::Boog,
        Zaalbeweging::Onthulling,
    ];

    pub const fn sleutel(self) -> &'static str {
        match self {
            Zaalbeweging::Opbouw => ZAAL_OPBOUW,
            Zaalbeweging::Veeg => ZAAL_VEEG,
            Zaalbeweging::Bovenaf => ZAAL_BOVENAF,
            Zaalbeweging::Boog => ZAAL_BOOG,
            Zaalbeweging::Onthulling => ZAAL_ONTHULLING,
        }
    }

    pub const fn naam(self) -> &'static str {
        match self {
            Zaalbeweging::Opbouw => "Push-in met de Opbouw",
            Zaalbeweging::Veeg => "Overzicht links naar rechts",
            Zaalbeweging::Bovenaf => "Hoog overzicht naar totaal",
            Zaalbeweging::Boog => "Rustige totaalboog",
            Zaalbeweging::Onthulling => "Studio-onthulling naar totaal",
        }
    }

    pub fn toelichting(self, profiel: &Zaalprofiel) -> String {
        let n = profiel.stoelaantal;
        let vorm = profiel.vorm_van_boven();
        match self {
            Zaalbeweging::Opbouw => "Rustige rit naar voren op het totaal, die zacht stopt als de Opbouw klaar is".into(),
            Zaalbeweging::Veeg => "Glijdt hoog van links naar rechts over de fracties en eindigt op totaaloverzicht".into(),
            Zaalbeweging::Bovenaf => format!("Begint steil boven de {vorm} (alle {n} zetels) en kantelt naar totaaloverzicht"),
            Zaalbeweging::Boog => format!("Zachte studiobeweging waarbij alle {n} zetels de hele tijd volledig in beeld blijven"),
            Zaalbeweging::Onthulling => format!("Stijgt vanuit de Zaal vloeiend de studio in naar het totaaloverzicht ({n} zetels)"),
        }
    }

    pub const fn duur_s(self) -> f32 {
        match self {
            Zaalbeweging::Opbouw => 14.0,
            Zaalbeweging::Veeg => 14.0,
            Zaalbeweging::Bovenaf => 10.0,
            Zaalbeweging::Boog => 16.0,
            Zaalbeweging::Onthulling => 10.0,
        }
    }

    pub fn uit_sleutel(sleutel: &str) -> Option<Self> {
        Self::ALLE.into_iter().find(|b| b.sleutel() == sleutel)
    }

    /// De camerastand op voortgang `t` (0 tot 1). Voor [`Zaalbeweging::Opbouw`] is dit de push-in
    /// over [`Zaalbeweging::duur_s`]; met echte zetelkleuren gebruikt de server
    /// [`Zaalbeweging::baan_voor_opbouw`], even lang als de Opbouw.
    pub fn stand_op(self, t: f32) -> Camerastand {
        self.stand_op_in(t, &STANDAARD)
    }

    pub fn stand_op_in(self, t: f32, profiel: &Zaalprofiel) -> Camerastand {
        profiel.stand_op_baan(self.sleutel(), t, 0.0, "A")
    }

    pub fn baan(self) -> crate::camerarit::Ritbaan {
        self.baan_in(&STANDAARD)
    }

    pub fn baan_in(self, profiel: &Zaalprofiel) -> crate::camerarit::Ritbaan {
        maak_gerichte_baan(self.duur_s(), |t| self.stand_op_in(t, profiel))
    }

    /// De baan duurt even lang als de Opbouw van de stoelkleuren in de Renderer.
    pub fn baan_voor_opbouw(
        stoelkleuren: &[crate::Kleur],
        per_stap_s: f32,
        wijze: crate::sjabloon::Opbouwwijze,
        profiel: &Zaalprofiel,
        modus: crate::Uitzendmodus,
    ) -> crate::camerarit::Ritbaan {
        use crate::opbouw;
        let duur = if modus == crate::Uitzendmodus::ProvincialeStaten
            && stoelkleuren.len() == profiel.stoelaantal
        {
            let naar: Vec<_> = stoelkleuren.iter().copied().map(Some).collect();
            let (stappen, _) = opbouw::stappen_langs_boog(&naar, &profiel.stoelvolgorde);
            let per_stap = opbouw::tijd_per_boog(&stappen, per_stap_s, wijze);
            opbouw::duur_langs_boog(&stappen, per_stap, wijze)
        } else {
            opbouw::duur(stoelkleuren, per_stap_s.clamp(0.2, 10.0), wijze).max(2.0)
        };
        maak_gerichte_baan(duur, |t| Self::Opbouw.stand_op_in(t, profiel))
    }
}

/// Een camerabeweging voor Coalitie in de Zaal: richt op het coalitieblok links en de meerderheidsgrens.
#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, PartialEq, Eq)]
#[ts(export)]
pub enum Coalitiebeweging {
    /// Begint boven het coalitieblok links en opent naar de gloeiende meerderheidslijn.
    Grens,
    /// Glijdt vanaf de linkerflank over de coalitiepartijen richting de meerderheidslijn en totaaloverzicht.
    Langs,
    /// Steil studio-bovenaanzicht met de meerderheidslijn recht door het midden, kantelend naar totaaloverzicht.
    Bovenaf,
}

impl Coalitiebeweging {
    pub const ALLE: [Coalitiebeweging; 3] = [
        Coalitiebeweging::Grens,
        Coalitiebeweging::Langs,
        Coalitiebeweging::Bovenaf,
    ];

    pub const fn sleutel(self) -> &'static str {
        match self {
            Coalitiebeweging::Grens => COALITIE_GRENS,
            Coalitiebeweging::Langs => COALITIE_LANGS,
            Coalitiebeweging::Bovenaf => COALITIE_BOVENAF,
        }
    }

    pub fn naam(self, profiel: &Zaalprofiel) -> String {
        let n = profiel.meerderheid;
        match self {
            Coalitiebeweging::Grens => format!("Coalitie richting de {n}-grens"),
            Coalitiebeweging::Langs => "Langs het coalitieblok naar totaal".into(),
            Coalitiebeweging::Bovenaf => format!("Hoog op coalitie en {n}-lijn"),
        }
    }

    pub fn toelichting(self, profiel: &Zaalprofiel) -> String {
        let n = profiel.meerderheid;
        let vorm = profiel.vorm_van_boven();
        match self {
            Coalitiebeweging::Grens => format!("Richt op het coalitieblok links en opent naar de {n}-meerderheidslijn in het midden"),
            Coalitiebeweging::Langs => "Glijdt vanaf de linkerflank langs de coalitiepartijen naar het overzicht".into(),
            Coalitiebeweging::Bovenaf => format!("Begint steil boven de {vorm} met de {n}-lijn en kantelt naar totaaloverzicht"),
        }
    }

    pub const fn duur_s(self) -> f32 {
        match self {
            Coalitiebeweging::Grens => 10.0,
            Coalitiebeweging::Langs => 12.0,
            Coalitiebeweging::Bovenaf => 10.0,
        }
    }

    pub fn uit_sleutel(sleutel: &str) -> Option<Self> {
        Self::ALLE.into_iter().find(|b| b.sleutel() == sleutel)
    }

    /// De camerastand op voortgang `t` (0 tot 1) voor een coalitie van `zetels` zetels (0..=150).
    pub fn stand_op(self, zetels: u16, t: f32) -> Camerastand {
        self.stand_op_in(zetels, t, &STANDAARD)
    }

    pub fn stand_op_in(self, zetels: u16, t: f32, profiel: &Zaalprofiel) -> Camerastand {
        let referentie = (profiel.stoelaantal as f32 * 0.8).max(1.0);
        let deel = f32::from(zetels).clamp(referentie / 12.0, referentie) / referentie;
        profiel.stand_op_baan(self.sleutel(), t, deel, "A")
    }

    pub fn baan(self, zetels: u16) -> crate::camerarit::Ritbaan {
        self.baan_in(zetels, &STANDAARD)
    }

    pub fn baan_in(self, zetels: u16, profiel: &Zaalprofiel) -> crate::camerarit::Ritbaan {
        maak_gerichte_baan(self.duur_s(), |t| self.stand_op_in(zetels, t, profiel))
    }
}

/// Een camerabeweging voor Graphics met een breed paneel onderin (Zetelbalk, Twee sets,
/// Coalitiebalk, Uitslag van een Stemming): alle 150 Stoelen blijven de hele rit boven het paneel.
#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, PartialEq, Eq)]
#[ts(export)]
pub enum Paneelbeweging {
    /// Zachte horizontale studiobeweging hoog boven het onderste paneel.
    Zweef,
    /// Daalt rustig in tot alle 150 Stoelen strak boven het paneel staan.
    Indalen,
}

impl Paneelbeweging {
    pub const ALLE: [Paneelbeweging; 2] = [Paneelbeweging::Zweef, Paneelbeweging::Indalen];

    pub const fn sleutel(self) -> &'static str {
        match self {
            Paneelbeweging::Zweef => PANEEL_ZWEEF,
            Paneelbeweging::Indalen => PANEEL_INDALEN,
        }
    }

    pub const fn naam(self) -> &'static str {
        match self {
            Paneelbeweging::Zweef => "Rustig zweven boven het paneel",
            Paneelbeweging::Indalen => "Indalen boven het paneel",
        }
    }

    pub fn toelichting(self, profiel: &Zaalprofiel) -> String {
        let n = profiel.stoelaantal;
        match self {
            Paneelbeweging::Zweef => format!("Zachte studiobeweging waarbij alle {n} zetels boven het paneel blijven"),
            Paneelbeweging::Indalen => format!("Komt van hoger overzicht omlaag tot alle {n} zetels strak boven het paneel staan"),
        }
    }

    pub const fn duur_s(self) -> f32 {
        match self {
            Paneelbeweging::Zweef => 16.0,
            Paneelbeweging::Indalen => 10.0,
        }
    }

    pub fn uit_sleutel(sleutel: &str) -> Option<Self> {
        Self::ALLE.into_iter().find(|b| b.sleutel() == sleutel)
    }

    pub fn stand_op(self, t: f32) -> Camerastand {
        self.stand_op_in(t, &STANDAARD)
    }

    pub fn stand_op_in(self, t: f32, profiel: &Zaalprofiel) -> Camerastand {
        profiel.stand_op_baan(self.sleutel(), t, 0.0, BOVEN_HET_PANEEL)
    }

    pub fn baan(self) -> crate::camerarit::Ritbaan {
        self.baan_in(&STANDAARD)
    }

    pub fn baan_in(self, profiel: &Zaalprofiel) -> crate::camerarit::Ritbaan {
        maak_gerichte_baan(self.duur_s(), |t| self.stand_op_in(t, profiel))
    }
}

/// Welke Standpunten en camerabewegingen bij een soort Graphic of Sjabloon passen, zodat de Regie
/// nooit per ongeluk een standpunt kiest dat achter een paneel valt of een uitgelichte Partij of
/// persoon mist.
#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, PartialEq, Eq)]
#[ts(export)]
pub enum CameraProfiel {
    /// Partij uitgelicht (of eigen Sjabloon dat één Partij uitlicht): gerichte bewegingen naar
    /// die Partij en overzichten van de hele Zaal (A, G).
    Partij,
    /// Persoonskaart van een Kamerlid met een Stoel: alleen gerichte bewegingen naar die Stoel
    /// (met de Stoel links van het zijpaneel).
    PersoonMetStoel,
    /// Persoonskaart zonder Stoel (eigen persoon of Kamerlid zonder Stoel): rustige Zaal-shots
    /// zonder katheder of paneelstandpunt.
    PersoonZonderStoel,
    /// Het Sjabloon Persoonskaart in Vormgeving: zowel stoelbewegingen (voor Kamerleden met Stoel)
    /// als rustige Zaal-shots (voor personen zonder Stoel).
    PersoonSjabloon,
    /// Zetelverdeling in de Zaal: overzichten waarin alle 150 Stoelen passen.
    HeleZaal,
    /// Coalitie in de Zaal: overzichten van de hele Zaal plus de Linkerflank op het coalitieblok.
    CoalitieZaal,
    /// Graphics met een breed paneel onderin (Zetelbalk, Twee sets naast elkaar, Coalitiebalk,
    /// Uitslag van een Stemming): Totaal boven het paneel en hoge overzichten.
    BovenPaneel,
    /// Graphics met een schermvullend paneel op een donkere Zaal (Uitslag per Partij, Winst en
    /// verlies, Fracties voor en tegen, Hoofdelijke stemming).
    GrootPaneel,
    /// Titelkaart en algemene eigen Sjablonen zonder uitgelichte Partij of paneel onderin.
    Algemeen,
    /// Eigen Sjabloon met een gekozen Partij: algemene Zaal-shots én partijbewegingen.
    AlgemeenMetPartij,
    /// Een uitslag-Sjabloon met een set van een Provincie: over de Kaart, met de vaste
    /// Kaart-Standpunten en eigen Standpunten en Cameraritten op de Kaart.
    Kaart,
}

/// De sleutels van de 14 vaste Kaart-Standpunten ([`crate::kaart::vaste_standpunten`]).
pub const KAART_STANDPUNTEN: [&str; 14] = [
    "kaart-NL", "kaart-NL-paneel", "kaart-PV20", "kaart-PV21", "kaart-PV22", "kaart-PV23", "kaart-PV24",
    "kaart-PV25", "kaart-PV26", "kaart-PV27", "kaart-PV28", "kaart-PV29", "kaart-PV30", "kaart-PV31",
];

impl CameraProfiel {
    pub const ALLE: [CameraProfiel; 11] = [
        CameraProfiel::Partij,
        CameraProfiel::PersoonMetStoel,
        CameraProfiel::PersoonZonderStoel,
        CameraProfiel::PersoonSjabloon,
        CameraProfiel::HeleZaal,
        CameraProfiel::CoalitieZaal,
        CameraProfiel::BovenPaneel,
        CameraProfiel::GrootPaneel,
        CameraProfiel::Algemeen,
        CameraProfiel::AlgemeenMetPartij,
        CameraProfiel::Kaart,
    ];

    /// De vaste Standpunten (uit A, S, D, F, G, H) die bij dit profiel passen.
    pub const fn vaste_standpunten(self) -> &'static [&'static str] {
        match self {
            CameraProfiel::Partij => &["A", "G"],
            CameraProfiel::PersoonMetStoel => &[],
            CameraProfiel::PersoonZonderStoel | CameraProfiel::PersoonSjabloon => &["S", "D", "F", "A"],
            CameraProfiel::HeleZaal => &["A", "G"],
            CameraProfiel::CoalitieZaal => &["A", "D", "G"],
            CameraProfiel::BovenPaneel => &["G"],
            CameraProfiel::GrootPaneel => &["G", "A"],
            CameraProfiel::Algemeen | CameraProfiel::AlgemeenMetPartij => &["A", "S", "D", "F", "G", "H"],
            CameraProfiel::Kaart => &KAART_STANDPUNTEN,
        }
    }

    /// De vaste Cameraritten (uit Q, W, E, T, Y, U) die bij dit profiel passen.
    pub const fn vaste_ritten(self) -> &'static [&'static str] {
        match self {
            CameraProfiel::Partij | CameraProfiel::PersoonMetStoel => &[],
            CameraProfiel::PersoonZonderStoel | CameraProfiel::PersoonSjabloon => &["W", "T", "E"],
            CameraProfiel::HeleZaal | CameraProfiel::CoalitieZaal => &["Q", "Y"],
            CameraProfiel::BovenPaneel => &[],
            CameraProfiel::GrootPaneel => &["E", "W", "T"],
            CameraProfiel::Algemeen | CameraProfiel::AlgemeenMetPartij => &["Q", "W", "E", "T", "Y", "U"],
            CameraProfiel::Kaart => &[],
        }
    }

    pub const fn mag_boven_het_paneel(self) -> bool {
        matches!(self, CameraProfiel::BovenPaneel)
    }

    pub const fn mag_partijbeweging(self) -> bool {
        matches!(self, CameraProfiel::Partij | CameraProfiel::AlgemeenMetPartij)
    }

    pub const fn mag_stoelbeweging(self) -> bool {
        matches!(self, CameraProfiel::PersoonMetStoel | CameraProfiel::PersoonSjabloon)
    }

    pub const fn mag_zaalbeweging(self) -> bool {
        matches!(self, CameraProfiel::HeleZaal)
    }

    pub const fn mag_coalitiebeweging(self) -> bool {
        matches!(self, CameraProfiel::CoalitieZaal)
    }

    pub const fn mag_paneelbeweging(self) -> bool {
        matches!(self, CameraProfiel::BovenPaneel)
    }

    /// Of eigen Standpunten en eigen Cameraritten bij dit profiel mogen. Bij een uitgelichte
    /// Partij of Persoonskaart met Stoel niet: die moeten de gekozen Partij of Stoel volgen.
    pub const fn mag_eigen(self) -> bool {
        !matches!(self, CameraProfiel::Partij | CameraProfiel::PersoonMetStoel)
    }

    /// Korte uitleg voor in een weigering als een gekozen camera niet bij dit profiel past.
    pub const fn uitleg(self) -> &'static str {
        match self {
            CameraProfiel::Partij => "kies een beweging naar de Partij of een overzicht van de Zaal (A of G)",
            CameraProfiel::PersoonMetStoel => "kies een beweging naar de Stoel van het Kamerlid",
            CameraProfiel::PersoonZonderStoel => "kies een rustig Zaal-standpunt zonder katheder of paneelstandpunt",
            CameraProfiel::PersoonSjabloon => "kies een beweging naar de Stoel of een rustig Zaal-standpunt",
            CameraProfiel::HeleZaal => "kies een Zetelverdeling-beweging of een volledig overzicht van de Zaal (A, G, Q of Y)",
            CameraProfiel::CoalitieZaal => "kies een Coalitie-beweging, een overzicht van de Zaal of de Linkerflank",
            CameraProfiel::BovenPaneel => "kies Totaal boven het paneel, een beweging boven het paneel of Bovenaf (G)",
            CameraProfiel::GrootPaneel => "kies een overzicht of rustige rit voor achter het paneel",
            CameraProfiel::Algemeen => "kies een algemeen Standpunt of een Camerarit",
            CameraProfiel::AlgemeenMetPartij => "kies een beweging naar de Partij, een Standpunt of een Camerarit",
            CameraProfiel::Kaart => "kies een Standpunt op de Kaart",
        }
    }
}

/// De sleutel van Aanschuiven naar de Stoelen op plaats `van` tot en met `tot` van links naar
/// rechts ([`crate::uitslagindeling::stoelen_van_links_naar_rechts`]), zoals "aanschuiven-40-65".
pub fn aanschuifsleutel(van: usize, tot: usize) -> String {
    Partijbeweging::Aanschuiven.doelsleutel(van, tot)
}

/// De plaatsen van links naar rechts bij een sleutel van [`aanschuifsleutel`].
pub fn aanschuif_uit_sleutel(sleutel: &str) -> Option<(usize, usize)> {
    match Partijbeweging::uit_doelsleutel(sleutel) {
        Some((Partijbeweging::Aanschuiven, van, tot)) => Some((van, tot)),
        _ => None,
    }
}

/// Het midden en de halve breedte van het blok Stoelen `van..=tot`.
fn blok_midden_en_breedte(van: usize, tot: usize, profiel: &Zaalprofiel) -> Option<([f32; 3], f32)> {
    let plekken: Vec<[f32; 3]> = profiel.stoelvolgorde.get(van..=tot)?.iter().map(|&i| profiel.stoelen[i].positie).collect();
    if plekken.is_empty() {
        return None;
    }
    let n = plekken.len() as f32;
    let midden: [f32; 3] = std::array::from_fn(|k| plekken.iter().map(|p| p[k]).sum::<f32>() / n);
    let breed = plekken
        .iter()
        .map(|p| (p[0] - midden[0]).hypot(p[2] - midden[2]))
        .fold(0.0_f32, f32::max)
        .max(0.8);
    Some((midden, breed))
}

/// Een camerastand gericht op het midden van een partijblok, vanuit de richting van de Voorzitter
/// gedraaid over `opzij_graden`.
#[allow(clippy::too_many_arguments)]
fn partij_stand_om(
    profiel: &Zaalprofiel,
    midden: [f32; 3],
    breed: f32,
    opzij_graden: f32,
    hoogte: f32,
    vulling: f32,
    beeldhoek_graden: f32,
    min_afstand: f32,
    max_hoogte: f32,
) -> Camerastand {
    let [x, z] = aanschuif_vanaf(profiel);
    let recht = [x - midden[0], z - midden[2]];
    let (s, c) = opzij_graden.to_radians().sin_cos();
    let naar = [recht[0] * c - recht[1] * s, recht[0] * s + recht[1] * c];
    let lengte = naar[0].hypot(naar[1]).max(1e-3);
    let beeldhoek = beeldhoek_graden.to_radians();
    let horizontaal = 2.0 * ((beeldhoek / 2.0).tan() * 16.0 / 9.0).atan();
    let mut afstand = (breed / (horizontaal / 2.0 * vulling).tan()).clamp(min_afstand, (lengte * 0.85).max(min_afstand));
    // blijf ruim voor de voorwand van de Zaal (voor_diepte = 4,50 m)
    if naar[1] > 1e-3 {
        let max_voor = ((aanschuif_voor_z(profiel) - midden[2]) * lengte / naar[1]).max(min_afstand);
        afstand = afstand.min(max_voor);
    }
    let positie = [
        midden[0] + naar[0] / lengte * afstand,
        (midden[1] + hoogte + 0.12 * afstand).clamp(2.0, max_hoogte),
        midden[2] + naar[1] / lengte * afstand,
    ];
    let d = [midden[0] - positie[0], midden[1] - 0.2 - positie[1], midden[2] - positie[2]];
    Camerastand {
        positie,
        draai: (-d[0]).atan2(-d[2]),
        helling: d[1].atan2(d[0].hypot(d[2])),
        beeldhoek,
    }
}

/// Laag langs de voorzijde van het blok van een Partij glijden, van de linkerrand naar de
/// rechterrand van haar Stoelen.
fn partij_langs_stand(van: usize, tot: usize, s: f32, profiel: &Zaalprofiel) -> Option<Camerastand> {
    let plekken: Vec<[f32; 3]> = profiel.stoelvolgorde.get(van..=tot)?.iter().map(|&i| profiel.stoelen[i].positie).collect();
    if plekken.is_empty() {
        return None;
    }
    let n = plekken.len();
    let gem = |slice: &[[f32; 3]]| -> [f32; 3] {
        let len = slice.len() as f32;
        std::array::from_fn(|k| slice.iter().map(|p| p[k]).sum::<f32>() / len)
    };
    let midden = gem(&plekken);
    let k = (n / 4).max(1);
    let links = gem(&plekken[..k]);
    let rechts = gem(&plekken[n - k..]);
    let breed = plekken
        .iter()
        .map(|p| (p[0] - midden[0]).hypot(p[2] - midden[2]))
        .fold(0.0_f32, f32::max)
        .max(0.8);
    let mix = |a: [f32; 3], b: [f32; 3], u: f32| std::array::from_fn(|i| a[i] + (b[i] - a[i]) * u);
    let start_doel = mix(links, midden, 0.35);
    let eind_doel = mix(rechts, midden, 0.35);
    let doel = mix(start_doel, eind_doel, s);
    let kant = if doel[0] >= 0.0 { -1.0 } else { 1.0 };
    let [x, z] = aanschuif_vanaf(profiel);
    let recht = [x - doel[0], z - doel[2]];
    let opzij = (12.0 + 22.0 * s) * kant;
    let (sn, cs) = opzij.to_radians().sin_cos();
    let naar = [recht[0] * cs - recht[1] * sn, recht[0] * sn + recht[1] * cs];
    let lengte = naar[0].hypot(naar[1]).max(1e-3);
    let mut afstand = (breed * 0.85 + 2.2).clamp(2.8, (lengte * 0.80).max(2.8));
    if naar[1] > 1e-3 {
        let max_voor = ((aanschuif_voor_z(profiel) - doel[2]) * lengte / naar[1]).max(2.5);
        afstand = afstand.min(max_voor);
    }
    let positie = [
        doel[0] + naar[0] / lengte * afstand,
        (doel[1] + 0.85 + 0.08 * afstand).clamp(2.0, 3.2),
        doel[2] + naar[1] / lengte * afstand,
    ];
    let d = [doel[0] - positie[0], doel[1] - 0.15 - positie[1], doel[2] - positie[2]];
    Some(Camerastand {
        positie,
        draai: (-d[0]).atan2(-d[2]),
        helling: d[1].atan2(d[0].hypot(d[2])),
        beeldhoek: 38.0f32.to_radians(),
    })
}

/// Waar Aanschuiven eindigt: schuin van voren op het blok, vanaf de kant van de Voorzitter, zo ver
/// dat het hele blok in beeld past, en hoog genoeg om over de banken ervoor te kijken.
pub fn aanschuif_stand(van: usize, tot: usize) -> Option<Camerastand> {
    aanschuif_stand_in(van, tot, &STANDAARD)
}

fn aanschuif_stand_in(van: usize, tot: usize, profiel: &Zaalprofiel) -> Option<Camerastand> {
    let (midden, breed) = blok_midden_en_breedte(van, tot, profiel)?;
    let kant = if midden[0] >= 0.0 { -1.0 } else { 1.0 };
    Some(partij_stand_om(
                    profiel,        midden,
        breed,
        kant * AANSCHUIF_OPZIJ,
        AANSCHUIF_HOOGTE,
        AANSCHUIF_VULLING,
        AANSCHUIF_BEELDHOEK,
        2.5,
        3.6,
    ))
}

fn aanschuif_vanaf(profiel: &Zaalprofiel) -> [f32; 2] {
    let [x, _, z] = profiel.vliegruimte.route_midden;
    profiel.aanschuif_vanaf.unwrap_or([x, z])
}

fn aanschuif_voor_z(profiel: &Zaalprofiel) -> f32 {
    profiel.aanschuif_voor_z.unwrap_or(profiel.vliegruimte.voor_diepte - 0.3)
}
/// Zoveel graden draait Aanschuiven van recht voor het blok naar de middenlijn van de Zaal, en zo
/// hoog boven het blok staat de camera (plus een deel van de afstand). Recht van voren en hoog
/// (1,2 m plus 0,18 van de afstand) keek hij op de rijen als op een plat vlak met de muur in het
/// bovenste derde (council-ronde 5); schuin en lager lopen de rijen in de diepte af.
const AANSCHUIF_OPZIJ: f32 = 24.0;
const AANSCHUIF_HOOGTE: f32 = 0.9;
/// De verticale beeldhoek van Aanschuiven, in graden.
const AANSCHUIF_BEELDHOEK: f32 = 40.0;
/// Welk deel van de breedte van het beeld het blok vult.
const AANSCHUIF_VULLING: f32 = 0.5;

/// De sleutel waarmee een Graphic de camera naar het shot van een Stoel stuurt, zoals
/// "stoel-3-2-1". Die kies je overal waar je een Standpunt kiest; de overgang is die van een
/// Standpunt ([`CameraOvergang::default`]).
pub fn stoelsleutel(stoel: crate::Stoel) -> String {
    format!("stoel-{}-{}-{}", stoel.vak, stoel.rij, stoel.nummer)
}

fn parse_stoel_delen(rest: &str) -> Option<crate::Stoel> {
    let mut d = rest.split('-').map(str::parse::<u8>);
    let stoel = crate::Stoel { vak: d.next()?.ok()?, rij: d.next()?.ok()?, nummer: d.next()?.ok()? };
    (d.next().is_none() && stoel.vak > 0 && stoel.rij > 0 && stoel.nummer > 0).then_some(stoel)
}

/// De Stoel bij een sleutel van [`stoelsleutel`].
pub fn stoel_uit_sleutel(sleutel: &str) -> Option<crate::Stoel> {
    parse_stoel_delen(sleutel.strip_prefix("stoel-")?)
}

/// Een camerastand gericht op een Stoel, vanaf schuin voor de Stoel naar de middenlijn van de Zaal,
/// zodat de Stoel op `(plek_x, plek_y)` in beeld staat (links van het zijpaneel van de Persoonskaart).
fn stand_op_stoel(
    p: [f32; 3],
    afstand: f32,
    opzij_graden: f32,
    hoogte: f32,
    beeldhoek_graden: f32,
    plek_x: f32,
    plek_y: f32,
) -> Option<Camerastand> {
    // recht voor de Stoel: naar het midden van de Zaal
    let r = (p[0] * p[0] + p[2] * p[2]).sqrt().max(1e-3);
    let voor = [-p[0] / r, -p[2] / r];
    // schuin: opzij naar de middenlijn van de Zaal (x = 0), zodat de camera binnen blijft
    let kant = if p[0] >= 0.0 { -1.0 } else { 1.0 };
    let (s, c) = (kant * opzij_graden).to_radians().sin_cos();
    let richting = [voor[0] * c - voor[1] * s, voor[0] * s + voor[1] * c];
    let positie = [
        p[0] + richting[0] * afstand,
        (p[1] + hoogte).clamp(1.75, 4.1),
        p[2] + richting[1] * afstand,
    ];
    let doel = [p[0], p[1] + SHOT_HOOFD, p[2]];
    let d = [doel[0] - positie[0], doel[1] - positie[1], doel[2] - positie[2]];
    let vlak = (d[0] * d[0] + d[2] * d[2]).sqrt();
    let beeldhoek = beeldhoek_graden.to_radians();
    // de camera draait zoveel naar rechts dat de Stoel op plek_x komt
    let opzij = (-plek_x * (beeldhoek / 2.0).tan() * 16.0 / 9.0).atan();
    Some(Camerastand {
        positie,
        draai: (-d[0]).atan2(-d[2]) - opzij,
        helling: d[1].atan2(vlak) - (plek_y * (beeldhoek / 2.0).tan()).atan(),
        beeldhoek,
    })
}

/// Het shot van de Persoonskaart op een Stoel: schuin van voren, van de kant van het midden van
/// de Zaal waar het Kamerlid naartoe kijkt, met de Stoel links in beeld (de kaart staat rechts).
/// Het is een stand als die van een Standpunt; de server rekent de overgang erheen uit.
pub fn shot_op_stoel(stoel: crate::Stoel) -> Option<Camerastand> {
    Stoelbeweging::Shot.stand_op(stoel, 1.0)
}

impl Standpunt {
    /// De toets op het toetsenbord: de letter van een vast Standpunt, J, K of L, of geen.
    pub fn toets(&self) -> Option<&str> {
        if self.vast && self.wereld == Wereld::Zaal { Some(&self.letter) } else { self.toets.as_deref() }
    }

    /// Hoe de Regie het Standpunt herkent, zoals "Standpunt J (Close-up)".
    fn kenmerk(&self) -> String {
        format!("Standpunt {} ({})", self.toets().unwrap_or(&self.letter), self.naam)
    }
}

/// Waar een Standpunt gebruikt wordt; zolang er iets is, kan het niet gewist worden.
/// Sjablonen (#42) komen hier bij als ze een eigen Standpunt kunnen kiezen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StandpuntGebruik {
    KlaargezetteGraphic { naam: String },
    GraphicInEther { naam: String },
    Preset { nummer: u16, naam: String },
    /// De camera van de Ether staat erop of gaat erheen (niet als de Vrije camera aan staat).
    CameraVanDeEther,
    /// De camera van het Voorbeeld staat erop klaar voor Take.
    CameraVanHetVoorbeeld,
}

impl std::fmt::Display for StandpuntGebruik {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StandpuntGebruik::KlaargezetteGraphic { naam } => write!(f, "de klaargezette Graphic {naam}"),
            StandpuntGebruik::GraphicInEther { naam } => write!(f, "de Graphic in de Ether {naam}"),
            StandpuntGebruik::Preset { nummer, naam } => write!(f, "Preset {nummer} {naam}"),
            StandpuntGebruik::CameraVanDeEther => write!(f, "de camera van de Ether"),
            StandpuntGebruik::CameraVanHetVoorbeeld => write!(f, "de klaargezette camera van het Voorbeeld"),
        }
    }
}

/// Een naam voor de Regie, zoals `Titelkaart "Uitslag"`.
fn graphic_naam(g: &Graphic) -> String {
    let sjabloon = match g {
        Graphic::Titelkaart { .. } => "Titelkaart",
        Graphic::UitslagStemming { .. } => "Uitslag van een Stemming",
        Graphic::HoofdelijkeStemming { .. } => "Hoofdelijke stemming",
        Graphic::FractiesVoorEnTegen { .. } => "Fracties voor en tegen",
        Graphic::Zetelverdeling { .. } => "Zetelverdeling",
        Graphic::Persoonskaart { .. } => "Persoonskaart",
        Graphic::Zetelbalk { .. } => "Zetelbalk",
        Graphic::TweeSets { .. } => "Twee sets naast elkaar",
        Graphic::UitslagPerPartij { .. } => "Uitslag per Partij",
        Graphic::WinstEnVerlies { .. } => "Winst en verlies",
        Graphic::PartijUitgelicht { .. } => "Partij uitgelicht",
        Graphic::Coalitie { .. } => "Coalitie in de Zaal",
        Graphic::Coalitiebalk { .. } => "Coalitiebalk",
        Graphic::Kabinetsstand { .. } => "Kabinetsstand",
        Graphic::Duiding { soort, .. } => soort.naam(),
        Graphic::Eigen { id, .. } => id,
    };
    let kop = match g {
        Graphic::Titelkaart { kop, .. } => kop.clone(),
        Graphic::UitslagStemming { uitslag }
        | Graphic::HoofdelijkeStemming { uitslag }
        | Graphic::FractiesVoorEnTegen { uitslag } => uitslag.samenvatting(),
        Graphic::Zetelverdeling { set, cijfers, .. }
        | Graphic::Zetelbalk { set, cijfers, .. }
        | Graphic::TweeSets { set, cijfers, .. }
        | Graphic::UitslagPerPartij { set, cijfers, .. }
        | Graphic::WinstEnVerlies { set, cijfers, .. }
        | Graphic::PartijUitgelicht { set, cijfers, .. }
        | Graphic::Coalitie { set, cijfers, .. }
        | Graphic::Coalitiebalk { set, cijfers, .. }
        | Graphic::Kabinetsstand { set, cijfers } => {
            cijfers.as_ref().map_or(set.clone(), |c| c.set.label.clone())
        }
        Graphic::Persoonskaart { wie, gegevens, .. } => gegevens.as_ref().map_or_else(
            || match wie {
                crate::persoonskaart::Wie::Kamerlid { id } | crate::persoonskaart::Wie::Eigen { id } => id.clone(),
            },
            |g| g.naam.clone(),
        ),
        Graphic::Duiding { inhoud, .. } => inhoud.as_ref().map(|d| d.regel.clone()).unwrap_or_default(),
        Graphic::Eigen { velden, .. } => velden.values().find(|v| !v.trim().is_empty()).cloned().unwrap_or_default(),
    };
    format!("{sjabloon} \"{kop}\"")
}

/// Eigen Standpunten: bewaren, hernoemen, overschrijven, een toets geven en wissen (#44).
impl Stand {
    /// Alles wat dit Standpunt gebruikt. Leeg: het mag weg.
    pub fn gebruik_van_standpunt(&self, letter: &str) -> Vec<StandpuntGebruik> {
        let mut gebruik = Vec::new();
        if let Some(k) = self.klaar.as_ref().filter(|k| k.standpunt() == letter) {
            gebruik.push(StandpuntGebruik::KlaargezetteGraphic { naam: graphic_naam(&k.graphic) });
        }
        if let Some(e) = self.ether.as_ref().filter(|e| e.standpunt() == letter) {
            gebruik.push(StandpuntGebruik::GraphicInEther { naam: graphic_naam(&e.graphic) });
        }
        for p in self.presets.iter().filter(|p| p.standpunt() == letter) {
            let naam = if p.zonder_graphic {
                p.naam.clone().unwrap_or_else(|| "Stoelbeeld".into())
            } else {
                graphic_naam(&p.graphic)
            };
            gebruik.push(StandpuntGebruik::Preset { nummer: p.nummer, naam });
        }
        if !self.camera.vrij && self.camera.standpunt == letter {
            gebruik.push(StandpuntGebruik::CameraVanDeEther);
        }
        if self.camera.klaar_standpunt.as_deref() == Some(letter) {
            gebruik.push(StandpuntGebruik::CameraVanHetVoorbeeld);
        }
        gebruik
    }

    pub(crate) fn bewaar_standpunt(&mut self, naam: &str, stand: Option<Camerastand>) -> Result<(), Weigering> {
        let naam = geldige_naam(naam)?;
        let stand = geldige_stand(stand)?;
        let bezet = |l: &str| self.standpunten.iter().any(|s| s.letter == l);
        let letter = (1..).map(|n| format!("E{n}")).find(|l| !bezet(l)).expect("oneindig");
        let toets = self.eerste_vrije_toets();
        // een eigen Standpunt hoort bij de wereld van de camera van de Ether, op de Kaart met
        // de Provincie die daar opgetild is
        let (wereld, provincie) = self.wereld_en_provincie_van(&self.camera.standpunt.clone());
        let overgang = match wereld {
            Wereld::Zaal => CameraOvergang::default(),
            Wereld::Kaart => CameraOvergang { duur_s: crate::kaart::ZOOM_S, ..CameraOvergang::default() },
            // de studio bestaat alleen vanaf de camera's van het pakket
            Wereld::Studio => return Err(Weigering::VastStandpunt(self.camera.standpunt.clone())),
        };
        self.standpunten.push(Standpunt {
            letter,
            naam,
            vast: false,
            toets,
            stand,
            overgang,
            na_aankomst: NaAankomst::Stil,
            wereld,
            provincie,
        });
        Ok(())
    }

    pub(crate) fn overschrijf_standpunt(&mut self, letter: &str, stand: Option<Camerastand>) -> Result<(), Weigering> {
        let stand = geldige_stand(stand)?;
        let standpunt = self.standpunt_mut(letter)?;
        // de vaste Kaart-Standpunten rekent de server uit het kaartbestand
        if standpunt.vast && standpunt.wereld != Wereld::Zaal {
            return Err(Weigering::VastStandpunt(letter.into()));
        }
        standpunt.stand = stand;
        Ok(())
    }

    /// De wereld van een Standpunt of Camerarit, en op de Kaart de opgetilde Provincie. Een
    /// gerichte beweging of onbekende sleutel hoort bij de Zaal.
    pub fn wereld_en_provincie_van(&self, letter: &str) -> (Wereld, Option<Onderdeel>) {
        let letter = if letter == BLIJF { self.camera.standpunt.as_str() } else { letter };
        if let Some(s) = self.standpunt(letter) {
            (s.wereld, s.provincie)
        } else if let Some(r) = self.camerarit(letter) {
            (r.wereld, None)
        } else {
            (Wereld::Zaal, None)
        }
    }

    pub fn wereld_van(&self, letter: &str) -> Wereld {
        self.wereld_en_provincie_van(letter).0
    }

    /// Haalt de vaste Kaart-Standpunten weg en zet ze in Provinciale Staten opnieuw neer, zoals
    /// de server ze uit het kaartbestand afleidt ([`crate::kaart::standpunten`]), na de vaste
    /// Standpunten van de Zaal.
    pub(crate) fn ververs_kaartstandpunten(&mut self) {
        self.standpunten.retain(|s| !(s.vast && s.wereld == Wereld::Kaart));
        if self.uitzendmodus == crate::Uitzendmodus::ProvincialeStaten {
            let na = self.standpunten.iter().take_while(|s| s.vast).count();
            self.standpunten.splice(na..na, crate::kaart::standpunten().iter().cloned());
        }
        self.ververs_studiostandpunten();
    }

    /// De eerste van J, K en L die geen eigen Standpunt en geen Camerarit heeft.
    pub(crate) fn eerste_vrije_toets(&self) -> Option<String> {
        let bezet = |t: &str| {
            self.standpunten.iter().any(|s| s.toets() == Some(t))
                || self.cameraritten.iter().any(|r| r.toets.as_deref() == Some(t))
        };
        EIGEN_TOETSEN.iter().find(|t| !bezet(t)).map(|t| t.to_string())
    }

    /// Hernoemt een eigen Standpunt of een Camerarit.
    pub(crate) fn hernoem_standpunt(&mut self, letter: &str, naam: &str) -> Result<(), Weigering> {
        let naam = geldige_naam(naam)?;
        if let Some(r) = self.cameraritten.iter_mut().find(|r| r.letter == letter) {
            r.naam = naam;
            return Ok(());
        }
        self.eigen_standpunt_mut(letter)?.naam = naam;
        Ok(())
    }

    /// Geeft een eigen Standpunt of een Camerarit een toets; wie hem had, raakt hem kwijt.
    pub(crate) fn zet_standpunt_toets(&mut self, letter: &str, toets: Option<&str>) -> Result<(), Weigering> {
        match self.camerarit(letter) {
            Some(r) if r.vast => return Err(Weigering::VasteCamerarit(letter.into())),
            Some(_) => {}
            None => {
                self.eigen_standpunt_mut(letter)?;
            }
        }
        if let Some(t) = toets.filter(|t| !EIGEN_TOETSEN.contains(t)) {
            return Err(Weigering::OnbekendeToets(t.into()));
        }
        let eigen = self.standpunten.iter_mut().filter(|s| !s.vast).map(|s| (&s.letter, &mut s.toets));
        let ritten = self.cameraritten.iter_mut().filter(|r| !r.vast).map(|r| (&r.letter, &mut r.toets));
        for (l, t) in eigen.chain(ritten) {
            if l == letter {
                *t = toets.map(Into::into);
            } else if toets.is_some() && t.as_deref() == toets {
                *t = None;
            }
        }
        Ok(())
    }

    /// Wist een eigen Standpunt of een Camerarit, als niets het gebruikt.
    pub(crate) fn wis_standpunt(&mut self, letter: &str) -> Result<(), Weigering> {
        let kenmerk = match self.camerarit(letter) {
            Some(r) if r.vast => return Err(Weigering::VasteCamerarit(letter.into())),
            Some(r) => r.kenmerk(),
            None => self.eigen_standpunt_mut(letter)?.kenmerk(),
        };
        let gebruik = self.gebruik_van_standpunt(letter);
        if !gebruik.is_empty() {
            let waar: Vec<String> = gebruik.iter().map(ToString::to_string).collect();
            return Err(Weigering::StandpuntInGebruik { standpunt: kenmerk, waar: waar.join(" en ") });
        }
        self.standpunten.retain(|s| s.letter != letter);
        self.cameraritten.retain(|r| r.letter != letter);
        if self.camera.proef.as_ref().is_some_and(|p| p.letter == letter) {
            self.camera.proef = None;
        }
        Ok(())
    }

    pub(crate) fn standpunt_mut(&mut self, letter: &str) -> Result<&mut Standpunt, Weigering> {
        self.standpunten
            .iter_mut()
            .find(|s| s.letter == letter)
            .ok_or_else(|| Weigering::OnbekendStandpunt(letter.into()))
    }

    fn eigen_standpunt_mut(&mut self, letter: &str) -> Result<&mut Standpunt, Weigering> {
        let s = self.standpunt_mut(letter)?;
        if s.vast {
            return Err(Weigering::VastStandpunt(letter.into()));
        }
        Ok(s)
    }
}

fn geldige_naam(naam: &str) -> Result<String, Weigering> {
    let naam = naam.trim();
    if naam.is_empty() {
        return Err(Weigering::StandpuntZonderNaam);
    }
    if naam.chars().count() > MAX_STANDPUNTNAAM {
        return Err(Weigering::StandpuntnaamTeLang);
    }
    Ok(naam.into())
}

fn geldige_stand(stand: Option<Camerastand>) -> Result<Camerastand, Weigering> {
    stand
        .filter(|s| s.positie.iter().chain([&s.draai, &s.helling, &s.beeldhoek]).all(|v| v.is_finite()))
        .ok_or(Weigering::GeenCamerastand)
}

/// Het Standpunt waar de Regie de camera van de Ether heen stuurde.
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq, Eq)]
#[ts(export)]
pub struct Camerakeuze {
    /// De letter van het Standpunt.
    pub standpunt: String,
    /// Meteen knippen, zonder beweging (Shift met de letter).
    pub knip: bool,
    /// Het volgnummer van de Stand waarin de keuze viel. Een nieuwe keuze voor hetzelfde
    /// Standpunt telt ook: de camera gaat er dan opnieuw heen.
    #[ts(type = "number")]
    pub sinds: u64,
    /// De Vrije camera staat aan: de gamepad stuurt de camera van de Ether. Een Standpunt kiezen
    /// zet hem uit; aan- en uitzetten verandert `standpunt`, `knip` en `sinds` niet.
    #[serde(default)]
    pub vrij: bool,
    /// Oefenen staat aan: de gamepad stuurt alleen de camera van het Voorbeeld.
    #[serde(default)]
    pub oefenen: bool,
    /// Er loopt een opname van een Camerarit (alleen tijdens Oefenen).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub opname: Option<Opname>,
    /// Wat het Voorbeeld nu afspeelt op verzoek van de Regie. Een nieuwe klaargezette Graphic,
    /// een keuze voor de Ether of Oefenen aan of uit maakt dit leeg.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub proef: Option<Proef>,
    /// Een los klaargezet Standpunt of Camerarit in het Voorbeeld (ADR 0005). Wacht op zijn
    /// beginpunt tot Toon (Take) hem in de Ether start.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub klaar_standpunt: Option<String>,
    /// Overgang die de Regie kiest bij Toon (Bewegen, Overvloeien/Fade of Knippen); `None` volgt
    /// het Standpunt.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub overgang: Option<OvergangSoort>,
    /// Duur van Overvloeien (Fade) in milliseconden.
    #[serde(default = "standaard_overvloei_ms")]
    pub overvloei_ms: u16,
    /// Het volgnummer waarop voor het laatst een Overvloeien (Fade) op de Ether is gestart.
    #[serde(default)]
    #[ts(type = "number")]
    pub overvloei_sinds: u64,
    /// De duur van de overvloeier die op `overvloei_sinds` begon, als die niet `overvloei_ms`
    /// is: zoals bij een wereldwissel ([`crate::kaart::WERELDWISSEL_OVERVLOEI_MS`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub overvloei_nu_ms: Option<u16>,
    /// De overvloeier die op `overvloei_sinds` begon, is de sprong tussen het AR-paneel en de
    /// Kaart ([`crate::kaart::SPRONG_MS`]).
    #[serde(default)]
    pub sprong: bool,
    /// Het volgnummer waarop de camera voor het laatst tussen Zaal en Kaart wisselde met een
    /// automatische Overvloeien (Fade) in plaats van Bewegen: het dashboard meldt dat kort.
    #[serde(default)]
    #[ts(type = "number")]
    pub wereldwissel_sinds: u64,
}

fn standaard_overvloei_ms() -> u16 {
    OVERVLOEI_STANDAARD_MS
}

/// Een opname die loopt.
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq, Eq)]
#[ts(export)]
pub struct Opname {
    /// De Camerarit die opnieuw wordt opgenomen; zonder komt er een nieuwe.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub voor: Option<String>,
    /// Het volgnummer van de Stand waarin de opname begon.
    #[ts(type = "number")]
    pub sinds: u64,
}

/// Een Standpunt of Camerarit dat het Voorbeeld afspeelt, vanaf waar de Ether toen stond.
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq, Eq)]
#[ts(export)]
pub struct Proef {
    pub letter: String,
    /// Het volgnummer van de Stand met het verzoek: een nieuw verzoek speelt opnieuw af.
    #[ts(type = "number")]
    pub sinds: u64,
}

impl Default for Camerakeuze {
    fn default() -> Self {
        Camerakeuze {
            standpunt: "A".into(),
            knip: true,
            sinds: 0,
            vrij: false,
            oefenen: false,
            opname: None,
            proef: None,
            klaar_standpunt: None,
            overgang: None,
            overvloei_ms: OVERVLOEI_STANDAARD_MS,
            overvloei_sinds: 0,
            overvloei_nu_ms: None,
            sprong: false,
            wereldwissel_sinds: 0,
        }
    }
}

/// Eén camera op één tik: de stand, en een teller die verspringt bij elke knip. Tussen twee tikken
/// met een andere `snede` vult een Renderer niets in.
#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, PartialEq)]
#[ts(export)]
pub struct Camerapunt {
    pub stand: Camerastand,
    pub snede: u32,
    /// In welke wereld de camera staat. Een wissel van wereld is altijd een knip.
    #[serde(default)]
    #[ts(as = "Option<_>", optional)]
    pub wereld: Wereld,
    /// Op de Kaart: de opgetilde Provincie van het Standpunt.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub provincie: Option<Onderdeel>,
    /// In de studio: de camera met bewegend beeld ([`crate::ar::Studiocamera`]). Dan bepaalt de
    /// Renderer de stand uit het beeld en is `stand` alleen het begin.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub feed: Option<u16>,
}

/// Wat de server 100 keer per seconde naar de Renderers stuurt.
#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, PartialEq)]
#[ts(export)]
pub struct Camerabeeld {
    /// Tikken sinds de server startte, 100 per seconde.
    #[ts(type = "number")]
    pub tik: u64,
    /// De camera van de Ether (en de Reserve).
    pub ether: Camerapunt,
    /// De camera van het Voorbeeld: het Standpunt van de klaargezette Graphic.
    pub voorbeeld: Camerapunt,
    /// Tijdens een opname: hoeveel tikken er al zijn opgenomen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub opname: Option<u32>,
    /// Speelt het Voorbeeld een Camerarit af: waar in de opname het nu is, in seconden.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub voorbeeld_rit: Option<f32>,
    /// De camera van de Videowand (alleen in Provinciale Staten): op de Kaart, los van de Ether
    /// (ADR 0002).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub videowand: Option<Camerapunt>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::zaalkaart::STOELPLEKKEN;

    #[test]
    fn zacht_starten_en_stoppen_begint_en_eindigt_stil() {
        let o = CameraOvergang::default();
        assert_eq!(o.voortgang(0.0), 0.0);
        assert!((o.voortgang(1.0) - 1.0).abs() < 1e-6);
        assert!((o.voortgang(0.5) - 0.5).abs() < 1e-6);
        // snelheid aan het begin en eind bijna nul, in het midden hoger dan gemiddeld
        assert!(o.voortgang(0.01) < 0.001);
        assert!(1.0 - o.voortgang(0.99) < 0.001);
        assert!(o.voortgang(0.51) - o.voortgang(0.49) > 0.02);
        // zonder zachtheid: rechte lijn
        let hard = CameraOvergang {
            zacht_starten: 0.0,
            zacht_stoppen: 0.0,
            ..o
        };
        for i in 0..=10 {
            let t = i as f32 / 10.0;
            assert!((hard.voortgang(t) - t).abs() < 1e-6);
        }
        // altijd vooruit, nooit voorbij het doel
        let half = CameraOvergang {
            zacht_starten: 0.3,
            zacht_stoppen: 0.8,
            ..o
        };
        let mut vorige = 0.0;
        for i in 1..=100 {
            let v = half.voortgang(i as f32 / 100.0);
            assert!(v >= vorige && v <= 1.0 + 1e-6);
            vorige = v;
        }
    }

    #[test]
    fn de_duur_blijft_tussen_een_halve_en_zes_seconden() {
        let o = |duur_s| CameraOvergang {
            duur_s,
            ..Default::default()
        };
        assert_eq!(o(0.1).duur(), 0.5);
        assert_eq!(o(9.0).duur(), 6.0);
        assert_eq!(o(2.5).duur(), 2.5);
        assert_eq!(o(f32::NAN).duur(), 2.0);
    }

    #[test]
    fn de_zes_vaste_standpunten_hebben_hun_letter() {
        let letters: Vec<String> = Standpunt::vaste().into_iter().map(|s| s.letter).collect();
        assert_eq!(letters, ["A", "S", "D", "F", "G", "H"]);
        assert!(
            Standpunt::vaste()
                .iter()
                .all(|s| s.vast && s.overgang.duur() == 2.0)
        );
    }

    #[test]
    fn totaal_vanaf_voorzitter_toont_alle_150_stoelen() {
        let a = &Standpunt::vaste()[0];
        let buiten: Vec<usize> = STOELPLEKKEN
            .iter()
            .enumerate()
            .filter(|(_, p)| {
                // de hele rugleuning, niet alleen het midden: 45 cm naar beide kanten
                [-0.45f32, 0.0, 0.45].iter().any(|dx| {
                    a.stand
                        .in_beeld([p[0] + dx, p[1], p[2]])
                        .is_none_or(|[x, y]| x.abs() > 0.97 || y.abs() > 0.97)
                })
            })
            .map(|(i, _)| i)
            .collect();
        assert!(
            buiten.is_empty(),
            "Stoelen buiten beeld vanaf A: {buiten:?}"
        );
    }

    /// Schrijft de plattegrond voor het dashboard naast de typen van ts-rs (zie `.cargo/config.toml`).
    #[test]
    fn schrijf_de_zaalkaart_voor_het_dashboard() {
        use crate::zaalkaart::HANGLAMPEN;
        let Some(map) = std::env::var_os("TS_RS_EXPORT_DIR") else {
            return;
        };
        let paar = |x: f32, z: f32| format!("[{x:.2}, {z:.2}]");
        let stoelen: Vec<String> = STOELPLEKKEN.iter().map(|p| paar(p[0], p[2])).collect();
        let lampen: Vec<String> = HANGLAMPEN.iter().map(|l| paar(l.x, l.z)).collect();
        let ruimte: serde_json::Value = serde_json::from_str(RUIMTE_JSON).unwrap();
        let maat = |k: &str| ruimte[k].as_f64().unwrap();
        let tekst = format!(
            "// Gemaakt door `cargo test -p gedeeld` uit crates/gedeeld/src/zaalkaart.rs; niet met de hand wijzigen.\n\
             // Plekken in meter van bovenaf: [x, z], de Voorzitter aan de kant van +z, vak 1 aan de kant van +x.\n\n\
             /** Per Stoel, in de volgorde van de Stand (vak, rij, nummer). */\n\
             export const STOELPLEKKEN: [number, number][] = [\n  {}\n];\n\n\
             /** De hanglampen onder het daklicht. */\n\
             export const HANGLAMPEN: [number, number][] = [\n  {}\n];\n\n\
             /** De wanden van de onzichtbare ruimte van de camera (crates/gedeeld/src/ruimte.json). */\n\
             export const RUIMTE = {{ straal: {:.2}, voorHalveBreedte: {:.2}, voorDiepte: {:.2} }};\n",
            stoelen.join(",\n  "),
            lampen.join(",\n  "),
            maat("straal"),
            maat("voor_halve_breedte"),
            maat("voor_diepte"),
        );
        let pad = std::path::Path::new(&map).join("zaalkaart.ts");
        if std::fs::read_to_string(&pad).ok().as_deref() != Some(tekst.as_str()) {
            std::fs::write(&pad, tekst).unwrap();
        }
    }

    #[test]
    fn bovenaf_en_boven_het_paneel_tonen_alle_150_stoelen() {
        let g = Standpunt::vaste().into_iter().find(|s| s.letter == "G").unwrap().stand;
        let paneel = boven_het_paneel();
        for (naam, stand, max_px_y) in [("G (Bovenaf)", g, 840.0), ("Boven het paneel", paneel, 412.0)] {
            for (i, p) in STOELPLEKKEN.iter().enumerate() {
                for dx in [-0.45f32, 0.0, 0.45] {
                    let [x, y] = stand
                        .in_beeld([p[0] + dx, p[1], p[2]])
                        .unwrap_or_else(|| panic!("{naam}: Stoel {i} achter camera"));
                    assert!(x.abs() <= 0.98 && y.abs() <= 0.98, "{naam}: Stoel {i} buiten beeld ({x:.2}, {y:.2})");
                    let px_y = (1.0 - y) * 540.0;
                    assert!(px_y <= max_px_y, "{naam}: Stoel {i} te laag op y={px_y:.0} (max {max_px_y})");
                }
            }
        }
    }

    /// Schrijft de gerichte bewegingen (Partij, Stoel, Zaal, Coalitie, Paneel) en cameraprofielen
    /// naar het dashboard (`dashboard/src/typen/cameraBewegingen.ts`), zodat Rust en TypeScript
    /// altijd gelijk lopen.
    #[test]
    fn schrijf_de_camerabewegingen_voor_het_dashboard() {
        let Some(map) = std::env::var_os("TS_RS_EXPORT_DIR") else {
            return;
        };
        let regel = |sleutel: &str, naam: &str, toelichting: &str, duur_s: f32| {
            format!("  {{ sleutel: {sleutel:?}, naam: {naam:?}, toelichting: {toelichting:?}, duur_s: {duur_s} }},")
        };
        let partij: Vec<String> = Partijbeweging::ALLE
            .into_iter()
            .map(|b| regel(b.sleutel(), b.naam(), b.toelichting(), b.duur_s()))
            .collect();
        let stoel: Vec<String> = Stoelbeweging::ALLE
            .into_iter()
            .map(|b| regel(b.sleutel(), b.naam(), b.toelichting(), b.duur_s()))
            .collect();
        let zaal: Vec<String> = Zaalbeweging::ALLE
            .into_iter()
            .map(|b| regel(b.sleutel(), b.naam(), &b.toelichting(&STANDAARD), b.duur_s()))
            .collect();
        let coalitie: Vec<String> = Coalitiebeweging::ALLE
            .into_iter()
            .map(|b| regel(b.sleutel(), &b.naam(&STANDAARD), &b.toelichting(&STANDAARD), b.duur_s()))
            .collect();
        let paneel: Vec<String> = Paneelbeweging::ALLE
            .into_iter()
            .map(|b| regel(b.sleutel(), b.naam(), &b.toelichting(&STANDAARD), b.duur_s()))
            .collect();
        let mut profielen = Vec::new();
        for p in CameraProfiel::ALLE {
            let naam = serde_json::to_string(&p).unwrap();
            let vaste_s = serde_json::to_string(p.vaste_standpunten()).unwrap();
            let vaste_r = serde_json::to_string(p.vaste_ritten()).unwrap();
            profielen.push(format!(
                "  {naam}: {{ vasteStandpunten: {vaste_s}, vasteRitten: {vaste_r}, bovenHetPaneel: {}, partij: {}, stoel: {}, zaal: {}, coalitie: {}, paneel: {}, eigen: {} }},",
                p.mag_boven_het_paneel(),
                p.mag_partijbeweging(),
                p.mag_stoelbeweging(),
                p.mag_zaalbeweging(),
                p.mag_coalitiebeweging(),
                p.mag_paneelbeweging(),
                p.mag_eigen(),
            ));
        }
        let tekst = format!(
            "// Gemaakt door `cargo test -p gedeeld` uit crates/gedeeld/src/camera.rs; niet met de hand wijzigen.\n\
             import type {{ CameraProfiel }} from \"./CameraProfiel\";\n\n\
             export interface GerichteBeweging {{\n\
               sleutel: string;\n\
               naam: string;\n\
               toelichting: string;\n\
               duur_s: number;\n\
             }}\n\n\
             export interface ProfielRegels {{\n\
               vasteStandpunten: readonly string[];\n\
               vasteRitten: readonly string[];\n\
               bovenHetPaneel: boolean;\n\
               partij: boolean;\n\
               stoel: boolean;\n\
               zaal: boolean;\n\
               coalitie: boolean;\n\
               paneel: boolean;\n\
               eigen: boolean;\n\
             }}\n\n\
             /** De gerichte camerabewegingen naar het blok van de gekozen Partij. */\n\
             export const PARTIJBEWEGINGEN: readonly GerichteBeweging[] = [\n{}\n];\n\n\
             /** De gerichte camerabewegingen naar de Stoel van het Kamerlid. */\n\
             export const STOELBEWEGINGEN: readonly GerichteBeweging[] = [\n{}\n];\n\n\
             /** De gerichte camerabewegingen voor de Zetelverdeling in de Zaal. */\n\
             export const ZAALBEWEGINGEN: readonly GerichteBeweging[] = [\n{}\n];\n\n\
             /** De gerichte camerabewegingen voor Coalitie in de Zaal. */\n\
             export const COALITIEBEWEGINGEN: readonly GerichteBeweging[] = [\n{}\n];\n\n\
             /** De gerichte camerabewegingen voor Graphics met een breed paneel onderin. */\n\
             export const PANEELBEWEGINGEN: readonly GerichteBeweging[] = [\n{}\n];\n\n\
             /** Welke vaste Standpunten, vaste Cameraritten en bewegingen bij elk CameraProfiel passen. */\n\
             export const CAMERA_PROFIELEN: Readonly<Record<CameraProfiel, ProfielRegels>> = {{\n{}\n}};\n",
            partij.join("\n"),
            stoel.join("\n"),
            zaal.join("\n"),
            coalitie.join("\n"),
            paneel.join("\n"),
            profielen.join("\n"),
        );
        let pad = std::path::Path::new(&map).join("cameraBewegingen.ts");
        if std::fs::read_to_string(&pad).ok().as_deref() != Some(tekst.as_str()) {
            std::fs::write(&pad, tekst).unwrap();
        }
    }

    #[test]
    fn vak_1_staat_rechts_in_beeld_vanaf_de_voorzitter() {
        let a = Standpunt::vaste()[0].stand;
        let [x, _] = a.in_beeld(STOELPLEKKEN[0]).unwrap();
        assert!(x > 0.0);
        let [x, _] = a.in_beeld(STOELPLEKKEN[149]).unwrap();
        assert!(x < 0.0);
    }
}

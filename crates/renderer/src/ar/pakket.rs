//! Het Studiopakket (`docs/studiopakket.md`) lezen: per camerastand een beeld en een dieptekaart. Dat
//! gebeurt naast het tekenen, zodat het beeld tijdens het laden doorloopt.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};

use gedeeld::camera::Camerastand;
use glam::Vec3;
use serde::Deserialize;

/// Waar het paneel in de studio staat: het midden van zijn voet, en hoe breed het is, in meter.
#[derive(Deserialize, Clone, Copy, Debug)]
pub struct Plek {
    pub positie: [f32; 3],
    pub breedte: f32,
    /// Hoe ver de tafel vóór het paneel doorloopt: zo ver is het paneel erin te zien.
    #[serde(default = "voor")]
    pub voor: f32,
}

fn voor() -> f32 {
    0.6
}

#[derive(Deserialize, Clone, Debug)]
pub struct Pakketstand {
    beeld: String,
    diepte: String,
    pub overscan: f32,
    pub stand: Camerastand,
    /// Hoeveel de camera scheef hangt, in radialen.
    #[serde(default)]
    pub kanteling: f32,
    /// Een eigen plek voor het paneel als deze camera het ziet, anders [`Pakket::plek`].
    #[serde(default)]
    pub plek: Option<[f32; 3]>,
    /// En een eigen breedte, in meter.
    #[serde(default)]
    pub plek_breedte: Option<f32>,
    /// En hoe ver het blad daar vóór het paneel doorloopt, in meter.
    #[serde(default)]
    pub plek_voor: Option<f32>,
    /// In plaats van het paneel op de tafel het glas en de streepjes van het Podiumbeeld ([`super::podium`]).
    #[serde(default)]
    pub podium: bool,
    /// Op deze camera staat het grote scherm vooraan: daar komt de poster, en niet op de zijpanelen.
    #[serde(default)]
    pub groot_scherm: bool,
    /// Schakel per camerastand de correcties uit bij een onbetrouwbare plaat of tafel.
    #[serde(default)]
    pub zonder_reflectie: bool,
    #[serde(default)]
    pub zonder_contact: bool,
}

/// Een ledscherm waar de Renderer iets op zet, naast de ledwand achter de tafel.
#[derive(Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct Ledvlak {
    pub rol: Ledrol,
    /// Het midden, net voor het scherm.
    pub positie: [f32; 3],
    /// Hoeveel het om de verticale as gedraaid is, in radialen; 0 kijkt naar voren.
    pub draai: f32,
    pub breedte: f32,
    pub hoogte: f32,
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Ledrol {
    /// Achter de tafel: waar het over gaat.
    Wand,
    /// De achterwand links en rechts daarvan: het beeld van de ledwand loopt erop door.
    Flank,
    /// Een smal zijpaneel: wie er bovenaan staat.
    Poster,
    /// Het staande scherm vooraan: dezelfde poster, met ruimte voor meer tekst.
    Scherm,
}

/// Eén beeld dat over alle wanden van de studio doorloopt.
#[derive(Deserialize, Clone, Debug)]
pub struct Panorama {
    pub beeld: String,
    pub vlakken: Vec<Panoramavlak>,
}

#[derive(Deserialize, Clone, Copy, Debug)]
pub struct Panoramavlak {
    pub positie: [f32; 3],
    pub draai: f32,
    pub breedte: f32,
    pub hoogte: f32,
    /// Welk deel van het beeld er staat: links, boven, rechts en onder, van 0 tot 1.
    pub uv: [f32; 4],
}

#[derive(Deserialize, Clone, Debug)]
pub struct Pakket {
    pub diepte_stap_m: f32,
    pub plek: Plek,
    pub standen: Vec<Pakketstand>,
    #[serde(default)]
    pub ledvlakken: Vec<Ledvlak>,
    /// De zaal van de Eerste Kamer op de wanden, bij beelden over de Eerste Kamer.
    #[serde(default)]
    pub eerste_kamer: Option<Panorama>,
    #[serde(default)]
    pub cameras: Vec<Pakketcamera>,
    #[serde(default)]
    referenties: Vec<Pakketreferentie>,
}

impl Pakket {
    /// De camerastand waar deze camera staat: een camera in de studio gaat niet van zijn plek.
    pub fn bij(&self, stand: &Camerastand) -> Option<(usize, &Pakketstand)> {
        let afstand = |s: &Pakketstand| Vec3::from(s.stand.positie).distance_squared(Vec3::from(stand.positie));
        self.standen.iter().enumerate().min_by(|a, b| afstand(a.1).total_cmp(&afstand(b.1)))
    }
}

/// Een camera met bewegend beeld.
#[derive(Deserialize, Clone, Debug)]
pub struct Pakketcamera {
    pub nummer: u16,
    pub video: String,
    pub fps: f64,
    /// De beelden waar de tracking hem mee vergelijkt.
    pub referenties: Vec<String>,
    /// Of hij van zijn plek kan.
    #[serde(default)]
    pub rijdt: bool,
}

#[derive(Deserialize, Clone, Debug)]
struct Pakketreferentie {
    naam: String,
    beeld: String,
    diepte: String,
    stand: Camerastand,
    #[serde(default)]
    kanteling: f32,
}

/// Een ingelezen camerastand: het beeld als RGBA en de dieptekaart in stappen, klaar voor de kaart.
pub struct Plaat {
    pub maat: [u32; 2],
    pub beeld: Vec<u8>,
    pub diepte: Vec<u16>,
}

/// Leest een beeld als RGBA, met zijn maat.
pub fn lees_beeld(map: &Path, naam: &str) -> Result<([u32; 2], Vec<u8>), String> {
    let beeld = image::open(map.join(naam)).map_err(|e| format!("{naam}: {e}"))?.to_rgba8();
    let (b, h) = beeld.dimensions();
    Ok(([b, h], beeld.into_raw()))
}

pub fn lees(map: &Path) -> Result<Pakket, String> {
    let pad = map.join("studio.json");
    let tekst = std::fs::read_to_string(&pad).map_err(|e| format!("{}: {e}", pad.display()))?;
    serde_json::from_str(&tekst).map_err(|e| format!("{}: {e}", pad.display()))
}

/// Leest alle beelden op de achtergrond, zodat het beeld tijdens het laden doorloopt. Geeft per camerastand zijn nummer
/// in [`Pakket::standen`] en de plaat.
pub fn laad(map: PathBuf, pakket: &Pakket) -> Receiver<(usize, Plaat)> {
    let (stuur, ontvang) = channel();
    let standen = pakket.standen.clone();
    std::thread::spawn(move || {
        for (index, s) in standen.iter().enumerate() {
            match lees_stand(&map, s) {
                Ok(plaat) => {
                    if stuur.send((index, plaat)).is_err() {
                        return;
                    }
                }
                Err(e) => eprintln!("Studiopakket: {e}"),
            }
        }
    });
    ontvang
}

/// Alles waar de tracking van deze camera mee vergelijkt. Weigert een camera die niet kan lopen.
pub fn lees_referenties(map: &Path, pakket: &Pakket, c: &Pakketcamera) -> Result<Vec<tracking::Referentie>, String> {
    if !(1.0..=1000.0).contains(&c.fps) {
        return Err(format!("{} beelden per seconde kan niet", c.fps));
    }
    if c.referenties.is_empty() {
        return Err("geen referenties".into());
    }
    c.referenties.iter().map(|naam| lees_referentie(map, pakket, naam)).collect()
}

/// Het beeld waar de tracking mee vergelijkt, met de camera en de afstanden erbij.
fn lees_referentie(map: &Path, pakket: &Pakket, naam: &str) -> Result<tracking::Referentie, String> {
    use tracking::glam::{DMat3, DVec3};
    let r = pakket.referenties.iter().find(|r| r.naam == naam).ok_or_else(|| format!("geen referentie {naam}"))?;
    let open = |naam: &str| image::open(map.join(naam)).map_err(|e| format!("{naam}: {e}"));
    let (beeld, diepte) = (open(&r.beeld)?.to_luma8(), open(&r.diepte)?.to_luma16());
    if beeld.dimensions() != diepte.dimensions() {
        return Err(format!("{} en {} zijn niet even groot", r.beeld, r.diepte));
    }
    let s = &r.stand;
    let [x, y, z] = s.positie.map(f64::from);
    let (breedte, hoogte) = (beeld.width() as usize, beeld.height() as usize);
    Ok(tracking::Referentie {
        beeld: tracking::Beeld::nieuw(breedte, hoogte, beeld.into_raw()),
        diepte: diepte.into_raw().into_iter().map(|d| f32::from(d) * pakket.diepte_stap_m).collect(),
        kijk: tracking::Kijk {
            positie: DVec3::new(x, y, z),
            draaiing: DMat3::from_rotation_y(s.draai.into())
                * DMat3::from_rotation_x(s.helling.into())
                * DMat3::from_rotation_z(r.kanteling.into()),
            half: (f64::from(s.beeldhoek) / 2.0).tan(),
        },
    })
}

fn lees_stand(map: &Path, s: &Pakketstand) -> Result<Plaat, String> {
    let (maat, beeld) = lees_beeld(map, &s.beeld)?;
    let diepte = image::open(map.join(&s.diepte)).map_err(|e| format!("{}: {e}", s.diepte))?.to_luma16();
    if diepte.dimensions() != (maat[0], maat[1]) {
        return Err(format!("{} en {} zijn niet even groot", s.beeld, s.diepte));
    }
    Ok(Plaat { maat, beeld, diepte: diepte.into_raw() })
}

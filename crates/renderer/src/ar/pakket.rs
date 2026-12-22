//! Het Studiopakket (`docs/studiopakket.md`) lezen: per camerastand een beeld en een dieptekaart. Dat
//! gebeurt naast het tekenen, zodat het beeld tijdens het laden doorloopt.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, channel};

use bevy::asset::RenderAssetUsages;
use bevy::image::ImageSampler;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use gedeeld::camera::Camerastand;
use serde::Deserialize;

/// Waar het paneel in de studio staat: het midden van zijn voet, en hoe breed het is, in meter.
#[derive(Deserialize, Clone, Copy, Debug)]
pub struct Plek {
    pub positie: [f32; 3],
    pub breedte: f32,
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
}

#[derive(Deserialize, Clone, Debug)]
pub struct Pakket {
    pub diepte_stap_m: f32,
    pub plek: Plek,
    pub standen: Vec<Pakketstand>,
}

/// Een ingelezen camerastand: zijn nummer in [`Pakket::standen`], het beeld en de dieptekaart.
pub struct Binnen {
    pub index: usize,
    pub beeld: Image,
    pub diepte: Image,
}

/// Wat er nog binnenkomt van het lezen op de achtergrond.
pub struct Lader(Mutex<Receiver<Binnen>>);

impl Lader {
    pub fn binnen(&self) -> Vec<Binnen> {
        self.0.lock().expect("lader").try_iter().collect()
    }
}

pub fn lees(map: &Path) -> Result<Pakket, String> {
    let pad = map.join("studio.json");
    let tekst = std::fs::read_to_string(&pad).map_err(|e| format!("{}: {e}", pad.display()))?;
    serde_json::from_str(&tekst).map_err(|e| format!("{}: {e}", pad.display()))
}

/// Leest alle beelden op de achtergrond.
pub fn laad(map: PathBuf, pakket: &Pakket) -> Lader {
    let (stuur, ontvang) = channel();
    let standen = pakket.standen.clone();
    std::thread::spawn(move || {
        for (index, s) in standen.iter().enumerate() {
            match lees_stand(&map, s) {
                Ok((beeld, diepte)) => {
                    if stuur.send(Binnen { index, beeld, diepte }).is_err() {
                        return;
                    }
                }
                Err(e) => error!("Studiopakket: {e}"),
            }
        }
    });
    Lader(Mutex::new(ontvang))
}

fn lees_stand(map: &Path, s: &Pakketstand) -> Result<(Image, Image), String> {
    let open = |naam: &str| image::open(map.join(naam)).map_err(|e| format!("{naam}: {e}"));
    let beeld = open(&s.beeld)?.to_rgba8();
    let diepte = open(&s.diepte)?.to_luma16();
    let maat = |(width, height)| Extent3d { width, height, depth_or_array_layers: 1 };
    let mut kleur = Image::new(
        maat(beeld.dimensions()),
        TextureDimension::D2,
        beeld.into_raw(),
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    kleur.sampler = ImageSampler::linear();
    let stappen = Image::new(
        maat(diepte.dimensions()),
        TextureDimension::D2,
        diepte.into_raw().into_iter().flat_map(u16::to_le_bytes).collect(),
        TextureFormat::R16Uint,
        RenderAssetUsages::RENDER_WORLD,
    );
    Ok((kleur, stappen))
}

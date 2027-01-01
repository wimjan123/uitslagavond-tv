//! Wat er in één beeld van de studio staat, als gewone gegevens: de camera, het studiobeeld en de dingen ervoor, in de
//! volgorde waarin ze getekend worden. [`super::Ar`] maakt er een [`heaven_render::Scene`] van.

use glam::{Vec3, Vec4};
use heaven_asset::Stroke;

use super::net::{Net, Rij};
use super::ruimte::Kijk;
use crate::kaart::Landstaat;

/// Het beeld van de studio achter alles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Achter {
    /// Een vaste camerastand uit het Studiopakket.
    Stand(usize),
    /// Het laatste beeld van een Bewegende camera.
    Camera(u16),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Vlakbeeld {
    /// Een zachte ronde vlek.
    Vlek,
    /// De tekst op het paneel.
    Tekst,
    /// Alle tekst van het Podiumbeeld ([`super::bord`]).
    Bord,
    /// De Eerste Kamer op de ledwand, als de Regie die aanzet.
    Ledwand,
    /// De zaal van de Eerste Kamer op alle wanden.
    Kamer,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Soort {
    /// De blokken en streepjes uit het [`Net`] van dit beeld.
    Blokken,
    /// Het land van de Kaart. Zijn plek en kleuren staan in de staat, dus hij heeft geen rijen.
    Land(Box<Landstaat>),
    /// Het matte reliëf van de Zetellijn en de dekking van deze laag.
    Relief(Box<Landstaat>, f32),
    Vlakken(Vlakbeeld),
    /// Matglas in deze kleur, met zijn dichtheid.
    Glas(Vec4),
    /// Het paneel in het tafelblad.
    Spiegeling,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Ding {
    pub soort: Soort,
    pub rijen: Vec<Rij>,
    /// Of het ook in het tafelblad te zien is.
    pub gespiegeld: bool,
}

/// De sprong naar de Kaart: de scherven die over de studio schuiven.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scherven {
    /// De kleur van de achtergrond van de Kaart.
    pub zee: Vec3,
    pub dicht: f32,
    /// Hoe ver ze weg staan, in meter.
    pub afstand: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Opzet {
    pub kijk: Kijk,
    pub achter: Option<Achter>,
    pub scherven: Option<Scherven>,
    pub dingen: Vec<Ding>,
    /// Hoe hoog het tafelblad ligt waar het paneel in spiegelt.
    pub tafel: Option<f32>,
}

/// De kaart op de ledwand, recht van voren.
#[derive(Clone, Debug, PartialEq)]
pub struct Wandkaart {
    /// De vorm van de buurlanden houdt in het oosten op; daar loopt het land door.
    pub oost: Rij,
    /// Steeds hetzelfde land, van achter naar voren.
    pub lagen: Vec<Landstaat>,
}

/// Wat er voor dit beeld opnieuw getekend of gemaakt moet worden.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Nieuw {
    pub blokken: Option<Net>,
    pub tekst: Option<Vec<Stroke>>,
    pub bord: Option<Vec<Stroke>>,
    pub wandkaart: Option<Wandkaart>,
}

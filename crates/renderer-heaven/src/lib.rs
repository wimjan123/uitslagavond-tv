//! De Renderer op heaven-engine: een pure functie van de Stand en de tijd naar gewone gegevens.
//!
//! [`layout2d`] maakt van een Graphic een lijst [`heaven_asset::Stroke`]s. Niets hier heeft een videokaart, een
//! venster of een klok nodig: wie tekent, geeft de tijd en de maten mee.

pub mod kleurgolf;
pub mod klok;
pub mod layout2d;

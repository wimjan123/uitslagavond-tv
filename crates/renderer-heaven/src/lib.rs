//! De Stand, de camera en de klok van de uitgang bepalen alle beeldgegevens.
//! [`zaal`], [`kaart`] en [`ar`] maken het 3D-beeld, [`layout2d`] de streken en [`graphic`] legt die eroverheen. Alleen
//! [`app`], [`bestanden`], [`opname`] en wat iets op de videokaart laadt gebruiken de GPU.

pub mod app;
pub mod ar;
pub mod bestanden;
pub mod camera;
pub mod graphic;
pub mod kaart;
pub mod kleurgolf;
pub mod klok;
pub mod layout2d;
mod licht;
pub mod opname;
pub mod videowand;
pub mod volging;
pub mod zaal;

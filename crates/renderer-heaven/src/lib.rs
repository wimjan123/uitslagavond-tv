//! De Stand, de camera en de klok van de uitgang bepalen alle beeldgegevens.
//! [`zaal`] en [`kaart`] maken het 3D-beeld en [`layout2d`] de streken. Alleen [`app`] gebruikt de GPU.

pub mod app;
pub mod ar;
pub mod camera;
pub mod kaart;
pub mod kleurgolf;
pub mod klok;
pub mod layout2d;
mod licht;
pub mod videowand;
pub mod volging;
pub mod zaal;

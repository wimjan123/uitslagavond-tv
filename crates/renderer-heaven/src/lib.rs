//! De Stand, de camera en de klok van de uitgang bepalen alle beeldgegevens.
//! [`zaal`] maakt het 3D-beeld, [`layout2d`] de streken en [`graphic`] legt die eroverheen. Alleen [`app`],
//! [`bestanden`] en [`opname`] gebruiken de GPU.

pub mod app;
pub mod bestanden;
pub mod camera;
pub mod graphic;
pub mod kleurgolf;
pub mod klok;
pub mod layout2d;
mod licht;
pub mod opname;
pub mod volging;
pub mod zaal;

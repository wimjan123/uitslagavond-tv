//! De Stand, de camera en de klok van de uitgang bepalen alle beeldgegevens.
//! [`zaal`] en [`kaart`] maken het 3D-beeld, [`layout2d`] de streken, en [`samenstelling`] maakt er één beeld van. Alleen
//! [`app`], [`bestanden`], [`opname`], [`scherm`] en [`voorbeeld`] gebruiken de GPU.

pub mod app;
pub mod bestanden;
pub mod camera;
pub mod graphic;
pub mod kaart;
pub mod kleurgolf;
pub mod klok;
pub mod layout2d;
mod licht;
pub mod opname;
pub mod samenstelling;
pub mod scherm;
pub mod uitzending;
pub mod videowand;
pub mod volging;
pub mod voorbeeld;
pub mod zaal;

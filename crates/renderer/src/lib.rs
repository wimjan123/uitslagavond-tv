//! De Stand, de camera en de klok van de uitgang bepalen alle beeldgegevens.
//! [`zaal`], [`kaart`] en [`ar`] maken het 3D-beeld, [`layout2d`] de streken, en [`samenstelling`] maakt er één beeld van.
//! Een [`uitzending`] volgt de server en tekent dat, in een venster ([`scherm`]) of zonder ([`opname`]). [`voorbeeld`] doet
//! dat voor de drie kleine beelden van het dashboard. Alleen [`app`] en wat iets op de videokaart laadt gebruiken de GPU.

pub mod app;
pub mod ar;
mod avond;
pub mod bestanden;
pub mod camera;
pub mod graphic;
pub mod kaart;
pub mod kleurgolf;
pub mod klok;
pub mod kwaliteit;
pub mod layout2d;
mod licht;
mod miniatuur;
pub mod opname;
pub mod samenstelling;
pub mod scherm;
mod signalen;
pub mod uitzending;
pub mod videowand;
pub mod volging;
pub mod voorbeeld;
pub mod zaal;

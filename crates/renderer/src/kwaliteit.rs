//! De grootte van het signaal en de resolutie waarmee de Zaal wordt berekend.

use gedeeld::Rol;
use heaven_render::{Quality, Settle};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kwaliteit {
    Voorbeeld,
    Live,
    Opname,
}

impl Kwaliteit {
    pub fn voor(rol: Rol, opslaan: bool) -> Self {
        match (rol, opslaan) {
            (_, true) => Self::Opname,
            (Rol::Voorbeeld, false) => Self::Voorbeeld,
            (Rol::Ether | Rol::Reserve | Rol::Videowand, false) => Self::Live,
        }
    }

    pub fn methode(self) -> Settle {
        Settle::Own(match self {
            Self::Voorbeeld => Quality::Quality,
            Self::Live | Self::Opname => Quality::Whole,
        })
    }

    /// Camera, letters en doeken krijgen dezelfde maat. Pas bij het uitlezen van de opname
    /// worden de vier monsters per pixel samengevoegd.
    pub fn tekenmaat(self, maat: [u32; 2]) -> [u32; 2] {
        match self {
            Self::Opname => maat.map(|n| n * 2),
            Self::Voorbeeld | Self::Live => maat,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alleen_het_voorbeeld_schaalt_de_zaal_op() {
        for rol in [Rol::Ether, Rol::Reserve, Rol::Videowand, Rol::Voorbeeld] {
            let live = Kwaliteit::voor(rol, false);
            assert_eq!(live.tekenmaat([1920, 1080]), [1920, 1080]);
            assert_eq!(live.methode(), Settle::Own(if rol == Rol::Voorbeeld { Quality::Quality } else { Quality::Whole }));
            let opname = Kwaliteit::voor(rol, true);
            assert_eq!(opname.tekenmaat([1920, 1080]), [3840, 2160]);
            assert_eq!(opname.methode(), Settle::Own(Quality::Whole));
        }
    }
}

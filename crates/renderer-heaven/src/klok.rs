//! De klok waar alles op beweegt dat begint en eindigt: Graphics, Bijwerken en de Opbouw in de Zaal.

use std::time::Duration;

/// De tijd van één uitgang (Ether, Reserve, Voorbeeld of een opname), in beelden. Hij loopt alleen vooruit.
///
/// De lus die de uitgang tekent is de eigenaar: één klok per uitgang, en precies één [`Beeldklok::stap`] per beeld, voor
/// het volgen van de Stand en het tekenen. Een scherm stapt met de duur van zijn beeld, een opname met precies 20 ms. De
/// Zaal en de 2D-graphics van een uitgang delen dezelfde klok.
///
/// De uitzendtijd van de server hoort hier niet in: die kan springen, en is er alleen voor bewegingen zonder begin of
/// eind die op de Ether en de Reserve gelijk moeten lopen.
///
/// Een kopie om naar terug te gaan bestaat niet, en een [`Beeldtijd`] komt alleen van een klok:
///
/// ```compile_fail
/// let terug = renderer_heaven::klok::Beeldklok::default().clone();
/// ```
/// ```compile_fail
/// let vroeger = renderer_heaven::klok::Beeldtijd(std::time::Duration::ZERO);
/// ```
#[derive(Debug, Default)]
pub struct Beeldklok(Duration);

impl Beeldklok {
    /// Het volgende beeld, `duur` na het vorige.
    pub fn stap(&mut self, duur: Duration) {
        self.0 += duur;
    }

    pub fn nu(&self) -> Beeldtijd {
        Beeldtijd(self.0)
    }
}

/// Een moment op een [`Beeldklok`], om te onthouden wanneer iets begon.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Beeldtijd(Duration);

impl Beeldtijd {
    /// Hoeveel seconden dit na `begin` is; negatief als dat nog moet komen.
    pub fn sinds(self, begin: Beeldtijd) -> f32 {
        (self.0.as_secs_f64() - begin.0.as_secs_f64()) as f32
    }

    /// Het moment `seconden` later, voor iets dat nog begint of eindigt.
    pub(crate) fn na(self, seconden: f32) -> Beeldtijd {
        Beeldtijd(self.0 + Duration::from_secs_f32(seconden.max(0.0)))
    }
}

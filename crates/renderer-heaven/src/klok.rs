//! De klok waar alles op beweegt dat begint en eindigt: Graphics, Bijwerken en de Opbouw in de Zaal.

use std::time::{Duration, Instant};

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

/// Langer duurt één beeld niet op de [`Beeldklok`]: na een hapering gaat elke animatie verder waar zij was, in plaats van
/// een stuk over te slaan.
pub const LANGSTE_STAP: Duration = Duration::from_millis(250);

/// Hoe lang het vorige beeld van een scherm duurde, voor [`Beeldklok::stap`].
#[derive(Debug, Default)]
pub struct Beeldduur(Option<Instant>);

impl Beeldduur {
    /// Roep één keer per beeld aan.
    pub fn tot(&mut self, nu: Instant) -> Duration {
        self.0.replace(nu).map_or(Duration::ZERO, |vorig| nu.saturating_duration_since(vorig).min(LANGSTE_STAP))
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

#[test]
fn na_een_hapering_gaat_een_animatie_verder_waar_zij_was() {
    let (mut duur, begin) = (Beeldduur::default(), Instant::now());
    let ms = Duration::from_millis;
    assert_eq!(duur.tot(begin), ms(0));
    assert_eq!(duur.tot(begin + ms(20)), ms(20));
    assert_eq!(duur.tot(begin + ms(3020)), LANGSTE_STAP);
    assert_eq!(duur.tot(begin + ms(3040)), ms(20));
}

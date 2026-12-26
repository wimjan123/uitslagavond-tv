//! De lettertypes op bestandsnaam, zoals de Stijl en de Sjablonen ze noemen.

use std::collections::HashMap;
use std::sync::Arc;

use gedeeld::sjabloon::{LETTER_CIJFERS, LETTER_GEWOON, LETTER_KOP, LETTER_TEKST, LETTER_VET, NUNITO_CIJFERS, NUNITO_TEKST};
use heaven_asset::{FontId, Fonts, Hand};

macro_rules! letter {
    ($bestand:literal) => {
        include_bytes!(concat!("../../../renderer/assets/fonts/", $bestand))
    };
}

const INGEBOUWD: [(&str, &[u8]); 7] = [
    (LETTER_VET, letter!("DejaVuSans-Bold.ttf")),
    (LETTER_GEWOON, letter!("DejaVuSans.ttf")),
    (LETTER_KOP, letter!("SchibstedGrotesk-ExtraBold.ttf")),
    (LETTER_TEKST, letter!("SchibstedGrotesk-SemiBold.ttf")),
    (LETTER_CIJFERS, letter!("SchibstedGrotesk-ExtraBold-Cijfers.ttf")),
    (NUNITO_TEKST, letter!("NunitoSans-SemiBold.ttf")),
    (NUNITO_CIJFERS, letter!("NunitoSans-ExtraBold.ttf")),
];

/// De bytes zijn geen lettertype.
#[derive(thiserror::Error, Debug, Clone, PartialEq, Eq)]
#[error("{0} is geen lettertype")]
pub struct GeenLettertype(pub String);

/// De ingebouwde lettertypes en wat er later bij komt. De renderer van de engine krijgt een kopie van
/// [`Letterkast::fonts`], zodat elk nummer in een [`heaven_asset::Stroke`] daar dezelfde letter is.
#[derive(Clone)]
pub struct Letterkast {
    fonts: Fonts,
    nummers: HashMap<String, FontId>,
    /// Hoe ver elk lettertype boven en onder de lijn reikt waar de letters op staan, bij een letter van 1 pixel.
    reik: HashMap<FontId, [f32; 2]>,
    /// Voor een lettertype dat er nog niet is.
    reserve: FontId,
}

impl Letterkast {
    pub fn ingebouwd() -> Self {
        let mut kast =
            Self { fonts: Fonts::empty(), nummers: HashMap::new(), reik: HashMap::new(), reserve: FontId::from(Hand::Reading) };
        for (naam, inhoud) in INGEBOUWD {
            kast.leg_erbij(naam, inhoud).expect("ingebouwd lettertype");
        }
        kast.reserve = kast.nummers[LETTER_VET];
        // een teken dat de letter van de omroep niet heeft, zoals een pijltje
        kast.fonts.fall_back(Some(kast.reserve));
        kast
    }

    /// Een lettertype van de server. Dezelfde naam vervangt het vorige. Geef de engine daarna een nieuwe kopie van
    /// [`Letterkast::fonts`].
    pub fn leg_erbij(&mut self, naam: &str, inhoud: impl Into<Arc<[u8]>>) -> Result<(), GeenLettertype> {
        let nummer = self.fonts.add(inhoud).map_err(|_| GeenLettertype(naam.into()))?;
        let maat = self.fonts.line("", nummer, 1.0, 0.0);
        self.reik.insert(nummer, [maat.ascent, maat.descent]);
        self.nummers.insert(naam.into(), nummer);
        Ok(())
    }

    pub fn fonts(&self) -> &Fonts {
        &self.fonts
    }

    /// Het nummer van dit lettertype, of dat van de reserveletter zolang het er niet is.
    pub fn nummer(&self, naam: &str) -> FontId {
        self.nummers.get(naam).copied().unwrap_or(self.reserve)
    }

    /// Hoe breed een regel is, in pixels.
    pub(super) fn breed(&mut self, tekst: &str, letter: FontId, grootte: f32) -> f32 {
        self.fonts.wide(tekst, letter, grootte)
    }

    /// Hoe ver de letters boven en onder hun lijn reiken, in pixels.
    pub(super) fn reik(&self, letter: FontId, grootte: f32) -> [f32; 2] {
        self.reik[&letter].map(|r| r * grootte)
    }
}

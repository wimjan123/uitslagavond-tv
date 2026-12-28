//! Van de bytes van een bestand naar een lettertype of een beeld voor de engine, en welke bestanden een Stand nodig
//! heeft. Ophalen en bewaren gebeurt elders.

use std::collections::BTreeSet;

use gedeeld::Stand;
use gedeeld::sjabloon::{INGEBOUWD, IngevuldBlok, Inhoud, Sjabloon, Stijl};
use heaven_asset::Picture;

use super::vrijstaand::maak_vrijstaand;

/// Wat er in een bestand zit.
#[derive(Clone, Debug, PartialEq)]
pub enum Bestand {
    /// Voor [`super::Letterkast::leg_erbij`].
    Letter(Vec<u8>),
    /// Voor de renderer van de engine; zijn maat hoort bij [`super::Beeld`].
    Beeld(Picture),
}

/// Geen lettertype en geen beeld dat de Renderer kent.
#[derive(thiserror::Error, Debug, Clone, PartialEq, Eq)]
#[error("{naam} is geen lettertype en geen beeld dat de Renderer kent: {reden}")]
pub struct OnbekendBestand {
    pub naam: String,
    pub reden: String,
}

/// Groter dan 1080p heeft de uitzending niet nodig; verkleinen op de achtergrond bespaart videogeheugen en uploadtijd.
const MAX_BREEDTE: u32 = 1920;
const MAX_HOOGTE: u32 = 1080;

/// Leest een lettertype (TrueType, OpenType of een collectie), een PNG of een JPEG aan de eerste bytes: een foto heeft
/// geen extensie. Een portretfoto (`fotos/`) verliest zijn witte achtergrond.
pub fn lees_bestand(naam: &str, inhoud: Vec<u8>) -> Result<Bestand, OnbekendBestand> {
    if matches!(inhoud.get(..4), Some([0, 1, 0, 0] | b"OTTO" | b"true" | b"ttcf")) {
        return Ok(Bestand::Letter(inhoud));
    }
    let fout = |reden: String| OnbekendBestand { naam: naam.into(), reden };
    let beeld = image::load_from_memory(&inhoud).map_err(|e| fout(e.to_string()))?;
    let mut beeld = if naam.starts_with("fotos/") { maak_vrijstaand(&beeld.to_rgb8()) } else { beeld.to_rgba8() };
    let (mut b, mut h) = beeld.dimensions();
    if b > MAX_BREEDTE || h > MAX_HOOGTE {
        let schaal = (f64::from(MAX_BREEDTE) / f64::from(b)).min(f64::from(MAX_HOOGTE) / f64::from(h));
        b = ((f64::from(b) * schaal).round() as u32).max(1);
        h = ((f64::from(h) * schaal).round() as u32).max(1);
        beeld = image::imageops::resize(&beeld, b, h, image::imageops::FilterType::Triangle);
    }
    Picture::new([b, h], beeld.as_raw()).map(Bestand::Beeld).map_err(|e| fout(e.to_string()))
}

/// Alle bestanden die de Graphics van deze Stand noemen: de lettertypes en het logo van de Stijl, die van de bewerkte
/// Sjablonen, alle partijlogo's, en de foto's en logo's in de Graphic in de Ether en de klaargezette. Vraag ze op
/// zodra de Stand binnen is, dan zijn ze er bij Toon.
pub fn nodige_bestanden(stand: &Stand) -> BTreeSet<String> {
    let ether = stand.ether.as_ref();
    let mut uit: BTreeSet<String> =
        std::iter::once(&stand.stijl).chain(ether.map(|e| &e.stijl)).flat_map(Stijl::bestanden).map(String::from).collect();
    let sjablonen = stand.sjablonen.iter().map(|b| &b.sjabloon);
    uit.extend(sjablonen.chain(ether.and_then(|e| e.sjabloon.as_ref())).flat_map(Sjabloon::eigen_bestanden));
    uit.extend(stand.cijfers.partijen.iter().filter_map(|p| p.logo.clone()));
    for voorbeeld in [false, true] {
        for blok in stand.blokken_in_beeld(voorbeeld, &stand.zaalprofiel) {
            uit.extend(beelden_van(&blok).into_iter().map(String::from));
        }
    }
    uit.retain(|naam| !INGEBOUWD.contains(&naam.as_str()));
    uit
}

/// De beelden die een Blok toont als ze er zijn.
fn beelden_van(blok: &IngevuldBlok) -> Vec<&str> {
    match &blok.inhoud {
        Inhoud::Partijlogo { logo, .. } | Inhoud::Partijregel { logo, .. } | Inhoud::Programmalogo { logo, .. } => {
            logo.as_deref().into_iter().collect()
        }
        Inhoud::Foto { foto, .. } => foto.as_deref().into_iter().collect(),
        Inhoud::Afbeelding { bestand, .. } => vec![bestand],
        Inhoud::Kolommengrafiek { logos: Some(logos), .. } => logos.iter().flatten().map(String::as_str).collect(),
        Inhoud::Fractielijst { voor, tegen, .. } => voor.iter().chain(tegen).filter_map(|f| f.logo.as_deref()).collect(),
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(beeld: &image::RgbaImage) -> Vec<u8> {
        let mut uit = std::io::Cursor::new(Vec::new());
        beeld.write_to(&mut uit, image::ImageFormat::Png).unwrap();
        uit.into_inner()
    }

    #[test]
    fn een_bestand_wordt_herkend_aan_zijn_bytes_en_niet_aan_zijn_naam() {
        let logo = png(&image::RgbaImage::from_pixel(8, 4, image::Rgba([200, 0, 0, 255])));
        // een PNG met de naam .jpg is toch een PNG
        let Ok(Bestand::Beeld(b)) = lees_bestand("logos/a.jpg", logo.clone()) else { panic!("geen beeld") };
        assert_eq!(b.size(), [8, 4]);
        assert_eq!(b.mips().len(), 4, "met kleinere kopieën, zodat een groot logo klein scherp is");
        let letter = include_bytes!("../../../renderer/assets/fonts/DejaVuSerif-Bold.ttf").to_vec();
        assert_eq!(lees_bestand("kop.ttf", letter.clone()), Ok(Bestand::Letter(letter)));
        assert!(lees_bestand("logos/kapot.png", b"geen beeld".to_vec()).is_err());
    }

    #[test]
    fn alleen_een_portretfoto_verliest_zijn_witte_achtergrond() {
        let foto = png(&image::RgbaImage::from_fn(40, 50, |x, y| {
            let hoofd = (10..30).contains(&x) && y >= 10;
            image::Rgba(if hoofd { [90, 70, 60, 255] } else { [250, 250, 250, 255] })
        }));
        let hoek = |naam: &str| match lees_bestand(naam, foto.clone()) {
            Ok(Bestand::Beeld(b)) => b.mips()[0][3],
            andere => panic!("{andere:?}"),
        };
        assert_eq!(hoek("fotos/open-data/a"), 0);
        assert_eq!(hoek("logos/a.png"), 255);
    }
}

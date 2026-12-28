//! De 2D-graphics op de videokaart: de streken van [`layout2d`] over de Zaal, over een kleur of over een afbeelding.
//!
//! Zo gebruikt een uitgang het:
//!
//! 1. Eén keer: [`laad_glasplaten`], en [`Bestanden`] voor deze renderer van de engine.
//! 2. Bij elke nieuwe Stand: [`Bestanden::volg`] en [`Laag::volg`].
//! 3. Elk beeld, na de stap van de [`Beeldklok`]: [`Bestanden::ontvang`], dan [`teken`]. Is het [`Graphicdeel::bedekt`],
//!    dan hoeft er geen Zaal, Kaart of studio onder: leg het met [`Graphicdeel::over`] op een leeg [`Frame`]. Anders met
//!    [`Graphicdeel::over_zaal`] of [`Graphicdeel::over`] op het beeld van die wereld.
//!
//! De Zaal mag alleen stilstaan ([`heaven_render::Base::Keep`]) zolang [`Graphicdeel::wereld`] gelijk blijft: de
//! onscherpte, de kleur en de belichting zitten in het getraceerde beeld.

use anyhow::Result;
use glam::Vec2;
use heaven_gpu::Gpu;
use heaven_render::{Base, Blending, Fill, Frame, ImageId, Lens, PassId, Renderer, Stroke};

use crate::bestanden::Bestanden;
use crate::klok::Beeldklok;
use crate::layout2d::{self, Laag, Moment, Wereldbeeld, Zaalopbouw};

#[cfg(test)]
mod proef;

/// De shader voor de Glasplaten, één keer per renderer.
pub fn laad_glasplaten(gpu: &Gpu, renderer: &mut Renderer) -> Result<PassId> {
    renderer.pass(gpu, "glasplaten.slang")
}

/// Het moment en de maat van één beeld.
#[derive(Clone, Copy, Debug)]
pub struct Beeldmoment<'a> {
    pub klok: &'a Beeldklok,
    /// De uitzendtijd van de server in seconden ([`crate::camera::Camerabeelden::uitzendtijd`]), alleen voor het eindeloze
    /// draaien van de Glasplaten.
    pub uitzendtijd: f64,
    pub maat: [u32; 2],
    /// Van [`crate::zaal::Volging::opbouw`].
    pub opbouw: Option<Zaalopbouw<'a>>,
    pub glasplaten: PassId,
}

/// Wat een [`Laag`] aan één beeld bijdraagt.
#[derive(Clone, Debug, PartialEq)]
pub struct Graphicdeel {
    /// De onderste eerst, voor [`Blending::Light`].
    pub streken: Vec<Stroke>,
    /// Hoe onscherp, grijs en donker de wereld erachter hoort te zijn.
    pub wereld: Wereldbeeld,
    /// Een effen kleur of een afbeelding dekt het hele beeld af: van de wereld erachter is niets te zien.
    pub bedekt: bool,
}

/// De Graphics van deze laag op dit moment.
pub fn teken(laag: &Laag, bestanden: &mut Bestanden, nu: &Beeldmoment) -> Graphicdeel {
    let moment = Moment {
        klok: nu.klok,
        uitzendtijd: nu.uitzendtijd,
        breedte: nu.maat[0],
        beelden: &bestanden.beelden,
        glasplaten: Some(nu.glasplaten),
        opbouw: nu.opbouw,
    };
    let beeld = layout2d::teken(laag, &mut bestanden.kast, &moment);
    let bedekt = beeld.streken.iter().any(|s| dekt(s, nu.maat, |id| bestanden.is_dekkend(id)));
    Graphicdeel { streken: beeld.streken, wereld: beeld.wereld, bedekt }
}

/// Of deze streek het hele beeld ondoorzichtig vult.
fn dekt(streek: &Stroke, maat: [u32; 2], is_dekkend: impl Fn(ImageId) -> bool) -> bool {
    let Stroke::Card { rect, radii: [0.0, 0.0, 0.0, 0.0], fill, .. } = streek else { return false };
    let heel = rect.low.cmple(Vec2::ZERO).all() && rect.high.cmpge(Vec2::from_array(maat.map(|m| m as f32))).all();
    heel && match fill {
        Fill::Ink(inkt) => inkt[3] >= 1.0,
        Fill::Image { image, ink, .. } => ink[3] >= 1.0 && is_dekkend(*image),
        Fill::Gradient(_) => false,
    }
}

impl Graphicdeel {
    /// Over een beeld dat zelf al klaar is.
    pub fn over(self, frame: &mut Frame) {
        if self.bedekt {
            frame.base = Base::Clear([0.0, 0.0, 0.0, 1.0]);
            frame.words.clear();
        }
        frame.words.extend(self.streken);
        frame.blending = Blending::Light;
    }

    /// Over het beeld van [`crate::zaal::Volging::beeld`], dat zo onscherp, grijs en donker wordt als [`Wereldbeeld`]
    /// vraagt.
    pub fn over_zaal(self, frame: &mut Frame, maat: [u32; 2]) {
        pas_zaal_aan(&self.wereld, frame, maat);
        self.over(frame);
    }
}

/// Maakt het beeld van de Zaal zo onscherp, grijs en donker als de Graphic vraagt, en klaar om er iets overheen te leggen.
pub(crate) fn pas_zaal_aan(w: &Wereldbeeld, frame: &mut Frame, maat: [u32; 2]) {
    if w.onscherp_px > 0.0 {
        frame.camera.lens = Some(overal_onscherp(w.onscherp_px, frame.camera.width, maat));
    }
    frame.finish.saturation *= w.verzadiging;
    frame.finish.exposure *= w.stops.exp2();
    if frame.blending == Blending::Screen {
        frame.words.iter_mut().for_each(als_licht);
        frame.blending = Blending::Light;
    }
}

/// Een lens die alles even onscherp maakt: scherp vlak voor het glas, dus de hele wereld ligt ver daarachter. `px` is hoe
/// breed een punt wordt, in pixels van het 1080p-beeld.
fn overal_onscherp(px: f32, beeldhoek: f32, maat: [u32; 2]) -> Lens {
    // De engine rekent met een sensor van 36 mm en met de halve breedte van de vlek in een half zo groot beeld:
    // brandpunt² / (fstop × (scherp − brandpunt)) / 2 / 36 × breedte.
    let brandpunt = 18.0 / (beeldhoek / 2.0).tan();
    let scherp = brandpunt * 1.02;
    let vlek = px / 4.0 * maat[1] as f32 / 1080.0;
    let breedte = maat[0] as f32 / 2.0;
    Lens { fstop: brandpunt * brandpunt / (scherp - brandpunt) / 72.0 * breedte / vlek, focus: scherp / 1000.0 }
}

/// De Zaal legt haar studioverloop over het beeld met de getallen van het scherm; Graphics mengen als licht, en een beeld
/// mengt maar op één manier. Dit past de dekking aan, zodat een middelgrijs eronder precies even donker wordt en de rest
/// bijna: hooguit 0,02 op de schaal van 0 tot 1.
fn als_licht(streek: &mut Stroke) {
    const MIDDEN: f32 = 0.5;
    let licht = |c: f32| if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) };
    let Stroke::Card { fill: Fill::Gradient(verloop), .. } = streek else { return };
    for (_, inkt) in &mut verloop.stops {
        let kleur = (inkt[0] + inkt[1] + inkt[2]) / 3.0;
        let samen = MIDDEN + (kleur - MIDDEN) * inkt[3];
        inkt[3] = (licht(MIDDEN) - licht(samen)) / (licht(MIDDEN) - licht(kleur));
    }
}

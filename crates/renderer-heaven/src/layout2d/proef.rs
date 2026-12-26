//! De proeven van de 2D-graphics, zonder videokaart: de vaste Sjablonen met cijfers, hun streken en hun beweging.

mod beelden;
mod beweging;
mod blokken;
pub(crate) mod gegevens;
pub(crate) mod schilder;
mod sjablonen;
mod snelheid;

use glam::{Affine2, Vec2, vec2};
use heaven_asset::{Fill, Fonts, Ink, Rect, Stroke};

/// Een streek zonder zijn groepen, in pixels van het beeld.
#[derive(Clone, Debug)]
struct Los {
    /// Van tekst: de breedte van de letters, van de bovenkant van een hoofdletter tot de lijn waar ze op staan.
    vak: Rect,
    tekst: Option<String>,
    em: f32,
    inkt: Ink,
}

/// Alle streken die te zien zijn, uit hun groepen.
fn los(streken: &[Stroke], fonts: &mut Fonts) -> Vec<Los> {
    fn loop_langs(streken: &[Stroke], fonts: &mut Fonts, turn: Affine2, share: f32, uit: &mut Vec<Los>) {
        for s in streken {
            let (vak, tekst, em, inkt) = match s {
                Stroke::Group { place, strokes } => {
                    loop_langs(strokes, fonts, turn * place.turn, share * place.share, uit);
                    continue;
                }
                Stroke::Write { text, font, em, at, ink, .. } => {
                    let breed = fonts.wide(text, *font, *em);
                    (Rect::new(*at - vec2(0.0, 0.7 * em), *at + vec2(breed, 0.0)), Some(text.clone()), *em, *ink)
                }
                Stroke::Card { rect, fill, .. } => {
                    let inkt = match fill {
                        Fill::Ink(k) | Fill::Image { ink: k, .. } => *k,
                        Fill::Gradient(g) => g.stops[0].1,
                    };
                    (*rect, None, 0.0, inkt)
                }
                Stroke::Own { rect, .. } => (*rect, None, 0.0, [1.0; 4]),
                s => panic!("onverwachte streek: {s:?}"),
            };
            let hoeken = [vak.low, vec2(vak.high.x, vak.low.y), vak.high, vec2(vak.low.x, vak.high.y)];
            let hoeken = hoeken.map(|p| turn.transform_point2(p));
            let low = hoeken.into_iter().fold(Vec2::INFINITY, Vec2::min);
            let high = hoeken.into_iter().fold(Vec2::NEG_INFINITY, Vec2::max);
            uit.push(Los { vak: Rect::new(low, high), tekst, em, inkt: [inkt[0], inkt[1], inkt[2], inkt[3] * share] });
        }
    }
    let mut uit = Vec::new();
    loop_langs(streken, fonts, Affine2::IDENTITY, 1.0, &mut uit);
    uit
}

/// Alleen de teksten.
fn teksten(streken: &[Stroke], fonts: &mut Fonts) -> Vec<(String, Los)> {
    los(streken, fonts).into_iter().filter_map(|l| Some((l.tekst.clone()?, l))).collect()
}

fn vind<'t>(teksten: &'t [(String, Los)], tekst: &str) -> &'t Los {
    let gevonden = teksten.iter().find(|(t, _)| t == tekst);
    &gevonden.unwrap_or_else(|| panic!("{tekst:?} staat niet in {:?}", teksten.iter().map(|(t, _)| t).collect::<Vec<_>>())).1
}

//! Het tekenwerk bij het Podiumbeeld ([`gedeeld::podiumbeeld`]): de tekst op het glas, de ledwand achter de tafel,
//! de poster op de zijpanelen en het grote scherm vooraan. Alles staat in één UI-beeld ([`MAAT`]), en elk vlak in
//! de studio toont daar zijn eigen deel van.
//!
//! De maten op het glas komen uit [`super::podium`], zodat de tekst precies bij de staven en stippen past.

use bevy::prelude::*;
use gedeeld::Kleur;
use gedeeld::cijfers::Partij;
use gedeeld::podiumbeeld::{Bord, Lijstregel, Podiumbeeld, Poster, Staaf, Wie, afkorting, met_teken};
use gedeeld::sjabloon::{GRIJS, Stijl};

use super::podium::{self, BOOG_Y, BREED, HOOG, KOPBAAN, VOET};
use crate::bestanden::Bestanden;
use crate::blokken::{beeld_deel, leesbaar_op};
use crate::kaart::{srgb, tekst};

/// Pixels per meter op het glas.
const PPM: f32 = 720.0;
/// De ledwand met de achterwand links en rechts ervan, in meters.
pub const WAND_M: Vec2 = Vec2::new(6.0, 2.035);
/// De delen van het beeld: links, boven, breed en hoog, in pixels.
pub const GLAS: [f32; 4] = [0.0, 0.0, BREED * PPM, HOOG * PPM];
pub const WAND: [f32; 4] = [0.0, 728.0, 2400.0, 814.0];
pub const POSTER: [f32; 4] = [2408.0, 728.0, 402.0, 814.0];
pub const SCHERM: [f32; 4] = [2818.0, 0.0, 771.0, 1542.0];
pub const MAAT: (u32, u32) = (3592, 1544);
/// Zo breed en hoog zijn de ledwand, de poster en het grote scherm in het ontwerp.
const WAND_PX: Vec2 = Vec2::new(2940.0, 997.0);
const POSTER_PX: Vec2 = Vec2::new(492.0, 997.0);
const SCHERM_PX: Vec2 = Vec2::new(862.0, 1724.0);

/// De zee op de ledwand, zoals op de kaarten van het programma; ook het vlak achter een titel.
pub const ZEE: Kleur = Kleur { r: 0x23, g: 0x43, b: 0x68 };
const TITELVLAK: Kleur = Kleur { r: 0x14, g: 0x29, b: 0x4a };
/// Winst en verlies zijn op het donkere glas lichter dan de stemkleuren.
const WINST: Kleur = Kleur { r: 0x3d, g: 0xdc, b: 0x84 };
const VERLIES: Kleur = Kleur { r: 0xff, g: 0x5a, b: 0x6a };

/// Het deel van het beeld als uv: links, boven, rechts en onder.
pub fn uv([x, y, b, h]: [f32; 4]) -> [f32; 4] {
    let (breed, hoog) = (MAAT.0 as f32, MAAT.1 as f32);
    [x / breed, y / hoog, (x + b) / breed, (y + h) / hoog]
}

/// De uv van een stuk van de ledwand: links, onder, rechts en boven, in meters vanaf zijn midden.
pub fn uv_wand([x0, y0, x1, y1]: [f32; 4]) -> [f32; 4] {
    let [x, y, b, h] = WAND;
    let m = Vec2::new(b, h) / WAND_M;
    uv([x + (x0 + WAND_M.x / 2.0) * m.x, y + (WAND_M.y / 2.0 - y1) * m.y, (x1 - x0) * m.x, (y1 - y0) * m.y])
}

/// De uv van een stuk van het glas: links, onder, rechts en boven, in meters.
pub fn uv_glas([x0, y0, x1, y1]: [f32; 4]) -> [f32; 4] {
    uv([(x0 + BREED / 2.0) * PPM, (HOOG - y1) * PPM, (x1 - x0) * PPM, (y1 - y0) * PPM])
}

pub struct Tekenaar<'a, 'w, 's> {
    pub commands: &'a mut Commands<'w, 's>,
    pub bestanden: &'a mut Bestanden,
    pub beelden: &'a Assets<Image>,
    pub stijl: &'a Stijl,
    /// Hoeveel UI-pixels een pixel van het ontwerp is.
    pub s: f32,
    pub wortel: Entity,
}

#[derive(Clone, Copy, PartialEq)]
enum Kant {
    Links,
    Midden,
    Rechts,
}

/// Een regel tekst: het midden van zijn hoogte, waar hij begint, ophoudt of om heen staat, en hoe breed hij
/// hooguit is. Past hij niet, dan wordt de letter kleiner.
struct Regel {
    x: f32,
    y: f32,
    maat: f32,
    ruimte: f32,
    kant: Kant,
    kleur: Color,
    vet: bool,
}

impl Tekenaar<'_, '_, '_> {
    /// Tekent alles opnieuw. `kaart` is het beeld van de kaart op de ledwand.
    pub fn alles(&mut self, p: &Podiumbeeld, kaart: Option<Handle<Image>>) {
        let (hier, s) = (self.wortel, self.s);
        self.commands.entity(hier).despawn_related::<Children>();
        for (vak, wat) in [(GLAS, 0), (WAND, 1), (POSTER, 2), (SCHERM, 3)] {
            self.wortel = self.vak(hier, vak, None);
            match wat {
                0 => self.glas(p),
                1 => {
                    self.s = s * WAND[2] / WAND_PX.x;
                    self.wand(p, kaart.clone());
                }
                2 => {
                    self.s = s * POSTER[2] / POSTER_PX.x;
                    if let Some(poster) = &p.poster {
                        self.poster(poster);
                    }
                }
                _ => {
                    self.s = s * SCHERM[2] / SCHERM_PX.x;
                    self.scherm(p);
                }
            }
            self.s = s;
        }
        self.wortel = hier;
    }

    fn vak(&mut self, ouder: Entity, [x, y, b, h]: [f32; 4], kleur: Option<Color>) -> Entity {
        let s = self.s;
        let mut e = self.commands.spawn((
            ChildOf(ouder),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(x * s),
                top: Val::Px(y * s),
                width: Val::Px(b * s),
                height: Val::Px(h * s),
                overflow: Overflow::clip(),
                ..default()
            },
        ));
        if let Some(kleur) = kleur {
            e.insert(BackgroundColor(kleur));
        }
        e.id()
    }

    fn vlak(&mut self, vak: [f32; 4], kleur: Color) -> Entity {
        self.vak(self.wortel, vak, Some(kleur))
    }

    fn verloop(&mut self, vak: [f32; 4], hoek: f32, van: Color, naar: Color) {
        let e = self.vak(self.wortel, vak, None);
        self.commands.entity(e).insert(BackgroundGradient::from(LinearGradient::new(
            hoek.to_radians(),
            vec![ColorStop::percent(van, 0.0), ColorStop::percent(naar, 100.0)],
        )));
    }

    fn schrijf(&mut self, t: &str, r: Regel) {
        // een letter is gemiddeld iets meer dan een halve letterhoogte breed
        let breed = t.chars().map(|c| if c.is_uppercase() { 0.74 } else if "il., '".contains(c) { 0.34 } else { 0.62 }).sum::<f32>();
        let maat = r.maat.min(r.ruimte / breed.max(0.1));
        let links = match r.kant {
            Kant::Links => r.x,
            Kant::Midden => r.x - r.ruimte / 2.0,
            Kant::Rechts => r.x - r.ruimte,
        };
        let vak = self.vak(self.wortel, [links, r.y - r.maat, r.ruimte, r.maat * 2.0], None);
        self.commands.entity(vak).entry::<Node>().and_modify(move |mut n| {
            n.align_items = AlignItems::Center;
            n.justify_content = match r.kant {
                Kant::Links => JustifyContent::FlexStart,
                Kant::Midden => JustifyContent::Center,
                Kant::Rechts => JustifyContent::FlexEnd,
            };
            n.overflow = Overflow::visible();
        });
        let letter = if r.vet { &self.stijl.lettertypes.cijfers } else { &self.stijl.lettertypes.tekst };
        let e = tekst(self.commands, self.bestanden, vak, letter, maat * self.s, r.kleur);
        self.commands.entity(e).insert(Text::new(t));
    }

    /// Het logo van een Partij, of haar korte naam op haar kleur.
    fn logo(&mut self, p: &Partij, x: f32, y: f32, r: f32) {
        let vak = self.vak(self.wortel, [x - r, y - r, 2.0 * r, 2.0 * r], None);
        let logo = p.logo.as_deref().and_then(|l| {
            self.bestanden.vraag(l);
            self.bestanden.beeld(l)
        });
        if let Some(logo) = logo {
            let maat = 2.0 * r * self.s;
            beeld_deel(self.commands, vak, logo, self.beelden, maat, maat, false, 1.0, 1.0);
            return;
        }
        let kleur: Kleur = p.kleur.parse().unwrap_or(GRIJS);
        let rand = Val::Px(r * 0.07 * self.s);
        self.commands.entity(vak).insert((BackgroundColor(srgb(kleur)), BorderColor::all(Color::srgba(0.86, 0.87, 0.96, 0.85)))).entry::<Node>().and_modify(move |mut n| {
            n.border = UiRect::all(rand);
            n.border_radius = BorderRadius::MAX;
        });
        self.schrijf(&p.kort, Regel { x, y, maat: r * 0.72, ruimte: r * 1.6, kant: Kant::Midden, kleur: leesbaar_op(kleur), vet: true });
    }

    fn wit(&self) -> Color {
        srgb(self.stijl.kleuren.tekst)
    }

    fn hoofd(&self) -> Color {
        srgb(self.stijl.kleuren.hoofd)
    }

    fn verschil(&self, v: i32) -> Color {
        match v {
            0 => self.wit(),
            1.. => srgb(WINST),
            _ => srgb(VERLIES),
        }
    }

    // ======================= het glas =======================

    /// Tekst op het glas, met plek en maat in meters: 0 is het midden van de voet.
    #[expect(clippy::too_many_arguments, reason = "een plek, een maat en hoe hij eruitziet")]
    fn op_glas(&mut self, t: &str, x: f32, y: f32, maat: f32, ruimte: f32, kant: Kant, kleur: Color, vet: bool) {
        self.schrijf(t, Regel { x: (x + BREED / 2.0) * PPM, y: (HOOG - y) * PPM, maat: maat * PPM, ruimte: ruimte * PPM, kant, kleur, vet });
    }

    fn vlak_op_glas(&mut self, [x0, y0, x1, y1]: [f32; 4], kleur: Color) -> Entity {
        self.vlak([(x0 + BREED / 2.0) * PPM, (HOOG - y1) * PPM, (x1 - x0) * PPM, (y1 - y0) * PPM], kleur)
    }

    fn logo_op_glas(&mut self, p: &Partij, x: f32, y: f32, r: f32) {
        self.logo(p, (x + BREED / 2.0) * PPM, (HOOG - y) * PPM, r * PPM);
    }

    /// Wie er onder een staaf staat: het logo, of de letters van de Provincie.
    fn wie(&mut self, wie: &Wie, x: f32, y: f32, r: f32) {
        match wie {
            Wie::Partij(p) => self.logo_op_glas(p, x, y, r),
            Wie::Provincie { onderdeel, .. } => self.op_glas(afkorting(*onderdeel), x, VOET - 0.075, 0.085, 0.2, Kant::Midden, self.wit(), true),
        }
    }

    fn glas(&mut self, p: &Podiumbeeld) {
        let (wit, hoofd) = (self.wit(), self.hoofd());
        let kop_y = HOOG - KOPBAAN / 2.0 - 0.005;
        let kop = |t: &mut Self| {
            t.op_glas(&p.kop, -BREED / 2.0 + 0.10, kop_y, 0.082, 1.7, Kant::Links, wit, true);
            t.op_glas(&p.regel, BREED / 2.0 - 0.10, kop_y, 0.066, 0.95, Kant::Rechts, hoofd, false);
        };
        match &p.bord {
            Bord::Leeg => {}
            Bord::Staven(staven) => {
                kop(self);
                for ((vak, hoog), s) in podium::vakken(staven.len()).zip(podium::hoogtes(staven)).zip(staven) {
                    let top = VOET + hoog;
                    self.op_glas(&s.zetels.to_string(), vak.x, top + 0.072, 0.135, vak.breed * 1.05, Kant::Midden, wit, true);
                    if let Some(v) = s.verschil.filter(|v| *v != 0) {
                        self.op_glas(&met_teken(v), vak.x, top + 0.170, 0.088, vak.breed, Kant::Midden, self.verschil(v), true);
                    }
                    self.wie(&s.wie, vak.x, VOET - 0.030, vak.logo);
                }
            }
            Bord::Verschil(staven) => {
                kop(self);
                let (nul, hoogtes) = podium::verschillen(staven);
                for ((vak, hoog), Staaf { wie, verschil, .. }) in podium::vakken(staven.len()).zip(hoogtes).zip(staven) {
                    let v = verschil.unwrap_or(0);
                    let y = nul + hoog + if v < 0 { -0.066 } else { 0.066 };
                    self.op_glas(&met_teken(v), vak.x, y, 0.115, vak.breed * 1.05, Kant::Midden, self.verschil(v), true);
                    self.wie(wie, vak.x, VOET / 2.0 + 0.003, vak.logo.min(VOET / 2.0 - 0.004));
                }
            }
            Bord::Boog { stoelen, partijen } => {
                self.op_glas(&stoelen.len().to_string(), 0.0, BOOG_Y + 0.115, 0.23, 0.6, Kant::Midden, wit, true);
                self.op_glas("zetels", 0.0, BOOG_Y - 0.025, 0.07, 0.6, Kant::Midden, wit, false);
                // de helft links van de boog en de helft rechts, op dezelfde hoogte
                let helft = partijen.len().div_ceil(2);
                let hoog = 0.112f32;
                for (i, r) in partijen.iter().enumerate() {
                    let x = if i < helft { -BREED / 2.0 + 0.07 } else { BREED / 2.0 - 0.07 - 0.44 };
                    let y = HOOG - 0.075 - (i % helft) as f32 * ((HOOG - 0.14) / helft.max(7) as f32) - hoog;
                    let kleur: Kleur = r.partij.kleur.parse().unwrap_or(GRIJS);
                    self.vlak_op_glas([x, y, x + 0.44, y + hoog], srgb(kleur));
                    self.op_glas(&r.partij.kort, x + 0.025, y + hoog / 2.0, 0.072, 0.29, Kant::Links, leesbaar_op(kleur), true);
                    self.op_glas(&r.tekst, x + 0.44 - 0.025, y + hoog / 2.0, 0.080, 0.12, Kant::Rechts, leesbaar_op(kleur), true);
                }
            }
            Bord::Ruiten { partijen, balk } => {
                let (mut eerste, mut laatste) = (0.0, 0.0);
                for (i, ((m, r), regel)) in podium::ruiten(partijen.len()).zip(partijen).enumerate() {
                    self.logo_op_glas(&regel.partij, m.x, m.y, r * 0.60);
                    let (b, y) = ((r * 0.62).max(0.10), m.y - r - 0.03);
                    self.kastje([m.x - b, y - 0.215, m.x + b, y]);
                    self.op_glas(&regel.tekst, m.x, y - 0.082, 0.15, b * 1.8, Kant::Midden, wit, true);
                    self.op_glas(if regel.getal == 1 { "zetel" } else { "zetels" }, m.x, y - 0.174, 0.052, b * 1.8, Kant::Midden, wit, false);
                    if i == 0 {
                        eerste = m.x;
                    }
                    laatste = m.x;
                }
                // de haak die ze samen neemt, met de som in het midden
                let midden = (eerste + laatste) / 2.0;
                let y = 0.115;
                self.kastje([midden - 0.27, y - 0.085, midden + 0.27, y + 0.085]);
                self.op_glas(&balk.zetels.to_string(), midden - 0.10, y, 0.16, 0.3, Kant::Midden, wit, true);
                self.op_glas("samen", midden + 0.13, y - 0.005, 0.066, 0.24, Kant::Midden, wit, false);
                if laatste > eerste {
                    let d = 0.004;
                    self.vlak_op_glas([eerste - d, y - d, eerste + d, 0.285], wit);
                    self.vlak_op_glas([laatste - d, y - d, laatste + d, 0.285], wit);
                    self.vlak_op_glas([eerste, y - d, midden - 0.31, y + d], wit);
                    self.vlak_op_glas([midden + 0.31, y - d, laatste, y + d], wit);
                }
                let x = BREED / 2.0 - 0.45;
                let streep = srgb(self.stijl.kleuren.hoofd);
                self.vlak_op_glas([x - 0.46, 0.10, x - 0.456, HOOG - 0.10], streep);
                let te_kort = i32::from(balk.zetels) - i32::from(balk.drempel);
                let (boven, getal, onder) = match te_kort {
                    0 => ("Precies genoeg".into(), balk.zetels.to_string(), "voor een meerderheid".into()),
                    1.. => ("Meerderheid, met".into(), met_teken(te_kort), format!("boven de {} zetels", balk.drempel)),
                    _ => ("Tekort".into(), met_teken(te_kort), format!("{} is een meerderheid", balk.drempel)),
                };
                let boven: String = boven;
                self.op_glas(&boven, x, 0.80, 0.092, 0.82, Kant::Midden, wit, true);
                self.op_glas(&getal, x, 0.50, 0.40, 0.84, Kant::Midden, srgb(self.stijl.kleuren.accent), true);
                self.op_glas(&onder, x, 0.20, 0.066, 0.84, Kant::Midden, wit, false);
            }
            Bord::Winnaars(kolom) => {
                for (i, ((x, breed, r), (partij, provincies))) in podium::kolommen(kolom.len()).zip(kolom).enumerate() {
                    self.logo_op_glas(partij, x - breed * 0.18, 0.62, r * 0.60);
                    self.op_glas(&provincies.len().to_string(), x + breed * 0.22, 0.62, (breed * 0.30).min(0.40), breed * 0.45, Kant::Midden, wit, true);
                    let maat = if kolom.len() > 2 { 0.054 } else { 0.062 };
                    let namen: Vec<String> = provincies.iter().map(|o| gedeeld::ar::provincienaam(*o)).collect();
                    for (n, regel) in regels(&namen, (breed * 0.90 / (maat * 0.56)) as usize).iter().enumerate() {
                        self.op_glas(regel, x, 0.285 - n as f32 * maat * 1.28, maat, breed * 0.94, Kant::Midden, wit, false);
                    }
                    if i > 0 {
                        let x = x - breed / 2.0;
                        self.vlak_op_glas([x - 0.002, 0.10, x + 0.002, HOOG - 0.10], hoofd);
                    }
                }
            }
            Bord::Binnen(provincies) => {
                let (plekken, maat) = podium::tegels();
                for (m, (o, er)) in plekken.into_iter().zip(provincies) {
                    let kleur = if *er { leesbaar_op(podium::TEGEL_AAN) } else { wit.with_alpha(0.75) };
                    self.op_glas(&gedeeld::ar::provincienaam(*o), m.x, m.y + 0.055, 0.066, maat.x - 0.03, Kant::Midden, kleur, true);
                    self.op_glas(if *er { "binnen" } else { "wacht" }, m.x, m.y - 0.065, 0.060, maat.x - 0.04, Kant::Midden, kleur, false);
                }
            }
        }
    }

    /// Een donker kastje met een dunne rand, zoals onder de ruiten.
    fn kastje(&mut self, vak: [f32; 4]) {
        let e = self.vlak_op_glas(vak, Color::srgba(0.10, 0.10, 0.22, 0.72));
        let s = self.s;
        self.commands.entity(e).insert(BorderColor::all(Color::srgba(0.80, 0.81, 0.95, 0.6))).entry::<Node>().and_modify(move |mut n| {
            n.border = UiRect::all(Val::Px(2.0 * s));
            n.border_radius = BorderRadius::all(Val::Px(12.0 * s));
        });
    }

    // ======================= de ledschermen =======================

    /// Zonder kaart staat alleen de titel er: de achtergrond met de glasscherven staat al op de schermen van de
    /// studio, en loopt door over alle wanden.
    fn wand(&mut self, p: &Podiumbeeld, kaart: Option<Handle<Image>>) {
        let Vec2 { x: b, y: h } = WAND_PX;
        // de titel past op het middelste scherm
        let ruimte = b / 2.0 - 160.0;
        let (wit, hoofd) = (self.wit(), self.hoofd());
        if let Some(kaart) = kaart {
            let vak = self.vak(self.wortel, [0.0, 0.0, b, h], None);
            self.commands.entity(vak).insert(ImageNode { image: kaart, image_mode: NodeImageMode::Stretch, ..default() });
            // in een balk over de kaart, zoals het programma dat doet
            let breed = (p.titel.chars().count() as f32 * 54.0 + 150.0).min(ruimte);
            self.vlak([(b - breed) / 2.0, 46.0, breed, 164.0], srgb(TITELVLAK));
            self.schrijf(&p.titel, Regel { x: b / 2.0, y: 128.0, maat: 100.0, ruimte: breed - 70.0, kant: Kant::Midden, kleur: wit, vet: true });
        } else {
            self.schrijf(&p.titel, Regel { x: b / 2.0, y: 118.0, maat: 124.0, ruimte, kant: Kant::Midden, kleur: wit, vet: true });
            self.schrijf(&p.onder, Regel { x: b / 2.0, y: 226.0, maat: 66.0, ruimte, kant: Kant::Midden, kleur: hoofd, vet: false });
        }
    }

    fn poster(&mut self, p: &Poster) {
        let Vec2 { x: b, y: h } = POSTER_PX;
        let kleur = p.partij.as_ref().map(|p| p.kleur.parse().unwrap_or(GRIJS));
        let letters = kleur.map_or(self.wit(), leesbaar_op);
        let y = if let (Some(partij), Some(kleur)) = (&p.partij, kleur) {
            self.vlak([0.0, 0.0, b, h], srgb(kleur));
            self.verloop([0.0, 0.0, b, h], 165.0, Color::WHITE.with_alpha(0.16), Color::BLACK.with_alpha(0.30));
            self.logo(partij, b / 2.0, h * 0.27, b * 0.34);
            h * 0.61
        } else {
            h * 0.42
        };
        self.schrijf(&p.getal, Regel { x: b / 2.0, y, maat: 310.0, ruimte: b * 0.88, kant: Kant::Midden, kleur: letters, vet: true });
        self.schrijf(&p.onder, Regel { x: b / 2.0, y: y + 180.0, maat: 74.0, ruimte: b * 0.88, kant: Kant::Midden, kleur: letters, vet: true });
    }

    /// De hele lijst onder elkaar. De boven- en onderkant van dit scherm vallen vaak buiten beeld.
    fn scherm(&mut self, p: &Podiumbeeld) {
        let b = SCHERM_PX.x;
        let (wit, hoofd) = (self.wit(), self.hoofd());
        self.schrijf(&p.titel, Regel { x: b / 2.0, y: 268.0, maat: 96.0, ruimte: b - 110.0, kant: Kant::Midden, kleur: wit, vet: true });
        let onder = if p.regel.is_empty() { &p.onder } else { &p.regel };
        self.schrijf(onder, Regel { x: b / 2.0, y: 350.0, maat: 48.0, ruimte: b - 130.0, kant: Kant::Midden, kleur: hoofd, vet: false });
        let (boven, hoog) = (404.0, 1090.0);
        let glas = self.vlak([44.0, boven, b - 88.0, hoog], Color::srgba(0.62, 0.60, 0.92, 0.16));
        let s = self.s;
        self.commands.entity(glas).insert(BorderColor::all(Color::srgba(0.81, 0.82, 0.94, 0.55))).entry::<Node>().and_modify(move |mut n| {
            n.border = UiRect::all(Val::Px(3.0 * s));
        });
        let stap = (hoog / p.lijst.len().max(1) as f32).min(150.0);
        let begin = boven + (hoog - stap * p.lijst.len() as f32) / 2.0;
        for (i, r) in p.lijst.iter().enumerate() {
            self.lijstregel(r, begin + stap * (i as f32 + 0.5), stap, b);
        }
    }

    fn lijstregel(&mut self, r: &Lijstregel, y: f32, stap: f32, b: f32) {
        let wit = self.wit();
        let straal = (stap * 0.40).min(50.0);
        let letter = (stap * 0.72).min(74.0);
        let mut x = 78.0;
        match &r.wie {
            Wie::Partij(p) => {
                self.logo(p, x + straal, y, straal);
                x += 2.0 * straal + 26.0;
            }
            Wie::Provincie { onderdeel, .. } if r.balk.is_some() => {
                self.schrijf(afkorting(*onderdeel), Regel { x, y, maat: letter * 0.86, ruimte: 100.0, kant: Kant::Links, kleur: wit, vet: true });
                x += 126.0;
            }
            Wie::Provincie { onderdeel, .. } => {
                self.schrijf(&gedeeld::ar::provincienaam(*onderdeel), Regel { x, y, maat: letter * 0.76, ruimte: 430.0, kant: Kant::Links, kleur: wit, vet: true });
            }
        }
        let rechts = b - 78.0;
        let Some(deel) = r.balk else {
            // de Provincie, met haar grootste Partij en het getal rechts
            if let Some(p) = &r.partij {
                self.logo(p, rechts - 150.0, y, straal);
            }
            let kleur = if r.partij.is_some() { wit } else { srgb(r.wie.kleur()) };
            self.schrijf(&r.getal, Regel { x: rechts, y, maat: letter * if r.partij.is_some() { 1.0 } else { 0.7 }, ruimte: 230.0, kant: Kant::Rechts, kleur, vet: true });
            return;
        };
        let ruimte = rechts - x - 230.0;
        let (breed, dik) = ((ruimte * deel).max(10.0), stap * 0.50);
        self.vlak([x, y - dik / 2.0, breed, dik], srgb(r.wie.kleur()));
        self.vlak([x - 3.0, y - stap * 0.42, 3.0, stap * 0.84], srgb(self.stijl.kleuren.hoofd));
        self.schrijf(&r.getal, Regel { x: x + breed + 18.0, y, maat: letter, ruimte: 110.0, kant: Kant::Links, kleur: wit, vet: true });
        if let Some(v) = r.verschil.filter(|v| *v != 0) {
            self.schrijf(&met_teken(v), Regel { x: rechts, y, maat: letter * 0.76, ruimte: 105.0, kant: Kant::Rechts, kleur: self.verschil(v), vet: true });
        }
    }
}

/// Zet namen met komma's in regels van hooguit `lang` tekens.
fn regels(namen: &[String], lang: usize) -> Vec<String> {
    let mut uit: Vec<String> = Vec::new();
    for (i, naam) in namen.iter().enumerate() {
        let naam = if i + 1 < namen.len() { format!("{naam},") } else { naam.clone() };
        match uit.last_mut() {
            Some(r) if r.chars().count() + 1 + naam.chars().count() <= lang => {
                r.push(' ');
                r.push_str(&naam);
            }
            _ => uit.push(naam),
        }
    }
    uit
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn de_delen_van_het_beeld_liggen_niet_over_elkaar() {
        let delen = [GLAS, WAND, POSTER, SCHERM];
        for (i, a) in delen.iter().enumerate() {
            assert!(a[0] + a[2] <= MAAT.0 as f32 && a[1] + a[3] <= MAAT.1 as f32, "{a:?}");
            for b in &delen[i + 1..] {
                assert!(a[0] + a[2] <= b[0] || b[0] + b[2] <= a[0] || a[1] + a[3] <= b[1] || b[1] + b[3] <= a[1], "{a:?} {b:?}");
            }
        }
        // de hoek linksonder van het glas is de hoek linksonder van zijn deel
        let hoek = uv_glas([-BREED / 2.0, 0.0, BREED / 2.0, HOOG]);
        assert!(hoek.iter().zip(uv(GLAS)).all(|(a, b)| (a - b).abs() < 1e-6));
    }

    #[test]
    fn provincienamen_breken_af_op_een_komma() {
        let namen = ["Groningen", "Drenthe", "Overijssel"].map(String::from);
        assert_eq!(regels(&namen, 20), ["Groningen, Drenthe,", "Overijssel"]);
        assert_eq!(regels(&namen, 5).len(), 3);
        assert!(regels(&[], 10).is_empty());
    }
}

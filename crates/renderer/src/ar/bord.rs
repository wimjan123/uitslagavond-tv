//! Het tekenwerk bij het Podiumbeeld ([`gedeeld::podiumbeeld`]): de tekst op het glas, de ledwand achter de tafel,
//! en de poster op de zijpanelen of het grote scherm vooraan. Alles staat in één UI-beeld ([`MAAT`]), en elk vlak in
//! de studio toont daar zijn eigen deel van.
//!
//! Er staat zo min mogelijk tekst: een titel, getallen, en verder logo's, pijlen, vinkjes en bolletjes.
//!
//! De maten op het glas komen uit [`super::podium`], zodat de tekst precies bij de staven en stippen past.

use bevy::prelude::*;
use bevy::ui::UiTransform;
use gedeeld::Kleur;
use gedeeld::cijfers::Partij;
use gedeeld::podiumbeeld::{Bord, GELIJK, Kaarttekst, Podiumbeeld, Poster, Posterinhoud, Staaf, VERLIES, WINST, met_teken};
use gedeeld::sjabloon::{GRIJS, LETTER_VET, Stijl};

use super::podium::{self, B, BALK, BOOG, BREED, DEEL_STAVEN, H, HOOG, KAART, PPM};
use crate::bestanden::Bestanden;
use crate::blokken::{beeld_deel, leesbaar_op};
use crate::kaart::{srgb, tekst};

/// De ledwand met de achterwand links en rechts ervan, in meters.
pub const WAND_M: Vec2 = Vec2::new(6.0, 2.035);
/// De delen van het beeld: links, boven, breed en hoog, in pixels.
pub const GLAS: [f32; 4] = [0.0, 0.0, B, H];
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
/// De vlakken achter "Verlies" en "Winst": donkerder, want daar staat wit op.
const VERLIESVLAK: Kleur = Kleur { r: 0xe5, g: 0x32, b: 0x4a };
const WINSTVLAK: Kleur = Kleur { r: 0x17, g: 0x9a, b: 0x50 };
/// Een poster zonder partij, en het gat dat het Kabinet nog mist.
const POSTERVLAK: Kleur = Kleur { r: 0x17, g: 0x15, b: 0x3a };
const GAT: Kleur = Kleur { r: 0x12, g: 0x0e, b: 0x33 };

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

/// Tekens uit het ingebouwde lettertype; het lettertype van de Stijl heeft ze niet.
const OMHOOG: &str = "▲";
const OMLAAG: &str = "▼";
const PIJL: &str = "→";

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
                        self.poster(poster, POSTER_PX, false);
                    }
                }
                _ => {
                    self.s = s * SCHERM[2] / SCHERM_PX.x;
                    if let Some(poster) = &p.poster {
                        self.poster(poster, SCHERM_PX, true);
                    }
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
        self.schrijf_met("", t, r);
    }

    /// Een pijl omhoog of omlaag met het aantal erachter.
    fn pijl(&mut self, v: i32, r: Regel) {
        self.schrijf_met(if v < 0 { OMLAAG } else { OMHOOG }, &v.unsigned_abs().to_string(), r);
    }

    /// Tekst met een teken ervoor.
    fn schrijf_met(&mut self, teken: &str, t: &str, r: Regel) {
        // een letter is gemiddeld iets meer dan een halve letterhoogte breed
        let breed = t.chars().map(|c| if c.is_uppercase() { 0.74 } else if "il., '".contains(c) { 0.34 } else { 0.62 }).sum::<f32>();
        let breed = breed + if teken.is_empty() { 0.0 } else { 0.72 };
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
        if !teken.is_empty() {
            let e = tekst(self.commands, self.bestanden, vak, LETTER_VET, maat * 0.74 * self.s, r.kleur);
            self.commands.entity(e).insert(Text::new(teken));
        }
        if t.is_empty() {
            return;
        }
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

    /// Tekst om (x, y), ernaast beginnend of ervoor eindigend, met een maat in pixels.
    #[expect(clippy::too_many_arguments, reason = "een plek, een maat en hoe hij eruitziet")]
    fn t(&mut self, t: &str, x: f32, y: f32, maat: f32, ruimte: f32, kant: Kant, kleur: Color, vet: bool) {
        self.schrijf(t, Regel { x, y, maat, ruimte, kant, kleur, vet });
    }

    /// Een rechte lijn van punt naar punt.
    fn lijn(&mut self, van: Vec2, naar: Vec2, dik: f32, kleur: Color) {
        let (d, m) = (naar - van, (van + naar) / 2.0);
        let lang = d.length() + dik;
        let e = self.vlak([m.x - lang / 2.0, m.y - dik / 2.0, lang, dik], kleur);
        self.commands.entity(e).insert(UiTransform { rotation: Rot2::radians(d.y.atan2(d.x)), ..default() });
    }

    /// Een plaatje met ronde einden, met tekst.
    fn pil(&mut self, t: &str, x: f32, y: f32, maat: f32, ruimte: f32, kleur: Color) {
        let b = (t.chars().count() as f32 * maat * 0.56 + maat * 1.4).min(ruimte);
        let e = self.vlak([x - b / 2.0, y - maat * 0.9, b, maat * 1.8], srgb(POSTERVLAK).with_alpha(0.82));
        self.commands.entity(e).entry::<Node>().and_modify(|mut n| n.border_radius = BorderRadius::MAX);
        self.t(t, x, y, maat, b - maat * 0.6, Kant::Midden, kleur, true);
    }

    // ======================= het glas =======================

    fn glas(&mut self, p: &Podiumbeeld) {
        let (wit, hoofd) = (self.wit(), self.hoofd());
        let accent = srgb(self.stijl.kleuren.accent);
        match &p.bord {
            Bord::Leeg => {}
            Bord::Staven { staven, rest } => {
                for (v, s) in podium::staafplekken(staven, !rest.is_empty()).into_iter().zip(staven) {
                    self.t(&s.zetels.to_string(), v.x, v.voet - v.hoog - v.maat * 0.50, v.maat, v.vak * 1.05, Kant::Midden, wit, true);
                    self.logo(&s.partij, v.x, v.logo[0], v.logo[1]);
                }
                if !rest.is_empty() {
                    self.kleine_partijen(rest);
                }
            }
            Bord::Verschil { verlies, winst } => {
                // zonder verliezers of zonder winnaars krijgt de andere kant het hele glas
                let kanten = [("Verlies", verlies, VERLIESVLAK), ("Winst", winst, WINSTVLAK)].into_iter().filter(|k| !k.1.is_empty());
                // binnen de rand van het glas, want de tekst staat er een paar centimeter voor
                const RAND: f32 = 22.0;
                let breed = if verlies.is_empty() || winst.is_empty() { B - 2.0 * RAND } else { B / 2.0 - RAND };
                for (i, (kop, staven, kleur)) in kanten.enumerate() {
                    let links = RAND + breed * i as f32;
                    self.vlak([links, RAND, breed, H - 2.0 * RAND], srgb(kleur).with_alpha(0.30));
                    self.vlak([links, RAND, breed, 150.0 - RAND], srgb(kleur));
                    self.t(kop, links + breed / 2.0, 86.0, 108.0, breed * 0.9, Kant::Midden, wit, true);
                    self.verschillen(staven, links, breed);
                }
            }
            Bord::Wiggen(delen) => self.wiggen(delen),
            Bord::Balk { partijen, zetels, drempel } => {
                let [links, y, _, hoog] = BALK;
                let op = |n: u16| podium::op_balk(n, *zetels, *drempel);
                let mut van = 0;
                for r in partijen {
                    let (x0, x1) = (op(van), op(van + r.getal));
                    van += r.getal;
                    let straal = (hoog * 0.40).min((x1 - x0) * 0.45);
                    if straal > 24.0 {
                        self.logo(&r.partij, (x0 + x1) / 2.0, y + hoog / 2.0, straal);
                    }
                }
                let (eind, streep) = (op(*zetels), op(*drempel));
                if zetels < drempel {
                    // wat er nog ontbreekt: gestreept, dus duidelijk leeg
                    let vak = self.vlak([eind + 6.0, y, streep - eind - 17.0, hoog], srgb(GAT).with_alpha(0.70));
                    let hier = std::mem::replace(&mut self.wortel, vak);
                    let mut x = -hoog;
                    while x < streep - eind {
                        self.lijn(Vec2::new(x, hoog + 10.0), Vec2::new(x + hoog + 20.0, -10.0), 9.0, wit.with_alpha(0.30));
                        x += 46.0;
                    }
                    self.wortel = hier;
                }
                self.rij(&[(&zetels.to_string(), 214.0, wit), ("zetels", 122.0, wit)], eind.max(links + 640.0), y - 112.0, Kant::Rechts);
                self.rij(&[(&drempel.to_string(), 176.0, accent), ("nodig", 122.0, accent)], streep + 11.0, y + hoog + 112.0, Kant::Rechts);
                self.t("Eerste Kamer", links, y + hoog + 122.0, 122.0, 900.0, Kant::Links, hoofd, true);
            }
            Bord::Winnaars { partijen, gelijk, .. } => {
                let (plekken, vak) = podium::tegels(&partijen.iter().map(|p| p.1).collect::<Vec<_>>(), *gelijk > 0);
                for (plek, (partij, n)) in plekken.into_iter().zip(partijen) {
                    self.tegel(partij, *n, plek);
                }
                if *gelijk > 0 {
                    let [x, y, b, h] = podium::strook(vak);
                    self.t(&format!("{gelijk} keer gelijk"), x + b / 2.0, y + h / 2.0, 78.0, b * 0.92, Kant::Midden, leesbaar_op(GELIJK), true);
                }
            }
            Bord::Kaart { tekst, .. } => self.kaarttekst(tekst),
        }
    }

    /// Een paar stukken tekst naast elkaar op één regel, met hun eigen maat.
    fn rij(&mut self, delen: &[(&str, f32, Color)], x: f32, y: f32, kant: Kant) {
        let maat = delen.iter().map(|d| d.1).fold(0.0, f32::max);
        let ruimte = 1400.0;
        let links = if kant == Kant::Rechts { x - ruimte } else { x };
        let vak = self.vak(self.wortel, [links, y - maat, ruimte, maat * 2.0], None);
        let s = self.s;
        self.commands.entity(vak).entry::<Node>().and_modify(move |mut n| {
            n.align_items = AlignItems::Center;
            n.justify_content = if kant == Kant::Rechts { JustifyContent::FlexEnd } else { JustifyContent::FlexStart };
            n.column_gap = Val::Px(maat * 0.16 * s);
            n.overflow = Overflow::visible();
        });
        for (t, m, kleur) in delen {
            let e = tekst(self.commands, self.bestanden, vak, &self.stijl.lettertypes.cijfers, m * s, *kleur);
            self.commands.entity(e).insert(Text::new(*t));
        }
    }

    /// De kleinere Partijen naast de staven: hun logo met het getal eronder, in twee rijen.
    fn kleine_partijen(&mut self, rest: &[Staaf]) {
        let links = B * DEEL_STAVEN;
        let (wit, hoofd) = (self.wit(), self.hoofd());
        self.vlak([links + 2.0, 50.0, 4.0, H - 100.0], hoofd.with_alpha(0.7));
        let kolommen = rest.len().div_ceil(2);
        let stap = (B - links - 30.0) / kolommen as f32;
        let r = (stap * 0.40).min(96.0);
        for (i, s) in rest.iter().enumerate() {
            let (x, y) = (links + 18.0 + stap * ((i % kolommen) as f32 + 0.5), 28.0 + (i / kolommen) as f32 * 345.0);
            self.logo(&s.partij, x, y + r, r);
            self.t(&s.zetels.to_string(), x, y + 2.0 * r + 66.0, 118.0, stap, Kant::Midden, wit, true);
        }
    }

    /// Aan één kant van winst en verlies: het logo met eronder hoeveel erbij of eraf.
    fn verschillen(&mut self, staven: &[Staaf], links: f32, breed: f32) {
        let wit = self.wit();
        let stap = (breed - 30.0) / staven.len() as f32;
        let r = (stap * 0.44).min(155.0);
        let maat = (stap * 0.72).min(200.0);
        let y = 150.0 + (H - 172.0 - 2.0 * r - maat * 0.95) / 2.0;
        for (i, s) in staven.iter().enumerate() {
            let x = links + 15.0 + stap * (i as f32 + 0.5);
            self.logo(&s.partij, x, y + r, r);
            self.t(&met_teken(s.verschil.unwrap_or(0)), x, y + 2.0 * r + maat * 0.52, maat, stap * 0.98, Kant::Midden, wit, true);
        }
    }

    fn wiggen(&mut self, delen: &[(Option<Partij>, u16)]) {
        let [cx, cy, straal, _] = BOOG;
        let alle = delen.iter().map(|d| d.1).sum::<u16>().max(1);
        let mut van = 0;
        for (partij, zetels) in delen {
            let hoek = std::f32::consts::PI * (1.0 - (f32::from(van) + f32::from(*zetels) / 2.0) / f32::from(alle));
            let op = |r: f32| (cx + hoek.cos() * r, cy - hoek.sin() * r);
            let breed = std::f32::consts::PI * f32::from(*zetels) / f32::from(alle);
            van += zetels;
            let groot = *zetels > 9;
            let (gx, gy) = op(if groot { 385.0 } else { 405.0 });
            let (maat, ruimte) = (if groot { 130.0 } else { 112.0 }, (breed * 405.0).max(80.0));
            if let Some(p) = partij {
                let r = (breed * 555.0 * 0.46).min(86.0);
                let (x, y) = op(if groot { straal - r - 16.0 } else { 565.0 });
                self.logo(p, x, y, r);
                let kleur = leesbaar_op(p.kleur.parse().unwrap_or(GRIJS));
                self.t(&zetels.to_string(), gx, gy, maat, ruimte * 1.3, Kant::Midden, kleur, true);
            } else {
                let wit = self.wit();
                let (x, y) = op(455.0);
                self.t("Overig", x, y - 56.0, 84.0, 300.0, Kant::Midden, wit, true);
                self.t(&zetels.to_string(), x, y + 44.0, maat, 300.0, Kant::Midden, wit, true);
            }
        }
    }

    /// Een tegel in de partijkleur: het logo, het aantal en als er ruimte is het woord.
    fn tegel(&mut self, p: &Partij, n: u16, [x, y, b, h]: [f32; 4]) {
        let kleur = leesbaar_op(p.kleur.parse().unwrap_or(GRIJS));
        let (cx, cy, getal) = (x + b / 2.0, y + h / 2.0, n.to_string());
        let hoog = h > b * 0.5;
        let k = if hoog { ((b - 70.0) / 700.0).min((h - 60.0) / 520.0) } else { ((b - 60.0) / 560.0).min(h / 345.0) };
        let maat = if n < 10 { 400.0 } else { 312.0 } * k;
        let breed = maat * 0.58 * getal.len() as f32;
        let links = cx - (344.0 * k + breed) / 2.0;
        let midden = if hoog { cy - 84.0 * k } else { cy };
        self.logo(p, links + 150.0 * k, midden, 150.0 * k);
        self.t(&getal, links + 344.0 * k + breed / 2.0, midden, maat, breed * 1.3, Kant::Midden, kleur, true);
        if hoog {
            self.t(if n == 1 { "provincie" } else { "provincies" }, cx, cy + 172.0 * k, 132.0 * k, b * 0.94, Kant::Midden, kleur, true);
        }
    }

    /// Wat er naast de kaart staat.
    fn kaarttekst(&mut self, tekst: &Kaarttekst) {
        let (wit, hoofd) = (self.wit(), self.hoofd());
        let midden = H / 2.0;
        match tekst {
            Kaarttekst::Aanwijzen(top, kleur) => {
                const TX: f32 = 1010.0;
                // van noord naar zuid, dan kruisen de lijnen elkaar niet
                let mut top: Vec<_> = top.iter().map(|(o, n)| (podium::punt_op_kaart(*o, KAART), *o, *n)).collect();
                top.sort_by(|a, b| a.0.y.total_cmp(&b.0.y));
                let stap = (H - 20.0) / top.len() as f32;
                let k = (stap / 350.0).min(1.0);
                for (i, (punt, o, n)) in top.into_iter().enumerate() {
                    let y = 10.0 + stap * (i as f32 + 0.5);
                    let knik = Vec2::new(TX - 110.0, if (punt.y - y).abs() < 45.0 { punt.y } else { y });
                    self.lijn(punt, knik, 8.0, wit);
                    self.lijn(knik, Vec2::new(TX - 40.0, knik.y), 8.0, wit);
                    let stip = self.vlak([punt.x - 16.0, punt.y - 16.0, 32.0, 32.0], wit);
                    self.commands.entity(stip).entry::<Node>().and_modify(|mut n| n.border_radius = BorderRadius::MAX);
                    self.t(&gedeeld::ar::provincienaam(o), TX, y - 82.0 * k, 140.0 * k, B - TX - 40.0, Kant::Links, wit, true);
                    self.t(&format!("{n} {}", if n == 1 { "zetel" } else { "zetels" }), TX, y + 72.0 * k, 200.0 * k, B - TX - 40.0, Kant::Links, srgb(*kleur), true);
                }
            }
            Kaarttekst::Som(0, sinds) => {
                self.t("Geen verschil", 900.0, midden - 50.0, 176.0, B - 940.0, Kant::Links, wit, true);
                self.t(sinds, 900.0, midden + 110.0, 120.0, B - 940.0, Kant::Links, hoofd, false);
            }
            Kaarttekst::Som(som, sinds) => {
                let kleur = srgb(if *som > 0 { WINST } else { VERLIES });
                self.pijl(*som, Regel { x: 900.0, y: 195.0, maat: 400.0, ruimte: B - 940.0, kant: Kant::Links, kleur, vet: true });
                let zetels = if som.abs() == 1 { "zetel" } else { "zetels" };
                self.t(&format!("{zetels} {}", if *som > 0 { "erbij" } else { "kwijt" }), 900.0, 450.0, 176.0, B - 940.0, Kant::Links, wit, true);
                self.t(sinds, 900.0, 620.0, 120.0, B - 940.0, Kant::Links, hoofd, false);
            }
            Kaarttekst::Totaal(n) => {
                self.t(&n.to_string(), 900.0, 230.0, 400.0, B - 940.0, Kant::Links, wit, true);
                self.t(if *n == 1 { "Statenzetel" } else { "Statenzetels" }, 900.0, 500.0, 176.0, B - 940.0, Kant::Links, wit, true);
            }
            Kaarttekst::Namen { kop, namen } => {
                let stap = (540.0 / namen.len().max(1) as f32).min(132.0);
                let boven = midden - (stap * namen.len() as f32 + 112.0) / 2.0;
                self.t(kop, 960.0, boven + 46.0, 92.0, B - 1000.0, Kant::Links, hoofd, false);
                for (i, naam) in namen.iter().enumerate() {
                    self.t(naam, 960.0, boven + 112.0 + stap * (i as f32 + 0.5), stap * 0.95, B - 1000.0, Kant::Links, wit, true);
                }
            }
        }
    }

    // ======================= de ledschermen =======================

    /// De boodschap, bovenaan zodat niemand aan tafel ervoor zit. Bij één Provincie met de kaart eronder; anders blijft
    /// de achtergrond van de studio staan.
    fn wand(&mut self, p: &Podiumbeeld, kaart: Option<Handle<Image>>) {
        let Vec2 { x: b, y: h } = WAND_PX;
        let (wit, hoofd, ruimte) = (self.wit(), self.hoofd(), b - 240.0);
        if let Some(kaart) = kaart {
            let vak = self.vak(self.wortel, [0.0, 0.0, b, h], None);
            self.commands.entity(vak).insert(ImageNode { image: kaart, image_mode: NodeImageMode::Stretch, ..default() });
            let hoog = if p.zeker.is_empty() { 192.0 } else { 288.0 };
            self.vlak([0.0, 0.0, b, hoog], srgb(TITELVLAK));
            self.vlak([0.0, hoog, b, 8.0], hoofd);
            self.t(&p.titel, b / 2.0, 92.0, 164.0, ruimte, Kant::Midden, wit, true);
            self.t(&p.zeker, b / 2.0, 214.0, 110.0, ruimte, Kant::Midden, hoofd, false);
        } else {
            self.t(&p.titel, b / 2.0, 126.0, 178.0, ruimte, Kant::Midden, wit, true);
            self.t(&p.zeker, b / 2.0, 290.0, 134.0, ruimte, Kant::Midden, hoofd, false);
        }
    }

    /// De poster op een vlak van `b` bij `h`. Op het grote scherm is ruimte voor een regel extra.
    fn poster(&mut self, p: &Poster, Vec2 { x: b, y: h }: Vec2, groot: bool) {
        let kleur = p.partij.as_ref().map(|p| p.kleur.parse().unwrap_or(GRIJS));
        let letters = kleur.map_or(self.wit(), leesbaar_op);
        self.vlak([0.0, 0.0, b, h], srgb(kleur.unwrap_or(POSTERVLAK)));
        let (m, ruimte) = (b / 2.0, b * 0.90);
        if let Some(partij) = &p.partij {
            self.verloop([0.0, 0.0, b, h], 165.0, Color::WHITE.with_alpha(0.16), Color::BLACK.with_alpha(0.32));
            self.logo(partij, m, h * 0.25, b * if groot { 0.36 } else { 0.40 });
        }
        // de hoogte van het getal en van het woord, en hoe groot ze zijn
        let [y, woord, maat, woordmaat] = if groot { [0.567, 0.722, 0.64, 0.20] } else { [0.625, 0.86, 0.74, 0.25] };
        let (y, woord) = if p.partij.is_some() { (h * y, h * woord) } else { (h * 0.40, h * 0.56) };
        match &p.inhoud {
            Posterinhoud::Getal(n, naam) => {
                self.t(&n.to_string(), m, y, b * maat, ruimte, Kant::Midden, letters, true);
                self.t(naam, m, woord, b * woordmaat, ruimte, Kant::Midden, letters, true);
            }
            Posterinhoud::VanNaar(toen, nu) => {
                let (toen, nu) = (toen.to_string(), nu.to_string());
                // het nieuwe getal is groter, als er ruimte voor is
                let groei = if toen.len().max(nu.len()) < 3 { 1.45 } else { 1.0 };
                let tekens = toen.len() as f32 + nu.len() as f32 * groei;
                let maat = (b * 0.72 / (tekens * 0.58)).min(b * 0.36);
                let (links, rechts) = (toen.len() as f32 * maat * 0.58, nu.len() as f32 * maat * groei * 0.58);
                let x = m - (links + b * 0.18 + rechts) / 2.0;
                self.t(&toen, x, y, maat, links * 1.2, Kant::Links, letters, true);
                self.schrijf_met(PIJL, "", Regel { x: x + links + b * 0.09, y, maat: b * 0.24, ruimte: b * 0.3, kant: Kant::Midden, kleur: letters, vet: true });
                self.t(&nu, x + links + b * 0.18, y, maat * groei, rechts * 1.2, Kant::Links, letters, true);
                self.t("zetels", m, woord, b * woordmaat, ruimte, Kant::Midden, letters, true);
            }
            Posterinhoud::Gelijk(regels, naam) => {
                // even grote delen, elk in de kleur van de Partij; van het grote scherm valt onderaan een stuk buiten beeld
                let hoog = h / regels.len().max(1) as f32;
                let zichtbaar = if groot { h * 0.90 } else { h } / regels.len().max(1) as f32;
                for (i, r) in regels.iter().enumerate() {
                    let kleur: Kleur = r.partij.kleur.parse().unwrap_or(GRIJS);
                    let laatste = i + 1 == regels.len();
                    self.vlak([0.0, zichtbaar * i as f32, b, if laatste { h } else { hoog }], srgb(kleur));
                }
                for (i, r) in regels.iter().enumerate() {
                    let letters = leesbaar_op(r.partij.kleur.parse().unwrap_or(GRIJS));
                    let y = zichtbaar * (i as f32 + 0.5);
                    let straal = (zichtbaar * 0.30).min(b * 0.23);
                    self.logo(&r.partij, b * 0.30, y - zichtbaar * 0.10, straal);
                    self.t(&r.getal.to_string(), b * 0.73, y - zichtbaar * 0.10, straal * 2.1, b * 0.5, Kant::Midden, letters, true);
                    self.t(naam, m, y + zichtbaar * 0.30, (zichtbaar * 0.17).min(b * 0.20), ruimte, Kant::Midden, letters, true);
                }
            }
            Posterinhoud::Lijst(regels) => {
                let stap = (h * 0.68 / regels.len().max(1) as f32).min(h * 0.22);
                let boven = h * 0.47 - stap * regels.len() as f32 / 2.0;
                for (i, r) in regels.iter().enumerate() {
                    let (y, straal) = (boven + stap * (i as f32 + 0.5), (stap * 0.42).min(b * 0.19));
                    self.logo(&r.partij, b * 0.29, y, straal);
                    self.t(&r.getal.to_string(), b * 0.69, y, straal * 1.75, b * 0.4, Kant::Midden, letters, true);
                }
            }
        }
        if groot && !p.bij.is_empty() {
            if p.partij.is_some() {
                let kleur = match p.bij.chars().next() {
                    Some('+') => srgb(WINST),
                    Some('−') => Color::srgb_u8(0xff, 0x8b, 0x96),
                    _ => self.wit(),
                };
                self.pil(&p.bij, m, h * 0.835, b * 0.105, ruimte, kleur);
            } else {
                self.t(&p.bij, m, h * 0.655, b * 0.13, ruimte, Kant::Midden, letters, false);
            }
        }
    }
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
}

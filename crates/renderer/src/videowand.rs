//! De Videowand (#74, ADR 0001): een zelfstandig beeld met directe aanraking, los van de Ether.
//!
//! Het beeld volgt `Stand::videowand`. In stand Kaart kijkt een eigen camera naar heel Nederland
//! of naar de opgetilde Provincie met haar PS-zetelbalk (de Graphic-laag met [`Bron::Videowand`]);
//! een kleine `NL`-knop linksboven en vier subtiele hoekknoppen rechtsboven wisselen terug en
//! tussen de kleurmodi. In stand Meerderheid liggen grote partijtegels met de tellers van de
//! Eerste en Tweede Kamer en `Herstel Kabinet` over een donkere Kaart.
//!
//! De Renderer houdt zelf niets bij: een tik wordt via [`tik`] een gewone Opdracht naar de server,
//! en het beeld verandert pas als de nieuwe Stand binnenkomt. De camera van de wand rekent de
//! Renderer zelf uit (er is maar één wand), met dezelfde zoom als de Kaart-Standpunten.

use bevy::input::touch::{TouchInput, TouchPhase};
use bevy::prelude::*;
use gedeeld::camera::{Camerapunt, Camerastand, zachte_voortgang};
use gedeeld::kaart::{self, DIKTE, LIFT, Wereld};
use gedeeld::onderdeel::Onderdeel;
use gedeeld::sjabloon::Stijl;
use gedeeld::videowand::{Wandmeerderheid, Wandstand};
use gedeeld::volger::Opdrachtzender;
use gedeeld::{Graphic, Kaartmodus, Kleur, Opdracht, Stand, Uitzendmodus};

use crate::bestanden::Bestanden;
use crate::camera::{Cameraplekken, ZetCamera};
use crate::graphic::Bron;
use crate::kaart::{srgb, tekst};
use crate::volging::Standen;
use crate::{BREEDTE, HOOGTE};

// ======================= indeling (pixels van 1920 × 1080) =======================

/// Een rechthoek in beeld: links, boven, breedte en hoogte.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vak {
    pub x: f32,
    pub y: f32,
    pub b: f32,
    pub h: f32,
}

impl Vak {
    const fn nieuw(x: f32, y: f32, b: f32, h: f32) -> Vak {
        Vak { x, y, b, h }
    }

    pub fn bevat(&self, [px, py]: [f32; 2]) -> bool {
        px >= self.x && px < self.x + self.b && py >= self.y && py < self.y + self.h
    }

    pub fn midden(&self) -> [f32; 2] {
        [self.x + self.b / 2.0, self.y + self.h / 2.0]
    }
}

/// De kleine `NL`-knop linksboven: terug naar heel Nederland.
pub const NL_KNOP: Vak = Vak::nieuw(48.0, 40.0, 120.0, 72.0);
/// De vier hoekknoppen rechtsboven, onder elkaar, in de volgorde van [`Kaartmodus::ALLE`].
const MODUS_X: f32 = 1712.0;
const MODUS_Y: f32 = 40.0;
const MODUS_B: f32 = 160.0;
const MODUS_H: f32 = 64.0;
const MODUS_STAP: f32 = 76.0;
const MODUS_NAMEN: [&str; 4] = ["Grootste", "Sterkte", "Winst", "Binnen"];
/// Onder deze hoogte staat de PS-zetelbalk: daar tikt de Presentator niet op de Kaart.
const ZETELBALK_BOVEN: f32 = 700.0;

pub fn modusknop(i: usize) -> Vak {
    Vak::nieuw(MODUS_X, MODUS_Y + i as f32 * MODUS_STAP, MODUS_B, MODUS_H)
}

/// Meerderheid: de tellers boven, de tegels in het midden en Herstel Kabinet onderin.
pub const TELLER_EK: Vak = Vak::nieuw(300.0, 64.0, 600.0, 220.0);
pub const TELLER_TK: Vak = Vak::nieuw(1020.0, 64.0, 600.0, 220.0);
pub const HERSTEL_KNOP: Vak = Vak::nieuw(740.0, 954.0, 440.0, 84.0);
const TEGEL_X: f32 = 160.0;
const TEGEL_Y: f32 = 326.0;
const TEGEL_B: f32 = 296.0;
const TEGEL_H: f32 = 136.0;
const TEGEL_KOLOMMEN: usize = 5;
const TEGEL_RIJEN: usize = 4;
const TEGEL_GAT: (f32, f32) = (30.0, 14.0);
/// Zoveel tegels passen op de wand.
pub const MAX_TEGELS: usize = TEGEL_KOLOMMEN * TEGEL_RIJEN;

pub fn tegel(i: usize) -> Vak {
    let (k, r) = (i % TEGEL_KOLOMMEN, i / TEGEL_KOLOMMEN);
    Vak::nieuw(TEGEL_X + k as f32 * (TEGEL_B + TEGEL_GAT.0), TEGEL_Y + r as f32 * (TEGEL_H + TEGEL_GAT.1), TEGEL_B, TEGEL_H)
}

// ======================= tikken =======================

/// De PS-zetelbalk die de wand nu toont (alleen in stand Kaart).
pub fn zetelbalk(stand: &Stand) -> Option<&Graphic> {
    let kaart = stand.uitzendmodus == Uitzendmodus::ProvincialeStaten && stand.videowand.stand == Wandstand::Kaart;
    stand.videowand.zetelbalk.as_ref().filter(|_| kaart)
}

/// Het punt van het beeld (pixels) in de coördinaten van de camera (-1 tot 1, y omhoog).
fn ndc([x, y]: [f32; 2]) -> [f32; 2] {
    [x / BREEDTE as f32 * 2.0 - 1.0, 1.0 - y / HOOGTE as f32 * 2.0]
}

/// Welke Provincie onder een punt van het beeld ligt: van viewport naar wereld (het bovenvlak van
/// de Kaart, en eerst de opgetilde Provincie), dan naar RD en punt-in-veelhoek op het gedeelde
/// kaartbestand.
pub fn kaarttreffer(camera: &Camerastand, punt: [f32; 2], opgetild: Option<Onderdeel>) -> Option<Onderdeel> {
    let n = ndc(punt);
    let op = |hoogte: f32| kaart::grondpunt(camera, n, hoogte).and_then(|p| kaart::provincie_op(kaart::rd_van_kaart(p)));
    if let Some(o) = opgetild.filter(|o| op(DIKTE + LIFT) == Some(*o)) {
        return Some(o);
    }
    op(DIKTE).filter(|o| Some(*o) != opgetild)
}

/// Wat een tik op de wand betekent, als Opdracht voor de server. `camera` is waar de camera van
/// de wand nu staat. Vergrendeld of buiten Provinciale Staten doet een tik niets.
pub fn tik(stand: &Stand, camera: Option<&Camerastand>, punt: [f32; 2]) -> Option<Opdracht> {
    let w = &stand.videowand;
    if stand.uitzendmodus != Uitzendmodus::ProvincialeStaten || w.aanraking_vergrendeld {
        return None;
    }
    match w.stand {
        Wandstand::Kaart => {
            if NL_KNOP.bevat(punt) {
                return Some(Opdracht::TikVideowandProvincie { provincie: None });
            }
            if let Some(i) = (0..4).find(|i| modusknop(*i).bevat(punt)) {
                return Some(Opdracht::TikVideowandKaartmodus { modus: Kaartmodus::ALLE[i] });
            }
            if zetelbalk(stand).is_some() && punt[1] >= ZETELBALK_BOVEN {
                return None;
            }
            let opgetild = stand.wand_provincie();
            match camera.and_then(|c| kaarttreffer(c, punt, opgetild)) {
                Some(o) if Some(o) == opgetild => None,
                Some(o) => Some(Opdracht::TikVideowandProvincie { provincie: Some(o) }),
                None if opgetild.is_some() => Some(Opdracht::TikVideowandProvincie { provincie: None }),
                None => None,
            }
        }
        Wandstand::Meerderheid => {
            if HERSTEL_KNOP.bevat(punt) {
                return Some(Opdracht::TikVideowandHerstelKabinet);
            }
            let m = stand.videowand_meerderheid();
            let t = m.tegels.iter().take(MAX_TEGELS).enumerate().find(|(i, _)| tegel(*i).bevat(punt))?.1;
            Some(Opdracht::TikVideowandPartij { partij: t.sleutel.clone() })
        }
    }
}

// ======================= Bevy =======================

pub struct VideowandPlugin {
    /// Of deze Renderer de wand zelf is en aanraking leest (niet in het Voorbeeld).
    pub aanraking: bool,
}

impl Plugin for VideowandPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Wandcamera>()
            .init_resource::<Wanduitgang>()
            .add_systems(PostUpdate, zet_wandcamera.in_set(ZetCamera).after(crate::camera::zet_camera))
            .add_systems(Update, (maak_wandlaag, werk_wandlaag_bij).chain());
        if self.aanraking {
            app.add_systems(Update, lees_aanraking);
        }
    }
}

/// Waar de Opdrachten van de wand heen gaan: naar de server, of (in proeven) in een lijst.
#[derive(Resource, Default)]
pub struct Wanduitgang {
    zender: Option<Opdrachtzender>,
    pub verstuurd: Vec<Opdracht>,
}

impl Wanduitgang {
    pub fn naar(zender: Opdrachtzender) -> Self {
        Wanduitgang { zender: Some(zender), verstuurd: Vec::new() }
    }

    fn stuur(&mut self, o: Opdracht) {
        info!("tik op de Videowand: {o:?}");
        if let Some(z) = &self.zender {
            z.stuur(o.clone());
        }
        self.verstuurd.push(o);
    }
}

/// De camera van de wand: zoomt van waar hij was naar het nieuwe Kaart-Standpunt.
#[derive(Resource, Default)]
pub struct Wandcamera {
    letter: Option<String>,
    van: Option<Camerastand>,
    naar: Option<Camerastand>,
    begin: f32,
    /// Waar de camera nu staat.
    pub nu: Option<Camerastand>,
}

fn zet_wandcamera(tijd: Res<Time>, standen: Res<Standen>, mut c: ResMut<Wandcamera>, mut plekken: ResMut<Cameraplekken>) {
    let Some(stand) = standen.huidig.as_ref().map(|s| &s.stand) else { return };
    if stand.uitzendmodus != Uitzendmodus::ProvincialeStaten {
        plekken.videowand = None;
        return;
    }
    let w = &stand.videowand;
    let letter = if w.stand == Wandstand::Meerderheid { kaart::NEDERLAND } else { w.standpunt.as_str() };
    let standpunt = stand.standpunt(letter).filter(|s| s.wereld == Wereld::Kaart);
    let Some(naar) = standpunt.map(|s| s.stand).or_else(|| kaart::standpunten().first().map(|s| s.stand)) else { return };
    let nu_s = tijd.elapsed_secs();
    if c.letter.as_deref() != Some(letter) {
        c.van = c.nu.or(Some(naar));
        c.naar = Some(naar);
        // de eerste keer (na het opstarten): meteen het eindbeeld (ADR 0001)
        c.begin = if c.nu.is_none() { nu_s - kaart::ZOOM_S } else { nu_s };
        c.letter = Some(letter.into());
    }
    let (Some(van), Some(naar)) = (c.van, c.naar) else { return };
    let t = ((nu_s - c.begin) / kaart::ZOOM_S).clamp(0.0, 1.0);
    let s = zachte_voortgang(t, 1.0, 1.0);
    let stand_nu = if t >= 1.0 { naar } else { kaart::tussen(&van, &naar, s) };
    c.nu = Some(stand_nu);
    let provincie = standpunt.and_then(|s| s.provincie);
    plekken.videowand = Some(Camerapunt { stand: stand_nu, snede: 0, wereld: Wereld::Kaart, provincie });
}

/// Leest tikken (en een muisklik, om te proberen) en stuurt ze als Opdracht. Een tik telt bij het
/// loslaten, als de vinger weinig bewoog.
fn lees_aanraking(
    mut aanraking: MessageReader<TouchInput>,
    knoppen: Option<Res<ButtonInput<MouseButton>>>,
    vensters: Query<&Window>,
    standen: Res<Standen>,
    camera: Res<Wandcamera>,
    mut begin: Local<std::collections::BTreeMap<u64, Vec2>>,
    mut uit: ResMut<Wanduitgang>,
) {
    let schaal = |venster: Option<&Window>, p: Vec2| -> [f32; 2] {
        let s = venster.map_or(1.0, |v| BREEDTE as f32 / v.width().max(1.0));
        [p.x * s, p.y * s]
    };
    let mut punten = Vec::new();
    for t in aanraking.read() {
        match t.phase {
            TouchPhase::Started => {
                begin.insert(t.id, t.position);
            }
            TouchPhase::Ended => {
                if let Some(b) = begin.remove(&t.id)
                    && b.distance(t.position) < 40.0
                {
                    punten.push(schaal(vensters.get(t.window).ok(), t.position));
                }
            }
            TouchPhase::Canceled => {
                begin.remove(&t.id);
            }
            TouchPhase::Moved => {}
        }
    }
    if knoppen.is_some_and(|k| k.just_released(MouseButton::Left)) {
        for v in &vensters {
            if let Some(p) = v.cursor_position() {
                punten.push(schaal(Some(v), p));
            }
        }
    }
    let Some(stand) = standen.huidig.as_ref().map(|s| &s.stand) else { return };
    for p in punten {
        if let Some(o) = tik(stand, camera.nu.as_ref(), p) {
            uit.stuur(o);
        }
    }
}

/// Wat de laag over de wand toont; bij een verandering bouwt hij hem opnieuw.
#[derive(Clone, Debug, PartialEq)]
pub struct Wandbeeld {
    pub stand: Wandstand,
    pub modus: Kaartmodus,
    pub ingezoomd: bool,
    pub vergrendeld: bool,
    pub meerderheid: Option<(Wandmeerderheid, u32, u32)>,
    stijl: Stijl,
}

impl Wandbeeld {
    fn van(stand: &Stand) -> Option<Wandbeeld> {
        if stand.uitzendmodus != Uitzendmodus::ProvincialeStaten {
            return None;
        }
        let w = &stand.videowand;
        let meerderheid = (w.stand == Wandstand::Meerderheid).then(|| {
            (
                stand.videowand_meerderheid(),
                u32::from(stand.cijfers.zetelaantal(Onderdeel::EersteKamer)),
                u32::from(stand.cijfers.zetelaantal(Onderdeel::TweedeKamer)),
            )
        });
        Some(Wandbeeld {
            stand: w.stand,
            modus: w.kaartbeeld.modus,
            ingezoomd: stand.wand_provincie().is_some(),
            vergrendeld: w.aanraking_vergrendeld,
            meerderheid,
            stijl: stand.stijl.clone(),
        })
    }
}

/// De laag met knoppen en tegels over het beeld van een camera met [`Bron::Videowand`].
#[derive(Component)]
pub struct Wandlaag {
    pub getoond: Option<Wandbeeld>,
}

fn maak_wandlaag(mut commands: Commands, cameras: Query<(Entity, &Bron), Added<Bron>>) {
    for (camera, bron) in &cameras {
        if *bron != Bron::Videowand {
            continue;
        }
        commands.spawn((
            Wandlaag { getoond: None },
            UiTargetCamera(camera),
            GlobalZIndex(10),
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                ..default()
            },
        ));
    }
}

/// Hoe sterk een knop te zien is: vergrendeld trekken de knoppen zich terug.
const KNOP_DEKKING: f32 = 0.62;
const KNOP_VERGRENDELD: f32 = 0.22;
const PANEEL_DEKKING: f32 = 0.9;

fn werk_wandlaag_bij(
    mut commands: Commands,
    standen: Res<Standen>,
    mut bestanden: ResMut<Bestanden>,
    mut lagen: Query<(Entity, &mut Wandlaag)>,
) {
    let Some(stand) = standen.huidig.as_ref().map(|s| &s.stand) else { return };
    let beeld = Wandbeeld::van(stand);
    for (laag, mut w) in &mut lagen {
        if w.getoond == beeld {
            continue;
        }
        commands.entity(laag).despawn_related::<Children>();
        if let Some(b) = &beeld {
            let mut t = Tekenaar { commands: &mut commands, bestanden: &mut bestanden, stijl: &b.stijl };
            match b.stand {
                Wandstand::Kaart => t.kaartknoppen(laag, b),
                Wandstand::Meerderheid => t.meerderheid(laag, b),
            }
        }
        w.getoond = beeld.clone();
    }
}

struct Tekenaar<'a, 'w, 's> {
    commands: &'a mut Commands<'w, 's>,
    bestanden: &'a mut Bestanden,
    stijl: &'a Stijl,
}

impl Tekenaar<'_, '_, '_> {
    fn vak(&mut self, ouder: Entity, v: Vak, kleur: Color, rand: Option<Color>, hoek: f32) -> Entity {
        let mut e = self.commands.spawn((
            ChildOf(ouder),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(v.x),
                top: Val::Px(v.y),
                width: Val::Px(v.b),
                height: Val::Px(v.h),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                border: UiRect::all(Val::Px(if rand.is_some() { 3.0 } else { 0.0 })),
                border_radius: BorderRadius::all(Val::Px(hoek)),
                ..default()
            },
            BackgroundColor(kleur),
        ));
        if let Some(r) = rand {
            e.insert(BorderColor::all(r));
        }
        e.id()
    }

    fn tekst(&mut self, ouder: Entity, letter: &str, grootte: f32, kleur: Color, inhoud: String) -> Entity {
        let e = tekst(self.commands, self.bestanden, ouder, letter, grootte, kleur);
        self.commands.entity(e).insert(Text::new(inhoud));
        e
    }

    fn kleur(&self, k: Kleur, dekking: f32) -> Color {
        srgb(k).with_alpha(dekking)
    }

    /// De `NL`-knop (alleen ingezoomd) en de vier hoekknoppen.
    fn kaartknoppen(&mut self, laag: Entity, b: &Wandbeeld) {
        let dekking = if b.vergrendeld { KNOP_VERGRENDELD } else { KNOP_DEKKING };
        let vlak = self.kleur(self.stijl.kleuren.vlak, dekking);
        let hoofd = self.kleur(self.stijl.kleuren.hoofd, if b.vergrendeld { 0.4 } else { 1.0 });
        let accent = self.kleur(self.stijl.kleuren.accent, if b.vergrendeld { 0.4 } else { 1.0 });
        let (kop, tekst) = (self.stijl.lettertypes.kop.clone(), self.stijl.lettertypes.tekst.clone());
        if b.ingezoomd {
            let k = self.vak(laag, NL_KNOP, vlak, None, 12.0);
            self.tekst(k, &kop, 34.0, hoofd, "NL".into());
        }
        for (i, modus) in Kaartmodus::ALLE.into_iter().enumerate() {
            let actief = modus == b.modus;
            let k = self.vak(laag, modusknop(i), vlak, actief.then_some(accent), 10.0);
            self.tekst(k, &tekst, 24.0, if actief { accent } else { hoofd }, MODUS_NAMEN[i].into());
        }
    }

    /// Grote partijtegels, de tellers van beide Kamers en Herstel Kabinet over een donkere Kaart.
    fn meerderheid(&mut self, laag: Entity, b: &Wandbeeld) {
        let Some((m, ek_totaal, tk_totaal)) = &b.meerderheid else { return };
        let stijl: &Stijl = self.stijl;
        let k = &stijl.kleuren;
        let paneel = self.vak(laag, Vak::nieuw(0.0, 0.0, BREEDTE as f32, HOOGTE as f32), self.kleur(k.achtergrond, PANEEL_DEKKING), None, 0.0);
        self.teller(paneel, TELLER_EK, "Eerste Kamer", m.ek, m.ek_drempel, *ek_totaal);
        if let Some(tk) = m.tk {
            self.teller(paneel, TELLER_TK, "Tweede Kamer", tk, m.tk_drempel, *tk_totaal);
        }
        let (kop, letters) = (self.stijl.lettertypes.kop.clone(), self.stijl.lettertypes.tekst.clone());
        for (i, t) in m.tegels.iter().take(MAX_TEGELS).enumerate() {
            let v = tegel(i);
            let vlak = self.kleur(k.vlak, if t.gekozen { 0.98 } else { 0.55 });
            let rand = t.gekozen.then(|| srgb(k.accent));
            let e = self.vak(paneel, v, vlak, rand, 12.0);
            self.commands.entity(e).insert(Node {
                position_type: PositionType::Absolute,
                left: Val::Px(v.x),
                top: Val::Px(v.y),
                width: Val::Px(v.b),
                height: Val::Px(v.h),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                padding: UiRect::left(Val::Px(36.0)),
                border: UiRect::all(Val::Px(if t.gekozen { 4.0 } else { 0.0 })),
                border_radius: BorderRadius::all(Val::Px(12.0)),
                ..default()
            });
            let partijkleur = t.kleur.parse::<Kleur>().map(srgb).unwrap_or(Color::WHITE);
            let streep = self.commands.spawn((
                ChildOf(e),
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(0.0),
                    top: Val::Px(0.0),
                    width: Val::Px(16.0),
                    height: Val::Percent(100.0),
                    border_radius: BorderRadius::left(Val::Px(10.0)),
                    ..default()
                },
                BackgroundColor(partijkleur.with_alpha(if t.gekozen { 1.0 } else { 0.6 })),
            ));
            let _ = streep;
            let tekstkleur = srgb(k.hoofd).with_alpha(if t.gekozen { 1.0 } else { 0.7 });
            self.tekst(e, &kop, 46.0, tekstkleur, t.kort.clone());
            let zetels = match m.tk {
                Some(_) => format!("EK {}  ·  TK {}", t.ek, t.tk),
                None => format!("EK {}", t.ek),
            };
            self.tekst(e, &letters, 26.0, srgb(k.tekst).with_alpha(if t.gekozen { 0.95 } else { 0.65 }), zetels);
            if t.gekozen {
                let vink = self.vak(e, Vak::nieuw(v.b - 58.0, 14.0, 40.0, 40.0), srgb(k.accent), None, 20.0);
                self.tekst(vink, &kop, 26.0, srgb(k.vlak), "✓".into());
            }
        }
        let dekking = if b.vergrendeld { KNOP_VERGRENDELD } else { 0.95 };
        let herstel = self.vak(paneel, HERSTEL_KNOP, self.kleur(k.vlak, dekking), Some(srgb(k.hoofd).with_alpha(0.35)), 42.0);
        self.tekst(herstel, &letters, 32.0, srgb(k.hoofd).with_alpha(if b.vergrendeld { 0.4 } else { 1.0 }), "Herstel Kabinet".into());
    }

    /// Een teller: de naam van de Kamer, het aantal Zetels groot tegen de drempel, en een balk met
    /// de meerderheidslijn.
    fn teller(&mut self, ouder: Entity, v: Vak, naam: &str, zetels: u32, drempel: u32, totaal: u32) {
        let stijl: &Stijl = self.stijl;
        let k = &stijl.kleuren;
        let (kop, letters, cijfers) =
            (self.stijl.lettertypes.kop.clone(), self.stijl.lettertypes.tekst.clone(), self.stijl.lettertypes.cijfers.clone());
        let blok = self.vak(ouder, v, Color::NONE, None, 0.0);
        self.commands.entity(blok).insert(Node {
            position_type: PositionType::Absolute,
            left: Val::Px(v.x),
            top: Val::Px(v.y),
            width: Val::Px(v.b),
            height: Val::Px(v.h),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::FlexStart,
            row_gap: Val::Px(6.0),
            ..default()
        });
        self.tekst(blok, &letters, 30.0, srgb(k.tekst), naam.into());
        let rij = self.commands.spawn((ChildOf(blok), Node { align_items: AlignItems::Baseline, column_gap: Val::Px(16.0), ..default() })).id();
        let meerderheid = zetels >= drempel;
        self.tekst(rij, &cijfers, 112.0, srgb(if meerderheid { k.accent } else { k.hoofd }), zetels.to_string());
        self.tekst(rij, &kop, 40.0, srgb(k.tekst), format!("/ {drempel}"));
        let regel = if meerderheid { "meerderheid".to_string() } else { format!("{} tekort", drempel - zetels) };
        self.tekst(rij, &letters, 30.0, srgb(if meerderheid { k.accent } else { k.tekst }), regel);
        let balk = self
            .commands
            .spawn((
                ChildOf(blok),
                Node { width: Val::Px(v.b), height: Val::Px(14.0), border_radius: BorderRadius::all(Val::Px(7.0)), ..default() },
                BackgroundColor(srgb(k.vlak)),
            ))
            .id();
        let deel = |n: u32| (n as f32 / totaal.max(1) as f32).min(1.0) * 100.0;
        self.commands.spawn((
            ChildOf(balk),
            Node { width: Val::Percent(deel(zetels)), height: Val::Percent(100.0), border_radius: BorderRadius::all(Val::Px(7.0)), ..default() },
            BackgroundColor(srgb(if meerderheid { k.accent } else { k.hoofd })),
        ));
        self.commands.spawn((
            ChildOf(balk),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Percent(deel(drempel)),
                top: Val::Px(-8.0),
                width: Val::Px(3.0),
                height: Val::Px(30.0),
                ..default()
            },
            BackgroundColor(srgb(k.hoofd)),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gedeeld::cijfers::Invoer;
    use gedeeld::{Herkomst, Kaartmodus};

    /// VOORBEELDGEGEVENS: verzonnen prognoses voor Utrecht en de Eerste Kamer.
    const CIJFERS: &str = r##"{
      "partijen": [
        {"sleutel":"bbb","naam":"BBB","kort":"BBB","kleur":"#94c11f","doet_mee_in":["PV26","EersteKamer"]},
        {"sleutel":"glpvda","naam":"GroenLinks-PvdA","kort":"GL-PvdA","kleur":"#d0302b","doet_mee_in":["PV26","EersteKamer"]},
        {"sleutel":"vvd","naam":"VVD","kort":"VVD","kleur":"#1f4e9c","doet_mee_in":["PV26","EersteKamer"]}
      ],
      "sets": [
        {"id":"ps2027-PV26","onderdeel":"PV26","jaar":2027,"soort":"prognose","label":"Utrecht prognose","zetels":{"glpvda":20,"bbb":15,"vvd":14}},
        {"id":"ek2027","onderdeel":"EersteKamer","jaar":2027,"soort":"prognose","label":"Eerste Kamer prognose","zetels":{"glpvda":30,"bbb":25,"vvd":20}}
      ],
      "kabinet":["vvd"]
    }"##;

    fn ps() -> Stand {
        let mut s = Stand::default();
        let h = Herkomst { door: "Proef", volgnummer: 1, tijd_ms: 0 };
        s.voer_uit(&Opdracht::ZetUitzendmodus { modus: Uitzendmodus::ProvincialeStaten }, &h).unwrap();
        s.voer_uit(&Opdracht::LeesInvoer { bestand: "p.json".into(), ontvangen: "nu".into(), invoer: Invoer::uit_json(CIJFERS) }, &h)
            .unwrap();
        s
    }

    fn doe(s: &mut Stand, o: Opdracht) {
        s.voer_uit(&o, &Herkomst { door: "Proef", volgnummer: 2, tijd_ms: 0 }).unwrap();
    }

    fn standpunt(letter: &str) -> Camerastand {
        kaart::standpunten().iter().find(|s| s.letter == letter).unwrap().stand
    }

    /// Waar het labelpunt van een Provincie in beeld komt (pixels).
    fn labelpunt(camera: &Camerastand, o: Onderdeel, hoogte: f32) -> [f32; 2] {
        let p = kaart::indeling().provincies.iter().find(|p| p.code == o).unwrap();
        let [x, z] = kaart::naar_kaart(p.labelpunt);
        let [nx, ny] = camera.in_beeld([x, hoogte, z]).unwrap();
        [(nx + 1.0) / 2.0 * BREEDTE as f32, (1.0 - ny) / 2.0 * HOOGTE as f32]
    }

    #[test]
    fn op_heel_nederland_raakt_elke_tik_op_een_labelpunt_zijn_provincie() {
        let camera = standpunt(kaart::NEDERLAND);
        for o in Onderdeel::PROVINCIES {
            let p = labelpunt(&camera, o, DIKTE);
            assert_eq!(kaarttreffer(&camera, p, None), Some(o), "{o:?} op {p:?}");
        }
        // linksboven boven de Noordzee ligt geen Provincie
        assert_eq!(kaarttreffer(&camera, [300.0, 200.0], None), None);
    }

    #[test]
    fn een_tik_op_utrecht_zoomt_in_en_naast_de_kaart_terug_naar_nederland() {
        let mut s = ps();
        let nl = standpunt(kaart::NEDERLAND);
        let utrecht = labelpunt(&nl, Onderdeel::PV26, DIKTE);
        assert_eq!(tik(&s, Some(&nl), utrecht), Some(Opdracht::TikVideowandProvincie { provincie: Some(Onderdeel::PV26) }));
        // op zee: er is niets om naar terug te gaan
        assert_eq!(tik(&s, Some(&nl), [300.0, 200.0]), None);

        doe(&mut s, Opdracht::TikVideowandProvincie { provincie: Some(Onderdeel::PV26) });
        let ingezoomd = standpunt("kaart-PV26");
        // de opgetilde Provincie zelf: niets; naast de Kaart of op NL: terug
        let op_utrecht = labelpunt(&ingezoomd, Onderdeel::PV26, DIKTE + LIFT);
        assert_eq!(tik(&s, Some(&ingezoomd), op_utrecht), None);
        assert_eq!(tik(&s, Some(&ingezoomd), NL_KNOP.midden()), Some(Opdracht::TikVideowandProvincie { provincie: None }));
        let naast = (0..40)
            .map(|i| [100.0 + i as f32 * 40.0, 150.0])
            .find(|p| kaarttreffer(&ingezoomd, *p, Some(Onderdeel::PV26)).is_none() && !modusknop(0).bevat(*p) && !NL_KNOP.bevat(*p))
            .expect("een punt naast de Kaart");
        assert_eq!(tik(&s, Some(&ingezoomd), naast), Some(Opdracht::TikVideowandProvincie { provincie: None }));
        // een buur-Provincie (Gelderland) in beeld: daarheen
        let buur = labelpunt(&ingezoomd, Onderdeel::PV25, DIKTE);
        if (0.0..BREEDTE as f32).contains(&buur[0]) && (0.0..ZETELBALK_BOVEN).contains(&buur[1]) {
            assert_eq!(tik(&s, Some(&ingezoomd), buur), Some(Opdracht::TikVideowandProvincie { provincie: Some(Onderdeel::PV25) }));
        }
        // op de zetelbalk onderin gebeurt niets
        assert_eq!(tik(&s, Some(&ingezoomd), [960.0, 900.0]), None);
    }

    #[test]
    fn de_hoekknoppen_kiezen_de_vier_kleurmodi() {
        let s = ps();
        for (i, modus) in Kaartmodus::ALLE.into_iter().enumerate() {
            assert_eq!(tik(&s, None, modusknop(i).midden()), Some(Opdracht::TikVideowandKaartmodus { modus }));
        }
    }

    #[test]
    fn in_meerderheid_wisselt_een_tegel_en_herstelt_de_knop_het_kabinet() {
        let mut s = ps();
        doe(&mut s, Opdracht::ZetVideowandStand { stand: Wandstand::Meerderheid });
        // de tegels staan op Zetels in de Eerste Kamer
        assert_eq!(tik(&s, None, tegel(0).midden()), Some(Opdracht::TikVideowandPartij { partij: "glpvda".into() }));
        assert_eq!(tik(&s, None, tegel(2).midden()), Some(Opdracht::TikVideowandPartij { partij: "vvd".into() }));
        assert_eq!(tik(&s, None, tegel(3).midden()), None, "geen vierde Partij");
        assert_eq!(tik(&s, None, HERSTEL_KNOP.midden()), Some(Opdracht::TikVideowandHerstelKabinet));
    }

    #[test]
    fn vergrendeld_of_in_de_tweede_kamer_stuurt_een_tik_niets() {
        let mut s = ps();
        doe(&mut s, Opdracht::VergrendelVideowand { aan: true });
        assert_eq!(tik(&s, None, modusknop(1).midden()), None);
        assert_eq!(tik(&Stand::default(), None, modusknop(1).midden()), None);
    }

    #[test]
    fn de_knoppen_en_tegels_liggen_binnen_het_beeld_en_niet_over_elkaar() {
        let mut vakken = vec![NL_KNOP, HERSTEL_KNOP, TELLER_EK, TELLER_TK];
        vakken.extend((0..4).map(modusknop));
        for v in vakken.iter().chain((0..MAX_TEGELS).map(tegel).collect::<Vec<_>>().iter()) {
            assert!(v.x >= 0.0 && v.y >= 0.0 && v.x + v.b <= BREEDTE as f32 && v.y + v.h <= HOOGTE as f32, "{v:?}");
        }
        let laatste = tegel(MAX_TEGELS - 1);
        assert!(laatste.y + laatste.h < HERSTEL_KNOP.y && TELLER_EK.y + TELLER_EK.h < tegel(0).y);
        // een aanraakdoel op een grote wand is minstens 64 px
        assert!([NL_KNOP, modusknop(0)].iter().all(|v| v.b >= 64.0 && v.h >= 64.0));
    }

    /// Een Renderer-app zonder GPU met alleen de aanraking: een gesimuleerde tik wordt een Opdracht.
    #[test]
    fn een_gesimuleerde_tik_wordt_een_opdracht_voor_de_server() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_message::<TouchInput>()
            .init_resource::<Standen>()
            .init_resource::<Wandcamera>()
            .init_resource::<Wanduitgang>()
            .add_systems(Update, lees_aanraking);
        let stand = ps();
        let nl = standpunt(kaart::NEDERLAND);
        let utrecht = labelpunt(&nl, Onderdeel::PV26, DIKTE);
        app.world_mut().resource_mut::<Standen>().huidig = Some(gedeeld::GenummerdeStand { volgnummer: 2, stand });
        app.world_mut().resource_mut::<Wandcamera>().nu = Some(nl);
        let venster = app.world_mut().spawn_empty().id();
        let vinger = |phase, x: f32, y: f32| TouchInput { phase, position: Vec2::new(x, y), window: venster, force: None, id: 7 };
        app.world_mut().write_message(vinger(TouchPhase::Started, utrecht[0], utrecht[1]));
        app.world_mut().write_message(vinger(TouchPhase::Ended, utrecht[0] + 3.0, utrecht[1] - 2.0));
        app.update();
        // een veeg is geen tik
        app.world_mut().write_message(vinger(TouchPhase::Started, 900.0, 500.0));
        app.world_mut().write_message(vinger(TouchPhase::Ended, 1300.0, 500.0));
        app.update();
        assert_eq!(
            app.world().resource::<Wanduitgang>().verstuurd,
            [Opdracht::TikVideowandProvincie { provincie: Some(Onderdeel::PV26) }]
        );
    }
}

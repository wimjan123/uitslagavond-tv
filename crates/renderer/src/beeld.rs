//! De basis van het beeld: de Zaal (zie `zaal.rs`) door de hoofdcamera en, voor proeven, de
//! regel met rol en verbinding. De Graphics tekent de Graphic-laag ([`crate::graphic`]).

use bevy::camera::{Exposure, Hdr, RenderTarget};
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::post_process::bloom::{Bloom, BloomCompositeMode, BloomPrefilter};
use bevy::post_process::effect_stack::Vignette;
use bevy::prelude::*;
use bevy::render::view::{ColorGrading, ColorGradingGlobal, ColorGradingSection};

use gedeeld::kaart::Wereld;

use crate::Rolinfo;
use crate::camera::Cameraplekken;
use crate::occlusie::Occlusie;
use bevy::render::render_resource::TextureUsages;
use crate::graphic::Bron;
use crate::volging::{Standen, Verbinding};

pub struct BeeldPlugin;

impl Plugin for BeeldPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(ClearColor(Color::srgb_u8(0x0d, 0x12, 0x20)))
            .init_resource::<OvervloeiStand>()
            .init_resource::<Kaartklok>()
            .init_resource::<Cameraplekken>()
            .add_systems(Startup, bouw)
            .add_systems(Update, (toon_info, maak_overvloei_laag, (volg_kaartklok, animeer_overvloei).chain()));
    }
}

/// Of de Videowand dit beeld getekend wordt. Op de wand zelf altijd; het Voorbeeld slaat er veel over
/// zolang er niets verandert, want dat beeld staat meestal dicht.
#[derive(Resource, Default)]
pub(crate) struct Wandtempo {
    pub overslaan: bool,
}

impl Wandtempo {
    pub fn aan(&self) -> bool {
        !self.overslaan
    }
}

/// De wereldwissel, het glas en de opbouw delen één tijdstip per beeld.
/// Zodra de camerabuffer leegloopt blijft de laatst getoonde uitslag staan.
#[derive(Resource, Default)]
pub(crate) struct Kaartklok {
    pub seconden: f64,
    pub stap: f32,
    vorige_tik: Option<f64>,
}

fn volg_kaartklok(
    tijd: Res<Time>,
    beelden: Option<Res<crate::camera::Camerabeelden>>,
    verbinding: Res<Verbinding>,
    mut klok: ResMut<Kaartklok>,
) {
    let nu = beelden.and_then(|b| b.uitzendtijd(std::time::Instant::now()));
    if matches!(*verbinding, Verbinding::Verbroken(_) | Verbinding::Geweigerd(_)) {
        klok.stap = 0.0;
        return;
    }
    match nu {
        Some(tik) => {
            // Na een herstart of tijdsprong geen gemiste uitslagen in één beeld inhalen.
            klok.stap = match klok.vorige_tik.map(|vorige| tik - vorige) {
                Some(verschil) if (0.0..=0.25).contains(&verschil) => verschil as f32,
                _ => tijd.delta_secs(),
            };
            klok.seconden = tik;
            klok.vorige_tik = Some(tik);
        }
        None if klok.vorige_tik.is_none() => {
            // Zonder camerabron, bijvoorbeeld bij een losse beeldproef.
            klok.stap = tijd.delta_secs();
            klok.seconden = tijd.elapsed_secs_f64();
        }
        None => klok.stap = 0.0,
    }
}

/// Volgt `stand.camera.overvloei_sinds` zodat elke Ether-camera bij een Take met Overvloeien
/// (Fade, ADR 0005) vloeiend overvloeit in `overvloei_ms` milliseconden.
///
/// Binnen één wereld komt het nieuwe beeld op uit een donkere doek. Bij een wissel tussen Zaal en
/// Kaart vloeit het oude beeld echt over in het nieuwe: beide werelden tekenen altijd mee, dus de
/// Kaart ([`crate::kaart`]) schuift met zijn dekking over de Zaal en de doek blijft weg.
#[derive(Resource, Default)]
pub struct OvervloeiStand {
    begonnen: bool,
    laatste_sinds: u64,
    resterend: f32,
    duur: f32,
    /// Bij een wereldwissel: de wereld waar de Ether vandaan komt en heen gaat.
    van: Wereld,
    naar: Option<Wereld>,
    sprong: bool,
}

/// Vanaf hier, in seconden van de sprong, ligt het land van het AR-paneel precies op dat van de
/// Kaart. In de rest van de tijd neemt de Kaart het over.
pub const SPRONG_AAN: f32 = 1.2;
/// Vanaf hier komen de cijfers in volledig beeld op.
const SPRONG_CIJFERS: f32 = 0.85;

impl OvervloeiStand {
    /// Tijdens een overvloeier tussen Zaal en Kaart: de wereld waar hij heen gaat en hoe ver hij
    /// is (0 tot 1, zacht begin en eind).
    pub fn wereldwissel(&self) -> Option<(Wereld, f32)> {
        let naar = self.naar.filter(|_| self.resterend > 0.0)?;
        let f = 1.0 - (self.resterend / self.duur.max(0.01)).clamp(0.0, 1.0);
        Some((naar, f * f * (3.0 - 2.0 * f)))
    }

    /// Tijdens de sprong tussen het AR-paneel en de Kaart: hoeveel seconden hij onderweg is naar de
    /// Kaart. Terug naar de studio loopt dezelfde tijd achteruit.
    pub fn sprong(&self) -> Option<f32> {
        let naar = self.naar.filter(|_| self.sprong && self.resterend > 0.0)?;
        Some(if naar == Wereld::Kaart { self.duur - self.resterend } else { self.resterend })
    }

    /// Of het land nog bij het AR-paneel hoort en de Kaart alleen haar achtergrond toont, en hoe
    /// zichtbaar de namen en de legenda van de Kaart zijn.
    pub fn kaart_bij_sprong(&self) -> (bool, f32) {
        self.sprong().map_or((false, 1.0), |t| (t < SPRONG_AAN, self.na_sprong(t)))
    }

    fn na_sprong(&self, t: f32) -> f32 {
        let f = ((t - SPRONG_AAN) / (self.duur - SPRONG_AAN).max(0.01)).clamp(0.0, 1.0);
        f * f * (3.0 - 2.0 * f)
    }

    /// Of een Graphic nog wacht tot het land op zijn plek is.
    pub fn graphic_wacht(&self) -> bool {
        self.naar == Some(Wereld::Kaart) && self.sprong().is_some_and(|t| t < SPRONG_CIJFERS)
    }

    /// Of de Ether iets van de Zaal kan tonen als haar camera in `wereld` staat.
    pub fn zaal_te_zien(&self, wereld: Wereld) -> bool {
        match self.wereldwissel() {
            Some((naar, _)) => naar == Wereld::Zaal || self.van == Wereld::Zaal,
            None => wereld == Wereld::Zaal,
        }
    }

    /// Hoe dekkend een wereld in de Ether over de werelden eronder ligt; `zichtbaar` is of de camera
    /// er staat. De Zaal ligt onderop, dan de Kaart, dan de studio: bij een wissel vloeit de
    /// bovenste van de twee op of weg en blijft de onderste staan.
    pub fn dekking(&self, wereld: Wereld, zichtbaar: bool) -> f32 {
        let Some((naar, f)) = self.wereldwissel() else { return f32::from(u8::from(zichtbaar)) };
        if let Some(t) = self.sprong() {
            return match wereld {
                Wereld::Zaal => 0.0,
                Wereld::Kaart => 1.0,
                Wereld::Studio => 1.0 - self.na_sprong(t),
            };
        }
        let hoogte = |w: Wereld| match w {
            Wereld::Zaal => 0,
            Wereld::Kaart => 1,
            Wereld::Studio => 2,
        };
        if wereld != self.van && wereld != naar {
            0.0
        } else if hoogte(wereld) < hoogte(self.van).max(hoogte(naar)) {
            1.0
        } else if wereld == naar {
            f
        } else {
            1.0 - f
        }
    }
}

#[derive(Component)]
pub(crate) struct OvervloeiDoek;

fn maak_overvloei_laag(mut commands: Commands, cameras: Query<(Entity, &Bron), Added<Bron>>) {
    for (camera, bron) in &cameras {
        if *bron != Bron::Ether {
            continue;
        }
        commands.spawn((
            OvervloeiDoek,
            UiTargetCamera(camera),
            GlobalZIndex(100),
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                ..default()
            },
            BackgroundColor(Color::srgba(0.05, 0.06, 0.08, 0.0)),
        ));
    }
}

pub(crate) fn animeer_overvloei(
    standen: Res<Standen>,
    klok: Res<Kaartklok>,
    tijd: Res<Time>,
    plekken: Res<Cameraplekken>,
    mut staat: ResMut<OvervloeiStand>,
    mut doeken: Query<&mut BackgroundColor, With<OvervloeiDoek>>,
) {
    if standen.is_changed()
        && let Some(huidig) = &standen.huidig
    {
        let sinds = huidig.stand.camera.overvloei_sinds;
        if !staat.begonnen {
            staat.begonnen = true;
            staat.laatste_sinds = sinds;
        } else if sinds > staat.laatste_sinds {
            staat.laatste_sinds = sinds;
            let ms = huidig.stand.camera.overvloei_nu_ms.unwrap_or(huidig.stand.camera.overvloei_ms);
            staat.duur = (f32::from(ms) / 1000.0).max(0.15);
            staat.resterend = staat.duur;
            // de camera van de Ether staat nog in de oude wereld: die volgt de server iets later
            let s = &huidig.stand;
            let (naar, _) = s.wereld_en_provincie_van(&s.camera.standpunt);
            let van = plekken.ether.map_or(Wereld::Zaal, |p| p.wereld);
            staat.van = van;
            staat.naar = (naar != van).then_some(naar);
            staat.sprong = s.camera.sprong;
        }
    }
    if staat.resterend > 0.0 && staat.naar.is_some() {
        // een echte overvloeier tussen Zaal en Kaart, zonder doek
        staat.resterend = (staat.resterend - klok.stap).max(0.0);
        for mut bg in &mut doeken {
            if bg.0.alpha() > 0.0 {
                bg.0 = Color::srgba(0.05, 0.06, 0.08, 0.0);
            }
        }
    } else if staat.resterend > 0.0 {
        staat.resterend = (staat.resterend - tijd.delta_secs()).max(0.0);
        let f = (staat.resterend / staat.duur.max(0.01)).clamp(0.0, 1.0);
        // smoothstep fade-in op de nieuwe camera
        let dekking = f * f * (3.0 - 2.0 * f) * 0.92;
        for mut bg in &mut doeken {
            bg.0 = Color::srgba(0.05, 0.06, 0.08, dekking);
        }
    } else {
        for mut bg in &mut doeken {
            if bg.0.alpha() > 0.0 {
                bg.0 = Color::srgba(0.05, 0.06, 0.08, 0.0);
            }
        }
    }
}

/// Alle instelwaarden voor licht en beeld van de Zaal op één plek: de camera hier, de lampen in
/// `zaal.rs`. Bloom, toonweergave en kleurcorrectie werken alleen op de Zaal; de Graphics komen
/// er daarna overheen en veranderen niet.
#[derive(Clone, Debug)]
pub struct Beeldinstellingen {
    /// Belichting van de camera. De bak is in Blender-eenheden.
    pub ev100: f32,
    pub tonemapping: Tonemapping,
    /// Sterkte van de gloed om felle plekken (lampen, daklicht).
    pub bloom: f32,
    /// Vanaf deze helderheid (na belichting) gloeit iets.
    pub bloom_drempel: f32,
    /// Kleurtemperatuur: negatief is koeler (de bak is warm, zoals gloeilampen).
    pub temperatuur: f32,
    /// Verzadiging, in schaduwen, middentonen en lichte delen gelijk.
    pub verzadiging: f32,
    /// Hoe sterk de occlusie uit de diepte hoeken en de vloer naast bureaus donkerder maakt (0
    /// tot 1), en binnen hoeveel meter iets afdekt (zie `occlusie.rs`).
    pub occlusie: f32,
    pub occlusie_straal: f32,
    /// Hoe ver de randen van het beeld donker worden (0 tot 1), boven en onder sterker dan
    /// opzij: daar staan de Graphics, en de Stoelen zitten in de band ertussen.
    pub vignet: f32,
    /// Verlichtingssterkte van het daglicht door het glas, live en met schaduw.
    pub daglicht_lux: f32,
    /// Zacht licht van alle kanten, alleen voor wat niet gebakken is.
    pub omgeving: f32,
    /// Hoe ver de lampen uit de bak live reiken (glans en wat niet gebakken is), in meter.
    pub lamp_bereik: f32,
}

/// De instellingen van de uitzending, gekozen naast foto's van de plenaire zaal (#69): licht en
/// fris zoals de zaal op tv, met mintgroen tapijt, honingkleurig hout en een wit daklicht.
pub const BEELD: Beeldinstellingen = Beeldinstellingen {
    // een halve stop lichter dan EV100 0,6 uit #8, en daarna een fractie terug: de zaal is licht
    // en open, maar de Graphics staan op een rustige, iets donkerder achtergrond
    ev100: 0.3,
    // ACES geeft meer contrast en diepte dan TonyMcMapface: dieper koningsblauw, rijker hout en
    // partijkleuren die uit een donkerder Zaal springen. Met TonyMcMapface oogde de Zaal vlak en
    // grijs; AgX was nog vlakker en pasteliger
    tonemapping: Tonemapping::AcesFitted,
    // een zachte gloed om de spots en het daklicht, niet meer
    bloom: 0.05,
    bloom_drempel: 1.2,
    // neutraal: de bak is warm (lampen van 3000 K) en dat klopt met de foto's. Koeler (-0,03,
    // council-ronde 1) maakte het hout olijfbeige en het tapijt blauwgroen
    temperatuur: 0.0,
    // ACES verzadigt zelf al: met 1,05 werden de partijkleuren snoepkleurig
    verzadiging: 0.92,
    occlusie: 0.6,
    occlusie_straal: 0.5,
    vignet: 0.45,
    // alleen voor een oudere Zaal met live daglicht; de nieuwe Zaal heeft het daglicht in de bak
    daglicht_lux: 6.0,
    omgeving: 0.35,
    // de spots hangen 5 m hoog; tot 12 m ziet niemand verschil, en elke pixel rekent zo met minder
    // lampen (0,5 ms per beeld minder dan 20 m)
    lamp_bereik: 12.0,
};

impl Beeldinstellingen {
    pub fn kleurcorrectie(&self) -> ColorGrading {
        ColorGrading {
            global: ColorGradingGlobal {
                temperature: self.temperatuur,
                ..default()
            },
            // In elke sectie hetzelfde: Bevy laat schaduwen, middentonen en lichte delen maar over
            // een smalle marge in elkaar overlopen, dus elk verschil tussen secties tekent een
            // harde rand langs een lijn van gelijke helderheid. Een eigen gamma in de schaduwen gaf
            // zo harde vlekken op een egale wand, en een versterking van alleen de lichte delen een
            // lichte vlek met een grillige rand op de voorwand. Contrast werkt lineair rond 0,5 en
            // maakt alles donker.
            shadows: ColorGradingSection {
                saturation: self.verzadiging,
                ..default()
            },
            midtones: ColorGradingSection {
                saturation: self.verzadiging,
                ..default()
            },
            highlights: ColorGradingSection {
                saturation: self.verzadiging,
                ..default()
            },
            ..default()
        }
    }

    /// Een lichte vignet: de Stoelen in de band in het midden blijven zoals ze zijn, het plafond
    /// en de voorgrond achter de Graphics worden rustig donker.
    pub fn vignet(&self) -> Vignette {
        Vignette {
            intensity: self.vignet,
            radius: 1.0,
            smoothness: 1.5,
            // boven en onder sterker dan opzij
            roundness: 0.6,
            edge_compensation: 1.0,
            ..default()
        }
    }

    pub fn gloed(&self) -> Bloom {
        Bloom {
            intensity: self.bloom,
            prefilter: BloomPrefilter {
                threshold: self.bloom_drempel,
                threshold_softness: 0.5,
            },
            composite_mode: BloomCompositeMode::Additive,
            ..Bloom::NATURAL
        }
    }
}

/// De camera die de Zaal en de graphics tekent.
#[derive(Component)]
pub struct HoofdCamera;

/// Een camera op de Zaal: toonweergave, belichting, gloed, kleurcorrectie, vignet en MSAA (zie
/// [`BEELD`]).
pub fn zaalcamera() -> impl Bundle {
    let b = &BEELD;
    (
        Camera3d {
            // de occlusie leest de diepte van de hoofdpas
            depth_texture_usages: (TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING).into(),
            ..default()
        },
        Hdr,
        b.tonemapping,
        Exposure { ev100: b.ev100 },
        b.gloed(),
        b.kleurcorrectie(),
        b.vignet(),
        Occlusie::new(b.occlusie_straal, b.occlusie),
        Msaa::Sample4,
        crate::schil::ZietSchil,
        // tot de eerste keuze van de schil: binnen, met eigen stoellaag
        bevy::camera::visibility::RenderLayers::from_layers(&[
            0,
            1,
            crate::schil::STOEL_KLAAR_LAAG,
            crate::schil::STOEL_ETHER_LAAG,
        ]),
    )
}

/// Zonder Zaal-model (`--zaal` ontbreekt) tekent de hoofdcamera alleen `ClearColor` en UI:
/// er is geen 3D-geometrie op lagen 0..3 en de helderheid van `ClearColor` (~0,004) ligt ver onder
/// de bloom-drempel (1,2), dus bloom en MSAA4 op de lege 3D-pas veranderen geen enkele pixel.
pub fn lege_zaalcamera() -> impl Bundle {
    let b = &BEELD;
    (
        Camera3d::default(),
        Hdr,
        b.tonemapping,
        Exposure { ev100: b.ev100 },
        b.kleurcorrectie(),
        b.vignet(),
        Msaa::Off,
        bevy::camera::visibility::RenderLayers::none(),
    )
}

/// Doel van de camera als er geen venster is.
#[derive(Resource, Clone)]
pub struct Doel(pub RenderTarget);

#[derive(Component)]
struct Info;

pub fn bouw(
    mut commands: Commands,
    mut fonts: ResMut<Assets<Font>>,
    doel: Option<Res<Doel>>,
    rolinfo: Res<Rolinfo>,
    vast: Option<Res<crate::volging::VastZaalpakket>>,
) {
    // Het Voorbeeld toont de klaargezette Graphic, de Videowand haar eigen beeld, de andere rollen
    // de Ether.
    let bron = match rolinfo.rol {
        gedeeld::Rol::Voorbeeld => Bron::Klaar,
        gedeeld::Rol::Videowand => Bron::Videowand,
        gedeeld::Rol::Ether | gedeeld::Rol::Reserve => Bron::Ether,
    };
    let met_zaal = vast.is_some_and(|v| v.0);
    let mut camera = if rolinfo.rol == gedeeld::Rol::Videowand {
        // De Videowand tekent nooit de Zaal, alleen de eigen Kaart en UI-laag: geen MSAA4, bloom
        // of occlusie nodig, maar wel dezelfde HDR-opmaak voor bit-identieke UI-menging.
        let mut c = commands.spawn((
            HoofdCamera,
            lege_zaalcamera(),
            bron,
        ));
        c.insert(bevy::camera::visibility::RenderLayers::layer(31));
        c
    } else if met_zaal {
        // tot de eerste stand van de server: Totaal vanaf voorzitter
        let a = gedeeld::camera::Standpunt::vaste()[0].stand;
        commands.spawn((
            HoofdCamera,
            zaalcamera(),
            bron,
            crate::camera::transform(&a),
            crate::camera::projectie(&a),
        ))
    } else {
        let a = gedeeld::camera::Standpunt::vaste()[0].stand;
        commands.spawn((
            HoofdCamera,
            lege_zaalcamera(),
            bron,
            crate::camera::transform(&a),
            crate::camera::projectie(&a),
        ))
    };
    if let Some(d) = doel {
        camera.insert(d.0.clone());
    }
    let camera = camera.id();

    let wortel = commands
        .spawn((
            UiTargetCamera(camera),
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                ..default()
            },
        ))
        .id();
    if rolinfo.info {
        let gewoon = fonts.add(Font::from_bytes(
            include_bytes!("../assets/fonts/DejaVuSans.ttf").to_vec(),
        ));
        commands.spawn((
            ChildOf(wortel),
            Info,
            Text::new(""),
            TextFont::from_font_size(24.0).with_font(gewoon),
            TextColor(Color::srgba(1.0, 1.0, 1.0, 0.8)),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(48.0),
                top: Val::Px(36.0),
                ..default()
            },
        ));
    }
}

fn toon_info(
    standen: Res<Standen>,
    verbinding: Res<Verbinding>,
    rolinfo: Res<Rolinfo>,
    info: Option<Single<&mut Text, With<Info>>>,
) {
    let Some(mut info) = info else { return };
    if !standen.is_changed() && !verbinding.is_changed() {
        return;
    }
    let volgnummer = standen
        .huidig
        .as_ref()
        .map_or("-".to_string(), |s| s.volgnummer.to_string());
    let staat = match &*verbinding {
        Verbinding::Zoeken => "zoekt de server".to_string(),
        Verbinding::Verbonden => "verbonden".to_string(),
        Verbinding::Geweigerd(r) => format!("geweigerd: {r}"),
        Verbinding::Verbroken(_) => "geen verbinding".to_string(),
    };
    info.0 = format!("{:?} · volgnummer {volgnummer} · {staat}", rolinfo.rol);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bij_een_wereldwissel_vloeit_alleen_de_bovenste_wereld() {
        let wissel = |van, naar| OvervloeiStand { resterend: 0.25, duur: 1.0, van, naar: Some(naar), ..default() };
        let f = 0.84375; // driekwart onderweg, met zacht begin en eind
        let dek = |o: &OvervloeiStand| [Wereld::Kaart, Wereld::Studio].map(|w| o.dekking(w, false));
        assert_eq!(dek(&wissel(Wereld::Zaal, Wereld::Kaart)), [f, 0.0]);
        assert_eq!(dek(&wissel(Wereld::Kaart, Wereld::Zaal)), [1.0 - f, 0.0]);
        assert_eq!(dek(&wissel(Wereld::Zaal, Wereld::Studio)), [0.0, f]);
        // de Kaart blijft onder de studio staan tot die er helemaal overheen ligt, en andersom
        assert_eq!(dek(&wissel(Wereld::Kaart, Wereld::Studio)), [1.0, f]);
        assert_eq!(dek(&wissel(Wereld::Studio, Wereld::Kaart)), [1.0, 1.0 - f]);
        let rust = OvervloeiStand::default();
        assert_eq!((rust.dekking(Wereld::Studio, true), rust.dekking(Wereld::Kaart, false)), (1.0, 0.0));
    }
}

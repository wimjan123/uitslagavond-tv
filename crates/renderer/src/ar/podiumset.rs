//! Zet het Podiumbeeld in de studio: het glas met zijn vormen en tekst, de streepjes op de vloer en de beelden op
//! de ledschermen. Wat er staat, komt uit [`gedeeld::podiumbeeld`], en waar het staat uit [`super::podium`].

use std::collections::HashMap;
use std::f32::consts::FRAC_PI_2;

use bevy::camera::visibility::RenderLayers;
use bevy::camera::{ClearColorConfig, RenderTarget, ScalingMode};
use bevy::core_pipeline::tonemapping::{DebandDither, Tonemapping};
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use gedeeld::ar::{Arbeeld, Ledwand};
use gedeeld::onderdeel::Onderdeel;
use gedeeld::podiumbeeld::Podiumbeeld;
use gedeeld::sjabloon::Stijl;
use gedeeld::{Kleur, Stand};

use super::bord::{self, Tekenaar};
use super::pakket::{Ledrol, Ledvlak};
use super::podium::{self, Indeling, Opstelling, Soort};
use super::{effen, kadreer_in, uitloop, vloei};
use crate::bestanden::Bestanden;
use crate::kaart::srgb;

/// Het land op de ledwand, zoals op de kaarten van het programma, en dat van de buren.
const LAND: Kleur = Kleur { r: 0xb0, g: 0xbe, b: 0xcb };
const BUITENLAND: Kleur = Kleur { r: 0xce, g: 0xda, b: 0xe5 };
/// Een Provincie die nog niet binnen is, naast een die dat wel is.
const NOG_NIET: Kleur = Kleur { r: 0x5f, g: 0x76, b: 0x90 };
/// Hoe breed een grens is naast het land, en waar de vorm van de buurlanden in het oosten ophoudt, in km.
const GRENS_KM: f32 = 1.3;
const OOSTRAND: f32 = 360.0;
/// Een ledscherm is in de studio iets donkerder dan het beeld zelf.
const LEDLICHT: f32 = 0.92;
/// Zo lang doet een vorm over groeien, en over de weg naar nieuwe cijfers.
const GROEI: f32 = 0.6;
/// Zoveel beelden tekent een UI-beeld mee na een wijziging: letters en logo's landen niet in het eerste.
const TEKENEN: u8 = 6;

/// Een studio zonder ledwand in haar pakket: daar vliegt het land dan vandaan.
pub const WAND: Ledwand = Ledwand { positie: [0.0, 1.75, -4.455], breedte: 3.0, hoogte: 2.035 };

/// Het vak voor het land op de ledwand, onder de titel: x en y van het midden, breedte en hoogte in meter.
pub fn wandvak(ar: &Arbeeld) -> [f32; 4] {
    if ar.provincie().is_some() { [0.0, -0.16, 1.7, 1.36] } else { [0.0, -0.13, 2.7, 1.62] }
}

pub struct Podium {
    /// Of de camera in beeld het glas en de streepjes toont; de ledschermen doen op elke vaste camera mee.
    pub aan: bool,
    wortel: Entity,
    glas: Entity,
    schaduw: Handle<StandardMaterial>,
    stukken: Vec<Entity>,
    stroken: Vec<Entity>,
    opstelling: Opstelling,
    /// Vanaf dit stuk staan ze op de vloer in plaats van op het glas.
    op_vloer: usize,
    /// Waar elk stuk stond voor de laatste cijfers, en hoe lang die er al zijn.
    van: Vec<Transform>,
    sinds: f32,
    vormen: HashMap<Soort, Handle<Mesh>>,
    vlek: Handle<Image>,
    kleuren: HashMap<(bool, Kleur), Handle<StandardMaterial>>,
    getoond: Option<(Podiumbeeld, Arbeeld, Stijl, usize, u32)>,
    led: Vec<(Entity, Ledrol)>,
    tekst_materiaal: Handle<StandardMaterial>,
    led_materiaal: Handle<StandardMaterial>,
    camera: Entity,
    beeld: Entity,
    s: f32,
    tekenen: u8,
    kaart: Wandkaart,
    laag: RenderLayers,
}

/// De kaart op de ledwand: het land van bovenaf, in een eigen beeld.
struct Wandkaart {
    camera: Entity,
    beeld: Handle<Image>,
    land: Entity,
    provincies: Vec<(Onderdeel, Handle<StandardMaterial>, Handle<StandardMaterial>)>,
}

/// Wat [`Podium::nieuw`] nodig heeft van de studio waar het in komt.
pub struct Plek<'a> {
    pub ether: bool,
    /// De laag van de studiocamera, en een eigen laag voor de kaart op de ledwand.
    pub laag: RenderLayers,
    pub kaartlaag: RenderLayers,
    pub vlek: Handle<Image>,
    pub provincies: &'a [(Onderdeel, [Handle<Mesh>; 4])],
    pub buren: &'a Handle<Mesh>,
    pub ledwand: Option<Ledwand>,
    pub ledvlakken: &'a [Ledvlak],
    pub schaal: f32,
}

pub type Delen<'w, 's> = Query<'w, 's, (&'static mut Transform, &'static mut Visibility), (Without<Camera>, Without<ImageNode>)>;
pub type Cameras<'w, 's> = Query<'w, 's, (&'static mut Camera, &'static mut Projection, &'static mut Transform)>;

/// Hoe ver alles is, elk van 0 tot 1.
pub struct Verloop {
    /// Seconden sinds deze inhoud er staat, en sinds het vorige beeld.
    pub tijd: f32,
    pub dt: f32,
    /// Het glas dat uit het hout komt, de inhoud die wisselt, en hoeveel er blijft als het land wegvliegt.
    pub omhoog: f32,
    pub inhoud: f32,
    pub blijft: f32,
    /// Het Voorbeeld toont meteen het eind.
    pub meteen: bool,
}

impl Podium {
    pub fn nieuw(
        commands: &mut Commands,
        meshes: &mut Assets<Mesh>,
        materialen: &mut Assets<StandardMaterial>,
        beelden: &mut Assets<Image>,
        glas: Handle<super::Studiobeeld>,
        plek: Plek,
    ) -> Self {
        let laag = plek.laag;
        let wortel = commands.spawn((Transform::default(), Visibility::Hidden)).id();
        let groep = commands.spawn((ChildOf(wortel), Transform::default(), Visibility::default())).id();
        commands.spawn((
            ChildOf(groep),
            Mesh3d(meshes.add(Rectangle::new(podium::BREED, podium::HOOG))),
            MeshMaterial3d(glas),
            Transform::from_xyz(0.0, podium::HOOG / 2.0, 0.0),
            laag.clone(),
        ));
        let schaduw = materialen.add(StandardMaterial {
            unlit: true,
            base_color: Color::NONE,
            base_color_texture: Some(plek.vlek.clone()),
            alpha_mode: AlphaMode::Blend,
            depth_bias: -10.0,
            ..default()
        });
        commands.spawn((
            ChildOf(groep),
            Mesh3d(meshes.add(Plane3d::default().mesh().size(podium::BREED * 1.12, 0.5))),
            MeshMaterial3d(schaduw.clone()),
            Transform::from_xyz(0.0, 0.003, 0.05),
            laag.clone(),
        ));

        // de kaart op de ledwand, recht van voren
        let [.., b, h] = bord::WAND;
        let kaartbeeld = beelden.add(Image::new_target_texture(b as u32, h as u32, TextureFormat::Rgba8UnormSrgb, None));
        let kaartcamera = commands
            .spawn((
                Camera3d::default(),
                Camera { order: if plek.ether { -12 } else { -11 }, clear_color: ClearColorConfig::Custom(srgb(bord::ZEE)), is_active: false, ..default() },
                RenderTarget::from(kaartbeeld.clone()),
                Tonemapping::None,
                DebandDither::Disabled,
                Msaa::Sample4,
                plek.kaartlaag.clone(),
                Transform::from_xyz(0.0, 0.0, 10.0),
                Projection::Orthographic(OrthographicProjection {
                    scaling_mode: ScalingMode::Fixed { width: bord::WAND_M.x, height: bord::WAND_M.y },
                    near: 0.0,
                    far: 20.0,
                    ..OrthographicProjection::default_3d()
                }),
            ))
            .id();
        let land = commands.spawn((Transform::default(), Visibility::default())).id();
        let deel = |commands: &mut Commands, mesh: &Handle<Mesh>, mat: &Handle<StandardMaterial>, plek_km: Vec3| {
            commands.spawn((ChildOf(land), Mesh3d(mesh.clone()), MeshMaterial3d(mat.clone()), Transform::from_translation(plek_km), plek.kaartlaag.clone()));
        };
        let grens = effen(materialen, Color::WHITE, AlphaMode::Opaque);
        let buitenland = effen(materialen, srgb(BUITENLAND), AlphaMode::Opaque);
        deel(commands, plek.buren, &buitenland, Vec3::Y * -0.5);
        // de vorm van de buren houdt in het oosten op; daar loopt het land door
        let oost = meshes.add(Plane3d::default().mesh().size(700.0, 900.0).build().translated_by(Vec3::new(OOSTRAND + 350.0, 0.0, 0.0)));
        deel(commands, &oost, &buitenland, Vec3::Y * -0.5);
        // tussen de Provincies zit een kier voor het reliëf op de Kaart. Plat op de wand is dat een witte grens:
        // hetzelfde land in het wit, naar alle kanten iets verschoven
        for i in 0..8 {
            let kant = Quat::from_rotation_y(i as f32 * std::f32::consts::FRAC_PI_4) * Vec3::X * GRENS_KM;
            deel(commands, plek.buren, &buitenland, kant + Vec3::Y * -0.6);
            for (_, m) in plek.provincies {
                deel(commands, &m[0], &grens, kant + Vec3::Y * -0.2);
            }
        }
        let provincies = plek
            .provincies
            .iter()
            .map(|(p, m)| {
                let boven = effen(materialen, srgb(LAND), AlphaMode::Opaque);
                let groeven = effen(materialen, Color::NONE, AlphaMode::Blend);
                deel(commands, &m[0], &boven, Vec3::ZERO);
                deel(commands, &m[3], &groeven, Vec3::Y * 0.1);
                (*p, boven, groeven)
            })
            .collect();

        let atlas = beelden.add(Image::new_target_texture(bord::MAAT.0, bord::MAAT.1, TextureFormat::Rgba8UnormSrgb, None));
        let camera = commands
            .spawn((
                Camera2d,
                Camera { order: if plek.ether { -10 } else { -9 }, clear_color: ClearColorConfig::Custom(Color::NONE), is_active: false, ..default() },
                RenderTarget::from(atlas.clone()),
                Tonemapping::None,
                DebandDither::Disabled,
                Msaa::Off,
                RenderLayers::none(),
            ))
            .id();
        let beeld = commands.spawn((UiTargetCamera(camera), Node { width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() })).id();
        let mut met_beeld = |bias| {
            materialen.add(StandardMaterial {
                unlit: true,
                base_color: Color::NONE,
                base_color_texture: Some(atlas.clone()),
                alpha_mode: AlphaMode::Premultiplied,
                depth_bias: bias,
                ..default()
            })
        };
        let (tekst_materiaal, led_materiaal) = (met_beeld(20.0), met_beeld(0.0));
        let wand = plek.ledwand.map(|w| Ledvlak { rol: Ledrol::Wand, positie: w.positie, draai: 0.0, breedte: w.breedte, hoogte: w.hoogte });
        let led = wand
            .iter()
            .chain(plek.ledvlakken)
            .map(|v| {
                let (b, h) = (v.breedte / 2.0, v.hoogte / 2.0);
                let (deel, dekking) = match v.rol {
                    Ledrol::Poster => (bord::uv(bord::POSTER), [1.0; 2]),
                    Ledrol::Scherm => (bord::uv(bord::SCHERM), [1.0; 2]),
                    Ledrol::Wand | Ledrol::Flank => {
                        let m = Vec3::from(v.positie) - Vec3::from(plek.ledwand.unwrap_or(WAND).positie);
                        // de kaart gaat naar buiten toe over in de achtergrond van de studio
                        let dekking = if v.rol == Ledrol::Wand { [1.0; 2] } else if m.x < 0.0 { [0.0, 1.0] } else { [1.0, 0.0] };
                        (bord::uv_wand([m.x - b, m.y - h, m.x + b, m.y + h]), dekking)
                    }
                };
                let e = commands
                    .spawn((
                        Mesh3d(meshes.add(podium::vlak([-b, -h, b, h], deel, dekking))),
                        MeshMaterial3d(led_materiaal.clone()),
                        Transform::from_translation(v.positie.into()).with_rotation(Quat::from_rotation_y(v.draai)),
                        laag.clone(),
                        Visibility::Hidden,
                    ))
                    .id();
                (e, v.rol)
            })
            .collect();
        Self {
            aan: false,
            wortel,
            glas: groep,
            schaduw,
            stukken: Vec::new(),
            stroken: Vec::new(),
            opstelling: Opstelling::default(),
            op_vloer: 0,
            van: Vec::new(),
            sinds: 0.0,
            vormen: [Soort::Blok, Soort::Schijf, Soort::Ruit, Soort::Streepje, Soort::Gloed].map(|s| (s, meshes.add(podium::vorm(s)))).into(),
            vlek: plek.vlek,
            kleuren: HashMap::new(),
            getoond: None,
            led,
            tekst_materiaal,
            led_materiaal,
            camera,
            beeld,
            s: 1.0 / plek.schaal,
            tekenen: 0,
            kaart: Wandkaart { camera: kaartcamera, beeld: kaartbeeld, land, provincies },
            laag,
        }
    }

    /// Er kwam een lettertype of een logo binnen.
    pub fn ververs(&mut self) {
        self.tekenen = self.tekenen.max(TEKENEN);
    }

    /// De camera's die alleen tekenen als er iets verandert; ook bij het opwarmen.
    pub fn teken(&mut self, cameras: &mut Cameras, opwarmen: bool) {
        let aan = self.tekenen > 0 || opwarmen;
        self.tekenen = self.tekenen.saturating_sub(1);
        for camera in [self.kaart.camera, self.camera] {
            if let Ok((mut c, ..)) = cameras.get_mut(camera)
                && c.is_active != aan
            {
                c.is_active = aan;
            }
        }
    }

    /// Of dit beeld er al staat, met deze maten.
    pub fn toont(&self, ar: &Arbeeld, versie: u32) -> bool {
        self.getoond.as_ref().is_some_and(|g| g.1 == *ar && g.4 == versie)
    }

    /// Alles weg: er staat geen AR-beeld, of deze camera beweegt.
    pub fn verberg(&self, delen: &mut Delen) {
        for e in self.led.iter().map(|l| l.0).chain([self.wortel]) {
            if let Ok((_, mut z)) = delen.get_mut(e) {
                z.set_if_neq(Visibility::Hidden);
            }
        }
    }

    /// Alles even in beeld, zodat het eerste echte beeld niet hapert.
    pub fn warm_op(&self, delen: &mut Delen) {
        if let Ok((_, mut z)) = delen.get_mut(self.wortel) {
            z.set_if_neq(Visibility::Inherited);
        }
    }

    /// Bouwt wat bij de laatste cijfers hoort, als er iets veranderde.
    #[expect(clippy::too_many_arguments, reason = "de tekst heeft de lettertypes en de logo's nodig, de vormen hun meshes en kleuren")]
    pub fn bouw(
        &mut self,
        commands: &mut Commands,
        meshes: &mut Assets<Mesh>,
        materialen: &mut Assets<StandardMaterial>,
        bestanden: &mut Bestanden,
        beelden: &Assets<Image>,
        stand: &Stand,
        ar: &Arbeeld,
        indeling: (&Indeling, u32),
    ) {
        let logos = stand.cijfers.partijen.iter().filter(|p| p.logo.as_deref().is_some_and(|l| bestanden.beeld(l).is_some())).count();
        let nieuw = (stand.podiumbeeld(ar), ar.clone(), stand.stijl.clone(), logos, indeling.1);
        if self.getoond.as_ref() == Some(&nieuw) {
            return;
        }
        self.kleur_kaart(commands, materialen, stand, ar);
        let kaart = ar.kaartbeeld().is_some().then(|| self.kaart.beeld.clone());
        Tekenaar { commands, bestanden, beelden, stijl: &stand.stijl, s: self.s, wortel: self.beeld }.alles(&nieuw.0, kaart);
        self.tekenen = TEKENEN;

        let (opstelling, op_vloer) = podium::opstelling(&nieuw.0, indeling.0);
        // hetzelfde beeld met andere cijfers: elke vorm schuift naar zijn nieuwe plek
        let zelfde = self.getoond.as_ref().is_some_and(|g| g.1 == *ar)
            && opstelling.stukken.len() == self.opstelling.stukken.len()
            && op_vloer == self.op_vloer;
        self.van = if zelfde { self.nu() } else { opstelling.stukken.iter().map(|s| s.plek).collect() };
        self.sinds = 0.0;
        for e in self.stukken.drain(..).chain(self.stroken.drain(..)) {
            commands.entity(e).despawn();
        }
        self.stukken = opstelling
            .stukken
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let gloed = s.soort == Soort::Gloed;
                let mat = self.kleuren.entry((gloed, s.kleur)).or_insert_with(|| {
                    if gloed {
                        materialen.add(StandardMaterial {
                            unlit: true,
                            base_color: srgb(s.kleur).with_alpha(0.20),
                            base_color_texture: Some(self.vlek.clone()),
                            alpha_mode: AlphaMode::Add,
                            depth_bias: -8.0,
                            ..default()
                        })
                    } else {
                        effen(materialen, srgb(s.kleur), AlphaMode::Opaque)
                    }
                });
                let ouder = if i < op_vloer { self.glas } else { self.wortel };
                commands
                    .spawn((ChildOf(ouder), Mesh3d(self.vormen[&s.soort].clone()), MeshMaterial3d(mat.clone()), s.op(s.plek, 0.0), Visibility::Hidden, self.laag.clone()))
                    .id()
            })
            .collect();
        self.stroken = opstelling
            .stroken
            .iter()
            .map(|s| {
                commands
                    .spawn((
                        ChildOf(self.glas),
                        Mesh3d(meshes.add(podium::vlak(s.vak, bord::uv_glas(s.vak), [1.0; 2]))),
                        MeshMaterial3d(self.tekst_materiaal.clone()),
                        Transform::from_xyz(0.0, 0.0, podium::TEKST_Z),
                        Visibility::Hidden,
                        self.laag.clone(),
                    ))
                    .id()
            })
            .collect();
        (self.opstelling, self.op_vloer) = (opstelling, op_vloer);
        self.getoond = Some(nieuw);
    }

    fn kleur_kaart(&self, commands: &mut Commands, materialen: &mut Assets<StandardMaterial>, stand: &Stand, ar: &Arbeeld) {
        let Some(kaartbeeld) = ar.kaartbeeld() else { return };
        let kleuren = kaartbeeld.kleuren(&stand.cijfers, &stand.stijl.kaart).provincies;
        let (midden, schaal, waar) = kadreer_in(ar, wandvak(ar));
        let r = Quat::from_rotation_x(FRAC_PI_2);
        commands.entity(self.kaart.land).insert(Transform { translation: waar.extend(0.0) - r * (midden * schaal), rotation: r, scale: Vec3::splat(schaal) });
        for (p, boven, groeven) in &self.kaart.provincies {
            let gekozen = ar.provincie().is_none_or(|q| q == *p);
            let kleur = match ar {
                Arbeeld::Binnen if stand.cijfers.hoogste_set(*p).is_some() => stand.stijl.kleuren.hoofd,
                Arbeeld::Binnen => NOG_NIET,
                _ => kleuren.get(p).copied().filter(|_| gekozen).unwrap_or(LAND),
            };
            if let Some(mut m) = materialen.get_mut(boven) {
                m.base_color = srgb(kleur);
            }
            if let Some(mut m) = materialen.get_mut(groeven) {
                // van dichtbij zie je de gemeenten
                m.base_color = Color::WHITE.with_alpha(if ar.provincie().is_some() { 0.7 } else { 0.0 });
            }
        }
    }

    /// Waar elke vorm nu staat, onderweg van de vorige cijfers naar deze.
    fn nu(&self) -> Vec<Transform> {
        let f = vloei(self.sinds / GROEI);
        self.van
            .iter()
            .zip(&self.opstelling.stukken)
            .map(|(van, s)| Transform { translation: van.translation.lerp(s.plek.translation, f), rotation: s.plek.rotation, scale: van.scale.lerp(s.plek.scale, f) })
            .collect()
    }

    /// Zet alles op zijn plek voor dit beeld.
    pub fn beweeg(&mut self, delen: &mut Delen, materialen: &mut Assets<StandardMaterial>, indeling: &Indeling, eigen_ledwand: bool, v: &Verloop) {
        self.sinds = if v.meteen { GROEI } else { self.sinds + v.dt };
        let zichtbaar = |aan: bool| if aan { Visibility::Inherited } else { Visibility::Hidden };
        for (e, rol) in &self.led {
            if let Ok((_, mut z)) = delen.get_mut(*e) {
                // staat het paneel op de tafel, dan zegt dat al waar het over gaat; en de Regie kan de ledwand ook
                // zelf de Eerste Kamer laten tonen
                let wand = matches!(rol, Ledrol::Wand | Ledrol::Flank);
                z.set_if_neq(zichtbaar(!wand || (self.aan && !eigen_ledwand)));
            }
        }
        if let Ok((_, mut z)) = delen.get_mut(self.wortel) {
            z.set_if_neq(zichtbaar(self.aan));
        }
        let f = v.omhoog * v.inhoud * v.blijft;
        for (mat, kleur) in [
            (&self.led_materiaal, LinearRgba::new(f * LEDLICHT, f * LEDLICHT, f * LEDLICHT, f)),
            (&self.tekst_materiaal, LinearRgba::new(f, f, f, f)),
            (&self.schaduw, LinearRgba::new(0.0, 0.0, 0.0, 0.6 * v.omhoog * v.blijft)),
        ] {
            if materialen.get(mat).is_some_and(|m| m.base_color != Color::from(kleur))
                && let Some(mut m) = materialen.get_mut(mat)
            {
                m.base_color = kleur.into();
            }
        }
        if !self.aan {
            return;
        }
        if let Ok((mut t, mut z)) = delen.get_mut(self.glas) {
            let (plek, hoog) = (indeling.glas.plek(indeling.vloer), v.omhoog * v.blijft);
            // plat op het hout zou het als een lijntje blijven staan
            z.set_if_neq(zichtbaar(hoog > 0.01));
            t.set_if_neq(plek.with_scale(plek.scale * Vec3::new(1.0, hoog.max(0.01), 1.0)));
        }
        let nu = self.nu();
        let deel = |na: f32| if v.meteen { 1.0 } else { uitloop((v.tijd - na) / GROEI) * v.inhoud * v.blijft * v.omhoog };
        for ((s, plek), e) in self.opstelling.stukken.iter().zip(&nu).zip(&self.stukken) {
            if let Ok((mut t, mut z)) = delen.get_mut(*e) {
                let op = deel(s.na);
                z.set_if_neq(zichtbaar(op > 0.0));
                t.set_if_neq(s.op(*plek, op));
            }
        }
        for (s, e) in self.opstelling.stroken.iter().zip(&self.stroken) {
            let Ok((mut t, mut z)) = delen.get_mut(*e) else { continue };
            let (y, te_zien) = match s.staaf {
                None => (0.0, true),
                Some(i) => {
                    let (staaf, op) = (&self.opstelling.stukken[i], deel(self.opstelling.stukken[i].na));
                    let top = |t: &Transform, op: f32| t.translation.y + t.scale.y * op;
                    (top(&nu[i], op) - top(&staaf.plek, 1.0), op > 0.0)
                }
            };
            z.set_if_neq(zichtbaar(te_zien));
            t.set_if_neq(Transform::from_xyz(0.0, y, podium::TEKST_Z));
        }
    }
}

//! De Kaart: de tweede 3D-wereld naast de Zaal in Uitzendmodus Provinciale Staten (ADR 0005), met een verlichte vloer en
//! schaduw onder het land.
//!
//! De bovenvlakken zijn onverlicht en zonder toonweergave, zodat de partijkleuren precies zo in beeld komen als de Stijl
//! en de partijlijst ze geven. Zo gebruikt een uitgang de Kaart:
//!
//! 1. Laad één keer de [`Kaartmiddelen`], en maak per beeld een [`Kaart`] en een doek zo groot als het beeld.
//! 2. Geef elke nieuwe Stand aan [`Overvloei::volg`] (alleen de Ether) en [`Kaart::volg`].
//! 3. Roep elk beeld [`Kaart::stap`] aan, na de stap van de [`Beeldklok`](crate::klok::Beeldklok).
//! 4. Leg [`Kaart::teken`] in het [`Frame`] met [`Kaartuitvoer::zet_in`], onder de Graphics.
//!
//! # Het land voor een andere wereld
//!
//! Ook buiten de Kaart is het land te gebruiken, zoals op het AR-paneel. Dat is hetzelfde model, zodat het tijdens een
//! vlucht precies op dat van de Kaart uitkomt:
//!
//! ```ignore
//! let land = Land::laad(&mut renderer, &gpu)?; // één keer
//! let mut staat = Landstaat::default();
//! staat.plaats(paneel * land_op_paneel); // van de Kaart (km, y omhoog) naar de wereld van de camera
//! staat.provincie(p, boven, randkleur(boven, &stijl), boven);
//! staat.hoogte(p, groei, lift);
//! scene.draws.push(land.teken(&staat));
//! ```
//!
//! [`camera`] geeft de matrix waarmee de Kaart zelf tekent, en [`Wissel::sprong`] hoe ver de vlucht is. Vanaf
//! [`SPRONG_AAN`] tekent de Kaart haar eigen land.

mod bijschrift;
mod kleuren;
mod laag;
mod land;
mod overvloei;
mod studio;
mod vormen;
mod zetels;

#[cfg(test)]
mod proef;

use anyhow::Result;
use gedeeld::camera::Camerastand;
use glam::{Mat4, Quat, Vec2, Vec3, Vec4};
use heaven_gpu::Gpu;
use heaven_render::{Base, Canvas, Fill, Frame, ImageId, PassId, Rect, Renderer, Scene, Stroke};

use crate::layout2d::vel::Vel;
use crate::layout2d::{Beelden, Letterkast};
use studio::Studio;

pub use bijschrift::{Bijschriften, Label};
pub use kleuren::{eindkleur, lineair, randkleur};
pub use laag::{Kaart, Kaartmoment};
pub use land::{Land, Landstaat, gemeenten};
pub use overvloei::{Overvloei, SPRONG_AAN, Wissel};

/// Van 0 tot 1 met een zacht begin en eind.
fn vloei(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Dichterbij dan dit (in km) tekent de camera van de Kaart niets.
const DICHTBIJ: f32 = 5.0;

/// De camera van de Kaart als matrix voor een [`heaven_render::Scene`]. `verhouding` is breedte gedeeld door hoogte.
pub fn camera(stand: &Camerastand, verhouding: f32) -> Mat4 {
    let kijk = Mat4::from_rotation_translation(draai(stand), Vec3::from(stand.positie));
    // diepte 1 is het dichtst bij, en 0 oneindig ver
    let f = 1.0 / (stand.beeldhoek / 2.0).tan();
    let lens = Mat4::from_cols(f / verhouding * Vec4::X, f * Vec4::Y, -Vec4::W, DICHTBIJ * Vec4::Z);
    lens * kijk.inverse()
}

fn draai(stand: &Camerastand) -> Quat {
    Quat::from_rotation_y(stand.draai) * Quat::from_rotation_x(stand.helling)
}

/// Alles van de Kaart op de videokaart. Eén keer laden is genoeg voor alle beelden van een Renderer.
#[derive(Clone, Debug)]
pub struct Kaartmiddelen {
    pub land: Land,
    studio: Studio,
    waas: PassId,
}

impl Kaartmiddelen {
    /// De renderer moet de map `shaders` van deze crate kennen.
    pub fn laad(r: &mut Renderer, gpu: &Gpu) -> Result<Self> {
        Ok(Self { land: Land::laad(r, gpu)?, studio: Studio::laad(r, gpu)?, waas: r.pass(gpu, "kaart_waas.slang")? })
    }
}

/// De Kaart van één beeld, klaar voor een [`Frame`].
#[derive(Clone, Debug)]
pub struct Kaartuitvoer {
    /// Hoe dekkend de Kaart over de Zaal ligt. Bij 0 is er niets te tekenen.
    pub dekking: f32,
    pub scene: Scene,
    /// Alle tekst, in pixels van het beeld, al met zijn dekking.
    pub streken: Vec<Stroke>,
    /// Hoe onscherp de Kaart is, in pixels van het beeld.
    onscherp: f32,
    maat: [u32; 2],
    waas: PassId,
}

impl Kaart {
    /// Tekent de Kaart voor een beeld van `maat` pixels. `onscherp_px` komt uit
    /// [`Wereldbeeld`](crate::layout2d::Wereldbeeld): achter Zaal donker is ook de Kaart onscherp.
    pub fn teken(&self, m: &Kaartmiddelen, letters: &mut Letterkast, maat: [u32; 2], onscherp_px: f32) -> Kaartuitvoer {
        Kaartuitvoer {
            dekking: self.dekking,
            scene: self.scene(m, maat),
            streken: self.bijschriften(letters).op_maat(maat[0]),
            onscherp: onscherp_px * maat[0] as f32 / 1920.0,
            maat,
            waas: m.waas,
        }
    }

    /// De namen, de uitslagen en de legenda in dit beeld.
    pub fn bijschriften(&self, letters: &mut Letterkast) -> Bijschriften {
        let zonder_beelden = Beelden::new();
        let Some(g) = &self.gegevens else { return Bijschriften::default() };
        bijschrift::teken(&mut Vel::nieuw(letters, &zonder_beelden, None), self, g)
    }

    fn scene(&self, m: &Kaartmiddelen, maat: [u32; 2]) -> Scene {
        let Some(g) = self.gegevens.as_ref().filter(|_| self.dekking > 0.0) else { return Scene::default() };
        let stijl = &g.stijl.kaart;
        let verhouding = maat[0] as f32 / maat[1] as f32;
        let mut draws = vec![m.studio.zee(stijl, &self.camera, verhouding, self.uitzendtijd)];
        if !self.zonder_land {
            draws.push(m.studio.schaduw_op_zee());
            draws.push(m.land.teken(&self.landstaat(stijl)));
            let opgetild = self.lift.iter().enumerate().filter(|(_, lift)| **lift > 0.0);
            draws.extend(opgetild.map(|(i, lift)| m.studio.schaduw_op_land(i, *lift)));
        }
        Scene { camera: camera(&self.camera, verhouding), clear: lineair(stijl.zee).extend(1.0).into(), draws }
    }
}

impl Kaartuitvoer {
    /// Of dit beeld een doek nodig heeft: bij een overvloeier, en achter Zaal donker. Een doek kost 12 MB op 1080p; maak het
    /// bij het begin van de overvloeier en geef het daarna terug.
    pub fn vraagt_doek(&self) -> bool {
        self.dekking > 0.0 && (self.dekking < 1.0 || self.onscherp > 0.0)
    }

    /// Zet de Kaart in het beeld, over wat er al in `frame` staat. Vult zij het hele beeld, dan komt zij in de plaats van
    /// de Zaal. Vloeit zij over of is zij onscherp, dan gaat zij eerst naar `doek`: een eigen canvas van dit beeld, met
    /// dezelfde maat, waar in dit beeld verder niets op komt. Alleen dan is het nodig ([`Kaartuitvoer::vraagt_doek`]);
    /// ontbreekt het toch, dan staat de Kaart er meteen scherp en helemaal.
    pub fn zet_in(self, frame: &mut Frame, doek: Option<ImageId>) {
        let vraagt_doek = self.vraagt_doek();
        if self.dekking <= 0.0 {
            return;
        }
        if let Some(doek) = doek.filter(|_| vraagt_doek) {
            let rect = Rect::new(Vec2::ZERO, Vec2::new(self.maat[0] as f32, self.maat[1] as f32));
            // achter Zaal donker zijn ook de namen en de legenda onscherp
            let (erin, eroverheen) = if self.onscherp > 0.0 { (self.streken, Vec::new()) } else { (Vec::new(), self.streken) };
            frame.canvases.push(Canvas { image: doek, strokes: erin });
            frame.canvas_scenes.insert(doek, self.scene);
            if self.dekking >= 1.0 {
                // de Kaart ligt er helemaal overheen: de Zaal hoeft niet mee te rekenen
                frame.base = Base::Clear([0.0, 0.0, 0.0, 1.0]);
            }
            frame.words.push(if self.onscherp > 0.0 {
                let data = [self.onscherp, self.dekking];
                let images = [Some(doek), None, None, None];
                Stroke::Own { rect, pass: self.waas, data: bytemuck::cast_slice(&data).into(), images }
            } else {
                let fill =
                    Fill::Image { image: doek, part: Rect::new(Vec2::ZERO, Vec2::ONE), ink: [1.0, 1.0, 1.0, self.dekking] };
                Stroke::Card { rect, radii: [0.0; 4], fill, border: None }
            });
            frame.words.extend(eroverheen);
        } else {
            frame.base = Base::Unlit(self.scene);
            frame.words.extend(self.streken);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gedeeld::kaart::{self, DIKTE};

    #[test]
    fn de_camera_legt_elk_labelpunt_waar_de_server_het_verwacht() {
        for s in kaart::standpunten() {
            let m = camera(&s.stand, 16.0 / 9.0);
            for p in &kaart::indeling().provincies {
                let [x, z] = kaart::naar_kaart(p.labelpunt);
                let Some([nx, ny]) = s.stand.in_beeld([x, DIKTE, z]) else { continue };
                let hier = m.project_point3(Vec3::new(x, DIKTE, z));
                assert!((hier.x - nx).abs() < 1e-3 && (hier.y - ny).abs() < 1e-3, "{} {hier} {nx} {ny}", s.letter);
                assert!(hier.z > 0.0 && hier.z < 1.0);
            }
        }
    }
}

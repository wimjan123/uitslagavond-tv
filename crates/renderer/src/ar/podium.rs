//! Het Podiumbeeld: de Provincie ligt schuin op het hout en de Partijen komen als staven uit de
//! rand omhoog. Alles blijft onder het tafelblad, zodat je iedereen aan tafel ziet.
//!
//! De maten staan in `podium.json` in het Studiopakket. De Renderer leest dat bestand opnieuw zodra het
//! verandert, dus je kunt het verschuiven terwijl het in beeld staat.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use gedeeld::ar::PARTIJEN_OP_PANEEL;
use serde::Deserialize;

/// De tekst van de staven staat in twee kolommen onder de kop, met zoveel cellen onder elkaar.
const RIJEN: usize = PARTIJEN_OP_PANEEL.div_ceil(2);
/// Welk deel van de hoogte van het tekstbeeld de kop krijgt.
pub const KOP_DEEL: f32 = 0.2;

/// Hoeken in graden, maten in meter. Links en rechts gelden voor een camera die rechts van het midden
/// staat; van links gezien staat alles in spiegelbeeld.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Indeling {
    /// Hoe hoog het hout ligt.
    pub vloer: f32,
    pub land: Land,
    pub staven: Staven,
    pub kop: Kop,
    /// Hoe donker de schaduw op het hout is.
    pub schaduw: f32,
}

#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Land {
    /// Het midden van het bovenvlak.
    pub plek: [f32; 3],
    /// Hoe schuin het ligt: 0 is plat op het hout, 90 rechtop.
    pub kantel: f32,
    pub draai: f32,
    /// Hierbinnen past het land, langs het schuine vlak gemeten.
    pub breedte: f32,
    pub diepte: f32,
    /// Hoe licht de zijkant is, ten opzichte van de bovenkant.
    pub zij: f32,
}

#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Staven {
    /// Het midden van de boog waar ze op staan (x, z) en de straal.
    pub midden: [f32; 2],
    pub straal: f32,
    /// Waar op de boog ze staan, de grootste Partij eerst. 0 is recht naar voren, 90 rechts.
    pub hoeken: [f32; PARTIJEN_OP_PANEEL],
    pub breedte: f32,
    pub diepte: f32,
    /// Hoe steil het vlak met logo en zetels staat.
    pub kantel: f32,
    /// De hoogte van de grootste Partij; de andere zijn naar verhouding lager, tot `laagst`.
    pub hoogste: f32,
    pub laagst: f32,
    /// Hoe ver ze naar de camera draaien: 0 is met de boog mee, 1 recht naar de camera.
    pub naar_camera: f32,
    pub voor: f32,
    pub zij: f32,
}

#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Kop {
    /// Het midden van de regel met de naam.
    pub plek: [f32; 3],
    pub breedte: f32,
    /// 90 is rechtop.
    pub kantel: f32,
    pub draai: f32,
}

impl Default for Indeling {
    fn default() -> Self {
        Self { vloer: 0.151, land: Land::default(), staven: Staven::default(), kop: Kop::default(), schaduw: 0.6 }
    }
}

impl Default for Land {
    fn default() -> Self {
        Self { plek: [-0.8, 0.56, 1.36], kantel: 40.0, draai: 20.0, breedte: 1.3, diepte: 1.32, zij: 0.34 }
    }
}

impl Default for Staven {
    fn default() -> Self {
        Self {
            midden: [0.0, 0.0],
            straal: 1.97,
            hoeken: [68.0, 47.0, 34.0, 23.0, 12.0, 1.0],
            breedte: 0.335,
            diepte: 0.11,
            kantel: 57.0,
            hoogste: 0.72,
            laagst: 0.14,
            naar_camera: 0.85,
            voor: 0.5,
            zij: 0.3,
        }
    }
}

impl Default for Kop {
    fn default() -> Self {
        Self { plek: [0.25, 1.075, 0.846], breedte: 1.8, kantel: 90.0, draai: 0.0 }
    }
}

/// Houdt `podium.json` in de gaten.
#[derive(Default)]
pub struct Bestand {
    pad: PathBuf,
    van: Option<SystemTime>,
    wacht: f32,
    pub indeling: Indeling,
    /// Telt op bij elke andere indeling, zodat de delen opnieuw gebouwd worden.
    pub versie: u32,
}

impl Bestand {
    pub fn open(map: &Path) -> Self {
        let mut b = Self { pad: map.join("podium.json"), versie: 1, ..default() };
        b.ververs(1.0);
        b
    }

    /// Kijkt een paar keer per seconde of het bestand veranderd is. Een half opgeslagen bestand of een
    /// tikfout laat het beeld staan zoals het stond.
    pub fn ververs(&mut self, dt: f32) {
        self.wacht += dt;
        if self.wacht < 0.2 {
            return;
        }
        self.wacht = 0.0;
        let van = std::fs::metadata(&self.pad).and_then(|m| m.modified()).ok();
        if van == self.van {
            return;
        }
        self.van = van;
        let nieuw = match std::fs::read_to_string(&self.pad) {
            Ok(tekst) => serde_json::from_str(&tekst).map_err(|e| e.to_string()),
            Err(_) => Ok(Indeling::default()),
        };
        match nieuw {
            Ok(i) if i != self.indeling => {
                self.indeling = i;
                self.versie += 1;
            }
            Ok(_) => {}
            Err(e) => error!("{}: {e}", self.pad.display()),
        }
    }
}

impl Land {
    /// Het schuine vlak waar de bovenkant van het land in ligt; `kant` is -1 in spiegelbeeld.
    pub fn vlak(&self, kant: f32) -> Transform {
        let [x, y, z] = self.plek;
        Transform::from_xyz(x * kant, y, z).with_rotation(
            Quat::from_rotation_y((self.draai * kant).to_radians()) * Quat::from_rotation_x((self.kantel - 90.0).to_radians()),
        )
    }
}

impl Staven {
    /// De voet van staaf `i` van `aantal` op het hout, gedraaid naar de camera. Een paar Partijen staan in
    /// het midden van de boog.
    pub fn voet(&self, i: usize, aantal: usize, kant: f32, vloer: f32, camera: Vec3) -> Transform {
        let hoek = self.hoeken[(i + (PARTIJEN_OP_PANEEL - aantal) / 2).min(PARTIJEN_OP_PANEEL - 1)].to_radians();
        let plek = Vec3::new((self.midden[0] + self.straal * hoek.sin()) * kant, vloer, self.midden[1] + self.straal * hoek.cos());
        let kijk = (camera.x - plek.x).atan2(camera.z - plek.z);
        let boog = hoek * kant;
        Transform::from_translation(plek).with_rotation(Quat::from_rotation_y(boog + (kijk - boog) * self.naar_camera))
    }

    pub fn hoogte(&self, getal: u16, meeste: u16) -> f32 {
        (self.hoogste * f32::from(getal) / f32::from(meeste.max(1))).max(self.laagst)
    }

    fn helling(&self) -> f32 {
        self.diepte * self.kantel.to_radians().tan() / 2.0
    }

    /// Een staaf met een schuine bovenkant. Het midden daarvan is 0 en hij loopt `lang` naar beneden: het
    /// hout dekt af wat eronder zit.
    pub fn romp(&self, lang: f32) -> Mesh {
        let (b, d, h) = (self.breedte / 2.0, self.diepte / 2.0, self.helling());
        let hoeken = [[-b, -h, d], [b, -h, d], [b, h, -d], [-b, h, -d]];
        let mut m = Vormer::default();
        m.vlak(hoeken, [1.0; 4]);
        for (i, licht) in [(0, self.voor), (1, self.zij), (3, self.zij)] {
            let (p, q) = (hoeken[i], hoeken[(i + 1) % 4]);
            // naar het hout toe wordt hij donkerder
            m.vlak([[p[0], -lang, p[2]], [q[0], -lang, q[2]], q, p], [licht * 0.25, licht * 0.25, licht, licht]);
        }
        m.mesh()
    }

    /// Het vlak met logo en zetels van staaf `i`, net boven de bovenkant. Het past zonder uitrekken;
    /// `verhouding` is hoogte door breedte van het hele tekstbeeld.
    pub fn label(&self, i: usize, verhouding: f32) -> Mesh {
        let [links, boven, rechts, onder] = cel(i);
        let vorm = verhouding * (onder - boven) / (rechts - links);
        let schuin = self.diepte / self.kantel.to_radians().cos();
        let breed = self.breedte.min(schuin / vorm);
        let (b, langs) = (breed / 2.0, breed * vorm / schuin);
        let (d, h) = (self.diepte / 2.0, self.helling());
        let op = Vec3::new(0.0, d, h).normalize() * 0.002;
        let punt = |x: f32, s: f32| [x, h * langs * s + op.y, -d * langs * s + op.z];
        stuk([punt(-b, -1.0), punt(b, -1.0), punt(b, 1.0), punt(-b, 1.0)], cel(i))
    }
}

/// Waar de tekst van staaf `i` in het tekstbeeld staat: links, boven, rechts en onder, van 0 tot 1.
pub fn cel(i: usize) -> [f32; 4] {
    let hoog = (1.0 - KOP_DEEL) / RIJEN as f32;
    let (x, y) = ((i % 2) as f32 * 0.5, KOP_DEEL + (i / 2) as f32 * hoog);
    [x, y, x + 0.5, y + hoog]
}

impl Kop {
    pub fn plek(&self, kant: f32) -> Transform {
        let [x, y, z] = self.plek;
        Transform::from_xyz(x * kant, y, z).with_rotation(
            Quat::from_rotation_y((self.draai * kant).to_radians()) * Quat::from_rotation_x((self.kantel - 90.0).to_radians()),
        )
    }

    /// `verhouding` is hoogte door breedte van het hele tekstbeeld.
    pub fn mesh(&self, verhouding: f32) -> Mesh {
        let (b, h) = (self.breedte / 2.0, self.breedte * verhouding * KOP_DEEL / 2.0);
        stuk([[-b, -h, 0.0], [b, -h, 0.0], [b, h, 0.0], [-b, h, 0.0]], [0.0, 0.0, 1.0, KOP_DEEL])
    }
}

/// Een vlak met een stuk van een beeld erop, vanaf linksonder tegen de klok in.
fn stuk(p: [[f32; 3]; 4], [links, boven, rechts, onder]: [f32; 4]) -> Mesh {
    let mut m = Vormer::default();
    m.vlak(p, [1.0; 4]);
    m.mesh().with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[links, onder], [rechts, onder], [rechts, boven], [links, boven]])
}

/// Een kubus van 0 tot 1 met vaste schaduw, zodat een blok zonder lampen toch diepte heeft.
pub fn kubus() -> Mesh {
    let mut m = Vormer::default();
    m.vlak([[0.0, 0.0, 1.0], [1.0, 0.0, 1.0], [1.0, 1.0, 1.0], [0.0, 1.0, 1.0]], [0.94, 0.94, 1.0, 1.0]);
    m.vlak([[0.0, 1.0, 1.0], [1.0, 1.0, 1.0], [1.0, 1.0, 0.0], [0.0, 1.0, 0.0]], [0.8; 4]);
    m.vlak([[1.0, 0.0, 1.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0], [1.0, 1.0, 1.0]], [0.52; 4]);
    m.vlak([[0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 1.0], [0.0, 1.0, 0.0]], [0.52; 4]);
    m.vlak([[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 0.0, 1.0], [0.0, 0.0, 1.0]], [0.35; 4]);
    m.mesh()
}

#[derive(Default)]
struct Vormer {
    plek: Vec<[f32; 3]>,
    licht: Vec<[f32; 4]>,
    index: Vec<u32>,
}

impl Vormer {
    fn vlak(&mut self, p: [[f32; 3]; 4], licht: [f32; 4]) {
        let n = self.plek.len() as u32;
        self.plek.extend(p);
        self.licht.extend(licht.map(|l| [l, l, l, 1.0]));
        self.index.extend([n, n + 1, n + 2, n, n + 2, n + 3]);
    }

    fn mesh(self) -> Mesh {
        let normaal = vec![[0.0, 1.0, 0.0]; self.plek.len()];
        let uv = vec![[0.0, 0.0]; self.plek.len()];
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.plek)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normaal)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.licht)
            .with_inserted_indices(Indices::U32(self.index))
    }
}

/// Het land op een schuin vlak met rechte wanden: de dikte loopt langs `op` (in de ruimte van het vlak) in
/// plaats van loodrecht op het vlak. Dat is een afschuiving, en die past niet in één [`Transform`]: hij komt
/// terug als twee knopen in elkaar. `schaal` is die van de Kaart in het vlak, `dik` die van haar dikte.
pub fn schuin(op: Vec3, schaal: f32, dik: f32) -> (Transform, Transform) {
    // de y en z van de Kaart (dikte en zuid) naar de y en z van het vlak, ontbonden in draaien, rekken, draaien
    let [a, b, c, d] = [op.y * dik, -schaal, op.z * dik, 0.0];
    let (e, f, g, h) = ((a + d) / 2.0, (a - d) / 2.0, (c + b) / 2.0, (c - b) / 2.0);
    let (q, r) = (e.hypot(h), f.hypot(g));
    let (een, twee) = (g.atan2(f), h.atan2(e));
    (
        Transform::from_rotation(Quat::from_rotation_x((twee + een) / 2.0)).with_scale(Vec3::new(schaal, q + r, q - r)),
        Transform::from_rotation(Quat::from_rotation_x((twee - een) / 2.0)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn het_schuine_land_heeft_rechte_wanden_en_houdt_zijn_vorm() {
        let vlak = Land::default().vlak(1.0);
        let op = vlak.rotation.inverse() * Vec3::Y;
        let (buiten, binnen) = schuin(op, 0.004, 0.15);
        let naar = |p: Vec3| vlak.rotation * buiten.transform_point(binnen.transform_point(p));
        // dikte loopt recht omhoog
        assert!(naar(Vec3::Y).distance(Vec3::Y * 0.15) < 1e-5, "{}", naar(Vec3::Y));
        // in het vlak blijft de Kaart even groot, met het zuiden naar voren en omlaag
        assert!((naar(Vec3::X).length() - 0.004).abs() < 1e-6);
        let zuid = naar(Vec3::Z);
        assert!((zuid.length() - 0.004).abs() < 1e-6 && zuid.z > 0.0 && zuid.y < 0.0, "{zuid}");
        // recht op het vlak is het gewoon een kwartslag, zoals op het glazen paneel
        let (buiten, binnen) = schuin(Vec3::Z, 0.004, 0.004);
        for p in [Vec3::X, Vec3::Y, Vec3::Z] {
            let kwart = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2) * p * 0.004;
            assert!(buiten.transform_point(binnen.transform_point(p)).distance(kwart) < 1e-6);
        }
    }

    #[test]
    fn niets_op_het_podium_komt_boven_het_tafelblad() {
        let i = Indeling::default();
        let tafel = 1.25;
        let boven = i.land.vlak(1.0).transform_point(Vec3::Y * i.land.diepte / 2.0).y;
        assert!(boven < tafel, "het land tot {boven}");
        assert!(i.vloer + i.staven.hoogte(20, 20) + i.staven.helling() < tafel);
        assert!(i.staven.hoogte(10, 20) * 2.0 == i.staven.hoogte(20, 20), "de helft van de zetels is half zo hoog");
    }

    #[test]
    fn een_tikfout_in_het_bestand_laat_de_graphic_staan() {
        let map = tempfile::tempdir().unwrap();
        let schrijf = |t: &str, s: u64| {
            let pad = map.path().join("podium.json");
            std::fs::write(&pad, t).unwrap();
            std::fs::File::options().write(true).open(pad).unwrap().set_modified(SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(s)).unwrap();
        };
        schrijf(r#"{"staven": {"hoogste": 0.5}}"#, 1);
        let mut b = Bestand::open(map.path());
        assert_eq!((b.indeling.staven.hoogste, b.indeling.staven.breedte), (0.5, Staven::default().breedte));
        let versie = b.versie;
        schrijf(r#"{"staven": {"hoogste": 0.7"#, 2);
        b.ververs(1.0);
        assert_eq!((b.indeling.staven.hoogste, b.versie), (0.5, versie));
        schrijf(r#"{"staven": {"hoogste": 0.7}}"#, 3);
        b.ververs(1.0);
        assert_eq!((b.indeling.staven.hoogste, b.versie), (0.7, versie + 1));
    }
}

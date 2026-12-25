//! Het Podiumbeeld: de voorkant van de tafel is een scherm met de kop en het land, en ervoor staan de Partijen als
//! staven in één rij op het podium. Alles blijft onder het tafelblad, zodat je iedereen aan tafel ziet.
//!
//! De maten staan in `podium.json` in het Studiopakket. De Renderer leest dat bestand opnieuw zodra het
//! verandert, dus je kunt het verschuiven terwijl het in beeld staat.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use gedeeld::ar::{Arbeeld, PARTIJEN_OP_PANEEL, Paneeltekst, STAVEN_OP_PODIUM};

/// De cel van het tekstbeeld met het getal van de Meerderheid, na die van de staven.
pub const GRENSCEL: usize = STAVEN_OP_PODIUM;
use serde::Deserialize;

/// De tekst van de staven staat in drie kolommen onder de kop, met zoveel cellen onder elkaar.
const KOLOMMEN: usize = 3;
const RIJEN: usize = 4;
/// Welk deel van de hoogte van het tekstbeeld de kop krijgt.
pub const KOP_DEEL: f32 = 0.2;

/// Maten in meter, hoeken in graden. Alles staat recht voor de tafel, om haar midden: de voorkant van de tafel is
/// een scherm met de kop en het land, en op het podium ervoor staat één rij staven, zo breed als dat scherm.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Indeling {
    /// Hoe hoog het hout ligt.
    pub vloer: f32,
    pub scherm: Scherm,
    pub staven: Staven,
    /// Hoe donker de schaduw op het hout is.
    pub schaduw: f32,
}

#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Scherm {
    /// Het midden van het scherm, net voor de tafel.
    pub plek: [f32; 3],
    pub breedte: f32,
    pub hoogte: f32,
    /// De hoogte van de strook met de kop, bovenaan.
    pub kop: f32,
    /// Zoveel blijft er onderaan vrij: daar staan de staven voor.
    pub onder: f32,
}

#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Staven {
    /// Hoe ver de rij naar voren staat.
    pub z: f32,
    /// Ruimte tussen twee staven, en hoe breed één staaf hooguit is.
    pub tussen: f32,
    pub breedte: f32,
    pub diepte: f32,
    /// Hoe steil het vlak met logo en zetels staat.
    pub kantel: f32,
    /// De hoogte van de grootste Partij; de andere zijn naar verhouding lager, tot `laagst`.
    pub hoogste: f32,
    pub laagst: f32,
    /// De hoogte van de grootste als er niets op het scherm staat (de Eerste Kamer in staven).
    pub alleen: f32,
    pub voor: f32,
    pub zij: f32,
}

impl Default for Indeling {
    fn default() -> Self {
        Self { vloer: 0.151, scherm: Scherm::default(), staven: Staven::default(), schaduw: 0.6 }
    }
}

impl Default for Scherm {
    fn default() -> Self {
        Self { plek: [-0.02, 0.665, 0.85], breedte: 2.3, hoogte: 1.02, kop: 0.21, onder: 0.17 }
    }
}

impl Default for Staven {
    fn default() -> Self {
        Self { z: 1.72, tussen: 0.03, breedte: 0.42, diepte: 0.13, kantel: 57.0, hoogste: 0.32, laagst: 0.12, alleen: 0.8, voor: 0.5, zij: 0.3 }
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

/// Eén staaf: de regel die hij toont, zijn midden opzij, zijn breedte en zijn hoogte.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Staafplek {
    pub regel: usize,
    pub x: f32,
    pub breedte: f32,
    pub hoogte: f32,
}

impl Scherm {
    /// Het vlak onder de kop: links, onder, breed en hoog, in de studio.
    fn vak(&self) -> [f32; 4] {
        let [x, y, _] = self.plek;
        [x - self.breedte / 2.0, y - self.hoogte / 2.0 + self.onder, self.breedte, self.hoogte - self.kop - self.onder]
    }

    /// Waar het land en de blokken om heen staan: het midden van het vlak onder de kop.
    pub fn midden(&self) -> Transform {
        let [x, y, b, h] = self.vak();
        Transform::from_xyz(x + b / 2.0, y + h / 2.0, self.plek[2])
    }

    /// Hoe breed en hoog het land en de blokken mogen zijn.
    pub fn ruimte(&self) -> Vec2 {
        let [_, _, b, h] = self.vak();
        Vec2::new(b * 0.92, h * 0.94)
    }

    /// De kop: het midden van zijn strook. `verhouding` is hoogte door breedte van het hele tekstbeeld.
    pub fn kop(&self, verhouding: f32) -> (Transform, Mesh) {
        let [x, y, z] = self.plek;
        // zo breed dat de strook van het tekstbeeld precies in die van het scherm past, met wat overlap
        let h = self.kop * 1.9;
        let b = h / (verhouding * KOP_DEEL);
        (
            Transform::from_xyz(x, y + (self.hoogte - self.kop) / 2.0, z + 0.006),
            stuk([[-b / 2.0, -h / 2.0, 0.0], [b / 2.0, -h / 2.0, 0.0], [b / 2.0, h / 2.0, 0.0], [-b / 2.0, h / 2.0, 0.0]], [0.0, 0.0, 1.0, KOP_DEEL]),
        )
    }

    /// Het scherm zelf en de vier latten eromheen, als kubus van 0 tot 1.
    pub fn delen(&self) -> [Transform; 5] {
        let [x, y, z] = self.plek;
        let (b, h, d) = (self.breedte, self.hoogte, 0.012);
        let hoek = Vec3::new(x - b / 2.0, y - h / 2.0, z - 0.012);
        let deel = |dx: f32, dy: f32, b: f32, h: f32, diep: f32| {
            Transform::from_translation(hoek + Vec3::new(dx, dy, 0.0)).with_scale(Vec3::new(b, h, diep))
        };
        [deel(0.0, 0.0, b, h, d), deel(0.0, h, b, d, 0.02), deel(0.0, -d, b, d, 0.02), deel(-d, -d, d, h + 2.0 * d, 0.02), deel(b, -d, d, h + 2.0 * d, 0.02)]
    }
}

impl Staven {
    /// Waar de staven bij dit beeld staan: naast elkaar om het midden van de tafel, de grootste links.
    pub fn plekken(&self, ar: &Arbeeld, tekst: &Paneeltekst, scherm: &Scherm) -> Vec<Staafplek> {
        let hooguit = if *ar == Arbeeld::EersteKamerStaven { STAVEN_OP_PODIUM } else { PARTIJEN_OP_PANEEL };
        let regels: Vec<_> = tekst.regels.iter().enumerate().filter(|(_, r)| r.partij.sleutel != gedeeld::cijfers::OVERIG).take(hooguit).collect();
        if regels.is_empty() {
            return Vec::new();
        }
        let meeste = regels.iter().map(|(_, r)| r.getal).max().unwrap_or(1).max(1);
        // bij winst en verlies zegt de hoogte niets: een verliezer hoort niet boven een winnaar uit te steken
        let gelijk = matches!(ar, Arbeeld::ProvincieVerschil { .. } | Arbeeld::Partijverschil { .. });
        let hoogste = if *ar == Arbeeld::EersteKamerStaven { self.alleen } else { self.hoogste };
        let stap = ((scherm.breedte + self.tussen) / regels.len() as f32).min(self.breedte + self.tussen);
        let links = scherm.plek[0] - stap * (regels.len() - 1) as f32 / 2.0;
        regels
            .into_iter()
            .enumerate()
            .map(|(i, (regel, r))| Staafplek {
                regel,
                x: links + i as f32 * stap,
                breedte: stap - self.tussen,
                hoogte: if gelijk { hoogste * 0.6 } else { (hoogste * f32::from(r.getal) / f32::from(meeste)).max(self.laagst) },
            })
            .collect()
    }

    /// Hoeveel kleiner een maat op de rij is dan op het scherm, om in beeld even groot te zijn.
    pub fn verkort(&self, scherm: &Scherm, camera: Vec3) -> f32 {
        ((camera.z - self.z) / (camera.z - scherm.plek[2]).max(0.1)).clamp(0.3, 1.0)
    }

    /// De voet van een staaf op het hout, recht naar voren zoals de tafel. De plekken zijn die op het scherm; de rij
    /// schuift zo dat hij er vanaf deze camera precies onder staat, ook als die van opzij kijkt.
    pub fn voet(&self, staaf: &Staafplek, vloer: f32, scherm: &Scherm, camera: Vec3) -> Transform {
        Transform::from_xyz(camera.x + (staaf.x - camera.x) * self.verkort(scherm, camera), vloer, self.z)
    }

    fn helling(&self) -> f32 {
        self.diepte * self.kantel.to_radians().tan() / 2.0
    }

    /// Een staaf met een schuine bovenkant. Het midden daarvan is 0 en hij loopt `lang` naar beneden: het
    /// hout dekt af wat eronder zit.
    pub fn romp(&self, breedte: f32, lang: f32) -> Mesh {
        let (b, d, h) = (breedte / 2.0, self.diepte / 2.0, self.helling());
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
    pub fn label(&self, breedte: f32, i: usize, verhouding: f32) -> Mesh {
        let [links, boven, rechts, onder] = cel(i);
        let vorm = verhouding * (onder - boven) / (rechts - links);
        let schuin = self.diepte / self.kantel.to_radians().cos();
        let breed = breedte.min(schuin / vorm);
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
    let breed = 1.0 / KOLOMMEN as f32;
    let (x, y) = ((i % KOLOMMEN) as f32 * breed, KOP_DEEL + (i / KOLOMMEN) as f32 * hoog);
    [x, y, x + breed, y + hoog]
}

/// Het getal boven de streep van de Meerderheid, `h` meter hoog.
pub fn grens(h: f32, verhouding: f32) -> Mesh {
    let [links, boven, rechts, onder] = cel(GRENSCEL);
    let b = h * (rechts - links) / ((onder - boven) * verhouding);
    stuk([[-b / 2.0, 0.0, 0.0], [b / 2.0, 0.0, 0.0], [b / 2.0, h, 0.0], [-b / 2.0, h, 0.0]], cel(GRENSCEL))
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

#[cfg(test)]
mod tests {
    use super::*;

    fn tekst(maten: &[u16]) -> Paneeltekst {
        let regels = maten.iter().map(|&n| gedeeld::ar::Paneelregel { partij: Default::default(), getal: n, tekst: n.to_string() }).collect();
        Paneeltekst { regels, ..Default::default() }
    }

    #[test]
    fn niets_op_het_podium_komt_boven_het_tafelblad() {
        let i = Indeling::default();
        let tafel = 1.25;
        assert!(i.scherm.plek[1] + i.scherm.hoogte / 2.0 + 0.012 < tafel);
        for ar in [Arbeeld::Nederland, Arbeeld::EersteKamerStaven] {
            for p in i.staven.plekken(&ar, &tekst(&[20, 10, 1]), &i.scherm) {
                assert!(i.vloer + p.hoogte + i.staven.helling() < tafel);
            }
        }
    }

    #[test]
    fn alles_staat_om_het_midden_van_de_tafel_en_is_niet_breder_dan_het_scherm() {
        let i = Indeling::default();
        let (links, rechts) = (i.scherm.plek[0] - i.scherm.breedte / 2.0, i.scherm.plek[0] + i.scherm.breedte / 2.0);
        for n in 1..=STAVEN_OP_PODIUM {
            let p = i.staven.plekken(&Arbeeld::EersteKamerStaven, &tekst(&vec![5; n]), &i.scherm);
            assert_eq!(p.len(), n);
            let midden = (p[0].x + p[n - 1].x) / 2.0;
            assert!((midden - i.scherm.plek[0]).abs() < 1e-5, "{n}: {midden}");
            assert!(p[0].x - p[0].breedte / 2.0 >= links - 1e-4 && p[n - 1].x + p[n - 1].breedte / 2.0 <= rechts + 1e-4, "{n}");
        }
        assert!((i.scherm.midden().translation.x - i.scherm.plek[0]).abs() < 1e-6);
    }

    #[test]
    fn de_rij_staat_in_beeld_recht_onder_het_scherm_ook_van_opzij() {
        let i = Indeling::default();
        for camera in [Vec3::new(1.364, 1.565, 5.45), Vec3::new(-1.058, 1.496, 4.3)] {
            let op_scherm = |p: Vec3| camera.x + (p.x - camera.x) * (camera.z - i.scherm.plek[2]) / (camera.z - p.z);
            let rij = i.staven.plekken(&Arbeeld::Nederland, &tekst(&[9, 8, 7, 6, 5, 4]), &i.scherm);
            for s in &rij {
                let p = i.staven.voet(s, i.vloer, &i.scherm, camera).translation;
                assert!((op_scherm(p) - s.x).abs() < 1e-4);
            }
        }
    }

    #[test]
    fn de_staven_laten_het_land_op_het_scherm_vrij() {
        let i = Indeling::default();
        // gezien vanaf de laagste podiumcamera van het Studiopakket
        let (oog_y, oog_z) = (1.496, 4.3);
        let top = i.vloer + i.staven.hoogste + i.staven.helling();
        let op_scherm = oog_y - (oog_y - top) * (oog_z - i.scherm.plek[2]) / (oog_z - i.staven.z);
        assert!(op_scherm < i.scherm.vak()[1] + 0.02, "de staaf komt tot {op_scherm}, het land begint op {}", i.scherm.vak()[1]);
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

//! Het land als één vorm. Elk punt weet bij welk vlak het hoort, en een [`Landstaat`] geeft elk vlak zijn kleur en elke
//! Provincie haar hoogte. Een andere kleur is zo alleen een andere tabel: er valt niets te splitsen of samen te voegen.

use std::collections::HashMap;
use std::sync::OnceLock;

use anyhow::Result;
use gedeeld::kaart::{DIKTE, KAARTBESTAND};
use gedeeld::onderdeel::Onderdeel;
use glam::{Mat4, Vec3};
use heaven_gpu::Gpu;
use heaven_render::{MeshId, Renderer, ShaderId, Unlit};
use serde::Deserialize;

use super::vormen::{self, Soort, Vorm};

/// De buurlanden staan in de tabel na de twaalf Provincies.
const BUREN: usize = 12;
/// Voor de hoogten in de tabel staat de plaats van het land.
const HOOGTEN: usize = 4;
const KLEUREN: usize = HOOGTEN + BUREN + 1;
/// De groeven liggen net boven het bovenvlak.
const GROEF_HOOGTE: f32 = 0.04;

/// Eén hoekpunt, zoals `Punt` in `kaart_land.slang`.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
struct Punt {
    plek: [f32; 3],
    licht: f32,
    vlak: u32,
}

/// Alle gemeenten met hun Provincie, in de volgorde van de tabel.
pub fn gemeenten() -> &'static [(String, Onderdeel)] {
    static GEMEENTEN: OnceLock<Vec<(String, Onderdeel)>> = OnceLock::new();
    GEMEENTEN.get_or_init(|| {
        // alleen wat hier nodig is: de veelhoeken zijn 7,5 MB
        #[derive(Deserialize)]
        struct Bestand {
            gemeenten: Vec<Gemeente>,
        }
        #[derive(Deserialize)]
        struct Gemeente {
            code: String,
            provincie: Onderdeel,
        }
        let b: Bestand = serde_json::from_str(KAARTBESTAND).expect("ingebouwd kaartbestand");
        b.gemeenten.into_iter().map(|g| (g.code, g.provincie)).collect()
    })
}

/// De plek van een Provincie in [`Onderdeel::PROVINCIES`]; `None` voor een ander Onderdeel.
pub(super) fn rang(provincie: Onderdeel) -> Option<usize> {
    Onderdeel::PROVINCIES.iter().position(|p| *p == provincie)
}

/// Waar de rand, de zijwand of de groeven van een gebied in de tabel staan (het bovenvlak van de buurlanden op de plek
/// van hun zijwand, want die hebben ze niet).
fn deelvlak(gebied: usize, soort: Soort) -> usize {
    gemeenten().len()
        + gebied * 3
        + match soort {
            Soort::Rand => 0,
            Soort::Zij | Soort::Boven => 1,
            Soort::Groeven => 2,
        }
}

/// Waar het land staat, hoe hoog elke Provincie is en welke kleur elk vlak heeft. Alle kleuren zijn lineair licht.
///
/// Een nieuwe staat ligt op de Kaart zelf (in km, zoals [`gedeeld::kaart::naar_kaart`], met y omhoog), met alle
/// Provincies zwart en zichtbaar, en zonder groeven of buurlanden.
#[derive(Clone, Debug, PartialEq)]
pub struct Landstaat {
    /// Precies wat de shader leest: vier kolommen, dertien hoogten, dan de kleuren.
    tabel: Vec<[f32; 4]>,
}

impl Default for Landstaat {
    fn default() -> Self {
        let zwart = Vec3::ZERO;
        let mut s = Self { tabel: vec![[0.0; 4]; KLEUREN + deelvlak(BUREN + 1, Soort::Rand)] };
        s.plaats(Mat4::IDENTITY);
        for p in Onderdeel::PROVINCIES {
            s.hoogte(p, 1.0, 0.0);
            s.provincie(p, zwart, zwart, zwart);
        }
        s
    }
}

impl Landstaat {
    /// Van de Kaart naar de wereld van de camera die het land tekent.
    pub fn plaats(&mut self, plaats: Mat4) {
        self.tabel[..HOOGTEN].copy_from_slice(&plaats.to_cols_array_2d());
    }

    /// Hoe hoog een Provincie is (1 is haar gewone dikte) en hoeveel km zij boven de vloer staat.
    pub fn hoogte(&mut self, provincie: Onderdeel, schaal: f32, lift: f32) {
        if let Some(p) = rang(provincie) {
            self.tabel[HOOGTEN + p] = [schaal, lift, 1.0, 0.0];
        }
    }

    /// Haalt een Provincie uit beeld, tot de volgende [`Landstaat::hoogte`].
    pub fn verberg(&mut self, provincie: Onderdeel) {
        if let Some(p) = rang(provincie) {
            self.tabel[HOOGTEN + p][2] = 0.0;
        }
    }

    /// De kleur van een hele Provincie: al haar gemeenten, haar schuine rand en haar zijwand.
    pub fn provincie(&mut self, provincie: Onderdeel, boven: Vec3, rand: Vec3, zij: Vec3) {
        let Some(p) = rang(provincie) else { return };
        for (i, (_, van)) in gemeenten().iter().enumerate() {
            if *van == provincie {
                self.gemeente(i, boven);
            }
        }
        self.zet(deelvlak(p, Soort::Rand), rand, 1.0);
        self.zet(deelvlak(p, Soort::Zij), zij, 1.0);
    }

    /// De kleur van één gemeente, op haar plek in [`gemeenten`].
    pub fn gemeente(&mut self, index: usize, kleur: Vec3) {
        assert!(index < gemeenten().len(), "geen gemeente {index}");
        self.zet(index, kleur, 1.0);
    }

    /// De gemeentegrenzen in een Provincie, met hun dekking.
    pub fn groeven(&mut self, provincie: Onderdeel, kleur: Vec3, dekking: f32) {
        if let Some(p) = rang(provincie) {
            self.zet(deelvlak(p, Soort::Groeven), kleur, dekking);
        }
    }

    /// De buurlanden, met hun dekking en hoeveel km ze hoger staan dan een Provincie.
    pub fn buren(&mut self, boven: Vec3, rand: Vec3, dekking: f32, lift: f32) {
        self.tabel[HOOGTEN + BUREN] = [1.0, lift, 1.0, 0.0];
        self.zet(deelvlak(BUREN, Soort::Boven), boven, dekking);
        self.zet(deelvlak(BUREN, Soort::Rand), rand, dekking);
    }

    fn zet(&mut self, vlak: usize, kleur: Vec3, dekking: f32) {
        self.tabel[KLEUREN + vlak] = kleur.extend(dekking).to_array();
    }

    #[cfg(test)]
    pub(super) fn kleur_van_gemeente(&self, code: &str) -> Vec3 {
        let i = gemeenten().iter().position(|(c, _)| c == code).expect("gemeente");
        Vec3::from_slice(&self.tabel[KLEUREN + i])
    }

    #[cfg(test)]
    pub(super) fn dekking_van(&self, gebied: usize, soort: Soort) -> f32 {
        self.tabel[KLEUREN + deelvlak(gebied, soort)][3]
    }

    #[cfg(test)]
    pub(super) fn lift_van(&self, provincie: Onderdeel) -> f32 {
        self.tabel[HOOGTEN + rang(provincie).unwrap()][1]
    }
}

/// Het land op de videokaart. Eén keer laden is genoeg voor alle beelden; elk beeld heeft zijn eigen [`Landstaat`].
#[derive(Clone, Copy, Debug)]
pub struct Land {
    vorm: MeshId,
    shader: ShaderId,
}

impl Land {
    pub fn laad(r: &mut Renderer, gpu: &Gpu) -> Result<Self> {
        let (punten, driehoeken) = vorm();
        Ok(Self { vorm: r.mesh(gpu, &punten, &driehoeken)?, shader: r.shader(gpu, "kaart_land.slang")? })
    }

    /// Het land in deze staat, voor in een [`heaven_render::Scene`]. Buurlanden en groeven zijn doorzichtig: zet wat
    /// erachter ligt er in de lijst vóór.
    pub fn teken(&self, staat: &Landstaat) -> Unlit {
        let data = bytemuck::cast_slice(&staat.tabel).into();
        Unlit { shader: self.shader, mesh: Some(self.vorm), data, images: [None; 4] }
    }
}

/// Het vaste studiolicht, van linksboven. Het bovenvlak blijft precies in de partijkleur; de rand
/// vangt het licht en de zijwand loopt naar de voet donker weg.
fn licht(soort: Soort, y: f32, n: Vec3) -> f32 {
    let sleutel = n.dot(Vec3::new(-0.42, 0.80, -0.43)).max(0.0);
    match soort {
        Soort::Boven | Soort::Groeven => 1.0,
        // met een smalle glans waar de rand het licht recht vangt
        Soort::Rand => 0.66 + 0.34 * sleutel + 0.45 * sleutel.powi(14),
        Soort::Zij => (0.36 + 0.34 * sleutel - 0.08 * n.x) * (0.34 + 0.66 * (y / DIKTE).clamp(0.0, 1.0)),
    }
}

/// Alle vormen achter elkaar: eerst de buurlanden en dan het land, met wat doorzichtig op het land ligt als laatste.
fn vorm() -> (Vec<Punt>, Vec<u32>) {
    let gemeente: HashMap<&str, usize> = gemeenten().iter().enumerate().map(|(i, (code, _))| (code.as_str(), i)).collect();
    let provincie: HashMap<String, usize> =
        Onderdeel::PROVINCIES.iter().enumerate().map(|(i, p)| (format!("{p:?}"), i)).collect();
    let plek = |v: &Vorm| -> Option<(usize, usize)> {
        if let Some(&i) = gemeente.get(v.naam.as_str()) {
            return Some((i, rang(gemeenten()[i].1)?));
        }
        let gebied = if v.naam == "BUREN" { BUREN } else { *provincie.get(&v.naam)? };
        // van de buurlanden is alleen het bovenvlak met zijn rand te zien
        let doet_mee = gebied != BUREN || matches!(v.soort, Soort::Boven | Soort::Rand);
        doet_mee.then(|| (deelvlak(gebied, v.soort), gebied))
    };
    let mut delen: Vec<_> = vormen::lees().into_iter().filter_map(|v| Some((plek(&v)?, v))).collect();
    delen.sort_by_key(|((vlak, gebied), v)| (*gebied != BUREN, v.soort == Soort::Groeven, *vlak));
    let (mut punten, mut driehoeken) = (Vec::new(), Vec::new());
    for ((vlak, gebied), v) in delen {
        let zij = u32::from(v.soort == Soort::Zij);
        let kenmerk = vlak as u32 | (gebied as u32) << 16 | zij << 24;
        let omhoog = if v.soort == Soort::Groeven { GROEF_HOOGTE } else { 0.0 };
        let begin = punten.len() as u32;
        punten.extend(v.punten.iter().zip(&v.normalen).map(|(&[x, y, z], n)| Punt {
            plek: [x, y + omhoog, z],
            licht: licht(v.soort, y, Vec3::from(*n)),
            vlak: kenmerk,
        }));
        driehoeken.extend(v.driehoeken.iter().map(|i| begin + i));
    }
    (punten, driehoeken)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn elk_vlak_van_het_land_heeft_een_eigen_plek_in_de_tabel() {
        assert_eq!(gemeenten().len(), 341);
        let (punten, driehoeken) = vorm();
        let staat = Landstaat::default();
        let vlakken: std::collections::BTreeSet<_> = punten.iter().map(|p| p.vlak & 0xffff).collect();
        // elke gemeente, per Provincie drie delen, en twee van de buurlanden
        assert_eq!(vlakken.len(), 341 + 12 * 3 + 2);
        assert!(KLEUREN + *vlakken.last().unwrap() as usize <= staat.tabel.len());
        assert!(punten.iter().all(|p| p.vlak >> 16 & 0xff <= BUREN as u32));
        println!("{} punten, {} driehoeken", punten.len(), driehoeken.len() / 3);
        // het bovenvlak staat op 1: de partijkleur komt er precies uit
        assert!(punten.iter().filter(|p| p.vlak & 0xffff < 341).all(|p| p.licht == 1.0));
        // één driehoek hoort bij één vlak
        assert!(
            driehoeken
                .as_chunks::<3>()
                .0
                .iter()
                .all(|d| d.iter().all(|i| punten[*i as usize].vlak == punten[d[0] as usize].vlak))
        );
        // de groeven liggen boven het land, en komen dus na het land
        let groef = |d: &[u32; 3]| punten[d[0] as usize].vlak & 0xffff >= 341 && (punten[d[0] as usize].vlak & 0xffff) % 3 == 1;
        let eerste =
            driehoeken.as_chunks::<3>().0.iter().position(|d| groef(d) && punten[d[0] as usize].plek[1] > DIKTE).unwrap();
        assert!(driehoeken.as_chunks::<3>().0.iter().skip(eerste).all(groef));
    }

    #[test]
    fn een_provincie_kleurt_met_al_haar_gemeenten() {
        let mut s = Landstaat::default();
        let (rood, rand) = (Vec3::X, Vec3::ONE);
        s.provincie(Onderdeel::PV26, rood, rand, rood);
        assert_eq!(s.kleur_van_gemeente("GM0344"), rood);
        assert_eq!(s.kleur_van_gemeente("GM0363"), Vec3::ZERO, "Amsterdam ligt in een andere Provincie");
        s.gemeente(gemeenten().iter().position(|(c, _)| c == "GM0344").unwrap(), rand);
        assert_eq!(s.kleur_van_gemeente("GM0344"), rand);
        assert_eq!(s.kleur_van_gemeente("GM0307"), rood);
    }
}

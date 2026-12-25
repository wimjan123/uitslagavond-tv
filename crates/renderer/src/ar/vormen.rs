//! De blokken op het glazen paneel bij beelden zonder land: de kleine Eerste Kamer, de staven en de balk van
//! het Kabinet. De maten staan in pixels van het tekstbeeld ([`super::PANEEL_PX`] breed), zodat de tekst
//! van [`super::bouw_tekst`] er precies bij past.

use bevy::prelude::*;
use gedeeld::Kleur;
use gedeeld::ar::{Arbeeld, Paneelbalk, Paneeltekst, STAVEN_OP_PANEEL};
use gedeeld::sjabloon::{GRIJS, Stijl};

use super::podium::Indeling;
use super::{PANEEL_PX, VERHOUDING};

/// De staven: links en onder in het tekstbeeld, hoe breed een vak is en hoe hoog de hoogste staaf.
pub const STAAF_LINKS: f32 = 40.0;
pub const STAAF_VAK: f32 = 120.0;
pub const STAAF_VOET: f32 = 850.0;
const STAAF_HOOGSTE: f32 = 500.0;
const STAAF_BREED: f32 = 84.0;
/// De balk van het Kabinet.
pub const BALK_LINKS: f32 = 60.0;
pub const BALK_BREED: f32 = 800.0;
pub const BALK_BOVEN: f32 = 545.0;
const BALK_HOOG: f32 = 125.0;
/// De kleine zaal ligt schuin tegen het glas: hoe steil, hoe breed en hoe ver van het glas, in delen van de
/// breedte van het paneel.
const ZAAL_KANTEL: f32 = 55.0;
const ZAAL_BREED: f32 = 0.94;
const ZAAL_DIEP: f32 = 0.56;
const ZAAL_VOOR: f32 = 0.42;

/// Langs welke kant een blok groeit als het in beeld komt.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Groeit {
    Omhoog,
    Opzij,
    NaarVoren,
}

/// Een blok: de hoek linksonder achter, zijn maat in meter, en hoeveel seconden na het begin het komt.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vorm {
    pub hoek: Vec3,
    pub maat: Vec3,
    pub kleur: Kleur,
    pub na: f32,
    pub groeit: Groeit,
}

impl Vorm {
    /// Waar hij staat als hij voor `deel` (0 tot 1) gegroeid is.
    pub fn plek(&self, deel: f32) -> Transform {
        let d = deel.max(0.001);
        let groei = match self.groeit {
            Groeit::Omhoog => Vec3::new(1.0, d, 1.0),
            Groeit::Opzij => Vec3::new(d, 1.0, 1.0),
            Groeit::NaarVoren => Vec3::new(1.0, 1.0, d),
        };
        Transform::from_translation(self.hoek).with_scale(self.maat * groei)
    }
}

/// De blokken en het vlak waar ze op staan, in de ruimte van het paneel.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Vormen {
    pub vlak: Transform,
    pub lijst: Vec<Vorm>,
}

/// Hoe hoog de staaf van `getal` is, in pixels van het tekstbeeld.
pub fn staafhoogte(getal: u16, meeste: u16) -> f32 {
    (STAAF_HOOGSTE * f32::from(getal) / f32::from(meeste.max(1))).max(6.0)
}

/// De blokken bij dit beeld, op een paneel van `b` meter breed.
pub fn vormen(ar: &Arbeeld, tekst: &Paneeltekst, stoelen: &[([f32; 2], Kleur)], stijl: &Stijl, b: f32) -> Vormen {
    match ar {
        Arbeeld::EersteKamerZaal => zaal(stoelen, stijl, Vec2::new(ZAAL_BREED, ZAAL_DIEP) * b, 0.008).op_het_glas(b),
        Arbeeld::EersteKamerStaven => staven(tekst, b),
        Arbeeld::Kabinet => tekst.balk.map(|k| balk(tekst, k, stijl, b)).unwrap_or_default(),
        _ => Vormen::default(),
    }
}

fn partijkleur(p: &gedeeld::cijfers::Partij) -> Kleur {
    p.kleur.parse().unwrap_or(GRIJS)
}

/// Een rechthoek uit het tekstbeeld (links, boven, breed, hoog) op het glas.
fn op_glas([x, y, breed, hoog]: [f32; 4], b: f32) -> (Vec3, Vec2) {
    let m = b / PANEEL_PX;
    let onder = PANEEL_PX * VERHOUDING - y - hoog;
    (Vec3::new(x * m - b / 2.0, onder * m, 0.004), Vec2::new(breed, hoog) * m)
}

fn staven(tekst: &Paneeltekst, b: f32) -> Vormen {
    let meeste = tekst.regels.first().map_or(1, |r| r.getal);
    let lijst = tekst.regels.iter().take(STAVEN_OP_PANEEL).enumerate().map(|(i, r)| {
        let hoog = staafhoogte(r.getal, meeste);
        let x = STAAF_LINKS + i as f32 * STAAF_VAK + (STAAF_VAK - STAAF_BREED) / 2.0;
        let (hoek, maat) = op_glas([x, STAAF_VOET - hoog, STAAF_BREED, hoog], b);
        Vorm { hoek, maat: maat.extend(b * 0.07), kleur: partijkleur(&r.partij), na: i as f32 * 0.09, groeit: Groeit::Omhoog }
    });
    Vormen { vlak: Transform::IDENTITY, lijst: lijst.collect() }
}

fn balk(tekst: &Paneeltekst, k: Paneelbalk, stijl: &Stijl, b: f32) -> Vormen {
    let px = BALK_BREED / f32::from(k.alle.max(1));
    let deel = |x: f32, breed: f32, uit: f32, diep: f32, kleur, na| {
        let (hoek, maat) = op_glas([x, BALK_BOVEN - uit, breed, BALK_HOOG + 2.0 * uit], b);
        Vorm { hoek, maat: maat.extend(b * diep), kleur, na, groeit: Groeit::Opzij }
    };
    // de baan: de Zetels die er nog bij kunnen
    let mut lijst = vec![deel(BALK_LINKS, BALK_BREED, 0.0, 0.012, stijl.kleuren.achtergrond, 0.0)];
    let mut x = BALK_LINKS;
    for (i, r) in tekst.regels.iter().enumerate() {
        let breed = f32::from(r.getal) * px;
        lijst.push(deel(x, (breed - 3.0).max(1.0), 0.0, 0.065, partijkleur(&r.partij), 0.15 + i as f32 * 0.22));
        x += breed;
    }
    // de streep bij de Meerderheid steekt boven en onder uit
    lijst.push(deel(BALK_LINKS + f32::from(k.drempel) * px - 3.0, 6.0, 22.0, 0.075, stijl.kleuren.accent, 0.0));
    Vormen { vlak: Transform::IDENTITY, lijst }
}

impl Vormen {
    /// Schuin tegen het glas, met de onderkant op de tafel.
    fn op_het_glas(self, b: f32) -> Self {
        let diep = self.lijst.first().map_or(0.0, |v| v.maat.y);
        let vlak = Transform::from_xyz(0.0, 0.012, ZAAL_VOOR * b).with_rotation(Quat::from_rotation_x((ZAAL_KANTEL - 90.0).to_radians()));
        Self { vlak: vlak * Transform::from_xyz(0.0, diep / 2.0, 0.0), ..self }
    }
}

/// Dezelfde beelden op het scherm voor de tafel, om het midden van het vlak onder de kop.
pub fn op_podium(ar: &Arbeeld, tekst: &Paneeltekst, stoelen: &[([f32; 2], Kleur)], stijl: &Stijl, i: &Indeling) -> Vormen {
    let ruimte = i.scherm.ruimte();
    match ar {
        Arbeeld::EersteKamerZaal => zaal(stoelen, stijl, ruimte, 0.008),
        Arbeeld::Kabinet => tekst.balk.map(|k| zetelbalk(tekst, k, stijl, ruimte)).unwrap_or_default(),
        _ => Vormen::default(),
    }
}

/// Hoe hoog de zetelbalk en de streep van de Meerderheid op het scherm zijn, in delen van het vak.
const ZETELBALK: f32 = 0.34;
const GRENS: f32 = 0.5;
/// Het getal van de Meerderheid staat boven de streep: de onderkant en de hoogte, in delen van het vak.
pub const GRENSGETAL: [f32; 2] = [0.22, 0.32];

/// Waar op het scherm de grens na `zetels` van `alle` Zetels ligt, vanaf het midden.
pub fn grens_x(zetels: u16, alle: u16, breedte: f32) -> f32 {
    breedte * (f32::from(zetels) / f32::from(alle.max(1)) - 0.5)
}

/// Alle 75 Zetels als blokjes op één rij: die van het Kabinet in de partijkleuren naar voren, de rest vlak, en een
/// streep waar de Meerderheid begint.
fn zetelbalk(tekst: &Paneeltekst, k: Paneelbalk, stijl: &Stijl, ruimte: Vec2) -> Vormen {
    let kleuren: Vec<Kleur> = tekst.regels.iter().flat_map(|r| std::iter::repeat_n(partijkleur(&r.partij), r.getal.into())).collect();
    let stap = ruimte.x / f32::from(k.alle.max(1));
    let hoog = ruimte.y * ZETELBALK;
    // iets onder het midden: erboven staat het getal
    let y = -ruimte.y * 0.1;
    let mut lijst: Vec<Vorm> = (0..k.alle)
        .map(|n| {
            let (kleur, diep) = kleuren.get(usize::from(n)).map_or((stijl.kleuren.vlak, 0.015), |k| (*k, 0.06));
            Vorm {
                hoek: Vec3::new(grens_x(n, k.alle, ruimte.x) + stap * 0.08, y - hoog / 2.0, 0.0),
                maat: Vec3::new(stap * 0.84, hoog, diep),
                kleur,
                na: 0.15 + f32::from(n) * 0.012,
                groeit: Groeit::NaarVoren,
            }
        })
        .collect();
    let streep = ruimte.y * GRENS;
    lijst.push(Vorm {
        hoek: Vec3::new(grens_x(k.drempel, k.alle, ruimte.x) - 0.007, y - streep / 2.0, 0.0),
        maat: Vec3::new(0.014, streep, 0.075),
        kleur: stijl.kleuren.accent,
        na: 0.6,
        groeit: Groeit::Omhoog,
    });
    Vormen { vlak: Transform::IDENTITY, lijst }
}

/// De kleine zaal in een vak van `vak` meter, om het midden, met een vloer van `dik` meter.
fn zaal(stoelen: &[([f32; 2], Kleur)], stijl: &Stijl, vak: Vec2, dik: f32) -> Vormen {
    if stoelen.is_empty() {
        return Vormen::default();
    }
    // De zaal is dieper dan breed. Een kwartslag gedraaid, met de Voorzitter links, vult hij het paneel.
    let stoelen: Vec<(Vec2, Kleur)> = stoelen.iter().map(|&([x, z], k)| (Vec2::new(-z, x), k)).collect();
    let (mut laag, mut hoog) = (Vec2::INFINITY, Vec2::NEG_INFINITY);
    for (p, _) in &stoelen {
        laag = laag.min(*p);
        hoog = hoog.max(*p);
    }
    // de kleinste afstand tussen twee Stoelen bepaalt hoe groot een blokje mag zijn
    let mut dichtst = f32::INFINITY;
    for (i, (p, _)) in stoelen.iter().enumerate() {
        for (q, _) in &stoelen[i + 1..] {
            dichtst = dichtst.min(p.distance(*q));
        }
    }
    let maat = (hoog - laag).max(Vec2::splat(0.1));
    let rand = vak.min_element() * 0.05;
    let schaal = ((vak.x - 2.0 * rand) / maat.x).min((vak.y - 2.0 * rand) / maat.y);
    let blok = (dichtst.min(1.4) * schaal * 0.84).clamp(vak.min_element() * 0.02, vak.min_element() * 0.1);
    let vloer = maat * schaal + Vec2::splat(2.0 * rand);
    let midden = (laag + hoog) / 2.0;
    let mut lijst = vec![Vorm {
        hoek: Vec3::new(-vloer.x / 2.0, -vloer.y / 2.0, -dik),
        maat: Vec3::new(vloer.x, vloer.y, dik),
        kleur: stijl.kleuren.achtergrond,
        na: 0.0,
        groeit: Groeit::NaarVoren,
    }];
    lijst.extend(stoelen.iter().map(|&(p, kleur)| {
        let x = (p.x - midden.x) * schaal;
        let y = (midden.y - p.y) * schaal;
        Vorm {
            hoek: Vec3::new(x - blok / 2.0, y - blok / 2.0, 0.0),
            maat: Vec3::new(blok, blok, blok * 1.15),
            kleur,
            // van links naar rechts, zoals de Opbouw
            na: 0.2 + 0.9 * ((p.x - laag.x) / maat.x),
            groeit: Groeit::NaarVoren,
        }
    }));
    Vormen { vlak: Transform::IDENTITY, lijst }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hoeken(v: &Vormen) -> Vec<Vec3> {
        v.lijst.iter().flat_map(|f| {
            let t = v.vlak * f.plek(1.0);
            [Vec3::ZERO, Vec3::ONE, Vec3::X, Vec3::Y, Vec3::Z].map(|p| t.transform_point(p))
        }).collect()
    }

    #[test]
    fn de_kleine_zaal_blijft_voor_het_glas_en_onder_de_logos() {
        let profiel = gedeeld::uitzendmodus::Zaalprofielen::default().eerste_kamer;
        let stoelen: Vec<_> = profiel.stoelen.iter().map(|s| ([s.positie[0], s.positie[2]], GRIJS)).collect();
        assert_eq!(stoelen.len(), 75);
        let b = 0.8;
        let v = vormen(&Arbeeld::EersteKamerZaal, &Paneeltekst::default(), &stoelen, &Stijl::default(), b);
        assert_eq!(v.lijst.len(), 76);
        for p in hoeken(&v) {
            assert!(p.x.abs() <= b / 2.0 && p.z > 0.0 && p.z < 0.5, "{p}");
            assert!((-0.01..b * VERHOUDING * 0.58).contains(&p.y), "{p}");
        }
        // geen twee Stoelen door elkaar
        let blok = v.lijst[1].maat.x;
        for (i, f) in v.lijst[1..].iter().enumerate() {
            for g in &v.lijst[i + 2..] {
                assert!(f.hoek.truncate().distance(g.hoek.truncate()) >= blok, "{} {}", f.hoek, g.hoek);
            }
        }
    }

    #[test]
    fn op_het_podium_blijft_elk_blok_binnen_het_scherm_onder_de_kop() {
        let i = Indeling::default();
        let profiel = gedeeld::uitzendmodus::Zaalprofielen::default().eerste_kamer;
        let stoelen: Vec<_> = profiel.stoelen.iter().map(|s| ([s.positie[0], s.positie[2]], GRIJS)).collect();
        let tekst = Paneeltekst { balk: Some(Paneelbalk { zetels: 0, drempel: 38, alle: 75 }), ..Default::default() };
        for ar in [Arbeeld::EersteKamerZaal, Arbeeld::Kabinet] {
            let v = op_podium(&ar, &tekst, &stoelen, &Stijl::default(), &i);
            assert_eq!(v.lijst.len(), 76);
            let helft = i.scherm.ruimte() / 2.0 + 0.001;
            for p in hoeken(&v) {
                assert!(p.x.abs() <= helft.x && p.y.abs() <= helft.y, "{ar:?}: {p}");
            }
        }
        // de Meerderheid ligt een halve Zetel rechts van het midden
        assert!((grens_x(38, 75, 1.5) - 0.01).abs() < 1e-5);
    }

    #[test]
    fn de_balk_van_het_kabinet_haalt_de_streep_pas_bij_een_meerderheid() {
        let partij = |sleutel: &str| gedeeld::cijfers::Partij { sleutel: sleutel.into(), kleur: "#ff0000".into(), ..Default::default() };
        let regel = |getal: u16| gedeeld::ar::Paneelregel { partij: partij("p"), getal, maat: getal, tekst: getal.to_string() };
        for (a, b) in [(20, 17), (20, 18)] {
            let zetels = a + b;
            let tekst = Paneeltekst { regels: vec![regel(a), regel(b)], balk: Some(Paneelbalk { zetels, drempel: 38, alle: 75 }), ..Default::default() };
            let v = vormen(&Arbeeld::Kabinet, &tekst, &[], &Stijl::default(), 0.8);
            let laatste = v.lijst[v.lijst.len() - 2];
            let streep = v.lijst.last().unwrap();
            assert_eq!(laatste.hoek.x + laatste.maat.x > streep.hoek.x - 0.001, zetels >= 38);
        }
    }
}

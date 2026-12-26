//! De vlucht van het land tussen de studio en de Kaart, en waar het land staat als het niet vliegt. In de studio en op
//! de Kaart staat hetzelfde model: aan het eind van de vlucht liggen ze op dezelfde plek in beeld, dus de Kaart neemt het
//! over zonder dat je het ziet.

use std::f32::consts::{FRAC_PI_2, PI};

use gedeeld::ar::Arbeeld;
use gedeeld::kaart::{indeling, naar_kaart};
use glam::{Quat, Vec2, Vec3};

use super::ruimte::{Houding, Kijk, gezien, schuin};

/// Hoe hoog het paneel is ten opzichte van zijn breedte.
pub const VERHOUDING: f32 = 1.12;

/// Waar het land op het paneel staat: heel Nederland rechtsonder naast de tekst, een Provincie links. Geeft het midden
/// van het land (in km, op de Kaart), de schaal in meter per km, en waar dat midden op het paneel komt.
pub fn kadreer(ar: &Arbeeld, b: f32, h: f32) -> (Vec3, f32, Vec2) {
    // x, y van het midden, breedte en hoogte als deel van het paneel; een Provincie links, onder de kop
    let vak = if ar.provincie().is_some() { [-0.15, 0.42, 0.56, 0.68] } else { [0.07, 0.42, 0.74, 0.76] };
    kadreer_in(ar, [vak[0] * b, vak[1] * h, vak[2] * b, vak[3] * h])
}

/// Zet het land zo groot mogelijk in een vak: x en y van het midden, breedte en hoogte, in meter.
pub fn kadreer_in(ar: &Arbeeld, vak: [f32; 4]) -> (Vec3, f32, Vec2) {
    let heel = indeling();
    let bbox = ar.provincie().and_then(|p| heel.provincies.iter().find(|k| k.code == p)).map_or(heel.bbox, |k| k.bbox);
    let ([x0, z1], [x1, z0]) = (naar_kaart([bbox[0], bbox[1]]), naar_kaart([bbox[2], bbox[3]]));
    let schaal = (vak[2] / (x1 - x0)).min(vak[3] / (z1 - z0));
    (Vec3::new((x0 + x1) / 2.0, 0.0, (z0 + z1) / 2.0), schaal, Vec2::new(vak[0], vak[1]))
}

/// Van plat op de Kaart, met het zuiden naar je toe, naar rechtop.
pub fn rechtop() -> Quat {
    Quat::from_rotation_x(FRAC_PI_2)
}

/// Waar het paneel staat als het `f` (0 tot 1) onderweg is van de tafel naar de Kaart, in de ruimte van de studiocamera
/// `van`. Op 1 ligt het land precies over dat van de Kaart. Geeft de knoop aan de camera (die het verschil in beeldhoek
/// opvangt) en het paneel daarin. `anker` is het midden van het land op het paneel, `midden` op de Kaart.
pub fn vlucht(f: f32, van: Kijk, paneel: Houding, naar: Kijk, anker: Vec3, midden: Vec3, schaal: f32) -> (Houding, Houding) {
    let (tan_van, tan_naar) = (van.half(), naar.half());
    let a = gezien(&van, paneel.punt(anker));
    // terug naar een camera die nog niet gevonden is: begin gewoon recht vooruit
    let a = if a.z < -0.5 { a } else { Vec3::new(0.0, 0.0, -5.0) };
    let k = gezien(&naar, midden);
    let (begin, eind) = (schuin(a, tan_van), schuin(k, tan_naar));
    // hij komt dichterbij terwijl hij groeit, met een lichte boog en een zwaai
    let zwaai = (PI * f).sin();
    let diepte = -a.z * (0.35f32.ln() * f).exp();
    let groei = 0.35 * a.z / k.z / schaal;
    let maat = (paneel.maat.x.ln() * (1.0 - f) + groei.ln() * f).exp();
    let rek = 1.0 + (tan_van / tan_naar - 1.0) * f;
    let plek = begin.lerp(eind, f) + Vec2::Y * 0.05 * zwaai;
    let draai = (van.draai.inverse() * paneel.draai).slerp(naar.draai.inverse() * Quat::from_rotation_x(-FRAC_PI_2), f)
        * Quat::from_rotation_y(-0.22 * zwaai);
    let anker_nu = Vec3::new(plek.x * tan_van * diepte / rek, plek.y * tan_van * diepte / rek, -diepte);
    // de beeldverhouding is voor beide camera's gelijk, dus opzij en omhoog rekken evenveel
    (
        Houding { plek: van.plek, draai: van.draai, maat: Vec3::new(rek, rek, 1.0) },
        Houding { plek: anker_nu - draai * (anker * maat), draai, maat: Vec3::splat(maat) },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use gedeeld::kaart::DIKTE;

    #[test]
    fn het_land_vliegt_van_het_paneel_precies_naar_zijn_plek_op_de_kaart() {
        const BEELD: f32 = 16.0 / 9.0;
        let studio = Kijk { plek: Vec3::new(2.1, 1.7, 6.5), draai: Quat::from_rotation_y(0.31), hoek: 0.257 };
        // ook een groter paneel, zoals op het podium
        let paneel =
            Houding { plek: Vec3::new(-0.44, 1.25, 0.1), draai: Quat::from_rotation_y(0.05), maat: Vec3::splat(2.2) };
        // een camera die nog op zijn beginwaarde staat, geeft geen onzin
        let begin = Kijk { plek: Vec3::ZERO, draai: Quat::IDENTITY, hoek: 0.257 };
        let (knoop, plek) = vlucht(0.5, begin, Houding::NUL, studio, Vec3::ZERO, Vec3::ZERO, 0.01);
        assert!(knoop.vorm().is_finite() && plek.vorm().is_finite() && plek.plek.z < 0.0);
        for s in gedeeld::kaart::standpunten() {
            let ar = s.provincie.map_or(Arbeeld::Nederland, |provincie| Arbeeld::Provincie { provincie });
            let (midden, schaal, waar) = kadreer(&ar, 0.8, 0.8 * VERHOUDING);
            let anker = waar.extend(0.004);
            let kaart = Kijk::van(&s.stand);
            // een punt van de Kaart op het paneel, zonder de extra dikte
            let op_paneel = |p: Vec3| anker + rechtop() * ((p - midden) * schaal);
            for p in [midden, midden + Vec3::new(30.0, 0.0, -40.0), midden + Vec3::new(-25.0, DIKTE, 35.0)] {
                let (knoop, plek) = vlucht(0.0, studio, paneel, kaart, anker, midden, schaal);
                let begin = (knoop.vorm() * plek.vorm()).transform_point3(op_paneel(p));
                assert!(begin.distance(paneel.punt(op_paneel(p))) < 1e-3, "begint op de tafel");
                let (knoop, plek) = vlucht(1.0, studio, paneel, kaart, anker, midden, schaal);
                let eind = (knoop.vorm() * plek.vorm()).transform_point3(op_paneel(p));
                let verschil = studio.in_beeld(eind, BEELD).distance(kaart.in_beeld(p, BEELD)) * 540.0;
                assert!(verschil < 0.25, "{}: {verschil} pixels ernaast", s.letter);
            }
        }
    }
}

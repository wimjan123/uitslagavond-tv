use crate::camera::assen;
use gedeeld::zaalprofiel::{Achterwand, Zaalprofiel};
use glam::{Quat, Vec3};
use heaven_asset::{Camera, Lamp, LampKind};
use serde::Deserialize;
use std::f32::consts::PI;

#[derive(Deserialize)]
pub(crate) struct Bron {
    naam: String,
    soort: String,
    positie: [f32; 3],
    richting: [f32; 3],
    kleur: [f32; 3],
    lumen: f32,
    kegel: f32,
    zacht: f32,
    /// Halve zijden van een vlaklicht in wereldcoördinaten. Oudere pakketten bevatten alleen de naam.
    vlak: Option<[[f32; 3]; 2]>,
    /// Straal van de lichtbron in meters. Oude pakketten gebruikten vaste waarden.
    straal: Option<f32>,
    #[serde(default)]
    indirect: bool,
}

fn spot(at: Vec3, ahead: Vec3, power: Vec3, outer: f32, radius: f32) -> Lamp {
    Lamp {
        kind: LampKind::Spot { inner: 0., outer },
        at,
        ahead,
        power,
        radius,
        reach: 14.,
        shadow: true,
        people_only: false,
        mirrored: 1.,
        housing: 0.04,
    }
}

pub(crate) fn bundel(bronnen: &[Bron]) -> Vec<Lamp> {
    let mut lampen: Vec<Lamp> = vec![];
    for b in bronnen {
        let at = assen(b.positie);
        let richting = assen(b.richting).normalize_or(Vec3::NEG_Z);
        let cd = Vec3::from(b.kleur) * b.lumen / (4. * PI);
        let h = b.kegel * 0.5;
        let mut l = spot(at, richting, cd, h, 0.06);
        if b.indirect {
            l.mirrored = 0.;
        }
        match b.soort.as_str() {
            "POINT" => {
                l.kind = LampKind::Sphere;
                l.radius = b.straal.unwrap_or(0.06);
                l.reach = 8.;
            }
            "AREA" => {
                let [across, up] = b.vlak.map(|vlak| vlak.map(assen)).unwrap_or_else(|| {
                    let (breed, diep) = match b.naam.as_str() {
                        "LichtDak" => (12., 5.5),
                        "LichtVoor" => (20., 1.6),
                        "LichtPlafond" => (19., 12.),
                        "LichtTribune-1" | "LichtTribune1" => (7., 4.),
                        _ => (b.lumen / 140., 0.15),
                    };
                    let rechts =
                        if b.naam.starts_with("TribuneLichtlijn") { Vec3::Z.cross(at).normalize_or(Vec3::X) } else { Vec3::X };
                    [rechts * (breed * 0.5), richting.cross(rechts) * (diep * 0.5)]
                });
                if b.kegel < 3. {
                    // Een vlak met begrensde spreiding bestaat uit brede spots met samen dezelfde lichtstroom.
                    let nx = across.length().round().max(1.) as u32;
                    let ny = up.length().round().max(1.) as u32;
                    for x in 0..nx {
                        for y in 0..ny {
                            let p =
                                at + across * ((2 * x + 1) as f32 / nx as f32 - 1.) + up * ((2 * y + 1) as f32 / ny as f32 - 1.);
                            let kracht = cd * (h.tan() / (h.tan() - h)) / (nx * ny) as f32;
                            lampen.push(Lamp { mirrored: l.mirrored, ..spot(p, richting, kracht, h * 1.15, 0.4) });
                        }
                    }
                    continue;
                }
                l.kind = LampKind::Panel { across, up };
                l.reach = 24.;
            }
            _ => {
                l.kind = LampKind::Spot { inner: h * (1. - b.zacht), outer: h };
                l.reach = if b.lumen >= 200. { 11. } else { 7. };
                l.radius = b.straal.unwrap_or(if b.naam.starts_with("BakHang") { 0.12 } else { 0.06 });
                if b.naam.starts_with("BakSpot") || b.naam.starts_with("TribuneSpot") {
                    l.at += richting * 0.24;
                    l.housing = 0.32;
                    l.kind = LampKind::Spot { inner: h * 0.58, outer: h * 1.35 };
                }
                // Onder de galerijen ligt de wand zo dicht bij de spots dat hun
                // afzonderlijke bundels zichtbaar zijn. Behoud elke lichtplek.
                if b.naam.starts_with("LichtSpotTribune") || b.naam.starts_with("LichtGalerij_") {
                    lampen.push(l);
                    continue;
                }
                // Alleen naburige, gelijkgerichte spots van dezelfde soort en kleur samenvoegen.
                if let Some(oud) = lampen.iter_mut().find(|o| {
                    o.kind == l.kind
                        && o.mirrored == l.mirrored
                        && o.ahead.dot(richting) > 0.999
                        && o.at.distance(l.at) < 1.6
                        && (o.at.z - l.at.z).abs() < 0.3
                        && o.power.normalize_or_zero().dot(cd.normalize_or_zero()) > 0.999
                }) {
                    let deel = cd.length() / (cd.length() + oud.power.length());
                    oud.radius = oud.radius.max(l.radius).max(oud.at.distance(l.at) * 0.36);
                    oud.at = oud.at.lerp(l.at, deel);
                    oud.power += cd;
                    continue;
                }
            }
        }
        lampen.push(l);
    }
    lampen
}

pub(crate) fn sleutel(p: &Zaalprofiel, cam: &Camera, nabij: f32, persoon: f32) -> Option<Lamp> {
    if nabij == 0. {
        return None;
    }
    let doel = cam.eye + cam.turn * Vec3::Y * cam.lens?.focus;
    let vlak = Quat::from_rotation_z(72f32.to_radians()) * (cam.turn * Vec3::Y).with_z(0.).normalize_or(Vec3::Y);
    let (s, c) = 42f32.to_radians().sin_cos();
    let mut plek = doel - 4. * (vlak * c - Vec3::Z * s);
    let r = &p.vliegruimte;
    let l = p.sleutellicht.as_ref();
    plek.y = plek.y.max(-l.map_or(r.voor_diepte, |v| v.voor_z));
    let diep = l.map_or(r.straal, |v| v.straal);
    let achter = match r.achterwand {
        Achterwand::Rond => {
            if plek.y > 0. {
                let xy = plek.truncate().clamp_length_max(diep);
                plek = xy.extend(plek.z);
            }
            plek.truncate().length()
        }
        Achterwand::Recht => {
            plek.x = plek.x.clamp(-r.voor_halve_breedte, r.voor_halve_breedte);
            plek.y = plek.y.min(diep);
            plek.y
        }
    };
    let max = l
        .and_then(|v| v.laag_voor)
        .filter(|[z, _]| -plek.y > *z)
        .or_else(|| l.and_then(|v| v.laag_achter).filter(|[d, _]| plek.y > 0. && achter > *d))
        .map_or_else(|| l.map_or(r.plafond, |v| v.plafond_y), |[_, y]| y);
    plek.z = plek.z.min(max);
    let licht = 3000. * nabij * (1. - 0.3 * persoon);
    Some(spot(plek, (doel - plek).normalize_or(Vec3::NEG_Z), Vec3::new(1., 0.95, 0.88) * licht / (4. * PI), 0.75, 0.6))
}

pub(crate) fn titel(p: &Zaalprofiel, sterkte: f32) -> Option<Lamp> {
    let t = p.titellicht.as_ref()?;
    let mut l = spot(
        assen(t.spot),
        (assen(t.doel) - assen(t.spot)).normalize_or(Vec3::NEG_Z),
        Vec3::new(1., 0.94, 0.85) * 9000. * sterkte / (4. * PI),
        0.5,
        0.2,
    );
    l.kind = LampKind::Spot { inner: 0.25, outer: 0.5 };
    Some(l)
}

#[test]
fn een_gedraaid_paneel_houdt_ook_als_spots_zijn_breedte_en_richting() {
    let mut bron: Bron = serde_json::from_str(
        r#"{"naam":"LichtDak","soort":"AREA","positie":[1,3,-4],"richting":[0,-1,0],
        "kleur":[1,1,1],"lumen":200,"kegel":3.14,"zacht":0}"#,
    )
    .unwrap();
    let paneel = |b: &Bron| bundel(std::slice::from_ref(b))[0].kind;
    // Een bestaand pakket zonder vlak blijft dezelfde maat uit de naam halen.
    assert_eq!(paneel(&bron), LampKind::Panel { across: Vec3::X * 6., up: Vec3::NEG_Y * 2.75 });
    bron.vlak = Some([[0., 0., -2.], [0.5, 0., 0.]]);
    assert_eq!(paneel(&bron), LampKind::Panel { across: Vec3::Y * 2., up: Vec3::X * 0.5 });
    bron.kegel = 1.;
    let lampen = bundel(&[bron]);
    assert_eq!(lampen.len(), 2);
    assert_eq!(lampen[0].at, Vec3::new(1., 3., 3.));
    assert_eq!(lampen[1].at, Vec3::new(1., 5., 3.));
}

#[test]
fn een_daklicht_geeft_een_doorlopende_spiegeling_en_invullicht_geen_tweede() {
    let profiel: serde_json::Value = serde_json::from_str(include_str!("../../../zaal/tweede-kamer.json")).unwrap();
    let mut dak: Bron = serde_json::from_str(
        r#"{"naam":"LichtDak","soort":"AREA","positie":[0,5,-5],"richting":[0,-1,0],
        "kleur":[1,1,1],"lumen":4000,"kegel":3.14,"zacht":0}"#,
    )
    .unwrap();
    dak.kegel = profiel["export"]["lichtinstellingen"]["LichtDak"]["spreiding"].as_f64().unwrap() as f32;
    let licht = bundel(std::slice::from_ref(&dak));
    assert_eq!(licht.len(), 1);
    assert!(matches!(licht[0].kind, LampKind::Panel { .. }));
    assert_eq!(licht[0].mirrored, 1.);
    dak.indirect = true;
    assert_eq!(bundel(std::slice::from_ref(&dak))[0].mirrored, 0.);
    dak.kegel = 1.;
    let spots = bundel(&[dak]);
    assert!(spots.len() > 1 && spots.iter().all(|l| l.mirrored == 0.));
}

#[test]
fn bundelen_behoudt_lichtstroom_en_scheidt_tegenlicht() {
    let bron = |x, dy| Bron {
        naam: "spot".into(),
        soort: "SPOT".into(),
        positie: [x, 4., 0.],
        richting: [0., dy, 0.],
        kleur: [1.; 3],
        lumen: 400.,
        kegel: 1.,
        zacht: 0.5,
        vlak: None,
        straal: None,
        indirect: false,
    };
    for soort in ["SPOT", "POINT"] {
        let lamp = |straal| Bron { soort: soort.into(), straal, ..bron(0., -1.) };
        assert_eq!(bundel(&[lamp(None)])[0].radius, 0.06);
        assert_eq!(bundel(&[lamp(Some(0.13))])[0].radius, 0.13);
    }
    let breed = Bron { straal: Some(0.28), ..bron(0.1, -1.) };
    let invul = Bron { indirect: true, ..bron(0.1, -1.) };
    let samen = bundel(&[bron(0., -1.), breed, invul]);
    assert_eq!(samen.len(), 2);
    assert_eq!(samen[0].radius, 0.28);
    assert_eq!(samen[1].mirrored, 0.);
    let lampen = bundel(&[bron(0., -1.), bron(1., -1.), bron(0., 1.), bron(6., -1.)]);
    for naam in ["LichtSpotTribune1", "LichtGalerij_t0"] {
        let wand = |x| Bron { naam: naam.into(), ..bron(x, -1.) };
        let apart = bundel(&[wand(0.), wand(1.44)]);
        assert_eq!(apart.len(), 2);
        assert_eq!(apart[1].at.x, 1.44);
    }
    assert_eq!(lampen.len(), 3);
    assert_eq!(lampen[0].at, Vec3::new(0.5, 0., 4.));
    assert!((lampen.iter().map(|l| l.power.x).sum::<f32>() * 4. * PI - 1600.).abs() < 0.001);
}

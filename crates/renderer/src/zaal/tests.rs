use super::*;

use gedeeld::{
    camera::Stoelbeweging,
    zaalprofiel::{eerste_kamer_proef, standaard},
};
use glam::Affine3A;
use heaven_render::{LampKind, ShapeId};

fn klok(t: f32) -> Beeldklok {
    let mut k = Beeldklok::default();
    k.stap(std::time::Duration::from_secs_f32(t));
    k
}

fn zaal(profiel: Arc<Zaalprofiel>) -> Zaal {
    let ding = Thing {
        id: 1,
        shape: ShapeId(0),
        place: Affine3A::IDENTITY,
        materials: vec![],
        bend: None,
        seen: true,
        shadow: true,
        person: false,
    };
    let lamp = Lamp {
        kind: LampKind::Sphere,
        at: Vec3::Z,
        ahead: Vec3::NEG_Z,
        power: Vec3::splat(100.),
        radius: 0.1,
        reach: 10.,
        shadow: true,
        people_only: false,
        mirrored: 1.,
        housing: 0.,
    };
    Zaal {
        scherp: profiel.stoelen.iter().map(|s| assen(s.positie)).collect(),
        profiel,
        dingen: vec![ding.clone(), Thing { id: 2, ..ding }],
        schil: vec![1],
        lampen: vec![lamp],
    }
}
fn punt(p: &Zaalprofiel) -> Camerapunt {
    Camerapunt { stand: p.standpunt("A").unwrap().stand, snede: 0, wereld: Default::default(), provincie: None, feed: None }
}
const MAAT: [u32; 2] = [1920, 1080];

#[test]
fn profiel_bepaalt_aantal_volgorde_dim_en_schil() {
    for p in [standaard(), eerste_kamer_proef()] {
        let z = zaal(p.clone());
        let mut v = Volging::default();
        let mut s = Stand { zaalprofiel: p.clone(), ..Stand::default() };
        v.volg(&p, &s, Rol::Ether, &klok(0.));
        let mut c = punt(&p);
        let eerste = v.beeld(&z, c, MAAT, &klok(0.));
        assert_eq!(eerste.stoelen.len(), p.stoelaantal);
        assert!(eerste.stoelen.iter().all(|stoel| stoel.straling == Vec3::ZERO));
        assert!(eerste.frame.cut);
        assert_eq!(eerste.frame.lamps[0].power.x, 100.);
        s.stoelkleuren = vec!["#bc1234".parse().unwrap(); p.stoelaantal];
        s.ether_kleurkracht = Some(100);
        v.volg(&p, &s, Rol::Ether, &klok(0.1));
        let half = v.beeld(&z, c, MAAT, &klok(0.6));
        let links = p.stoelvolgorde[0];
        let rechts = p.stoelvolgorde[p.stoelaantal - 1];
        assert_ne!(half.stoelen[links], eerste.stoelen[links]);
        assert_eq!(half.stoelen[rechts], eerste.stoelen[rechts]);
        assert!(!half.frame.cut);
        c.stand.positie = [0., p.schil.plafond_y, 0.];
        let klaar = v.beeld(&z, c, MAAT, &klok(1.2));
        assert_eq!(klaar.frame.finish.saturation, 1.);
        assert_eq!(klaar.frame.finish.grain, 0.);
        assert!(klaar.stoelen.iter().all(|stoel| stoel.straling.length() > 0.));
        assert!((klaar.frame.lamps[0].power.x - 100. * p.kleurkracht_dimfactor).abs() < 0.001);
        assert!(klaar.frame.things[0].seen && klaar.frame.things[1].seen && klaar.frame.things[1].shadow);
        assert_eq!(klaar.frame.fades, vec![(2..3, 1.)]);
        c.stand.positie[1] -= 0.45;
        let grens = v.beeld(&z, c, MAAT, &klok(1.25)).frame;
        if p.schil.studioverloop.is_some() {
            assert!(grens.fades.is_empty());
        } else {
            assert!((grens.fades[0].1 - 0.5).abs() < 0.001);
        }
        c.stand.positie = [0., 2., p.schil.voor_z];
        assert_eq!(v.beeld(&z, c, MAAT, &klok(1.3)).frame.fades, vec![(2..3, 1.)]);
        c.stand.positie = [0., 2., 0.];
        c.snede = 1;
        let binnen = v.beeld(&z, c, MAAT, &klok(1.4));
        assert!(binnen.frame.things[1].seen && binnen.frame.cut);
    }
}

#[test]
fn vervagen_begint_bij_de_onderbroken_golf() {
    let p = standaard();
    let mut v = Volging::default();
    let mut s = Stand::default();
    v.volg(&p, &s, Rol::Ether, &klok(0.));
    s.stoelkleuren = vec!["#fa1900".parse().unwrap(); 150];
    v.volg(&p, &s, Rol::Ether, &klok(1.));
    let tussen = v.leer(&p, klok(1.5).nu(), 0.);
    s.kleurovergang.vorm = Overgangsvorm::Vervagen;
    s.stoelkleuren.clear();
    v.volg(&p, &s, Rol::Ether, &klok(1.5));
    assert_eq!(tussen, v.leer(&p, klok(1.5).nu(), 0.));
    assert!(v.leer(&p, klok(3.).nu(), 0.).iter().all(|l| l.kleur == lineair(p.materialen.basiskleur)));
}

#[test]
fn u_boog_en_labels_delen_dezelfde_opbouw() {
    let p = eerste_kamer_proef();
    let z = zaal(p.clone());
    let mut v = Volging::default();
    let mut s = Stand { uitzendmodus: Uitzendmodus::ProvincialeStaten, zaalprofiel: p.clone(), ..Stand::default() };
    v.volg(&p, &s, Rol::Reserve, &klok(0.));
    s.stoelkleuren = vec!["#118833".parse().unwrap(); 75];
    for i in &p.stoelvolgorde[..38] {
        s.stoelkleuren[*i] = "#ff6600".parse().unwrap();
    }
    s.kleurovergang.vorm = Overgangsvorm::Opbouw;
    v.volg(&p, &s, Rol::Reserve, &klok(1.));
    let o = v.opbouw().unwrap();
    let t = &klok(1. + o.opbouw.begin(0) + o.opbouw.lengte(0) * 0.4);
    assert_eq!(o.opbouw.stappen[0], s.stoelkleuren[p.stoelvolgorde[0]]);
    let b = v.beeld(&z, punt(&p), MAAT, t);
    let wacht = b.stoelen[p.stoelvolgorde[74]];
    assert_eq!(wacht.kleur, lineair(p.materialen.opbouwkleur.unwrap_or(p.materialen.basiskleur)));
    assert!(wacht.straling.length() > 0.);
    assert_eq!(b.vloer.voeten.len(), 38);
    assert!(b.vloer.opbouw.length() > 0.);
    s.kleurovergang.vorm = Overgangsvorm::Golf;
    s.kleurovergang.duur_ms = 0;
    v.volg(&p, &s, Rol::Reserve, t);
    assert_eq!(v.opbouw().unwrap().overgeslagen, Some(t.nu()));
    assert!(v.beeld(&z, punt(&p), MAAT, t).vloer.voeten.is_empty());
}

#[test]
fn close_up_richt_licht_en_lens_op_dezelfde_stoel() {
    let p = standaard();
    let i = p.stoelvolgorde[65];
    let stand = Stoelbeweging::Shot.stand_op_in(p.stoelen[i].stoel, 0., &p).unwrap();
    let mut cam = camera(stand, MAAT);
    let mut z = zaal(p.clone());
    z.scherp[i] += Vec3::Y * 0.25;
    let nabij = lens(&mut cam, &p, &z.scherp, stand.beeldhoek, Some((i, 1.)));
    let lamp = licht::sleutel(&p, &cam, nabij, 1.).unwrap();
    let doel = cam.eye + cam.turn * Vec3::Y * cam.lens.unwrap().focus;
    assert!((doel - lamp.at).normalize().dot(lamp.ahead) > 0.999);
    assert!((doel - z.scherp[i]).dot(cam.turn * Vec3::Y).abs() < 0.001);
    assert!(lamp.at.z <= p.sleutellicht.as_ref().unwrap().plafond_y);
}

#[test]
fn kalibratie_behoudt_hoofdkleur_en_grijs_straalt_niet() {
    for (i, k) in ["#ee0011", "#00ae41", "#0a2cca"].iter().enumerate() {
        let kleur = k.parse().unwrap();
        let a = gekleurd(kleur, 0.5, 0.);
        assert_eq!(a.kleur.max_position(), i);
        assert_eq!(a.straling.max_position(), i);
        assert!(a.straling[i] > gekleurd(kleur, 0.5, 1.).straling[i]);
    }
    assert_eq!(gekleurd(gedeeld::sjabloon::GRIJS, 1., 0.).straling, Vec3::ZERO);
}

fn in_beeld(graphic: Graphic) -> Stand {
    let ether = gedeeld::GraphicInBeeld {
        id: 1,
        versie: 1,
        graphic,
        standpunt: None,
        getoond: 1,
        sinds_ms: 0,
        getoond_door: String::new(),
        stijl: Default::default(),
        sjabloon: None,
    };
    Stand { ether: Some(ether), ..Stand::default() }
}

#[test]
fn de_lijn_wacht_op_de_camera_en_verdwijnt_als_de_coalitie_weggaat() {
    let p = standaard();
    let z = zaal(p.clone());
    let mut v = Volging::default();
    let coalitie = in_beeld(Graphic::Coalitie { set: "proef".into(), partijen: vec![], zonder_tk_context: false, cijfers: None });
    let mut c = punt(&p);
    v.volg(&p, &coalitie, Rol::Ether, &klok(0.));
    v.beeld(&z, c, MAAT, &klok(0.));
    c.stand.positie[0] += 3.;
    for t in [1., 1.2] {
        assert_eq!(v.beeld(&z, c, MAAT, &klok(t)).vloer.lijn, [0.; 4]);
    }
    let klaar = v.beeld(&z, c, MAAT, &klok(2.));
    assert_ne!(klaar.vloer.lijn, [0.; 4]);
    assert!(klaar.vloer.accent.length() > 0.);
    v.volg(&p, &Stand::default(), Rol::Ether, &klok(2.));
    assert_eq!(v.beeld(&z, c, MAAT, &klok(3.)).vloer.lijn, [0.; 4]);
}

#[test]
fn de_titelkaart_dimt_de_zaal_en_zet_spot_en_vloerlicht_aan() {
    let p = standaard();
    let z = zaal(p.clone());
    let mut v = Volging::default();
    v.volg(&p, &Stand::default(), Rol::Ether, &klok(0.));
    let voor = v.beeld(&z, punt(&p), MAAT, &klok(0.));
    assert!(!voor.frame.words.is_empty());
    let titel = in_beeld(Graphic::Titelkaart { kop: "Proef".into(), regel: String::new() });
    v.volg(&p, &titel, Rol::Ether, &klok(0.1));
    let na = v.beeld(&z, punt(&p), MAAT, &klok(2.));
    assert_eq!(na.frame.lamps.len(), voor.frame.lamps.len() + 1);
    assert_eq!(na.dim, voor.dim * 0.5);
    assert!(na.vloer.titel.z > 0.);
    assert_eq!(na.frame.lamps.last().unwrap().at, assen(p.titellicht.as_ref().unwrap().spot));
}

#[test]
fn een_camera_in_de_zaal_houdt_het_plafond_in_beeld() {
    let p = standaard();
    let z = zaal(p.clone());
    let mut v = Volging::default();
    let mut c = punt(&p);
    c.stand.positie = [0., 1.94, p.vliegruimte.voor_diepte];
    assert!(v.beeld(&z, c, MAAT, &klok(0.)).frame.fades.is_empty());
    c.stand.positie = [0., p.vliegruimte.plafond, -10.];
    c.stand.draai = std::f32::consts::PI;
    assert!(verloop(&camera(c.stand, MAAT), &p, MAAT, 0.).is_none());
    c.stand.positie[1] = p.schil.plafond_y - 0.1;
    assert!(verloop(&camera(c.stand, MAAT), &p, MAAT, 0.).is_some());
}

#[test]
fn een_stoel_achter_de_camera_onderbreekt_het_studioverloop_niet() {
    let mut p = standaard();
    let cam = camera(punt(&p).stand, MAAT);
    let achter = cam.eye - cam.turn * Vec3::Y;
    Arc::make_mut(&mut p).stoelen[0].positie = [achter.x, achter.z, -achter.y];
    assert!(verloop(&cam, &p, MAAT, 0.).is_some());
}

fn aantal(p: Arc<Zaalprofiel>, a: u16, versie: u64) -> Stand {
    use crate::layout2d::proef::gegevens::Proefstand;
    let mut s = Proefstand::tweede_kamer().toon(Graphic::Coalitie {
        set: "tk2025".into(),
        partijen: vec!["d66".into()],
        zonder_tk_context: false,
        cijfers: None,
    });
    let e = s.ether.as_mut().unwrap();
    e.versie = versie;
    if let Graphic::Coalitie { cijfers: Some(z), .. } = &mut e.graphic {
        z.set.zetels = [("d66".into(), a), ("vvd".into(), p.stoelaantal as u16 - a)].into();
        z.set.onderdeel = if p.stoelaantal == 75 {
            gedeeld::onderdeel::Onderdeel::EersteKamer
        } else {
            gedeeld::onderdeel::Onderdeel::TweedeKamer
        };
    }
    s.stoelkleuren = e.stoelkleuren_in(&p).unwrap();
    s.zaalprofiel = p;
    s.avond.bijgewerkt = Some(versie);
    s
}

#[test]
fn grens_in_beide_richtingen_en_twee_snelle_updates() {
    for p in [standaard(), eerste_kamer_proef()] {
        let d = p.meerderheid as u16;
        let mut v = Volging::default();
        let s = aantal(p.clone(), d - 1, 10);
        let mut na = aantal(p.clone(), d, 11);
        v.volg(&p, &s, Rol::Ether, &klok(0.));
        assert!(v.avond.grens.is_none());
        let oud = v.leer(&p, klok(0.5).nu(), 0.);
        v.volg(&p, &na, Rol::Ether, &klok(1.));
        assert_eq!(v.avond.grens, Some(klok(1.).nu()));
        assert!(v.avond.melding.as_ref().unwrap().1.contains("wint 1 zetel"));
        assert_eq!(oud, v.leer(&p, klok(1.34).nu(), 0.));
        let tussen = v.leer(&p, klok(1.65).nu(), 0.);
        assert_ne!(tussen, oud);
        v.volg(&p, &na, Rol::Ether, &klok(1.65));
        assert_eq!(v.avond.grens, Some(klok(1.).nu()));
        na = aantal(p.clone(), d - 1, 12);
        na.avond.correctie = Some(12);
        v.volg(&p, &na, Rol::Ether, &klok(1.65));
        assert_eq!(tussen, v.leer(&p, klok(1.65).nu(), 0.));
        assert_eq!(v.avond.grens, Some(klok(1.65).nu()));
        assert!(v.avond.melding.as_ref().unwrap().1.starts_with("Correctie"));
        let mut reserve = Volging::default();
        reserve.volg(&p, &na, Rol::Reserve, &klok(2.));
        assert!(reserve.avond.grens.is_none() && reserve.avond.melding.is_none());
        v.volg(&p, &Stand::default(), Rol::Ether, &klok(2.));
        assert!(v.avond.grens.is_none() && v.avond.melding.is_none());
    }
}

#[test]
fn kleurvarianten_blijven_binnen_srgb() {
    for k in ["#ffffff", "#000000", "#bbbbbb", "#17e84a", "#f60050", "#0020fc"] {
        let rgb = lineair(k.parse().unwrap());
        for v in [0.55, 0.98, 1., 1.1] {
            let kleur = variant(rgb, v, 1.);
            assert!(kleur.min_element() >= 0. && kleur.max_element() <= 1.);
            if rgb.min_element() == rgb.max_element() {
                assert_eq!(kleur.min_element(), kleur.max_element())
            }
        }
        assert!((variant(rgb, 1., 1.) - rgb).length() < 0.003, "{k}");
    }
}

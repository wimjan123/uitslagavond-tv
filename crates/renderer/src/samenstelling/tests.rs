use std::time::Duration;

use super::*;
use gedeeld::camera::Camerastand;
use gedeeld::zaalprofiel::standaard;
use glam::Vec3;

/// Een Zaal zonder vormen: genoeg om te rekenen, zonder videokaart.
fn zaal() -> Zaal {
    let profiel = standaard();
    let scherp = profiel.stoelen.iter().map(|s| crate::camera::assen(s.positie)).collect();
    let lamp = Lamp {
        kind: heaven_asset::LampKind::Sphere,
        at: Vec3::Z,
        ahead: Vec3::NEG_Z,
        power: Vec3::ONE,
        radius: 0.1,
        reach: 5.0,
        shadow: true,
        people_only: false,
        mirrored: 1.0,
        housing: 0.0,
    };
    Zaal { profiel, dingen: vec![], schil: vec![], scherp, lampen: vec![lamp] }
}

struct Proef {
    zaal: Zaal,
    volging: Volging,
    klok: Beeldklok,
    getekend: Getekend,
    stand: Camerastand,
    snede: u32,
    streken: Vec<Stroke>,
}

impl Proef {
    fn nieuw() -> Self {
        let (zaal, klok, mut volging) = (zaal(), Beeldklok::default(), Volging::default());
        volging.volg(&zaal.profiel, &Stand::default(), Rol::Ether, &klok);
        let stand = zaal.profiel.standpunt("A").unwrap().stand;
        Self { zaal, volging, klok, getekend: Getekend::default(), stand, snede: 0, streken: vec![] }
    }

    fn beeld(&mut self) -> Samengesteld {
        self.klok.stap(Duration::from_millis(20));
        let punt = Camerapunt { stand: self.stand, snede: self.snede, wereld: Wereld::Zaal, provincie: None, feed: None };
        let mut beeld = self.volging.beeld(&self.zaal, punt, [1920, 1080], &self.klok);
        beeld.frame.words.extend(self.streken.iter().cloned());
        Samengesteld::Zaal(beeld)
    }

    /// Kiest wat er te tekenen is, en geeft ook of het een knip is.
    fn kies(&mut self) -> (Werk, bool) {
        let mut b = self.beeld();
        (self.getekend.kies(&mut b), b.frame().cut)
    }

    fn tot_rust(&mut self) {
        for _ in 0..=TOT_RUST + 1 {
            self.kies();
        }
        assert_eq!(self.kies(), (Werk::Niets, false));
    }
}

fn vlak(rood: f32) -> Stroke {
    let rect = Rect::new(Vec2::ZERO, Vec2::splat(100.0));
    Stroke::Card { rect, radii: [0.0; 4], fill: Fill::Ink([rood, 0.0, 0.0, 1.0]), border: None }
}

#[test]
fn een_stille_zaal_rekent_door_tot_hij_rustig_is_en_blijft_dan_staan() {
    let mut p = Proef::nieuw();
    assert_eq!(p.kies(), (Werk::Alles, true));
    for _ in 0..TOT_RUST {
        assert_eq!(p.kies(), (Werk::Alles, false));
    }
    assert_eq!(p.kies(), (Werk::Niets, false));
    // een Graphic die beweegt, laat de Zaal staan
    p.streken = vec![vlak(0.5)];
    assert_eq!(p.kies(), (Werk::ZaalBlijft, false));
    assert_eq!(p.kies(), (Werk::Niets, false));
}

#[test]
fn elke_verandering_aan_de_zaal_zelf_rekent_opnieuw() {
    let mut p = Proef::nieuw();
    p.tot_rust();
    p.stand.positie[0] += 0.001;
    assert_eq!(p.kies(), (Werk::Alles, false), "de camera");
    p.tot_rust();
    p.snede += 1;
    assert_eq!(p.kies(), (Werk::Alles, true), "een knip, ook naar dezelfde plek");
    p.tot_rust();
    let s = Stand { stoelkleuren: vec!["#d4202c".parse().unwrap(); 150], ..Stand::default() };
    p.volging.volg(&p.zaal.profiel, &s, Rol::Ether, &p.klok);
    p.kies();
    assert_eq!(p.kies(), (Werk::Alles, false), "de Stoelen");
    p.klok.stap(Duration::from_secs(60));
    p.tot_rust();
    // de onscherpte achter Zaal donker zit in het beeld van de Zaal
    let mut b = p.beeld();
    let wereld = crate::layout2d::Wereldbeeld { onscherp_px: 10.0, verzadiging: 0.8, stops: -1.0 };
    graphic::pas_zaal_aan(&wereld, b.frame_mut(), [1920, 1080]);
    assert_eq!(p.getekend.kies(&mut b), Werk::Alles, "de wereld achter een Graphic");
}

#[test]
fn na_een_beeld_zonder_zaal_is_een_andere_zaal_een_knip_en_dezelfde_niet() {
    let mut p = Proef::nieuw();
    p.tot_rust();
    let ander = || Samengesteld::Ander(Frame { base: Base::Clear(LEEG), ..Default::default() });
    assert_eq!(p.getekend.kies(&mut ander()), Werk::Alles);
    assert_eq!(p.getekend.kies(&mut ander()), Werk::Niets);
    assert_eq!(p.kies(), (Werk::ZaalBlijft, false), "de bewaarde Zaal klopt nog");
    p.getekend.kies(&mut ander());
    p.stand.positie[0] += 1.0;
    assert_eq!(p.kies(), (Werk::Alles, true));
    assert_eq!(p.kies(), (Werk::Alles, false));
}

#[test]
fn dunne_lijnen_stabiliseren_alleen_bij_een_vast_beeld() {
    let mut p = Proef::nieuw();
    let mut b = p.beeld();
    let Samengesteld::Zaal(ref mut zaal) = b else { unreachable!() };
    p.getekend.volg_zaal(zaal);
    assert!(!zaal.frame.stationary);
    zaal.frame.cut = false;
    p.getekend.volg_zaal(zaal);
    assert!(zaal.frame.stationary);
    zaal.stoelen[0].kleur = Vec3::ONE;
    p.getekend.volg_zaal(zaal);
    assert!(zaal.frame.stationary, "een andere bekleding gaat via repaint");
    zaal.frame.camera.eye.x += 0.001;
    p.getekend.volg_zaal(zaal);
    assert!(!zaal.frame.stationary);
    zaal.frame.lamps[0].power *= 0.9;
    p.getekend.volg_zaal(zaal);
    assert!(!zaal.frame.stationary);
    zaal.vloer.voeten.push(Vec2::ONE);
    p.getekend.volg_zaal(zaal);
    assert!(!zaal.frame.stationary);
    zaal.frame.fades.push((1..2, 0.25));
    p.getekend.volg_zaal(zaal);
    assert!(!zaal.frame.stationary);
    p.getekend.volg_zaal(zaal);
    assert!(zaal.frame.stationary);
    zaal.frame.cut = true;
    p.getekend.volg_zaal(zaal);
    assert!(!zaal.frame.stationary);
}

#[test]
fn na_een_mislukt_beeld_begint_alles_opnieuw() {
    let mut p = Proef::nieuw();
    p.tot_rust();
    p.getekend.vergeet();
    assert_eq!(p.kies(), (Werk::Alles, true));
    assert_eq!(p.kies(), (Werk::Alles, false));
}

#[test]
fn een_geleende_kant_laat_een_stil_beeld_staan_en_begint_bij_de_volgende_verandering_opnieuw() {
    let mut p = Proef::nieuw();
    p.tot_rust();
    p.getekend.geleend();
    assert_eq!(p.kies(), (Werk::Niets, false), "wat verstuurd is, klopt nog");
    // een andere tekst zou op een rustige Zaal alleen de streken kosten, maar de Zaal eronder is nu van een ander
    p.streken = vec![vlak(1.0)];
    assert_eq!(p.kies(), (Werk::Alles, true));
    for _ in 0..TOT_RUST {
        assert_eq!(p.kies(), (Werk::Alles, false));
    }
    assert_eq!(p.kies(), (Werk::Niets, false));
}

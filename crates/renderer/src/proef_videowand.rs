//! Proeven met echte beelden van de Videowand-Renderer (#74): de rol Videowand zonder venster,
//! met gesimuleerde aanraking. Een tik wordt een Opdracht; de proef voert die uit zoals de server
//! en geeft de nieuwe Stand terug aan de Renderer. Ze hebben Vulkan nodig (een GPU of lavapipe):
//!
//!     cargo test -p renderer -- --ignored proef_videowand
//!
//! Met `UITSLAGAVOND_BEWIJS=<map>` slaan ze hun beelden op.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use bevy::input::touch::{TouchInput, TouchPhase};
use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use gedeeld::kaart::{self, DIKTE};
use gedeeld::kamer::Fractie;
use gedeeld::onderdeel::Onderdeel;
use gedeeld::videowand::Wandstand;
use gedeeld::{GenummerdeStand, Herkomst, Kaartmodus, Opdracht, Rol, Stand};

use crate::camera::{CameraPlugin, Camerabeelden, Cameraplekken};
use gedeeld::camera::{Camerabeeld, Camerapunt, Camerastand};
use crate::graphic::Bron;
use crate::proef_gpu::{neem, stap};
use crate::proef_provincie::{besluierd, bewaar, hex, pixels_als, ps_stand};
use crate::videowand::{Wanduitgang, tegel};
use crate::volging::Standen;
use crate::{BREEDTE, HOOGTE, Instelling, maak_app};

type Rgb = image::RgbImage;

const GLPVDA: &str = "#d0302b";

struct Wand {
    app: App,
    stand: Stand,
    volgnummer: u64,
    venster: Entity,
    /// Het tiknummer van de laatste camerastand die de proef als server stuurde.
    tik: u64,
}

impl Wand {
    fn nieuw() -> Self {
        let mut app = maak_app(&Instelling {
            rol: Rol::Videowand,
            zonder_venster: true,
            info: false,
            zaal: None,
            kopie: std::env::temp_dir().join("uitslagavond-proef-videowand"),
            bron: None,
        });
        app.add_plugins(CameraPlugin);
        app.add_message::<TouchInput>();
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(20)));
        app.finish();
        app.cleanup();
        let venster = app.world_mut().spawn_empty().id();
        let (stand, volgnummer) = ps_stand();
        let mut w = Wand { app, stand, volgnummer, venster, tik: 0 };
        // VOORBEELDGEGEVENS: een verzonnen Kabinet en een verzonnen Tweede Kamer
        w.doe(Opdracht::ZetKabinet { partijen: vec!["vvd".into(), "d66".into(), "cda".into()] });
        let fracties = [("v", "VVD", 34), ("d", "D66", 24), ("c", "CDA", 20), ("g", "GL-PvdA", 25), ("b", "BBB", 7)]
            .into_iter()
            .map(|(id, naam, zetels)| Fractie { id: id.into(), naam: naam.into(), afkorting: naam.into(), zetels })
            .collect();
        w.doe(Opdracht::LeesKamer { opgehaald: "nu".into(), peildatum: "2027-03-17".into(), kamerleden: vec![], fracties });
        w.geef_stand();
        w
    }

    fn doe(&mut self, o: Opdracht) {
        self.volgnummer += 1;
        let h = Herkomst { door: "Proef", volgnummer: self.volgnummer, tijd_ms: self.volgnummer * 1000 };
        self.stand.voer_uit(&o, &h).unwrap_or_else(|w| panic!("{o:?}: {w}"));
    }

    /// Geeft de Stand aan de Renderer, zoals de server na elke Opdracht, met de camera van de
    /// wand op zijn Kaart-Standpunt.
    fn geef_stand(&mut self) {
        let mut standen = self.app.world_mut().resource_mut::<Standen>();
        let vorige = standen.huidig.replace(GenummerdeStand { volgnummer: self.volgnummer, stand: self.stand.clone() });
        standen.vorige = vorige;
        let w = &self.stand.videowand;
        let letter = if w.stand == Wandstand::Meerderheid { kaart::NEDERLAND } else { w.standpunt.as_str() };
        let p = kaart::standpunten().iter().find(|s| s.letter == letter).unwrap();
        self.wandcamera(p.stand, p.provincie);
    }

    /// Stuurt een camerastand van de wand, zoals de server dat 100 keer per seconde doet.
    fn wandcamera(&mut self, stand: Camerastand, provincie: Option<Onderdeel>) {
        self.tik += 10;
        let punt = Camerapunt { stand, snede: 0, wereld: gedeeld::kaart::Wereld::Kaart, provincie };
        let beeld = Camerabeeld { tik: self.tik, ether: punt, voorbeeld: punt, opname: None, voorbeeld_rit: None, videowand: Some(punt) };
        self.app.world_mut().resource_mut::<Camerabeelden>().neem(beeld, Instant::now());
    }

    /// Waar de camera van de wand in de Renderer nu staat.
    fn camera(&self) -> Option<Camerastand> {
        self.app.world().resource::<Cameraplekken>().videowand.map(|p| p.stand)
    }

    fn stappen(&mut self, n: usize) {
        for _ in 0..n {
            stap(&mut self.app);
        }
    }

    /// Een vinger tikt op dit punt van het scherm; geeft de Opdrachten die de wand stuurde. De
    /// proef voert ze uit zoals de server en geeft de Stand terug.
    fn tik(&mut self, [x, y]: [f32; 2]) -> Vec<Opdracht> {
        self.app.world_mut().resource_mut::<Wanduitgang>().verstuurd.clear();
        for (phase, dx) in [(TouchPhase::Started, 0.0), (TouchPhase::Ended, 2.0)] {
            let t = TouchInput { phase, position: Vec2::new(x + dx, y), window: self.venster, force: None, id: 1 };
            self.app.world_mut().write_message(t);
        }
        self.stappen(1);
        let verstuurd = self.app.world().resource::<Wanduitgang>().verstuurd.clone();
        for o in &verstuurd {
            self.doe(o.clone());
        }
        self.geef_stand();
        verstuurd
    }

    /// Waar een labelpunt van een Provincie nu in het beeld van de wand staat.
    fn punt_van(&self, o: Onderdeel) -> [f32; 2] {
        let camera = self.camera().expect("de wand heeft een camera");
        let p = kaart::indeling().provincies.iter().find(|p| p.code == o).unwrap();
        let [x, z] = kaart::naar_kaart(p.labelpunt);
        let [nx, ny] = camera.in_beeld([x, DIKTE, z]).unwrap();
        [(nx + 1.0) / 2.0 * BREEDTE as f32, (1.0 - ny) / 2.0 * HOOGTE as f32]
    }

    fn beeld(&mut self, naam: &str) -> Rgb {
        let vak = Arc::new(Mutex::new(None));
        neem(&mut self.app, &vak);
        stap(&mut self.app);
        for _ in 0..20 {
            if let Some(b) = vak.lock().unwrap().take() {
                let b: Rgb = b.try_into_dynamic().unwrap().to_rgb8();
                bewaar(&b, naam);
                return b;
            }
            stap(&mut self.app);
        }
        panic!("geen opname")
    }

    fn kaartset(&mut self) -> &crate::kaart::Kaartset {
        let mut q = self.app.world_mut().query::<&crate::kaart::Kaartset>();
        q.iter(self.app.world()).find(|s| s.bron == Bron::Videowand).expect("Kaartset van de Videowand")
    }
}

#[test]
#[ignore = "heeft Vulkan nodig (GPU of lavapipe)"]
fn proef_videowand_een_tik_op_utrecht_zoomt_in_met_de_ps_zetelbalk() {
    let mut w = Wand::nieuw();
    w.stappen(60);
    let nl = w.beeld("videowand-kaart-nederland.png");
    assert_eq!(w.kaartset().dekking, 1.0, "de wand toont de Kaart");
    assert_eq!(w.kaartset().labels.iter().filter(|l| l.zichtbaar).count(), 12, "heel Nederland met 12 labels");
    // een prognose: GL-PvdA met de sluier van cijfers die nog niet zeker zijn
    assert!(pixels_als(&nl, (0, 0, 1920, 1080), besluierd(GLPVDA), 18) > 1_500, "Utrecht kleurt naar GL-PvdA");

    // De Presentator tikt op Utrecht.
    let utrecht = w.punt_van(Onderdeel::PV26);
    assert_eq!(w.tik(utrecht), [Opdracht::TikVideowandProvincie { provincie: Some(Onderdeel::PV26) }]);
    // De server zoomt (ADR 0002); de wand volgt zijn camerastanden. Halverwege: onderweg.
    let begin = kaart::standpunten().iter().find(|s| s.letter == kaart::NEDERLAND).unwrap().stand;
    let eind = kaart::standpunten().iter().find(|s| s.letter == "kaart-PV26").unwrap().stand;
    let onderweg = kaart::tussen(&begin, &eind, 0.5);
    w.wandcamera(onderweg, Some(Onderdeel::PV26));
    w.stappen(40);
    assert_eq!(w.camera(), Some(onderweg), "de wand volgt de camera van de server");
    w.wandcamera(eind, Some(Onderdeel::PV26));
    w.stappen(160);
    assert_eq!(w.camera(), Some(eind));
    let b = w.beeld("videowand-kaart-utrecht.png");
    let zichtbaar: Vec<_> = w.kaartset().labels.iter().filter(|l| l.zichtbaar).map(|l| l.provincie).collect();
    assert_eq!(zichtbaar, [Onderdeel::PV26], "ingezoomd op Utrecht");
    let legenda = w.kaartset().legenda.as_ref().map(|(_, p)| p.y);
    assert_eq!(legenda, Some(gedeeld::kaartbeeld::LEGENDA_BOVEN), "de legenda staat bovenin, niet over Utrecht");
    let balk = pixels_als(&b, (96, 838, 1728, 52), hex(GLPVDA), 18);
    assert!(balk > 3000, "de PS-zetelbalk onderin met GL-PvdA vooraan: {balk} pixels");
    let provincie = pixels_als(&b, (0, 0, 1920, 640), besluierd(GLPVDA), 18);
    assert!(provincie > 20_000, "Utrecht groot in beeld: {provincie} pixels");

    // Hoekknop Sterkte: de grootste Partij van Utrecht (GL-PvdA) per gemeente.
    let sterkte = crate::videowand::modusknop(1).midden();
    assert_eq!(w.tik(sterkte), [Opdracht::TikVideowandKaartmodus { modus: Kaartmodus::Partijsterkte }]);
    w.stappen(120);
    w.beeld("videowand-kaart-utrecht-sterkte.png");
    assert_eq!(w.stand.videowand.kaartbeeld.partij.as_deref(), Some("glpvda"));

    // Naast de Kaart tikken: terug naar heel Nederland, zonder zetelbalk. Met de lange lens staat
    // er rond Utrecht veel land in beeld: zoek een plek op zee, niet onder een knop.
    let ingezoomd = w.camera().expect("camera van de wand");
    let zee = (0..48 * 22)
        .map(|i| [20.0 + (i % 48) as f32 * 40.0, 20.0 + (i / 48) as f32 * 30.0])
        .find(|&p| {
            crate::videowand::kaarttreffer(&ingezoomd, p, Some(Onderdeel::PV26)).is_none()
                && !crate::videowand::NL_KNOP.bevat(p)
                && !(0..4).any(|k| crate::videowand::modusknop(k).bevat(p))
                && p[1] < 600.0
        })
        .expect("een plek naast de Kaart");
    assert_eq!(w.tik(zee), [Opdracht::TikVideowandProvincie { provincie: None }]);
    w.stappen(160);
    let terug = w.beeld("videowand-kaart-terug.png");
    assert!(pixels_als(&terug, (96, 838, 1728, 52), hex(GLPVDA), 18) < 500, "geen zetelbalk meer");
    assert_eq!(w.kaartset().labels.iter().filter(|l| l.zichtbaar).count(), 12);

    // Vergrendeld: de wand stuurt niets.
    w.doe(Opdracht::VergrendelVideowand { aan: true });
    w.geef_stand();
    w.stappen(2);
    let utrecht = w.punt_van(Onderdeel::PV26);
    assert!(w.tik(utrecht).is_empty(), "vergrendeld stuurt een tik niets");
    w.beeld("videowand-kaart-vergrendeld.png");
}

#[test]
#[ignore = "heeft Vulkan nodig (GPU of lavapipe)"]
fn proef_videowand_meerderheid_met_tegels_tellers_en_herstel_kabinet() {
    let mut w = Wand::nieuw();
    w.doe(Opdracht::ZetVideowandStand { stand: Wandstand::Meerderheid });
    w.geef_stand();
    w.stappen(60);
    let m = w.stand.videowand_meerderheid();
    assert_eq!(m.tegels[0].sleutel, "glpvda");
    let voor = w.beeld("videowand-meerderheid-kabinet.png");

    // De Presentator tikt GL-PvdA erbij (de grootste tegel, linksboven).
    assert_eq!(w.tik(tegel(0).midden()), [Opdracht::TikVideowandPartij { partij: "glpvda".into() }]);
    w.stappen(10);
    let na = w.beeld("videowand-meerderheid.png");
    let m = w.stand.videowand_meerderheid();
    assert!(m.tegels[0].gekozen && m.ek > 38, "met GL-PvdA een meerderheid in de Eerste Kamer: {}", m.ek);
    // de gekozen tegel krijgt de accentrand, de tegel zelf blijft op zijn plek
    let v = tegel(0);
    let accent = gedeeld::sjabloon::Stijl::default().kleuren.accent;
    let rand = (v.x as u32, v.y as u32, v.b as u32, 4);
    let kleur = [accent.r, accent.g, accent.b];
    assert!(pixels_als(&na, rand, kleur, 30) > pixels_als(&voor, rand, kleur, 30) + 200, "accentrand om GL-PvdA");

    assert_eq!(w.tik(crate::videowand::HERSTEL_KNOP.midden()), [Opdracht::TikVideowandHerstelKabinet]);
    assert!(w.stand.videowand.partijen.is_none());
}

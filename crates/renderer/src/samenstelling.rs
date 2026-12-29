//! De ene plek waar een beeld wordt samengesteld: onderop de Zaal, dan de Kaart, dan de studio, dan de Graphic, en
//! bovenop de donkere doek van een overvloeier.
//!
//! Een [`Samensteller`] is het beeld van één camera in de tijd: de Ether (ook de Reserve), het Voorbeeld of de Videowand.
//! Hij kent de videokaart niet. Zo gebruikt een uitgang hem:
//!
//! 1. Laad één keer de [`Middelen`].
//! 2. Geef elke nieuwe Stand aan [`Samensteller::volg`], na de stap van de [`Beeldklok`].
//! 3. Roep elk beeld [`Samensteller::stap`] aan, dan [`Middelen::studios`] met wat eruit komt van alle beelden op deze
//!    uitgang, en dan [`Samensteller::beeld`].
//! 4. Vraag [`Getekend::kies`] wat er te tekenen is, en teken het met [`Samengesteld::teken`].

use std::path::{Path, PathBuf};

use anyhow::Result;
use gedeeld::ar::Trackingmelding;
use gedeeld::camera::{Camerapunt, Standpunt};
use gedeeld::kaart::Wereld;
use gedeeld::sjabloon::LETTER_GEWOON;
use gedeeld::{GenummerdeStand, Rol, Stand};
use glam::Vec2;
use heaven_asset::{Fill, Ink, Rect, Stroke};
use heaven_render::{Base, Blending, Canvas, Frame, ImageId, Lamp, PassId, Scene, Timing};

use crate::app::Uitgang;
use crate::ar::{self, Ar, Studiobeeld, Studiomoment, Uitzicht};
use crate::bestanden::{Bestanden, Bron};
use crate::graphic::{self, Beeldmoment, Graphicdeel};
use crate::kaart::{Kaart, Kaartmiddelen, Kaartmoment, Overvloei, Wissel};
use crate::klok::Beeldklok;
use crate::layout2d::{Laag, Moment};
use crate::videowand::Videowand;
use crate::zaal::{Beeld, Volging, Zaal};

/// De kleur als er geen Zaal, Kaart of studio is.
pub const LEEG: Ink = [13.0 / 255.0, 18.0 / 255.0, 32.0 / 255.0, 1.0];

/// Wat elk beeld van één uitgang deelt op de videokaart.
pub struct Middelen {
    pub bestanden: Bestanden,
    glasplaten: PassId,
    kaart: Kaartmiddelen,
    studio: Option<Ar>,
    /// Zo groot als het beeld, voor een Kaart en een studio die overvloeien. Ze staan er altijd, zodat een overvloeier
    /// midden in de uitzending niets hoeft te maken.
    kaartdoek: ImageId,
    studiodoek: Option<ImageId>,
    maat: [u32; 2],
}

impl Middelen {
    /// `kopie` en `bron` zijn voor de [`Bestanden`].
    pub fn laad(uit: &mut Uitgang, maat: [u32; 2], kopie: PathBuf, bron: Option<Bron>) -> Result<Self> {
        let (gpu, r) = uit.kaart();
        Ok(Self {
            bestanden: Bestanden::new(kopie, bron),
            glasplaten: graphic::laad_glasplaten(gpu, r)?,
            kaart: Kaartmiddelen::laad(r, gpu)?,
            studio: None,
            kaartdoek: r.canvas(gpu, maat)?,
            studiodoek: None,
            maat,
        })
    }

    /// Voor een uitgang die ook de studio toont. Zonder Studiopakket staat het AR-paneel in een lege ruimte.
    pub fn laad_studio(&mut self, uit: &mut Uitgang, pakket: Option<&Path>) -> Result<()> {
        let (gpu, r) = uit.kaart();
        self.studio = Some(Ar::open(r, gpu, pakket, self.kaart.land)?);
        self.studiodoek = Some(r.canvas(gpu, self.maat)?);
        Ok(())
    }

    /// De studio van elk uitzicht op deze uitgang. Teken elk beeld waar iets voor terugkomt: tekst en vormen gaan er maar
    /// één keer in mee.
    pub fn studios(
        &mut self,
        uit: &mut Uitgang,
        stand: Option<&GenummerdeStand>,
        klok: &Beeldklok,
        volgende: Option<Camerapunt>,
        uitzichten: &[Uitzicht],
    ) -> Result<Vec<Option<Studiobeeld>>> {
        let (Some(ar), Some(stand)) = (&mut self.studio, stand) else { return Ok(vec![None; uitzichten.len()]) };
        let (gpu, r) = uit.kaart();
        let moment = Studiomoment { stand, klok, beelden: &self.bestanden.beelden, volgende };
        ar.teken(r, gpu, &mut self.bestanden.kast, &moment, uitzichten)
    }

    /// Of alles er is voor een beeld in deze wereld: bestanden van de server, en in de studio haar eigen beelden.
    pub fn compleet(&self, wereld: Wereld) -> bool {
        !self.bestanden.onderweg() && (wereld != Wereld::Studio || self.studio.as_ref().is_none_or(Ar::geladen))
    }

    /// Hoe goed de tracking de camera in de Ether volgt, als de server dat nog niet weet.
    pub fn trackingmelding(&mut self) -> Option<Option<Trackingmelding>> {
        self.studio.as_mut()?.melding()
    }
}

/// Wat er in één beeld van buiten komt.
#[derive(Clone, Copy, Debug)]
pub struct Tijdstip<'a> {
    pub klok: &'a Beeldklok,
    /// De uitzendtijd van de server in seconden, alleen voor wat eindeloos beweegt.
    pub uitzendtijd: f64,
    /// Waar de camera van dit beeld staat; zonder: waar hij het laatst stond.
    pub punt: Option<Camerapunt>,
}

/// Het beeld van één camera in de tijd.
pub struct Samensteller {
    rol: Rol,
    /// Wat er zonder Zaal, Kaart of studio achter de Graphic staat.
    pub leeg: Ink,
    pub(crate) zaal: Volging,
    laag: Laag,
    kaart: Kaart,
    overvloei: Overvloei,
    wand: Option<Videowand>,
    punt: Option<Camerapunt>,
    /// Waar de camera het laatst in de Zaal stond: daar blijft hij als de Zaal wegvloeit.
    zaalpunt: Option<Camerapunt>,
    /// Een Graphic die pas in beeld mag als het land geland is.
    wacht: Option<Box<Stand>>,
    /// Wat [`Samensteller::stap`] voor dit beeld uitrekende.
    nu: Option<Beeldstap>,
}

struct Beeldstap {
    punt: Camerapunt,
    wissel: Wissel,
    graphic: Graphicdeel,
    /// Hoe dekkend de studio over de Kaart en de Zaal ligt.
    studio: f32,
}

impl Samensteller {
    pub fn nieuw(rol: Rol) -> Self {
        Self {
            rol,
            leeg: LEEG,
            zaal: Volging::default(),
            laag: if rol == Rol::Voorbeeld { Laag::voorbeeld() } else { Laag::ether() },
            kaart: Kaart::nieuw(rol),
            overvloei: Overvloei::default(),
            wand: (rol == Rol::Videowand).then(Videowand::default),
            punt: None,
            zaalpunt: None,
            wacht: None,
            nu: None,
        }
    }

    /// Roep aan bij elke nieuwe Stand, hooguit één keer per beeld. De eerste Stand staat er meteen.
    pub fn volg(&mut self, stand: &Stand, klok: &Beeldklok) {
        let profiel = &stand.zaalprofiel;
        if let Some(wand) = &mut self.wand {
            self.zaal.avond.volg(stand, self.rol, klok);
            return wand.volg(stand, profiel, klok);
        }
        if self.rol != Rol::Voorbeeld {
            // de Stand is de camera een paar tikken voor
            self.overvloei.volg(stand, self.punt.map_or(Wereld::Zaal, |p| p.wereld), klok);
        }
        self.zaal.volg(profiel, stand, self.rol, klok);
        self.kaart.volg(stand, profiel);
        self.wacht = None;
        if self.overvloei.nu(klok).graphic_wacht() {
            self.wacht = Some(Box::new(stand.clone()));
        } else {
            self.volg_graphic(stand, klok);
        }
    }

    fn volg_graphic(&mut self, stand: &Stand, klok: &Beeldklok) {
        if let Err(fout) = self.laag.volg(stand, &stand.zaalprofiel, klok) {
            eprintln!("ERROR {fout}");
        }
    }

    /// Eén beeld verder. Geeft wat dit beeld van de studio ziet, voor [`Middelen::studios`]; de Videowand ziet haar nooit.
    pub fn stap(&mut self, nu: &Tijdstip, middelen: &mut Middelen, zaal: Option<&Zaal>) -> Option<Uitzicht> {
        self.punt = nu.punt.or(self.punt);
        let punt = self.punt.unwrap_or_else(|| Camerapunt {
            stand: zaal.and_then(|z| z.profiel.standpunt("A")).map_or_else(|| Standpunt::vaste()[0].stand, |a| a.stand),
            snede: 0,
            wereld: Wereld::Zaal,
            provincie: None,
            feed: None,
        });
        if punt.wereld == Wereld::Zaal {
            self.zaalpunt = Some(punt);
        }
        let wissel = self.overvloei.nu(nu.klok);
        let kaartmoment = Kaartmoment { klok: nu.klok, uitzendtijd: nu.uitzendtijd, punt, wissel };
        if let Some(wand) = &mut self.wand {
            wand.stap(&kaartmoment);
            return None;
        }
        self.kaart.stap(&kaartmoment);
        if !wissel.graphic_wacht()
            && let Some(stand) = self.wacht.take()
        {
            self.volg_graphic(&stand, nu.klok);
        }
        let moment = Beeldmoment {
            klok: nu.klok,
            uitzendtijd: nu.uitzendtijd,
            maat: middelen.maat,
            opbouw: self.zaal.opbouw(),
            glasplaten: middelen.glasplaten,
        };
        let graphic = graphic::teken(&self.laag, &mut middelen.bestanden, &moment);
        let studio = wissel.dekking(Wereld::Studio, punt.wereld == Wereld::Studio);
        let uitzicht = Uitzicht {
            bron: if self.rol == Rol::Voorbeeld { ar::Bron::Klaar } else { ar::Bron::Ether },
            punt,
            te_zien: studio > 0.0 && !graphic.bedekt,
            sprong: wissel.sprong(),
            maat: middelen.maat,
        };
        self.nu = Some(Beeldstap { punt, wissel, graphic, studio });
        Some(uitzicht)
    }

    /// Het beeld van de laatste [`Samensteller::stap`], met de studio die erbij hoort.
    pub fn beeld(
        &mut self,
        nu: &Tijdstip,
        middelen: &mut Middelen,
        zaal: Option<&Zaal>,
        studio: Option<Studiobeeld>,
    ) -> Samengesteld {
        let maat = middelen.maat;
        if let Some(wand) = &self.wand {
            let m = Moment {
                klok: nu.klok,
                uitzendtijd: nu.uitzendtijd,
                breedte: maat[0],
                beelden: &middelen.bestanden.beelden,
                glasplaten: Some(middelen.glasplaten),
                opbouw: None,
            };
            let mut frame = Frame { blending: Blending::Light, ..Default::default() };
            let doek = Some(middelen.kaartdoek);
            wand.zet_in(&mut frame, &middelen.kaart, &mut middelen.bestanden.kast, &m, maat, doek);
            self.zaal.avond.teken(&mut frame, &mut middelen.bestanden.kast, maat[0], nu.klok.nu(), true);
            return Samengesteld::Ander(frame);
        }
        let leeg = |inkt| Samengesteld::Ander(Frame { base: Base::Clear(inkt), blending: Blending::Light, ..Default::default() });
        let Some(Beeldstap { punt, wissel, graphic, studio: studiodekking }) = self.nu.take() else { return leeg(self.leeg) };

        // Wat onder iets ligt dat het hele beeld vult, hoeft niet mee te rekenen.
        let studio_dekt = studio.as_ref().is_some_and(|s| !s.vraagt_doek(studiodekking));
        let kaart_te_zien = !graphic.bedekt && !studio_dekt;
        let zaal_te_zien = kaart_te_zien && self.kaart.dekking() < 1.0 && wissel.zaal_te_zien(punt.wereld);
        let mut beeld = match (zaal, self.zaalpunt) {
            (Some(zaal), Some(punt)) if zaal_te_zien => {
                let mut beeld = self.zaal.beeld(zaal, punt, maat, nu.klok);
                graphic::pas_zaal_aan(&graphic.wereld, &mut beeld.frame, maat);
                // Hier komen `frame.next`, de camera die klaarstaat, en `frame.leaving`, de lampen die zacht verdwijnen,
                // zodra de engine ze heeft. Neem ze dan ook op in `Zaalafdruk`: zij laten de Zaal doorrekenen.
                Samengesteld::Zaal(beeld)
            }
            _ => leeg(self.leeg),
        };
        let frame = beeld.frame_mut();
        if kaart_te_zien {
            let kaart = self.kaart.teken(&middelen.kaart, &mut middelen.bestanden.kast, maat, graphic.wereld.onscherp_px);
            kaart.zet_in(frame, Some(middelen.kaartdoek));
        }
        if let Some(studio) = studio.filter(|_| !graphic.bedekt) {
            studio.zet_in(frame, middelen.studiodoek, studiodekking);
        }
        graphic.over(frame);
        self.zaal.avond.teken(frame, &mut middelen.bestanden.kast, maat[0], nu.klok.nu(), false);
        if let Some(inkt) = wissel.doek().filter(|_| self.rol != Rol::Voorbeeld) {
            let rect = Rect::new(Vec2::ZERO, Vec2::from_array(maat.map(|m| m as f32)));
            frame.words.push(Stroke::Card { rect, radii: [0.0; 4], fill: Fill::Ink(inkt), border: None });
        }
        beeld
    }
}

/// Een beeld dat klaar is om te tekenen.
pub enum Samengesteld {
    /// Met de Zaal eronder.
    Zaal(Beeld),
    Ander(Frame),
}

impl Samengesteld {
    pub fn frame(&self) -> &Frame {
        match self {
            Samengesteld::Zaal(beeld) => &beeld.frame,
            Samengesteld::Ander(frame) => frame,
        }
    }

    pub fn frame_mut(&mut self) -> &mut Frame {
        match self {
            Samengesteld::Zaal(beeld) => &mut beeld.frame,
            Samengesteld::Ander(frame) => frame,
        }
    }

    /// Een regel linksboven, voor proeven.
    pub fn met_info(&mut self, tekst: String, middelen: &Middelen) {
        let schaal = middelen.maat[0] as f32 / 1920.0;
        self.frame_mut().words.push(Stroke::Write {
            text: tekst,
            font: middelen.bestanden.kast.nummer(LETTER_GEWOON),
            em: 24.0 * schaal,
            at: Vec2::new(48.0, 58.0) * schaal,
            apart: 0.0,
            ink: [1.0, 1.0, 1.0, 0.8],
        });
    }

    pub fn teken(&mut self, uit: &mut Uitgang, werk: Werk) -> Result<Vec<Timing>> {
        match self {
            Samengesteld::Zaal(beeld) => uit.teken(beeld, werk != Werk::Alles),
            Samengesteld::Ander(frame) => uit.ander_beeld(frame),
        }
    }
}

/// Zo veel beelden rekent de Zaal nog door nadat er niets meer verandert: dan is de ruis weg en is elke textuur scherp.
const TOT_RUST: u32 = 50;

/// Wat er voor dit beeld te tekenen is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Werk {
    /// Hetzelfde als wat er al staat.
    Niets,
    /// De Zaal staat stil; alleen wat eroverheen ligt is anders.
    ZaalBlijft,
    Alles,
}

/// Wat er het laatst op een uitgang getekend is.
#[derive(Default)]
pub struct Getekend {
    zaal: Option<Zaalafdruk>,
    stoelen: Vec<crate::zaal::Leer>,
    /// Zoveel beelden is de Zaal al hetzelfde.
    gelijk: u32,
    /// Het vorige beeld was zonder de Zaal: zij heeft geen beeld van net hiervoor.
    zonder_zaal: bool,
    /// Het vorige beeld is mislukt: begin met een knip.
    knip: bool,
    /// Iets anders tekende intussen op deze kant ([`Getekend::geleend`]).
    geleend: bool,
    overig: Option<Overig>,
}

/// De Zaal zonder de bekleding. De engine volgt het overschilderen van Stoelen per pixel.
#[derive(PartialEq)]
struct Zaalafdruk {
    camera: [f32; 10],
    lampen: Vec<(heaven_asset::LampKind, [f32; 13], bool, bool)>,
    schil: Vec<(std::ops::Range<u64>, f32)>,
    afwerking: heaven_render::Finish,
    vloer: crate::zaal::Vloer,
    licht: [f32; 3],
}

impl Zaalafdruk {
    fn van(b: &Beeld) -> Self {
        let (c, lens) = (&b.frame.camera, b.frame.camera.lens);
        let ([x, y, z], [i, j, k, w]) = (c.eye.to_array(), c.turn.to_array());
        let lamp = |l: &Lamp| {
            let ([x, y, z], [i, j, k], [r, g, b]) = (l.at.to_array(), l.ahead.to_array(), l.power.to_array());
            (l.kind, [x, y, z, i, j, k, r, g, b, l.radius, l.reach, l.mirrored, l.housing], l.shadow, l.people_only)
        };
        Self {
            camera: [x, y, z, i, j, k, w, c.width, lens.map_or(0.0, |l| l.fstop), lens.map_or(0.0, |l| l.focus)],
            lampen: b.frame.lamps.iter().map(lamp).collect(),
            schil: b.frame.fades.clone(),
            afwerking: b.frame.finish,
            vloer: b.vloer.clone(),
            licht: [b.dim, b.neutraal, b.nabij],
        }
    }
}

/// Alles behalve de Zaal.
struct Overig {
    streken: Vec<Stroke>,
    doeken: Vec<Canvas>,
    onder: Onder,
    scenes: Vec<(ImageId, Scene)>,
}

enum Onder {
    Zaal,
    Kleur(Ink),
    Scene(Scene),
}

impl Overig {
    fn van(b: &Samengesteld) -> Self {
        let f = b.frame();
        let mut scenes: Vec<_> = f.canvas_scenes.iter().map(|(id, scene)| (*id, scene.clone())).collect();
        scenes.sort_by_key(|(id, _)| *id);
        let onder = match &f.base {
            _ if matches!(b, Samengesteld::Zaal(_)) => Onder::Zaal,
            Base::Unlit(scene) => Onder::Scene(scene.clone()),
            Base::Clear(inkt) => Onder::Kleur(*inkt),
            Base::Trace | Base::Keep => Onder::Zaal,
        };
        Self { streken: f.words.clone(), doeken: f.canvases.clone(), onder, scenes }
    }

    fn is(&self, andere: &Self) -> bool {
        let onder = match (&self.onder, &andere.onder) {
            (Onder::Zaal, Onder::Zaal) => true,
            (Onder::Kleur(a), Onder::Kleur(b)) => a == b,
            (Onder::Scene(a), Onder::Scene(b)) => zelfde_scene(a, b),
            _ => false,
        };
        onder
            && self.streken == andere.streken
            && self.doeken == andere.doeken
            && self.scenes.len() == andere.scenes.len()
            && self.scenes.iter().zip(&andere.scenes).all(|(a, b)| a.0 == b.0 && zelfde_scene(&a.1, &b.1))
    }
}

fn zelfde_scene(a: &Scene, b: &Scene) -> bool {
    a.camera == b.camera
        && a.clear == b.clear
        && a.draws.len() == b.draws.len()
        && a.draws
            .iter()
            .zip(&b.draws)
            .all(|(a, b)| (a.shader, a.mesh, a.images) == (b.shader, b.mesh, b.images) && a.data == b.data)
}

impl Getekend {
    /// Vergelijkt dit beeld met wat er staat. Na elke keuze behalve [`Werk::Niets`] moet het beeld ook getekend worden.
    pub fn kies(&mut self, b: &mut Samengesteld) -> Werk {
        let overig = Overig::van(b);
        let zelfde = self.overig.as_ref().is_some_and(|o| o.is(&overig));
        self.overig = Some(overig);
        let Samengesteld::Zaal(beeld) = b else {
            self.zonder_zaal = true;
            return if zelfde { Werk::Niets } else { Werk::Alles };
        };
        self.volg_zaal(beeld);
        if self.geleend && !(self.gelijk > TOT_RUST && zelfde) {
            self.geleend = false;
            beeld.frame.cut = true;
            beeld.frame.stationary = false;
            self.gelijk = 0;
            return Werk::Alles;
        }
        match (self.gelijk > TOT_RUST, zelfde) {
            (true, true) => Werk::Niets,
            (true, false) => Werk::ZaalBlijft,
            (false, _) => Werk::Alles,
        }
    }

    /// Laat de engine dunne lijnen zoals microfoons over meer beelden middelen.
    /// Bij beweging, ander licht of een andere vloer moet hij meteen weer kunnen volgen.
    pub fn volg_zaal(&mut self, beeld: &mut Beeld) {
        beeld.frame.cut |= std::mem::take(&mut self.knip);
        let afdruk = Zaalafdruk::van(beeld);
        let vast = self.zaal.as_ref() == Some(&afdruk) && !beeld.frame.cut;
        let stil = vast && self.stoelen == beeld.stoelen;
        let terug = std::mem::take(&mut self.zonder_zaal);
        beeld.frame.cut |= terug && !stil;
        beeld.frame.stationary = vast && !terug;
        self.gelijk = if stil { self.gelijk.saturating_add(1) } else { 0 };
        self.zaal = Some(afdruk);
        self.stoelen.clone_from(&beeld.stoelen);
    }

    /// Zoveel beelden is de Zaal al hetzelfde.
    pub fn gelijk(&self) -> u32 {
        self.gelijk
    }

    /// Een ander beeld gebruikte deze kant. Wat al verstuurd is, klopt nog; pas bij de volgende verandering begint de Zaal
    /// opnieuw, want haar vorige beelden zijn niet meer van haar.
    pub fn geleend(&mut self) {
        self.geleend = true;
    }

    /// Het tekenen mislukte: het volgende beeld begint opnieuw.
    pub fn vergeet(&mut self) {
        *self = Self { knip: true, ..Self::default() };
    }
}

#[cfg(test)]
mod tests;

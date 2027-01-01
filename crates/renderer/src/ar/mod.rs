//! AR in de virtuele studio ([`gedeeld::ar`]): de derde wereld naast de Zaal en de Kaart.
//!
//! Achteraan staat het beeld van de studio, uit het Studiopakket of van een Bewegende camera. Daarvoor staan het AR-paneel
//! op de tafel, of het Podiumbeeld met de hele studio. Elk punt van het studiobeeld heeft zijn echte afstand, dus een
//! schouder of een glas voor het paneel dekt het vanzelf af. Is de tracking een Bewegende camera kwijt, dan verdwijnt het
//! paneel meteen: liever geen AR dan een paneel dat verkeerd staat.
//!
//! Zo gebruikt een uitgang het:
//!
//! 1. [`Ar::open`] één keer, met de map van het Studiopakket.
//! 2. [`Ar::teken`] elk beeld, nadat de [`Beeldklok`] een stap deed. Per [`Uitzicht`] komt er een [`Studiobeeld`] terug als
//!    er iets van de studio te zien is. Teken elk beeld dat terugkomt: tekst en vormen gaan er maar één keer in mee.
//! 3. Leg het met [`Studiobeeld::zet_in`] in het [`Frame`], na de Kaart en onder de Graphics.
//!
//! Wat er staat en beweegt is een rekensom zonder videokaart ([`set`] geeft een [`opzet`]); alleen dit bestand maakt er
//! tekeningen voor de engine van.

mod bord;
mod feed;
mod net;
mod opzet;
mod pakket;
mod paneel;
mod podium;
mod podiumset;
mod ruimte;
mod set;
mod vlucht;
mod vormen;
mod zetellijn;

#[cfg(test)]
mod proef;

use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;

use anyhow::Result;
use bytemuck::{Pod, Zeroable};
use gedeeld::ar::{LEDWAND_PX, Trackingmelding, Trackingstand};
use gedeeld::camera::Camerapunt;
use gedeeld::kaart::Wereld;
use gedeeld::{GenummerdeStand, Uitzendmodus};
use glam::{Mat4, Vec2, Vec3, Vec4, vec2};
use heaven_asset::{Fill, ImageId, Rect, Stroke};
use heaven_gpu::Gpu;
use heaven_render::{Base, Canvas, Frame, MeshId, Plane, Renderer, Scene, ShaderId, Unlit};

use crate::kaart::{Land, Landstaat};
use crate::klok::{Beeldklok, Beeldtijd};
use crate::layout2d::{Beeld, Beelden, Letterkast, Moment, teken_blokken};
use net::{Net, Rij};
use opzet::{Achter, Ding, Nieuw, Opzet, Soort, Vlakbeeld};
use pakket::{Pakket, Plaat};
use ruimte::Kijk;
use set::{Invoer, Middelen, Set};

pub use feed::Uitpakker;
pub use set::Bron;

/// De kleur achter een studio die nog geen beeld heeft.
const LEEG: gedeeld::Kleur = gedeeld::Kleur { r: 6, g: 9, b: 20 };
/// De kaart op de ledwand, in pixels. Niet breder dan het beeld zelf: dat zou meer ruimte op de kaart kosten.
const WANDKAART: [u32; 2] = [1920, 651];
/// Alleen de camera in beeld en die klaarstaat hebben hun beeld op de kaart.
const PLATEN: usize = 2;
/// Zo lang blijft een Bewegende camera nog draaien als niemand hem nodig heeft, in seconden.
const FEED_BLIJFT_S: f32 = 3.0;

/// Eén beeld van de uitgang waar de studio in kan staan.
#[derive(Clone, Copy, Debug)]
pub struct Uitzicht {
    pub bron: Bron,
    /// De camera van dit beeld, ook als die niet in de studio staat.
    pub punt: Camerapunt,
    /// Of er iets van de studio te zien is: haar dekking is groter dan 0.
    pub te_zien: bool,
    /// Tijdens de sprong tussen het paneel en de Kaart: hoeveel seconden het land onderweg is naar de Kaart. Terug naar de
    /// studio loopt dezelfde tijd achteruit ([`crate::kaart::Wissel::sprong`]).
    pub sprong: Option<f32>,
    /// In pixels.
    pub maat: [u32; 2],
}

/// Wat er op dit moment te tekenen is.
pub struct Studiomoment<'a> {
    pub stand: &'a GenummerdeStand,
    pub klok: &'a Beeldklok,
    pub beelden: &'a Beelden,
    /// De camera die klaarstaat, zodat hij er bij Take meteen is.
    pub volgende: Option<Camerapunt>,
}

/// De studio van één [`Uitzicht`], klaar voor de engine.
#[derive(Clone, Debug)]
pub struct Studiobeeld {
    pub(crate) paneel: bool,
    pub scene: Scene,
    /// Wat er vooraf getekend moet worden, in deze volgorde.
    pub canvassen: Vec<Canvas>,
    pub canvasscenes: HashMap<ImageId, Scene>,
    maat: [u32; 2],
    /// Bij de sprong ligt de Kaart eronder.
    doorzichtig: bool,
}

impl Studiobeeld {
    /// Of dit beeld een doek nodig heeft: als de studio overvloeit, of als het land van of naar de Kaart vliegt.
    pub fn vraagt_doek(&self, dekking: f32) -> bool {
        dekking < 1.0 || self.doorzichtig
    }

    /// Zet de studio in het beeld, over wat er al in `frame` staat. Vult zij het hele beeld, dan komt zij in de plaats van
    /// wat eronder ligt. Anders gaat zij eerst naar `doek`: een eigen canvas van dit beeld, met dezelfde maat
    /// ([`Studiobeeld::vraagt_doek`]). Meng de streken van het beeld als licht.
    pub fn zet_in(self, frame: &mut Frame, doek: Option<ImageId>, dekking: f32) {
        let doek = doek.filter(|_| self.vraagt_doek(dekking));
        frame.canvases.extend(self.canvassen);
        frame.canvas_scenes.extend(self.canvasscenes);
        let Some(doek) = doek else {
            frame.base = Base::Unlit(self.scene);
            return;
        };
        frame.canvases.push(Canvas { image: doek, strokes: Vec::new() });
        frame.canvas_scenes.insert(doek, self.scene);
        let rect = Rect::new(Vec2::ZERO, vec2(self.maat[0] as f32, self.maat[1] as f32));
        let fill = Fill::Image { image: doek, part: Rect::new(Vec2::ZERO, Vec2::ONE), ink: [1.0, 1.0, 1.0, dekking] };
        frame.words.push(Stroke::Card { rect, radii: [0.0; 4], fill, border: None });
    }
}

/// `Kop` in `shaders/studio.slang`.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Kop {
    oog: [f32; 4],
    rechts: [f32; 4],
    op: [f32; 4],
    vooruit: [f32; 4],
    kijk_rechts: [f32; 4],
    kijk_op: [f32; 4],
    kijk: [f32; 4],
    sprong: [f32; 4],
    soort: [f32; 4],
}

#[derive(Clone, Copy)]
struct Shaders {
    achter: ShaderId,
    wazig: ShaderId,
    vorm: ShaderId,
    land: ShaderId,
    vlak: ShaderId,
    glas: ShaderId,
    spiegel: ShaderId,
}

/// Plek op de kaart voor het beeld van een camerastand.
struct Plaatplek {
    beeld: ImageId,
    diepte: ImageId,
    maat: [u32; 2],
    stand: usize,
}

/// Een Bewegende camera die draait.
struct Lopend {
    feed: feed::Feed,
    vlakken: Videovlakken,
    meting: Option<tracking::Meting>,
    ongebruikt: f32,
}

impl Lopend {
    /// Komt er even geen nieuw beeld, dan is de camera kwijt: het laatste beeld blijft staan, maar zonder AR.
    fn verval(&mut self) {
        if let Some(m) = self.meting.as_mut().filter(|_| self.feed.staat_stil()) {
            (m.status, m.punten) = (tracking::Status::Kwijt, 0);
        }
    }

    /// Waar de camera staat, zolang de tracking hem heeft.
    fn gevonden(&self) -> Option<Kijk> {
        self.meting.filter(|m| m.status != tracking::Status::Kwijt).map(|m| Kijk::gevonden(&m.kijk))
    }

    fn melding(&self) -> Option<Trackingmelding> {
        let m = self.meting?;
        let stand = match m.status {
            tracking::Status::Vast => Trackingstand::Vast,
            tracking::Status::Onzeker => Trackingstand::Onzeker,
            tracking::Status::Kwijt => Trackingstand::Kwijt,
        };
        Some(Trackingmelding { camera: self.feed.nummer, stand, punten: m.punten as u16 })
    }
}

#[derive(Clone, Copy)]
struct Videovlakken {
    helder: ImageId,
    kleur: ImageId,
}

/// De eigen beelden van één studio.
struct Doelen {
    maat: [u32; 2],
    wazig: [ImageId; 2],
    spiegel: ImageId,
    tekst: ImageId,
    bord: ImageId,
    wandkaart: ImageId,
    blokken: Option<MeshId>,
}

struct Studio {
    bron: Bron,
    set: Set,
    doelen: Option<Doelen>,
    /// De camera die nu te zien is. Die blijft staan tot een volgende camera zijn eerste beeld heeft.
    laatste: Option<Camerapunt>,
}

/// De virtuele studio van één uitgang, met alles wat ervan op de videokaart staat.
pub struct Ar {
    map: Option<PathBuf>,
    pakket: Option<Pakket>,
    podium: podium::Bestand,
    shaders: Shaders,
    land: Land,
    lat: MeshId,
    /// Losse vlakken, per aantal (steeds een macht van twee).
    vlakken: HashMap<u32, MeshId>,
    lader: Option<Receiver<(usize, Plaat)>>,
    /// Per camerastand zijn beeld in het gewone geheugen, zodra het binnen is: zo staat ook een camera die niet klaarstond
    /// er in hetzelfde beeld.
    gelezen: Vec<Option<Plaat>>,
    platen: Vec<Plaatplek>,
    kamer: Option<ImageId>,
    feeds: Vec<Lopend>,
    vrije_vlakken: Vec<Videovlakken>,
    ledwand: Option<ImageId>,
    ledblokken: Vec<gedeeld::sjabloon::IngevuldBlok>,
    studios: Vec<Studio>,
    vorige: Option<Beeldtijd>,
    gezien: Option<(u64, Middelen)>,
    versie: u64,
    melding: Option<Trackingmelding>,
    gemeld: (Option<Trackingmelding>, f32),
}

impl Ar {
    /// `studio` is de map van het Studiopakket. Zonder pakket staat het paneel in een lege ruimte.
    pub fn open(r: &mut Renderer, gpu: &Gpu, studio: Option<&Path>, land: Land) -> Result<Self> {
        let mut shader = |naam: &str| r.shader(gpu, &format!("studio_{naam}.slang"));
        let shaders = Shaders {
            achter: shader("achter")?,
            wazig: shader("wazig")?,
            vorm: shader("vorm")?,
            land: shader("land")?,
            vlak: shader("vlak")?,
            glas: shader("glas")?,
            spiegel: shader("spiegel")?,
        };
        Ok(Self {
            map: studio.map(Path::to_path_buf),
            pakket: None,
            podium: podium::Bestand::default(),
            shaders,
            land,
            lat: maak(r, gpu, &net::lat())?,
            vlakken: HashMap::new(),
            lader: None,
            gelezen: Vec::new(),
            platen: Vec::new(),
            kamer: None,
            feeds: Vec::new(),
            vrije_vlakken: Vec::new(),
            ledwand: None,
            ledblokken: Vec::new(),
            studios: Vec::new(),
            vorige: None,
            gezien: None,
            versie: 0,
            melding: None,
            gemeld: (None, 0.0),
        })
    }

    /// Eén beeld verder. Geeft per uitzicht de studio, of `None` als er niets van haar te zien is.
    pub fn teken(
        &mut self,
        r: &mut Renderer,
        gpu: &Gpu,
        letters: &mut Letterkast,
        m: &Studiomoment,
        uitzichten: &[Uitzicht],
    ) -> Result<Vec<Option<Studiobeeld>>> {
        let nu = m.klok.nu();
        let dt = self.vorige.replace(nu).map_or(0.0, |v| nu.sinds(v)).max(0.0);
        let stand = &m.stand.stand;
        let ps = stand.uitzendmodus == Uitzendmodus::ProvincialeStaten;
        if ps && stand.studio.is_some() {
            self.laad(r, gpu)?;
        }
        self.podium.ververs(dt);
        let in_studio = |p: &Camerapunt| ps && p.wereld == Wereld::Studio;
        let te_zien = |bron: Bron| uitzichten.iter().any(|u| u.bron == bron && u.te_zien);
        // wie in beeld is of wegvloeit gaat voor wie klaarstaat
        let live = uitzichten.iter().filter(|u| u.te_zien).map(|u| u.punt);
        let blijft = self.studios.iter().filter(|s| te_zien(s.bron)).filter_map(|s| s.laatste);
        let nodig: Vec<Camerapunt> = live.chain(blijft).chain(m.volgende).filter(in_studio).collect();
        self.zet_platen_klaar(r, gpu, &nodig)?;
        self.speel_cameras(r, gpu, &nodig, dt)?;
        self.meld(uitzichten.iter().find(|u| u.bron == Bron::Ether && in_studio(&u.punt)).and_then(|u| u.punt.feed), dt);

        // nieuwe cijfers, een andere Stijl, of een logo of lettertype dat nu pas binnen is
        let l = &stand.stijl.lettertypes;
        let middelen = Middelen {
            letters: [&l.cijfers, &l.tekst, &l.kop].map(|n| letters.nummer(n)).to_vec(),
            logos: stand.cijfers.partijen.iter().map(|p| m.beelden.get(p.logo.as_deref()?).map(|b| b.id)).collect(),
        };
        let gezien = Some((m.stand.volgnummer, middelen));
        let mut ledwand = None;
        if gezien != self.gezien {
            let andere_middelen = gezien.as_ref().map(|g| &g.1) != self.gezien.as_ref().map(|g| &g.1);
            self.gezien = gezien;
            self.versie += 1;
            let blokken = if ps { stand.ledwandblokken() } else { Vec::new() };
            if !blokken.is_empty() && (blokken != self.ledblokken || andere_middelen) {
                ledwand = Some(self.teken_ledwand(r, gpu, letters, m, &blokken)?);
            }
            self.ledblokken = blokken;
        }

        let mut uit = Vec::new();
        for u in uitzichten {
            let i = self.studios.iter().position(|s| s.bron == u.bron).unwrap_or_else(|| {
                self.studios.push(Studio { bron: u.bron, set: Set::nieuw(u.bron), doelen: None, laatste: None });
                self.studios.len() - 1
            });
            if !(ps && u.te_zien) {
                self.studios[i].set.rust(&u.punt);
                self.studios[i].laatste = None;
                uit.push(None);
                continue;
            }
            let mut beeld = self.teken_studio(r, gpu, letters, m, u, i, dt)?;
            // de ledwand is van alle uitzichten samen: teken hem voor het eerste
            if let Some(led) = ledwand.take() {
                beeld.canvassen.insert(0, led);
            }
            uit.push(Some(beeld));
        }
        if ledwand.is_some() {
            // niemand nam hem mee: de volgende keer opnieuw
            self.ledblokken.clear();
            self.gezien = None;
        }
        Ok(uit)
    }

    /// Hoe goed de tracking de camera in de Ether volgt, als dat iets nieuws is om aan de server te melden.
    pub fn melding(&mut self) -> Option<Option<Trackingmelding>> {
        let soort = |m: Option<Trackingmelding>| m.map(|m| (m.camera, m.stand));
        let anders = soort(self.melding) != soort(self.gemeld.0);
        let nieuw = anders || (self.gemeld.1 > 1.0 && self.melding != self.gemeld.0);
        nieuw.then(|| {
            self.gemeld = (self.melding, 0.0);
            self.melding
        })
    }

    /// Waar de video van deze Bewegende camera uitgepakt wordt, als hij draait.
    pub fn uitpakker(&self, camera: u16) -> Option<Uitpakker> {
        self.feeds.iter().find(|l| l.feed.nummer == camera && l.meting.is_some()).map(|l| l.feed.uitpakker())
    }

    /// Of alle camerastanden van het pakket ingelezen zijn.
    pub fn geladen(&self) -> bool {
        self.map.is_none() || (!self.gelezen.is_empty() && self.gelezen.iter().all(Option::is_some))
    }

    fn laad(&mut self, r: &mut Renderer, gpu: &Gpu) -> Result<()> {
        if let Some(lader) = &self.lader {
            for (i, plaat) in lader.try_iter() {
                self.gelezen[i] = Some(plaat);
            }
            return Ok(());
        }
        let Some(map) = self.map.clone() else { return Ok(()) };
        let pakket = match pakket::lees(&map) {
            Ok(p) => p,
            Err(e) => {
                eprintln!("Studiopakket: {e}");
                self.map = None;
                return Ok(());
            }
        };
        self.podium = podium::Bestand::open(&map);
        if let Some(k) = &pakket.eerste_kamer {
            match pakket::lees_beeld(&map, &k.beeld) {
                Ok((maat, rgba)) => self.kamer = Some(r.image(gpu, &heaven_asset::Picture::new(maat, &rgba)?)?),
                Err(e) => eprintln!("Studiopakket: {e}"),
            }
        }
        self.gelezen = pakket.standen.iter().map(|_| None).collect();
        self.lader = Some(pakket::laad(map, &pakket));
        self.pakket = Some(pakket);
        Ok(())
    }

    /// Zet de beelden van deze camera's op de videokaart, de belangrijkste eerst, in de plaats van een beeld dat niemand meer nodig heeft.
    fn zet_platen_klaar(&mut self, r: &mut Renderer, gpu: &Gpu, nodig: &[Camerapunt]) -> Result<()> {
        let Some(pakket) = &self.pakket else { return Ok(()) };
        let gewenst = gewenste_platen(pakket, nodig);
        for &i in &gewenst {
            let Some(plaat) = self.gelezen[i].as_ref().filter(|_| self.platen.iter().all(|p| p.stand != i)) else { continue };
            let vrij = self.platen.iter().position(|p| !gewenst.contains(&p.stand));
            let n = match vrij {
                Some(n) if self.platen[n].maat == plaat.maat => n,
                _ => {
                    if let Some(oud) = vrij.map(|n| self.platen.remove(n)) {
                        [oud.beeld, oud.diepte].into_iter().for_each(|b| r.drop_image(b));
                    }
                    let beeld = r.plane(gpu, plaat.maat, Plane::Rgba8Srgb)?;
                    let diepte = r.plane(gpu, plaat.maat, Plane::R16Uint)?;
                    self.platen.push(Plaatplek { beeld, diepte, maat: plaat.maat, stand: i });
                    self.platen.len() - 1
                }
            };
            let plek = &mut self.platen[n];
            r.update_texture(plek.beeld, &plaat.beeld)?;
            r.update_texture(plek.diepte, bytemuck::cast_slice(&plaat.diepte))?;
            plek.stand = i;
        }
        Ok(())
    }

    /// Start de camera's die in beeld zijn of klaarstaan, en zet elk nieuw videobeeld klaar met zijn camera. Wie klaarstaat
    /// loopt al mee, zodat hij er bij Take meteen is.
    fn speel_cameras(&mut self, r: &mut Renderer, gpu: &Gpu, nodig: &[Camerapunt], dt: f32) -> Result<()> {
        let nodig: Vec<u16> = nodig.iter().filter_map(|p| p.feed).collect();
        for l in &mut self.feeds {
            l.ongebruikt = if nodig.contains(&l.feed.nummer) { 0.0 } else { l.ongebruikt + dt };
        }
        let vrij = &mut self.vrije_vlakken;
        self.feeds.retain(|l| {
            let blijft = l.ongebruikt < FEED_BLIJFT_S;
            if !blijft {
                vrij.push(l.vlakken);
            }
            blijft
        });
        for nummer in nodig {
            if self.feeds.iter().any(|l| l.feed.nummer == nummer) {
                continue;
            }
            let (Some(map), Some(p)) = (&self.map, &self.pakket) else { continue };
            let Some(c) = p.cameras.iter().find(|c| c.nummer == nummer) else { continue };
            let opstelling = if c.rijdt { tracking::Opstelling::Rijdt } else { tracking::Opstelling::Statief };
            let lees = {
                let (map, p, c) = (map.clone(), p.clone(), c.clone());
                move || pakket::lees_referenties(&map, &p, &c)
            };
            let feed = feed::Feed::start(nummer, &map.join(&c.video), c.fps, opstelling, lees);
            let maat = [feed::BREEDTE as u32, feed::HOOGTE as u32];
            let vlakken = match self.vrije_vlakken.pop() {
                Some(v) => v,
                None => {
                    Videovlakken { helder: r.plane(gpu, maat, Plane::R8)?, kleur: r.plane(gpu, maat.map(|m| m / 2), Plane::Rg8)? }
                }
            };
            self.feeds.push(Lopend { feed, vlakken, meting: None, ongebruikt: 0.0 });
        }
        for l in &mut self.feeds {
            let Some(b) = l.feed.nieuwste() else {
                l.verval();
                continue;
            };
            r.update_texture(l.vlakken.helder, &b.helder)?;
            r.update_texture(l.vlakken.kleur, &b.kleur)?;
            l.meting = Some(b.meting);
            l.feed.klaar(b);
        }
        Ok(())
    }

    fn meld(&mut self, camera: Option<u16>, dt: f32) {
        self.gemeld.1 += dt;
        self.melding = camera.and_then(|n| self.feeds.iter().find(|l| l.feed.nummer == n)).and_then(Lopend::melding);
    }

    fn teken_ledwand(
        &mut self,
        r: &mut Renderer,
        gpu: &Gpu,
        letters: &mut Letterkast,
        m: &Studiomoment,
        blokken: &[gedeeld::sjabloon::IngevuldBlok],
    ) -> Result<Canvas> {
        let (b, h) = LEDWAND_PX;
        let image = match self.ledwand {
            Some(i) => i,
            None => *self.ledwand.insert(r.canvas(gpu, [b, h])?),
        };
        let zwart = Stroke::Plain { rect: Rect::new(vec2(0.0, 0.0), vec2(b as f32, h as f32)), ink: [0.0, 0.0, 0.0, 1.0] };
        // de Blokken zijn al in pixels van dit beeld
        let moment = Moment { klok: m.klok, uitzendtijd: 0.0, breedte: 1920, beelden: m.beelden, glasplaten: None, opbouw: None };
        let strokes = std::iter::once(zwart).chain(teken_blokken(blokken, letters, &moment)).collect();
        Ok(Canvas { image, strokes })
    }

    #[expect(clippy::too_many_arguments, reason = "de engine, de letters en het moment komen van buiten")]
    fn teken_studio(
        &mut self,
        r: &mut Renderer,
        gpu: &Gpu,
        letters: &mut Letterkast,
        m: &Studiomoment,
        u: &Uitzicht,
        i: usize,
        dt: f32,
    ) -> Result<Studiobeeld> {
        self.maak_doelen(r, gpu, i, u.maat)?;
        let studio = &mut self.studios[i];
        let doelen = studio.doelen.as_mut().expect("net gemaakt");
        let binnen = |a: Achter| match a {
            Achter::Stand(i) => self.platen.iter().any(|p| p.stand == i),
            Achter::Camera(n) => self.feeds.iter().any(|l| l.feed.nummer == n && l.meting.is_some()),
        };
        let punt = te_tonen(self.pakket.as_ref(), u.punt, studio.laatste, &binnen);
        if punt.wereld == Wereld::Studio {
            studio.laatste = Some(punt);
        }
        let lopend = punt.feed.and_then(|n| self.feeds.iter().find(|l| l.feed.nummer == n));
        let invoer = Invoer {
            stand: &m.stand.stand,
            versie: self.versie,
            middelen: &self.gezien.as_ref().expect("net gezet").1,
            eigen_ledwand: !self.ledblokken.is_empty(),
            punt,
            sprong: u.sprong,
            dt,
            pakket: self.pakket.as_ref(),
            gevonden: lopend.and_then(Lopend::gevonden),
            indeling: (&self.podium.indeling, self.podium.versie),
            binnen: &binnen,
            beelden: m.beelden,
            wandkaart: Beeld { id: doelen.wandkaart, maat: vec2(WANDKAART[0] as f32, WANDKAART[1] as f32) },
        };
        let (opzet, nieuw) = studio.set.stap(&invoer, letters);
        if let Some(net) = &nieuw.blokken {
            if let Some(oud) = doelen.blokken.take() {
                r.drop_mesh(oud);
            }
            doelen.blokken = Some(maak(r, gpu, net)?);
        }
        for d in &opzet.dingen {
            if matches!(d.soort, Soort::Vlakken(_) | Soort::Glas(_) | Soort::Spiegeling) {
                let n = (d.rijen.len() as u32).next_power_of_two();
                if let Entry::Vacant(leeg) = self.vlakken.entry(n) {
                    leeg.insert(maak(r, gpu, &Net::vlakken(n))?);
                }
            }
        }
        Ok(self.studiobeeld(&opzet, nieuw, i, u.maat))
    }

    fn maak_doelen(&mut self, r: &mut Renderer, gpu: &Gpu, i: usize, maat: [u32; 2]) -> Result<()> {
        let deel = |d: u32| maat.map(|m| m.div_ceil(d));
        match &mut self.studios[i].doelen {
            Some(d) if d.maat == maat => {}
            Some(d) => {
                [d.wazig[0], d.wazig[1], d.spiegel].into_iter().for_each(|b| r.drop_image(b));
                d.wazig = [r.canvas(gpu, deel(4))?, r.canvas(gpu, deel(4))?];
                d.spiegel = r.canvas(gpu, deel(2))?;
                d.maat = maat;
            }
            leeg => {
                *leeg = Some(Doelen {
                    maat,
                    wazig: [r.canvas(gpu, deel(4))?, r.canvas(gpu, deel(4))?],
                    spiegel: r.canvas(gpu, deel(2))?,
                    tekst: r.canvas(gpu, paneel::maat())?,
                    bord: r.canvas(gpu, bord::MAAT.into())?,
                    wandkaart: r.canvas(gpu, WANDKAART)?,
                    blokken: None,
                });
            }
        }
        Ok(())
    }

    /// De beelden van de studio die nu achter het glas en de achtergrond staan: het beeld, de kleur bij video en de diepte.
    fn achterbeelden(&self, achter: Option<Achter>) -> [Option<ImageId>; 3] {
        match achter {
            Some(Achter::Stand(i)) => {
                self.platen.iter().find(|p| p.stand == i).map_or([None; 3], |p| [Some(p.beeld), None, Some(p.diepte)])
            }
            Some(Achter::Camera(n)) => {
                let l = self.feeds.iter().find(|l| l.feed.nummer == n);
                l.map_or([None; 3], |l| [Some(l.vlakken.helder), Some(l.vlakken.kleur), None])
            }
            None => [None; 3],
        }
    }

    fn kop(&self, o: &Opzet, achter: Option<Achter>, verhouding: f32) -> Kop {
        let half = o.kijk.half();
        let as_van = |k: &Kijk, v: Vec3| k.draai * v;
        let kijk = as_van(&o.kijk, Vec3::NEG_Z);
        let (mut rechts, mut op, mut vooruit) = (Vec4::ZERO, Vec4::ZERO, kijk.extend(0.0));
        if let (Some(Achter::Stand(i)), Some(p)) = (achter, &self.pakket) {
            let s = &p.standen[i];
            let k = Kijk::scheef(&s.stand, s.kanteling);
            let half = k.half() * s.overscan;
            let maat = self.gelezen[i].as_ref().map_or([16, 9], |p| p.maat);
            rechts = as_van(&k, Vec3::X).extend(half * maat[0] as f32 / maat[1] as f32);
            op = as_van(&k, Vec3::Y).extend(half);
            vooruit = as_van(&k, Vec3::NEG_Z).extend(p.diepte_stap_m);
        }
        let zonder_reflectie = match (achter, &self.pakket) {
            (Some(Achter::Stand(i)), Some(p)) => p.standen[i].zonder_reflectie,
            _ => true,
        };
        let sprong = o.scherven.map_or(Vec4::ZERO, |s| s.zee.extend(s.dicht));
        Kop {
            oog: o.kijk.plek.extend(o.scherven.map_or(0.0, |s| s.afstand)).to_array(),
            rechts: rechts.to_array(),
            op: op.to_array(),
            vooruit: vooruit.to_array(),
            kijk_rechts: (as_van(&o.kijk, Vec3::X) * half * verhouding).extend(0.0).to_array(),
            kijk_op: (as_van(&o.kijk, Vec3::Y) * half).extend(0.0).to_array(),
            kijk: kijk.extend(f32::from(u8::from(matches!(achter, Some(Achter::Camera(_)))))).to_array(),
            sprong: sprong.to_array(),
            soort: [1.0, 0.0, 0.0, f32::from(u8::from(zonder_reflectie))],
        }
    }

    fn studiobeeld(&self, o: &Opzet, nieuw: Nieuw, i: usize, maat: [u32; 2]) -> Studiobeeld {
        let studio = &self.studios[i];
        let doelen = studio.doelen.as_ref().expect("al gemaakt");
        let verhouding = maat[0] as f32 / maat[1] as f32;
        // het glas en wat ervoor staat horen bij het laatste studiobeeld, ook als er nog geen nieuw is
        let achter = o.achter.or(studio.set.achter());
        let beelden = self.achterbeelden(achter);
        let kop = self.kop(o, achter, verhouding);
        let mut canvassen = Vec::new();
        let mut canvasscenes = HashMap::new();
        let mut canvas = |image, strokes, scene: Option<Scene>| {
            canvassen.push(Canvas { image, strokes });
            canvasscenes.extend(scene.map(|s| (image, s)));
        };
        if let Some(tekst) = nieuw.tekst {
            canvas(doelen.tekst, tekst, None);
        }
        if let Some(w) = nieuw.wandkaart {
            canvas(doelen.wandkaart, Vec::new(), Some(self.wandkaart(&w.oost, &w.lagen)));
        }
        if let Some(bord) = nieuw.bord {
            canvas(doelen.bord, bord, None);
        }
        let volledig = |shader, soort, images: [Option<ImageId>; 4]| Scene {
            draws: vec![Unlit { shader, mesh: None, data: bytes(&Kop { soort, ..kop }), images }],
            ..Default::default()
        };
        if beelden[0].is_some() && o.dingen.iter().any(|d| matches!(d.soort, Soort::Glas(_))) {
            let [eerst, dan] = doelen.wazig;
            canvas(eerst, Vec::new(), Some(volledig(self.shaders.wazig, [0.0; 4], [beelden[0], beelden[1], None, None])));
            canvas(dan, Vec::new(), Some(volledig(self.shaders.wazig, [1.0, 0.0, 0.0, 0.0], [Some(eerst), None, None, None])));
        }
        if let Some(y) = o.tafel {
            let kop = Kop { soort: [0.0; 4], sprong: [0.0; 4], ..kop };
            let draws = o.dingen.iter().filter(|d| d.gespiegeld).filter_map(|d| self.ding(d, &kop, None, doelen, true)).collect();
            canvas(doelen.spiegel, Vec::new(), Some(Scene { camera: o.kijk.gespiegeld(y, verhouding), clear: [0.0; 4], draws }));
        }
        let mut draws = Vec::new();
        if o.achter.is_some() && beelden[0].is_some() {
            let images = [beelden[0], beelden[1], None, None];
            draws.push(Unlit { shader: self.shaders.achter, mesh: None, data: bytes(&kop), images });
        }
        draws.extend(o.dingen.iter().filter_map(|d| self.ding(d, &kop, beelden[2], doelen, false)));
        // zonder studiobeeld is alles bij de sprong doorzichtig: daar ligt de Kaart onder
        let clear = if o.scherven.is_some() {
            [0.0; 4]
        } else {
            net::licht(LEEG).extend(1.0).to_array()
        };
        let scene = Scene {
            camera: o.kijk.projectie(verhouding),
            clear,
            draws,
        };
        Studiobeeld {
            paneel: o.dingen.iter().any(|d| matches!(d.soort, Soort::Glas(_))),
            scene,
            canvassen,
            canvasscenes,
            maat,
            doorzichtig: o.scherven.is_some(),
        }
    }

    /// Eén ding als tekening. `None` als zijn beeld er niet is.
    fn ding(&self, d: &Ding, kop: &Kop, diepte: Option<ImageId>, doelen: &Doelen, spiegel: bool) -> Option<Unlit> {
        let mut kop = *kop;
        let s = &self.shaders;
        let mut rijen = d.rijen.clone();
        let vlakken = |rijen: &mut Vec<Rij>| {
            let n = rijen.len().next_power_of_two();
            rijen.resize(n, Rij::WEG);
            self.vlakken.get(&(n as u32)).copied()
        };
        let beeld = |id| [id, None, diepte, None];
        let (shader, mesh, images) = match &d.soort {
            Soort::Blokken => (s.vorm, doelen.blokken?, beeld(None)),
            Soort::Land(staat) => return Some(self.land(staat, &kop, diepte)),
            Soort::Relief(staat, dekking) => {
                // Bij de wissel is de kaart al gekozen. Op het nulpunt mag
                // zij geen kleur of diepte schrijven (de shader leest -0 als 0).
                if *dekking <= 0. {
                    return None;
                }
                kop.soort[2] = -*dekking;
                return Some(self.land(staat, &kop, diepte));
            }
            Soort::Vlakken(van) => {
                let id = match van {
                    Vlakbeeld::Vlek => {
                        kop.soort[1] = 1.0;
                        None
                    }
                    Vlakbeeld::Tekst => Some(doelen.tekst),
                    Vlakbeeld::Bord => Some(doelen.bord),
                    Vlakbeeld::Ledwand => Some(self.ledwand?),
                    Vlakbeeld::Kamer => Some(self.kamer?),
                };
                (s.vlak, vlakken(&mut rijen)?, beeld(id))
            }
            Soort::Glas(tint) => {
                let kant = [f32::from(u8::from(spiegel)), 0.0, 0.0, 0.0];
                let mut data = bytemuck::bytes_of(&kop).to_vec();
                data.extend_from_slice(bytemuck::bytes_of(rijen.first()?));
                data.extend_from_slice(bytemuck::cast_slice(&[tint.to_array(), kant]));
                let mesh = Some(vlakken(&mut rijen)?);
                return Some(Unlit { shader: s.glas, mesh, data: data.into(), images: beeld(Some(doelen.wazig[1])) });
            }
            Soort::Spiegeling => {
                kop.soort[1] = 1.0;
                (s.spiegel, vlakken(&mut rijen)?, beeld(Some(doelen.spiegel)))
            }
        };
        let mut data = bytemuck::bytes_of(&kop).to_vec();
        data.extend_from_slice(bytemuck::cast_slice(&rijen));
        Some(Unlit { shader, mesh: Some(mesh), data: data.into(), images })
    }

    /// Het land zoals de Kaart het tekent, met onze shader: die laat wie ervoor staat het afdekken.
    fn land(&self, staat: &Landstaat, kop: &Kop, diepte: Option<ImageId>) -> Unlit {
        let land = self.land.teken(staat);
        let data: Vec<u8> = bytemuck::bytes_of(kop).iter().chain(land.data.iter()).copied().collect();
        Unlit { shader: self.shaders.land, data: data.into(), images: [None, None, diepte, None], ..land }
    }

    fn wandkaart(&self, oost: &Rij, lagen: &[Landstaat]) -> Scene {
        let (b, h) = (bord::WAND_M.x / 2.0, bord::WAND_M.y / 2.0);
        // plat, zonder licht en zonder iets ervoor
        let kop = Kop { soort: [0.0, 1.0, 1.0, 0.0], ..Zeroable::zeroed() };
        let mut data = bytemuck::bytes_of(&kop).to_vec();
        data.extend_from_slice(bytemuck::bytes_of(oost));
        let oost = Unlit { shader: self.shaders.vorm, mesh: Some(self.lat), data: data.into(), images: [None; 4] };
        Scene {
            // recht van voren, en alles plat
            camera: Mat4::from_scale(Vec3::new(1.0 / b, 1.0 / h, 0.0)),
            clear: net::licht(bord::ZEE).extend(1.0).to_array(),
            draws: std::iter::once(oost).chain(lagen.iter().map(|l| self.land(l, &kop, None))).collect(),
        }
    }
}

/// Welk beeld bij deze camera in de studio hoort.
fn achter_van(pakket: Option<&Pakket>, punt: &Camerapunt) -> Option<Achter> {
    match punt.feed {
        Some(n) => Some(Achter::Camera(n)),
        None => Some(Achter::Stand(pakket?.bij(&punt.stand)?.0)),
    }
}

/// De camerastanden die op de videokaart horen: de eerste [`PLATEN`] van deze camera's.
fn gewenste_platen(pakket: &Pakket, nodig: &[Camerapunt]) -> Vec<usize> {
    let mut uit = Vec::new();
    for punt in nodig {
        if let Some(Achter::Stand(i)) = achter_van(Some(pakket), punt)
            && !uit.contains(&i)
        {
            uit.push(i);
        }
    }
    uit.truncate(PLATEN);
    uit
}

/// De camera die in beeld komt. Heeft de nieuwe nog geen beeld, dan blijft die van het vorige beeld staan.
fn te_tonen(
    pakket: Option<&Pakket>,
    nieuw: Camerapunt,
    laatste: Option<Camerapunt>,
    binnen: &dyn Fn(Achter) -> bool,
) -> Camerapunt {
    let is_er = achter_van(pakket, &nieuw).is_some_and(binnen);
    if nieuw.wereld != Wereld::Studio || is_er { nieuw } else { laatste.unwrap_or(nieuw) }
}

fn maak(r: &mut Renderer, gpu: &Gpu, net: &Net) -> Result<MeshId> {
    r.mesh(gpu, &net.punten, &net.driehoeken)
}

fn bytes(kop: &Kop) -> std::sync::Arc<[u8]> {
    bytemuck::bytes_of(kop).into()
}

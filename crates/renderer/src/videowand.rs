//! De Videowand (#74, ADR 0001): een zelfstandig beeld met directe aanraking, los van de Ether.
//!
//! Het beeld volgt `Stand::videowand`. In stand Kaart kijkt een eigen camera naar heel Nederland
//! of naar de opgetilde Provincie met haar PS-zetelbalk (een [`Laag`] uit [`crate::layout2d`]);
//! een kleine `NL`-knop linksboven en vier subtiele hoekknoppen rechtsboven wisselen terug en
//! tussen de kleurmodi. In stand Meerderheid liggen grote partijtegels met de tellers van de
//! Eerste en Tweede Kamer en `Herstel Kabinet` over een donkere Kaart.
//!
//! De Renderer houdt zelf niets bij: een tik wordt via [`tik`] een gewone Opdracht naar de server,
//! en het beeld verandert pas als de nieuwe Stand binnenkomt. De camera van de wand rekent de
//! server uit, net als die van de Ether (ADR 0002).

use std::collections::BTreeMap;

use gedeeld::camera::Camerastand;
use gedeeld::kaart::{self, DIKTE, LIFT};
use gedeeld::onderdeel::Onderdeel;
use gedeeld::sjabloon::{Kamerteller, Stijl, Uitlijning};
use gedeeld::videowand::{Wandmeerderheid, Wandstand};
use gedeeld::zaalprofiel::Zaalprofiel;
use gedeeld::{Graphic, Kaartmodus, Kleur, Opdracht, Rol, Stand, Uitzendmodus};
use glam::Vec2;
use heaven_asset::{Border, Fill, Ink, Stroke};
use heaven_render::{Base, Frame, ImageId};

use crate::kaart::{Kaart, Kaartmiddelen, Kaartmoment};
use crate::layout2d::vel::{Vel, inkt, op_pixels, vak};
use crate::layout2d::{self, Laag, Letterkast, Moment, Wens};

mod duiding;
use duiding::kaartpunt;

const BREEDTE: f32 = 1920.0;
const HOOGTE: f32 = 1080.0;

// ======================= indeling (pixels van 1920 × 1080) =======================

/// Een rechthoek in beeld: links, boven, breedte en hoogte.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vak {
    pub x: f32,
    pub y: f32,
    pub b: f32,
    pub h: f32,
}

impl Vak {
    const fn nieuw(x: f32, y: f32, b: f32, h: f32) -> Vak {
        Vak { x, y, b, h }
    }

    pub fn bevat(&self, [px, py]: [f32; 2]) -> bool {
        px >= self.x && px < self.x + self.b && py >= self.y && py < self.y + self.h
    }

    pub fn midden(&self) -> [f32; 2] {
        [self.x + self.b / 2.0, self.y + self.h / 2.0]
    }
}

/// De kleine `NL`-knop linksboven: terug naar heel Nederland.
pub const NL_KNOP: Vak = Vak::nieuw(48.0, 40.0, 120.0, 72.0);
/// De vier hoekknoppen rechtsboven, onder elkaar, in de volgorde van [`Kaartmodus::ALLE`].
const MODUS_X: f32 = 1712.0;
const MODUS_Y: f32 = 40.0;
const MODUS_B: f32 = 160.0;
const MODUS_H: f32 = 64.0;
const MODUS_STAP: f32 = 76.0;
const MODUS_NAMEN: [&str; 4] = ["Grootste", "Sterkte", "Winst", "Binnen"];
/// Onder deze hoogte staat de PS-zetelbalk: daar tikt de Presentator niet op de Kaart.
const ZETELBALK_BOVEN: f32 = 700.0;

pub fn modusknop(i: usize) -> Vak {
    Vak::nieuw(MODUS_X, MODUS_Y + i as f32 * MODUS_STAP, MODUS_B, MODUS_H)
}

/// Meerderheid: de tellers boven, de tegels in het midden en Herstel Kabinet onderin.
pub const TELLER_EK: Vak = Vak::nieuw(300.0, 64.0, 600.0, 220.0);
pub const TELLER_TK: Vak = Vak::nieuw(1020.0, 64.0, 600.0, 220.0);
pub const HERSTEL_KNOP: Vak = Vak::nieuw(740.0, 954.0, 440.0, 84.0);
const TEGEL_X: f32 = 160.0;
const TEGEL_Y: f32 = 326.0;
const TEGEL_B: f32 = 296.0;
const TEGEL_H: f32 = 136.0;
const TEGEL_KOLOMMEN: usize = 5;
const TEGEL_RIJEN: usize = 4;
const TEGEL_GAT: (f32, f32) = (30.0, 14.0);
/// Zoveel tegels passen op de wand.
pub const MAX_TEGELS: usize = TEGEL_KOLOMMEN * TEGEL_RIJEN;

pub fn tegel(i: usize) -> Vak {
    let (k, r) = (i % TEGEL_KOLOMMEN, i / TEGEL_KOLOMMEN);
    Vak::nieuw(TEGEL_X + k as f32 * (TEGEL_B + TEGEL_GAT.0), TEGEL_Y + r as f32 * (TEGEL_H + TEGEL_GAT.1), TEGEL_B, TEGEL_H)
}

// ======================= tikken =======================

/// De PS-zetelbalk die de wand nu toont (alleen in stand Kaart).
pub fn zetelbalk(stand: &Stand) -> Option<&Graphic> {
    let kaart = stand.uitzendmodus == Uitzendmodus::ProvincialeStaten && stand.videowand.stand == Wandstand::Kaart;
    stand.videowand.zetelbalk.as_ref().filter(|_| kaart)
}

/// Het punt van het beeld (pixels) in de coördinaten van de camera (-1 tot 1, y omhoog).
fn ndc([x, y]: [f32; 2]) -> [f32; 2] {
    [x / BREEDTE * 2.0 - 1.0, 1.0 - y / HOOGTE * 2.0]
}

/// Welke Provincie onder een punt van het beeld ligt: van viewport naar wereld (het bovenvlak van
/// de Kaart, en eerst de opgetilde Provincie), dan naar RD en punt-in-veelhoek op het gedeelde
/// kaartbestand.
pub fn kaarttreffer(camera: &Camerastand, punt: [f32; 2], opgetild: Option<Onderdeel>) -> Option<Onderdeel> {
    let n = ndc(punt);
    let op = |hoogte: f32| kaart::grondpunt(camera, n, hoogte).and_then(|p| kaart::provincie_op(kaart::rd_van_kaart(p)));
    if let Some(o) = opgetild.filter(|o| op(DIKTE + LIFT) == Some(*o)) {
        return Some(o);
    }
    op(DIKTE).filter(|o| Some(*o) != opgetild)
}

fn terug_knop(punt: [f32; 2]) -> Option<usize> {
    (0..4).find(|i| terugvak(*i).bevat(punt))
}
fn terugvak(i: usize) -> Vak {
    Vak::nieuw(206. + 174. * i as f32, 38., 164., 60.)
}

/// Wat een tik op de wand betekent, als Opdracht voor de server. `camera` is waar de camera van
/// de wand nu staat. Vergrendeld of buiten Provinciale Staten doet een tik niets.
pub fn tik(stand: &Stand, camera: Option<&Camerastand>, punt: [f32; 2]) -> Option<Opdracht> {
    let w = &stand.videowand;
    if stand.uitzendmodus != Uitzendmodus::ProvincialeStaten || w.aanraking_vergrendeld {
        return None;
    }
    let momenten = &stand.avond.momenten;
    if let Some(nummer) = stand.avond.wand {
        let i = momenten.iter().position(|m| m.nummer == nummer)?;
        let tik = |n| Some(Opdracht::WandTerugblik { nummer: Some(n) });
        return match terug_knop(punt)? {
            0 => tik(momenten[i.saturating_sub(1)].nummer),
            1 => Some(Opdracht::SpeelTerugblik {
                vanaf: stand
                    .avond
                    .speelt_sinds
                    .is_none()
                    .then_some(if i + 1 == momenten.len() {
                        momenten[0].nummer
                    } else {
                        nummer
                    }),
            }),
            2 => tik(momenten[(i + 1).min(momenten.len() - 1)].nummer),
            _ => Some(Opdracht::WandTerugblik { nummer: None }),
        };
    }
    if let Some((hoogte, b)) = &stand.avond.wandkaart {
        if terug_knop(punt) == Some(3) {
            return Some(Opdracht::TikVideowandProvincie { provincie: None });
        }
        let top = b.rijen.iter().map(|r| r.getal).max()?.max(1) as f32;
        for r in &b.rijen {
            let p = kaart::svgkaart().provincies.iter().find(|p| p.naam == r.naam)?;
            let pos = kaartpunt(p.labelpunt);
            let d = Vec2::from(punt) - pos;
            let aandeel = r.getal as f32 / top;
            let geraakt = if *hoogte {
                d.x.abs() <= 12. && (-78. * aandeel..=0.).contains(&d.y)
            } else {
                d.length() <= 32. * aandeel.sqrt()
            };
            if geraakt {
                return Some(Opdracht::TikVideowandProvincie {
                    provincie: Some(p.code),
                });
            }
        }
        return None;
    }
    if !momenten.is_empty() && terug_knop(punt) == Some(0) {
        return Some(Opdracht::WandTerugblik {
            nummer: Some(momenten.last()?.nummer),
        });
    }
    match w.stand {
        Wandstand::Kaart => {
            if NL_KNOP.bevat(punt) {
                return Some(Opdracht::TikVideowandProvincie { provincie: None });
            }
            if let Some(i) = (0..4).find(|i| modusknop(*i).bevat(punt)) {
                return Some(Opdracht::TikVideowandKaartmodus { modus: Kaartmodus::ALLE[i] });
            }
            if zetelbalk(stand).is_some() && punt[1] >= ZETELBALK_BOVEN {
                return None;
            }
            let opgetild = stand.wand_provincie();
            match camera.and_then(|c| kaarttreffer(c, punt, opgetild)) {
                Some(o) if Some(o) == opgetild => {
                    let rd = kaart::rd_van_kaart(kaart::grondpunt(camera?, ndc(punt), DIKTE + LIFT)?);
                    let code = kaart::gemeente_op(rd)?;
                    stand.gemeenteregel(code).ok()?;
                    Some(Opdracht::TikGemeente { code: code.into() })
                }
                Some(o) => Some(Opdracht::TikVideowandProvincie { provincie: Some(o) }),
                None if opgetild.is_some() => Some(Opdracht::TikVideowandProvincie { provincie: None }),
                None => None,
            }
        }
        Wandstand::Meerderheid => {
            if HERSTEL_KNOP.bevat(punt) {
                return Some(Opdracht::TikVideowandHerstelKabinet);
            }
            let m = stand.videowand_meerderheid();
            let t = m.tegels.iter().take(MAX_TEGELS).enumerate().find(|(i, _)| tegel(*i).bevat(punt))?.1;
            Some(Opdracht::TikVideowandPartij { partij: t.sleutel.clone() })
        }
    }
}

/// Wat een vinger op het scherm doet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Raak {
    Begin,
    Beweegt,
    Eind,
    Afgebroken,
}

/// Verder dan dit, in pixels van 1920 × 1080, is het een veeg en geen tik.
const TIK_SPELING: f32 = 40.0;

/// De vingers die nu op het scherm liggen.
#[derive(Clone, Debug, Default)]
pub struct Vingers(BTreeMap<u64, Vec2>);

impl Vingers {
    /// Waar een tik was, in pixels van 1920 × 1080. Een tik telt bij het loslaten, als de vinger weinig bewoog. `plek` is
    /// in pixels van een venster van `vensterbreedte`.
    pub fn raak(&mut self, vinger: u64, raak: Raak, plek: [f32; 2], vensterbreedte: f32) -> Option<[f32; 2]> {
        let plek = Vec2::from(plek) * (BREEDTE / vensterbreedte.max(1.0));
        match raak {
            Raak::Begin => {
                self.0.insert(vinger, plek);
                None
            }
            Raak::Eind => self.0.remove(&vinger).filter(|begin| begin.distance(plek) < TIK_SPELING).map(|_| plek.into()),
            Raak::Afgebroken => {
                self.0.remove(&vinger);
                None
            }
            Raak::Beweegt => None,
        }
    }
}

// ======================= het beeld =======================

/// Wat de laag met knoppen en tegels over de wand toont.
#[derive(Clone, Debug, PartialEq)]
struct Wandbeeld {
    stand: Wandstand,
    modus: Kaartmodus,
    ingezoomd: bool,
    vergrendeld: bool,
    meerderheid: Option<Wandmeerderheid>,
    stijl: Stijl,
}

impl Wandbeeld {
    fn van(stand: &Stand) -> Option<Wandbeeld> {
        if stand.uitzendmodus != Uitzendmodus::ProvincialeStaten {
            return None;
        }
        let w = &stand.videowand;
        Some(Wandbeeld {
            stand: w.stand,
            modus: w.kaartbeeld.modus,
            ingezoomd: stand.wand_provincie().is_some(),
            vergrendeld: w.aanraking_vergrendeld,
            meerderheid: (w.stand == Wandstand::Meerderheid).then(|| stand.videowand_meerderheid()),
            stijl: stand.stijl.clone(),
        })
    }
}

/// Zonder Provinciale Staten staat er niets op de wand.
const LEEG: Ink = [13.0 / 255.0, 18.0 / 255.0, 32.0 / 255.0, 1.0];

/// Het hele beeld van de wand in de tijd.
#[derive(Clone, Debug)]
pub struct Videowand {
    pub kaart: Kaart,
    zetelbalk: Laag,
    beeld: Option<Wandbeeld>,
}

impl Default for Videowand {
    fn default() -> Self {
        Self { kaart: Kaart::nieuw(Rol::Videowand), zetelbalk: Laag::ether(), beeld: None }
    }
}

impl Videowand {
    /// Roep aan bij elke nieuwe Stand, vóór de [`Videowand::stap`] van dat beeld.
    pub fn volg(&mut self, stand: &Stand, profiel: &Zaalprofiel, klok: &crate::klok::Beeldklok) {
        self.kaart.volg(stand, profiel);
        self.beeld = Wandbeeld::van(stand);
        let wens = zetelbalk(stand).and_then(|g| {
            Some(Wens {
                toon: stand.videowand.sinds,
                versie: stand.videowand.sinds,
                invulling: g.invulling(),
                cijfers: g.cijfers(),
                stijl: stand.stijl.clone(),
                sjabloon: stand.sjabloon(&g.sjabloon_id())?.met_achtergrond(),
            })
        });
        self.zetelbalk.toon(wens, &stand.cijfers, profiel, klok);
    }

    /// Eén beeld verder.
    pub fn stap(&mut self, m: &Kaartmoment) {
        self.kaart.stap(m);
    }

    /// Zet het hele beeld van de wand in `frame`: de Kaart, de zetelbalk en de knoppen of tegels. `doek` is alleen
    /// nodig als een Graphic op Zaal donker staat ([`Kaartuitvoer::zet_in`](crate::kaart::Kaartuitvoer::zet_in)).
    pub fn zet_in(
        &self,
        frame: &mut Frame,
        middelen: &Kaartmiddelen,
        letters: &mut Letterkast,
        moment: &Moment,
        maat: [u32; 2],
        doek: Option<ImageId>,
    ) {
        let balk = layout2d::teken(&self.zetelbalk, letters, &Moment { breedte: maat[0], ..*moment });
        frame.base = Base::Clear(LEEG);
        self.kaart.teken(middelen, letters, maat, balk.wereld.onscherp_px).zet_in(frame, doek);
        frame.words.extend(balk.streken);
        frame.words.extend(self.bediening(letters, maat[0]));
    }

    /// De knoppen of de tegels over de Kaart, voor een beeld van deze breedte.
    pub fn bediening(&self, letters: &mut Letterkast, breedte: u32) -> Vec<Stroke> {
        let Some(b) = &self.beeld else { return Vec::new() };
        let geen_beelden = layout2d::Beelden::new();
        let mut t = Tekenaar { vel: Vel::nieuw(letters, &geen_beelden, None), stijl: &b.stijl };
        match (&b.stand, &b.meerderheid) {
            (Wandstand::Meerderheid, Some(m)) => t.meerderheid(m, b.vergrendeld),
            _ => t.kaartknoppen(b),
        }
        let mut streken = t.vel.streken;
        op_pixels(&mut streken, breedte as f32 / BREEDTE);
        streken
    }
}

/// Hoe sterk een knop te zien is: vergrendeld trekken de knoppen zich terug, en hun tekst ook.
const KNOP_DEKKING: f32 = 0.62;
const KNOP_VERGRENDELD: f32 = 0.22;
const TEKST_VERGRENDELD: f32 = 0.4;
const PANEEL_DEKKING: f32 = 0.9;
/// Een tegel, zijn streep in de partijkleur, zijn naam en zijn Zetels: gekozen en niet gekozen.
const TEGEL_DEKKING: (f32, f32) = (0.98, 0.55);
const STREEP_DEKKING: (f32, f32) = (1.0, 0.6);
const NAAM_DEKKING: (f32, f32) = (1.0, 0.7);
const ZETELS_DEKKING: (f32, f32) = (0.95, 0.65);
/// Herstel Kabinet: het vlak en de rand in Hoofd.
const HERSTEL_DEKKING: f32 = 0.95;
const HERSTEL_RAND: f32 = 0.35;
/// De rand van een gekozen tegel, de streep in de partijkleur, en waar de tekst begint.
const TEGEL_RAND: f32 = 4.0;
const TEGEL_STREEP: f32 = 16.0;
const TEGEL_TEKST: f32 = 36.0;
/// De ruimte tussen de naam, het getal en de balk van een teller.
const TELLER_GAT: f32 = 6.0;

/// Kiest de dekking bij gekozen of niet.
fn naar(gekozen: bool, (ja, nee): (f32, f32)) -> f32 {
    if gekozen { ja } else { nee }
}

struct Tekenaar<'a> {
    vel: Vel<'a>,
    stijl: &'a Stijl,
}

impl Tekenaar<'_> {
    /// Een vlak met een rand erin, zonder ronding (`docs/vormgeving.md`).
    fn vlak(&mut self, v: Vak, kleur: Ink, rand: Option<(f32, Ink)>) {
        let rect = vak(v.x, v.y, v.b, v.h);
        let border = rand.map(|(wide, ink)| Border { wide, ink });
        self.vel.streken.push(Stroke::Card { rect, radii: [0.0; 4], fill: Fill::Ink(kleur), border });
    }

    fn tekst(&mut self, v: Vak, letter: &str, grootte: f32, kleur: Ink, inhoud: &str, uitlijning: Uitlijning) {
        let l = self.vel.letter(letter, grootte, kleur);
        let l = self.vel.passend(inhoud, l, v.b);
        self.vel.schrijf_in(vak(v.x, v.y, v.b, v.h), inhoud, l, uitlijning);
    }

    /// De `NL`-knop (alleen ingezoomd) en de vier hoekknoppen.
    fn kaartknoppen(&mut self, b: &Wandbeeld) {
        let (k, l) = (&self.stijl.kleuren, &self.stijl.lettertypes);
        let vlak = inkt(k.vlak, if b.vergrendeld { KNOP_VERGRENDELD } else { KNOP_DEKKING });
        let dekking = if b.vergrendeld { TEKST_VERGRENDELD } else { 1.0 };
        let (hoofd, accent) = (inkt(k.hoofd, dekking), inkt(k.accent, dekking));
        if b.ingezoomd {
            self.vlak(NL_KNOP, vlak, None);
            self.tekst(NL_KNOP, &l.kop, 34.0, hoofd, "NL", Uitlijning::Midden);
        }
        for (i, modus) in Kaartmodus::ALLE.into_iter().enumerate() {
            let (v, actief) = (modusknop(i), modus == b.modus);
            self.vlak(v, vlak, actief.then_some((3.0, accent)));
            self.tekst(v, &l.tekst, 24.0, if actief { accent } else { hoofd }, MODUS_NAMEN[i], Uitlijning::Midden);
        }
    }

    /// Grote partijtegels, de tellers van beide Kamers en Herstel Kabinet over een donkere Kaart.
    fn meerderheid(&mut self, m: &Wandmeerderheid, vergrendeld: bool) {
        let (k, l) = (&self.stijl.kleuren, &self.stijl.lettertypes);
        self.vlak(Vak::nieuw(0.0, 0.0, BREEDTE, HOOGTE), inkt(k.achtergrond, PANEEL_DEKKING), None);
        self.teller(TELLER_EK, &m.ek);
        if let Some(tk) = &m.tk {
            self.teller(TELLER_TK, tk);
        }
        for (i, t) in m.tegels.iter().take(MAX_TEGELS).enumerate() {
            let v = tegel(i);
            let rand = if t.gekozen { TEGEL_RAND } else { 0.0 };
            self.vlak(v, inkt(k.vlak, naar(t.gekozen, TEGEL_DEKKING)), t.gekozen.then_some((rand, inkt(k.accent, 1.0))));
            // zonder partijkleur in de partijlijst: Hoofd uit de Stijl
            let partijkleur = t.kleur.parse::<Kleur>().unwrap_or(k.hoofd);
            let streep = Vak::nieuw(v.x + rand, v.y + rand, TEGEL_STREEP, v.h - 2.0 * rand);
            self.vlak(streep, inkt(partijkleur, naar(t.gekozen, STREEP_DEKKING)), None);

            let zetels = match m.tk {
                Some(_) => format!("EK {}  ·  TK {}", t.ek, t.tk),
                None => format!("EK {}", t.ek),
            };
            let links = v.x + rand + TEGEL_TEKST;
            let ruimte = v.x + v.b - rand - 8.0 - links;
            let naam = self.vel.letter(&l.kop, 46.0, inkt(k.hoofd, naar(t.gekozen, NAAM_DEKKING)));
            let getal = self.vel.letter(&l.tekst, 26.0, inkt(k.tekst, naar(t.gekozen, ZETELS_DEKKING)));
            let boven = v.y + (v.h - naam.regel() - getal.regel()) / 2.0;
            // een lange naam past zich aan de tegel aan
            let past = self.vel.passend(&t.kort, naam, ruimte);
            self.vel.schrijf_in(vak(links, boven, ruimte, naam.regel()), &t.kort, past, Uitlijning::Links);
            self.vel.schrijf_in(vak(links, boven + naam.regel(), ruimte, getal.regel()), &zetels, getal, Uitlijning::Links);
        }
        let dekking = if vergrendeld { KNOP_VERGRENDELD } else { HERSTEL_DEKKING };
        self.vlak(HERSTEL_KNOP, inkt(k.vlak, dekking), Some((3.0, inkt(k.hoofd, HERSTEL_RAND))));
        let tekst = inkt(k.hoofd, if vergrendeld { TEKST_VERGRENDELD } else { 1.0 });
        self.tekst(HERSTEL_KNOP, &l.tekst, 32.0, tekst, "Herstel Kabinet", Uitlijning::Midden);
    }

    /// Een teller: de naam van de Kamer, het aantal Zetels groot tegen de drempel, en een balk met
    /// de meerderheidslijn.
    fn teller(&mut self, v: Vak, teller: &Kamerteller) {
        let Kamerteller { zetels, drempel, totaal, .. } = *teller;
        let (k, l) = (&self.stijl.kleuren, &self.stijl.lettertypes);
        let meerderheid = zetels >= drempel;
        let of = |anders: Kleur| inkt(if meerderheid { k.accent } else { anders }, 1.0);
        let naam = self.vel.letter(&l.tekst, 30.0, inkt(k.tekst, 1.0));
        self.vel.schrijf(v.x, v.y, &teller.naam, naam);

        let rij = v.y + naam.regel() + TELLER_GAT;
        let regel = if meerderheid { "meerderheid".to_string() } else { format!("{} tekort", drempel - zetels) };
        let (aantal, uit) = (zetels.to_string(), format!("/ {drempel}"));
        let groot = self.vel.letter(&l.cijfers, 112.0, of(k.hoofd));
        let stukken = [
            (aantal.as_str(), groot),
            (uit.as_str(), self.vel.letter(&l.kop, 40.0, inkt(k.tekst, 1.0))),
            (regel.as_str(), self.vel.letter(&l.tekst, 30.0, of(k.tekst))),
        ];
        self.vel.schrijf_rij(v.x, rij, &stukken, 16.0);

        let balk = Vak::nieuw(v.x, rij + groot.regel() + TELLER_GAT, v.b, 14.0);
        let deel = |n: u32| (n as f32 / totaal.max(1) as f32).min(1.0) * v.b;
        self.vlak(balk, inkt(k.vlak, 1.0), None);
        if zetels > 0 {
            self.vlak(Vak { b: deel(zetels), ..balk }, of(k.hoofd), None);
        }
        self.vlak(Vak::nieuw(v.x + deel(drempel), balk.y - 8.0, 3.0, 30.0), inkt(k.hoofd, 1.0), None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gedeeld::cijfers::Invoer;
    use gedeeld::{Herkomst, Kaartmodus};

    /// VOORBEELDGEGEVENS: verzonnen prognoses voor Utrecht en de Eerste Kamer.
    const CIJFERS: &str = r##"{
      "partijen": [
        {"sleutel":"bbb","naam":"BBB","kort":"BBB","kleur":"#94c11f","doet_mee_in":["PV26","EersteKamer"]},
        {"sleutel":"glpvda","naam":"GroenLinks-PvdA","kort":"GL-PvdA","kleur":"#d0302b","doet_mee_in":["PV26","EersteKamer"]},
        {"sleutel":"vvd","naam":"VVD","kort":"VVD","kleur":"#1f4e9c","doet_mee_in":["PV26","EersteKamer"]}
      ],
      "sets": [
        {"id":"ps2027-PV26","onderdeel":"PV26","jaar":2027,"soort":"prognose","label":"Utrecht prognose","zetels":{"glpvda":20,"bbb":15,"vvd":14}},
        {"id":"ek2027","onderdeel":"EersteKamer","jaar":2027,"soort":"prognose","label":"Eerste Kamer prognose","zetels":{"glpvda":30,"bbb":25,"vvd":20}}
      ],
      "kabinet":["vvd"]
    }"##;

    fn ps() -> Stand {
        let mut s = Stand::default();
        let h = Herkomst { door: "Proef", volgnummer: 1, tijd_ms: 0 };
        s.voer_uit(&Opdracht::ZetUitzendmodus { modus: Uitzendmodus::ProvincialeStaten }, &h).unwrap();
        s.voer_uit(
            &Opdracht::LeesInvoer { bestand: "p.json".into(), ontvangen: "nu".into(), invoer: Invoer::uit_json(CIJFERS) },
            &h,
        )
        .unwrap();
        s
    }

    fn doe(s: &mut Stand, o: Opdracht) {
        s.voer_uit(&o, &Herkomst { door: "Proef", volgnummer: 2, tijd_ms: 0 }).unwrap();
    }

    fn standpunt(letter: &str) -> Camerastand {
        kaart::standpunten().iter().find(|s| s.letter == letter).unwrap().stand
    }

    /// Waar het labelpunt van een Provincie in beeld komt (pixels).
    fn labelpunt(camera: &Camerastand, o: Onderdeel, hoogte: f32) -> [f32; 2] {
        let p = kaart::indeling().provincies.iter().find(|p| p.code == o).unwrap();
        let [x, z] = kaart::naar_kaart(p.labelpunt);
        let [nx, ny] = camera.in_beeld([x, hoogte, z]).unwrap();
        [(nx + 1.0) / 2.0 * BREEDTE, (1.0 - ny) / 2.0 * HOOGTE]
    }

    #[test]
    fn op_heel_nederland_raakt_elke_tik_op_een_labelpunt_zijn_provincie() {
        let camera = standpunt(kaart::NEDERLAND);
        for o in Onderdeel::PROVINCIES {
            let p = labelpunt(&camera, o, DIKTE);
            assert_eq!(kaarttreffer(&camera, p, None), Some(o), "{o:?} op {p:?}");
        }
        // linksboven boven de Noordzee ligt geen Provincie
        assert_eq!(kaarttreffer(&camera, [300.0, 200.0], None), None);
    }

    #[test]
    fn een_tik_op_utrecht_zoomt_in_en_naast_de_kaart_terug_naar_nederland() {
        let mut s = ps();
        let nl = standpunt(kaart::NEDERLAND);
        let utrecht = labelpunt(&nl, Onderdeel::PV26, DIKTE);
        assert_eq!(tik(&s, Some(&nl), utrecht), Some(Opdracht::TikVideowandProvincie { provincie: Some(Onderdeel::PV26) }));
        // op zee: er is niets om naar terug te gaan
        assert_eq!(tik(&s, Some(&nl), [300.0, 200.0]), None);

        doe(&mut s, Opdracht::TikVideowandProvincie { provincie: Some(Onderdeel::PV26) });
        let ingezoomd = standpunt("kaart-PV26");
        // de opgetilde Provincie zelf: niets; naast de Kaart of op NL: terug
        let op_utrecht = labelpunt(&ingezoomd, Onderdeel::PV26, DIKTE + LIFT);
        assert_eq!(tik(&s, Some(&ingezoomd), op_utrecht), None);
        assert_eq!(tik(&s, Some(&ingezoomd), NL_KNOP.midden()), Some(Opdracht::TikVideowandProvincie { provincie: None }));
        let naast = (0..40)
            .map(|i| [100.0 + i as f32 * 40.0, 150.0])
            .find(|p| {
                kaarttreffer(&ingezoomd, *p, Some(Onderdeel::PV26)).is_none() && !modusknop(0).bevat(*p) && !NL_KNOP.bevat(*p)
            })
            .expect("een punt naast de Kaart");
        assert_eq!(tik(&s, Some(&ingezoomd), naast), Some(Opdracht::TikVideowandProvincie { provincie: None }));
        // een buur-Provincie (Gelderland) in beeld: daarheen
        let buur = labelpunt(&ingezoomd, Onderdeel::PV25, DIKTE);
        if (0.0..BREEDTE).contains(&buur[0]) && (0.0..ZETELBALK_BOVEN).contains(&buur[1]) {
            assert_eq!(
                tik(&s, Some(&ingezoomd), buur),
                Some(Opdracht::TikVideowandProvincie { provincie: Some(Onderdeel::PV25) })
            );
        }
        // op de zetelbalk onderin gebeurt niets
        assert_eq!(tik(&s, Some(&ingezoomd), [960.0, 900.0]), None);
    }

    #[test]
    fn de_hoekknoppen_kiezen_de_vier_kleurmodi() {
        let s = ps();
        for (i, modus) in Kaartmodus::ALLE.into_iter().enumerate() {
            assert_eq!(tik(&s, None, modusknop(i).midden()), Some(Opdracht::TikVideowandKaartmodus { modus }));
        }
    }

    #[test]
    fn in_meerderheid_wisselt_een_tegel_en_herstelt_de_knop_het_kabinet() {
        let mut s = ps();
        doe(&mut s, Opdracht::ZetVideowandStand { stand: Wandstand::Meerderheid });
        // de tegels staan op Zetels in de Eerste Kamer
        assert_eq!(tik(&s, None, tegel(0).midden()), Some(Opdracht::TikVideowandPartij { partij: "glpvda".into() }));
        assert_eq!(tik(&s, None, tegel(2).midden()), Some(Opdracht::TikVideowandPartij { partij: "vvd".into() }));
        assert_eq!(tik(&s, None, tegel(3).midden()), None, "geen vierde Partij");
        assert_eq!(tik(&s, None, HERSTEL_KNOP.midden()), Some(Opdracht::TikVideowandHerstelKabinet));
    }

    #[test]
    fn vergrendeld_of_in_de_tweede_kamer_stuurt_een_tik_niets() {
        let mut s = ps();
        doe(&mut s, Opdracht::VergrendelVideowand { aan: true });
        assert_eq!(tik(&s, None, modusknop(1).midden()), None);
        assert_eq!(tik(&Stand::default(), None, modusknop(1).midden()), None);
    }

    #[test]
    fn de_knoppen_en_tegels_liggen_binnen_het_beeld_en_niet_over_elkaar() {
        let mut vakken = vec![NL_KNOP, HERSTEL_KNOP, TELLER_EK, TELLER_TK];
        vakken.extend((0..4).map(modusknop));
        for v in vakken.iter().chain((0..MAX_TEGELS).map(tegel).collect::<Vec<_>>().iter()) {
            assert!(v.x >= 0.0 && v.y >= 0.0 && v.x + v.b <= BREEDTE && v.y + v.h <= HOOGTE, "{v:?}");
        }
        let laatste = tegel(MAX_TEGELS - 1);
        assert!(laatste.y + laatste.h < HERSTEL_KNOP.y && TELLER_EK.y + TELLER_EK.h < tegel(0).y);
        // een aanraakdoel op een grote wand is minstens 64 px
        assert!([NL_KNOP, modusknop(0)].iter().all(|v| v.b >= 64.0 && v.h >= 64.0));
    }

    #[test]
    fn een_tik_telt_bij_het_loslaten_en_een_veeg_niet() {
        let s = ps();
        let nl = standpunt(kaart::NEDERLAND);
        let [x, y] = labelpunt(&nl, Onderdeel::PV26, DIKTE);
        let mut v = Vingers::default();
        // een scherm van 3840 pixels breed
        assert_eq!(v.raak(7, Raak::Begin, [2.0 * x, 2.0 * y], 3840.0), None);
        assert_eq!(v.raak(7, Raak::Beweegt, [2.0 * x + 5.0, 2.0 * y], 3840.0), None);
        let punt = v.raak(7, Raak::Eind, [2.0 * x + 6.0, 2.0 * y - 4.0], 3840.0).expect("een tik");
        assert_eq!(tik(&s, Some(&nl), punt), Some(Opdracht::TikVideowandProvincie { provincie: Some(Onderdeel::PV26) }));
        v.raak(7, Raak::Begin, [900.0, 500.0], BREEDTE);
        assert_eq!(v.raak(7, Raak::Eind, [1300.0, 500.0], BREEDTE), None, "een veeg");
        v.raak(7, Raak::Begin, [900.0, 500.0], BREEDTE);
        v.raak(7, Raak::Afgebroken, [900.0, 500.0], BREEDTE);
        assert_eq!(v.raak(7, Raak::Eind, [900.0, 500.0], BREEDTE), None, "losgelaten zonder begin");
    }
}

//! De Kaart van één beeld in de tijd: welke kleuren, welke Provincie omhoog staat en wat er aan tekst bij hoort.
//!
//! Een [`Kaart`] is gewone gegevens. [`Kaart::volg`] neemt een nieuwe Stand over, en [`Kaart::stap`] rekent één beeld
//! verder op de klok van de uitgang. Tekenen verandert niets.

use std::collections::BTreeMap;

use gedeeld::camera::{Camerapunt, Camerastand};
use gedeeld::cijfers::Cijfers;
use gedeeld::kaart::{self, LIFT, Wereld};
use gedeeld::kaartbeeld::{self, Kaartkleuren, Kaartmodus, Legenda};
use gedeeld::onderdeel::Onderdeel;
use gedeeld::sjabloon::{Kaartstijl, Plek, Stijl, zichtbare_plekken};
use gedeeld::uitslagindeling::Volgorde;
use gedeeld::videowand::Wandstand;
use gedeeld::zaalprofiel::Zaalprofiel;
use gedeeld::{Kaartbeeld, Rol, Stand, Uitzendmodus};
use glam::Vec3;

use super::bijschrift::{self, KOLOMBREEDTE, KOLOMMEN_BOVEN, KOLOMMEN_LINKS, Opmaak};
use super::kleuren::{doelkleuren, heeft_gemeentecijfers};
use super::land::rang;
use super::zetels::{Stoelgroep, verdeling};
use super::{Landstaat, Wissel, eindkleur, gemeenten, randkleur, vloei};
use crate::klok::{Beeldklok, Beeldtijd};

/// De gemeentegrenzen: hoe donker tegen de kleur van de Provincie, en hun dekking.
const GROEF_DONKER: f32 = 0.30;
const GROEF_DEKKING: f32 = 0.62;
/// Hoe zichtbaar de buurlanden zijn als een Provincie in beeld staat, en hoeveel km ze lager liggen.
const BUREN_DEKKING: f32 = 0.45;
const BUREN_LAGER: f32 = kaart::DIKTE * 0.6;
/// Seconden bij snelheid 100. Het land komt los nadat de camera is gaan bewegen.
pub(super) const KLEUR_DUUR: f32 = 0.58;
const LIFT_DUUR: f32 = 1.25;
/// Deel van de camerarit waarin de oude tekst uit beeld verdwijnt.
const VERTREK: f32 = 0.13;
/// Vanaf dit moment, in seconden van de opbouw van de Stoelen, staat alles er.
const STOELEN_KLAAR: f32 = 5.0;

/// Wat de Kaart uit de laatste Stand nodig heeft.
#[derive(Clone, Debug)]
pub(super) struct Gegevens {
    ps: bool,
    kaartbeeld: Option<Kaartbeeld>,
    kleuren: Kaartkleuren,
    pub cijfers: Cijfers,
    indeling: Volgorde,
    pub stijl: Stijl,
    /// Waar de Graphic in hetzelfde beeld staat: daar wijkt de legenda voor uit.
    bezet: Vec<Plek>,
}

/// Het Kaartbeeld van dit beeld: in de Ether dat van de Ether, in het Voorbeeld wat na Toon in de Ether zou staan (ook dat
/// van een klaargezette Partij uitgelicht op een Provincie).
fn kaartbeeld_voor(stand: &Stand, rol: Rol) -> Option<Kaartbeeld> {
    match rol {
        Rol::Ether | Rol::Reserve => stand.ether_kaartbeeld.clone(),
        Rol::Voorbeeld => stand.kaartbeeld_voor_voorbeeld(),
        // in Meerderheid ligt de Kaart neutraal en donker achter de tegels
        Rol::Videowand => (stand.videowand.stand == Wandstand::Kaart).then(|| stand.videowand.kaartbeeld.clone()),
    }
}

/// De plekken van de Blokken die de Graphic in dit beeld echt laat zien.
fn bezet(stand: &Stand, rol: Rol, profiel: &Zaalprofiel) -> Vec<Plek> {
    let blokken = match rol {
        Rol::Ether | Rol::Reserve => stand.blokken_in_beeld(false, profiel),
        Rol::Voorbeeld => stand.blokken_in_beeld(true, profiel),
        Rol::Videowand => crate::videowand::zetelbalk(stand)
            .and_then(|g| {
                let sjabloon = stand.sjabloon(&g.sjabloon_id())?;
                let cijfers = g.cijfers();
                Some(sjabloon.vul_in_voor(&g.invulling(), cijfers.as_ref().unwrap_or(&stand.cijfers), &stand.stijl, profiel))
            })
            .unwrap_or_default(),
    };
    zichtbare_plekken(&blokken)
}

/// Wat er in één beeld van buiten komt.
#[derive(Clone, Copy, Debug)]
pub struct Kaartmoment<'a> {
    /// De klok van deze uitgang: daarop bewegen de kleuren, het land en de tekst.
    pub klok: &'a Beeldklok,
    /// De uitzendtijd van de server in seconden, alleen voor het eindeloze bewegen van de achtergrond.
    pub uitzendtijd: f64,
    /// Waar de camera van dit beeld staat.
    pub punt: Camerapunt,
    /// De overvloeier in de Ether; de andere beelden kijken er niet naar.
    pub wissel: Wissel,
}

/// De Kaart van één beeld: de Ether (ook de Reserve), het Voorbeeld of de Videowand.
#[derive(Clone, Debug)]
pub struct Kaart {
    pub(super) rol: Rol,
    pub(super) gegevens: Option<Gegevens>,
    /// Of er sinds de laatste stap een nieuwe Stand is.
    nieuw: bool,
    vorige_stap: Option<Beeldtijd>,
    pub(super) uitzendtijd: f64,

    /// Waar de camera het laatst op de Kaart stond: daar blijft hij als de Kaart wegvloeit.
    pub(super) camera: Camerastand,
    snede: Option<u32>,
    zichtbaar: bool,
    pub(super) dekking: f32,
    pub(super) zonder_land: bool,
    /// Hoe zichtbaar alle tekst is bij de sprong vanaf het AR-paneel.
    bijschrift: f32,

    /// De kleuren van alle gemeenten en dan van de twaalf Provincies: waar ze vandaan komen, zijn en heen gaan.
    kleur_van: Vec<Vec3>,
    kleur_nu: Vec<Vec3>,
    kleur_doel: Vec<Vec3>,
    kleur_tijd: f32,
    /// Wanneer elke Provincie begint te kleuren, op [`Kaart::kleur_tijd`].
    start: [f32; 12],
    /// Starttijden van de rijen. Een correctie kan een kleur opnieuw laten
    /// overvloeien zonder de opbouw van de andere rijen te onderbreken.
    opbouw: Option<[f32; 12]>,
    pub(super) kleuren: Kaartkleuren,
    pub(super) grootste: bool,

    focus: Option<Onderdeel>,
    vorige_focus: Option<Onderdeel>,
    lift_tijd: f32,
    lift_van: [f32; 12],
    pub(super) lift: [f32; 12],
    buren: f32,

    /// Hoe ver de camerarit naar de nieuwe focus is (0 tot 1).
    rit_tijd: f32,
    vertrek_dekking: f32,
    label_dekking: f32,
    pub(super) opmaak: Opmaak,
    pub(super) labels_aan: bool,
    gewenste_legenda: Option<Legenda>,
    pub(super) legenda: Option<(Legenda, Plek)>,
    /// De waarde in elk label. Die wisselt pas halverwege de nieuwe kleur.
    pub(super) waarden: [String; 12],
    pub(super) stoel_tijd: f32,
    stoel_provincie: Option<Onderdeel>,
    pub(super) stoelen: Vec<Stoelgroep>,
}

impl Kaart {
    pub fn nieuw(rol: Rol) -> Self {
        let vlakken = vec![Vec3::ZERO; gemeenten().len() + 12];
        Self {
            rol,
            gegevens: None,
            nieuw: false,
            vorige_stap: None,
            uitzendtijd: 0.0,
            camera: kaart::standpunten()[0].stand,
            snede: None,
            zichtbaar: false,
            dekking: 0.0,
            zonder_land: false,
            bijschrift: 1.0,
            kleur_van: vlakken.clone(),
            kleur_nu: vlakken.clone(),
            kleur_doel: vlakken,
            kleur_tijd: 0.0,
            start: [0.0; 12],
            opbouw: None,
            kleuren: Kaartkleuren::default(),
            grootste: false,
            focus: None,
            vorige_focus: None,
            lift_tijd: 0.0,
            lift_van: [0.0; 12],
            lift: [0.0; 12],
            buren: 0.0,
            rit_tijd: 1.0,
            vertrek_dekking: 1.0,
            label_dekking: 1.0,
            opmaak: Opmaak::OpKaart,
            labels_aan: false,
            gewenste_legenda: None,
            legenda: None,
            waarden: Default::default(),
            stoel_tijd: 0.0,
            stoel_provincie: None,
            stoelen: Vec::new(),
        }
    }

    fn is_ether(&self) -> bool {
        matches!(self.rol, Rol::Ether | Rol::Reserve)
    }

    /// Hoe dekkend dit beeld over de Zaal ligt: 0 is weg, en tussen 0 en 1 vloeit het over.
    pub fn dekking(&self) -> f32 {
        self.dekking
    }

    /// Roep aan bij elke nieuwe Stand, vóór de [`Kaart::stap`] van dat beeld.
    pub fn volg(&mut self, stand: &Stand, profiel: &Zaalprofiel) {
        let ps = stand.uitzendmodus == Uitzendmodus::ProvincialeStaten;
        let kaartbeeld = kaartbeeld_voor(stand, self.rol).filter(|_| ps);
        let kleuren = kaartbeeld.as_ref().map(|kb| kb.kleuren(&stand.cijfers, &stand.stijl.kaart)).unwrap_or_default();
        self.nieuw = true;
        self.gegevens = Some(Gegevens {
            ps,
            kleuren,
            cijfers: if ps { stand.cijfers.clone() } else { Cijfers::default() },
            indeling: stand.uitslagindeling.clone(),
            stijl: stand.stijl.clone(),
            bezet: if kaartbeeld.is_some() { bezet(stand, self.rol, profiel) } else { Vec::new() },
            kaartbeeld,
        });
    }

    /// Eén beeld verder. Roep aan voor elk beeld, ook als de Kaart niet te zien is.
    pub fn stap(&mut self, m: &Kaartmoment) {
        let nu = m.klok.nu();
        let dt = self.vorige_stap.replace(nu).map_or(0.0, |v| nu.sinds(v));
        self.uitzendtijd = m.uitzendtijd;
        let Some(g) = self.gegevens.take() else { return };
        self.stap_beeld(&g, m, dt);
        self.gegevens = Some(g);
        self.nieuw = false;
    }

    fn stap_beeld(&mut self, g: &Gegevens, m: &Kaartmoment, dt: f32) {
        let zichtbaar = g.ps && m.punt.wereld == Wereld::Kaart;
        // bij een knip of een wissel naar de Kaart staat alles meteen goed
        let meteen = zichtbaar && (!self.zichtbaar || self.snede != Some(m.punt.snede));
        let wissel = if self.is_ether() { m.wissel } else { Wissel::default() };
        self.zichtbaar = zichtbaar;
        if zichtbaar {
            self.snede = Some(m.punt.snede);
            self.camera = m.punt.stand;
        }
        self.dekking = if g.ps { wissel.dekking(Wereld::Kaart, zichtbaar) } else { 0.0 };
        (self.zonder_land, self.bijschrift) = wissel.kaart_bij_sprong();
        if !g.ps {
            return;
        }
        // de focus volgt de camera; op de Zaal blijft de Kaart zoals hij was
        let focus = if zichtbaar { m.punt.provincie } else { self.focus };
        // bij de sprong komt het land al in kleur aan
        let overvloei =
            meteen && wissel.sprong().is_none() && matches!(wissel.wereldwissel(), Some((naar, _)) if naar == Wereld::Kaart);
        if self.nieuw || focus != self.focus || meteen {
            self.neem_kleuren(g, focus, meteen, overvloei);
        }
        if focus != self.focus {
            self.lift_van = self.lift;
            self.lift_tijd = 0.0;
            // Bij een onderbroken vertrek hoort de zichtbare tekst nog bij de vorige focus.
            if self.rit_tijd >= VERTREK {
                self.vorige_focus = self.focus;
            }
            self.vertrek_dekking = self.label_dekking;
            self.rit_tijd = 0.0;
            self.focus = focus;
        }
        let tempo = f32::from(g.stijl.snelheid.max(1)) / 100.0;
        // De server stuurt de camera op uitzendtijd, onafhankelijk van de snelheid van de Stijl.
        self.rit_tijd = if meteen { 1.0 } else { (self.rit_tijd + dt / kaart::ZOOM_S).min(1.0) };
        if meteen || !self.is_ether() {
            self.stoel_tijd = STOELEN_KLAAR;
        } else if self.rit_tijd >= 0.97 {
            self.stoel_tijd = (self.stoel_tijd + dt * tempo).min(STOELEN_KLAAR);
        } else if self.rit_tijd >= VERTREK {
            self.stoel_tijd = 0.0;
        }
        if meteen && !(overvloei && self.opbouw.is_some()) {
            self.opbouw = None;
            self.start = [0.0; 12];
            self.kleur_tijd = KLEUR_DUUR;
        } else {
            self.kleur_tijd += dt * tempo;
            if self.opbouw.is_some_and(|tijden| tijden.iter().all(|t| self.kleur_tijd >= t + KLEUR_DUUR)) {
                self.opbouw = None;
            }
        }
        let voortgang = self.start.map(|start| vloei((self.kleur_tijd - start) / KLEUR_DUUR));
        for (i, nu) in self.kleur_nu.iter_mut().enumerate() {
            let k = voortgang[provincie_van_vlak(i)];
            // op het eind precies de doelkleur, zonder rekenfout
            *nu = if k >= 1.0 { self.kleur_doel[i] } else { self.kleur_van[i].lerp(self.kleur_doel[i], k) };
        }
        let stap = if meteen { 1.0 } else { dt * tempo / LIFT_DUUR };
        self.lift_tijd = (self.lift_tijd + stap).min(1.0);
        for (i, p) in Onderdeel::PROVINCIES.into_iter().enumerate() {
            self.lift[i] = if focus == Some(p) {
                self.lift_van[i] + (LIFT - self.lift_van[i]) * vloei((self.lift_tijd - 0.18) / 0.82)
            } else {
                self.lift_van[i] * (1.0 - vloei(self.lift_tijd / 0.78))
            };
        }
        // de buurlanden komen op zodra een Provincie in beeld staat
        self.buren = if focus.is_some() { (self.buren + stap).min(1.0) } else { (self.buren - stap).max(0.0) };
        self.stap_bijschrift(g);
    }

    /// Nieuwe doelkleuren na een nieuwe Stand of een andere focus.
    fn neem_kleuren(&mut self, g: &Gegevens, focus: Option<Onderdeel>, meteen: bool, overvloei: bool) {
        let stijl = &g.stijl.kaart;
        let kb = g.kaartbeeld.as_ref();
        let nieuw = &g.kleuren;
        let doel = doelkleuren(gemeenten(), nieuw, focus, stijl);
        let grootste = kb.is_some_and(|k| k.modus == Kaartmodus::GrootstePartij);
        let labels_aan = kb.is_some_and(|k| k.labels);
        let overzicht =
            grootste && focus.is_none() && self.is_ether() && self.zichtbaar && !nieuw.winnaars.is_empty() && labels_aan;
        let vanaf_leeg = !meteen && self.kleuren.winnaars.is_empty() && self.focus.is_none();
        let begin = overzicht && (overvloei || vanaf_leeg);
        if let Some(tijden) = self.opbouw.as_mut().filter(|_| overzicht && !meteen && !begin) {
            bijschrift::vul_aan(tijden, &self.kleuren.winnaars, &nieuw.winnaars, self.kleur_tijd);
            let mut opnieuw = [false; 12];
            for (i, p) in Onderdeel::PROVINCIES.iter().enumerate() {
                if !self.kleuren.winnaars.contains_key(p) && nieuw.winnaars.contains_key(p) {
                    self.start[i] = tijden[i];
                    opnieuw[i] = true;
                }
            }
            // Wijzig alleen Provincies met een nieuw doel, vanaf hun zichtbare kleur.
            for (i, kleur) in doel.iter().enumerate() {
                if *kleur != self.kleur_doel[i] {
                    let p = provincie_van_vlak(i);
                    self.start[p] = self.start[p].max(self.kleur_tijd);
                    opnieuw[p] = true;
                }
            }
            for (i, van) in self.kleur_van.iter_mut().enumerate() {
                if opnieuw[provincie_van_vlak(i)] {
                    *van = self.kleur_nu[i];
                }
            }
            self.kleur_doel = doel;
        } else if doel != self.kleur_doel
            || begin
            || nieuw.waarden != self.kleuren.waarden
            || self.focus != focus
            || (self.opbouw.is_some() && !overzicht)
        {
            self.start = [0.0; 12];
            if begin {
                if overvloei {
                    self.kleur_nu.fill(eindkleur(None, false, stijl));
                }
                // bij een overvloeier wacht de opbouw tot de Kaart goed te zien is
                bijschrift::vul_aan(&mut self.start, &BTreeMap::new(), &nieuw.winnaars, if overvloei { 0.60 } else { 0.0 });
            } else if !meteen && self.focus.is_some() && focus.is_none() {
                // Laat eerst het onderschrift verdwijnen en de camera uitzoomen.
                self.start.fill(0.64);
            }
            self.opbouw = begin.then_some(self.start);
            self.kleur_van.clone_from(&self.kleur_nu);
            self.kleur_tijd = 0.0;
            self.kleur_doel = doel;
        }
        self.gewenste_legenda = kb.filter(|k| k.legenda).and_then(|k| {
            // zonder cijfers blijven de kolomkoppen staan
            let kolommen = grootste && focus.is_none() && labels_aan;
            let leeg = || Legenda { titel: "Grootste partij".into(), vakken: Vec::new() };
            k.legenda(&g.cijfers, focus, stijl).or_else(|| kolommen.then(leeg))
        });
        self.labels_aan = labels_aan;
        self.grootste = grootste;
        self.kleuren.clone_from(nieuw);
    }

    /// De focus waar de tekst bij hoort. Tijdens een rit verdwijnen de oude namen eerst. De nieuwe verschijnen pas als de
    /// camera afremt. Een knip zet de hele compositie direct goed.
    pub(super) fn tekstfocus(&self) -> Option<Onderdeel> {
        if self.rit_tijd < VERTREK { self.vorige_focus } else { self.focus }
    }

    /// Hoe dekkend alle tekst is.
    pub(super) fn tekstdekking(&self) -> f32 {
        self.label_dekking * self.dekking * self.bijschrift
    }

    /// Hoe dekkend de uitslag in een rij is, tijdens de opbouw.
    pub(super) fn rijdekking(&self, rij: usize) -> f32 {
        match self.opbouw {
            Some(tijden) if self.kolommen() && self.kleuren.winnaars.contains_key(&Onderdeel::PROVINCIES[rij]) => {
                vloei((self.kleur_tijd - tijden[rij]) / KLEUR_DUUR)
            }
            _ => 1.0,
        }
    }

    /// Of de uitslagen in kolommen naast het land staan.
    pub(super) fn kolommen(&self) -> bool {
        self.opmaak == Opmaak::NaastLand && self.grootste && self.labels_aan
    }

    pub(super) fn stoelen_totaal(&self) -> u32 {
        self.stoelen.iter().map(|s| s.aantal).sum()
    }

    fn stap_bijschrift(&mut self, g: &Gegevens) {
        let vol = self.dekking > 0.0;
        let vertrek = self.rit_tijd < VERTREK;
        let focus = self.tekstfocus();
        self.label_dekking = if vertrek {
            self.vertrek_dekking * (1.0 - vloei(self.rit_tijd / VERTREK))
        } else {
            vloei((self.rit_tijd - 0.86) / 0.14)
        };
        let opmaak = if vertrek {
            self.opmaak
        } else if !g.bezet.is_empty() || self.rol == Rol::Videowand {
            Opmaak::OpKaart
        } else if focus.is_some() {
            Opmaak::OnderProvincie
        } else if vol && bijschrift::staat_naast_het_land(&self.camera) {
            Opmaak::NaastLand
        } else {
            Opmaak::OpKaart
        };
        let anders = opmaak != self.opmaak;
        self.opmaak = opmaak;

        let detail = focus.filter(|_| opmaak == Opmaak::OnderProvincie && self.grootste && self.labels_aan && vol);
        if self.nieuw || anders || detail != self.stoel_provincie {
            let groepen = detail.map(|p| verdeling(&g.cijfers, &g.indeling, &g.stijl, p));
            self.stoelen = groepen.unwrap_or_default();
            self.stoel_provincie = detail;
        }
        if !vertrek {
            self.legenda = self.gewenste_legenda.as_ref().filter(|_| vol).and_then(|l| self.legendaplek(g, l, focus));
        }
        for (i, p) in Onderdeel::PROVINCIES.iter().enumerate() {
            let halverwege = self.kleur_tijd - self.start[i] >= KLEUR_DUUR / 2.0;
            if anders || self.kolommen() || halverwege || !self.stoelen.is_empty() {
                self.waarden[i] = self.waarde(*p, detail);
            }
        }
    }

    fn legendaplek(&self, g: &Gegevens, l: &Legenda, focus: Option<Onderdeel>) -> Option<(Legenda, Plek)> {
        let hoogte = kaartbeeld::LEGENDA_HOOGTE;
        if self.kolommen() {
            let (x, breedte) = (KOLOMMEN_LINKS as i32, KOLOMBREEDTE as u32);
            return Some((l.clone(), Plek { x, y: KOLOMMEN_BOVEN, breedte, hoogte }));
        }
        if self.opmaak == Opmaak::OnderProvincie {
            let mut l = l.clone();
            if self.grootste && focus.is_some_and(|f| heeft_gemeentecijfers(gemeenten(), &self.kleuren, f)) {
                l.titel = "Grootste partij per gemeente".into();
            }
            let breedte = l.breedte();
            let y = if self.stoelen.is_empty() { 865 } else { 945 };
            return Some((l, Plek { x: (1920 - breedte as i32) / 2, y, breedte, hoogte }));
        }
        let plek = match focus {
            Some(_) => kaartbeeld::legendaplek_bij_provincie(l.breedte(), &g.bezet),
            None => kaartbeeld::legendaplek(l.breedte(), &g.bezet),
        };
        Some((l.clone(), plek?))
    }

    /// De waarde in het label van een Provincie: haar zetels in een kolom, of wat het Kaartbeeld erbij geeft.
    fn waarde(&self, p: Onderdeel, detail: Option<Onderdeel>) -> String {
        let tekst = self.kleuren.waarden.get(&p);
        let winnaar = self.kleuren.winnaars.get(&p);
        match (winnaar, tekst) {
            (Some((_, zetels)), _) if self.kolommen() => zetels.to_string(),
            _ if !self.stoelen.is_empty() && Some(p) == detail => format!("{} zetels", self.stoelen_totaal()),
            (_, Some(t)) if self.grootste && self.opmaak == Opmaak::OnderProvincie => {
                format!("{t} {}", if winnaar.is_some_and(|(_, z)| *z == 1) { "zetel" } else { "zetels" })
            }
            _ => tekst.cloned().unwrap_or_default(),
        }
    }

    /// De kleuren en hoogten van het land in dit beeld.
    pub(super) fn landstaat(&self, stijl: &Kaartstijl) -> Landstaat {
        let mut staat = Landstaat::default();
        for (i, p) in Onderdeel::PROVINCIES.into_iter().enumerate() {
            let kleur = self.kleur_nu[gemeenten().len() + i];
            staat.provincie(p, kleur, randkleur(kleur, stijl), kleur);
            staat.hoogte(p, 1.0, self.lift[i]);
            staat.groeven(p, kleur * GROEF_DONKER, GROEF_DEKKING * self.lift[i] / LIFT);
        }
        for (i, kleur) in self.kleur_nu.iter().take(gemeenten().len()).enumerate() {
            staat.gemeente(i, *kleur);
        }
        let ver = eindkleur(None, true, stijl);
        staat.buren(ver, randkleur(ver, stijl), BUREN_DEKKING * vloei(self.buren), -BUREN_LAGER);
        staat
    }
}

/// De Provincie van een gemeente, of van de twaalf vlakken erna.
fn provincie_van_vlak(i: usize) -> usize {
    match gemeenten().get(i) {
        Some((_, p)) => rang(*p).expect("elke gemeente ligt in een Provincie"),
        None => i - gemeenten().len(),
    }
}

//! Het Podiumbeeld in de tijd: het glas dat uit het hout komt, de vormen die groeien en naar nieuwe cijfers schuiven, en
//! de beelden op de ledschermen. Wat er staat, komt uit [`gedeeld::podiumbeeld`], en waar het staat uit
//! [`super::podium`].

use std::f32::consts::{FRAC_PI_2, FRAC_PI_4};

use gedeeld::ar::{Arbeeld, Ledwand};
use gedeeld::kaart::indeling as kaartindeling;
use gedeeld::onderdeel::Onderdeel;
use gedeeld::podiumbeeld::{Bord, Podiumbeeld};
use gedeeld::sjabloon::Stijl;
use gedeeld::{Kleur, Stand};
use glam::{Affine3A, Quat, Vec3, Vec4};
use heaven_asset::Stroke;

use super::bord;
use super::net::{Net, Rij, licht};
use super::opzet::{Ding, Soort, Vlakbeeld, Wandkaart};
use super::pakket::{Ledrol, Ledvlak, Pakket};
use super::podium::{self, Indeling, Opstelling, Soort as Stuksoort};
use super::ruimte::{Houding, uitloop, vloei};
use super::set::Middelen;
use super::vlucht::{kadreer_in, rechtop};
use crate::kaart::Landstaat;
use crate::layout2d::vel::Vel;
use crate::layout2d::{Beeld, Beelden, Letterkast};

/// Het land op de ledwand, zoals op de kaarten van het programma, en dat van de buren.
const LAND: Kleur = Kleur { r: 0xb0, g: 0xbe, b: 0xcb };
const BUITENLAND: Kleur = Kleur { r: 0xce, g: 0xda, b: 0xe5 };
/// Hoe breed een grens is naast het land, in km.
const GRENS_KM: f32 = 1.3;
/// Waar de vorm van de buurlanden in het oosten ophoudt, in km.
const OOSTRAND: f32 = 360.0;
/// Een ledscherm is in de studio iets donkerder dan het beeld zelf.
const LEDLICHT: f32 = 0.92;
/// Zo lang doet een vorm over groeien, en over de weg naar nieuwe cijfers.
const GROEI: f32 = 0.6;

/// Een studio zonder ledwand in haar pakket: daar vliegt het land dan vandaan.
const WAND: Ledwand = Ledwand { positie: [0.0, 1.75, -4.455], breedte: 3.0, hoogte: 2.035 };

/// Een vlak van 1 bij 1 dat plat ligt, met zijn bovenkant van de camera af.
pub fn plat() -> Affine3A {
    Affine3A::from_quat(Quat::from_rotation_x(-FRAC_PI_2))
}

/// Het vak voor een Provincie op de ledwand, onder de titel: x en y van het midden, breedte en hoogte in meter. Hij
/// staat naast de presentator, en dat is voor elke camera ergens anders.
fn wandvak(o: Onderdeel, camera: Vec3) -> [f32; 4] {
    let b = kaartindeling().provincies.iter().find(|p| p.code == o).map_or([0.0; 4], |p| p.bbox);
    let breder_dan_hoog = b[2] - b[0] > 1.2 * (b[3] - b[1]);
    let x = match (camera.x > 0.5 && camera.z < 6.0, breder_dan_hoog) {
        (true, true) => -1.70,
        (true, false) => 0.28,
        _ => 1.0,
    };
    [x, -0.07, 1.15, 0.90]
}

#[derive(Clone, PartialEq)]
struct Getoond {
    beeld: Podiumbeeld,
    ar: Arbeeld,
    stijl: Stijl,
    middelen: Middelen,
    /// Van `podium.json`.
    versie: u32,
}

/// Hoe ver alles is, elk van 0 tot 1.
pub struct Verloop {
    /// Seconden sinds deze inhoud er staat, en sinds het vorige beeld.
    pub tijd: f32,
    pub dt: f32,
    /// Het glas dat uit het hout komt, de inhoud die wisselt, en hoeveel er blijft als het land wegvliegt.
    pub omhoog: f32,
    pub inhoud: f32,
    pub blijft: f32,
    /// Het Voorbeeld toont meteen het eind.
    pub meteen: bool,
    /// Het land is onderweg naar de Kaart of terug: dan staat het niet ook nog op het glas.
    pub vliegt: bool,
}

/// Wat het Podiumbeeld in dit beeld laat zien.
#[derive(Default)]
pub struct Podiumdeel {
    /// De ledschermen en de wanden, van achter naar voren.
    pub wanden: Vec<Ding>,
    /// De schaduw van het glas en het licht van de streepjes, plat op de vloer.
    pub vloer: Vec<Rij>,
    /// Per stuk van [`Podiumstaat::vormen`] een rij.
    pub blokken: Vec<Rij>,
    /// De kaart op het glas.
    pub land: Option<Landstaat>,
    /// Waar het glas staat, zolang het er is.
    pub glas: Option<Affine3A>,
    pub tekst: Vec<Rij>,
}

#[derive(Default)]
pub struct Podiumstaat {
    /// Of de camera in beeld het glas en de streepjes toont.
    pub aan: bool,
    /// Of op die camera het grote scherm vooraan staat.
    pub groot_scherm: bool,
    /// Waar de studiocamera staat.
    pub oog: Vec3,
    /// Hoe vaak er iets anders in beeld kwam.
    pub gebouwd: u32,
    opstelling: Opstelling,
    /// Vanaf dit stuk staan ze op de vloer in plaats van op het glas.
    op_vloer: usize,
    /// Waar elk stuk stond voor de laatste cijfers, en hoe lang die er al zijn.
    van: Vec<Houding>,
    sinds: f32,
    getoond: Option<Getoond>,
    /// Voor welke camera de kaart op de ledwand staat.
    kaart_voor: Option<Vec3>,
}

impl Podiumstaat {
    /// Zet neer wat bij de laatste cijfers hoort. Geeft of er iets anders in beeld komt.
    pub fn bouw(&mut self, stand: &Stand, ar: &Arbeeld, middelen: &Middelen, (indeling, versie): (&Indeling, u32)) -> bool {
        let nieuw = Getoond {
            beeld: stand.podiumbeeld(ar),
            ar: ar.clone(),
            stijl: stand.stijl.clone(),
            middelen: middelen.clone(),
            versie,
        };
        if self.getoond.as_ref() == Some(&nieuw) {
            return false;
        }
        self.kaart_voor = None;
        let (opstelling, op_vloer) = podium::opstelling(&nieuw.beeld, indeling);
        // hetzelfde beeld met andere cijfers: elke vorm schuift naar zijn nieuwe plek
        let zelfde = self.getoond.as_ref().is_some_and(|g| g.ar == *ar)
            && opstelling.stukken.len() == self.opstelling.stukken.len()
            && op_vloer == self.op_vloer;
        self.van = if zelfde { self.nu() } else { opstelling.stukken.iter().map(|s| s.plek).collect() };
        self.sinds = 0.0;
        (self.opstelling, self.op_vloer) = (opstelling, op_vloer);
        self.getoond = Some(nieuw);
        self.gebouwd += 1;
        true
    }

    /// Of dit beeld er al staat, met deze maten.
    pub fn toont(&self, ar: &Arbeeld, versie: u32) -> bool {
        self.getoond.as_ref().is_some_and(|g| g.ar == *ar && g.versie == versie)
    }

    /// De vormen van de blokken en de streepjes, in de volgorde van [`Podiumdeel::blokken`].
    pub fn vormen(&self) -> impl Iterator<Item = Net> + '_ {
        self.opstelling.stukken.iter().filter_map(|s| podium::vorm(s.soort))
    }

    /// Alle tekst van het Podiumbeeld, als streken in een beeld van [`bord::MAAT`].
    pub fn bord(&self, letters: &mut Letterkast, beelden: &Beelden, wandkaart: Beeld) -> Vec<Stroke> {
        let Some(g) = &self.getoond else { return Vec::new() };
        let mut vel = Vel::nieuw(letters, beelden, None);
        bord::alles(&mut vel, &g.stijl, &g.beeld, g.ar.provincie().map(|_| wandkaart));
        vel.streken
    }

    /// Bij één Provincie: het land op de ledwand naast de presentator, zoals deze camera hem ziet. Alleen als het
    /// opnieuw getekend moet worden.
    pub fn wandkaart(&mut self) -> Option<Wandkaart> {
        let g = self.getoond.as_ref().filter(|_| self.kaart_voor != Some(self.oog))?;
        self.kaart_voor = Some(self.oog);
        let eigen = g.ar.provincie()?;
        let (midden, schaal, waar) = kadreer_in(&g.ar, wandvak(eigen, self.oog));
        let land =
            Houding { plek: waar.extend(0.0) - rechtop() * (midden * schaal), draai: rechtop(), maat: Vec3::splat(schaal) };
        // tussen de Provincies zit een kier voor het reliëf op de Kaart. Plat op de wand is dat een witte grens: hetzelfde
        // land in het wit, naar alle kanten iets verschoven
        let kanten = [0, 1, 2, 3, 4, 5, 6, 7].map(|i| Quat::from_rotation_y(i as f32 * FRAC_PI_4) * Vec3::X * GRENS_KM);
        let mut lagen: Vec<Landstaat> = kanten
            .into_iter()
            .chain([Vec3::ZERO])
            .map(|kant| {
                let mut s = Landstaat::default();
                s.plaats((land.vorm() * Affine3A::from_translation(kant)).into());
                Onderdeel::PROVINCIES.into_iter().for_each(|o| s.provincie(o, Vec3::ONE, Vec3::ONE, Vec3::ONE));
                s.buren(licht(BUITENLAND), licht(BUITENLAND), 1.0, 0.0);
                s
            })
            .collect();
        if let Some(boven) = lagen.last_mut() {
            for o in Onderdeel::PROVINCIES {
                let kleur = g.beeld.wandkleur.filter(|_| o == eigen).unwrap_or(LAND);
                boven.provincie(o, licht(kleur), Vec3::ONE, Vec3::ONE);
            }
        }
        let oost = Houding::op([OOSTRAND + 350.0, 0.0, 0.0]).groot(Vec3::new(700.0, 1.0, 900.0));
        Some(Wandkaart { oost: Rij::nieuw(land.vorm() * oost.vorm(), licht(BUITENLAND).extend(1.0)), lagen })
    }

    /// Waar het land staat dat naar volledig beeld kan vliegen: op het glas, of bij één Provincie op de ledwand. Geeft
    /// de plek van het vlak en het vak daarop.
    pub fn landbegin(&self, ar: &Arbeeld, ledwand: Option<Ledwand>, indeling: &Indeling) -> (Houding, [f32; 4]) {
        let op_glas = self.getoond.as_ref().filter(|g| g.ar == *ar).and_then(|g| podium::landvak(&g.beeld.bord));
        match (op_glas, ar.provincie()) {
            (Some(vak), _) => (indeling.glas.plek(indeling.vloer), vak),
            (_, o) => (Houding::op(ledwand.unwrap_or(WAND).positie), o.map_or([0.0, -0.13, 2.7, 1.62], |o| wandvak(o, self.oog))),
        }
    }

    /// De kleur van een Provincie op het glas; de Kaart heeft soms een andere.
    pub fn landkleur(&self, o: Onderdeel) -> Option<Kleur> {
        let land = match &self.getoond.as_ref()?.beeld.bord {
            Bord::Winnaars { land, .. } | Bord::Kaart { land, .. } => land,
            _ => return None,
        };
        land.iter().find(|l| l.0 == o).map(|l| l.1)
    }

    /// Waar elke vorm nu staat, onderweg van de vorige cijfers naar deze.
    fn nu(&self) -> Vec<Houding> {
        let f = vloei(self.sinds / GROEI);
        let tussen = |(van, s): (&Houding, &podium::Stuk)| Houding {
            plek: van.plek.lerp(s.plek.plek, f),
            draai: s.plek.draai,
            maat: van.maat.lerp(s.plek.maat, f),
        };
        self.van.iter().zip(&self.opstelling.stukken).map(tussen).collect()
    }

    /// Zet alles op zijn plek voor dit beeld.
    pub fn beweeg(
        &mut self,
        pakket: Option<&Pakket>,
        ledwand: Option<Ledwand>,
        indeling: &Indeling,
        eigen_ledwand: bool,
        v: &Verloop,
    ) -> Podiumdeel {
        self.sinds = if v.meteen { GROEI } else { self.sinds + v.dt };
        let mut uit = Podiumdeel::default();
        let Some(g) = &self.getoond else { return uit };
        let f = v.omhoog * v.inhoud * v.blijft;
        let led = Vec4::new(f * LEDLICHT, f * LEDLICHT, f * LEDLICHT, f);
        let vlak = |positie: [f32; 3], draai: f32, b: f32, h: f32| {
            Houding { plek: positie.into(), draai: Quat::from_rotation_y(draai), maat: Vec3::new(b, h, 1.0) }.vorm()
        };
        if let Some(kamer) = pakket.and_then(|p| p.eerste_kamer.as_ref()).filter(|_| g.beeld.in_de_kamer) {
            let rijen = kamer.vlakken.iter().map(|k| Rij::nieuw(vlak(k.positie, k.draai, k.breedte, k.hoogte), led).met_uv(k.uv));
            uit.wanden.push(Ding { soort: Soort::Vlakken(Vlakbeeld::Kamer), rijen: rijen.collect(), gespiegeld: false });
        }
        let opzij = g.beeld.poster.as_ref().is_some_and(|p| p.opzij);
        let wand =
            ledwand.map(|w| Ledvlak { rol: Ledrol::Wand, positie: w.positie, draai: 0.0, breedte: w.breedte, hoogte: w.hoogte });
        let schermen = wand.iter().chain(pakket.map_or(&[][..], |p| &p.ledvlakken)).filter(|l| match l.rol {
            // staat het paneel op de tafel, dan zegt dat al waar het over gaat; en de Regie kan de ledwand ook zelf de Eerste
            // Kamer laten tonen
            Ledrol::Wand | Ledrol::Flank => self.aan && !eigen_ledwand,
            // de poster staat maar op één plek in beeld
            Ledrol::Scherm => self.groot_scherm && g.beeld.poster.is_some(),
            Ledrol::Poster => opzij && !self.groot_scherm,
        });
        let rijen: Vec<Rij> = schermen
            .map(|l| {
                let (b, h) = (l.breedte / 2.0, l.hoogte / 2.0);
                let deel = match l.rol {
                    Ledrol::Poster => bord::uv(bord::POSTER),
                    Ledrol::Scherm => bord::uv(bord::SCHERM),
                    Ledrol::Wand | Ledrol::Flank => {
                        let m = Vec3::from(l.positie) - Vec3::from(ledwand.unwrap_or(WAND).positie);
                        bord::uv_wand([m.x - b, m.y - h, m.x + b, m.y + h])
                    }
                };
                Rij::nieuw(vlak(l.positie, l.draai, l.breedte, l.hoogte), led).met_uv(deel)
            })
            .collect();
        if !rijen.is_empty() {
            uit.wanden.push(Ding { soort: Soort::Vlakken(Vlakbeeld::Bord), rijen, gespiegeld: false });
        }
        // plat op het hout zou het glas als een lijntje blijven staan
        let hoog = v.omhoog * v.blijft;
        let staat_er = self.aan && hoog > 0.01;
        let plek = indeling.glas.plek(indeling.vloer);
        let glas = plek.groot(plek.maat * Vec3::new(1.0, hoog.max(0.01), 1.0)).vorm();
        let nu = self.nu();
        let deel = |na: f32| if v.meteen { 1.0 } else { uitloop((v.tijd - na) / GROEI) * v.inhoud * v.blijft * v.omhoog };
        if staat_er {
            uit.glas = Some(glas);
            let schaduw =
                Houding::op([0.0, 0.003, 0.05]).vorm() * plat() * Affine3A::from_scale(Vec3::new(podium::BREED * 1.12, 0.5, 1.0));
            uit.vloer.push(Rij::nieuw(glas * schaduw, Vec4::new(0.0, 0.0, 0.0, 0.6 * hoog)));
        }
        for (i, (s, plek)) in self.opstelling.stukken.iter().zip(&nu).enumerate() {
            let op = deel(s.na);
            let op_glas = i < self.op_vloer;
            let te_zien = self.aan && op > 0.0 && (!op_glas || staat_er);
            let ouder = if op_glas { glas } else { Affine3A::IDENTITY };
            let vorm = ouder * s.op(*plek, op).vorm();
            let kleur = licht(s.kleur);
            match s.soort {
                Stuksoort::Land(_) if !te_zien || v.vliegt => {}
                Stuksoort::Land(o) => {
                    // alle Provincies staan op dezelfde plek en schaal; alleen hun dikte verschilt
                    let staat = uit.land.get_or_insert_with(|| {
                        let mut s = Landstaat::default();
                        s.plaats((ouder * plek.groot(Vec3::new(plek.maat.x, 1.0, plek.maat.z)).vorm()).into());
                        Onderdeel::PROVINCIES.into_iter().for_each(|o| s.verberg(o));
                        s
                    });
                    staat.hoogte(o, s.op(*plek, op).maat.y, 0.0);
                    staat.provincie(o, kleur, Vec3::ONE, kleur);
                }
                // het licht telt op bij de vloer
                Stuksoort::Gloed if te_zien => uit.vloer.push(Rij::nieuw(vorm * plat(), (kleur * 0.20).extend(0.0))),
                Stuksoort::Gloed => {}
                _ => uit.blokken.push(if te_zien { Rij::nieuw(vorm, kleur.extend(1.0)) } else { Rij::WEG }),
            }
        }
        for s in self.opstelling.stroken.iter().filter(|_| staat_er) {
            let y = match s.staaf {
                None => 0.0,
                Some(i) => {
                    let (staaf, op) = (&self.opstelling.stukken[i], deel(self.opstelling.stukken[i].na));
                    if op <= 0.0 {
                        continue;
                    }
                    let top = |t: &Houding, op: f32| t.plek.y + t.maat.y * op;
                    top(&nu[i], op) - top(&staaf.plek, 1.0)
                }
            };
            let [x0, y0, x1, y1] = s.vak;
            let vlak =
                Houding::op([(x0 + x1) / 2.0, (y0 + y1) / 2.0 + y, podium::TEKST_Z]).groot(Vec3::new(x1 - x0, y1 - y0, 1.0));
            uit.tekst.push(Rij::nieuw(glas * vlak.vorm(), Vec4::splat(f)).met_uv(bord::uv_glas(s.vak)));
        }
        uit
    }
}

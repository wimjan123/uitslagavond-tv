//! Alle 2D-graphics als pure rekensom op de processor: van een [`Laag`] (wat er staat en sinds wanneer) en een
//! [`Moment`] naar een lijst [`Stroke`]s. Dezelfde invoer geeft altijd dezelfde streken; de [`Letterkast`] onthoudt
//! alleen gemeten teksten.
//!
//! Zo gebruikt een renderer het:
//!
//! 1. Vraag [`nodige_bestanden`] op en geef wat binnenkomt aan [`lees_bestand`]: een lettertype gaat in de
//!    [`Letterkast`] (en een kopie van [`Letterkast::fonts`] naar de engine), een beeld naar de engine en met zijn
//!    nummer en maat in [`Beelden`].
//! 2. Geef elke nieuwe Stand aan [`Laag::volg`].
//! 3. Laat de [`Beeldklok`] elk beeld één stap doen, roep [`teken`] aan en leg de streken over het beeld, gemengd als licht
//!    ([`heaven_asset::Blending::Light`]): daar zijn de dekkingen van de Sjablonen op afgestemd.

mod animatie;
mod bestanden;
mod blokken;
mod glasplaten;
mod grafieken;
mod kabinetsteller;
mod laag;
mod letters;
mod stemming;
mod strook;
pub(crate) mod vel;
mod vrijstaand;
mod zetelbalk;

#[cfg(test)]
pub(crate) mod proef;

use gedeeld::sjabloon::{IngevuldBlok, Inhoud};
use glam::{Vec2, vec2};
use heaven_asset::{Clip, PassId, Place, Stroke};

use crate::kleurgolf::Opbouw;
use crate::klok::{Beeldklok, Beeldtijd};
use animatie::{Toestand, puls, zacht_uit};
use blokken::{Tijdstip, Vorig, teken_inhoud};
use glasplaten::{KOMST_S, Platentijd, VERTREK_S};
use laag::{Fase, Overgang, Vertoning};
use strook::{Meeloop, Strooktijd};
use vel::{Vel, op_pixels, vak};

pub use bestanden::{Bestand, OnbekendBestand, lees_bestand, nodige_bestanden};
pub(crate) use blokken::leesbaar_op;
pub use glasplaten::{Glas, Plaat};
pub use laag::{Laag, OnbekendSjabloon, Wens, Wereldbeeld, wens_van};
pub use letters::{GeenLettertype, Letterkast};
pub use vel::{Beeld, Beelden};

/// De graphics zijn ontworpen op 1920 pixels breed; bij een ander formaat schalen ze mee.
const ONTWERPBREEDTE: f32 = 1920.0;

/// Eén beeld van de uitzending, en wat er dan is om mee te tekenen.
#[derive(Clone, Copy, Debug)]
pub struct Moment<'a> {
    /// De klok van deze uitgang: daarop komt, gaat, telt en vervaagt alles.
    pub klok: &'a Beeldklok,
    /// De uitzendtijd van de server in seconden, alleen voor het eindeloze draaien van de Glasplaten: zo tonen de Ether
    /// en de Reserve hetzelfde. Een sprong verandert alleen waar ze in hun ronde zijn.
    pub uitzendtijd: f64,
    /// Hoe breed het beeld is, in pixels.
    pub breedte: u32,
    pub beelden: &'a Beelden,
    /// De shader voor [`Glas`]. Zonder staan er geen Glasplaten in beeld.
    pub glasplaten: Option<PassId>,
    /// De laatste Opbouw in de Zaal, ook als hij al voorbij is: de Partijlabels en het label boven de Zetelstrook doen
    /// daarna nog iets. Het Voorbeeld kijkt er niet naar.
    pub opbouw: Option<Zaalopbouw<'a>>,
}

/// Een Opbouw in de Zaal, op de klok van deze uitgang.
#[derive(Clone, Copy, Debug)]
pub struct Zaalopbouw<'a> {
    pub opbouw: &'a Opbouw,
    pub begin: Beeldtijd,
    /// Wanneer de Regie hem oversloeg.
    pub overgeslagen: Option<Beeldtijd>,
}

impl Zaalopbouw<'_> {
    fn eind(&self) -> Beeldtijd {
        let klaar = self.begin.na(self.opbouw.duur());
        self.overgeslagen.map_or(klaar, |over| over.min(klaar))
    }
}

/// Wat een laag op een moment tekent.
#[derive(Clone, Debug, PartialEq)]
pub struct Graphicbeeld {
    /// De onderste eerst, in pixels van het echte beeld.
    pub streken: Vec<Stroke>,
    pub wereld: Wereldbeeld,
}

/// Tekent de laag op dit moment.
pub fn teken(laag: &Laag, letters: &mut Letterkast, moment: &Moment) -> Graphicbeeld {
    let mut vel = Vel::nieuw(letters, moment.beelden, moment.glasplaten);
    for v in &laag.vertoningen {
        teken_vertoning(&mut vel, v, moment, laag.voorbeeld);
    }
    Graphicbeeld { streken: op_maat(vel, moment.breedte), wereld: laag.wereldbeeld(moment.klok.nu()) }
}

/// Tekent losse Blokken in hun eindbeeld, zonder animatie, zoals op de Ledwand. Van `moment` telt de Opbouw niet mee.
pub fn teken_blokken(blokken: &[IngevuldBlok], letters: &mut Letterkast, moment: &Moment) -> Vec<Stroke> {
    let mut vel = Vel::nieuw(letters, moment.beelden, moment.glasplaten);
    for blok in blokken {
        let breedte = match blok.inhoud {
            Inhoud::Vlak { om_tekst: Some(_), .. } => tekstbreedte(&mut vel, blok, |n| blokken.get(n)).unwrap_or(0.0),
            _ => blok.plek.breedte as f32,
        };
        vel.hoek = hoek_van(blok);
        teken_inhoud(&mut vel, blok, breedte, &Tijdstip::klaar(moment.uitzendtijd));
    }
    op_maat(vel, moment.breedte)
}

fn op_maat(vel: Vel, breedte: u32) -> Vec<Stroke> {
    let mut streken = vel.streken;
    op_pixels(&mut streken, breedte as f32 / ONTWERPBREEDTE);
    streken
}

fn hoek_van(blok: &IngevuldBlok) -> Vec2 {
    vec2(blok.plek.x as f32, blok.plek.y as f32)
}

/// Hoe lang de Partijlabels na een Opbouw over hun komst doen, in seconden.
const NA_OPBOUW_S: f32 = 0.5;
/// Zo lang wacht de Zetelstrook in de Ether hooguit leeg op het begin van de Opbouw, in seconden.
const WACHT_OP_OPBOUW_S: f32 = 1.5;
/// Duur van de puls bij een meerderheid, als deel van de duur van Bijwerken ([`animatie::Tijden::bijwerken`]): zo
/// schaalt hij mee met de Beweging en de snelheid.
const PULS: f32 = 0.66;

fn teken_vertoning(vel: &mut Vel, v: &Vertoning, m: &Moment, voorbeeld: bool) {
    let nu = m.klok.nu();
    let fase = v.fase(nu);
    // in Wacht is nog niets te zien
    if matches!(fase, Fase::Wacht | Fase::Weg) {
        return;
    }
    // De Opbouw hoort bij deze Graphic als hij nog liep toen zij in beeld kwam, en begon voordat zij ging.
    let bij_deze = |o: &Zaalopbouw| v.begin.is_none_or(|b| o.eind() > b) && v.weg.is_none_or(|weg| o.begin < weg);
    let (strook, na_opbouw) = match m.opbouw.filter(|o| !voorbeeld && bij_deze(o)) {
        // In de Ether wachten de Partijlabels op het eind van een Opbouw in de Zaal.
        Some(o) => {
            let mee = Meeloop { opbouw: o.opbouw, tijd: nu.sinds(o.begin), eind: o.eind().sinds(o.begin) };
            (Strooktijd::Mee(mee), ((mee.tijd - mee.eind) / NA_OPBOUW_S).clamp(0.0, 1.0))
        }
        None if !voorbeeld && matches!(fase, Fase::Erin(t) if t < WACHT_OP_OPBOUW_S) => (Strooktijd::Wacht, 1.0),
        None => (Strooktijd::Vol, 1.0),
    };
    let duur = v.tijden.bijwerken();
    for (index, stand) in v.blokken.iter().enumerate() {
        let toestand = v.toestand(index, fase);
        let schuiven = v.zetelwissel
            && stand
                .vorig
                .as_ref()
                .is_some_and(|(oud, _)| Overgang::van(oud, &stand.nu) == Overgang::Schuiven);
        let duur = if schuiven { 0.9 * v.tijden.rek } else { duur };
        let (blok, wissel) = stand.op(nu, duur);
        let labels = matches!(blok.inhoud, Inhoud::Partijlabels { .. });
        let dekking = toestand.dekking * wissel * if labels { na_opbouw } else { 1.0 };
        if dekking <= 0.0 || toestand.onzichtbaar() {
            continue;
        }

        let mut vorig = None;
        let mut groot = 1.0;
        if let Some((oud, sinds)) = &stand.vorig
            && Overgang::van(oud, &stand.nu) != Overgang::Wisselen
        {
            let t = (nu.sinds(*sinds) - if schuiven { 0.35 * v.tijden.rek } else { 0. }).max(0.);
            if t < duur {
                vorig = Some(Vorig { inhoud: &oud.inhoud, voortgang: zacht_uit(t / duur) });
            }
            // Eén puls bij het bereiken of verliezen van de meerderheid.
            if let (Inhoud::Getal { meerderheid: was, .. }, Inhoud::Getal { meerderheid: is, .. }) =
                (&oud.inhoud, &blok.inhoud)
                && was != is
            {
                vorig = None;
                groot = puls(
                    t - v.stijl.accenttijden()[0] * 100. / v.stijl.snelheid.max(10) as f32,
                    PULS * duur,
                );
            }
        }
        let tijdstip = Tijdstip {
            teller: toestand.teller,
            vorig,
            puls: groot,
            // in Staat loopt de tijd van Erin door: de kolommen groeien langer dan de Blokken
            groei: match (v.begin, v.weg) {
                (Some(begin), None) => nu.sinds(begin) / v.tijden.rek,
                _ => f32::INFINITY,
            },
            strook,
            platen: platentijd(v, index, duur, m),
        };
        let breedte = match blok.inhoud {
            Inhoud::Vlak { om_tekst: Some(_), .. } => pasbreedte(vel, v, blok, duur, nu),
            _ => blok.plek.breedte as f32,
        };
        vel.hoek = hoek_van(blok);
        in_toestand(vel, toestand, dekking, vec2(breedte, blok.plek.hoogte as f32), |vel| {
            teken_inhoud(vel, blok, breedte, &tijdstip);
        });
    }
}

/// Zo ver buiten een Blok komt niets.
const RUIM: f32 = 4000.0;

/// Wat `inhoud` tekent, zoals de animatie het Blok van `maat` neerzet. Staat het Blok er helemaal, dan komt er niets om
/// de streken heen.
fn in_toestand(vel: &mut Vel, t: Toestand, dekking: f32, maat: Vec2, inhoud: impl FnOnce(&mut Vel)) {
    if dekking >= 1.0 && t == (Toestand { teller: t.teller, ..Toestand::VOL }) {
        return inhoud(vel);
    }
    // Openen vanuit lijn: nooit dunner dan de lijn
    let hoog = if t.hoogte < 1.0 { (maat.y * t.hoogte).max(t.lijn.min(maat.y)) } else { maat.y };
    let open = vel.in_beeld(vak(0.0, ((maat.y - hoog) / 2.0).round(), maat.x, hoog.round()));
    let mut plek = Place::turned(open.middle(), 0.0, Vec2::splat(t.schaal));
    plek.turn.translation += t.schuif;
    plek.share = dekking;
    if t.breedte < 1.0 || t.hoogte < 1.0 || t.onthul > 0.0 {
        // Knip alleen in de richting die beweegt: zo verschijnen ook de labels onder een Zetelbalk van links naar
        // rechts, en springen ze niet op het eind in beeld.
        let mut rect = open.grow(Vec2::splat(RUIM));
        if t.breedte < 1.0 {
            rect.high.x = open.low.x + (maat.x * t.breedte).round();
        }
        if t.hoogte < 1.0 || t.onthul > 0.0 {
            (rect.low.y, rect.high.y) = (open.low.y, open.high.y);
        }
        plek.clip = Some(Clip { rect, radii: [0.0; 4] });
    }
    vel.groep(plek, |vel| {
        if t.onthul > 0.0 {
            vel.groep(Place::moved(vec2(0.0, (t.onthul * maat.y).round())), inhoud);
        } else {
            inhoud(vel);
        }
    });
}

/// Waar de Glasplaten van dit Blok zijn: ze komen zodra het Blok te zien is, en bij Eruit gaan ze weg vanaf waar ze dan
/// zijn. Na een wissel van inhoud komen ze opnieuw.
fn platentijd(v: &Vertoning, index: usize, duur: f32, m: &Moment) -> Platentijd {
    let nu = m.klok.nu();
    let stand = &v.blokken[index];
    let start = stand.nu.animatie.start_na_ms as f32 / 1000.0 * v.tijden.rek;
    let gewisseld = stand.wisselmoment(duur).filter(|helft| nu >= *helft);
    let komst = gewisseld
        .or(v.begin.map(|begin| begin.na(start)))
        .map_or(1.0, |sinds| (v.weg.unwrap_or(nu).sinds(sinds) / KOMST_S).clamp(0.0, 1.0));
    let vertrek = v.weg.map_or(0.0, |weg| (nu.sinds(weg) / VERTREK_S).clamp(0.0, 1.0));
    Platentijd { komst, vertrek, uitzendtijd: m.uitzendtijd }
}

/// Hoe breed een Vlak om Tekst is bij de teksten die `zoek` op hun plaats geeft; `None` als ze allemaal leeg zijn.
fn tekstbreedte<'b>(vel: &mut Vel, blok: &IngevuldBlok, zoek: impl Fn(usize) -> Option<&'b IngevuldBlok>) -> Option<f32> {
    let Inhoud::Vlak { om_tekst: Some(om), .. } = &blok.inhoud else { return None };
    let teksten = om.blokken.iter().filter_map(|n| zoek(usize::from(*n)));
    let gemeten: Vec<_> = teksten
        .filter_map(|b| match &b.inhoud {
            Inhoud::Tekst { tekst, letter, grootte, uitlijning, een_regel } if !tekst.is_empty() => {
                let ruimte = b.plek.breedte as f32;
                let l = vel.letter(letter, f32::from(*grootte), vel::WIT);
                let l = if *een_regel { vel.passend(tekst, l, ruimte) } else { l };
                let breed = vel.regels(tekst, l, ruimte).into_iter().map(|r| vel.breed(r, l)).fold(0.0, f32::max);
                Some((b.plek, *uitlijning, breed))
            }
            _ => None,
        })
        .collect();
    (!gemeten.is_empty()).then(|| om.breedte(blok.plek, gemeten).round())
}

/// De breedte van een Vlak om Tekst op dit moment: zo breed als de teksten erin. Verandert een tekst bij Bijwerken, dan
/// schuift het Vlak vanaf dat moment vloeiend mee.
fn pasbreedte(vel: &mut Vel, v: &Vertoning, blok: &IngevuldBlok, duur: f32, nu: Beeldtijd) -> f32 {
    let Inhoud::Vlak { om_tekst: Some(om), .. } = &blok.inhoud else { return blok.plek.breedte as f32 };
    let stand = |n: usize| v.blokken.get(n);
    let doel = tekstbreedte(vel, blok, |n| Some(stand(n)?.op(nu, duur).0));
    let gewisseld = om.blokken.iter().filter_map(|n| stand((*n).into())?.wisselmoment(duur)).filter(|helft| nu >= *helft).max();
    let (Some(helft), Some(naar)) = (gewisseld, doel) else { return doel.unwrap_or(0.0) };
    // de teksten van net voor de laatste wissel
    let oud = |n: usize| match &stand(n)?.vorig {
        Some((oud, _)) if stand(n)?.wisselmoment(duur) == Some(helft) => Some(oud),
        _ => Some(stand(n)?.op(nu, duur).0),
    };
    let van = tekstbreedte(vel, blok, oud).unwrap_or(naar);
    let breed = naar + (van - naar) * (-14.0 * nu.sinds(helft)).exp();
    if (breed - naar).abs() < 0.5 { naar } else { breed.round() }
}

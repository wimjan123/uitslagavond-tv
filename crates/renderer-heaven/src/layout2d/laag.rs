//! De Graphic-laag van één beeld: welke Graphics erin staan en sinds wanneer.
//!
//! In de Ether komt een nieuwe Graphic Blok voor Blok in beeld, bij een wissel gaat de oude eerst weg, en Bijwerken laat
//! alles vloeiend naar de nieuwe stand gaan. Het Voorbeeld toont meteen het eindbeeld, en een laag die halverwege de
//! uitzending begint ook (ADR 0001).
//!
//! Een Graphic in de Ether houdt haar vorm (Sjabloon en Stijl) tot de volgende Toon; alleen de gegevens werken bij. Het
//! Voorbeeld toont altijd de nieuwste vorm. De achtergrond van het Sjabloon is het eerste Blok
//! ([`Sjabloon::met_achtergrond`]).
//!
//! Een [`Laag`] is gewone gegevens: hij onthoudt alleen momenten, en [`super::teken`] rekent daaruit uit hoe alles er op
//! een ander moment bij staat.

use std::borrow::Cow;

use gedeeld::Stand;
use gedeeld::cijfers::Cijfers;
use gedeeld::sjabloon::{Achtergrond, IngevuldBlok, Inhoud, Invulling, Sjabloon, Stijl};
use gedeeld::zaalprofiel::Zaalprofiel;

use super::animatie::{Aard, Tijden, Toestand, zacht_uit};

/// Wat een laag hoort te tonen.
#[derive(Clone, Debug, PartialEq)]
pub struct Wens {
    /// Het volgnummer van de Toon: een nieuwe Toon is altijd een wissel.
    pub toon: u64,
    /// De versie van de Graphic: een nieuwere versie van dezelfde Toon is Bijwerken.
    pub versie: u64,
    pub invulling: Invulling,
    /// De cijfers die de Graphic zelf vasthoudt (zoals een Zetelverdeling); zonder: die van de Stand.
    pub cijfers: Option<Cijfers>,
    /// De vorm: in de Ether de Stijl van het moment van Toon, in het Voorbeeld de nieuwste.
    pub stijl: Stijl,
    /// Het Sjabloon met zijn achtergrond: in de Ether dat van het moment van Toon, in het Voorbeeld het nieuwste.
    pub sjabloon: Sjabloon,
}

/// De Stand noemt een Sjabloon dat er niet is: de laag blijft dan leeg.
#[derive(thiserror::Error, Debug, Clone, PartialEq, Eq)]
#[error("onbekend Sjabloon: {0}")]
pub struct OnbekendSjabloon(pub String);

/// Wat de Ether, of met `voorbeeld` het Voorbeeld, hoort te tonen.
pub fn wens_van(stand: &Stand, voorbeeld: bool) -> Result<Option<Wens>, OnbekendSjabloon> {
    let (graphic, toon, versie, stijl, eigen) = if voorbeeld {
        let Some(k) = stand.graphic_voor_voorbeeld() else { return Ok(None) };
        (&k.graphic, 0, k.versie, &stand.stijl, None)
    } else {
        let Some(e) = &stand.ether else { return Ok(None) };
        (&e.graphic, e.getoond, e.versie, &e.stijl, e.sjabloon.as_ref())
    };
    let id = graphic.sjabloon_id();
    let sjabloon = match eigen {
        Some(s) => s.met_achtergrond(),
        None => stand.sjabloon(&id).ok_or_else(|| OnbekendSjabloon(id.to_string()))?.met_achtergrond(),
    };
    Ok(Some(Wens { toon, versie, invulling: graphic.invulling(), cijfers: graphic.cijfers(), stijl: stijl.clone(), sjabloon }))
}

/// Eén Blok in beeld, met wat er voor het laatste Bijwerken stond.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Blokstand {
    pub nu: IngevuldBlok,
    /// Wat er stond en het moment van Bijwerken.
    pub vorig: Option<(IngevuldBlok, f64)>,
}

/// Hoe een Blok bij Bijwerken naar zijn nieuwe inhoud gaat.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Overgang {
    /// Een Getal telt.
    Tellen,
    /// De delen van een Zetelbalk of de rijen van een grafiek schuiven.
    Schuiven,
    /// Het Blok vervaagt, krijgt de nieuwe inhoud, en komt terug.
    Wisselen,
}

impl Overgang {
    pub fn van(oud: &IngevuldBlok, nieuw: &IngevuldBlok) -> Self {
        match (&oud.inhoud, &nieuw.inhoud) {
            (
                Inhoud::Getal { waarde: a, letter: la, grootte: ga, .. },
                Inhoud::Getal { waarde: b, letter: lb, grootte: gb, .. },
            ) if a.getal().is_some() && b.getal().is_some() && (la, ga) == (lb, gb) && oud.kleur == nieuw.kleur => {
                Overgang::Tellen
            }
            (Inhoud::Zetelbalk { .. }, Inhoud::Zetelbalk { .. })
            | (Inhoud::Uitslaggrafiek { .. }, Inhoud::Uitslaggrafiek { .. }) => Overgang::Schuiven,
            _ => Overgang::Wisselen,
        }
    }
}

/// Hoe lang een Blok erover doet om van inhoud te wisselen, als deel van de duur van Bijwerken.
const WISSEL: f32 = 0.6;

impl Blokstand {
    fn werk_bij(&mut self, nieuw: IngevuldBlok, moment: f64, duur: f32) {
        if self.nu == nieuw {
            return;
        }
        let oud = std::mem::replace(&mut self.nu, nieuw);
        let wissel = duur * WISSEL;
        self.vorig = Some(match self.vorig.take() {
            // Het Blok was nog aan het wisselen: ga door vanaf hoe zichtbaar het nu is, zonder flits.
            Some((getoond, sinds))
                if Overgang::van(&getoond, &oud) == Overgang::Wisselen
                    && Overgang::van(&oud, &self.nu) == Overgang::Wisselen
                    && moment < sinds + f64::from(wissel) =>
            {
                let f = (moment - sinds) as f32 / wissel;
                if f < 0.5 { (getoond, sinds) } else { (oud, moment - f64::from((1.0 - f) * wissel)) }
            }
            _ => (oud, moment),
        });
    }

    /// Het moment waarop een Blok dat wisselt zijn nieuwe inhoud krijgt.
    pub fn wisselmoment(&self, duur: f32) -> Option<f64> {
        let (oud, sinds) = self.vorig.as_ref()?;
        (Overgang::van(oud, &self.nu) == Overgang::Wisselen).then(|| sinds + f64::from(duur * WISSEL * 0.5))
    }

    /// Wat er op dit moment te zien is, en door een wissel hoe zichtbaar.
    pub fn op(&self, moment: f64, duur: f32) -> (&IngevuldBlok, f32) {
        match (&self.vorig, self.wisselmoment(duur)) {
            (Some((oud, _)), Some(helft)) => {
                let f = (moment - helft) as f32 / (duur * WISSEL * 0.5);
                (if f < 0.0 { oud } else { &self.nu }, f.abs().min(1.0))
            }
            _ => (&self.nu, 1.0),
        }
    }
}

/// Waar een Graphic in haar tijd in beeld is, met de seconden sinds die fase begon.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Fase {
    /// Tot de vorige Graphic weg is.
    Wacht,
    Erin(f32),
    Staat,
    Eruit(f32),
    Weg,
}

/// Eén Graphic in de laag, met de momenten waarop zij kwam en ging.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Vertoning {
    /// De vorm waarmee de Graphic in beeld kwam.
    sjabloon: Sjabloon,
    stijl: Stijl,
    pub blokken: Vec<Blokstand>,
    pub tijden: Tijden,
    /// Wanneer de Graphic in de laag kwam.
    pub sinds: f64,
    /// Wanneer zij in beeld begint te komen; `None`: zij stond er meteen.
    pub begin: Option<f64>,
    /// Wanneer zij weg begon te gaan.
    pub weg: Option<f64>,
}

impl Vertoning {
    fn nieuw(wens: &Wens, blokken: Vec<IngevuldBlok>, sinds: f64, begin: Option<f64>) -> Self {
        Vertoning {
            tijden: Tijden::new(&wens.stijl.beweging, wens.stijl.snelheid, wens.sjabloon.snelheid),
            sjabloon: wens.sjabloon.clone(),
            stijl: wens.stijl.clone(),
            blokken: blokken.into_iter().map(|nu| Blokstand { nu, vorig: None }).collect(),
            sinds,
            begin,
            weg: None,
        }
    }

    pub fn erin_klaar(&self) -> f32 {
        self.tijden.erin_klaar(&self.blokken.iter().map(|b| b.nu.animatie).collect::<Vec<_>>())
    }

    fn eruit_klaar(&self) -> f32 {
        self.tijden.eruit_klaar(self.blokken.len())
    }

    pub fn fase(&self, moment: f64) -> Fase {
        if let Some(weg) = self.weg {
            let t = (moment - weg) as f32;
            return if t < self.eruit_klaar() { Fase::Eruit(t) } else { Fase::Weg };
        }
        match self.begin {
            Some(begin) => {
                let t = (moment - begin) as f32;
                if t < 0.0 {
                    Fase::Wacht
                } else if t < self.erin_klaar() {
                    Fase::Erin(t)
                } else {
                    Fase::Staat
                }
            }
            None => Fase::Staat,
        }
    }

    /// Hoe Blok `index` er in deze fase bij staat, los van Bijwerken.
    pub fn toestand(&self, index: usize, fase: Fase) -> Toestand {
        let blok = &self.blokken[index].nu;
        let (a, aard) = (&blok.animatie, Aard::van(&blok.inhoud));
        match fase {
            Fase::Wacht => self.tijden.erin(a, aard, 0.0),
            Fase::Erin(t) => self.tijden.erin(a, aard, t),
            Fase::Staat | Fase::Weg => Toestand::VOL,
            Fase::Eruit(t) => self.tijden.eruit(a, aard, index, self.blokken.len(), t),
        }
    }
}

/// Een waarde die in een vaste tijd rechtlijnig naar 0 of 1 loopt.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Helling {
    van: f32,
    doel: f32,
    sinds: f64,
}

impl Helling {
    fn op(&self, moment: f64, duur: f32) -> f32 {
        let stap = (moment - self.sinds) as f32 / duur;
        if self.doel > self.van { (self.van + stap).min(self.doel) } else { (self.van - stap).max(self.doel) }
    }
}

/// Hoe onscherp de Zaal achter een Sjabloon met de achtergrond Zaal donker wordt, in pixels van het 1080p-beeld. Met 22
/// bleven de Stoelen achter een stemmingstabel te scherp (council-ronde 4).
const ONSCHERP_PX: f32 = 40.0;
/// Hoe lang de Zaal erover doet om onscherp of weer scherp te worden, in seconden.
const ONSCHERP_S: f32 = 0.5;
/// Achter Zaal donker verliest de Zaal ook zijn kleur en wordt hij donkerder: zoveel van de verzadiging blijft over, en
/// zoveel stops gaat de belichting omlaag. Met alleen onscherpte stonden achter de stemmingstabellen grote groene en rode
/// vlekken (gemiddeld RGB 23, 40, 32 tegen 5, 4, 4 achter Uitslag per partij, council-ronde 5).
const ONSCHERP_VERZADIGING: f32 = 0.12;
const ONSCHERP_STOPS: f32 = 3.5;

/// Wat de laag vraagt van de wereld erachter: de Zaal, of de Kaart als die in beeld is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wereldbeeld {
    /// De grootste onscherpte in pixels van het 1080p-beeld. De hele wereld is dan even vaag, ook wat dichtbij is.
    pub onscherp_px: f32,
    /// De verzadiging van de Zaal, van 0 (grijs) tot 1.
    pub verzadiging: f32,
    /// Hoeveel stops de belichting van de Zaal anders is (0 of lager).
    pub stops: f32,
}

impl Wereldbeeld {
    fn bij(onscherp: f32) -> Self {
        let f = zacht_uit(onscherp);
        Wereldbeeld {
            onscherp_px: ONSCHERP_PX * f,
            verzadiging: 1.0 - (1.0 - ONSCHERP_VERZADIGING) * f,
            stops: -ONSCHERP_STOPS * f,
        }
    }
}

/// De Graphics over het beeld van één camera. Begint leeg; de eerste Stand toont meteen haar eindbeeld.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Laag {
    pub(super) voorbeeld: bool,
    /// Wat de laag nu toont; `None` voor de eerste Stand.
    getoond: Option<Option<Wens>>,
    /// De onderste eerst.
    pub(super) vertoningen: Vec<Vertoning>,
    onscherp: Helling,
}

impl Laag {
    /// De laag van de Ether of van een ander beeld met animaties, zoals de Videowand.
    pub fn ether() -> Self {
        Self::default()
    }

    /// De laag van het Voorbeeld: altijd meteen het eindbeeld.
    pub fn voorbeeld() -> Self {
        Self { voorbeeld: true, ..Self::default() }
    }

    /// Volgt een nieuwe Stand op `moment`, in dezelfde seconden als [`super::Moment::nu`]. Roep hem aan bij elke nieuwe
    /// Stand; dezelfde Stand nog eens verandert niets. Moet de Graphic nog wachten (het land vliegt nog), wacht dan met
    /// deze aanroep.
    pub fn volg(&mut self, stand: &Stand, profiel: &Zaalprofiel, moment: f64) -> Result<(), OnbekendSjabloon> {
        let wens = wens_van(stand, self.voorbeeld);
        let fout = wens.as_ref().err().cloned();
        self.toon(wens.ok().flatten(), &stand.cijfers, profiel, moment);
        fout.map_or(Ok(()), Err)
    }

    /// Toont deze Graphic, of niets. `cijfers` zijn die van de Stand, voor een Graphic die er zelf geen vasthoudt.
    pub fn toon(&mut self, wens: Option<Wens>, cijfers: &Cijfers, profiel: &Zaalprofiel, moment: f64) {
        let vul_in = |w: &Wens, sjabloon: &Sjabloon, stijl: &Stijl| {
            sjabloon.vul_in_voor(&w.invulling, w.cijfers.as_ref().unwrap_or(cijfers), stijl, profiel)
        };
        self.spring_terug(moment);
        let vorig = self.getoond.replace(wens.clone());
        if self.voorbeeld || vorig.is_none() {
            // Het Voorbeeld volgt ook een nieuwe Stijl en nieuwe cijfers bij dezelfde Graphic.
            self.vertoningen = wens.iter().map(|w| Vertoning::nieuw(w, vul_in(w, &w.sjabloon, &w.stijl), moment, None)).collect();
            let doel = self.zaal_donker();
            self.onscherp = Helling { van: doel, doel, sinds: moment };
            return;
        }
        let vorig = vorig.flatten();
        if vorig == wens {
            return;
        }
        self.vertoningen.retain(|v| v.fase(moment) != Fase::Weg);
        let bijwerken = matches!((&vorig, &wens), (Some(v), Some(n)) if v.toon == n.toon);
        if let Some(w) = wens.as_ref().filter(|_| bijwerken)
            && let Some(v) = self.vertoningen.iter_mut().find(|v| v.weg.is_none())
            && v.sjabloon.id == w.sjabloon.id
        {
            let nieuwe = vul_in(w, &v.sjabloon, &v.stijl);
            if nieuwe.len() == v.blokken.len() {
                let duur = v.tijden.bijwerken();
                for (blok, nieuw) in v.blokken.iter_mut().zip(nieuwe) {
                    blok.werk_bij(nieuw, moment, duur);
                }
                return;
            }
        }
        // Een wissel: wat er staat gaat eerst weg. Wat nog op zijn beurt wachtte, was niet te zien; de nieuwe Graphic
        // neemt die beurt over.
        let mut begin = moment;
        self.vertoningen.retain_mut(|v| {
            if v.fase(moment) == Fase::Wacht {
                begin = begin.max(v.begin.unwrap_or(moment));
                return false;
            }
            if v.weg.is_none() {
                v.weg = Some(moment);
                begin = begin.max(moment + f64::from(v.eruit_klaar()));
            }
            true
        });
        if let Some(w) = &wens {
            self.vertoningen.push(Vertoning::nieuw(w, vul_in(w, &w.sjabloon, &w.stijl), moment, Some(begin)));
        }
        let doel = self.zaal_donker();
        if doel != self.onscherp.doel {
            self.onscherp = Helling { van: self.onscherp.op(moment, ONSCHERP_S), doel, sinds: moment };
        }
    }

    /// De tijd sprong terug naar `moment`: wat daarna begon, is klaar. Wat kwam staat er, wat wegging is weg en Bijwerken
    /// is af. [`super::teken`] tekent het ook zonder deze aanroep zo, maar speelt alles nog eens af als de tijd er weer
    /// langskomt.
    pub fn spring_terug(&mut self, moment: f64) {
        self.vertoningen.retain(|v| v.weg.is_none_or(|weg| weg <= moment));
        for v in &mut self.vertoningen {
            if v.sinds > moment {
                (v.sinds, v.begin) = (moment, None);
            }
            for blok in &mut v.blokken {
                blok.vorig.take_if(|(_, sinds)| *sinds > moment);
            }
        }
        if self.onscherp.sinds > moment {
            self.onscherp = Helling { van: self.onscherp.doel, doel: self.onscherp.doel, sinds: moment };
        }
    }

    /// De laag zoals zij op `moment` is: zonder iets dat pas later begint. Alle bewegingen rekenen hierop en zien dus
    /// nooit een begin in de toekomst.
    pub(super) fn op(&self, moment: f64) -> Cow<'_, Self> {
        let later = |v: &Vertoning| {
            let blokken = v.blokken.iter().filter_map(|b| b.vorig.as_ref()).map(|(_, sinds)| *sinds);
            blokken.chain(v.weg).chain([v.sinds]).any(|sinds| sinds > moment)
        };
        if self.onscherp.sinds <= moment && !self.vertoningen.iter().any(later) {
            return Cow::Borrowed(self);
        }
        let mut laag = self.clone();
        laag.spring_terug(moment);
        Cow::Owned(laag)
    }

    /// 1 als er een Graphic op Zaal donker staat of komt. Bij een wissel tussen twee van zulke Graphics blijft de Zaal
    /// onscherp.
    fn zaal_donker(&self) -> f32 {
        let donker = |v: &Vertoning| v.weg.is_none() && v.sjabloon.achtergrond == Achtergrond::ZaalDonker;
        if self.vertoningen.iter().any(donker) { 1.0 } else { 0.0 }
    }

    pub(super) fn wereldbeeld(&self, moment: f64) -> Wereldbeeld {
        Wereldbeeld::bij(self.onscherp.op(moment, ONSCHERP_S))
    }

    /// Het volgnummer van de Toon die de laag nu toont.
    #[cfg(test)]
    pub(super) fn getoonde_toon(&self) -> Option<u64> {
        Some(self.getoond.as_ref()?.as_ref()?.toon)
    }

    /// Andere Blokken in de Graphic die in beeld komt, voor een soort Blok dat geen vast Sjabloon heeft.
    #[cfg(test)]
    pub(super) fn vervang_blokken(&mut self, blokken: Vec<IngevuldBlok>) {
        let v = self.vertoningen.last_mut().expect("een Graphic");
        v.blokken = blokken.into_iter().map(|nu| Blokstand { nu, vorig: None }).collect();
    }
}

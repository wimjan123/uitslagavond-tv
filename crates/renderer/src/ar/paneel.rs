//! De tekst op het glazen paneel: de kop, en de logo's en getallen bij het land of bij de blokken van [`super::vormen`].
//! De maten zijn die van het ontwerp, [`PANEEL_PX`] breed.

use gedeeld::Kleur;
use gedeeld::ar::{Arbeeld, Paneelregel, Paneeltekst, STAVEN_OP_PANEEL};
use gedeeld::cijfers::Partij;
use gedeeld::sjabloon::{GRIJS, Stijl, Uitlijning};
use heaven_asset::Fill;

use super::vlucht::VERHOUDING;
use super::vormen;
use crate::layout2d::leesbaar_op;
use crate::layout2d::vel::{Vel, inkt, vak};

/// Het paneel in pixels: zo breed is het ontwerp van de tekst.
pub const PANEEL_PX: f32 = 920.0;
/// Hoeveel echte pixels de tekst per pixel van het ontwerp krijgt.
const SCHERPTE: f32 = 1.5;

/// Hoe groot het beeld met de tekst is.
pub fn maat() -> [u32; 2] {
    [(PANEEL_PX * SCHERPTE) as u32, (PANEEL_PX * VERHOUDING * SCHERPTE) as u32]
}

struct Schrijver<'a, 'v> {
    vel: &'a mut Vel<'v>,
    stijl: &'a Stijl,
}

/// Zet de kop en de regels neer.
pub fn teken(vel: &mut Vel, inhoud: &Paneeltekst, ar: &Arbeeld, stijl: &Stijl) {
    let mut t = Schrijver { vel, stijl };
    let wit = stijl.kleuren.tekst;
    let letters = inhoud.kop.chars().count() as f32;
    let kop = (1500.0 / letters.max(1.0)).min(84.0);
    let onder = t.regel(40.0, 26.0, &inhoud.kop, &stijl.lettertypes.cijfers, kop, wit);
    t.regel(40.0, onder, &inhoud.onder, &stijl.lettertypes.tekst, 50.0, wit);
    match ar {
        Arbeeld::EersteKamerStaven => t.staven(inhoud),
        Arbeeld::EersteKamerZaal => t.logorijen(206.0, &inhoud.regels),
        Arbeeld::Kabinet | Arbeeld::KabinetMet { .. } => t.balk(inhoud),
        _ => t.partijen(inhoud, ar.provincie().is_some()),
    }
}

impl Schrijver<'_, '_> {
    /// Een regel vanaf links; geeft waar de volgende begint.
    fn regel(&mut self, x: f32, y: f32, tekst: &str, letter: &str, maat: f32, kleur: Kleur) -> f32 {
        let l = self.vel.letter(letter, maat * SCHERPTE, inkt(kleur, 1.0));
        let breedte = (PANEEL_PX - 2.0 * x) * SCHERPTE;
        let l = self.vel.passend(tekst, l, breedte);
        self.vel.schrijf_in(
            vak(x * SCHERPTE, y * SCHERPTE, breedte, l.regel()),
            tekst,
            l,
            Uitlijning::Links,
        );
        y + l.regel() / SCHERPTE
    }

    fn getal(&mut self, [x, y, b, h]: [f32; 4], tekst: &str, maat: f32, kleur: Kleur, kant: Uitlijning) {
        let l = self.vel.letter(&self.stijl.lettertypes.cijfers, maat * SCHERPTE, inkt(kleur, 1.0));
        self.vel.schrijf_in(vak(x * SCHERPTE, y * SCHERPTE, b * SCHERPTE, h * SCHERPTE), tekst, l, kant);
    }

    /// Het logo van een Partij, of haar korte naam in een rondje.
    fn logo(&mut self, x: f32, y: f32, maat: f32, partij: &Partij, letterschaal: f32) {
        let v = vak(x * SCHERPTE, y * SCHERPTE, maat * SCHERPTE, maat * SCHERPTE);
        if let Some(logo) = self.vel.beeld(partij.logo.as_deref()) {
            self.vel.passend_beeld(v, logo, Uitlijning::Midden, 1.0);
            return;
        }
        let kleur: Kleur = partij.kleur.parse().unwrap_or(GRIJS);
        self.vel.rond(v, v.size().x / 2.0, Fill::Ink(inkt(kleur, 1.0)));
        let letter = (150.0 / (partij.kort.chars().count() as f32).max(3.4)).min(40.0) * letterschaal;
        let l = self.vel.letter(&self.stijl.lettertypes.cijfers, letter * SCHERPTE, leesbaar_op(kleur));
        self.vel.schrijf_in(v, &partij.kort, l, Uitlijning::Midden);
    }

    /// Naast heel Nederland links onder elkaar, naast een Provincie rechts.
    fn partijen(&mut self, inhoud: &Paneeltekst, provincie: bool) {
        const LOGO: f32 = 112.0;
        const GAT: f32 = 24.0;
        let boven = if inhoud.onder.is_empty() { 158.0 } else { 216.0 };
        let stap = LOGO + if provincie { 18.0 } else { 14.0 };
        let l = self.vel.letter(&self.stijl.lettertypes.cijfers, 92.0 * SCHERPTE, inkt(self.stijl.kleuren.tekst, 1.0));
        let breed = inhoud.regels.iter().map(|r| self.vel.breed(&r.tekst, l) / SCHERPTE).fold(0.0, f32::max);
        let x = if provincie { PANEEL_PX - 44.0 - breed - GAT - LOGO } else { 40.0 };
        for (i, r) in inhoud.regels.iter().enumerate() {
            let y = boven + stap * i as f32;
            self.logo(x, y, LOGO, &r.partij, 1.0);
            self.getal([x + LOGO + GAT, y, breed, LOGO], &r.tekst, 92.0, self.stijl.kleuren.tekst, Uitlijning::Links);
        }
    }

    /// Boven elke staaf de Zetels en eronder het logo.
    fn staven(&mut self, inhoud: &Paneeltekst) {
        let meeste = inhoud.regels.first().map_or(1, |r| r.getal);
        for (i, r) in inhoud.regels.iter().take(STAVEN_OP_PANEEL).enumerate() {
            let x = vormen::STAAF_LINKS + i as f32 * vormen::STAAF_VAK;
            let boven = vormen::STAAF_VOET - vormen::staafhoogte(r.getal, meeste);
            let plek = [x, boven - 92.0, vormen::STAAF_VAK, 80.0];
            self.getal(plek, &r.tekst, 72.0, self.stijl.kleuren.tekst, Uitlijning::Midden);
            self.logo(x + (vormen::STAAF_VAK - 96.0) / 2.0, vormen::STAAF_VOET + 26.0, 96.0, &r.partij, 1.0);
        }
    }

    /// Hooguit twee rijen van vier logo's met hun Zetels, vanaf hoogte `boven`.
    fn logorijen(&mut self, boven: f32, regels: &[Paneelregel]) {
        const NAAST: usize = 4;
        for (i, r) in regels.iter().enumerate() {
            let (x, y) = (40.0 + (i % NAAST) as f32 * 212.0, boven + (i / NAAST) as f32 * 116.0);
            self.logo(x, y + 6.0, 92.0, &r.partij, 0.88);
            self.getal([x + 104.0, y, 108.0, 104.0], &r.tekst, 72.0, self.stijl.kleuren.tekst, Uitlijning::Links);
        }
    }

    /// Het Kabinet: groot zijn Zetels, de Meerderheid boven de streep van de balk en de Partijen eronder.
    fn balk(&mut self, inhoud: &Paneeltekst) {
        let Some(balk) = inhoud.balk else { return };
        let k = &self.stijl.kleuren;
        let (wit, accent) = (k.tekst, k.accent);
        self.getal([35.0, 225.0, 330.0, 210.0], &balk.zetels.to_string(), 210.0, wit, Uitlijning::Midden);
        let x = vormen::BALK_LINKS + f32::from(balk.drempel) / f32::from(balk.alle.max(1)) * vormen::BALK_BREED;
        let plek = [x - 80.0, vormen::BALK_BOVEN - 92.0, 160.0, 64.0];
        self.getal(plek, &balk.drempel.to_string(), 60.0, accent, Uitlijning::Midden);
        self.logorijen(748.0, &inhoud.regels);
    }
}

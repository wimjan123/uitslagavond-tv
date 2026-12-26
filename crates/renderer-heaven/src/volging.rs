//! Dezelfde Stand op Ether en Reserve, met de cameraklok uit ADR 0002.
use crate::{camera::Camerabeelden, klok::Beeldklok, zaal::Volging};
use anyhow::{Result, ensure};
use gedeeld::{
    GenummerdeStand, Rol,
    camera::Camerapunt,
    volger::{Gebeurtenis, Volger},
    zaalprofiel::{STANDAARD, Zaalprofiel},
};
use std::{sync::Arc, time::Instant};

#[derive(Default)]
pub struct Ontvangst {
    pub vorige: Option<GenummerdeStand>,
    pub huidig: Option<GenummerdeStand>,
    pub camera: Camerabeelden,
    pub zaal: Volging,
    pub verbinding: Option<String>,
}

impl Ontvangst {
    /// Bij een verbroken verbinding blijft de laatste Stand geldig. Alleen een verkeerd pakket is fataal.
    pub fn ontvang(&mut self, volger: &Volger, p: &Arc<Zaalprofiel>, rol: Rol, klok: &Beeldklok) -> Result<()> {
        for g in volger.gebeurtenissen.try_iter() {
            match g {
                Gebeurtenis::Stand(mut s) => {
                    let verwacht = s.stand.zaalprofiel_naam.as_ref().unwrap_or(&STANDAARD.naam);
                    ensure!(&p.naam == verwacht, "server gebruikt zaalprofiel {verwacht}, pakket gebruikt {}", p.naam);
                    s.stand.zaalprofiel = p.clone();
                    self.zaal.volg(p, &s.stand, rol, klok);
                    self.vorige = self.huidig.replace(s);
                }
                Gebeurtenis::Camera { beeld, ontvangen } => self.camera.neem(beeld, ontvangen),
                Gebeurtenis::Verbonden => self.verbinding = None,
                Gebeurtenis::Verbroken(reden) | Gebeurtenis::Geweigerd(reden) => self.verbinding = Some(reden),
                _ => {}
            }
        }
        Ok(())
    }

    pub fn punt(&self, rol: Rol, nu: Instant) -> Option<Camerapunt> {
        if let Some((ether, voorbeeld, wand)) = self.camera.alle_op(nu) {
            return match rol {
                Rol::Voorbeeld => Some(voorbeeld),
                Rol::Videowand => wand,
                _ => Some(ether),
            };
        }
        let s = &self.huidig.as_ref()?.stand;
        let letter = match (&s.klaar, rol) {
            (Some(k), Rol::Voorbeeld) => k.standpunt(),
            (_, Rol::Videowand) => std::borrow::Cow::Borrowed(s.videowand.standpunt.as_str()),
            _ => std::borrow::Cow::Borrowed(s.camera.standpunt.as_str()),
        };
        let (wereld, provincie) = s.wereld_en_provincie_van(&letter);
        Some(Camerapunt {
            stand: s.camerastand_van(&letter).or_else(|| s.zaalprofiel.standpunt("A").map(|x| x.stand))?,
            snede: 0,
            wereld,
            provincie,
            feed: gedeeld::ar::camera_van_sleutel(&letter),
        })
    }
}

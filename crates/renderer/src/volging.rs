//! Wat er van de server binnenkomt: de Stand, de camera's (ADR 0002) en of de verbinding er is.

use std::sync::Arc;
use std::sync::mpsc::Receiver;
use std::time::Instant;

use gedeeld::camera::Camerapunt;
use gedeeld::kaart::{NEDERLAND, Wereld};
use gedeeld::miniatuur::Miniatuurvraag;
use gedeeld::videowand::Wandstand;
use gedeeld::volger::Gebeurtenis;
use gedeeld::zaalprofiel::{STANDAARD, Zaalprofiel};
use gedeeld::{GenummerdeStand, Rol, Stand, Uitzendmodus};

use crate::camera::Camerabeelden;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Verbinding {
    #[default]
    Zoeken,
    Verbonden,
    Geweigerd(String),
    Verbroken(String),
}

/// De server gebruikt een andere Zaal dan het zaalpakket van deze Renderer: hun Stoelen passen niet op elkaar.
#[derive(thiserror::Error, Debug, Clone, PartialEq, Eq)]
#[error("de server gebruikt zaalprofiel {0}; start de Renderer met dat zaalpakket (--zaal)")]
pub struct VerkeerdeZaal(pub String);

/// De laatste Stand en de laatste camera's. Valt de verbinding weg, dan blijven die gelden.
#[derive(Default)]
pub struct Ontvangst {
    pub huidig: Option<GenummerdeStand>,
    pub camera: Camerabeelden,
    pub verbinding: Verbinding,
    /// Een nieuwe lijst van de server, tot iemand haar meeneemt.
    pub miniatuurvragen: Option<Vec<Miniatuurvraag>>,
}

impl Ontvangst {
    /// Neemt alles over wat er binnen is. Kwamen er meer Standen tegelijk, dan telt alleen de nieuwste. `vast` is het
    /// profiel van het zaalpakket. Geeft of er een nieuwe Stand is.
    pub fn ontvang(
        &mut self,
        gebeurtenissen: &Receiver<Gebeurtenis>,
        vast: Option<&Arc<Zaalprofiel>>,
    ) -> Result<bool, VerkeerdeZaal> {
        let mut nieuw = None;
        for g in gebeurtenissen.try_iter() {
            match g {
                Gebeurtenis::Stand(s) => nieuw = Some(s),
                Gebeurtenis::Camera { beeld, ontvangen } => self.camera.neem(beeld, ontvangen),
                Gebeurtenis::Verbonden => {
                    eprintln!("INFO verbonden met de server");
                    self.verbinding = Verbinding::Verbonden;
                }
                Gebeurtenis::Geweigerd(reden) => {
                    self.meld(Verbinding::Geweigerd(reden.clone()), || format!("ERROR de server weigert: {reden}"))
                }
                Gebeurtenis::Verbroken(reden) => {
                    self.meld(Verbinding::Verbroken(reden.clone()), || format!("WARN geen verbinding met de server: {reden}"))
                }
                Gebeurtenis::Weigering(reden) => {
                    eprintln!("WARN de server voert een Opdracht van deze Renderer niet uit: {reden}")
                }
                Gebeurtenis::Uitgevoerd(_) => {}
                Gebeurtenis::Miniatuurvragen(vragen) => self.miniatuurvragen = Some(vragen),
            }
        }
        let Some(mut s) = nieuw else { return Ok(false) };
        s.stand.zaalprofiel = match vast {
            None => s.stand.zaalprofielen.voor(s.stand.uitzendmodus),
            Some(p) => {
                let verwacht = s.stand.zaalprofiel_naam.as_ref().unwrap_or(&STANDAARD.naam);
                if &p.naam != verwacht {
                    return Err(VerkeerdeZaal(verwacht.clone()));
                }
                p.clone()
            }
        };
        self.huidig = Some(s);
        Ok(true)
    }

    /// Meldt elke verandering één keer: de volger probeert het elke seconde opnieuw.
    fn meld(&mut self, nu: Verbinding, tekst: impl FnOnce() -> String) {
        if self.verbinding != nu {
            eprintln!("{}", tekst());
            self.verbinding = nu;
        }
    }

    /// Waar de camera van dit beeld op dit moment staat. Voor de Videowand buiten Provinciale Staten nergens.
    pub fn punt(&self, rol: Rol, nu: Instant) -> Option<Camerapunt> {
        if let Some((ether, voorbeeld, wand)) = self.camera.alle_op(nu) {
            return match rol {
                Rol::Voorbeeld => Some(voorbeeld),
                Rol::Videowand => wand,
                Rol::Ether | Rol::Reserve => Some(ether),
            };
        }
        zonder_camera(&self.huidig.as_ref()?.stand, rol)
    }
}

/// Waar de camera staat zolang de server er nog geen stuurt: op het gekozen Standpunt of het begin van de Camerarit.
pub fn zonder_camera(s: &Stand, rol: Rol) -> Option<Camerapunt> {
    if rol == Rol::Videowand {
        if s.uitzendmodus != Uitzendmodus::ProvincialeStaten {
            return None;
        }
        let w = &s.videowand;
        let letter = if w.stand == Wandstand::Meerderheid { NEDERLAND } else { &w.standpunt };
        let p = s.standpunt(letter).filter(|p| p.wereld == Wereld::Kaart).or_else(|| s.standpunt(NEDERLAND))?;
        return Some(Camerapunt { stand: p.stand, snede: 0, wereld: Wereld::Kaart, provincie: p.provincie, feed: None });
    }
    let letter = match &s.klaar {
        Some(k) if rol == Rol::Voorbeeld => k.standpunt(),
        _ => s.camera.standpunt.as_str().into(),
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;

    fn stand(volgnummer: u64, profiel: Option<&str>) -> Gebeurtenis {
        let stand = Stand { zaalprofiel_naam: profiel.map(Into::into), ..Stand::default() };
        Gebeurtenis::Stand(GenummerdeStand { volgnummer, stand })
    }

    #[test]
    fn van_meer_standen_tegelijk_telt_alleen_de_nieuwste_en_zij_blijft_zonder_server() {
        let (zend, binnen) = channel();
        let mut o = Ontvangst::default();
        for g in [Gebeurtenis::Verbonden, stand(1, None), stand(2, None), stand(3, None)] {
            zend.send(g).unwrap();
        }
        assert_eq!(o.ontvang(&binnen, None), Ok(true));
        assert_eq!((o.huidig.as_ref().unwrap().volgnummer, &o.verbinding), (3, &Verbinding::Verbonden));
        zend.send(Gebeurtenis::Verbroken("weg".into())).unwrap();
        assert_eq!(o.ontvang(&binnen, None), Ok(false));
        assert_eq!((o.huidig.as_ref().unwrap().volgnummer, &o.verbinding), (3, &Verbinding::Verbroken("weg".into())));
        // de server is terug en telt opnieuw
        zend.send(Gebeurtenis::Verbonden).unwrap();
        zend.send(stand(1, None)).unwrap();
        assert_eq!(o.ontvang(&binnen, None), Ok(true));
        assert_eq!(o.huidig.as_ref().unwrap().volgnummer, 1);
    }

    #[test]
    fn een_zaalpakket_dat_niet_bij_de_server_hoort_is_een_fout() {
        let (zend, binnen) = channel();
        let mut o = Ontvangst::default();
        let vast = gedeeld::zaalprofiel::standaard();
        zend.send(stand(1, None)).unwrap();
        assert_eq!(o.ontvang(&binnen, Some(&vast)), Ok(true));
        zend.send(stand(2, Some("een andere Zaal"))).unwrap();
        assert_eq!(o.ontvang(&binnen, Some(&vast)), Err(VerkeerdeZaal("een andere Zaal".into())));
    }

    #[test]
    fn zonder_camera_van_de_server_staat_elk_beeld_op_zijn_eigen_standpunt() {
        let mut s = Stand::default();
        assert_eq!(zonder_camera(&s, Rol::Videowand), None);
        let a = zonder_camera(&s, Rol::Ether).unwrap();
        assert_eq!((a.stand, a.wereld), (s.zaalprofiel.standpunt("A").unwrap().stand, Wereld::Zaal));
        let h = gedeeld::Herkomst { door: "Proef", volgnummer: 1, tijd_ms: 0 };
        s.voer_uit(&gedeeld::Opdracht::ZetUitzendmodus { modus: Uitzendmodus::ProvincialeStaten }, &h).unwrap();
        assert_eq!(zonder_camera(&s, Rol::Videowand).unwrap().wereld, Wereld::Kaart);
    }
}

//! Het Provincierondje: de Provincies met hun uitslag één voor één vanzelf live, in een eigen
//! volgorde, in volledig beeld of op het AR-paneel.
//!
//! De server telt de tijd en stuurt [`Opdracht::RondeVerder`]. Neemt de Regie het zelf over, zoals met
//! Take of Uit beeld, dan stopt het rondje. Volledig beeld en Terug naar tafel horen er wel bij: het
//! rondje gaat dan daar verder.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::ar::Arbeeld;
use crate::kaart::Wereld;
use crate::kaartbeeld::Kaartbeeld;
use crate::onderdeel::Onderdeel;
use crate::{Herkomst, Opdracht, Stand, Weigering};

/// Kortste en langste tijd per Provincie, in seconden.
pub const RONDE_MIN_S: u8 = 4;
pub const RONDE_MAX_S: u8 = 60;

#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq, Eq)]
#[ts(export)]
pub struct Ronde {
    /// Welke Provincies, in deze volgorde.
    pub volgorde: Vec<Onderdeel>,
    /// Hoe lang elke Provincie blijft staan, met de vlucht erheen.
    pub seconden: u8,
    /// Na de laatste opnieuw beginnen, in plaats van eindigen bij heel Nederland.
    pub herhaal: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub loopt: Option<Rondestap>,
}

/// Waar een lopend rondje is.
#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, PartialEq, Eq)]
#[ts(export)]
pub struct Rondestap {
    /// De plek in de volgorde.
    pub index: u8,
    /// Op het AR-paneel in de studio, of in volledig beeld.
    pub op_tafel: bool,
    /// Sinds wanneer deze Provincie live is, in milliseconden sinds 1970 (UTC).
    #[ts(type = "number")]
    pub sinds_ms: u64,
    pub pauze: bool,
}

impl Default for Ronde {
    fn default() -> Self {
        Ronde { volgorde: Onderdeel::PROVINCIES.to_vec(), seconden: 9, herhaal: false, loopt: None }
    }
}

impl Ronde {
    /// Welke stap nu aan de beurt is om af te lopen, als het zover is.
    pub fn is_om(&self, nu_ms: u64) -> Option<u8> {
        let stap = self.loopt.filter(|s| !s.pauze)?;
        (nu_ms.saturating_sub(stap.sinds_ms) >= u64::from(self.seconden) * 1000).then_some(stap.index)
    }
}

impl Stand {
    /// Of deze Opdracht van de Regie een lopend rondje stopt.
    pub(crate) fn stopt_ronde(o: &Opdracht) -> bool {
        matches!(
            o,
            Opdracht::Toon { .. } | Opdracht::UitBeeld | Opdracht::AllesUit | Opdracht::TerugInBeeld { .. }
                | Opdracht::KiesStandpunt { .. } | Opdracht::ZetUitzendmodus { .. }
                | Opdracht::ZetStoelbeeldDirect { .. } | Opdracht::ZetKaartbeeldDirect { .. } | Opdracht::KleurUit
        )
    }

    pub(crate) fn zet_ronde(&mut self, volgorde: &[Onderdeel], seconden: u8, herhaal: bool) -> Result<(), Weigering> {
        let mut uniek: Vec<Onderdeel> = Vec::new();
        for o in volgorde {
            if !Onderdeel::PROVINCIES.contains(o) {
                return Err(Weigering::GeenProvincieInRonde);
            }
            if !uniek.contains(o) {
                uniek.push(*o);
            }
        }
        if uniek.is_empty() {
            return Err(Weigering::LegeRonde);
        }
        // een lopend rondje gaat verder bij de Provincie die nu live is
        if let Some(stap) = &mut self.ronde.loopt {
            let nu = self.ronde.volgorde.get(usize::from(stap.index));
            stap.index = nu.and_then(|p| uniek.iter().position(|q| q == p)).unwrap_or(0) as u8;
        }
        self.ronde.volgorde = uniek;
        self.ronde.seconden = seconden.clamp(RONDE_MIN_S, RONDE_MAX_S);
        self.ronde.herhaal = herhaal;
        Ok(())
    }

    pub(crate) fn start_ronde(&mut self, op_tafel: bool, h: &Herkomst) -> Result<(), Weigering> {
        self.ronde_naar(0, op_tafel, h)
    }

    pub(crate) fn pauzeer_ronde(&mut self, aan: bool, h: &Herkomst) -> Result<(), Weigering> {
        let stap = self.ronde.loopt.as_mut().ok_or(Weigering::GeenRonde)?;
        stap.pauze = aan;
        stap.sinds_ms = h.tijd_ms;
        Ok(())
    }

    /// De volgende of vorige Provincie. Met `van` alleen als het rondje daar nog is: zo loopt de
    /// klok van de server nooit voor de Regie uit.
    pub(crate) fn stap_ronde(&mut self, vooruit: bool, van: Option<u8>, h: &Herkomst) -> Result<(), Weigering> {
        let stap = self.ronde.loopt.ok_or(Weigering::GeenRonde)?;
        if van.is_some_and(|v| v != stap.index) {
            return Err(Weigering::GeenRonde);
        }
        let aantal = self.ronde.volgorde.len();
        let index = usize::from(stap.index);
        let naar = match vooruit {
            true if index + 1 < aantal => index + 1,
            true if self.ronde.herhaal => 0,
            // klaar: eindig bij heel Nederland
            true => {
                self.toon_plek(Arbeeld::Nederland, stap.op_tafel, h)?;
                self.ronde.loopt = None;
                return Ok(());
            }
            false => index.saturating_sub(1),
        };
        self.ronde_naar(naar, stap.op_tafel, h)?;
        if let Some(s) = &mut self.ronde.loopt {
            s.pauze = stap.pauze;
        }
        Ok(())
    }

    fn ronde_naar(&mut self, index: usize, op_tafel: bool, h: &Herkomst) -> Result<(), Weigering> {
        let provincie = *self.ronde.volgorde.get(index).ok_or(Weigering::LegeRonde)?;
        self.toon_plek(Arbeeld::Provincie { provincie }, op_tafel, h)?;
        self.ronde.loopt = Some(Rondestap { index: index as u8, op_tafel, sinds_ms: h.tijd_ms, pauze: false });
        Ok(())
    }

    /// Zet heel Nederland of een Provincie in één keer live, op het AR-paneel of in volledig beeld. Wat
    /// klaarstaat en de gekozen overgang blijven zoals ze zijn. Alles gaat op een kopie, zodat een
    /// weigering halverwege niets verandert.
    pub(crate) fn toon_plek(&mut self, plek: Arbeeld, op_tafel: bool, h: &Herkomst) -> Result<(), Weigering> {
        let mut nu = self.clone();
        let provincie = plek.provincie();
        // de vlucht hoort bij Bewegen; een gekozen Fade of Knippen geldt voor Take
        nu.camera.overgang = None;
        nu.wis_klaar();
        if op_tafel {
            nu.zet_ar_klaar(plek, None)?;
        } else {
            nu.pas_opdracht_toe(&Opdracht::ZetProvincieKlaar { provincie }, h)?;
            // dezelfde kleuring als op het paneel: zo vliegt het land er zonder kleurwissel heen
            let vol = provincie.is_none();
            nu.zet_kaart_klaar(Some(Kaartbeeld { labels: vol, legenda: vol, ..plek.kaartbeeld().unwrap_or_default() }));
        }
        nu.pas_opdracht_toe(&Opdracht::Toon { versie: None }, h)?;
        // heel Nederland heeft geen eigen Graphic: die van de vorige Provincie gaat weg
        if provincie.is_none() && !op_tafel {
            nu.uit_beeld();
        }
        nu.camera.overgang = self.camera.overgang;
        if self.kan_tonen() {
            nu.zet_voorbeeldlagen(self.voorbeeldlagen());
        }
        *self = nu;
        Ok(())
    }

    pub(crate) fn kan_zetellijn_volledig(&self) -> bool {
        self.ether_ar.as_ref().is_some_and(Arbeeld::is_zetellijn)
            && self.studio.as_ref().is_some_and(|s| s.ledwand.is_some())
            && crate::ar::camera_van_sleutel(&self.camera.standpunt).is_none()
            && self.wereld_van(&self.camera.standpunt) == Wereld::Studio
    }

    /// Wisselt tussen het AR-paneel en dezelfde inhoud in volledig beeld, in één keer live.
    pub(crate) fn zet_ar_volledig(&mut self, aan: bool, h: &Herkomst) -> Result<(), Weigering> {
        // De Zetellijn ontvouwt in de studio zelf. De camera en het Voorbeeld blijven staan.
        if self.kan_zetellijn_volledig() {
            self.zetellijn_volledig = aan;
            return Ok(());
        }
        let wereld = self.wereld_van(&self.camera.standpunt);
        let plek = if aan {
            if wereld != Wereld::Studio {
                return Err(Weigering::GeenArLive);
            }
            match self.ether_ar.clone() {
                // zonder paneel gaat de camera naar heel Nederland
                None | Some(Arbeeld::Leeg) => Arbeeld::Nederland,
                Some(ar) if ar.kaartbeeld().is_none() => return Err(Weigering::ArZonderLand),
                Some(ar) => ar,
            }
        } else {
            if wereld != Wereld::Kaart {
                return Err(Weigering::GeenKaartLive);
            }
            match self.standpunt(&self.camera.standpunt).and_then(|s| s.provincie) {
                Some(provincie) => Arbeeld::Provincie { provincie },
                None => Arbeeld::van_kaartbeeld(self.ether_kaartbeeld.as_ref()),
            }
        };
        self.toon_plek(plek, !aan, h)?;
        if let Some(stap) = &mut self.ronde.loopt {
            (stap.op_tafel, stap.sinds_ms) = (!aan, h.tijd_ms);
        }
        Ok(())
    }
}

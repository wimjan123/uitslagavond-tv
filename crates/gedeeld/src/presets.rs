//! Presets bewaren, bewerken, nummeren en klaarzetten voor Uitzending en AR.
//!
//! Elk scherm heeft eigen cijfertoetsen. Wissen laat een plek vrij, verplaatsen nummert
//! alleen het eigen scherm opnieuw. Een Preset bewaart de Graphic met de gegevens van toen.
//! [`Stand::vul_preset_in`] bepaalt wanneer bij het klaarzetten toch de nieuwste cijfers gelden.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::ar::Arbeeld;
use crate::camera::{OVERVLOEI_MAX_MS, OVERVLOEI_MIN_MS, OvergangSoort};
use crate::kaart::Wereld;
use crate::lagen::{KlareStoelen, LosseLagen, Voorbeeldlagen};
use crate::stoelbeeld::Stoelbeeld;
use crate::{Graphic, GraphicInBeeld, Herkomst, Kaartbeeld, KlaargezetteGraphic, Stand, Weigering};

/// AR-beelden tellen vanaf hier: 1001 is plek 1 op het scherm AR. Zo blijft elk nummer uniek.
/// Gelijk aan `AR_VANAF` in dashboard/src/presets/presets.ts.
const AR_VANAF: u16 = 1000;

/// Het nummer van plek 1.
const fn eerste_nummer(ar: bool) -> u16 {
    if ar { AR_VANAF + 1 } else { 1 }
}

/// Een opgeslagen combinatie van Graphic, Stoelbeeld en/of Standpunt of Camerarit (ADR 0005).
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq, Eq)]
#[ts(export)]
pub struct Preset {
    /// Vast nummer, vanaf 1, en vanaf 1001 voor een AR-beeld. De cijfertoetsen 1 tot 9 zetten de
    /// Preset op die plek klaar: op het scherm AR een AR-beeld, elders al het andere.
    pub nummer: u16,
    /// Eigen naam voor de Preset (optioneel; anders gebruikt het dashboard de naam van het Sjabloon).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub naam: Option<String>,
    /// De Graphic met de gegevens van het moment van bewaren.
    pub graphic: Graphic,
    /// `true` als deze Preset alleen een Stoelbeeld en/of Standpunt bewaart (zonder 2D-Graphic).
    #[serde(default)]
    pub zonder_graphic: bool,
    /// Een ander Standpunt of Camerarit dan dat van het Sjabloon, als letter. Zie [`Preset::standpunt`].
    #[serde(default)]
    #[ts(optional)]
    pub standpunt: Option<String>,
    /// Een los Stoelbeeld dat deze Preset klaarzet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub stoelbeeld: Option<Stoelbeeld>,
    /// Een los Kaartbeeld dat deze Preset klaarzet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub kaartbeeld: Option<crate::kaartbeeld::Kaartbeeld>,
    /// Een AR-beeld dat deze Preset klaarzet; `standpunt` is dan de studiocamera.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub ar: Option<crate::ar::Arbeeld>,
    /// Zet de Graphic klaar met de betrouwbaarste cijfers van dat moment, in plaats van die van het
    /// bewaren.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<_>", optional)]
    pub nieuwste_cijfers: bool,
    /// Gewenste overgang (Bewegen, Overvloeien/Fade of Knippen) bij deze Preset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub overgang: Option<OvergangSoort>,
    /// Duur van Overvloeien (Fade) in milliseconden, als `overgang` Overvloeien is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub overvloei_ms: Option<u16>,
    /// Of de Presentator deze Preset op de tablet ziet.
    #[serde(default)]
    pub op_tablet: bool,
    /// Wanneer bewaard, in milliseconden sinds 1970 (UTC).
    #[ts(type = "number")]
    pub bewaard_ms: u64,
    pub bewaard_door: String,
    /// Het id van de laatste klaargezette Graphic uit deze Preset. Een nieuwe Graphic krijgt
    /// hetzelfde getal als id en als versie; staat die versie nog klaar, dan krijgt de Preset de
    /// stempel Klaar. Na een wijziging is de Graphic de Preset niet meer.
    #[serde(default)]
    #[ts(optional, type = "number")]
    pub klaargezet_als: Option<u64>,
    /// Het id van de laatst getoonde Graphic uit deze Preset: staat die ongewijzigd in de Ether,
    /// dan krijgt de Preset de stempel Live. Apart van `klaargezet_als`, want de Regie kan dezelfde Preset
    /// opnieuw klaarzetten terwijl hij in beeld staat.
    #[serde(default)]
    #[ts(optional, type = "number")]
    pub getoond_als: Option<u64>,
    /// Wanneer een Graphic uit deze Preset het laatst getoond werd ("was live om").
    #[serde(default)]
    #[ts(optional, type = "number")]
    pub laatst_live_ms: Option<u64>,
}

impl Preset {
    fn nieuw(nummer: u16, graphic: Graphic, h: &Herkomst) -> Self {
        Self {
            nummer,
            naam: None,
            graphic,
            zonder_graphic: false,
            standpunt: None,
            stoelbeeld: None,
            kaartbeeld: None,
            ar: None,
            nieuwste_cijfers: false,
            overgang: None,
            overvloei_ms: None,
            op_tablet: false,
            bewaard_ms: h.tijd_ms,
            bewaard_door: h.door.into(),
            klaargezet_als: None,
            getoond_als: None,
            laatst_live_ms: None,
        }
    }

    /// De letter van het Standpunt: de keuze voor deze Preset, anders die van het Sjabloon
    /// (of `BLIJF` bij een Preset zonder Graphic zonder eigen Standpunt).
    pub fn standpunt(&self) -> std::borrow::Cow<'_, str> {
        self.standpunt.as_deref().map_or_else(
            || {
                if self.zonder_graphic {
                    std::borrow::Cow::Borrowed(crate::camera::BLIJF)
                } else {
                    self.graphic.standaard_standpunt()
                }
            },
            std::borrow::Cow::Borrowed,
        )
    }

    /// Of deze klaargezette Graphic uit deze Preset komt.
    pub fn is_bron_van_klaar(&self, klaar: &KlaargezetteGraphic) -> bool {
        self.klaargezet_als.is_some_and(|k| klaar.id == k && klaar.versie == k)
    }

    /// Of deze Graphic in de Ether uit deze Preset komt.
    pub fn is_bron_van_ether(&self, ether: &GraphicInBeeld) -> bool {
        self.getoond_als.is_some_and(|k| ether.id == k && ether.versie == k)
    }

    /// Noteert een Toon: komt de Graphic in de Ether uit deze Preset, dan is hij nu live.
    pub(crate) fn getoond(&mut self, ether: &GraphicInBeeld) {
        if self.klaargezet_als.is_some_and(|k| ether.id == k && ether.versie == k) {
            self.getoond_als = Some(ether.id);
            self.laatst_live_ms = Some(ether.sinds_ms);
        }
    }
}

/// De velden die BewaarPresetUitgebreid en BewerkPreset op dezelfde manier controleren en opslaan.
pub(super) struct PresetInhoud<'a> {
    pub naam: &'a Option<String>,
    pub graphic: &'a Option<Graphic>,
    pub zonder_graphic: bool,
    pub standpunt: &'a Option<String>,
    pub stoelbeeld: &'a Option<Stoelbeeld>,
    pub kaartbeeld: &'a Option<Kaartbeeld>,
    pub ar: &'a Option<Arbeeld>,
    pub nieuwste_cijfers: bool,
    pub overgang: Option<OvergangSoort>,
    pub overvloei_ms: Option<u16>,
}

fn korte_naam(naam: Option<&str>) -> Option<String> {
    naam.map(str::trim).filter(|s| !s.is_empty()).map(|s| s.chars().take(80).collect())
}

impl Stand {
    pub(super) fn preset(&self, nummer: u16) -> Result<&Preset, Weigering> {
        self.presets.iter().find(|p| p.nummer == nummer).ok_or(Weigering::OnbekendePreset(nummer))
    }

    pub(super) fn preset_mut(&mut self, nummer: u16) -> Result<&mut Preset, Weigering> {
        self.presets.iter_mut().find(|p| p.nummer == nummer).ok_or(Weigering::OnbekendePreset(nummer))
    }

    /// De Presets die dit Standpunt gebruiken, ook als Standpunt van hun Sjabloon. Zolang er een
    /// is, mag het Standpunt niet weg.
    pub fn presets_met_standpunt<'a>(&'a self, letter: &'a str) -> impl Iterator<Item = &'a Preset> {
        self.presets.iter().filter(move |p| p.standpunt() == letter)
    }

    /// Of de klaargezette Graphic uit deze Preset komt (stempel Klaar).
    pub fn preset_staat_klaar(&self, p: &Preset) -> bool {
        self.klaar.as_ref().is_some_and(|k| p.is_bron_van_klaar(k))
    }

    /// Of de Graphic in de Ether uit deze Preset komt (stempel Live).
    pub fn preset_in_beeld(&self, p: &Preset) -> bool {
        self.ether.as_ref().is_some_and(|e| p.is_bron_van_ether(e))
    }

    /// Alleen BewaarPreset geeft een kopie van de huidige Graphic meteen de stempel Klaar of Live.
    pub(super) fn bewaar_preset(&mut self, graphic: &Graphic, standpunt: Option<&str>, h: &Herkomst) -> Result<(), Weigering> {
        let graphic = self.vul_in(graphic, standpunt, h.tijd_ms)?;
        let klaar = self.klaar.as_ref().filter(|k| {
            k.id == k.versie && k.graphic == graphic && k.standpunt.as_deref() == standpunt
        });
        let ether = self.ether.as_ref().filter(|e| {
            e.id == e.versie && e.graphic == graphic && e.standpunt.as_deref() == standpunt
        });
        let nummer = eerste_vrije_nummer(&self.presets, false);
        let mut preset = Preset::nieuw(nummer, graphic, h);
        preset.standpunt = standpunt.map(str::to_owned);
        preset.klaargezet_als = klaar.map(|k| k.id);
        preset.getoond_als = ether.map(|e| e.id);
        preset.laatst_live_ms = ether.map(|e| e.sinds_ms);
        self.presets.push(preset);
        self.presets.sort_by_key(|p| p.nummer);
        Ok(())
    }

    pub(super) fn bewaar_of_bewerk_preset(
        &mut self, nummer: Option<u16>, inhoud: PresetInhoud<'_>, h: &Herkomst,
    ) -> Result<(), Weigering> {
        let PresetInhoud {
            naam, graphic, zonder_graphic, standpunt, stoelbeeld, kaartbeeld, ar, nieuwste_cijfers, overgang, overvloei_ms,
        } = inhoud;
        if nummer.is_none() && graphic.is_none() && stoelbeeld.is_none() && standpunt.is_none() && kaartbeeld.is_none() && ar.is_none() {
            return Err(Weigering::PresetLeeg);
        }
        self.controleer_standpunt(standpunt.as_deref())?;
        self.controleer_kaartbeeld(kaartbeeld.as_ref())?;
        if let Some(ar) = ar {
            self.alleen_provinciale_staten()?;
            self.controleer_ar(ar)?;
        }
        if let Some(sb) = stoelbeeld {
            sb.bereken_kleuren(self)?;
        }
        let ingevuld = match graphic {
            Some(g) if !zonder_graphic => Some(self.vul_in(g, standpunt.as_deref(), h.tijd_ms)?),
            _ => None,
        };

        // Pas na alle controles wijzigen. Bij bewerken blijven de stempels, tabletkeuze en
        // (zonder nieuwe Graphic) de oude Graphic staan. Alleen bij een ander scherm wijzigt het nummer.
        let p = if let Some(nummer) = nummer {
            let zelfde_scherm = self.preset(nummer)?.ar.is_some() == ar.is_some();
            let plek = if zelfde_scherm { nummer } else { eerste_vrije_nummer(&self.presets, ar.is_some()) };
            let p = self.preset_mut(nummer)?;
            p.nummer = plek;
            p.bewaard_ms = h.tijd_ms;
            p.bewaard_door = h.door.into();
            if let Some(g) = ingevuld {
                p.graphic = g;
            }
            p
        } else {
            let graphic = ingevuld.unwrap_or_else(|| Graphic::Titelkaart {
                kop: naam.clone().unwrap_or_else(|| if ar.is_some() { "AR" } else { "Stoelbeeld" }.into()),
                regel: String::new(),
            });
            let nummer = eerste_vrije_nummer(&self.presets, ar.is_some());
            self.presets.push_mut(Preset::nieuw(nummer, graphic, h))
        };
        p.naam = korte_naam(naam.as_deref());
        p.zonder_graphic = zonder_graphic;
        p.standpunt = standpunt.clone();
        p.stoelbeeld = stoelbeeld.clone().map(|mut sb| {
            sb.label = korte_naam(sb.label.as_deref());
            sb
        });
        p.kaartbeeld = kaartbeeld.clone();
        p.ar = ar.clone();
        p.nieuwste_cijfers = nieuwste_cijfers;
        p.overgang = overgang;
        p.overvloei_ms = overvloei_ms.map(|ms| ms.clamp(OVERVLOEI_MIN_MS, OVERVLOEI_MAX_MS));
        self.presets.sort_by_key(|p| p.nummer);
        Ok(())
    }

    pub(super) fn wis_preset(&mut self, nummer: u16) -> Result<(), Weigering> {
        let voor = self.presets.len();
        self.presets.retain(|p| p.nummer != nummer);
        if self.presets.len() == voor {
            return Err(Weigering::OnbekendePreset(nummer));
        }
        Ok(())
    }

    pub(super) fn zet_preset_klaar(&mut self, nummer: u16, h: &Herkomst) -> Result<(), Weigering> {
        let p = self.preset(nummer)?;
        let overgang = p.overgang;
        if let Some(ar) = &p.ar {
            // Een ander Studiopakket heeft misschien andere camera's: dan de camera van nu.
            let camera = p.standpunt.as_ref().filter(|l| self.wereld_van(l) == Wereld::Studio).cloned();
            self.zet_ar_klaar(ar.clone(), camera.as_deref())?;
            if let Some(ov) = overgang {
                self.camera.overgang = Some(ov);
            }
            return Ok(());
        }
        let graphic = if p.zonder_graphic { None } else { Some(self.vul_preset_in(p, h.tijd_ms)?) };
        let stoelen = p.stoelbeeld.clone().map(|sb| KlareStoelen::van(sb, self)).transpose()?;
        self.controleer_standpunt(p.standpunt.as_deref())?;
        // Het Standpunt hoort bij de Graphic, of is zonder Graphic een eigen laag.
        let standpunt = p.standpunt.clone();
        let los_standpunt = if p.zonder_graphic {
            standpunt.as_deref().map(|l| self.doel_zonder_klaar(l)).transpose()?
        } else {
            None
        };
        let los = LosseLagen { stoelen, kaartbeeld: p.kaartbeeld.clone(), standpunt: los_standpunt, ..Default::default() };
        let overvloei_ms = p.overvloei_ms;
        if let Some(ov) = overgang {
            self.camera.overgang = Some(ov);
        }
        if let Some(ms) = overvloei_ms {
            self.camera.overvloei_ms = ms.clamp(OVERVLOEI_MIN_MS, OVERVLOEI_MAX_MS);
        }
        self.zet_voorbeeldlagen(Voorbeeldlagen { graphic: None, los });
        if let Some(graphic) = graphic {
            self.zet_klaar(graphic, standpunt, h);
            self.preset_mut(nummer)?.klaargezet_als = Some(h.volgnummer);
        }
        Ok(())
    }
}

/// De vrije plekken voor een nieuwe Preset of voor alle oude AR-beelden tegelijk.
/// Bij n Presets passen alle verplaatsingen en één nieuwe Preset in de eerste n + 1 plekken.
/// Neem de bezette plekken vooraf op, ook bij een ongesorteerd bestand.
fn vrije_nummers(presets: &[Preset], ar: bool) -> impl Iterator<Item = u16> + use<> {
    let begin = eerste_nummer(ar);
    let mut bezet = vec![false; presets.len() + 1];
    for p in presets {
        if let Some(i) = p.nummer.checked_sub(begin)
            && let Some(plek) = bezet.get_mut(usize::from(i))
        {
            *plek = true;
        }
    }
    (begin..=u16::MAX).zip(bezet).filter_map(|(n, bezet)| (!bezet).then_some(n))
}

fn eerste_vrije_nummer(presets: &[Preset], ar: bool) -> u16 {
    vrije_nummers(presets, ar).next().expect("er is altijd een vrij nummer")
}

/// Geeft AR-beelden uit een ouder bestand hun eigen nummers. De andere Presets houden het hunne.
pub fn nummer_ar_apart(presets: &mut [Preset]) {
    let vrij = vrije_nummers(presets, true);
    let oud = presets.iter_mut().filter(|p| p.ar.is_some() && p.nummer <= AR_VANAF);
    for (p, nummer) in oud.zip(vrij) {
        p.nummer = nummer;
    }
    presets.sort_by_key(|p| p.nummer);
}

/// Zet de Preset op de plek van nummer `naar` en nummert de Presets van hetzelfde scherm opnieuw.
pub(crate) fn verplaats(presets: &mut Vec<Preset>, nummer: u16, naar: u16) -> Option<()> {
    let ar = presets.iter().find(|p| p.nummer == nummer)?.ar.is_some();
    let (mut eigen, anders): (Vec<_>, Vec<_>) = std::mem::take(presets).into_iter().partition(|p| p.ar.is_some() == ar);
    let van = eigen.iter().position(|p| p.nummer == nummer)?;
    let doel = eigen.iter().position(|p| p.nummer >= naar).unwrap_or(eigen.len() - 1);
    let p = eigen.remove(van);
    eigen.insert(doel, p);
    for (p, n) in eigen.iter_mut().zip(eerste_nummer(ar)..) {
        p.nummer = n;
    }
    *presets = anders;
    presets.append(&mut eigen);
    presets.sort_by_key(|p| p.nummer);
    Some(())
}

/// Een nummer zoals het op de schermen staat.
pub(crate) fn nummertekst(nummer: u16) -> String {
    if nummer > AR_VANAF { format!("AR {}", nummer - AR_VANAF) } else { nummer.to_string() }
}

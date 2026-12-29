//! Van een Graphic zoals de Regie haar stuurt tot de Blokken die een Renderer tekent.
//!
//! Klaarzetten: [`Stand::vul_in`] controleert een Graphic en vult haar in met de gegevens van nu. Elke
//! Opdracht die een Graphic van de Regie aanneemt, gaat daardoorheen, dus ze weigeren allemaal hetzelfde
//! in dezelfde volgorde. Twee wegen slaan met opzet stappen over: een Preset ([`Stand::vul_preset_in`])
//! en Terug in beeld ([`Stand::controleer_terug_in_beeld`]) laten de cijfers van toen zien.
//!
//! Tonen: een [`Vertoning`] houdt bij elkaar wat samen op het scherm hoort, zoals het Sjabloon en de
//! Stijl van het moment van Toon. [`Vertoning::blokken`] vult dat in.
//!
//! Een [`Conceptbeeld`] loopt beide wegen op een kopie van de Stand.

use std::borrow::Cow;

use serde::Deserialize;

use crate::cijfers::{CijferWeigering, Cijfers, Onderdeel};
use crate::presets::Preset;
use crate::sjabloon::{self, IngevuldBlok, Sjabloon, Stijl};
use crate::uitslagindeling::{HUIDIGE_KAMER, Zetelstand};
use crate::zaalprofiel::Zaalprofiel;
use crate::{Graphic, Herkomst, Indeling, KlaargezetteGraphic, Kleur, Stand, Stoelbeeld, Uitzendmodus, Weigering, persoonskaart};

/// Klaarzetten.
impl Stand {
    /// De Graphic zoals ze klaar komt te staan: gecontroleerd en ingevuld met de cijfers van nu, of
    /// met de gegevens van de persoon op de dag van `tijd_ms`. `standpunt` is de keuze van de Regie.
    pub(crate) fn vul_in(&self, graphic: &Graphic, standpunt: Option<&str>, tijd_ms: u64) -> Result<Graphic, Weigering> {
        graphic.controleer()?;
        self.controleer_sjabloon_van(graphic)?;
        self.controleer_standpunt(standpunt)?;
        let graphic = self.vul_cijfers_in(graphic, tijd_ms)?;
        // pas nu: dat een set van een Provincie is, staat in de ingevulde cijfers
        self.controleer_standpunt_voor(self.camera_profiel(&graphic), standpunt)?;
        Ok(graphic)
    }

    /// De Graphic van een Preset, met de cijfers van het bewaren. Alleen een favoriet krijgt de
    /// nieuwste, en de Doorrekening is er altijd een van nu. Alleen in Provinciale Staten wordt de
    /// Graphic na het bewaren opnieuw gecontroleerd.
    pub(crate) fn vul_preset_in(&self, preset: &Preset, tijd_ms: u64) -> Result<Graphic, Weigering> {
        let mut graphic = preset.graphic.clone();
        if preset.nieuwste_cijfers {
            // een onderdeel zonder actuele cijfers houdt de set die de Graphic had
            if let Some(set) = graphic.onderdeel().and_then(|o| self.cijfers.hoogste_set(o)).map(|s| s.id.clone()) {
                graphic.zet_set(&set);
            }
            graphic = self.vul_cijfers_in(&graphic, tijd_ms)?;
        }
        if self.uitzendmodus == Uitzendmodus::ProvincialeStaten {
            self.controleer_sjabloon_van(&graphic)?;
            self.controleer_zetelstand(graphic.zetelstand())?;
        }
        if graphic.gebruikt_doorrekening() {
            graphic = self.vul_cijfers_in(&graphic, tijd_ms)?;
        }
        Ok(graphic)
    }

    /// Of deze Graphic, die al in beeld was, zo terug mag. Ze houdt haar oude cijfers, dus er wordt
    /// niets ingevuld.
    pub(crate) fn controleer_terug_in_beeld(&self, graphic: &Graphic, standpunt: Option<&str>) -> Result<(), Weigering> {
        graphic.controleer()?;
        self.controleer_doorrekening_graphic(graphic)?;
        self.controleer_sjabloon_van(graphic)?;
        self.controleer_zetelstand(graphic.zetelstand())?;
        self.controleer_standpunt_voor(self.camera_profiel(graphic), standpunt)
    }

    /// Bij Bijwerken: staat de klaargezette Graphic ook in de Ether en zijn er nieuwere cijfers,
    /// dan krijgt hij die, als nieuwe versie.
    pub(crate) fn ververs_cijfers_van_klaar(&mut self, h: &Herkomst) {
        let Some(klaar) = &self.klaar else { return };
        let zelfde = self.ether.as_ref().is_some_and(|e| e.id == klaar.id);
        if !zelfde || !self.nieuwere_cijfers(&klaar.graphic) {
            return;
        }
        let Ok(graphic) = self.vul_cijfers_in(&klaar.graphic, h.tijd_ms) else { return };
        let klaar = self.klaar.as_mut().expect("net gezien");
        klaar.graphic = graphic;
        klaar.versie = h.volgnummer;
        klaar.gewijzigd_door = h.door.into();
    }

    /// Of er nieuwere cijfers zijn dan die waarmee deze Graphic is ingevuld (het label
    /// "nieuwere cijfers" in het dashboard). De Ether verandert pas na Bijwerken.
    pub fn nieuwere_cijfers(&self, graphic: &Graphic) -> bool {
        let context_gewijzigd = match graphic {
            Graphic::Coalitie { zonder_tk_context, cijfers: Some(c), .. }
            | Graphic::Coalitiebalk { zonder_tk_context, cijfers: Some(c), .. }
                if let Some(oud) = &c.coalitiecontext => {
                    self.coalitiecontext.as_ref().is_some_and(|nu| {
                        oud.koppelingen != nu.koppelingen
                            || (!zonder_tk_context && oud.tweede_kamer != nu.tweede_kamer)
                    })
                }
            // de rijen hangen ook af van de Provincies en het Kabinet
            Graphic::Analyse { keuze, beeld } => self.analyse(keuze).is_ok_and(|b| beeld.as_deref() != Some(&b)),
            Graphic::Duiding { soort, inhoud } => inhoud
                .as_ref()
                .is_some_and(|i| i.stempel != self.duidingstempel(*soort)),
            _ => false,
        };
        // een Kabinetsteller houdt het Kabinet en de Tweede Kamer van zijn klaarzetten vast
        let kabinet_gewijzigd = graphic.zetelstand().is_some_and(|c| {
            c.kabinet.as_ref().is_some_and(|k| {
                *k != self.kabinet || c.coalitiecontext.as_deref() != self.coalitiecontext.as_ref()
            })
        });
        context_gewijzigd || kabinet_gewijzigd || graphic
            .cijfersets()
            .into_iter()
            .any(|(set, versie)| self.cijfers.nieuwere_cijfers(set, versie))
    }

    pub(crate) fn controleer_doorrekening_graphic(&self, graphic: &Graphic) -> Result<(), Weigering> {
        if graphic.gebruikt_doorrekening() {
            self.cijfers.beschikbare_doorrekening()?;
        }
        Ok(())
    }

    pub(crate) fn controleer_zetelstand(&self, cijfers: Option<&Zetelstand>) -> Result<(), Weigering> {
        for set in cijfers.into_iter().flat_map(|z| std::iter::once(&z.set).chain(z.vorige.iter())) {
            self.cijfers.controleer_doorrekening_set(&set.id)?;
        }
        if self.uitzendmodus == Uitzendmodus::ProvincialeStaten && let Some(cijfers) = cijfers {
            for set in std::iter::once(&cijfers.set).chain(cijfers.vorige.iter()) {
                let zetels = set.zetels.values().copied().map(u32::from).sum::<u32>();
                let maximum = self.zaalprofiel.stoelaantal;
                if zetels as usize > maximum {
                    return Err(Weigering::TeVeelZetelsVoorZaal { set: set.label.clone(), zetels, maximum });
                }
            }
        }
        Ok(())
    }

    fn controleer_sjabloon_van(&self, graphic: &Graphic) -> Result<(), Weigering> {
        let id = graphic.sjabloon_id();
        if matches!(graphic, Graphic::Duiding { .. }) {
            self.alleen_provinciale_staten()?;
        }
        if sjabloon::is_stemmingssjabloon(&id)
            || matches!(graphic, Graphic::Zetelverdeling { indeling: Indeling::Stoelenplan, .. }
                | Graphic::Persoonskaart { wie: persoonskaart::Wie::Kamerlid { .. }, .. })
        {
            self.alleen_tweede_kamer()?;
        }
        if self.uitzendmodus == Uitzendmodus::ProvincialeStaten
            && matches!(graphic, Graphic::Coalitie { .. } | Graphic::Coalitiebalk { .. })
            && let Some(zetels) = graphic.zetelstand()
            && zetels.set.onderdeel != Onderdeel::EersteKamer
        {
            return Err(Weigering::AlleenEersteKamerSet);
        }
        // Provinciale Staten hebben geen eigen Zaal: een Provincie hoort op de Kaart.
        if let Graphic::Zetelverdeling { set, indeling, cijfers, .. } = graphic
            && *indeling != Indeling::Stoelenplan
            && cijfers.as_ref().map(|c| c.set.onderdeel)
                .or_else(|| self.cijfers.set(set).map(|s| s.onderdeel))
                .is_some_and(|o| o.is_provincie())
        {
            return Err(Weigering::ZetelverdelingNietOpDeKaart);
        }
        self.sjabloon_van(graphic).map(drop)
    }

    /// Alleen het invullen, voor een Graphic waarvan het Sjabloon en het Standpunt al kloppen.
    fn vul_cijfers_in(&self, graphic: &Graphic, tijd_ms: u64) -> Result<Graphic, Weigering> {
        self.controleer_doorrekening_graphic(graphic)?;
        let mut g = graphic.clone();
        if let Graphic::Analyse { keuze, beeld } = &mut g {
            *beeld = Some(Box::new(self.analyse(keuze)?));
            return Ok(g);
        }
        if let Graphic::Duiding { soort, inhoud } = &mut g {
            *inhoud = Some(self.duiding(*soort)?);
        }
        if let Graphic::Persoonskaart { wie, gegevens, .. } = &mut g {
            *gegevens = Some(self.persoonsgegevens(wie, tijd_ms)?);
        }
        let volgorde = self.uitslagvolgorde.bepaal(&self.cijfers);
        if let Graphic::Zetelverdeling { set, indeling, cijfers, .. } = &mut g {
            *cijfers = Some(match indeling {
                // van groot naar klein, anders dan de vaste volgorde van de andere Graphics
                Indeling::Uitslagindeling => Zetelstand::van_in_vaste_volgorde(&volgorde, &self.cijfers, set)
                    .ok_or_else(|| CijferWeigering::OnbekendeSet(set.clone()))?
                    .op_grootte(),
                Indeling::VasteUitslagvolgorde => Zetelstand::van_in_vaste_volgorde(&volgorde, &self.cijfers, set)
                    .ok_or_else(|| CijferWeigering::OnbekendeSet(set.clone()))?,
                Indeling::Stoelenplan => {
                    Zetelstand::van_zaal(&volgorde, &self.cijfers, &self.kamer, &self.stoelenplan)
                }
            });
        }
        let onbekend = |set: &str| Weigering::from(CijferWeigering::OnbekendeSet(set.into()));
        match &mut g {
            Graphic::Zetelbalk { set, cijfers, .. } => {
                *cijfers = Some(Zetelstand::van(&volgorde, &self.cijfers, set).ok_or_else(|| onbekend(set))?);
            }
            // met de vergelijkingsset als `vorige`: de Kolommengrafiek toont die als omtrek
            Graphic::UitslagPerPartij { set, cijfers, .. } => {
                let tegen = self.cijfers.vergelijkingsset_voor(set);
                *cijfers = Some(match tegen.and_then(|v| Zetelstand::tegen(&volgorde, &self.cijfers, set, &v.id)) {
                    Some(stand) => stand,
                    None => Zetelstand::van(&volgorde, &self.cijfers, set).ok_or_else(|| onbekend(set))?,
                });
            }
            Graphic::PartijUitgelicht { set, partij, cijfers, .. } => {
                let p = self.cijfers.partij(partij).ok_or_else(|| CijferWeigering::OnbekendePartij(partij.clone()))?;
                let mut stand = Zetelstand::van(&volgorde, &self.cijfers, set).ok_or_else(|| onbekend(set))?;
                stand.historie = self.cijfers.historie_van(&stand.set);
                // ook zonder Zetels in deze set: haar naam staat in beeld
                if !stand.partijen.iter().any(|q| q.sleutel == p.sleutel) {
                    stand.partijen.push(p.clone());
                }
                *cijfers = Some(stand);
            }
            Graphic::WinstEnVerlies { set, vergelijk_met, cijfers } => {
                let actueel = self.cijfers.set(set).ok_or_else(|| onbekend(set))?;
                let tegen = match vergelijk_met {
                    Some(id) => self.cijfers.controleer_onderdeel(id, actueel.onderdeel)?,
                    None => self.cijfers.vergelijkingsset(actueel.onderdeel)
                        .ok_or(Weigering::GeenVergelijkingsset)?,
                };
                if tegen.id == *set {
                    return Err(Weigering::TweeKeerDezelfdeSet);
                }
                *cijfers = Zetelstand::tegen(&volgorde, &self.cijfers, set, &tegen.id);
            }
            Graphic::Kabinetsstand { set, cijfers } => {
                self.cijfers.controleer_onderdeel(set, Onderdeel::EersteKamer)
                    .map_err(|_| Weigering::KabinetAlleenEersteKamer)?;
                if self.kabinet.is_empty() {
                    return Err(Weigering::GeenKabinet);
                }
                // met de vergelijkingsset als `vorige`: het verschil tegen 2023
                let mut stand = self.cijfers.vergelijkingsset_voor(set)
                    .and_then(|v| Zetelstand::tegen(&volgorde, &self.cijfers, set, &v.id))
                    .or_else(|| Zetelstand::van(&volgorde, &self.cijfers, set))
                    .ok_or_else(|| onbekend(set))?;
                self.met_kabinet(&mut stand);
                *cijfers = Some(stand);
            }
            Graphic::Coalitie { set, cijfers, .. } | Graphic::Coalitiebalk { set, cijfers, .. } => {
                let ps = self.uitzendmodus == Uitzendmodus::ProvincialeStaten;
                if ps {
                    self.cijfers.controleer_onderdeel(set, Onderdeel::EersteKamer)
                        .map_err(|_| Weigering::AlleenEersteKamerSet)?;
                }
                let mut zetels = if set == HUIDIGE_KAMER {
                    Zetelstand::van_kamer(&volgorde, &self.cijfers, &self.kamer)
                } else {
                    Zetelstand::van(&volgorde, &self.cijfers, set).ok_or_else(|| onbekend(set))?
                };
                if ps {
                    zetels.zetelaantal = Some(self.zaalprofiel.stoelaantal as u16);
                    zetels.coalitiecontext = self.coalitiecontext.clone().map(Box::new);
                }
                *cijfers = Some(zetels);
            }
            Graphic::TweeSets { set, tweede, cijfers, .. } => {
                let actueel = self.cijfers.set(set).ok_or_else(|| onbekend(set))?;
                self.cijfers.controleer_onderdeel(tweede, actueel.onderdeel)?;
                *cijfers = Zetelstand::van_twee(&volgorde, &self.cijfers, set, tweede);
            }
            Graphic::Eigen { id, set: Some(set), partij, cijfers, .. } => {
                // met de vergelijkingsset, zodat een Getal met winst of verlies iets toont
                let mut stand = match self.cijfers.vergelijkingsset_voor(set) {
                    Some(tegen) => Zetelstand::tegen(&volgorde, &self.cijfers, set, &tegen.id),
                    None => Zetelstand::van(&volgorde, &self.cijfers, set),
                }
                .ok_or_else(|| onbekend(set))?;
                stand.historie = self.cijfers.historie_van(&stand.set);
                if let Some(p) = partij.as_deref() {
                    let p = self.cijfers.partij(p).ok_or_else(|| CijferWeigering::OnbekendePartij(p.into()))?;
                    if !stand.partijen.iter().any(|q| q.sleutel == p.sleutel) {
                        stand.partijen.push(p.clone());
                    }
                }
                // een los geplaatste Kabinetsteller telt het Kabinet in een Eerste Kamer-set
                let met_teller = self.sjabloon(id).is_some_and(|s| {
                    s.blokken.iter().any(|b| matches!(b.soort, sjabloon::Bloksoort::Kabinetsteller { .. }))
                });
                if met_teller && stand.set.onderdeel == Onderdeel::EersteKamer {
                    self.met_kabinet(&mut stand);
                }
                *cijfers = Some(stand);
            }
            Graphic::Eigen { set: None, partij: Some(p), .. } => {
                self.cijfers.partij(p).ok_or_else(|| CijferWeigering::OnbekendePartij(p.clone()))?;
            }
            _ => {}
        }
        if let Graphic::Zetelverdeling { kabinetsteller: true, cijfers: Some(stand), .. }
        | Graphic::Zetelbalk { kabinetsteller: true, cijfers: Some(stand), .. } = &mut g
        {
            if stand.set.onderdeel != Onderdeel::EersteKamer {
                return Err(Weigering::KabinetAlleenEersteKamer);
            }
            self.met_kabinet(stand);
        }
        self.controleer_zetelstand(g.zetelstand())?;
        Ok(g)
    }

    /// Geeft de kopie van de cijfers het Kabinet van nu, met de koppelingen en de Tweede Kamer
    /// van de Meerderheidsbouwer, voor een Kabinetsteller. Zonder Kabinet blijft hij leeg.
    fn met_kabinet(&self, stand: &mut Zetelstand) {
        stand.kabinet = (!self.kabinet.is_empty()).then(|| self.kabinet.clone());
        stand.coalitiecontext = self.coalitiecontext.clone().map(Box::new);
    }
}

/// Een Graphic in de vorm waarin ze getekend wordt.
#[derive(Clone, Debug, PartialEq)]
pub struct Vertoning<'a> {
    /// Het volgnummer van de Toon: een ander nummer is een wissel. 0 zolang ze niet in de Ether staat.
    pub toon: u64,
    /// De versie van de Graphic: een andere versie van dezelfde Toon is Bijwerken.
    pub versie: u64,
    pub graphic: &'a Graphic,
    pub stijl: &'a Stijl,
    pub sjabloon: Cow<'a, Sjabloon>,
    /// Voor een Graphic die zelf geen cijfers vasthoudt.
    cijfers: &'a Cijfers,
}

impl Vertoning<'_> {
    /// Met de achtergrond van het Sjabloon als eerste Blok, zoals de Renderer haar tekent
    /// ([`Sjabloon::met_achtergrond`]).
    pub fn met_achtergrond(self) -> Self {
        Vertoning { sjabloon: Cow::Owned(self.sjabloon.met_achtergrond()), ..self }
    }

    /// De ingevulde Blokken, voor de Zaal van dit profiel.
    pub fn blokken(&self, profiel: &Zaalprofiel) -> Vec<IngevuldBlok> {
        let eigen = self.graphic.cijfers();
        self.sjabloon.vul_in_voor(&self.graphic.invulling(), eigen.as_ref().unwrap_or(self.cijfers), self.stijl, profiel)
    }
}

/// Tonen.
impl Stand {
    /// Wat de Ether, of met `voorbeeld` het Voorbeeld, hoort te tonen; `None` als er geen Graphic is.
    /// In de Ether houdt een Graphic de Stijl en het Sjabloon van het moment van Toon, het Voorbeeld
    /// toont de nieuwste. Een Sjabloon dat er niet meer is, geeft [`Weigering::OnbekendSjabloon`].
    pub fn vertoning(&self, voorbeeld: bool) -> Result<Option<Vertoning<'_>>, Weigering> {
        if voorbeeld {
            return self.graphic_voor_voorbeeld().map(|k| self.vertoning_nu(&k.graphic, k.versie)).transpose();
        }
        let Some(e) = &self.ether else { return Ok(None) };
        let sjabloon = match &e.sjabloon {
            Some(s) => Cow::Borrowed(s),
            None => self.sjabloon_van(&e.graphic)?,
        };
        let vertoning = Vertoning {
            toon: e.getoond,
            versie: e.versie,
            graphic: &e.graphic,
            stijl: &e.stijl,
            sjabloon,
            cijfers: &self.cijfers,
        };
        Ok(Some(vertoning))
    }

    /// Een Graphic die niet in de Ether staat, in de Stijl en het Sjabloon van nu.
    fn vertoning_nu<'a>(&'a self, graphic: &'a Graphic, versie: u64) -> Result<Vertoning<'a>, Weigering> {
        let sjabloon = self.sjabloon_van(graphic)?;
        Ok(Vertoning { toon: 0, versie, graphic, stijl: &self.stijl, sjabloon, cijfers: &self.cijfers })
    }

    fn sjabloon_van(&self, graphic: &Graphic) -> Result<Cow<'_, Sjabloon>, Weigering> {
        let id = graphic.sjabloon_id();
        self.sjabloon(&id).ok_or_else(|| Weigering::OnbekendSjabloon(id.into_owned()))
    }

    /// De klaargezette Graphic, zolang de Doorrekening waarop ze steunt er nog is.
    pub fn graphic_voor_voorbeeld(&self) -> Option<&KlaargezetteGraphic> {
        self.klaar.as_ref().filter(|k| self.controleer_doorrekening_graphic(&k.graphic).is_ok())
    }

    /// De Blokken van [`Stand::vertoning`], zonder de achtergrond van het Sjabloon. Leeg als er geen
    /// Graphic is of haar Sjabloon er niet meer is.
    pub fn blokken_in_beeld(&self, voorbeeld: bool, profiel: &Zaalprofiel) -> Vec<IngevuldBlok> {
        self.vertoning(voorbeeld).ok().flatten().map(|v| v.blokken(profiel)).unwrap_or_default()
    }
}

/// Wat een Werkplek in een Conceptbeeld wil zien, met wijzigingen die nog niet bewaard zijn.
#[derive(Deserialize, Clone, Debug, Default)]
pub struct Conceptvraag {
    pub graphic: Option<Graphic>,
    pub stoelbeeld: Option<Stoelbeeld>,
    /// Zonder Graphic: dit Sjabloon met zijn eigen naam als kop.
    pub sjabloon: Option<Sjabloon>,
    pub stijl: Option<Stijl>,
}

/// Het persoonlijke proefbeeld van één Werkplek.
#[derive(Clone, Debug, PartialEq)]
pub struct Conceptbeeld {
    /// Met de achtergrond van het Sjabloon.
    pub blokken: Vec<IngevuldBlok>,
    /// De kleuren van het gevraagde Stoelbeeld; leeg zonder Stoelbeeld.
    pub stoelkleuren: Vec<Kleur>,
}

/// Concept.
impl Stand {
    /// Precies wat het Voorbeeld toont als de Regie dit bewaart en klaarzet, met dezelfde weigeringen.
    /// De Stand zelf verandert niet (ADR 0001).
    pub fn conceptbeeld(&self, vraag: &Conceptvraag, tijd_ms: u64) -> Result<Conceptbeeld, Weigering> {
        let mut kopie = self.clone();
        let h = Herkomst { door: "", volgnummer: 0, tijd_ms };
        if let Some(stijl) = &vraag.stijl {
            kopie.zet_stijl(stijl, &h)?;
        }
        if let Some(sjabloon) = &vraag.sjabloon {
            kopie.zet_sjabloon(sjabloon, &h)?;
        }
        let stoelkleuren = vraag.stoelbeeld.as_ref().map(|s| s.bereken_kleuren(&kopie)).transpose()?.unwrap_or_default();
        let blokken = |v: Vertoning| v.met_achtergrond().blokken(&kopie.zaalprofiel);
        let blokken = match (&vraag.graphic, &vraag.sjabloon) {
            (Some(graphic), _) => blokken(kopie.vertoning_nu(&kopie.vul_in(graphic, None, tijd_ms)?, 0)?),
            (None, Some(sjabloon)) => {
                let titel = Graphic::Titelkaart { kop: sjabloon.naam.clone(), regel: "Voorbeeldtekst".into() };
                blokken(Vertoning { sjabloon: Cow::Borrowed(sjabloon), ..kopie.vertoning_nu(&titel, 0)? })
            }
            (None, None) => Vec::new(),
        };
        Ok(Conceptbeeld { blokken, stoelkleuren })
    }
}

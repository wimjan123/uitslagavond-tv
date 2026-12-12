//! De Videowand (#74, ADR 0001): een groot aanraakscherm in de studio met een eigen beeld, los
//! van de Ether en het Voorbeeld. Het beeld staat in een eigen onderdeel van de Stand, zodat het
//! dashboard kan meekijken en de wand na een herstart meteen weer klopt.
//!
//! De Videowand-Renderer stuurt elke tik als gewone Opdracht (`TikVideowand…`). De Regie kiest de
//! stand (Kaart of Meerderheid), stuurt Preview naar de wand en vergrendelt de aanraking; dan
//! weigert de server de tikken van de wand, maar niet die van de Regie.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::cijfers::{CijferWeigering, Onderdeel};
use crate::kaart::{self, Wereld};
use crate::sjabloon::Kamerteller;
use crate::{Afzender, Graphic, Herkomst, Kaartbeeld, Kaartmodus, Opdracht, Rol, Stand, Uitzendmodus, Weigering};

/// Wat de Videowand toont.
#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[ts(export)]
pub enum Wandstand {
    /// De Kaart: heel Nederland of een opgetilde Provincie met haar PS-zetelbalk.
    #[default]
    Kaart,
    /// Grote partijtegels met de tellers van de Eerste en Tweede Kamer.
    Meerderheid,
}

/// Het eigen onderdeel van de Videowand in de Stand.
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq)]
#[ts(export)]
pub struct Videowand {
    #[serde(default)]
    pub stand: Wandstand,
    /// Het Kaart-Standpunt: `kaart-NL` of `kaart-PV20` tot `kaart-PV31`.
    #[serde(default = "nederland")]
    pub standpunt: String,
    #[serde(default)]
    pub kaartbeeld: Kaartbeeld,
    /// De PS-zetelbalk van de opgetilde Provincie, met de cijfers van het moment van tikken.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub zetelbalk: Option<Graphic>,
    /// De gekozen Partijen in Meerderheid. Zonder eigen keuze: het Kabinet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub partijen: Option<Vec<String>>,
    #[serde(default)]
    pub aanraking_vergrendeld: bool,
    /// Het volgnummer van de laatste verandering van het beeld; de Renderer animeert vanaf daar.
    #[serde(default)]
    #[ts(type = "number")]
    pub sinds: u64,
}

fn nederland() -> String {
    kaart::NEDERLAND.into()
}

impl Default for Videowand {
    fn default() -> Self {
        Videowand {
            stand: Wandstand::Kaart,
            standpunt: nederland(),
            kaartbeeld: Kaartbeeld::default(),
            zetelbalk: None,
            partijen: None,
            aanraking_vergrendeld: false,
            sinds: 0,
        }
    }
}

/// Wat Meerderheid op de wand toont: de partijtegels en de tellers per Kamer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wandmeerderheid {
    /// De Eerste Kamer-set: de Doorrekening zodra die er is, anders de hoogste directe set.
    pub set: Option<String>,
    pub tegels: Vec<Wandtegel>,
    pub ek: Kamerteller,
    /// Zonder Open Data ontbreekt de teller van de zittende Tweede Kamer.
    pub tk: Option<Kamerteller>,
}

/// Eén Partij op de wand, met haar Zetels in beide Kamers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wandtegel {
    pub sleutel: String,
    pub kort: String,
    pub kleur: String,
    pub ek: u32,
    pub tk: u32,
    pub gekozen: bool,
}

impl Opdracht {
    /// Een tik van de Presentator op de Videowand.
    pub fn is_aanraking(&self) -> bool {
        matches!(
            self,
            Opdracht::TikVideowandProvincie { .. }
                | Opdracht::TikVideowandKaartmodus { .. }
                | Opdracht::TikVideowandPartij { .. }
                | Opdracht::TikVideowandHerstelKabinet
        )
    }
}

impl Stand {
    /// De Videowand stuurt alleen tikken, en niet als de Regie de aanraking vergrendelde. Een
    /// andere Renderer tikt niet op de wand.
    pub(crate) fn controleer_videowand(&self, afzender: &Afzender, opdracht: &Opdracht) -> Result<(), Weigering> {
        match afzender {
            Afzender::Renderer { rol: Rol::Videowand, .. } => {
                if !opdracht.is_aanraking() {
                    return Err(Weigering::NietVanafVideowand);
                }
                if self.videowand.aanraking_vergrendeld {
                    return Err(Weigering::VideowandVergrendeld);
                }
                Ok(())
            }
            Afzender::Renderer { .. } if opdracht.is_aanraking() => Err(Weigering::NietVanafVideowand),
            _ => Ok(()),
        }
    }

    fn alleen_provinciale_staten(&self) -> Result<(), Weigering> {
        if self.uitzendmodus == Uitzendmodus::ProvincialeStaten {
            Ok(())
        } else {
            Err(Weigering::AlleenProvincialeStaten)
        }
    }

    /// Voert een Opdracht voor de Videowand uit; `None` als het er geen is.
    pub(crate) fn voer_uit_videowand(&mut self, opdracht: &Opdracht, h: &Herkomst) -> Option<Result<(), Weigering>> {
        let uitkomst = match opdracht {
            Opdracht::VergrendelVideowand { aan } => {
                self.videowand.aanraking_vergrendeld = *aan;
                Ok(())
            }
            Opdracht::TikVideowandProvincie { provincie } => self.wand_op_provincie(*provincie, h),
            Opdracht::TikVideowandKaartmodus { modus } => self.wand_kaartmodus(*modus, h),
            Opdracht::TikVideowandPartij { partij } => self.wand_wissel_partij(partij, h),
            Opdracht::TikVideowandHerstelKabinet => self.alleen_provinciale_staten().map(|()| {
                self.videowand.partijen = None;
                self.videowand.sinds = h.volgnummer;
            }),
            Opdracht::ZetVideowandStand { stand } => self.alleen_provinciale_staten().map(|()| {
                self.videowand.stand = *stand;
                self.videowand.sinds = h.volgnummer;
            }),
            Opdracht::StuurPreviewNaarVideowand => self.stuur_preview_naar_wand(h),
            _ => return None,
        };
        Some(uitkomst)
    }

    /// Zoomt in op een Provincie met haar PS-zetelbalk, of (zonder) terug naar heel Nederland.
    fn wand_op_provincie(&mut self, provincie: Option<Onderdeel>, h: &Herkomst) -> Result<(), Weigering> {
        self.alleen_provinciale_staten()?;
        let letter = provincie.map_or_else(nederland, kaart::provinciesleutel);
        if !self.standpunt(&letter).is_some_and(|s| s.wereld == Wereld::Kaart) {
            return Err(Weigering::GeenKaartstandpunt(letter));
        }
        let zetelbalk = provincie.map(|o| self.wand_zetelbalk(o, h)).transpose()?.flatten();
        let w = &mut self.videowand;
        w.stand = Wandstand::Kaart;
        w.standpunt = letter;
        w.zetelbalk = zetelbalk;
        w.sinds = h.volgnummer;
        Ok(())
    }

    /// De Zetelbalk van de hoogste set van een Provincie (zoals de provinciebalk van de Regie),
    /// met de cijfers ingevuld; `None` zonder set.
    fn wand_zetelbalk(&self, provincie: Onderdeel, h: &Herkomst) -> Result<Option<Graphic>, Weigering> {
        let Some(set) = self.cijfers.hoogste_set(provincie) else { return Ok(None) };
        let graphic = Graphic::Zetelbalk {
            restzetel_voetnoot: false,
            kabinetsteller: false,
            set: set.id.clone(),
            grootste: None,
            cijfers: None,
        };
        self.vul_cijfers_in(&graphic, h.tijd_ms).map(Some)
    }

    /// De Provincie die op de wand is opgetild.
    pub fn wand_provincie(&self) -> Option<Onderdeel> {
        self.standpunt(&self.videowand.standpunt).and_then(|s| s.provincie)
    }

    fn wand_kaartmodus(&mut self, modus: Kaartmodus, h: &Herkomst) -> Result<(), Weigering> {
        self.alleen_provinciale_staten()?;
        let mut kaartbeeld = self.videowand.kaartbeeld.clone();
        kaartbeeld.modus = modus;
        if modus.met_partij() {
            let huidig = kaartbeeld.partij.clone().filter(|p| self.cijfers.partij(p).is_some());
            kaartbeeld.partij = huidig.or_else(|| self.grootste_partij(self.wand_provincie()));
        }
        self.controleer_kaartbeeld(Some(&kaartbeeld))?;
        self.videowand.kaartbeeld = kaartbeeld;
        self.videowand.sinds = h.volgnummer;
        Ok(())
    }

    /// De Partij met de meeste Zetels: in de hoogste set van de Provincie, of zonder Provincie
    /// over de hoogste sets van alle Provincies samen (zoals de tablet).
    fn grootste_partij(&self, provincie: Option<Onderdeel>) -> Option<String> {
        let mut zetels: BTreeMap<&str, u32> = BTreeMap::new();
        let provincies = provincie.map_or_else(|| Onderdeel::PROVINCIES.to_vec(), |o| vec![o]);
        for set in provincies.into_iter().filter_map(|o| self.cijfers.hoogste_set(o)) {
            for (p, z) in &set.zetels {
                *zetels.entry(p.as_str()).or_default() += u32::from(*z);
            }
        }
        zetels
            .into_iter()
            .filter(|(p, _)| self.cijfers.partij(p).is_some())
            .max_by(|(pa, a), (pb, b)| a.cmp(b).then(pb.cmp(pa)))
            .map(|(p, _)| p.to_owned())
    }

    /// De Partijen die de wand nu kiest: de eigen keuze, anders het Kabinet.
    pub fn wand_keuze(&self) -> &[String] {
        self.videowand.partijen.as_deref().unwrap_or(&self.kabinet)
    }

    fn wand_sleutel<'a>(&'a self, partij: &'a str) -> &'a str {
        self.coalitiecontext.as_ref().map_or(partij, |c| c.sleutel(partij))
    }

    fn wand_wissel_partij(&mut self, partij: &str, h: &Herkomst) -> Result<(), Weigering> {
        self.alleen_provinciale_staten()?;
        let in_tk = self
            .coalitiecontext
            .as_ref()
            .and_then(|c| c.tweede_kamer.as_ref())
            .is_some_and(|tk| tk.partijen.iter().any(|p| p.sleutel == partij));
        if self.cijfers.partij(partij).is_none() && !in_tk {
            return Err(CijferWeigering::OnbekendePartij(partij.into()).into());
        }
        let sleutel = self.wand_sleutel(partij).to_owned();
        let gekozen = self.wand_keuze();
        let al = gekozen.iter().any(|p| self.wand_sleutel(p) == sleutel);
        let mut nieuw: Vec<String> = gekozen.iter().filter(|p| self.wand_sleutel(p) != sleutel).cloned().collect();
        if !al {
            nieuw.push(partij.into());
        }
        self.videowand.partijen = Some(nieuw);
        self.videowand.sinds = h.volgnummer;
        Ok(())
    }

    /// Zet wat in Preview klaarstaat op de wand: een Meerderheidsgraphic als stand Meerderheid,
    /// en anders het Kaart-Standpunt en Kaartbeeld van het Voorbeeld.
    fn stuur_preview_naar_wand(&mut self, h: &Herkomst) -> Result<(), Weigering> {
        self.alleen_provinciale_staten()?;
        if let Some(Graphic::Coalitie { partijen, .. } | Graphic::Coalitiebalk { partijen, .. }) =
            self.klaar.as_ref().map(|k| &k.graphic)
        {
            self.videowand.partijen = Some(partijen.clone());
            self.videowand.stand = Wandstand::Meerderheid;
            self.videowand.sinds = h.volgnummer;
            return Ok(());
        }
        let is_kaart = |s: &Stand, l: &str| s.standpunt(l).is_some_and(|s| s.wereld == Wereld::Kaart);
        let letter = self
            .camera
            .klaar_standpunt
            .clone()
            .filter(|l| is_kaart(self, l))
            .or_else(|| self.klaar.as_ref().map(|k| k.standpunt().into_owned()).filter(|l| is_kaart(self, l)));
        let kaartbeeld = self.kaartbeeld_voor_voorbeeld();
        let Some(letter) = letter else {
            let kaartbeeld = self.klaar_kaartbeeld.clone().ok_or(Weigering::NietsKlaar)?;
            self.videowand.kaartbeeld = kaartbeeld;
            self.videowand.stand = Wandstand::Kaart;
            self.videowand.sinds = h.volgnummer;
            return Ok(());
        };
        let provincie = self.standpunt(&letter).and_then(|s| s.provincie);
        let eigen = self.klaar.as_ref().map(|k| &k.graphic).filter(|g| {
            matches!(g, Graphic::Zetelbalk { .. }) && provincie.is_some() && g.provincie() == provincie
        });
        let zetelbalk = match (eigen, provincie) {
            (Some(g), _) => Some(g.clone()),
            (None, Some(o)) => self.wand_zetelbalk(o, h)?,
            (None, None) => None,
        };
        let w = &mut self.videowand;
        w.stand = Wandstand::Kaart;
        w.standpunt = letter;
        w.zetelbalk = zetelbalk;
        if let Some(kb) = kaartbeeld {
            w.kaartbeeld = kb;
        }
        w.sinds = h.volgnummer;
        Ok(())
    }

    /// De partijtegels en tellers van Meerderheid op de wand, met de eigen keuze van de wand.
    pub fn videowand_meerderheid(&self) -> Wandmeerderheid {
        let set = self.cijfers.set(crate::doorrekening::DOORREKENING)
            .or_else(|| self.cijfers.hoogste_set(Onderdeel::EersteKamer));
        let tk = self.coalitiecontext.as_ref().and_then(|c| c.tweede_kamer.as_ref());
        let mut info: BTreeMap<&str, (&str, &str)> =
            self.cijfers.partijen.iter().map(|p| (p.sleutel.as_str(), (p.kort.as_str(), p.kleur.as_str()))).collect();
        for p in tk.iter().flat_map(|tk| &tk.partijen) {
            info.insert(p.sleutel.as_str(), (p.kort.as_str(), p.kleur.as_str()));
        }
        let gekozen: Vec<&str> = self.wand_keuze().iter().map(|p| self.wand_sleutel(p)).collect();
        let mut tegels: Vec<Wandtegel> = Vec::new();
        let kamers = [set.map(|s| &s.zetels), tk.map(|tk| &tk.set.zetels)];
        for (kamer, zetels) in kamers.into_iter().enumerate() {
            for (partij, &aantal) in zetels.into_iter().flatten() {
                if aantal == 0 {
                    continue;
                }
                let sleutel = self.wand_sleutel(partij);
                let Some(&(kort, kleur)) = info.get(sleutel).or_else(|| info.get(partij.as_str())) else { continue };
                let i = match tegels.iter().position(|t| t.sleutel == sleutel) {
                    Some(i) => i,
                    None => {
                        tegels.push(Wandtegel {
                            sleutel: sleutel.into(),
                            kort: kort.into(),
                            kleur: kleur.into(),
                            ek: 0,
                            tk: 0,
                            gekozen: gekozen.contains(&sleutel),
                        });
                        tegels.len() - 1
                    }
                };
                let t = &mut tegels[i];
                if kamer == 0 { t.ek += u32::from(aantal) } else { t.tk += u32::from(aantal) }
            }
        }
        tegels.sort_by(|a, b| b.ek.cmp(&a.ek).then(b.tk.cmp(&a.tk)).then_with(|| a.kort.cmp(&b.kort)));
        let totaal = set.and_then(|s| self.cijfers.zetelaantal_van_set(s))
            .unwrap_or_else(|| self.cijfers.zetelaantal(Onderdeel::EersteKamer));
        Wandmeerderheid {
            set: set.map(|s| s.id.clone()),
            ek: Kamerteller {
                naam: "Eerste Kamer".into(),
                zetels: tegels.iter().filter(|t| t.gekozen).map(|t| t.ek).sum(),
                totaal: u32::from(totaal),
                drempel: u32::from(totaal / 2 + 1),
                verschil: None,
            },
            tk: self.coalitiecontext.as_ref()
                .and_then(|c| Kamerteller::zittende_tweede_kamer(c, self.wand_keuze())),
            tegels,
        }
    }
}

//! De lagen van Voorbeeld en Ether (ADR 0005): camera, Stoelbeeld, Kaartbeeld, Graphic en AR-beeld.
//!
//! De [`Stand`] bewaart elke laag in losse velden, want zo reizen ze over de draad. Alleen deze module
//! weet welke velden samen één laag zijn. Een Opdracht zet een laag klaar, zet haar live of haalt haar
//! weg, en altijd in haar geheel: nooit nieuwe stoelkleuren naast een oud Stoelbeeld.
//!
//! Een laag erbij begint hier, in [`LosseLagen`] en [`Etherlagen`]. Lezen, wissen, vergelijken,
//! bewaren en overnemen pakken die uit zonder `..`, dus de compiler wijst elke plek aan die mee moet.
//!
//! De camera van de Ether staat altijd ergens. Die telt daarom niet mee voor "is er iets live", en
//! alleen `kies_standpunt` stuurt hem.

use crate::ar::Arbeeld;
use crate::camera::{self, OvergangSoort};
use crate::kaart::Wereld;
use crate::sjabloon::{Kleurovergang, Overgangsvorm};
use crate::{
    GraphicInBeeld, Herkomst, Kaartbeeld, KlaargezetteGraphic, Kleur, OPBOUW_OVERSLAAN_MS, Stand, Stoelbeeld, Stoelbron, Weigering,
};

/// Alles wat in het Voorbeeld klaarstaat.
#[derive(Clone, Default)]
pub(crate) struct Voorbeeldlagen {
    pub graphic: Option<KlaargezetteGraphic>,
    pub los: LosseLagen,
}

/// De klaargezette lagen naast de Graphic. Toon verbruikt ze; de Graphic blijft klaarstaan.
#[derive(Clone, Default, PartialEq)]
pub(crate) struct LosseLagen {
    pub stoelen: Option<KlareStoelen>,
    pub kaartbeeld: Option<Kaartbeeld>,
    pub ar: Option<Arbeeld>,
    pub standpunt: Option<String>,
}

/// Een Stoelbeeld met zijn uitgerekende kleuren.
#[derive(Clone, PartialEq)]
pub(crate) struct KlareStoelen {
    beeld: Stoelbeeld,
    kleuren: Vec<Kleur>,
}

impl KlareStoelen {
    pub fn van(beeld: Stoelbeeld, stand: &Stand) -> Result<Self, Weigering> {
        let kleuren = beeld.bereken_kleuren(stand)?;
        Ok(KlareStoelen { beeld, kleuren })
    }
}

/// Waaraan een Take ziet dat het Voorbeeld intussen veranderde. De Graphic heeft al een eigen
/// versie voor Bijwerken.
#[derive(PartialEq)]
pub(crate) struct Voorbeeldstempel {
    graphic: Option<u64>,
    los: LosseLagen,
    overgang: Option<OvergangSoort>,
    overvloei_ms: u16,
}

/// Alles wat in de Ether staat, op de camera na.
struct Etherlagen {
    graphic: Option<GraphicInBeeld>,
    stoelen: Stoelen,
    kaartbeeld: Option<Kaartbeeld>,
    ar: Option<Arbeeld>,
}

impl Etherlagen {
    fn is_leeg(&self) -> bool {
        let Etherlagen { graphic, stoelen, kaartbeeld, ar } = self;
        graphic.is_none() && stoelen.is_leeg() && kaartbeeld.is_none() && ar.is_none()
    }
}

/// De Stoelen in de Ether.
struct Stoelen {
    kleuren: Vec<Kleur>,
    overgang: Kleurovergang,
    /// Alleen als een los Stoelbeeld de Stoelen kleurt, en niet een Graphic.
    beeld: Option<Stoelbeeld>,
    kleurkracht: Option<u8>,
}

impl Stoelen {
    /// Kleuren die niet uit een los Stoelbeeld komen. Zonder kleuren heeft elke Stoel zijn eigen leer.
    fn zonder_stoelbeeld(kleuren: Vec<Kleur>, overgang: Kleurovergang) -> Self {
        Stoelen { kleuren, overgang, beeld: None, kleurkracht: None }
    }

    fn is_leeg(&self) -> bool {
        self.kleuren.is_empty() && self.beeld.is_none()
    }
}

/// Het Voorbeeld.
impl Stand {
    pub(crate) fn voorbeeldlagen(&self) -> Voorbeeldlagen {
        Voorbeeldlagen { graphic: self.klaar.clone(), los: self.losse_lagen() }
    }

    /// Zet dit klaar in plaats van alles wat er klaarstond, en stopt wat het Voorbeeld afspeelt.
    pub(crate) fn zet_voorbeeldlagen(&mut self, lagen: Voorbeeldlagen) {
        let Voorbeeldlagen { graphic, los } = lagen;
        self.klaar = graphic;
        self.zet_losse_lagen(los);
        self.camera.proef = None;
    }

    pub(crate) fn wis_klaar(&mut self) {
        self.zet_voorbeeldlagen(Voorbeeldlagen::default());
    }

    pub(crate) fn zet_stoelen_klaar(&mut self, stoelen: Option<KlareStoelen>) {
        self.zet_losse_lagen(LosseLagen { stoelen, ..self.losse_lagen() });
    }

    pub(crate) fn zet_kaart_klaar(&mut self, kaartbeeld: Option<Kaartbeeld>) {
        self.zet_losse_lagen(LosseLagen { kaartbeeld, ..self.losse_lagen() });
    }

    pub(crate) fn zet_camera_klaar(&mut self, standpunt: Option<String>) {
        self.zet_losse_lagen(LosseLagen { standpunt, ..self.losse_lagen() });
    }

    fn losse_lagen(&self) -> LosseLagen {
        LosseLagen {
            stoelen: self.klaar_stoelbeeld.clone()
                .map(|beeld| KlareStoelen { beeld, kleuren: self.klaar_stoelkleuren.clone() }),
            kaartbeeld: self.klaar_kaartbeeld.clone(),
            ar: self.klaar_ar.clone(),
            standpunt: self.camera.klaar_standpunt.clone(),
        }
    }

    fn zet_losse_lagen(&mut self, lagen: LosseLagen) {
        let LosseLagen { stoelen, kaartbeeld, ar, standpunt } = lagen;
        (self.klaar_stoelbeeld, self.klaar_stoelkleuren) = match stoelen {
            Some(KlareStoelen { beeld, kleuren }) => (Some(beeld), kleuren),
            None => (None, Vec::new()),
        };
        self.klaar_kaartbeeld = kaartbeeld;
        if ar != self.klaar_ar || standpunt != self.camera.klaar_standpunt {
            self.avond.klaar = None;
        }
        self.klaar_ar = ar;
        self.camera.klaar_standpunt = standpunt;
    }

    pub(crate) fn voorbeeldstempel(&self) -> Voorbeeldstempel {
        Voorbeeldstempel {
            graphic: self.klaar.as_ref().map(|k| k.versie),
            los: self.losse_lagen(),
            overgang: self.camera.overgang,
            overvloei_ms: self.camera.overvloei_ms,
        }
    }

    fn losse_lagen_klaar(&self) -> bool {
        self.losse_lagen() != LosseLagen::default()
    }

    pub fn heeft_voorbeeld(&self) -> bool {
        self.klaar.is_some() || self.losse_lagen_klaar()
    }

    pub fn kan_tonen(&self) -> bool {
        self.losse_lagen_klaar() || self.graphic_verandert()
    }

    fn graphic_verandert(&self) -> bool {
        self.klaar.is_some() && !self.staat_klaar_in_beeld()
    }
}

/// De Ether.
impl Stand {
    /// Neemt alles over wat in het Voorbeeld klaarstaat, met de gekozen overgang. Een laag die niet
    /// klaarstaat, loopt door. Bij een weigering verandert er niets.
    pub(crate) fn neem_voorbeeld_over(&mut self, h: &Herkomst) -> Result<(), Weigering> {
        if !self.kan_tonen() {
            return Err(Weigering::AlInBeeld);
        }
        let mut los = self.losse_lagen();
        if let Some(stoelen) = &mut los.stoelen
            && stoelen.kleuren.is_empty()
        {
            *stoelen = KlareStoelen::van(stoelen.beeld.clone(), self)?;
        }
        let overgang = self.camera.overgang;
        let knip = matches!(overgang, Some(OvergangSoort::Knippen | OvergangSoort::Overvloeien));
        let fade = matches!(overgang, Some(OvergangSoort::Overvloeien));
        // op dezelfde studiocamera wisselt alleen wat er staat: het beeld gaat dan niet via donker
        let naar = los.standpunt.clone().or(self.klaar.as_ref().map(|k| k.standpunt().into_owned()));
        let blijft = self.wereld_van(&self.camera.standpunt) == Wereld::Studio
            && naar.is_none_or(|l| l == self.camera.standpunt || l == camera::BLIJF);
        if fade && !blijft {
            self.camera.overvloei_sinds = h.volgnummer;
            self.camera.overvloei_nu_ms = None;
            self.camera.sprong = false;
        }
        let graphic = self.klaar.as_ref().filter(|_| self.graphic_verandert())
            .map(|k| self.in_beeld(k.id, k.versie, &k.graphic, &k.standpunt, h));
        if let Some(ether) = &graphic {
            self.presets.iter_mut().for_each(|p| p.getoond(ether));
        }
        self.zet_live(graphic, los, knip, h);
        // pas nu: de camera kijkt onderweg of er een AR-beeld klaarstaat
        self.zet_losse_lagen(LosseLagen::default());
        Ok(())
    }

    /// Zet een Graphic in de Ether, als wissel: de camera gaat naar haar Standpunt (behalve als
    /// de camera blijft staan) en de Stoelen krijgen haar kleuren.
    pub(crate) fn zet_in_ether(&mut self, ether: GraphicInBeeld, h: &Herkomst) {
        self.zet_live(Some(ether), LosseLagen::default(), false, h);
    }

    /// Een losse laag gaat voor wat de Graphic zelf meebrengt.
    fn zet_live(&mut self, graphic: Option<GraphicInBeeld>, los: LosseLagen, knip: bool, h: &Herkomst) {
        let LosseLagen { stoelen, kaartbeeld, ar, standpunt } = los;
        let met_graphic = graphic.is_some();
        if let Some(ether) = graphic {
            // een Graphic die de Kaart kleurt (Partij uitgelicht op een Provincie), zoals de Stoelen
            if kaartbeeld.is_none() && let Some(kb) = ether.kaartbeeld() {
                self.ether_kaartbeeld = Some(kb);
            }
            if standpunt.is_none() {
                self.stuur_camera(&ether.standpunt(), knip, h);
            }
            if stoelen.is_none() && let Some(kleuren) = ether.stoelkleuren_in(&self.zaalprofiel) {
                self.zet_stoelen(Stoelen::zonder_stoelbeeld(kleuren, ether.kleurovergang()));
            }
            if let Some(id) = ether.graphic.stemming() {
                self.stemmingen.in_ether(id, ether.sinds_ms);
            }
            self.ether = Some(ether);
        }
        if let Some(stoelen) = stoelen {
            self.zet_stoelbeeld_live(stoelen);
        }
        if let Some(kb) = kaartbeeld {
            self.ether_kaartbeeld = Some(kb);
        }
        if let Some(letter) = standpunt {
            self.stuur_camera(&letter, knip, h);
        }
        if let Some(ar) = ar {
            // een AR-beeld komt in plaats van de Graphic, tenzij die er net bij kwam
            if !met_graphic {
                self.ether = None;
            }
            self.avond.ether = self.avond.klaar.take().filter(|v| v.ar == ar);
            self.ether_ar = (ar != Arbeeld::Leeg).then_some(ar);
        }
    }

    fn stuur_camera(&mut self, letter: &str, knip: bool, h: &Herkomst) {
        if letter != camera::BLIJF {
            self.kies_standpunt(letter, knip, h);
        }
    }

    pub(crate) fn zet_stoelbeeld_live(&mut self, stoelen: KlareStoelen) {
        let KlareStoelen { beeld, kleuren } = stoelen;
        self.zet_stoelen(Stoelen {
            kleuren,
            overgang: beeld.overgang.unwrap_or_else(|| self.stijl_van_ether().kleurovergang),
            kleurkracht: beeld.kleurkracht,
            beeld: (!matches!(beeld.bron, Stoelbron::Uit)).then_some(beeld),
        });
    }

    /// Losse kleuren in plaats van wat de Stoelen kleurde, met de Kleurovergang van de Stijl.
    pub(crate) fn zet_stoelkleuren_live(&mut self, kleuren: Vec<Kleur>) {
        let overgang = self.stijl_van_ether().kleurovergang;
        self.zet_stoelen(Stoelen::zonder_stoelbeeld(kleuren, overgang));
    }

    pub(crate) fn zet_kaart_live(&mut self, kaartbeeld: Option<Kaartbeeld>) {
        self.ether_kaartbeeld = kaartbeeld;
    }

    /// Kleurt de Stoelen opnieuw uit de Graphic in de Ether, nadat die nieuwe gegevens kreeg. Een los
    /// Stoelbeeld dat live is, loopt door.
    pub(crate) fn werk_stoelen_bij(&mut self) {
        let Some(ether) = self.ether.as_ref().filter(|_| self.ether_stoelbeeld.is_none()) else { return };
        if let Some(kleuren) = ether.stoelkleuren_in(&self.zaalprofiel) {
            let overgang = ether.kleurovergang().bij_bijwerken();
            self.zet_stoelen(Stoelen::zonder_stoelbeeld(kleuren, overgang));
        }
    }

    fn stoelen(&self) -> Stoelen {
        Stoelen {
            kleuren: self.stoelkleuren.clone(),
            overgang: self.kleurovergang,
            beeld: self.ether_stoelbeeld.clone(),
            kleurkracht: self.ether_kleurkracht,
        }
    }

    fn zet_stoelen(&mut self, stoelen: Stoelen) {
        let Stoelen { kleuren, overgang, beeld, kleurkracht } = stoelen;
        self.stoelkleuren = kleuren;
        self.kleurovergang = overgang;
        self.ether_stoelbeeld = beeld;
        self.ether_kleurkracht = kleurkracht;
    }

    /// Haalt de Graphic en het AR-beeld weg. `false`: er stond niets.
    pub(crate) fn uit_beeld(&mut self) -> bool {
        let (graphic, ar) = (self.ether.take(), self.ether_ar.take());
        graphic.is_some() || ar.is_some()
    }

    /// Geeft de Stoelen hun eigen leer terug. `false`: dat hadden ze al.
    pub(crate) fn kleur_uit(&mut self) -> bool {
        let gekleurd = !self.stoelen().is_leeg();
        if gekleurd {
            self.zet_stoelkleuren_live(Vec::new());
        }
        gekleurd
    }

    /// Kleurt de rest van een lopende Opbouw meteen. `false`: er loopt er geen.
    pub(crate) fn sla_opbouw_over(&mut self) -> bool {
        let stoelen = self.stoelen();
        let loopt = stoelen.overgang.vorm == Overgangsvorm::Opbouw && !stoelen.kleuren.is_empty();
        if loopt {
            let overgang = Kleurovergang { duur_ms: OPBOUW_OVERSLAAN_MS, ..Kleurovergang::standaard(Overgangsvorm::Vervagen) };
            self.zet_stoelen(Stoelen { overgang, ..stoelen });
        }
        loopt
    }

    /// Haalt alle lagen weg. De camera blijft staan.
    pub(crate) fn wis_ether(&mut self) {
        self.zet_etherlagen(Etherlagen {
            graphic: None,
            stoelen: Stoelen::zonder_stoelbeeld(Vec::new(), self.stijl.kleurovergang),
            kaartbeeld: None,
            ar: None,
        });
    }

    /// Of er niets in de Ether staat: geen Graphic, geen Stoelbeeld, geen Kaartbeeld en geen AR-beeld.
    pub fn ether_is_leeg(&self) -> bool {
        self.etherlagen().is_leeg()
    }

    fn etherlagen(&self) -> Etherlagen {
        Etherlagen {
            graphic: self.ether.clone(),
            stoelen: self.stoelen(),
            kaartbeeld: self.ether_kaartbeeld.clone(),
            ar: self.ether_ar.clone(),
        }
    }

    fn zet_etherlagen(&mut self, lagen: Etherlagen) {
        let Etherlagen { graphic, stoelen, kaartbeeld, ar } = lagen;
        self.ether = graphic;
        self.zet_stoelen(stoelen);
        self.ether_kaartbeeld = kaartbeeld;
        self.ether_ar = ar;
    }
}

/// Voorbeeld en Ether samen.
impl Stand {
    /// Bij een andere Zaal: stoelkleuren passen alleen op de Stoelen waarvoor ze berekend zijn.
    pub(crate) fn wis_stoelen(&mut self) {
        self.zet_stoelen_klaar(None);
        self.zet_stoelkleuren_live(Vec::new());
    }

    /// Zonder studio is er geen AR-paneel.
    pub(crate) fn wis_ar(&mut self) {
        self.zet_losse_lagen(LosseLagen { ar: None, ..self.losse_lagen() });
        self.ether_ar = None;
        self.zetellijn_volledig = false;
    }
}

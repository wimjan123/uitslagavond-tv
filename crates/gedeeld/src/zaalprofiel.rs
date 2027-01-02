//! Het contract tussen het zaalmodel, de server en de Renderer (ADR 0006).

use std::{
    collections::{BTreeMap, HashSet},
    fs, io,
    path::Path,
    sync::{Arc, LazyLock},
};

use serde::{Deserialize, Serialize};

use crate::{
    Kleur, Stoel,
    camera::{BOVEN_HET_PANEEL, Standpunt},
    camerarit::Camerarit,
    sjabloon::GRIJS,
};

pub const BESTANDSNAAM: &str = "zaal.json";

pub static STANDAARD: LazyLock<Arc<Zaalprofiel>> = LazyLock::new(|| {
    let json = include_str!("../../../zaal/tweede-kamer.json");
    Arc::new(Zaalprofiel::uit_json(json).expect("meegeleverd zaalprofiel"))
});

pub fn standaard() -> Arc<Zaalprofiel> {
    Arc::clone(&STANDAARD)
}

/// Synthetische zaal voor repetitie en beeldproeven zonder het 3D-model.
pub fn eerste_kamer_proef() -> Arc<Zaalprofiel> {
    static PROFIEL: LazyLock<Arc<Zaalprofiel>> = LazyLock::new(|| {
        let json = include_str!("../../../zaal/eerste-kamer-proef.json");
        Arc::new(Zaalprofiel::uit_json(json).expect("meegeleverd proefprofiel Eerste Kamer"))
    });
    Arc::clone(&PROFIEL)
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Zaalprofiel {
    pub versie: u8,
    pub naam: String,
    pub stoelaantal: usize,
    pub meerderheid: u32,
    pub stoelen: Vec<Stoelplek>,
    pub stoelvolgorde: Vec<usize>,
    pub materialen: Materialen,
    pub kleurkracht_dimfactor: f32,
    pub schil: Schil,
    pub vliegruimte: Vliegruimte,
    pub standpunten: Vec<Standpunt>,
    pub cameraritten: Vec<Camerarit>,
    /// Optionele banen voor gerichte camerabewegingen bij een Graphic.
    #[serde(default)]
    pub camerabewegingen: BTreeMap<String, Vec<Camerasegment>>,
    /// Plek op de grond vanwaar een camera zich op een Partij richt.
    pub aanschuif_vanaf: Option<[f32; 2]>,
    pub aanschuif_voor_z: Option<f32>,
    #[serde(default)]
    pub meerderheidslijn: Vec<[f32; 3]>,
    pub meerderheidsgetal: Option<[f32; 3]>,
    pub vloertreden: Option<Vloertreden>,
    pub titellicht: Option<Titellicht>,
    pub sleutellicht: Option<Sleutellicht>,
    pub stoelhoogte: Option<f32>,
    pub stoelvoet_voor: Option<f32>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Titellicht {
    pub spot: [f32; 3],
    pub doel: [f32; 3],
    pub vloerplek: [f32; 3],
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sleutellicht {
    pub voor_z: f32,
    pub straal: f32,
    pub plafond_y: f32,
    /// [z-grens, plafondhoogte] bij een verlaagd plafond voor in de zaal.
    pub laag_voor: Option<[f32; 2]>,
    /// [afstand, plafondhoogte] bij een verlaagd plafond achter in de zaal.
    pub laag_achter: Option<[f32; 2]>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Vloertreden {
    pub vanaf: f32,
    pub diepte: f32,
    pub hoogte: f32,
    pub aantal: u8,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Camerasegment {
    /// Voortgang van de hele baan aan het einde van dit segment, tussen 0 en 1.
    pub tot: f32,
    pub zacht: [f32; 2],
    pub begin: Cameraopstelling,
    pub einde: Cameraopstelling,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "soort", rename_all = "snake_case")]
pub enum Cameraopstelling {
    Standpunt {
        letter: String,
    },
    Stand {
        positie: [f32; 3],
        draai: f32,
        helling: f32,
        beeldhoek: f32,
    },
    Richting {
        positie: [f32; 3],
        doel: [f32; 3],
        beeldhoek: f32,
        /// Verschil in positie, doel en beeldhoek bij een volle coalitie.
        variatie: Option<([f32; 3], [f32; 3], f32)>,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Stoelplek {
    pub stoel: Stoel,
    /// Midden bovenaan de rugleuning, in meters in de assen van glTF.
    pub positie: [f32; 3],
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Materialen {
    pub basiskleur: Kleur,
    pub opbouwkleur: Option<Kleur>,
    pub bekleding: Vec<String>,
    pub bies: Option<String>,
    pub naad: Option<String>,
    pub ruwheid: f32,
    pub glans: f32,
    #[serde(default)]
    pub stoel_gebakken: Vec<String>,
    #[serde(default)]
    pub afwerking: BTreeMap<String, Afwerking>,
    #[serde(default)]
    pub tinten: BTreeMap<String, Tint>,
    #[serde(default)]
    pub desaturatie: BTreeMap<String, f32>,
    #[serde(default)]
    pub verborgen: Vec<String>,
    #[serde(default)]
    pub emissie: BTreeMap<String, [f32; 3]>,
    #[serde(default)]
    pub emissiefactor: BTreeMap<String, f32>,
    pub stoelwapen: Option<String>,
    pub neutrale_bekleding: Option<f32>,
}

impl Materialen {
    pub fn afwerking(&self, naam: &str) -> Option<&Afwerking> {
        self.afwerking.get(naam).or_else(|| {
            self.afwerking
                .iter()
                .filter_map(|(sleutel, waarde)| Some((sleutel.strip_suffix('*')?, waarde)))
                .filter(|(voorvoegsel, _)| naam.starts_with(voorvoegsel))
                .max_by_key(|(voorvoegsel, _)| voorvoegsel.len())
                .map(|(_, waarde)| waarde)
        })
    }

    pub fn is_bekleding(&self, naam: &str) -> bool {
        self.bekleding.iter().any(|materiaal| materiaal == naam)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Tint {
    pub kleur: Kleur,
    /// Zonder factor blijft de oorspronkelijke helderheid behouden.
    pub factor: Option<f32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Afwerking {
    pub verzadiging: f32,
    pub kleur: [f32; 3],
    pub ruwheid: Option<f32>,
    pub glans: Option<f32>,
    pub contrast: f32,
    pub fijner: f32,
    pub relief: f32,
    pub metaal: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lak: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vezels: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub opaalglas: Option<bool>,
    /// Kies per exemplaar een ander deel van dezelfde fineerscan.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nerfvariatie: Option<f32>,
}

impl Default for Afwerking {
    fn default() -> Self {
        Self {
            verzadiging: 1.0,
            kleur: [1.0; 3],
            ruwheid: None,
            glans: None,
            contrast: 1.0,
            fijner: 1.0,
            relief: 1.0,
            metaal: None,
            lak: None,
            vezels: None,
            opaalglas: None,
            nerfvariatie: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Schil {
    pub plafond_y: f32,
    pub voor_z: f32,
    pub studioverloop: Option<[f32; 2]>,
    pub studio_stil_y: Option<f32>,
    #[serde(default)]
    pub naamvoorvoegsels: Vec<String>,
}

impl Schil {
    pub fn bevat(&self, [_, y, z]: [f32; 3]) -> bool {
        y >= self.plafond_y || z >= self.voor_z
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Achterwand {
    Rond,
    Recht,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Vliegruimte {
    pub achterwand: Achterwand,
    /// Straal van de wand bij `rond`, diepte achter z=0 bij `recht`.
    pub straal: f32,
    pub voor_halve_breedte: f32,
    pub voor_diepte: f32,
    /// [Afstand tot het midden bij rond, diepte bij recht. Hoogte boven de vloer.]
    pub vloer_rond: Vec<[f32; 2]>,
    pub vloer_voor: f32,
    pub plafond: f32,
    pub vloer_overgang: f32,
    pub studio: Studio,
    pub route_midden: [f32; 3],
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Studio {
    pub helling_van: f32,
    pub hoogte: f32,
    pub diepte: f32,
    pub vloer: f32,
}

impl Zaalprofiel {
    pub fn uit_json(json: &str) -> io::Result<Self> {
        let profiel: Self = serde_json::from_str(json).map_err(io::Error::other)?;
        profiel
            .valideer()
            .map_err(|tekst| io::Error::new(io::ErrorKind::InvalidData, tekst))?;
        Ok(profiel)
    }

    /// Oude zaalpakketten zonder profiel gebruiken de meegeleverde standaard.
    pub fn laad(map: &Path) -> io::Result<Arc<Self>> {
        let pad = map.join(BESTANDSNAAM);
        let resultaat = match fs::read_to_string(&pad) {
            Ok(json) => Self::uit_json(&json).map(Arc::new),
            Err(fout) if fout.kind() == io::ErrorKind::NotFound && map.is_dir() => Ok(standaard()),
            Err(fout) => Err(fout),
        };
        resultaat.map_err(|fout| io::Error::new(fout.kind(), format!("{}: {fout}", pad.display())))
    }

    fn valideer(&self) -> Result<(), &'static str> {
        if self.versie != 1 {
            return Err("onbekende versie van het zaalprofiel");
        }
        let n = self.stoelaantal;
        if !(1..=usize::from(u16::MAX)).contains(&n) || self.stoelen.len() != n {
            return Err("stoelaantal moet overeenkomen met de lijst stoelen");
        }
        if !(1..=n).contains(&(self.meerderheid as usize)) {
            return Err("meerderheid valt buiten het stoelaantal");
        }
        let stoelen: HashSet<_> = self.stoelen.iter().map(|s| s.stoel).collect();
        if stoelen.len() != n
            || stoelen
                .iter()
                .any(|s| s.vak == 0 || s.rij == 0 || s.nummer == 0)
        {
            return Err("elke stoel heeft een uniek positief vak-, rij- en stoelnummer nodig");
        }
        let volgorde: HashSet<_> = self.stoelvolgorde.iter().copied().collect();
        if self.stoelvolgorde.len() != n || volgorde.len() != n || volgorde.iter().any(|&i| i >= n)
        {
            return Err("stoelvolgorde moet elke stoelindex precies eenmaal bevatten");
        }
        if self.materialen.bekleding.is_empty()
            || !(0.0 < self.kleurkracht_dimfactor && self.kleurkracht_dimfactor <= 1.0)
        {
            return Err("bekleding ontbreekt of de dimfactor ligt buiten (0, 1]");
        }
        if self.meerderheidslijn.len() == 1 {
            return Err("een meerderheidslijn heeft minstens twee punten");
        }
        let r = &self.vliegruimte;
        if r.straal <= 0.0
            || r.voor_halve_breedte <= 0.0
            || r.voor_diepte <= 0.0
            || r.vloer_overgang <= 0.0
            || r.vloer_rond.is_empty()
            || r.vloer_rond.windows(2).any(|p| p[0][0] >= p[1][0])
            || r.studio.helling_van >= r.voor_diepte
            || r.studio.diepte < r.voor_diepte
            || r.studio.hoogte < r.plafond
            || r.studio.vloer >= r.studio.hoogte
        {
            return Err("ongeldige maten in vliegruimte");
        }
        if self
            .vloertreden
            .as_ref()
            .is_some_and(|t| t.diepte <= 0.0 || t.hoogte < 0.0)
        {
            return Err("ongeldige maten in vloertreden");
        }
        if self.schil.studioverloop.is_some_and(|[a, b]| a >= b) {
            return Err("studioverloop moet oplopen in hoogte");
        }
        for baan in self.camerabewegingen.values() {
            if baan.last().is_none_or(|s| s.tot != 1.0) {
                return Err("een camerabeweging moet eindigen op voortgang 1");
            }
            let mut begin = 0.0;
            for segment in baan {
                if segment.tot <= begin || segment.zacht.iter().any(|s| !(0.0..=1.0).contains(s)) {
                    return Err("ongeldige voortgang of versnelling in camerabeweging");
                }
                for opstelling in [&segment.begin, &segment.einde] {
                    if let Cameraopstelling::Standpunt { letter } = opstelling
                        && self.standpunt(letter).is_none()
                    {
                        return Err("onbekend Standpunt in camerabeweging");
                    }
                }
                begin = segment.tot;
            }
        }
        let standpunten = ["A", "S", "D", "F", "G", "H", BOVEN_HET_PANEEL];
        if self.standpunten.len() != standpunten.len()
            || standpunten.iter().any(|letter| {
                !self
                    .standpunten
                    .iter()
                    .any(|s| s.vast && &s.letter == letter)
            })
        {
            return Err("verwacht vaste standpunten A S D F G H en boven-het-paneel");
        }
        let toetsen = crate::vaste_ritten::VASTE_TOETSEN;
        if self.cameraritten.len() != toetsen.len()
            || toetsen.iter().any(|letter| {
                !self
                    .cameraritten
                    .iter()
                    .any(|r| r.vast && &r.letter == letter && r.opname.len() >= 2)
            })
        {
            return Err("verwacht vaste cameraritten Q W E T Y U met een opname");
        }
        Ok(())
    }

    pub fn index(&self, stoel: Stoel) -> Option<usize> {
        self.stoelen.iter().position(|plek| plek.stoel == stoel)
    }

    pub fn standpunt(&self, letter: &str) -> Option<&Standpunt> {
        self.standpunten.iter().find(|s| s.letter == letter)
    }

    pub fn camerarit(&self, letter: &str) -> Option<&Camerarit> {
        self.cameraritten.iter().find(|r| r.letter == letter)
    }

    pub fn verdeel(&self, delen: impl IntoIterator<Item = (Kleur, u32)>) -> Vec<Kleur> {
        let mut kleuren = vec![GRIJS; self.stoelaantal];
        let mut stoelen = self.stoelvolgorde.iter();
        for (kleur, zetels) in delen {
            for &i in stoelen.by_ref().take(zetels as usize) {
                kleuren[i] = kleur;
            }
        }
        kleuren
    }

    pub fn omgevingslicht(&self, gekleurd: bool, kracht: f32) -> f32 {
        if gekleurd {
            self.kleurkracht_dimfactor.powf(kracht)
        } else {
            1.0
        }
    }
}

#[cfg(test)]
pub fn afwijkend() -> Arc<Zaalprofiel> {
    Arc::new(Zaalprofiel::uit_json(include_str!("../../../zaal/tests/afwijkend.json")).unwrap())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Herkomst, Opdracht, Stand, Stoelbeeld, Stoelbron};

    #[test]
    fn profiel_volgt_stoelvolgorde_en_meerderheid_bij_opdrachten() {
        let mut stand = Stand::default();
        stand.gebruik_zaalprofiel(afwijkend());
        let h = Herkomst {
            door: "test",
            volgnummer: 1,
            tijd_ms: 0,
        };
        let invoer = serde_json::from_str(
            r##"{
            "partijen": [
                {"sleutel":"a","naam":"A","kort":"A","kleur":"#d4202c"},
                {"sleutel":"b","naam":"B","kort":"B","kleur":"#00ae41"}
            ],
            "sets":[{"id":"s","label":"Proef","soort":"uitslag","zetels":{"a":37,"b":38}}]
        }"##,
        )
        .unwrap();
        stand
            .voer_uit(
                &Opdracht::LeesInvoer {
                    bestand: "s.json".into(),
                    ontvangen: "nu".into(),
                    invoer,
                },
                &h,
            )
            .unwrap();
        let coalitie = Stoelbeeld {
            bron: Stoelbron::Coalitie {
                set: "s".into(),
                partijen: vec!["a".into()],
            },
            overgang: None,
            kleurkracht: None,
            label: None,
        };
        let kleuren = coalitie.bereken_kleuren(&stand).unwrap();
        assert_eq!(kleuren.len(), 75);
        assert_eq!(kleuren[0..38], [GRIJS; 38]);
        assert_eq!(kleuren[38..], ["#d4202c".parse().unwrap(); 37]);
        let set = stand.cijfers.set("s").unwrap();
        assert_eq!(
            crate::coalitie::Telling::van_voor(set, &["a".into()], stand.zaalprofiel.meerderheid)
                .regel(),
            "1 tekort voor 38"
        );
        assert!(
            stand
                .cijfers
                .laatste_invoer
                .as_ref()
                .unwrap()
                .waarschuwingen
                .is_empty()
        );
    }

    #[test]
    fn ongeldige_stoelvolgorde_weigert_het_profiel() {
        let mut profiel = afwijkend().as_ref().clone();
        profiel.stoelvolgorde[0] = profiel.stoelvolgorde[1];
        let json = serde_json::to_string(&profiel).unwrap();
        assert!(
            Zaalprofiel::uit_json(&json)
                .unwrap_err()
                .to_string()
                .contains("stoelvolgorde")
        );
    }
}

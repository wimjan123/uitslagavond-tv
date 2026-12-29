//! Waar een camera heen gaat. Een doel reist als sleutel (`letter`) in de JSON, in Presets en in de
//! adressen van de Stream Deck: "A", "R1", "boven-het-paneel" of "partij-boog". Alleen deze module
//! leest die tekst. [`Stand::cameradoel`] maakt er een [`Cameradoel`] van, en wie iets wil weten
//! vraagt het daaraan: past hij, hoe heet hij, in welke wereld en waar begint hij.
//!
//! Een beweging naar een Partij of een Stoel heeft twee vormen: de keuze ("partij-boog") en ingevuld
//! met waar die Partij zit ("partij-boog-40-65"). Alleen de ingevulde vorm is een plek waar de camera
//! heen kan. [`Graphic::standpunt_bij`] vult in, en [`Stand::doel_voor_ether`],
//! [`Stand::doel_voor_voorbeeld`], [`Stand::doel_zonder_klaar`] en [`Stand::doel_om_te_proberen`]
//! kiezen bij welke Graphic.
//!
//! Een nieuwe soort beweging begint hier, in [`Gericht`]. De tabel in
//! `tests/integratie/cameradoel.rs` legt van elke soort vast wat eruit komt.

use std::borrow::Cow;

use crate::camera::{
    BLIJF, BOVEN_HET_PANEEL, CameraOvergang, CameraProfiel, Camerastand, Coalitiebeweging, NaAankomst, Paneelbeweging,
    Partijbeweging, Standpunt, Stoelbeweging, Zaalbeweging, aanschuif_overgang,
};
use crate::camerarit::{Camerarit, Ritbaan};
use crate::kaart::Wereld;
use crate::onderdeel::Onderdeel;
use crate::sjabloon::{Kleurovergang, Opbouwwijze, Overgangsvorm};
use crate::{Graphic, Kleur, Stand, Stoel, Weigering};

/// Een camerasleutel die in deze Stand en deze Zaal bestaat.
#[derive(Clone, Copy)]
pub struct Cameradoel<'a> {
    stand: &'a Stand,
    soort: Soort<'a>,
}

#[derive(Clone, Copy)]
enum Soort<'a> {
    /// De camera blijft waar die van de Ether is.
    Blijf,
    Standpunt(&'a Standpunt),
    Rit(&'a Camerarit),
    Gericht(&'a str, Gericht),
}

/// Een beweging die de software uitrekent uit de Zaal en de uitslag.
#[derive(Clone, Copy, PartialEq)]
enum Gericht {
    /// Met de eerste en laatste plaats van het blok, van links naar rechts.
    Partij(Partijbeweging, Option<(usize, usize)>),
    Stoel(Stoelbeweging, Option<Stoel>),
    Zaal(Zaalbeweging),
    Coalitie(Coalitiebeweging),
    Paneel(Paneelbeweging),
}

/// Wat de camera bij een doel doet: genoeg voor de server om de baan te rijden (ADR 0002).
pub enum Bestemming {
    Standpunt(Standpunt),
    Rit(Camerarit),
    /// `direct`: begint bij Toon meteen op het eerste beeld, gelijk met de Opbouw van de Stoelen.
    Baan { baan: Ritbaan, direct: bool },
}

impl<'a> Cameradoel<'a> {
    /// Of hij bij deze soort Graphic of dit Sjabloon past.
    pub fn past_bij(&self, profiel: CameraProfiel) -> bool {
        // bij een Provincie alleen een eigen Standpunt of eigen Camerarit op de Kaart
        let eigen = |w: Wereld| profiel.mag_eigen() && (profiel != CameraProfiel::Kaart || w == Wereld::Kaart);
        match self.soort {
            Soort::Blijf => true,
            Soort::Standpunt(s) if s.letter == BOVEN_HET_PANEEL => profiel.mag_boven_het_paneel(),
            Soort::Standpunt(s) if s.vast => profiel.vaste_standpunten().contains(&s.letter.as_str()),
            Soort::Standpunt(s) => eigen(s.wereld),
            Soort::Rit(r) if r.vast => profiel.vaste_ritten().contains(&r.letter.as_str()),
            Soort::Rit(r) => eigen(r.wereld),
            Soort::Gericht(_, g) => match g {
                Gericht::Partij(..) => profiel.mag_partijbeweging(),
                Gericht::Stoel(..) => profiel.mag_stoelbeweging(),
                Gericht::Zaal(_) => profiel.mag_zaalbeweging(),
                Gericht::Coalitie(_) => profiel.mag_coalitiebeweging(),
                Gericht::Paneel(_) => profiel.mag_paneelbeweging(),
            },
        }
    }

    pub fn naam(&self) -> String {
        match self.soort {
            Soort::Blijf => "Camera blijft staan".into(),
            Soort::Standpunt(s) => s.naam.clone(),
            Soort::Rit(r) => r.naam.clone(),
            Soort::Gericht(_, g) => match g {
                Gericht::Partij(b, _) => b.naam().into(),
                Gericht::Stoel(b, _) => b.naam().into(),
                Gericht::Zaal(b) => b.naam().into(),
                Gericht::Coalitie(b) => b.naam(&self.stand.zaalprofiel),
                Gericht::Paneel(b) => b.naam().into(),
            },
        }
    }

    /// De wereld, en op de Kaart de opgetilde Provincie.
    pub fn wereld(&self) -> (Wereld, Option<Onderdeel>) {
        match self.soort {
            Soort::Blijf => self.doel_van_ether().map_or_else(Default::default, |d| d.wereld()),
            Soort::Standpunt(s) => (s.wereld, s.provincie),
            Soort::Rit(r) => (r.wereld, None),
            Soort::Gericht(..) => Default::default(),
        }
    }

    /// Waar de camera begint, in de Ether of met `voorbeeld` in het Voorbeeld. `None` als de
    /// beweging nog een Partij of Stoel zoekt.
    pub fn beginstand(&self, voorbeeld: bool) -> Option<Camerastand> {
        let zaal = &self.stand.zaalprofiel;
        match self.soort {
            Soort::Blijf => self.doel_van_ether()?.beginstand(false),
            Soort::Standpunt(s) => Some(s.stand),
            Soort::Rit(r) => self.stand.camerarit_met_opname(&r.letter)?.beginstand(),
            Soort::Gericht(_, g) => match g {
                Gericht::Partij(b, blok) => blok.and_then(|(van, tot)| b.stand_op_in(van, tot, 0.0, zaal)),
                Gericht::Stoel(b, stoel) => stoel.and_then(|s| b.stand_op_in(s, 0.0, zaal)),
                Gericht::Zaal(b) => Some(b.stand_op_in(0.0, zaal)),
                Gericht::Coalitie(b) => Some(b.stand_op_in(self.stand.coalitiezetels(voorbeeld), 0.0, zaal)),
                Gericht::Paneel(b) => Some(b.stand_op_in(0.0, zaal)),
            },
        }
    }

    /// Wat de camera hier doet, in de Ether of met `voorbeeld` in het Voorbeeld. `None` als hij
    /// blijft staan of nog een Partij of Stoel zoekt.
    pub fn bestemming(&self, voorbeeld: bool) -> Option<Bestemming> {
        let zaal = &self.stand.zaalprofiel;
        let (sleutel, gericht) = match self.soort {
            Soort::Blijf => return None,
            Soort::Standpunt(s) => return Some(Bestemming::Standpunt(s.clone())),
            Soort::Rit(r) => return self.stand.camerarit_met_opname(&r.letter).map(Bestemming::Rit),
            Soort::Gericht(sleutel, g) => (sleutel, g),
        };
        let shot = |stand, naam, overgang| Bestemming::Standpunt(Standpunt {
            letter: sleutel.into(),
            naam,
            vast: true,
            toets: None,
            stand,
            overgang,
            na_aankomst: NaAankomst::Stil,
            wereld: Wereld::Zaal,
            provincie: None,
        });
        let baan = |baan| Bestemming::Baan { baan, direct: false };
        Some(match gericht {
            Gericht::Partij(b, blok) => {
                let (van, tot) = blok?;
                match b {
                    _ if b.is_rit() => baan(b.baan_in(van, tot, zaal)?),
                    Partijbeweging::Aanschuiven => shot(b.stand_op_in(van, tot, 1.0, zaal)?, self.naam(), aanschuif_overgang()),
                    _ => shot(b.stand_op_in(van, tot, 1.0, zaal)?, self.naam(), CameraOvergang::default()),
                }
            }
            Gericht::Stoel(b, stoel) if b.is_rit() => baan(b.baan_in(stoel?, zaal)?),
            Gericht::Stoel(b, stoel) => shot(b.stand_op_in(stoel?, 1.0, zaal)?, self.naam(), CameraOvergang::default()),
            Gericht::Zaal(Zaalbeweging::Opbouw) => {
                let (kleuren, per_stap_s, wijze) = self.stand.opbouw_van_stoelen(voorbeeld);
                let baan = Zaalbeweging::baan_voor_opbouw(&kleuren, per_stap_s, wijze, zaal, self.stand.uitzendmodus);
                Bestemming::Baan { baan, direct: true }
            }
            Gericht::Zaal(b) => baan(b.baan_in(zaal)),
            Gericht::Coalitie(b) => baan(b.baan_in(self.stand.coalitiezetels(voorbeeld), zaal)),
            Gericht::Paneel(b) => baan(b.baan_in(zaal)),
        })
    }

    /// Of hij op zijn eigen eerste beeld begint in plaats van erheen te rijden: dat gaf eerst een
    /// snelle zwaai. De Opbouw begint daar al vanzelf.
    pub(crate) fn begint_op_eigen_beeld(&self) -> bool {
        matches!(self.soort, Soort::Gericht(_, Gericht::Zaal(_) | Gericht::Coalitie(_) | Gericht::Paneel(_)))
            && !matches!(self.soort, Soort::Gericht(_, Gericht::Zaal(Zaalbeweging::Opbouw)))
    }

    fn zoekt(&self) -> Option<Mikpunt> {
        let Soort::Gericht(_, g) = self.soort else { return None };
        g.zoekt()
    }

    fn doel_van_ether(&self) -> Option<Cameradoel<'a>> {
        self.stand.cameradoel(&self.stand.camera.standpunt).filter(|d| !matches!(d.soort, Soort::Blijf))
    }
}

impl Gericht {
    fn lees(sleutel: &str) -> Option<Self> {
        // wat er na de naam van een beweging komt: niets, of een streepje met waar ze heen gaat
        let rest = |b: &str| match sleutel.strip_prefix(b)? {
            "" => Some(None),
            r => r.strip_prefix('-').map(Some),
        };
        let partij = |b: Partijbeweging| Some(Gericht::Partij(b, match rest(b.sleutel())? {
            Some(r) => Some(lees_blok(r)?),
            None => None,
        }));
        let stoel = |b: Stoelbeweging| Some(Gericht::Stoel(b, match rest(b.sleutel())? {
            // het shot heet ingevuld alleen naar zijn Stoel
            Some(_) if b == Stoelbeweging::Shot => return None,
            Some(r) => Some(lees_stoel(r)?),
            None => None,
        }));
        let shot = || Some(Gericht::Stoel(Stoelbeweging::Shot, Some(lees_stoel(sleutel.strip_prefix("stoel-")?)?)));
        Partijbeweging::ALLE.into_iter().find_map(partij)
            .or_else(|| Stoelbeweging::ALLE.into_iter().find_map(stoel))
            .or_else(shot)
            .or_else(|| Zaalbeweging::ALLE.into_iter().find(|b| b.sleutel() == sleutel).map(Gericht::Zaal))
            .or_else(|| Coalitiebeweging::ALLE.into_iter().find(|b| b.sleutel() == sleutel).map(Gericht::Coalitie))
            .or_else(|| Paneelbeweging::ALLE.into_iter().find(|b| b.sleutel() == sleutel).map(Gericht::Paneel))
    }

    /// Of het blok of de Stoel in deze Zaal bestaat.
    fn bestaat_in(self, zaal: &crate::zaalprofiel::Zaalprofiel) -> bool {
        match self {
            Gericht::Partij(_, Some((_, tot))) => tot < zaal.stoelaantal,
            Gericht::Stoel(_, Some(stoel)) => zaal.index(stoel).is_some(),
            _ => true,
        }
    }

    fn zoekt(self) -> Option<Mikpunt> {
        match self {
            Gericht::Partij(_, None) => Some(Mikpunt::Partij),
            Gericht::Stoel(_, None) => Some(Mikpunt::Stoel),
            _ => None,
        }
    }

    /// De sleutel met het blok van de gekozen Partij of de Stoel van het Kamerlid. `None` als de
    /// Graphic die niet heeft, of als er niets in te vullen is.
    fn ingevuld(self, graphic: &Graphic) -> Option<String> {
        match self {
            Gericht::Partij(b, None) => {
                let (van, tot) = graphic.zetelstand()?.plaatsen_van(graphic.partij()?)?;
                Some(b.doelsleutel(van, tot))
            }
            Gericht::Stoel(b, None) => Some(b.doelsleutel(graphic.uitgelichte_stoel()?)),
            _ => None,
        }
    }
}

fn lees_blok(tekst: &str) -> Option<(usize, usize)> {
    let (van, tot) = tekst.split_once('-')?;
    let (van, tot) = (van.parse().ok()?, tot.parse().ok()?);
    (van <= tot).then_some((van, tot))
}

fn lees_stoel(tekst: &str) -> Option<Stoel> {
    let mut d = tekst.split('-').map(str::parse::<u8>);
    let stoel = Stoel { vak: d.next()?.ok()?, rij: d.next()?.ok()?, nummer: d.next()?.ok()? };
    (d.next().is_none() && stoel.vak > 0 && stoel.rij > 0 && stoel.nummer > 0).then_some(stoel)
}

/// Wat een gerichte beweging in een Graphic zoekt.
#[derive(Clone, Copy, PartialEq)]
enum Mikpunt {
    Partij,
    Stoel,
}

impl Mikpunt {
    fn staat_in(self, graphic: &Graphic) -> bool {
        match self {
            Mikpunt::Partij => graphic.partij().is_some(),
            Mikpunt::Stoel => graphic.uitgelichte_stoel().is_some(),
        }
    }

    fn naam(self) -> &'static str {
        match self {
            Mikpunt::Partij => "gekozen Partij",
            Mikpunt::Stoel => "uitgelichte Stoel",
        }
    }
}

impl Graphic {
    /// Het Standpunt bij een keuze: een gerichte beweging wordt ingevuld met het blok van de gekozen
    /// Partij of de Stoel van het Kamerlid. Zonder keuze, of zonder Partij of Stoel, het standaard
    /// Standpunt van de soort Graphic. Elke andere keuze blijft wat hij is.
    pub fn standpunt_bij<'a>(&self, keuze: Option<&'a str>) -> Cow<'a, str> {
        match keuze.map(|l| (l, Gericht::lees(l).filter(|g| g.zoekt().is_some()))) {
            Some((letter, None)) => Cow::Borrowed(letter),
            Some((_, Some(g))) if let Some(sleutel) = g.ingevuld(self) => Cow::Owned(sleutel),
            _ => Cow::Owned(self.standaard_standpunt().into_owned()),
        }
    }

    /// De sleutel van Aanschuiven naar het blok van de gekozen Partij, als de Graphic een Partij en
    /// Zetels heeft.
    pub(crate) fn aanschuifsleutel(&self) -> Option<String> {
        Gericht::Partij(Partijbeweging::Aanschuiven, None).ingevuld(self)
    }
}

/// Een sleutel lezen en controleren.
impl Stand {
    /// Het doel met deze sleutel, of `None` als dat er in deze Stand en deze Zaal niet is.
    pub fn cameradoel<'a>(&'a self, sleutel: &'a str) -> Option<Cameradoel<'a>> {
        let soort = if sleutel == BLIJF {
            Soort::Blijf
        // Totaal boven het paneel staat alleen in het zaalprofiel
        } else if let Some(s) = self.standpunt(sleutel).or_else(|| self.zaalprofiel.standpunt(sleutel)) {
            Soort::Standpunt(s)
        } else if let Some(r) = self.camerarit(sleutel) {
            Soort::Rit(r)
        } else {
            Soort::Gericht(sleutel, Gericht::lees(sleutel).filter(|g| g.bestaat_in(&self.zaalprofiel))?)
        };
        Some(Cameradoel { stand: self, soort })
    }

    fn bekend_doel<'a>(&'a self, sleutel: &'a str) -> Result<Cameradoel<'a>, Weigering> {
        self.cameradoel(sleutel).ok_or_else(|| Weigering::OnbekendStandpunt(sleutel.into()))
    }

    /// Een doel waar je de camera heen stuurt. "Camera blijft staan" is een keuze voor een Graphic,
    /// geen plek om heen te gaan.
    fn doel_om_heen_te_gaan<'a>(&'a self, sleutel: &'a str) -> Result<Cameradoel<'a>, Weigering> {
        self.bekend_doel(sleutel).and_then(|d| match d.soort {
            Soort::Blijf => Err(Weigering::OnbekendStandpunt(sleutel.into())),
            _ => Ok(d),
        })
    }

    /// Of er een Standpunt, Camerarit of gerichte beweging met deze sleutel is, of Camera blijft
    /// staan (geen sleutel mag ook).
    pub(crate) fn controleer_standpunt(&self, letter: Option<&str>) -> Result<(), Weigering> {
        letter.map_or(Ok(()), |l| self.bekend_doel(l).map(|_| ()))
    }

    /// Controleert of het Standpunt bestaat én bij het profiel van de Graphic of het Sjabloon past.
    pub(crate) fn controleer_standpunt_voor(&self, profiel: CameraProfiel, letter: Option<&str>) -> Result<(), Weigering> {
        let Some(letter) = letter else { return Ok(()) };
        let doel = self.bekend_doel(letter)?;
        if doel.past_bij(profiel) {
            Ok(())
        } else {
            Err(Weigering::StandpuntPastNiet { standpunt: doel.naam(), reden: profiel.uitleg().into() })
        }
    }

    /// Waar de camera van de Ether nu heen gaat bij deze keuze. Een gerichte beweging gaat naar de
    /// Graphic die in beeld staat.
    pub(crate) fn doel_voor_ether(&self, letter: &str) -> Result<String, Weigering> {
        let doel = self.doel_om_heen_te_gaan(letter)?;
        let Some(mikpunt) = doel.zoekt() else { return Ok(letter.into()) };
        let graphic = &self.ether.as_ref().ok_or(Weigering::NietsInBeeld)?.graphic;
        if !mikpunt.staat_in(graphic) {
            return Err(Weigering::StandpuntPastNiet {
                standpunt: doel.naam(),
                reden: format!("de Graphic in de Ether heeft geen {}", mikpunt.naam()),
            });
        }
        Ok(graphic.standpunt_bij(Some(letter)).into_owned())
    }

    /// Waar de camera na Take heen gaat bij deze keuze. Een gerichte beweging gaat naar de Graphic die
    /// klaarstaat, want die toont Take, en anders naar die in de Ether.
    pub(crate) fn doel_voor_voorbeeld(&self, letter: &str) -> Result<String, Weigering> {
        self.doel_na_take(letter, self.klaar.as_ref().map(|k| &k.graphic))
    }

    /// [`Stand::doel_voor_voorbeeld`], voor een Preset die de camera klaarzet zonder Graphic: wat er nu
    /// klaarstaat, gaat dan weg.
    pub(crate) fn doel_zonder_klaar(&self, letter: &str) -> Result<String, Weigering> {
        self.doel_na_take(letter, None)
    }

    fn doel_na_take(&self, letter: &str, klaar: Option<&Graphic>) -> Result<String, Weigering> {
        let doel = self.bekend_doel(letter)?;
        let Some(mikpunt) = doel.zoekt() else { return Ok(letter.into()) };
        let ether = self.ether.as_ref().map(|e| &e.graphic);
        klaar.into_iter().chain(ether).find(|g| mikpunt.staat_in(g))
            .map(|g| g.standpunt_bij(Some(letter)).into_owned())
            .ok_or_else(|| Weigering::BewegingZonderDoel { beweging: doel.naam(), zoekt: mikpunt.naam() })
    }

    /// Wat het Voorbeeld afspeelt bij deze keuze: een gerichte beweging bij de Graphic die klaarstaat,
    /// of anders die in de Ether.
    pub(crate) fn doel_om_te_proberen(&self, letter: &str) -> Result<String, Weigering> {
        if self.doel_om_heen_te_gaan(letter)?.zoekt().is_none() {
            return Ok(letter.into());
        }
        let graphic = self.klaar.as_ref().map(|k| &k.graphic).or(self.ether.as_ref().map(|e| &e.graphic));
        let graphic = graphic.ok_or_else(|| Weigering::OnbekendStandpunt(letter.into()))?;
        Ok(graphic.standpunt_bij(Some(letter)).into_owned())
    }

    /// De wereld van een Standpunt of Camerarit, en op de Kaart de opgetilde Provincie. Een
    /// gerichte beweging of onbekende sleutel hoort bij de Zaal.
    pub fn wereld_en_provincie_van(&self, letter: &str) -> (Wereld, Option<Onderdeel>) {
        self.cameradoel(letter).map_or_else(Default::default, |d| d.wereld())
    }

    pub fn wereld_van(&self, letter: &str) -> Wereld {
        self.wereld_en_provincie_van(letter).0
    }

    /// Waar de camera begint bij deze sleutel. Een Renderer gebruikt dit zolang de server nog geen
    /// camera stuurt, met het Standpunt van de Ether of dat van de klaargezette Graphic; een sleutel
    /// die niet die van de Ether is, hoort dus bij het Voorbeeld.
    pub fn camerastand_van(&self, letter: &str) -> Option<Camerastand> {
        self.cameradoel(letter)?.beginstand(letter != self.camera.standpunt)
    }
}

/// Wat een beweging uit de uitslag nodig heeft.
impl Stand {
    /// De Zetels van de coalitie in het Voorbeeld of de Ether, of de Meerderheid zonder coalitie.
    fn coalitiezetels(&self, voorbeeld: bool) -> u16 {
        let klaar = self.klaar.as_ref().map(|k| &k.graphic);
        let ether = self.ether.as_ref().map(|e| &e.graphic);
        let drempel = self.zaalprofiel.meerderheid;
        let graphic = if voorbeeld { klaar.or(ether) } else { ether.or(klaar) };
        let Some(Graphic::Coalitie { partijen, cijfers: Some(c), .. }) = graphic else { return drempel as u16 };
        let telling = match &c.coalitiecontext {
            Some(context) => context.telling(&c.set, partijen, drempel),
            None => crate::coalitie::Telling::van_voor(&c.set, partijen, drempel),
        };
        telling.zetels as u16
    }

    /// De stoelkleuren van de Opbouw, hoeveel seconden een stap duurt, en hoe hij loopt.
    fn opbouw_van_stoelen(&self, voorbeeld: bool) -> (Vec<Kleur>, f32, Opbouwwijze) {
        let standaard = || Kleurovergang::standaard(Overgangsvorm::Opbouw);
        let (kleuren, overgang, snelheid) = if voorbeeld {
            let klaar = self.klaar.as_ref().map(|k| &k.graphic);
            let kleuren = klaar.and_then(|g| g.stoelkleuren_voor(&self.zaalprofiel)).filter(|v| !v.is_empty())
                .unwrap_or_else(|| self.stoelkleuren.clone());
            let overgang = klaar.and_then(|g| self.sjabloon(&g.sjabloon_id())).and_then(|s| s.kleurovergang)
                .unwrap_or_else(standaard);
            (kleuren, overgang, self.stijl.snelheid)
        } else {
            let kleuren = if self.stoelkleuren.is_empty() {
                self.ether.as_ref().and_then(|e| e.stoelkleuren_in(&self.zaalprofiel)).unwrap_or_default()
            } else {
                self.stoelkleuren.clone()
            };
            let loopt = self.kleurovergang.vorm == Overgangsvorm::Opbouw;
            (kleuren, if loopt { self.kleurovergang } else { standaard() }, self.stijl_van_ether().snelheid)
        };
        let per_stap_s = f32::from(overgang.duur_ms) / 1000.0 * 100.0 / f32::from(snelheid.max(10));
        (kleuren, per_stap_s, overgang.opbouw)
    }
}

/// Waar een Standpunt gebruikt wordt; zolang er iets is, kan het niet gewist worden.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StandpuntGebruik {
    KlaargezetteGraphic { naam: String },
    GraphicInEther { naam: String },
    Preset { nummer: u16, naam: String },
    /// Een bewerkt Sjabloon kiest het als standaard Standpunt.
    Sjabloon { naam: String },
    /// De camera van de Ether staat erop of gaat erheen (niet als de Vrije camera aan staat).
    CameraVanDeEther,
    /// De camera van het Voorbeeld staat erop klaar voor Take.
    CameraVanHetVoorbeeld,
}

impl std::fmt::Display for StandpuntGebruik {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StandpuntGebruik::KlaargezetteGraphic { naam } => write!(f, "de klaargezette Graphic {naam}"),
            StandpuntGebruik::GraphicInEther { naam } => write!(f, "de Graphic in de Ether {naam}"),
            StandpuntGebruik::Preset { nummer, naam } => write!(f, "Preset {} {naam}", crate::presets::nummertekst(*nummer)),
            StandpuntGebruik::Sjabloon { naam } => write!(f, "het Sjabloon {naam}"),
            StandpuntGebruik::CameraVanDeEther => write!(f, "de camera van de Ether"),
            StandpuntGebruik::CameraVanHetVoorbeeld => write!(f, "de klaargezette camera van het Voorbeeld"),
        }
    }
}

/// Een naam voor de Regie, zoals `Titelkaart "Uitslag"`.
fn graphic_naam(g: &Graphic) -> String {
    let sjabloon = match g {
        Graphic::Analyse { .. } => "Analyse",
        Graphic::Titelkaart { .. } => "Titelkaart",
        Graphic::UitslagStemming { .. } => "Uitslag van een Stemming",
        Graphic::HoofdelijkeStemming { .. } => "Hoofdelijke stemming",
        Graphic::FractiesVoorEnTegen { .. } => "Fracties voor en tegen",
        Graphic::Zetelverdeling { .. } => "Zetelverdeling",
        Graphic::Persoonskaart { .. } => "Persoonskaart",
        Graphic::Zetelbalk { .. } => "Zetelbalk",
        Graphic::TweeSets { .. } => "Twee sets naast elkaar",
        Graphic::UitslagPerPartij { .. } => "Uitslag per Partij",
        Graphic::WinstEnVerlies { .. } => "Winst en verlies",
        Graphic::PartijUitgelicht { .. } => "Partij uitgelicht",
        Graphic::Coalitie { .. } => "Coalitie in de Zaal",
        Graphic::Coalitiebalk { .. } => "Coalitiebalk",
        Graphic::Kabinetsstand { .. } => "Kabinetsstand",
        Graphic::Duiding { soort, .. } => soort.naam(),
        Graphic::Eigen { id, .. } => id,
    };
    let kop = match g {
        Graphic::Analyse { beeld, .. } => beeld.as_ref().map(|b| b.kop.clone()).unwrap_or_default(),
        Graphic::Titelkaart { kop, .. } => kop.clone(),
        Graphic::UitslagStemming { uitslag }
        | Graphic::HoofdelijkeStemming { uitslag }
        | Graphic::FractiesVoorEnTegen { uitslag } => uitslag.samenvatting(),
        Graphic::Zetelverdeling { set, cijfers, .. }
        | Graphic::Zetelbalk { set, cijfers, .. }
        | Graphic::TweeSets { set, cijfers, .. }
        | Graphic::UitslagPerPartij { set, cijfers, .. }
        | Graphic::WinstEnVerlies { set, cijfers, .. }
        | Graphic::PartijUitgelicht { set, cijfers, .. }
        | Graphic::Coalitie { set, cijfers, .. }
        | Graphic::Coalitiebalk { set, cijfers, .. }
        | Graphic::Kabinetsstand { set, cijfers } => {
            cijfers.as_ref().map_or(set.clone(), |c| c.set.label.clone())
        }
        Graphic::Persoonskaart { wie, gegevens, .. } => gegevens.as_ref().map_or_else(
            || match wie {
                crate::persoonskaart::Wie::Kamerlid { id } | crate::persoonskaart::Wie::Eigen { id } => id.clone(),
            },
            |g| g.naam.clone(),
        ),
        Graphic::Duiding { inhoud, .. } => inhoud.as_ref().map(|d| d.regel.clone()).unwrap_or_default(),
        Graphic::Eigen { velden, .. } => velden.values().find(|v| !v.trim().is_empty()).cloned().unwrap_or_default(),
    };
    format!("{sjabloon} \"{kop}\"")
}

/// Wie een sleutel gebruikt.
impl Stand {
    /// Alles wat dit Standpunt gebruikt. Leeg: het mag weg.
    pub fn gebruik_van_standpunt(&self, letter: &str) -> Vec<StandpuntGebruik> {
        let mut gebruik = Vec::new();
        if let Some(k) = self.klaar.as_ref().filter(|k| k.standpunt() == letter) {
            gebruik.push(StandpuntGebruik::KlaargezetteGraphic { naam: graphic_naam(&k.graphic) });
        }
        if let Some(e) = self.ether.as_ref().filter(|e| e.standpunt() == letter) {
            gebruik.push(StandpuntGebruik::GraphicInEther { naam: graphic_naam(&e.graphic) });
        }
        for p in self.presets.iter().filter(|p| p.standpunt() == letter) {
            let naam = if p.zonder_graphic {
                p.naam.clone().unwrap_or_else(|| "Stoelbeeld".into())
            } else {
                graphic_naam(&p.graphic)
            };
            gebruik.push(StandpuntGebruik::Preset { nummer: p.nummer, naam });
        }
        for b in self.sjablonen.iter().filter(|b| b.sjabloon.standpunt.as_deref() == Some(letter)) {
            gebruik.push(StandpuntGebruik::Sjabloon { naam: b.sjabloon.naam.clone() });
        }
        if !self.camera.vrij && self.camera.standpunt == letter {
            gebruik.push(StandpuntGebruik::CameraVanDeEther);
        }
        if self.camera.klaar_standpunt.as_deref() == Some(letter) {
            gebruik.push(StandpuntGebruik::CameraVanHetVoorbeeld);
        }
        gebruik
    }
}

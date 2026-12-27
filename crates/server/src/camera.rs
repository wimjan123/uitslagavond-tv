//! De camerarekening: de server rekent de camera's 100 keer per seconde uit (ADR 0002).
//!
//! [`Cameraregie`] volgt de Stand en geeft per tik een [`Camerabeeld`] met de camera van de
//! Ether en die van het Voorbeeld. Een camera beweegt volgens een [`Beweging`]: een boog van de
//! vorige stand naar het doel, en daarna stil of langzaam schuiven. Met de Vrije camera aan
//! stuurt de gamepad hem ([`Stuur`], [`Cameraregie::stap`]). Alles hangt alleen af van de Stand,
//! de stick en het tiknummer, dus elke Renderer krijgt precies dezelfde reeks.
//!
//! Een Camerarit (#45) is een [`Beweging`] die na de overgang naar zijn beginpunt de opgenomen
//! [`Ritbaan`] rijdt. Tijdens Oefenen stuurt de gamepad alleen het [`Spoor`] van het Voorbeeld,
//! en neemt de regie desgevraagd de standen ervan op. Alles blijft binnen de [`Ruimte`].

use std::sync::Arc;

use gedeeld::Stand;
use gedeeld::camera::{
    CameraOvergang, Camerabeeld, Camerakeuze, Camerapunt, Camerastand, Coalitiebeweging,
    NaAankomst, OvergangSoort, BLIJF, Paneelbeweging, Partijbeweging, SCHUIVEN_S, Standpunt,
    Stoelbeweging, TIKKEN_PER_SECONDE, Zaalbeweging, aanschuif_overgang,
};
use gedeeld::camerarit::{Camerarit, OPNAME_MAX_S, RitBegin, Ritbaan, als_opnamepunt};
use gedeeld::kaart::{self, Wereld};
use gedeeld::onderdeel::Onderdeel;
use gedeeld::zaalprofiel::{Achterwand, Vliegruimte, Zaalprofiel};
#[cfg(test)]
use gedeeld::zaalprofiel::STANDAARD;

/// De onzichtbare ruimte uit het zaalprofiel waarin de camera mag vliegen.
#[derive(Clone, Debug, PartialEq)]
pub struct Ruimte(Vliegruimte);

impl std::ops::Deref for Ruimte {
    type Target = Vliegruimte;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl Ruimte {
    pub fn van_profiel(profiel: &Zaalprofiel) -> Self {
        Self(profiel.vliegruimte.clone())
    }

    #[cfg(test)]
    pub fn zaal() -> Self {
        Self::van_profiel(&STANDAARD)
    }

    fn vloer_rond_op(&self, r: f32) -> f32 {
        let v = &self.vloer_rond;
        match v.iter().position(|p| p[0] >= r) {
            None => v.last().map_or(0.0, |p| p[1]),
            Some(0) => v[0][1],
            Some(i) => {
                let ([r0, y0], [r1, y1]) = (v[i - 1], v[i]);
                y0 + (y1 - y0) * (r - r0) / (r1 - r0).max(1e-6)
            }
        }
    }

    /// Hoogte van de vloer van de ruimte op deze plek.
    pub fn vloer_op(&self, x: f32, z: f32) -> f32 {
        let glad = |t: f32| {
            let t = t.clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        };
        let afstand = match self.achterwand {
            Achterwand::Rond if z > 0.0 => x.abs(),
            Achterwand::Rond => (x * x + z * z).sqrt(),
            Achterwand::Recht => -z.min(0.0),
        };
        let laag = self.vloer_rond_op(afstand);
        let t = z.abs();
        let gemengd = laag + (self.vloer_voor - laag) * (1.0 - glad(t / self.vloer_overgang));
        if z > 0.0 {
            gemengd.max(self.vloer_voor)
        } else {
            gemengd.max(laag)
        }
    }

    /// Hoe hoog de camera op deze z mag: het plafond van de ruimte, voor de Voorzitter zacht
    /// oplopend naar de studio.
    pub fn plafond_op(&self, z: f32) -> f32 {
        let t = ((z - self.studio.helling_van) / (self.voor_diepte - self.studio.helling_van)).clamp(0.0, 1.0);
        // zacht begin en eind: wie langs het plafond glijdt, voelt geen knik
        self.plafond + (self.studio.hoogte - self.plafond) * t * t * (3.0 - 2.0 * t)
    }

    /// Of een punt in de studio achter de voorwand van de ruimte ligt.
    fn in_studio_achter(&self, p: [f32; 3], marge: f32) -> bool {
        let [x, y, z] = p;
        z > self.voor_diepte - marge
            && z <= self.studio.diepte - marge
            && x.abs() <= self.voor_halve_breedte - marge
            && y >= self.studio.vloer + marge
            && y <= self.studio.hoogte - marge
    }

    fn binnen_wanden(&self, x: f32, z: f32, marge: f32) -> bool {
        let achter = z <= 0.0 && match self.achterwand {
            Achterwand::Rond => x * x + z * z <= (self.straal - marge).max(0.0).powi(2),
            Achterwand::Recht => x.abs() <= self.voor_halve_breedte - marge && -z <= self.straal - marge,
        };
        let voor = z >= -marge
            && z <= self.voor_diepte - marge
            && x.abs() <= self.voor_halve_breedte - marge;
        achter || voor
    }

    /// Of een punt in de ruimte ligt, met `marge` meter afstand tot elke rand.
    pub fn bevat(&self, p: [f32; 3], marge: f32) -> bool {
        let [x, y, z] = p;
        let binnen = self.binnen_wanden(x, z, marge)
            && y >= self.vloer_op(x, z) + marge
            && y <= self.plafond_op(z) - marge;
        binnen || self.in_studio_achter(p, marge)
    }

    /// Het dichtstbijzijnde punt in de ruimte, met `marge` meter afstand tot elke rand.
    fn klem_binnen(&self, p: [f32; 3], marge: f32) -> [f32; 3] {
        if self.in_studio_achter(p, marge) {
            return p;
        }
        let [mut x, y, mut z] = p;
        if !self.binnen_wanden(x, z, marge) {
            // naar de rechthoek voor de Voorzitter, of naar de halve cirkel; de dichtstbijzijnde
            let (w, d, straal) = (
                (self.voor_halve_breedte - marge).max(0.0),
                (self.voor_diepte - marge).max(0.0),
                (self.straal - marge).max(0.0),
            );
            let rx = x.clamp(-w, w);
            let rz = z.clamp(0.0, d);
            let cz = z.min(0.0);
            let r = (x * x + cz * cz).sqrt();
            let (kx, kz) = match self.achterwand {
                Achterwand::Rond if r > straal => (x * straal / r, cz * straal / r),
                Achterwand::Rond => (x, cz),
                Achterwand::Recht => (rx, cz.max(-straal)),
            };
            let afstand = |a: f32, b: f32| (a - x).powi(2) + (b - z).powi(2);
            (x, z) = if afstand(rx, rz) <= afstand(kx, kz) {
                (rx, rz)
            } else {
                (kx, kz)
            };
        }
        let vloer = self.vloer_op(x, z) + marge;
        let y = y.clamp(vloer, (self.plafond_op(z) - marge).max(vloer));
        [x, y, z]
    }

    /// Het dichtstbijzijnde punt in de ruimte: zo glijdt de camera langs de rand.
    pub fn klem(&self, p: [f32; 3]) -> [f32; 3] {
        self.klem_binnen(p, 0.0)
    }
}

/// Wat de gamepad op dit moment doet. Sticks van -1 tot 1 (rechts en omhoog positief), triggers
/// van 0 tot 1. De server leest hem uit (`gamepad`); tests bootsen hem na.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stuur {
    /// Linker stick: opzij en vooruit.
    pub links: [f32; 2],
    /// Rechter stick: rondkijken (draaien en omhoog of omlaag kijken).
    pub rechts: [f32; 2],
    /// Rechter trigger.
    pub omhoog: f32,
    /// Linker trigger.
    pub omlaag: f32,
    /// Rechter bumper.
    pub inzoomen: bool,
    /// Linker bumper.
    pub uitzoomen: bool,
    /// Snel in plaats van langzaam (A wisselt).
    pub snel: bool,
}

impl Stuur {
    /// Niets ingedrukt, langzaam.
    pub const LOS: Stuur = Stuur {
        links: [0.0; 2],
        rechts: [0.0; 2],
        omhoog: 0.0,
        omlaag: 0.0,
        inzoomen: false,
        uitzoomen: false,
        snel: false,
    };

    /// Wat de camera wil: vooruit, opzij, omhoog, draaien, omhoog kijken en inzoomen van -1 tot
    /// 1, en snel van 0 tot 1. Een stick doet pas iets buiten de dode zone, en loopt daarna
    /// kwadratisch op: zo kan de Regie heel langzaam bewegen.
    fn wens(&self) -> [f32; 7] {
        let [opzij, vooruit] = stick(self.links);
        let [draai, kijk] = stick(self.rechts);
        let trigger = |t: f32| ((t - 0.05) / 0.95).clamp(0.0, 1.0);
        let zoom = f32::from(u8::from(self.inzoomen)) - f32::from(u8::from(self.uitzoomen));
        [
            vooruit,
            opzij,
            trigger(self.omhoog) - trigger(self.omlaag),
            draai,
            kijk,
            zoom,
            f32::from(u8::from(self.snel)),
        ]
    }
}

impl Stuur {
    /// Of de Regie iets beweegt: een stick buiten de dode zone, een trigger of een bumper.
    pub fn stuurt(&self) -> bool {
        self.wens()[..6].iter().any(|w| *w != 0.0)
    }
}

/// Een stick buiten de dode zone, kwadratisch, met lengte hooguit 1.
fn stick(v: [f32; 2]) -> [f32; 2] {
    const DODE_ZONE: f32 = 0.15;
    let v = v.map(|a| if a.is_finite() { a } else { 0.0 });
    let m = (v[0] * v[0] + v[1] * v[1]).sqrt();
    if m <= DODE_ZONE {
        return [0.0; 2];
    }
    let k = ((m - DODE_ZONE) / (1.0 - DODE_ZONE)).min(1.0);
    [v[0] / m * k * k, v[1] / m * k * k]
}

/// Na loslaten staat de camera binnen zoveel seconden stil; even lang duurt optrekken.
pub const UITGLIJDEN_S: f32 = 0.5;
/// Snelheden van de Vrije camera, langzaam en snel.
const RIJDEN: [f32; 2] = [0.6, 2.0]; // meter per seconde
const DRAAIEN: [f32; 2] = [25.0, 70.0]; // graden per seconde
const ZOOMEN: [f32; 2] = [10.0, 30.0]; // graden beeldhoek per seconde
/// Zoveel keer sneller rijdt de Vrije camera op de Kaart (in km) dan in de Zaal (in meter).
const KAART_TEMPO: f32 = 12.0;
/// Verder omhoog of omlaag kijken kan niet: zo slaat de camera nooit over de kop.
const MAX_HELLING: f32 = 85.0;
const BEELDHOEK: [f32; 2] = [10.0, 100.0];
/// Binnen zoveel meter van de rand remt de camera af in de richting van de rand.
const ZACHTE_RAND: f32 = 0.5;

/// De camera die de gamepad stuurt.
#[derive(Clone, Debug, PartialEq)]
pub struct VrijeCamera {
    stand: Camerastand,
    /// [`Stuur::wens`] na gladmaken: elk deel loopt hooguit in [`UITGLIJDEN_S`] van vol naar nul.
    glad: [f32; 7],
    /// Uit: de stick doet niets meer, de camera glijdt uit en blijft staan.
    stuurbaar: bool,
}

impl VrijeCamera {
    fn nieuw(stand: Camerastand) -> Self {
        VrijeCamera {
            stand,
            glad: [0.0; 7],
            stuurbaar: true,
        }
    }

    /// Eén tik verder, in de Zaal binnen de `ruimte`, op de Kaart (`None`) boven het land en
    /// [`KAART_TEMPO`] keer zo snel.
    fn stap(&mut self, stuur: &Stuur, ruimte: Option<&Ruimte>) {
        let dt = 1.0 / TIKKEN_PER_SECONDE as f32;
        let mut wens = if self.stuurbaar {
            stuur.wens()
        } else {
            Stuur::LOS.wens()
        };
        if !self.stuurbaar {
            wens[6] = self.glad[6];
        }
        let max = dt / UITGLIJDEN_S;
        for (g, w) in self.glad.iter_mut().zip(wens) {
            *g += (w - *g).clamp(-max, max);
        }
        let [vooruit, opzij, omhoog, draai, kijk, zoom, snel] = self.glad;
        let tempo = |[langzaam, vlug]: [f32; 2]| langzaam + (vlug - langzaam) * snel;
        let schaal = if ruimte.is_some() { 1.0 } else { KAART_TEMPO };
        let s = &mut self.stand;

        s.draai -= draai * tempo(DRAAIEN).to_radians() * dt;
        s.draai = (s.draai + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU)
            - std::f32::consts::PI;
        let grens = MAX_HELLING.to_radians();
        s.helling = (s.helling + kijk * tempo(DRAAIEN).to_radians() * dt).clamp(-grens, grens);
        s.beeldhoek = (s.beeldhoek - zoom * tempo(ZOOMEN).to_radians() * dt)
            .clamp(BEELDHOEK[0].to_radians(), BEELDHOEK[1].to_radians());

        // vooruit is horizontaal in de kijkrichting: omhoog en omlaag gaan met de triggers
        let (sd, cd) = s.draai.sin_cos();
        let mut v = scale(
            add(
                add(
                    scale([-sd, 0.0, -cd], vooruit),
                    scale([cd, 0.0, -sd], opzij),
                ),
                [0.0, omhoog, 0.0],
            ),
            tempo(RIJDEN) * schaal,
        );
        let Some(ruimte) = ruimte else {
            s.positie = kaart::klem(add(s.positie, scale(v, dt)));
            return;
        };
        // Bij de rand remt de camera af in de richting van de rand, en houdt hij zijn snelheid
        // langs de rand: zo glijdt hij er zacht langs.
        let binnen = ruimte.klem_binnen(s.positie, ZACHTE_RAND);
        let naar_rand = sub(s.positie, binnen);
        let diepte = len(naar_rand);
        if diepte > 1e-6 {
            let n = scale(naar_rand, 1.0 / diepte);
            let uit = dot(v, n);
            if uit > 0.0 {
                let rem = (diepte / ZACHTE_RAND).min(1.0);
                v = sub(v, scale(n, uit * rem));
            }
        }
        s.positie = ruimte.klem(add(s.positie, scale(v, dt)));
    }
}

/// Een boog van de ene plek naar de andere: een Bézierkromme met drie stukken.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Route {
    punten: [[f32; 3]; 4],
}

/// Hoe ver de boog uitbuigt, als deel van de afstand.
const BOOG: f32 = 0.25;
/// Punten waarop een route gecontroleerd wordt.
const CONTROLEPUNTEN: usize = 64;

impl Route {
    /// De route van `van` naar `naar`: een boog naar het midden van de Zaal.
    /// Komt de boog buiten de ruimte, dan buigt hij minder, tot een rechte lijn.
    pub fn boog(van: [f32; 3], naar: [f32; 3], ruimte: &Ruimte) -> Route {
        let d = sub(naar, van);
        let lengte = len(d);
        let midden = lerp3(van, naar, 0.5);
        // horizontaal naar het midden van de Zaal, loodrecht op de koorde
        let koorde = norm([d[0], 0.0, d[2]]);
        let mut opzij = [ruimte.route_midden[0] - midden[0], 0.0, ruimte.route_midden[2] - midden[2]];
        let langs = dot(opzij, koorde);
        opzij = sub(opzij, scale(koorde, langs));
        if len(opzij) < 0.2 {
            opzij = [-koorde[2], 0.0, koorde[0]];
        }
        let opzij = norm(opzij);
        // en in de hoogte naar het midden: hoog onder de lampen door duikt hij omlaag
        let hoogte = (ruimte.route_midden[1] - midden[1]).clamp(-0.5 * BOOG * lengte, 0.5 * BOOG * lengte);
        let bocht = add(scale(opzij, BOOG * lengte), [0.0, hoogte, 0.0]);
        // De grootste boog die in de ruimte blijft. Blijft geen enkele erin (van of naar de
        // studio boven het plafond), dan de boog die er het minst buiten komt: de camera glijdt
        // daar langs de rand (zie [`Ruimte::klem`]).
        let mut beste: Option<(f32, Route)> = None;
        for factor in [1.0, 0.5, 0.25, 0.0] {
            let b = scale(bocht, factor);
            let route = Route {
                punten: [
                    van,
                    add(lerp3(van, naar, 1.0 / 3.0), b),
                    add(lerp3(van, naar, 2.0 / 3.0), b),
                    naar,
                ],
            };
            let buiten: f32 = (0..=CONTROLEPUNTEN)
                .map(|i| {
                    let p = route.punt(i as f32 / CONTROLEPUNTEN as f32);
                    len(sub(ruimte.klem(p), p))
                })
                .sum();
            if buiten <= 0.0 {
                return route;
            }
            if beste.as_ref().is_none_or(|(b, _)| buiten < *b - 1e-3) {
                beste = Some((buiten, route));
            }
        }
        beste.expect("vier bogen geprobeerd").1
    }

    /// Het punt bij `s` van 0 (begin) tot 1 (eind).
    pub fn punt(&self, s: f32) -> [f32; 3] {
        let [a, b, c, d] = self.punten;
        let t = 1.0 - s;
        let w = [t * t * t, 3.0 * t * t * s, 3.0 * t * s * s, s * s * s];
        [0, 1, 2].map(|i| w[0] * a[i] + w[1] * b[i] + w[2] * c[i] + w[3] * d[i])
    }
}

/// Wat één camera doet vanaf een tik: een overgang naar het doel, daarna wat het Standpunt na
/// aankomst wil, of de Camerarit.
#[derive(Clone, Debug, PartialEq)]
pub struct Beweging {
    begin: u64,
    van: Camerastand,
    naar: Camerastand,
    route: Route,
    tikken: u64,
    /// Als > 0 start de rit meteen op `begin` en mengt de camera over zoveel tikken zacht vanaf
    /// `van` in de ritbaan in (zoals bij `Zaalbeweging::Opbouw`, synchroon met de 3D-Opbouw).
    inmengen_tikken: u64,
    overgang: CameraOvergang,
    na_aankomst: NaAankomst,
    /// Na de overgang rijdt de camera deze Camerarit, zonder pauze.
    rit: Option<Arc<Ritbaan>>,
    /// Op de Kaart zoomt de overgang met een lichte uitzoom-boog ([`kaart::tussen`]) en geldt de
    /// ruimte van de Zaal niet.
    kaart: bool,
}


impl Beweging {
    /// Meteen op `stand`, zonder overgang.
    fn knip(tik: u64, stand: Camerastand, na_aankomst: NaAankomst) -> Self {
        Beweging {
            begin: tik,
            van: stand,
            naar: stand,
            route: Route {
                punten: [stand.positie; 4],
            },
            tikken: 0,
            inmengen_tikken: 0,
            overgang: CameraOvergang::default(),
            na_aankomst,
            rit: None,
            kaart: false,
        }
    }

    /// Van `van` in een boog naar `naar`, volgens de overgang.
    fn overgang(tik: u64, van: Camerastand, naar: Camerastand, overgang: CameraOvergang, ruimte: &Ruimte) -> Self {
        Beweging {
            begin: tik,
            van,
            naar,
            route: Route::boog(van.positie, naar.positie, ruimte),
            tikken: (overgang.duur() * TIKKEN_PER_SECONDE as f32).round() as u64,
            inmengen_tikken: 0,
            overgang,
            na_aankomst: NaAankomst::Stil,
            rit: None,
            kaart: false,
        }
    }

    fn klem(&self, p: [f32; 3], ruimte: &Ruimte) -> [f32; 3] {
        if self.kaart { kaart::klem(p) } else { ruimte.klem(p) }
    }

    /// De stand op deze tik.
    pub fn stand_op(&self, tik: u64, ruimte: &Ruimte) -> Camerastand {
        let verstreken = tik.saturating_sub(self.begin);
        if verstreken < self.tikken {
            let t = verstreken as f32 / self.tikken as f32;
            let s = self.overgang.voortgang(t);
            if self.kaart {
                let mut stand = kaart::tussen(&self.van, &self.naar, s);
                stand.positie = kaart::klem(stand.positie);
                return stand;
            }
            let hoek = |a: f32, b: f32| a + kortste_hoek(b - a) * s;
            return Camerastand {
                positie: ruimte.klem(self.route.punt(s)),
                draai: hoek(self.van.draai, self.naar.draai),
                helling: hoek(self.van.helling, self.naar.helling),
                beeldhoek: self.van.beeldhoek + (self.naar.beeldhoek - self.van.beeldhoek) * s,
            };
        }
        if let Some(i) = self.ritplek(tik) {
            let mut s = self.rit.as_ref().expect("ritplek vraagt een rit").standen[i];
            if self.inmengen_tikken > 0 && verstreken < self.inmengen_tikken {
                let f = gedeeld::camera::zachte_voortgang(
                    verstreken as f32 / self.inmengen_tikken as f32,
                    1.0,
                    1.0,
                );
                let hoek = |a: f32, b: f32| a + kortste_hoek(b - a) * f;
                s = Camerastand {
                    positie: [0, 1, 2].map(|k| self.van.positie[k] + (s.positie[k] - self.van.positie[k]) * f),
                    draai: hoek(self.van.draai, s.draai),
                    helling: hoek(self.van.helling, s.helling),
                    beeldhoek: self.van.beeldhoek + (s.beeldhoek - self.van.beeldhoek) * f,
                };
            }
            s.positie = self.klem(s.positie, ruimte);
            return s;
        }
        let mut stand = self.naar;
        if let NaAankomst::Schuiven { richting, cm_per_s } = self.na_aankomst {
            let sec = (verstreken - self.tikken) as f32 / TIKKEN_PER_SECONDE as f32;
            let afstand = cm_per_s / 100.0 * geschoven(sec);
            stand.positie = self.klem(add(stand.positie, scale(norm(richting), afstand)), ruimte);
        }
        if let NaAankomst::Statief { overscan, beweging, tempo } = self.na_aankomst {
            let sec = (verstreken - self.tikken) as f32 / TIKKEN_PER_SECONDE as f32;
            stand = gedeeld::ar::studiobeweging(self.naar, overscan, self.van, beweging, tempo, sec);
        }
        stand
    }

    /// Welke stand van de Camerarit de camera op deze tik rijdt, of geen (zonder rit, of nog in
    /// de overgang erheen).
    fn ritplek(&self, tik: u64) -> Option<usize> {
        let rit = self.rit.as_ref()?;
        let verstreken = tik.saturating_sub(self.begin).checked_sub(self.tikken)? as usize;
        let laatste = rit.standen.len() - 1;
        Some(if rit.herhalen && laatste > 0 {
            verstreken % laatste
        } else {
            verstreken.min(laatste)
        })
    }

    /// Waar in de opname van de Camerarit de camera op deze tik is, in seconden.
    fn opname_s(&self, tik: u64) -> Option<f32> {
        let i = self.ritplek(tik)?;
        self.rit.as_ref().map(|r| r.opname_s(i))
    }

    /// De tik vanaf waar de camera stilstaat: aangekomen en uitgeschoven, of de rit uit.
    pub fn stil_na(&self) -> u64 {
        let na = match (&self.rit, self.na_aankomst) {
            (Some(r), _) if r.herhalen => return u64::MAX,
            (Some(r), _) => r.standen.len() as u64 - 1,
            (None, NaAankomst::Stil) => 0,
            (None, NaAankomst::Statief { overscan, beweging, tempo }) => {
                let duur = gedeeld::ar::studiobeweging_duur(self.naar, overscan, self.van, beweging, tempo);
                (duur * TIKKEN_PER_SECONDE as f32).ceil() as u64
            }
            (None, NaAankomst::Schuiven { .. }) => (SCHUIVEN_S * TIKKEN_PER_SECONDE as f32) as u64,
        };
        self.begin + self.tikken + na
    }
}

/// Hoeveel seconden "op volle snelheid" er geschoven is na `sec` seconden: één seconde zacht
/// optrekken, één seconde zacht afremmen, stop na [`SCHUIVEN_S`].
fn geschoven(sec: f32) -> f32 {
    let t = sec.clamp(0.0, SCHUIVEN_S);
    // snelheid loopt lineair op van 0 naar 1 in de eerste seconde en terug in de laatste
    let op = |t: f32| if t < 1.0 { t * t / 2.0 } else { t - 0.5 };
    op(t) - op((t - (SCHUIVEN_S - 1.0)).max(0.0))
}

/// Waar een camera heen gaat: een Standpunt, een opgenomen Camerarit, of een berekende ritbaan
/// (zoals een gerichte beweging naar een Partij of Stoel).
#[derive(Clone, Debug, PartialEq)]
enum Doel {
    Standpunt(Standpunt),
    Rit(Camerarit),
    Baan {
        sleutel: String,
        baan: Ritbaan,
        /// Start meteen op `t = 0` met vloeiend inmengen vanaf de vorige stand (synchroon met
        /// 3D-effecten zoals de Opbouw).
        direct: bool,
    },
}

/// Het aantal zetels van de gekozen coalitie voor deze rol (Voorbeeld of Ether), of 76 bij gebrek.
fn coalitie_zetels(stand: &Stand, voorbeeld: bool) -> u16 {
    let g = if voorbeeld {
        stand.klaar.as_ref().map(|k| &k.graphic).or_else(|| stand.ether.as_ref().map(|e| &e.graphic))
    } else {
        stand.ether.as_ref().map(|e| &e.graphic).or_else(|| stand.klaar.as_ref().map(|k| &k.graphic))
    };
    if let Some(gedeeld::Graphic::Coalitie { partijen, cijfers: Some(c), .. }) = g {
        let drempel = stand.zaalprofiel.meerderheid;
        let telling = match &c.coalitiecontext {
            Some(context) => context.telling(&c.set, partijen, drempel),
            None => gedeeld::coalitie::Telling::van_voor(&c.set, partijen, drempel),
        };
        return telling.zetels as u16;
    }
    stand.zaalprofiel.meerderheid as u16
}

/// De stoelkleuren en de duur per Opbouw-stap in seconden voor `Zaalbeweging::Opbouw`.
fn opbouw_gegevens(stand: &Stand, voorbeeld: bool) -> (Vec<gedeeld::Kleur>, f32, gedeeld::sjabloon::Opbouwwijze) {
    let (kleuren, overgang, snelheid) = if voorbeeld {
        let k = stand
            .klaar
            .as_ref()
            .and_then(|k| k.graphic.stoelkleuren_voor(&stand.zaalprofiel))
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| stand.stoelkleuren.clone());
        let ov = stand
            .klaar
            .as_ref()
            .and_then(|k| stand.sjabloon(&k.graphic.sjabloon_id()))
            .and_then(|s| s.kleurovergang)
            .unwrap_or_else(|| gedeeld::sjabloon::Kleurovergang::standaard(gedeeld::sjabloon::Overgangsvorm::Opbouw));
        (k, ov, stand.stijl.snelheid)
    } else {
        let k = if !stand.stoelkleuren.is_empty() {
            stand.stoelkleuren.clone()
        } else {
            stand
                .ether
                .as_ref()
                .and_then(|e| e.stoelkleuren_in(&stand.zaalprofiel))
                .unwrap_or_default()
        };
        let ov = if stand.kleurovergang.vorm == gedeeld::sjabloon::Overgangsvorm::Opbouw {
            stand.kleurovergang
        } else {
            gedeeld::sjabloon::Kleurovergang::standaard(gedeeld::sjabloon::Overgangsvorm::Opbouw)
        };
        (k, ov, stand.stijl_van_ether().snelheid)
    };
    let per_stap = f32::from(overgang.duur_ms) / 1000.0 * 100.0 / f32::from(snelheid.max(10));
    (kleuren, per_stap, overgang.opbouw)
}

impl Doel {
    /// Het Standpunt of de Camerarit met deze sleutel, of een gerichte beweging naar een Stoel,
    /// Partijblok, Zetelverdeling, Coalitie of boven het paneel.
    fn van_voor(stand: &Stand, letter: &str, voorbeeld: bool) -> Option<Doel> {
        stand
            .standpunt(letter)
            .map(|s| Doel::Standpunt(s.clone()))
            .or_else(|| stand.camerarit_met_opname(letter).map(Doel::Rit))
            .or_else(|| {
                let (beweging, stoel) = Stoelbeweging::uit_doelsleutel(letter)?;
                if beweging.is_rit() {
                    Some(Doel::Baan { sleutel: letter.into(), baan: beweging.baan_in(stoel, &stand.zaalprofiel)?, direct: false })
                } else {
                    Some(Doel::Standpunt(Standpunt {
                        letter: letter.into(),
                        naam: format!("Stoel {}-{}-{}", stoel.vak, stoel.rij, stoel.nummer),
                        vast: true,
                        toets: None,
                        stand: beweging.stand_op_in(stoel, 1.0, &stand.zaalprofiel)?,
                        overgang: CameraOvergang::default(),
                        na_aankomst: NaAankomst::Stil,
                        wereld: Wereld::Zaal,
                        provincie: None,
                    }))
                }
            })
            .or_else(|| {
                let (beweging, van, tot) = Partijbeweging::uit_doelsleutel(letter)?;
                if beweging.is_rit() {
                    Some(Doel::Baan { sleutel: letter.into(), baan: beweging.baan_in(van, tot, &stand.zaalprofiel)?, direct: false })
                } else {
                    let overgang = match beweging {
                        Partijbeweging::Aanschuiven => aanschuif_overgang(),
                        _ => CameraOvergang::default(),
                    };
                    Some(Doel::Standpunt(Standpunt {
                        letter: letter.into(),
                        naam: beweging.naam().into(),
                        vast: true,
                        toets: None,
                        stand: beweging.stand_op_in(van, tot, 1.0, &stand.zaalprofiel)?,
                        overgang,
                        na_aankomst: NaAankomst::Stil,
                        wereld: Wereld::Zaal,
                        provincie: None,
                    }))
                }
            })
            .or_else(|| {
                let beweging = Zaalbeweging::uit_sleutel(letter)?;
                let (baan, direct) = match beweging {
                    Zaalbeweging::Opbouw => {
                        let (kleuren, per_stap, wijze) = opbouw_gegevens(stand, voorbeeld);
                        (Zaalbeweging::baan_voor_opbouw(&kleuren, per_stap, wijze, &stand.zaalprofiel, stand.uitzendmodus), true)
                    }
                    _ => (beweging.baan_in(&stand.zaalprofiel), false),
                };
                Some(Doel::Baan { sleutel: letter.into(), baan, direct })
            })
            .or_else(|| {
                let beweging = Coalitiebeweging::uit_sleutel(letter)?;
                let zetels = coalitie_zetels(stand, voorbeeld);
                Some(Doel::Baan { sleutel: letter.into(), baan: beweging.baan_in(zetels, &stand.zaalprofiel), direct: false })
            })
            .or_else(|| {
                let beweging = Paneelbeweging::uit_sleutel(letter)?;
                Some(Doel::Baan { sleutel: letter.into(), baan: beweging.baan_in(&stand.zaalprofiel), direct: false })
            })
            .or_else(|| {
                stand.zaalprofiel.standpunt(letter).cloned().map(Doel::Standpunt)
            })
    }

    fn van(stand: &Stand, letter: &str) -> Option<Doel> {
        Doel::van_voor(stand, letter, false)
    }

    /// Het Doel voor het beeld van de Ether, of met `voorbeeld` het Voorbeeld: een vast
    /// Kaart-Standpunt van een Provincie staat daar vrij van de Graphic en de legenda in dat
    /// beeld ([`Stand::vrij_kaartstandpunt`]). De Videowand heeft geen Graphic en gebruikt
    /// [`Doel::van`].
    fn in_beeld(stand: &Stand, letter: &str, voorbeeld: bool) -> Option<Doel> {
        Doel::van_voor(stand, letter, voorbeeld).map(|d| match d {
            Doel::Standpunt(s) => Doel::Standpunt(stand.vrij_kaartstandpunt(s, voorbeeld)),
            d => d,
        })
    }

    fn feed(&self) -> Option<u16> {
        let Doel::Standpunt(s) = self else { return None };
        gedeeld::ar::camera_van_sleutel(&s.letter).filter(|_| s.wereld == Wereld::Studio)
    }

    /// De wereld van het doel en op de Kaart de opgetilde Provincie.
    fn wereld(&self) -> (Wereld, Option<Onderdeel>) {
        match self {
            Doel::Standpunt(s) => (s.wereld, s.provincie),
            Doel::Rit(r) => (r.wereld, None),
            Doel::Baan { .. } => (Wereld::Zaal, None),
        }
    }

    /// Het Doel met deze sleutel voor het beeld van de Ether of het Voorbeeld ([`Doel::in_beeld`]),
    /// of anders Standpunt A (dat is er altijd, tenzij de Stand stuk is).
    fn of_a_voor(stand: &Stand, letter: &str, voorbeeld: bool) -> Doel {
        Doel::in_beeld(stand, letter, voorbeeld)
            .unwrap_or_else(|| Doel::Standpunt(standpunt_of_a(stand, "A")))
    }

    fn of_a(stand: &Stand, letter: &str) -> Doel {
        Doel::of_a_voor(stand, letter, false)
    }

    /// De beweging erheen vanaf `van`, en of dat een knip is.
    fn beweging(&self, tik: u64, van: Camerastand, knip: bool, ruimte: &Ruimte) -> (Beweging, bool) {
        let (mut b, knipt) = self.beweging_in_de_zaal(tik, van, knip, ruimte);
        b.kaart = self.wereld().0 != Wereld::Zaal;
        (b, knipt)
    }

    fn beweging_in_de_zaal(&self, tik: u64, van: Camerastand, knip: bool, ruimte: &Ruimte) -> (Beweging, bool) {
        match self {
            Doel::Standpunt(s) => {
                if knip || matches!(s.overgang.soort, OvergangSoort::Knippen | OvergangSoort::Overvloeien) {
                    (Beweging::knip(tik, s.stand, s.na_aankomst), true)
                } else {
                    let mut b = Beweging::overgang(tik, van, s.stand, s.overgang, ruimte);
                    b.na_aankomst = s.na_aankomst;
                    (b, false)
                }
            }
            Doel::Rit(r) => {
                let baan = Arc::new(r.baan());
                let begin = baan.standen[0];
                let knip = knip || r.bijschaving.begin == RitBegin::Knippen;
                let mut b = if knip {
                    Beweging::knip(tik, begin, NaAankomst::Stil)
                } else {
                    Beweging::overgang(tik, van, begin, CameraOvergang::default(), ruimte)
                };
                b.rit = Some(baan);
                (b, knip)
            }
            Doel::Baan { baan, direct, .. } => {
                let baan = Arc::new(baan.clone());
                let begin = baan.standen[0];
                let mut b = if knip {
                    Beweging::knip(tik, begin, NaAankomst::Stil)
                } else if *direct {
                    // de push-in van de Opbouw begint bij Toon meteen op zijn eerste beeld, gelijk
                    // met de Stoelen: inmengen vanaf Standpunt A gaf eerst een rit naar achter
                    Beweging::knip(tik, begin, NaAankomst::Stil)
                } else {
                    Beweging::overgang(tik, van, begin, CameraOvergang::default(), ruimte)
                };
                b.rit = Some(baan);
                (b, knip)
            }
        }
    }

    /// Het beginbeeld van dit Doel voor het Voorbeeld: een Standpunt of het startpunt van een
    /// klaargezette Camerarit (stilstaand, zodat de rit pas bij Take op Live begint; ADR 0005).
    fn beginbeeld(&self, tik: u64) -> Beweging {
        let mut b = self.beginbeeld_in_de_zaal(tik);
        b.kaart = self.wereld().0 != Wereld::Zaal;
        b
    }

    fn beginbeeld_in_de_zaal(&self, tik: u64) -> Beweging {
        match self {
            Doel::Standpunt(s) => Beweging::knip(tik, s.stand, NaAankomst::Stil),
            Doel::Rit(r) => {
                let baan = r.baan();
                Beweging::knip(tik, baan.standen[0], NaAankomst::Stil)
            }
            Doel::Baan { baan, .. } => Beweging::knip(tik, baan.standen[0], NaAankomst::Stil),
        }
    }
}

/// Eén camera: wat hij doet en hoe vaak hij al knipte.
#[derive(Clone, Debug, PartialEq)]
pub struct Spoor {
    pub beweging: Beweging,
    /// Met de Vrije camera gaat de beweging niet op: dan staat de camera waar deze hem zet.
    pub vrij: Option<VrijeCamera>,
    pub snede: u32,
    /// De wereld waarin de camera staat, en op de Kaart de opgetilde Provincie.
    pub wereld: Wereld,
    pub provincie: Option<Onderdeel>,
    /// In de studio: de camera met bewegend beeld.
    pub feed: Option<u16>,
}

impl Spoor {
    fn stand(&self, tik: u64, ruimte: &Ruimte) -> Camerastand {
        match &self.vrij {
            Some(v) => v.stand,
            None => self.beweging.stand_op(tik, ruimte),
        }
    }

    fn punt(&self, tik: u64, ruimte: &Ruimte) -> Camerapunt {
        Camerapunt {
            stand: self.stand(tik, ruimte),
            snede: self.snede,
            wereld: self.wereld,
            provincie: self.provincie,
            feed: self.feed,
        }
    }

    /// Naar een Standpunt of Camerarit, vanaf `van`. Naar een andere wereld knipt de camera
    /// altijd; het overvloeien doet de Renderer (ADR 0005).
    fn ga_naar(&mut self, tik: u64, van: Camerastand, doel: &Doel, knip: bool, ruimte: &Ruimte) {
        let (wereld, provincie) = doel.wereld();
        let knip = knip || wereld != self.wereld;
        let (beweging, knipt) = doel.beweging(tik, van, knip, ruimte);
        self.beweging = beweging;
        self.vrij = None;
        self.wereld = wereld;
        self.provincie = provincie;
        self.feed = doel.feed();
        if knipt {
            self.snede = self.snede.wrapping_add(1);
        }
    }

    /// Dezelfde studiocamera opnieuw, bijvoorbeeld bij Take van een andere Provincie: het kader
    /// springt niet terug. Een lopende zoom loopt door, en een andere beweging begint vanaf hier.
    /// Geeft `false` als dat niet kan, zoals na de Vrije camera.
    fn blijf_op_statief(&mut self, tik: u64, van: Camerastand, doel: &Doel) -> bool {
        let Doel::Standpunt(s) = doel else { return false };
        let kan = self.vrij.is_none() && s.wereld == Wereld::Studio && self.wereld == s.wereld && self.beweging.naar == s.stand;
        if kan && self.beweging.na_aankomst != s.na_aankomst {
            self.beweging = Beweging { van, kaart: self.beweging.kaart, ..Beweging::knip(tik, s.stand, s.na_aankomst) };
        }
        kan
    }

    /// Meteen op het beginbeeld van een Doel, zoals het Voorbeeld van een klaargezette Graphic.
    fn knip_naar_begin(&mut self, tik: u64, doel: &Doel) {
        (self.wereld, self.provincie) = doel.wereld();
        self.feed = doel.feed();
        self.beweging = doel.beginbeeld(tik);
        self.vrij = None;
        self.snede = self.snede.wrapping_add(1);
    }

    /// Een stap van de Vrije camera, in de wereld waar hij staat.
    fn stap_vrij(&mut self, stuur: &Stuur, ruimte: &Ruimte) {
        let ruimte = (self.wereld != Wereld::Kaart).then_some(ruimte);
        if let Some(v) = &mut self.vrij {
            v.stap(stuur, ruimte);
            if let (Wereld::Studio, NaAankomst::Statief { overscan, .. }) = (self.wereld, self.beweging.na_aankomst) {
                v.stand = gedeeld::ar::op_statief(self.beweging.naar, overscan, v.stand);
            }
        }
    }

    /// Vanaf hier met de gamepad.
    fn maak_vrij(&mut self, tik: u64, ruimte: &Ruimte) {
        let hier = self.stand(tik, ruimte);
        self.vrij = Some(VrijeCamera::nieuw(hier));
    }
}

/// Waar het Voorbeeld zijn camera vandaan haalt.
#[derive(Clone, Debug, PartialEq)]
enum Voorbeeldbron {
    /// De Vrije camera staat aan, of de camera blijft staan bij de klaargezette Graphic
    /// ([`BLIJF`]): het Voorbeeld toont de camera van de Ether.
    Ether,
    /// Het Standpunt of de Camerarit van de klaargezette Graphic (of zonder Graphic dat van de
    /// Ether).
    Doel(Doel),
    /// Wat de Regie liet afspelen ("Probeer in Voorbeeld", of na een opname).
    Proef,
    /// Oefenen: de gamepad stuurt het Voorbeeld.
    Oefenen,
}

/// Het langste dat de server opneemt, in tikken.
const OPNAME_MAX: usize = (OPNAME_MAX_S * TIKKEN_PER_SECONDE as f32) as usize;

/// Rekent de camera's van de Ether en het Voorbeeld uit, tik na tik.
#[derive(Clone, Debug)]
pub struct Cameraregie {
    uitzendmodus: gedeeld::Uitzendmodus,
    ruimte: Ruimte,
    ether: Spoor,
    voorbeeld: Spoor,
    /// De keuze waar het spoor van de Ether nu bij hoort.
    keuze: Camerakeuze,
    bron: Voorbeeldbron,
    /// Het volgnummer van het laatste verzoek om af te spelen dat het Voorbeeld begon.
    laatste_proef: Option<u64>,
    /// De opname die loopt: wanneer hij begon, en de standen van het Voorbeeld tot nu.
    opname: Option<(u64, Vec<[f32; 6]>)>,
    /// De camera van de Videowand in Provinciale Staten, met het Kaart-Standpunt waar hij heen
    /// gaat. Hij zoomt zoals de Kaart-Standpunten van de Ether.
    videowand: Option<(String, Spoor)>,
}

impl Cameraregie {
    /// Begint met de camera van de Ether op het gekozen Standpunt, zonder overgang.
    pub fn nieuw(stand: &Stand, tik: u64, ruimte: Ruimte) -> Self {
        let mut ether = Spoor {
            beweging: Beweging::knip(tik, standpunt_of_a(stand, "A").stand, NaAankomst::Stil),
            vrij: None,
            snede: 0,
            wereld: Wereld::Zaal,
            provincie: None,
            feed: None,
        };
        let doel = Doel::of_a(stand, &stand.camera.standpunt);
        let van = ether.stand(tik, &ruimte);
        ether.ga_naar(tik, van, &doel, true, &ruimte);
        ether.snede = 0;
        if stand.camera.vrij {
            ether.maak_vrij(tik, &ruimte);
        }
        let mut regie = Cameraregie {
            uitzendmodus: stand.uitzendmodus,
            ruimte,
            voorbeeld: ether.clone(),
            ether,
            keuze: stand.camera.clone(),
            bron: Voorbeeldbron::Ether,
            // wat de Regie voor de herstart liet afspelen, speelt niet opnieuw
            laatste_proef: stand.camera.proef.as_ref().map(|p| p.sinds),
            opname: None,
            videowand: None,
        };
        regie.volg_voorbeeld(stand, tik);
        regie.volg_videowand(stand, tik);
        regie
    }

    /// De Videowand volgt zijn eigen Kaart-Standpunt (in stand Meerderheid heel Nederland). De
    /// eerste keer staat hij er meteen (ADR 0001); daarna zoomt hij erheen.
    fn volg_videowand(&mut self, stand: &Stand, tik: u64) {
        if stand.uitzendmodus != gedeeld::Uitzendmodus::ProvincialeStaten {
            self.videowand = None;
            return;
        }
        let w = &stand.videowand;
        let letter = if w.stand == gedeeld::videowand::Wandstand::Meerderheid { kaart::NEDERLAND } else { w.standpunt.as_str() };
        let doel = Doel::van(stand, letter)
            .filter(|d| d.wereld().0 == Wereld::Kaart)
            .or_else(|| Doel::van(stand, kaart::NEDERLAND));
        let Some(doel) = doel else { return };
        match &mut self.videowand {
            Some((huidig, _)) if huidig == letter => {}
            Some((huidig, spoor)) => {
                let van = spoor.stand(tik, &self.ruimte);
                spoor.ga_naar(tik, van, &doel, false, &self.ruimte);
                *huidig = letter.into();
            }
            None => {
                let mut spoor = self.ether.clone();
                spoor.knip_naar_begin(tik, &doel);
                self.videowand = Some((letter.into(), spoor));
            }
        }
    }

    /// Neemt een nieuwe Stand over vanaf deze tik.
    pub fn volg(&mut self, stand: &Stand, tik: u64) {
        if self.uitzendmodus != stand.uitzendmodus {
            let snede_ether = self.ether.snede;
            let snede_voorbeeld = self.voorbeeld.snede;
            *self = Self::nieuw(stand, tik, Ruimte::van_profiel(&stand.zaalprofiel));
            self.ether.snede = snede_ether + 1;
            self.voorbeeld.snede = snede_voorbeeld + 1;
            return;
        }
        self.volg_videowand(stand, tik);
        let (oud, nieuw) = (&self.keuze, &stand.camera);
        let ander_standpunt =
            (&oud.standpunt, oud.knip, oud.sinds) != (&nieuw.standpunt, nieuw.knip, nieuw.sinds);
        let zelfde_camera = oud.standpunt == nieuw.standpunt;
        let vrij_anders = oud.vrij != nieuw.vrij;
        self.keuze = nieuw.clone();
        if ander_standpunt && let Some(doel) = Doel::in_beeld(stand, &stand.camera.standpunt, false) {
            let van = self.ether.stand(tik, &self.ruimte);
            if !(zelfde_camera && self.ether.blijf_op_statief(tik, van, &doel)) {
                self.ether.ga_naar(tik, van, &doel, stand.camera.knip, &self.ruimte);
            }
        }
        if vrij_anders || ander_standpunt {
            if stand.camera.vrij {
                let van = self.ether.stand(tik, &self.ruimte);
                self.ether
                    .vrij
                    .get_or_insert_with(|| VrijeCamera::nieuw(van))
                    .stuurbaar = true;
            } else if let Some(v) = &mut self.ether.vrij {
                v.stuurbaar = false;
            }
        }
        self.volg_voorbeeld(stand, tik);
    }

    /// Het Voorbeeld toont de klaargezette Graphic vanaf haar eigen Standpunt of Camerarit;
    /// zonder klaargezette Graphic dat van de Ether. Het knipt er meteen heen. Met de Vrije
    /// camera aan toont het die camera, tijdens Oefenen wat de gamepad doet, en speelt de Regie
    /// iets af, dan dat (vanaf waar de Ether staat).
    fn volg_voorbeeld(&mut self, stand: &Stand, tik: u64) {
        let c = &stand.camera;
        match (&c.opname, &self.opname) {
            (Some(o), Some((sinds, _))) if *sinds == o.sinds => {}
            (Some(o), _) => self.opname = Some((o.sinds, Vec::new())),
            (None, _) => self.opname = None,
        }
        if c.vrij {
            if self.bron != Voorbeeldbron::Ether {
                self.voorbeeld.snede = self.voorbeeld.snede.wrapping_add(1);
                self.bron = Voorbeeldbron::Ether;
            }
            return;
        }
        if self.bron == Voorbeeldbron::Ether {
            // vanaf hier rekent het Voorbeeld zelf, vanaf waar de Ether nu is
            self.voorbeeld.beweging = self.ether.beweging.clone();
            self.voorbeeld.vrij = self.ether.vrij.clone();
            self.voorbeeld.wereld = self.ether.wereld;
            self.voorbeeld.provincie = self.ether.provincie;
        }
        if let Some(p) = c.proef.as_ref().filter(|p| self.laatste_proef != Some(p.sinds)) {
            self.laatste_proef = Some(p.sinds);
            if let Some(doel) = Doel::in_beeld(stand, &p.letter, true) {
                let van = self.ether.stand(tik, &self.ruimte);
                // het Voorbeeld springt naar waar de Ether staat
                self.voorbeeld.snede = self.voorbeeld.snede.wrapping_add(1);
                self.voorbeeld.wereld = self.ether.wereld;
                self.voorbeeld.ga_naar(tik, van, &doel, false, &self.ruimte);
                self.bron = Voorbeeldbron::Proef;
            }
        }
        let speelt_af = self.bron == Voorbeeldbron::Proef && c.proef.is_some();
        if c.opname.is_some() || (c.oefenen && !speelt_af) {
            if self.bron != Voorbeeldbron::Oefenen {
                self.voorbeeld.maak_vrij(tik, &self.ruimte);
                self.bron = Voorbeeldbron::Oefenen;
            }
            return;
        }
        if speelt_af {
            return;
        }
        // Los klaargezette camera (ZetCameraKlaar, ADR 0005) gaat voor; anders de klaargezette Graphic.
        let letter: std::borrow::Cow<'_, str> = if let Some(l) = c.klaar_standpunt.as_deref() {
            std::borrow::Cow::Borrowed(l)
        } else if let Some(k) = stand.klaar.as_ref() {
            k.standpunt()
        } else {
            std::borrow::Cow::Borrowed(c.standpunt.as_str())
        };
        // blijft de camera staan, dan toont het Voorbeeld de Ether; dezelfde studiocamera houdt bij
        // Take ook haar kader ([`Spoor::blijf_op_statief`])
        let zelfde_studiocamera = letter == c.standpunt && self.ether.wereld == Wereld::Studio && self.ether.vrij.is_none();
        if letter == BLIJF || zelfde_studiocamera {
            if self.bron != Voorbeeldbron::Ether {
                self.voorbeeld.snede = self.voorbeeld.snede.wrapping_add(1);
                self.bron = Voorbeeldbron::Ether;
            }
            return;
        }
        let doel = Doel::of_a_voor(stand, &letter, true);
        if self.bron != Voorbeeldbron::Doel(doel.clone()) {
            self.voorbeeld.knip_naar_begin(tik, &doel);
            self.bron = Voorbeeldbron::Doel(doel);
        }
    }

    /// Rekent de Vrije camera (of tijdens Oefenen de camera van het Voorbeeld) één tik verder
    /// met wat de gamepad nu doet, en neemt op. Roep dit elke tik aan, vóór
    /// [`Cameraregie::beeld`] van dezelfde tik.
    pub fn stap(&mut self, tik: u64, stuur: &Stuur) {
        self.ether.stap_vrij(stuur, &self.ruimte);
        if self.keuze.oefenen {
            // speelt het Voorbeeld iets af, dan neemt de stick het over vanaf waar het is
            if self.bron == Voorbeeldbron::Proef && stuur.stuurt() {
                self.voorbeeld.maak_vrij(tik, &self.ruimte);
                self.bron = Voorbeeldbron::Oefenen;
            }
            self.voorbeeld.stap_vrij(stuur, &self.ruimte);
        }
        if let Some((_, punten)) = &mut self.opname
            && punten.len() < OPNAME_MAX
        {
            punten.push(als_opnamepunt(&self.voorbeeld.stand(tik, &self.ruimte)));
        }
    }

    /// De camera's op deze tik.
    pub fn beeld(&self, tik: u64) -> Camerabeeld {
        let ether = self.ether.punt(tik, &self.ruimte);
        let (voorbeeld, voorbeeld_rit) = match self.bron {
            Voorbeeldbron::Ether => (
                Camerapunt {
                    snede: self.voorbeeld.snede,
                    ..ether
                },
                None,
            ),
            _ => (
                self.voorbeeld.punt(tik, &self.ruimte),
                self.voorbeeld.vrij.is_none().then(|| self.voorbeeld.beweging.opname_s(tik)).flatten(),
            ),
        };
        Camerabeeld {
            tik,
            ether,
            voorbeeld,
            opname: self.opname.as_ref().map(|(_, p)| p.len() as u32),
            voorbeeld_rit,
            videowand: self.videowand.as_ref().map(|(_, s)| s.punt(tik, &self.ruimte)),
        }
    }

    pub fn ether(&self) -> &Spoor {
        &self.ether
    }

    /// Of de gamepad nu het Voorbeeld stuurt: dan is dat "de camera van nu".
    pub fn oefent(&self) -> bool {
        self.keuze.oefenen
    }

    /// Wat er tot nu toe is opgenomen, of niets als er geen opname loopt.
    pub fn opname(&self) -> Option<&[[f32; 6]]> {
        self.opname.as_ref().map(|(_, p)| p.as_slice())
    }
}

/// Het Standpunt met deze letter, of anders A (dat is er altijd, tenzij de Stand stuk is).
fn standpunt_of_a(stand: &Stand, letter: &str) -> Standpunt {
    stand
        .standpunt(letter)
        .or_else(|| stand.standpunt("A"))
        .cloned()
        .unwrap_or_else(|| Standpunt::vaste().swap_remove(0))
}

/// Het verschil tussen twee hoeken, tussen -pi en pi.
fn kortste_hoek(d: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    (d + PI).rem_euclid(TAU) - PI
}

fn add(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn scale(a: [f32; 3], f: f32) -> [f32; 3] {
    [a[0] * f, a[1] * f, a[2] * f]
}
fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn len(a: [f32; 3]) -> f32 {
    dot(a, a).sqrt()
}
fn norm(a: [f32; 3]) -> [f32; 3] {
    let l = len(a);
    if l > 1e-6 {
        scale(a, 1.0 / l)
    } else {
        [0.0; 3]
    }
}
fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    add(a, scale(sub(b, a), t))
}

#[cfg(test)]
mod tests {
    use super::*;
    use gedeeld::ar::{Arbeeld, Studiobeweging};
    use gedeeld::camera::{aanschuif_stand, shot_op_stoel};
    use gedeeld::zaalkaart::{HANGLAMPEN, STOELPLEKKEN};
    use gedeeld::{Graphic, Herkomst, Opdracht};

    const T: u64 = TIKKEN_PER_SECONDE as u64;

    #[test]
    fn de_camera_volgt_een_rechthoekig_zaalprofiel() {
        let profiel = Arc::new(Zaalprofiel::uit_json(include_str!("../../../zaal/tests/afwijkend.json")).unwrap());
        let ruimte = Ruimte::van_profiel(&profiel);
        assert_eq!(ruimte.klem([5.0, 3.5, -6.0]), [4.0, 2.8, -5.0]);
        assert!(ruimte.bevat([3.9, 1.3, -4.9], 0.0));
        assert!(ruimte.bevat([1.0, 5.0, 8.0], 0.0));
        let mut stand = Stand::default();
        stand.gebruik_zaalprofiel(profiel);
        assert_eq!(stand.camerastand_van("A").unwrap().positie, [1.0, 5.0, 8.0]);
        let mut regie = Cameraregie::nieuw(&stand, 0, ruimte);
        assert_eq!(regie.beeld(0).ether.stand.positie, [1.0, 5.0, 8.0]);
        stand.camera.standpunt = "Q".into();
        stand.camera.knip = true;
        regie.volg(&stand, 1);
        assert_eq!(regie.beeld(1).ether.stand.positie, [1.0, 1.4, 1.0]);
        assert_eq!(regie.beeld(101).ether.stand.positie, [3.0, 1.4, 1.0]);
    }

    fn ruimte() -> Ruimte {
        Ruimte::zaal()
    }

    /// Voert een Opdracht uit met het volgende volgnummer.
    fn doe(stand: &mut Stand, volgnummer: &mut u64, o: Opdracht) {
        *volgnummer += 1;
        let h = Herkomst {
            door: "Proef",
            volgnummer: *volgnummer,
            tijd_ms: 0,
        };
        stand.voer_uit(&o, &h).unwrap();
    }

    fn kies(letter: &str, knip: bool) -> Opdracht {
        Opdracht::KiesStandpunt {
            letter: letter.into(),
            knip,
        }
    }

    fn standpunt(stand: &Stand, letter: &str) -> Camerastand {
        stand.standpunt(letter).unwrap().stand
    }

    fn ongeveer(a: Camerastand, b: Camerastand) -> bool {
        let d = (0..3)
            .map(|i| (a.positie[i] - b.positie[i]).abs())
            .fold(0.0, f32::max);
        d < 1e-4
            && kortste_hoek(a.draai - b.draai).abs() < 1e-4
            && (a.helling - b.helling).abs() < 1e-4
            && (a.beeldhoek - b.beeldhoek).abs() < 1e-4
    }

    /// Ligt de camera ergens onder of naast een hanglamp, dan blijft hij er minstens 40 cm onder.
    fn onder_de_lampen(p: [f32; 3]) -> bool {
        HANGLAMPEN.iter().all(|l| {
            let naast = ((p[0] - l.x).powi(2) + (p[2] - l.z).powi(2)).sqrt() > l.straal + 0.5;
            naast || p[1] < l.onderkant - 0.4
        })
    }

    #[test]
    fn het_plafond_van_de_ruimte_ligt_onder_alle_hanglampen() {
        assert_eq!(HANGLAMPEN.len(), 18);
        for l in HANGLAMPEN {
            assert!(ruimte().plafond <= l.onderkant - 0.4, "{l:?}");
        }
    }

    #[test]
    fn de_vaste_standpunten_staan_in_de_ruimte() {
        for s in Standpunt::vaste() {
            assert!(
                ruimte().bevat(s.stand.positie, 0.0),
                "{} {:?}",
                s.letter,
                s.stand.positie
            );
        }
    }

    #[test]
    fn klem_houdt_de_camera_binnen_wanden_vloer_en_plafond() {
        for p in [
            [0.0, 9.0, -5.0],
            [20.0, 3.0, -2.0],
            [11.5, 3.0, 2.0],
            [0.0, 0.2, -11.0],
            [0.0, 3.0, 9.0],
        ] {
            let k = ruimte().klem(p);
            assert!(ruimte().bevat(k, -1e-4), "{p:?} -> {k:?}");
        }
        let binnen = [1.0, 3.0, -4.0];
        assert_eq!(ruimte().klem(binnen), binnen);
    }

    #[test]
    fn elke_route_tussen_vaste_standpunten_blijft_in_de_ruimte_en_onder_de_lampen() {
        let vaste = Standpunt::vaste();
        for a in &vaste {
            for b in &vaste {
                let route = Route::boog(a.stand.positie, b.stand.positie, &ruimte());
                for i in 0..=200 {
                    let p = ruimte().klem(route.punt(i as f32 / 200.0));
                    assert!(
                        ruimte().bevat(p, -1e-4),
                        "{} naar {}: {p:?}",
                        a.letter,
                        b.letter
                    );
                    assert!(
                        onder_de_lampen(p),
                        "{} naar {}: {p:?} tegen een lamp",
                        a.letter,
                        b.letter
                    );
                }
            }
        }
    }

    #[test]
    fn het_shot_van_elke_stoel_blijft_in_de_ruimte_met_de_stoel_links_van_de_kaart() {
        use gedeeld::Stoel;
        use gedeeld::camera::shot_op_stoel;
        // de Persoonskaart begint op x 1166 van 1920: rechts daarvan zit de Stoel achter de kaart
        let kaart = 1166.0 / 960.0 - 1.0;
        let a = Standpunt::vaste()[0].stand.positie;
        for (i, stoel) in Stoel::alle().enumerate() {
            let s = shot_op_stoel(stoel).expect("elke Stoel heeft een shot");
            assert!(ruimte().bevat(s.positie, 0.05), "Stoel {stoel:?}: {:?}", s.positie);
            assert!(onder_de_lampen(s.positie), "Stoel {stoel:?} tegen een lamp");
            let [x, y] = s.in_beeld(STOELPLEKKEN[i]).expect("de Stoel ligt voor de camera");
            assert!((-0.85..kaart - 0.15).contains(&x), "Stoel {stoel:?} niet links in beeld: x {x}");
            assert!((-0.6..0.6).contains(&y), "Stoel {stoel:?} te hoog of te laag in beeld: y {y}");
            // schuin van voren: de camera staat aan de kant van het midden van de Zaal, waar het
            // Kamerlid naartoe kijkt
            let p = STOELPLEKKEN[i];
            let voor = (s.positie[0] - p[0]) * -p[0] + (s.positie[2] - p[2]) * -p[2];
            assert!(voor > 0.0, "Stoel {stoel:?}: camera achter de Stoel");
            // de weg ernaartoe vanaf Totaal vanaf voorzitter blijft in de ruimte
            let route = Route::boog(a, s.positie, &ruimte());
            for t in 0..=50 {
                let p = ruimte().klem(route.punt(t as f32 / 50.0));
                assert!(onder_de_lampen(p), "Stoel {stoel:?}: route tegen een lamp bij {p:?}");
            }
        }
        assert!(shot_op_stoel(Stoel { vak: 7, rij: 1, nummer: 1 }).is_none());
    }

    #[test]
    fn een_persoonskaart_beweegt_de_camera_in_twee_seconden_naar_het_shot_van_de_stoel() {
        use gedeeld::Stoel;
        use gedeeld::camera::shot_op_stoel;
        use gedeeld::kamer::{Foto, Fractie, Kamerlid};
        use gedeeld::persoonskaart::{Extra, Wie};
        use gedeeld::stoelenplan::{Bezetting, Stoelenplan};
        let mut stand = Stand::default();
        let mut v = 0;
        // VOORBEELDGEGEVENS: een verzonnen Kamerlid op Stoel 4-5-2
        let lid = Kamerlid {
            id: "proef".into(),
            roepnaam: "Proef".into(),
            initialen: "P.".into(),
            tussenvoegsel: None,
            achternaam: "Persoon".into(),
            fractie: "f".into(),
            zetel: "z".into(),
            fractievoorzitter: false,
            van: "2025-11-12".into(),
            geboortedatum: None,
            geboorteplaats: None,
            woonplaats: None,
            foto: Foto::Geen,
            in_de_kamer_sinds: None,
            kieslijst: None,
        };
        let fractie = Fractie { id: "f".into(), afkorting: "F".into(), naam: "F".into(), zetels: 1 };
        doe(&mut stand, &mut v, Opdracht::LeesKamer {
            opgehaald: "nu".into(),
            peildatum: "2026-11-22".into(),
            kamerleden: vec![lid],
            fracties: vec![fractie],
        });
        let stoel = Stoel { vak: 4, rij: 5, nummer: 2 };
        let stoelenplan = Stoelenplan {
            kamerperiode: "2025".into(),
            bron: String::new(),
            stoelen: vec![Bezetting { vak: 4, rij: 5, nummer: 2, kamerlid: Some("proef".into()), naam: String::new() }],
        };
        doe(&mut stand, &mut v, Opdracht::LeesStoelenplan { bestand: "proef".into(), stoelenplan });
        let mut regie = Cameraregie::nieuw(&stand, 0, ruimte());
        let graphic = Graphic::Persoonskaart {
            wie: Wie::Kamerlid { id: "proef".into() },
            regel: String::new(),
            extra: Extra::default(),
            gegevens: None,
        };
        doe(&mut stand, &mut v, Opdracht::ZetKlaar { graphic, standpunt: None });
        regie.volg(&stand, 10);
        let shot = shot_op_stoel(stoel).unwrap();
        // het Voorbeeld knipt naar het shot, de Ether blijft tot Toon
        assert!(ongeveer(regie.beeld(10).voorbeeld.stand, shot));
        doe(&mut stand, &mut v, Opdracht::Toon { versie: None });
        regie.volg(&stand, 20);
        let halverwege = regie.beeld(20 + T).ether.stand;
        assert!(!ongeveer(halverwege, shot) && !ongeveer(halverwege, standpunt(&stand, "A")));
        assert!(ongeveer(regie.beeld(20 + 2 * T).ether.stand, shot));
        assert!(ongeveer(regie.beeld(20 + 30 * T).ether.stand, shot), "daarna staat hij stil");
    }

    #[test]
    fn van_de_studio_glijdt_de_camera_zonder_sprong_de_zaal_in() {
        use gedeeld::Stoel;
        let a = Standpunt::vaste()[0].stand.positie;
        assert!(a[1] > 5.2 && a[2] > ruimte().voor_diepte, "A staat in de studio: {a:?}");
        let mut doelen: Vec<[f32; 3]> = Standpunt::vaste().iter().map(|s| s.stand.positie).collect();
        doelen.extend(Stoel::alle().filter_map(|s| shot_op_stoel(s).map(|s| s.positie)));
        // Totaal boven het paneel staat ook in de studio
        let paneel = gedeeld::camera::boven_het_paneel().positie;
        assert!(ruimte().bevat(paneel, 0.0), "Totaal boven het paneel in de ruimte: {paneel:?}");
        doelen.push(paneel);
        for doel in doelen {
            for (van, naar) in [(a, doel), (doel, a)] {
                let route = Route::boog(van, naar, &ruimte());
                let n = 400;
                let punten: Vec<[f32; 3]> = (0..=n).map(|i| ruimte().klem(route.punt(i as f32 / n as f32))).collect();
                // stappen van een vierhonderdste van de route, nooit een sprong
                let stap = len(sub(naar, van)) / n as f32;
                for w in punten.windows(2) {
                    let d = len(sub(w[1], w[0]));
                    assert!(d < 4.0 * stap + 0.01, "{van:?} naar {naar:?}: sprong van {d} m bij {:?}", w[0]);
                }
                assert!(punten.iter().all(|p| onder_de_lampen(*p)), "{van:?} naar {naar:?} tegen een lamp");
            }
        }
    }

    #[test]
    fn de_route_van_a_naar_g_is_een_boog() {
        let vaste = Standpunt::vaste();
        let (a, g) = (vaste[0].stand.positie, vaste[4].stand.positie);
        let route = Route::boog(a, g, &ruimte());
        let midden = route.punt(0.5);
        let recht = lerp3(a, g, 0.5);
        assert!(
            len(sub(midden, recht)) > 0.3,
            "geen boog: {midden:?} tegen {recht:?}"
        );
    }

    #[test]
    fn kies_standpunt_beweegt_in_twee_seconden_met_zachte_start_en_stop() {
        let mut stand = Stand::default();
        let mut v = 0;
        let mut regie = Cameraregie::nieuw(&stand, 0, ruimte());
        let a = standpunt(&stand, "A");
        assert!(ongeveer(regie.beeld(0).ether.stand, a));

        doe(&mut stand, &mut v, kies("G", false));
        regie.volg(&stand, 100);
        let g = standpunt(&stand, "G");
        let snede = regie.beeld(100).ether.snede;
        assert!(
            ongeveer(regie.beeld(100).ether.stand, a),
            "begint waar hij was"
        );
        // zacht starten: na 1 tik nog bijna niets bewogen
        let p1 = regie.beeld(101).ether.stand.positie;
        assert!(len(sub(p1, a.positie)) < 0.01);
        let halverwege = regie.beeld(100 + T).ether.stand;
        assert!(!ongeveer(halverwege, a) && !ongeveer(halverwege, g));
        assert!(
            ongeveer(regie.beeld(100 + 2 * T).ether.stand, g),
            "na 2 s aangekomen"
        );
        assert!(
            ongeveer(regie.beeld(100 + 10 * T).ether.stand, g),
            "daarna stil"
        );
        assert_eq!(
            regie.beeld(100 + 2 * T).ether.snede,
            snede,
            "bewegen is geen knip"
        );
    }

    #[test]
    fn shift_met_de_letter_knipt_meteen() {
        let mut stand = Stand::default();
        let mut v = 0;
        let mut regie = Cameraregie::nieuw(&stand, 0, ruimte());
        let snede = regie.beeld(0).ether.snede;
        doe(&mut stand, &mut v, kies("D", true));
        regie.volg(&stand, 50);
        assert!(ongeveer(
            regie.beeld(50).ether.stand,
            standpunt(&stand, "D")
        ));
        assert_eq!(regie.beeld(50).ether.snede, snede + 1);
    }

    #[test]
    fn een_standpunt_dat_knippen_heeft_knipt_ook_zonder_shift() {
        let mut stand = Stand::default();
        stand.standpunten[5].overgang.soort = OvergangSoort::Knippen;
        let mut v = 0;
        let mut regie = Cameraregie::nieuw(&stand, 0, ruimte());
        doe(&mut stand, &mut v, kies("H", false));
        regie.volg(&stand, 10);
        assert!(ongeveer(
            regie.beeld(10).ether.stand,
            standpunt(&stand, "H")
        ));
    }

    #[test]
    fn de_duur_van_het_standpunt_telt() {
        let mut stand = Stand::default();
        stand.standpunten[1].overgang.duur_s = 0.5;
        let mut v = 0;
        let mut regie = Cameraregie::nieuw(&stand, 0, ruimte());
        doe(&mut stand, &mut v, kies("S", false));
        regie.volg(&stand, 0);
        assert!(!ongeveer(
            regie.beeld(T / 2 - 1).ether.stand,
            standpunt(&stand, "S")
        ));
        assert!(ongeveer(
            regie.beeld(T / 2).ether.stand,
            standpunt(&stand, "S")
        ));
    }

    #[test]
    fn langzaam_schuiven_stopt_na_twintig_seconden() {
        let mut stand = Stand::default();
        stand.standpunten[4].na_aankomst = NaAankomst::Schuiven {
            richting: [1.0, 0.0, 0.0],
            cm_per_s: 4.0,
        };
        let mut v = 0;
        let mut regie = Cameraregie::nieuw(&stand, 0, ruimte());
        doe(&mut stand, &mut v, kies("G", true));
        regie.volg(&stand, 0);
        let x = |tik: u64| regie.beeld(tik).ether.stand.positie[0];
        let begin = x(0);
        // ongeveer 4 cm per seconde, in één richting
        let per_s = x(11 * T) - x(10 * T);
        assert!((per_s - 0.04).abs() < 1e-3, "{per_s}");
        assert!(x(5 * T) > begin && x(15 * T) > x(5 * T));
        // na 20 s stil: 19 s op volle snelheid
        assert!(
            (x(20 * T) - begin - 0.76).abs() < 1e-3,
            "{}",
            x(20 * T) - begin
        );
        assert_eq!(x(20 * T), x(60 * T));
    }

    #[test]
    fn bij_blijf_volgt_het_voorbeeld_de_ether_en_toon_beweegt_niets() {
        let mut stand = Stand::default();
        let mut v = 0;
        let mut regie = Cameraregie::nieuw(&stand, 0, ruimte());
        // de Ether rijdt naar D terwijl de Graphic klaarstaat
        doe(&mut stand, &mut v, kies("D", false));
        regie.volg(&stand, 0);
        let graphic = Graphic::Titelkaart {
            kop: "Voorbeeldgegevens".into(),
            regel: String::new(),
        };
        doe(
            &mut stand,
            &mut v,
            Opdracht::ZetKlaar {
                graphic,
                standpunt: Some(BLIJF.into()),
            },
        );
        regie.volg(&stand, T / 2);
        for tik in [T / 2, T, 3 * T] {
            let beeld = regie.beeld(tik);
            assert!(ongeveer(beeld.voorbeeld.stand, beeld.ether.stand), "tik {tik}");
        }
        assert!(!ongeveer(regie.beeld(T / 2).ether.stand, standpunt(&stand, "D")));

        doe(&mut stand, &mut v, Opdracht::Toon { versie: None });
        regie.volg(&stand, T);
        assert_eq!(stand.camera.standpunt, "D");
        // de rit naar D loopt gewoon door, zonder snede
        let snede = regie.beeld(T).ether.snede;
        assert!(ongeveer(regie.beeld(3 * T).ether.stand, standpunt(&stand, "D")));
        assert_eq!(regie.beeld(3 * T).ether.snede, snede);
    }

    #[test]
    fn een_nieuwe_graphic_tonen_beweegt_de_camera_naar_haar_standpunt() {
        let mut stand = Stand::default();
        let mut v = 0;
        let mut regie = Cameraregie::nieuw(&stand, 0, ruimte());
        let graphic = Graphic::Titelkaart {
            kop: "Voorbeeldgegevens".into(),
            regel: String::new(),
        };
        doe(
            &mut stand,
            &mut v,
            Opdracht::ZetKlaar {
                graphic,
                standpunt: Some("F".into()),
            },
        );
        regie.volg(&stand, 10);
        // het Voorbeeld knipt naar het Standpunt van de klaargezette Graphic, de Ether blijft
        assert!(ongeveer(
            regie.beeld(10).voorbeeld.stand,
            standpunt(&stand, "F")
        ));
        assert!(ongeveer(
            regie.beeld(10).ether.stand,
            standpunt(&stand, "A")
        ));

        doe(&mut stand, &mut v, Opdracht::Toon { versie: None });
        regie.volg(&stand, 20);
        assert_eq!(stand.camera.standpunt, "F");
        assert!(ongeveer(
            regie.beeld(20 + 2 * T).ether.stand,
            standpunt(&stand, "F")
        ));
    }

    #[test]
    fn bijwerken_met_een_ander_standpunt_beweegt_de_camera_mee() {
        let mut stand = Stand::default();
        let mut v = 0;
        let graphic = Graphic::Titelkaart {
            kop: "Voorbeeldgegevens".into(),
            regel: String::new(),
        };
        doe(
            &mut stand,
            &mut v,
            Opdracht::ZetKlaar {
                graphic: graphic.clone(),
                standpunt: Some("S".into()),
            },
        );
        doe(&mut stand, &mut v, Opdracht::Toon { versie: None });
        let id = stand.klaar.as_ref().unwrap().id;
        // dezelfde tekst, ander Standpunt: Bijwerken stuurt de camera naar H
        doe(
            &mut stand,
            &mut v,
            Opdracht::WijzigKlaar {
                id,
                graphic: graphic.clone(),
                standpunt: Some("H".into()),
            },
        );
        assert_eq!(stand.camera.standpunt, "S", "de Ether wacht op Bijwerken");
        doe(&mut stand, &mut v, Opdracht::Bijwerken);
        assert_eq!(stand.camera.standpunt, "H");
        // Bijwerken zonder ander Standpunt laat de camera waar de Regie hem zette
        doe(&mut stand, &mut v, kies("G", false));
        let kop = Graphic::Titelkaart {
            kop: "Andere kop".into(),
            regel: String::new(),
        };
        doe(
            &mut stand,
            &mut v,
            Opdracht::WijzigKlaar {
                id,
                graphic: kop,
                standpunt: Some("H".into()),
            },
        );
        doe(&mut stand, &mut v, Opdracht::Bijwerken);
        assert_eq!(stand.camera.standpunt, "G");
    }

    #[test]
    fn zonder_eigen_keuze_gebruikt_een_graphic_het_standpunt_van_het_sjabloon() {
        let mut stand = Stand::default();
        let mut v = 0;
        doe(&mut stand, &mut v, kies("G", true));
        let graphic = Graphic::Titelkaart {
            kop: "Voorbeeldgegevens".into(),
            regel: String::new(),
        };
        doe(
            &mut stand,
            &mut v,
            Opdracht::ZetKlaar {
                graphic,
                standpunt: None,
            },
        );
        doe(&mut stand, &mut v, Opdracht::Toon { versie: None });
        assert_eq!(stand.camera.standpunt, "A");
        assert!(!stand.camera.knip);
    }

    #[test]
    fn een_onbekend_standpunt_wordt_geweigerd() {
        let mut stand = Stand::default();
        let h = Herkomst {
            door: "Proef",
            volgnummer: 1,
            tijd_ms: 0,
        };
        assert!(stand.voer_uit(&kies("P", false), &h).is_err());
        let graphic = Graphic::Titelkaart {
            kop: "Voorbeeldgegevens".into(),
            regel: String::new(),
        };
        assert!(
            stand
                .voer_uit(
                    &Opdracht::ZetKlaar {
                        graphic,
                        standpunt: Some("P".into())
                    },
                    &h
                )
                .is_err()
        );
        assert_eq!(stand.camera, Camerakeuze::default());
    }

    #[test]
    fn een_nieuwe_keuze_halverwege_begint_waar_de_camera_is() {
        let mut stand = Stand::default();
        let mut v = 0;
        let mut regie = Cameraregie::nieuw(&stand, 0, ruimte());
        doe(&mut stand, &mut v, kies("G", false));
        regie.volg(&stand, 0);
        let onderweg = regie.beeld(T).ether.stand;
        doe(&mut stand, &mut v, kies("D", false));
        regie.volg(&stand, T);
        assert!(ongeveer(regie.beeld(T).ether.stand, onderweg));
        assert!(ongeveer(
            regie.beeld(3 * T).ether.stand,
            standpunt(&stand, "D")
        ));
    }

    #[test]
    fn de_vloer_van_de_ruimte_ligt_boven_alle_stoelen() {
        let r = ruimte();
        for (i, p) in STOELPLEKKEN.iter().enumerate() {
            // de plek is 15 cm onder de bovenrand van de rugleuning
            let rugleuning = p[1] + 0.15;
            assert!(r.vloer_op(p[0], p[2]) > rugleuning, "Stoel {i} {p:?}");
        }
    }

    /// Zet de Vrije camera aan en geeft de regie terug, met de Stand en het volgnummer.
    fn vrij_vanaf(letter: &str) -> (Stand, u64, Cameraregie) {
        let mut stand = Stand::default();
        let mut v = 0;
        doe(&mut stand, &mut v, kies(letter, true));
        let mut regie = Cameraregie::nieuw(&stand, 0, ruimte());
        doe(&mut stand, &mut v, Opdracht::ZetVrijeCamera { aan: true });
        regie.volg(&stand, 0);
        (stand, v, regie)
    }

    /// Stuurt `tikken` tikken lang met deze stick, vanaf `tik`; geeft de standen terug.
    fn stuur(regie: &mut Cameraregie, tik: &mut u64, tikken: u64, s: Stuur) -> Vec<Camerastand> {
        (0..tikken)
            .map(|_| {
                *tik += 1;
                regie.stap(*tik, &s);
                regie.beeld(*tik).ether.stand
            })
            .collect()
    }

    const VOORUIT: Stuur = Stuur {
        links: [0.0, 1.0],
        ..Stuur::LOS
    };

    #[test]
    fn met_de_vrije_camera_uit_doet_de_stick_niets() {
        let stand = Stand::default();
        let mut regie = Cameraregie::nieuw(&stand, 0, ruimte());
        let mut tik = 0;
        let standen = stuur(&mut regie, &mut tik, 2 * T, VOORUIT);
        assert!(standen.iter().all(|s| ongeveer(*s, standpunt(&stand, "A"))));
    }

    #[test]
    fn de_stick_beweegt_de_vrije_camera_en_na_loslaten_glijdt_hij_in_een_halve_seconde_stil() {
        let (stand, _, mut regie) = vrij_vanaf("G");
        let g = standpunt(&stand, "G");
        let mut tik = 0;
        let rijden = stuur(&mut regie, &mut tik, T, VOORUIT);
        // vooruit is waar de camera heen kijkt, horizontaal: G kijkt langs -z
        let eind = rijden.last().unwrap().positie;
        assert!(eind[2] < g.positie[2] - 0.2, "{eind:?}");
        assert!(
            (eind[1] - g.positie[1]).abs() < 1e-4,
            "blijft op dezelfde hoogte"
        );

        let los = stuur(&mut regie, &mut tik, T, Stuur::LOS);
        let stap = |i: usize| len(sub(los[i + 1].positie, los[i].positie));
        assert!(stap(0) > 0.001, "glijdt nog na het loslaten");
        assert!(stap(40) > 0.0, "na 0,4 s nog niet stil");
        assert!(stap(0) > stap(20) && stap(20) > stap(40), "remt af");
        let stil = los[T as usize / 2].positie;
        assert!(
            los[T as usize / 2..].iter().all(|s| s.positie == stil),
            "na 0,5 s stil"
        );
        assert!(len(sub(stil, los[0].positie)) > 0.05, "geen harde stop");
    }

    #[test]
    fn snel_rijdt_verder_dan_langzaam() {
        let afstand = |snel: bool| {
            let (_, _, mut regie) = vrij_vanaf("G");
            let mut tik = 0;
            let begin = regie.beeld(0).ether.stand.positie;
            let s = stuur(&mut regie, &mut tik, T, Stuur { snel, ..VOORUIT });
            len(sub(s.last().unwrap().positie, begin))
        };
        assert!(afstand(true) > 2.0 * afstand(false));
    }

    /// Een vaste reeks wilde stickbewegingen, als van een Regie die alle kanten op stuurt.
    fn wild(i: u64) -> Stuur {
        let mut x = i / 37 * 2654435761 % 4294967296;
        let mut r = || {
            x = (x * 1103515245 + 12345) % 2147483648;
            x as f32 / 1073741824.0 - 1.0
        };
        Stuur {
            links: [r(), r()],
            rechts: [r(), r()],
            omhoog: r().max(0.0),
            omlaag: r().max(0.0),
            inzoomen: r() > 0.5,
            uitzoomen: r() > 0.5,
            snel: r() > 0.0,
        }
    }

    #[test]
    fn de_vrije_camera_kantelt_nooit_opzij() {
        let (_, _, mut regie) = vrij_vanaf("A");
        let mut tik = 0;
        let mut standen = Vec::new();
        // eerst lang de rechter stick omhoog en omlaag, dan wild alle kanten op
        for rechts in [[0.3, 1.0], [-0.2, -1.0]] {
            standen.extend(stuur(
                &mut regie,
                &mut tik,
                5 * T,
                Stuur {
                    rechts,
                    ..Stuur::LOS
                },
            ));
        }
        for i in 0..60 * T {
            standen.extend(stuur(&mut regie, &mut tik, 1, wild(i)));
        }
        let r = ruimte();
        for s in &standen {
            assert!(r.bevat(s.positie, -1e-4), "{s:?}");
            assert!(s.helling.abs() < 85f32.to_radians() + 1e-4, "{s:?}");
            assert!(
                (10f32.to_radians()..=100f32.to_radians()).contains(&s.beeldhoek),
                "{s:?}"
            );
            // de horizon blijft recht: twee punten links en rechts op ooghoogte, even ver voor
            // de camera, staan even hoog in beeld
            let (sd, cd) = s.draai.sin_cos();
            let voor = add(s.positie, [-sd * 5.0, 0.0, -cd * 5.0]);
            let [links, rechts] = [-1.0, 1.0].map(|k| {
                let p = add(voor, [cd * k, 0.0, -sd * k]);
                s.in_beeld(p).unwrap()
            });
            assert!(
                (links[1] - rechts[1]).abs() < 1e-4,
                "{s:?}: {links:?} {rechts:?}"
            );
            assert!(links[0] < rechts[0]);
        }
    }

    #[test]
    fn aan_de_rand_glijdt_de_camera_zacht_langs() {
        let r = ruimte();
        let (_, _, mut regie) = vrij_vanaf("D");
        let mut tik = 0;
        // schuin naar achteren tegen de wand van de halve cirkel, en omhoog tegen het plafond
        let tegen = Stuur {
            links: [-0.7, 0.7],
            rechts: [-0.3, 0.0],
            omhoog: 1.0,
            ..Stuur::LOS
        };
        let standen = stuur(&mut regie, &mut tik, 12 * T, tegen);
        let p: Vec<[f32; 3]> = standen.iter().map(|s| s.positie).collect();
        for w in p.windows(3) {
            assert!(r.bevat(w[2], -1e-4), "{:?}", w[2]);
            // geen harde stop: de snelheid verandert per tik hooguit zoveel als bij gewoon
            // optrekken en afremmen (1,2 m/s in een halve seconde, langzaam)
            let versnelling = len(sub(sub(w[2], w[1]), sub(w[1], w[0])));
            assert!(versnelling < 3.0 / (T * T) as f32, "{w:?}: {versnelling}");
        }
        let eind = *p.last().unwrap();
        // de zachte rand houdt hem er net van af
        assert!(!r.bevat(eind, 0.25), "staat aan de rand: {eind:?}");
        // en schuift nog langs de rand
        let laatste = len(sub(eind, p[p.len() - 1 - T as usize]));
        assert!(laatste > 0.1, "{laatste}");
    }

    #[test]
    fn de_vrije_camera_komt_niet_door_vloer_of_plafond() {
        let r = ruimte();
        for (omhoog, omlaag) in [(1.0, 0.0), (0.0, 1.0)] {
            let (_, _, mut regie) = vrij_vanaf("S");
            let mut tik = 0;
            let s = Stuur {
                omhoog,
                omlaag,
                snel: true,
                ..VOORUIT
            };
            for st in stuur(&mut regie, &mut tik, 8 * T, s) {
                assert!(r.bevat(st.positie, -1e-4), "{st:?}");
            }
        }
    }

    #[test]
    fn een_standpunt_kiezen_met_de_vrije_camera_aan_beweegt_vanaf_waar_hij_is() {
        let (mut stand, mut v, mut regie) = vrij_vanaf("G");
        let mut tik = 0;
        let hier = *stuur(&mut regie, &mut tik, T, VOORUIT).last().unwrap();
        doe(&mut stand, &mut v, kies("D", false));
        regie.volg(&stand, tik);
        assert!(!stand.camera.vrij);
        assert!(ongeveer(regie.beeld(tik).ether.stand, hier), "geen sprong");
        let daarna = stuur(&mut regie, &mut tik, 3 * T, VOORUIT);
        assert!(
            ongeveer(*daarna.last().unwrap(), standpunt(&stand, "D")),
            "de stick doet niets meer"
        );
    }

    #[test]
    fn vrije_camera_uit_laat_de_camera_uitglijden_en_staan() {
        let (mut stand, mut v, mut regie) = vrij_vanaf("G");
        let mut tik = 0;
        stuur(&mut regie, &mut tik, T, VOORUIT);
        doe(&mut stand, &mut v, Opdracht::ZetVrijeCamera { aan: false });
        regie.volg(&stand, tik);
        let daarna = stuur(&mut regie, &mut tik, 3 * T, VOORUIT);
        let stil = daarna[T as usize / 2];
        assert!(daarna[T as usize / 2..].iter().all(|s| *s == stil));
        assert!(
            len(sub(stil.positie, daarna[0].positie)) > 0.01,
            "glijdt uit"
        );
    }

    #[test]
    fn het_voorbeeld_toont_de_vrije_camera() {
        let (_, _, mut regie) = vrij_vanaf("G");
        let mut tik = 0;
        stuur(&mut regie, &mut tik, T, VOORUIT);
        let b = regie.beeld(tik);
        assert_eq!(b.voorbeeld.stand, b.ether.stand);
    }

    // Oefenen en de Camerarit (#45)

    fn oefen(stand: &mut Stand, v: &mut u64, regie: &mut Cameraregie, tik: u64, aan: bool) {
        doe(stand, v, Opdracht::ZetOefenen { aan });
        regie.volg(stand, tik);
    }

    /// Stuurt en geeft per tik de camera's van Ether en Voorbeeld.
    fn stuur_beide(
        regie: &mut Cameraregie,
        tik: &mut u64,
        tikken: u64,
        s: Stuur,
    ) -> Vec<(Camerastand, Camerastand)> {
        (0..tikken)
            .map(|_| {
                *tik += 1;
                regie.stap(*tik, &s);
                let b = regie.beeld(*tik);
                (b.ether.stand, b.voorbeeld.stand)
            })
            .collect()
    }

    #[test]
    fn tijdens_oefenen_verandert_de_camera_van_de_ether_niet() {
        let mut stand = Stand::default();
        let mut v = 0;
        let mut regie = Cameraregie::nieuw(&stand, 0, ruimte());
        let a = standpunt(&stand, "A");
        oefen(&mut stand, &mut v, &mut regie, 0, true);
        let mut tik = 0;
        let standen = stuur_beide(&mut regie, &mut tik, 3 * T, Stuur { snel: true, ..VOORUIT });
        assert!(standen.iter().all(|(e, _)| *e == a), "de Ether blijft op A");
        let (_, voorbeeld) = standen.last().unwrap();
        assert!(len(sub(voorbeeld.positie, a.positie)) > 1.0, "de gamepad stuurt het Voorbeeld");

        // een Standpunt kiezen voor de Ether werkt nog, en de Ether beweegt precies zoals zonder
        // gamepad
        doe(&mut stand, &mut v, kies("G", false));
        regie.volg(&stand, tik);
        let mut zonder = regie.clone();
        let mut tik2 = tik;
        let met = stuur_beide(&mut regie, &mut tik, 3 * T, wild(7));
        let los = stuur_beide(&mut zonder, &mut tik2, 3 * T, Stuur::LOS);
        assert!(met.iter().zip(&los).all(|(a, b)| a.0 == b.0), "de stick raakt de Ether niet");
        assert!(ongeveer(met.last().unwrap().0, standpunt(&stand, "G")));
        assert!(stand.camera.oefenen);
    }

    #[test]
    fn oefenen_uit_zet_het_voorbeeld_terug_op_het_standpunt() {
        let mut stand = Stand::default();
        let mut v = 0;
        let mut regie = Cameraregie::nieuw(&stand, 0, ruimte());
        oefen(&mut stand, &mut v, &mut regie, 0, true);
        let mut tik = 0;
        stuur_beide(&mut regie, &mut tik, T, VOORUIT);
        oefen(&mut stand, &mut v, &mut regie, tik, false);
        assert!(ongeveer(regie.beeld(tik).voorbeeld.stand, standpunt(&stand, "A")));
        let na = stuur_beide(&mut regie, &mut tik, T, VOORUIT);
        assert!(na.iter().all(|(_, vb)| ongeveer(*vb, standpunt(&stand, "A"))), "de stick doet niets meer");
    }

    /// Een rit van vier seconden langs x, vanaf (-2, 3, -4), en zijn sleutel.
    fn met_rit(stand: &mut Stand, v: &mut u64) -> String {
        let opname: Vec<[f32; 6]> = (0..=400)
            .map(|i| [-2.0 + i as f32 / 100.0, 3.0, -4.0, 0.0, -0.3, 0.9])
            .collect();
        doe(stand, v, Opdracht::ZetOefenen { aan: true });
        doe(stand, v, Opdracht::ZetOpnemen { aan: true, voor: None, opname: None });
        doe(stand, v, Opdracht::ZetOpnemen { aan: false, voor: None, opname: Some(opname) });
        doe(stand, v, Opdracht::ZetOefenen { aan: false });
        let r = stand.cameraritten.last().unwrap().letter.clone();
        let mut b = stand.camerarit(&r).unwrap().bijschaving;
        b.gladheid = 0.0;
        doe(stand, v, Opdracht::BijschaafCamerarit { letter: r.clone(), bijschaving: b });
        r
    }

    #[test]
    fn een_camerarit_in_de_ether_gaat_eerst_naar_het_begin_en_rijdt_dan_zonder_pauze() {
        let mut stand = Stand::default();
        let mut v = 0;
        let r = met_rit(&mut stand, &mut v);
        let mut regie = Cameraregie::nieuw(&stand, 0, ruimte());
        doe(&mut stand, &mut v, kies(&r, false));
        regie.volg(&stand, 0);
        let x = |tik: u64| regie.beeld(tik).ether.stand.positie;
        // eerst de gewone overgang van 2 s naar het beginpunt
        assert!(ongeveer(regie.beeld(0).ether.stand, standpunt(&stand, "A")));
        assert!((x(2 * T)[0] + 2.0).abs() < 1e-3 && (x(2 * T)[2] + 4.0).abs() < 1e-3);
        // dan meteen de rit: een meter per seconde
        assert!((x(3 * T)[0] + 1.0).abs() < 1e-3, "{:?}", x(3 * T));
        assert!((x(6 * T)[0] - 2.0).abs() < 1e-3);
        // en hij stopt aan het eind
        assert_eq!(x(6 * T), x(20 * T));
        assert_eq!(regie.beeld(20 * T).ether.snede, regie.beeld(0).ether.snede, "geen knip");
    }

    #[test]
    fn met_shift_of_begin_knippen_start_de_rit_meteen_op_het_beginpunt() {
        let mut stand = Stand::default();
        let mut v = 0;
        let r = met_rit(&mut stand, &mut v);
        let mut regie = Cameraregie::nieuw(&stand, 0, ruimte());
        let snede = regie.beeld(0).ether.snede;
        doe(&mut stand, &mut v, kies(&r, true));
        regie.volg(&stand, 10);
        assert!((regie.beeld(10).ether.stand.positie[0] + 2.0).abs() < 1e-3);
        assert!((regie.beeld(10 + T).ether.stand.positie[0] + 1.0).abs() < 1e-3);
        assert_eq!(regie.beeld(10).ether.snede, snede + 1);

        let mut b = stand.camerarit(&r).unwrap().bijschaving;
        b.begin = gedeeld::camerarit::RitBegin::Knippen;
        doe(&mut stand, &mut v, Opdracht::BijschaafCamerarit { letter: r.clone(), bijschaving: b });
        doe(&mut stand, &mut v, kies("A", true));
        regie.volg(&stand, 20 * T);
        doe(&mut stand, &mut v, kies(&r, false));
        regie.volg(&stand, 21 * T);
        assert!((regie.beeld(21 * T).ether.stand.positie[0] + 2.0).abs() < 1e-3);
    }

    #[test]
    fn aanschuiven_eindigt_voor_elk_blok_in_de_ruimte_en_kijkt_naar_het_blok() {
        let r = ruimte();
        let volgorde = gedeeld::uitslagindeling::stoelen_van_links_naar_rechts();
        for van in 0..150 {
            for tot in van..150 {
                let s = aanschuif_stand(van, tot).unwrap();
                assert!(r.bevat(s.positie, 0.1), "{van}-{tot}: {:?} buiten de ruimte", s.positie);
                // het midden van het blok staat in beeld
                let n = (tot - van + 1) as f32;
                let m: [f32; 3] = std::array::from_fn(|k| volgorde[van..=tot].iter().map(|&i| STOELPLEKKEN[i][k]).sum::<f32>() / n);
                let d = sub(m, s.positie);
                let draai = (-d[0]).atan2(-d[2]);
                let verschil = (draai - s.draai + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
                assert!(verschil.abs() < 0.05, "{van}-{tot}: kijkt {verschil} rad naast het blok");
            }
        }
    }

    #[test]
    fn aanschuiven_duurt_acht_seconden() {
        let mut stand = Stand::default();
        let mut v = 0;
        let sleutel = gedeeld::camera::aanschuifsleutel(40, 65);
        let mut regie = Cameraregie::nieuw(&stand, 0, ruimte());
        doe(&mut stand, &mut v, kies(&sleutel, false));
        regie.volg(&stand, 0);
        let doel = aanschuif_stand(40, 65).unwrap();
        assert!(len(sub(regie.beeld(4 * T).ether.stand.positie, doel.positie)) > 0.1, "na 4 s nog onderweg");
        assert!(len(sub(regie.beeld(8 * T + 2).ether.stand.positie, doel.positie)) < 1e-3, "na 8 s aangekomen");
    }

    #[test]
    fn alle_partijbewegingen_blijven_in_de_ruimte_en_kijken_naar_het_blok() {
        let r = ruimte();
        let volgorde = gedeeld::uitslagindeling::stoelen_van_links_naar_rechts();
        // representatieve blokken over de hele Zaal: links, midden, rechts, klein (1 zetel) tot heel groot
        let blokken: &[(usize, usize)] = &[
            (0, 0),
            (0, 4),
            (0, 29),
            (15, 35),
            (40, 65),
            (60, 89),
            (74, 75),
            (100, 125),
            (120, 149),
            (149, 149),
            (0, 149),
        ];
        for b in Partijbeweging::ALLE {
            for &(van, tot) in blokken {
                let n = (tot - van + 1) as f32;
                let midden: [f32; 3] = std::array::from_fn(|k| {
                    volgorde[van..=tot].iter().map(|&i| STOELPLEKKEN[i][k]).sum::<f32>() / n
                });
                let stappen = if b.is_rit() { 20 } else { 1 };
                for stap in 0..=stappen {
                    let t = stap as f32 / stappen as f32;
                    let s = b.stand_op(van, tot, t).unwrap();
                    assert!(
                        r.bevat(s.positie, 0.05),
                        "{b:?} {van}-{tot} t={t:.2}: {:?} buiten de ruimte",
                        s.positie
                    );
                    assert!(
                        onder_de_lampen(s.positie),
                        "{b:?} {van}-{tot} t={t:.2}: {:?} tegen een lamp",
                        s.positie
                    );
                    // bij Langs glijdt de camera langs het blok (dus er staan steeds Stoelen van het blok midden in beeld);
                    // bij de andere bewegingen blijft het midden van het blok zelf in beeld
                    if b == Partijbeweging::Langs {
                        let ziet_stoel = volgorde[van..=tot].iter().any(|&i| {
                            s.in_beeld(STOELPLEKKEN[i])
                                .is_some_and(|[x, y]| x.abs() < 0.5 && y.abs() < 0.7)
                        });
                        assert!(ziet_stoel, "{b:?} {van}-{tot} t={t:.2}: geen Stoel van de Partij in beeld");
                    } else {
                        let [x, y] = s.in_beeld(midden).unwrap_or_else(|| {
                            panic!("{b:?} {van}-{tot} t={t:.2}: midden achter camera")
                        });
                        assert!(x.abs() < 0.95 && y.abs() < 0.95, "{b:?} {van}-{tot} t={t:.2}: midden op ({x:.2}, {y:.2})");
                    }
                }
                if b.is_rit() {
                    let begin = b.stand_op(van, tot, 0.0).unwrap();
                    let eind = b.stand_op(van, tot, 1.0).unwrap();
                    let bewogen = len(sub(eind.positie, begin.positie)) > 0.25
                        || (eind.beeldhoek - begin.beeldhoek).abs() > 0.05;
                    assert!(bewogen, "{b:?} {van}-{tot} beweegt niet zichtbaar");
                }
            }
        }
    }

    #[test]
    fn alle_stoelbewegingen_houden_elke_stoel_links_van_de_kaart_en_in_de_ruimte() {
        use gedeeld::Stoel;
        let r = ruimte();
        let kaart = 1166.0 / 960.0 - 1.0;
        for b in Stoelbeweging::ALLE {
            let stappen = if b.is_rit() { 10 } else { 1 };
            for (i, stoel) in Stoel::alle().enumerate() {
                let p = STOELPLEKKEN[i];
                for stap in 0..=stappen {
                    let t = stap as f32 / stappen as f32;
                    let s = b.stand_op(stoel, t).unwrap();
                    assert!(
                        r.bevat(s.positie, 0.05),
                        "{b:?} {stoel:?} t={t:.2}: {:?} buiten de ruimte",
                        s.positie
                    );
                    assert!(
                        onder_de_lampen(s.positie),
                        "{b:?} {stoel:?} t={t:.2}: {:?} tegen een lamp",
                        s.positie
                    );
                    let [x, y] = s.in_beeld(p).expect("Stoel voor de camera");
                    assert!(
                        (-0.85..kaart - 0.15).contains(&x),
                        "{b:?} {stoel:?} t={t:.2}: Stoel niet links van kaart: x={x:.2}"
                    );
                    assert!(
                        (-0.75..0.6).contains(&y),
                        "{b:?} {stoel:?} t={t:.2}: Stoel te hoog/laag: y={y:.2}"
                    );
                    let voor = (s.positie[0] - p[0]) * -p[0] + (s.positie[2] - p[2]) * -p[2];
                    assert!(voor > 0.0, "{b:?} {stoel:?} t={t:.2}: camera achter de Stoel");
                }
                if b.is_rit() {
                    let begin = b.stand_op(stoel, 0.0).unwrap();
                    let eind = b.stand_op(stoel, 1.0).unwrap();
                    let bewogen = len(sub(eind.positie, begin.positie)) > 0.4
                        || (eind.beeldhoek - begin.beeldhoek).abs() > 0.05;
                    assert!(bewogen, "{b:?} {stoel:?} beweegt niet zichtbaar");
                }
            }
        }
    }

    #[test]
    fn een_gerichte_partij_en_stoelrit_rijdt_van_begin_tot_eind_in_de_ether() {
        let mut stand = Stand::default();
        let mut v = 0;
        let mut regie = Cameraregie::nieuw(&stand, 0, ruimte());
        // Partijbeweging::Boog op blok 40..=65
        let sleutel = Partijbeweging::Boog.doelsleutel(40, 65);
        doe(&mut stand, &mut v, kies(&sleutel, false));
        regie.volg(&stand, 0);
        let begin = Partijbeweging::Boog.stand_op(40, 65, 0.0).unwrap();
        let eind = Partijbeweging::Boog.stand_op(40, 65, 1.0).unwrap();
        // na 2 s overgang op het beginpunt, na 2 + 12 s op het eindpunt
        assert!(len(sub(regie.beeld(2 * T).ether.stand.positie, begin.positie)) < 1e-2);
        assert!(len(sub(regie.beeld(14 * T + 2).ether.stand.positie, eind.positie)) < 1e-2);

        // Stoelbeweging::Langs op Stoel 2-3-1
        let stoel = gedeeld::Stoel { vak: 2, rij: 3, nummer: 1 };
        let stoel_sleutel = Stoelbeweging::Langs.doelsleutel(stoel);
        doe(&mut stand, &mut v, kies(&stoel_sleutel, true));
        regie.volg(&stand, 20 * T);
        let s_begin = Stoelbeweging::Langs.stand_op(stoel, 0.0).unwrap();
        let s_eind = Stoelbeweging::Langs.stand_op(stoel, 1.0).unwrap();
        assert!(len(sub(regie.beeld(20 * T).ether.stand.positie, s_begin.positie)) < 1e-2);
        assert!(len(sub(regie.beeld(30 * T + 2).ether.stand.positie, s_eind.positie)) < 1e-2);
    }

    #[test]
    fn alle_zaal_coalitie_en_paneelbewegingen_blijven_in_de_ruimte_en_kaderen_de_stoelen() {
        let r = ruimte();
        let in_beeld_aantal = |s: Camerastand| {
            STOELPLEKKEN
                .iter()
                .filter(|p| s.in_beeld(**p).is_some_and(|[x, y]| x.abs() <= 0.99 && y.abs() <= 0.99))
                .count()
        };
        for b in Zaalbeweging::ALLE {
            let baan = match b {
                Zaalbeweging::Opbouw => {
                    let rood = gedeeld::Kleur { r: 220, g: 30, b: 30 };
                    let blauw = gedeeld::Kleur { r: 30, g: 90, b: 220 };
                    let groen = gedeeld::Kleur { r: 20, g: 180, b: 90 };
                    let volgorde = gedeeld::uitslagindeling::stoelen_van_links_naar_rechts();
                    let mut kl = vec![groen; STANDAARD.stoelaantal];
                    for (idx, &s) in volgorde.iter().enumerate() {
                        kl[s] = if idx < 50 { rood } else if idx < 110 { blauw } else { groen };
                    }
                    Zaalbeweging::baan_voor_opbouw(&kl, 1.5, Default::default(), &STANDAARD, gedeeld::Uitzendmodus::TweedeKamer)
                }
                _ => b.baan(),
            };
            for (i, &s) in baan.standen.iter().enumerate().step_by(20) {
                assert!(r.bevat(s.positie, 0.05), "{b:?} tik {i}: {:?} buiten ruimte", s.positie);
            }
            let eind = *baan.standen.last().unwrap();
            assert_eq!(in_beeld_aantal(eind), 150, "{b:?} eindigt niet met alle 150 Stoelen in beeld");
            if b == Zaalbeweging::Boog {
                for (i, &s) in baan.standen.iter().enumerate().step_by(40) {
                    assert_eq!(in_beeld_aantal(s), 150, "Boog tik {i} snijdt Stoelen af");
                }
            }
        }
        for b in Coalitiebeweging::ALLE {
            for zetels in [30u16, 76, 105] {
                let baan = b.baan(zetels);
                for (i, &s) in baan.standen.iter().enumerate().step_by(20) {
                    assert!(r.bevat(s.positie, 0.05), "{b:?} ({zetels}) tik {i}: {:?} buiten ruimte", s.positie);
                }
                let eind = *baan.standen.last().unwrap();
                assert_eq!(in_beeld_aantal(eind), 150, "{b:?} ({zetels}) eindigt niet met 150/150");
            }
        }
        for b in Paneelbeweging::ALLE {
            let baan = b.baan();
            for (i, &s) in baan.standen.iter().enumerate().step_by(20) {
                assert!(r.bevat(s.positie, 0.05), "{b:?} tik {i}: {:?} buiten ruimte", s.positie);
                assert_eq!(in_beeld_aantal(s), 150, "{b:?} tik {i}: niet alle 150 Stoelen in beeld");
                let laagste_px_y = STOELPLEKKEN
                    .iter()
                    .map(|p| (1.0 - s.in_beeld(*p).unwrap()[1]) * 540.0)
                    .fold(0.0_f32, f32::max);
                assert!(
                    laagste_px_y <= 430.0,
                    "{b:?} tik {i}: Stoelen vallen achter het paneel (y={laagste_px_y:.0})"
                );
            }
        }
    }

    /// De Eerste Kamer heeft geen eigen banen in haar profiel: dan bleef de camera gewoon stilstaan.
    #[test]
    fn ook_zonder_banen_in_het_zaalprofiel_beweegt_elke_camerabeweging_rustig() {
        let proef = gedeeld::zaalprofiel::eerste_kamer_proef();
        // de maten van de echte 3D-Zaal: achter het eindkader boven het paneel is maar 0,9 m over
        let mut echt = (*proef).clone();
        echt.vliegruimte = gedeeld::zaalprofiel::Vliegruimte {
            plafond: 5.6, straal: 4.1, vloer_voor: 1.45, voor_diepte: 5.2, voor_halve_breedte: 6.1,
            studio: gedeeld::zaalprofiel::Studio { helling_van: 0.0, hoogte: 16.0, diepte: 16.0, vloer: 4.0 },
            ..echt.vliegruimte
        };
        for s in &mut echt.standpunten {
            match s.letter.as_str() {
                "A" => s.stand.positie = [0.0, 7.5, 10.1],
                "G" => s.stand.positie = [0.0, 15.25, 5.6],
                "boven-het-paneel" => s.stand.positie = [0.0, 6.25, 15.1],
                _ => {}
            }
        }
        for (profiel, hele_zaal) in [(&*proef, true), (&echt, false)] {
            assert!(profiel.camerabewegingen.is_empty(), "anders toetst dit niets");
            let r = Ruimte::van_profiel(profiel);
            let banen = Zaalbeweging::ALLE.iter().map(|b| (format!("{b:?}"), b.baan_in(profiel)))
                .chain(Paneelbeweging::ALLE.iter().map(|b| (format!("{b:?}"), b.baan_in(profiel))))
                .chain(Coalitiebeweging::ALLE.iter().map(|b| (format!("{b:?}"), b.baan_in(38, profiel))));
            for (naam, baan) in banen {
                let weg = |a: &Camerastand, b: &Camerastand| len(sub(a.positie, b.positie));
                let lengte: f32 = baan.standen.windows(2).map(|w| weg(&w[0], &w[1])).sum();
                assert!(lengte > 0.8, "{naam} staat stil: {lengte} m");
                for (i, w) in baan.standen.windows(2).enumerate() {
                    assert!(weg(&w[0], &w[1]) < 0.025, "{naam} tik {i}: sneller dan 2,5 m per seconde");
                    // buiten de ruimte duwt de server de camera naar een andere plek, en springt hij
                    assert!(r.bevat(w[0].positie, 0.02), "{naam} tik {i}: {:?} buiten de ruimte", w[0].positie);
                }
                let eind = *baan.standen.last().unwrap();
                let zicht = profiel.stoelen.iter().filter(|s| eind.in_beeld(s.positie).is_some_and(|[x, y]| x.abs() < 1.0 && y.abs() < 1.0)).count();
                assert!(!hele_zaal || zicht == profiel.stoelaantal, "{naam} eindigt niet met alle Stoelen in beeld");
            }
        }
    }

    #[test]
    fn zaal_opbouw_is_een_push_in_die_meteen_begint_en_stil_op_totaal_eindigt() {
        let mut stand = Stand::default();
        let mut v = 0;
        let invoer = gedeeld::cijfers::Invoer::uit_json(
            r##"{
                "partijen": [
                    { "sleutel": "rood", "naam": "Rood", "kort": "ROOD", "kleur": "#d4202c" },
                    { "sleutel": "blauw", "naam": "Blauw", "kort": "BLAUW", "kleur": "#1e64c8" }
                ],
                "sets": [
                    { "id": "s1", "soort": "exitpoll", "label": "Exitpoll", "zetels": { "rood": 60, "blauw": 90 } }
                ]
            }"##,
        );
        doe(&mut stand, &mut v, Opdracht::LeesInvoer { bestand: "p.json".into(), ontvangen: "nu".into(), invoer });
        let g = gedeeld::Graphic::Zetelverdeling {
            set: "s1".into(),
            namen: true,
            zetels: true,
            indeling: gedeeld::Indeling::Uitslagindeling,
            restzetel_voetnoot: false, kabinetsteller: false,
            cijfers: None,
        };
        let mut regie = Cameraregie::nieuw(&stand, 0, ruimte());
        doe(&mut stand, &mut v, Opdracht::ZetKlaar { graphic: g, standpunt: None });
        doe(&mut stand, &mut v, Opdracht::Toon { versie: None });
        assert_eq!(stand.camera.standpunt, gedeeld::camera::ZAAL_OPBOUW, "de push-in is de standaard");
        regie.volg(&stand, 0);
        let a = standpunt(&stand, "A");
        let afstand = |tik: u64| len(sub(regie.beeld(tik).ether.stand.positie, a.positie));
        // begint meteen achter A, en rijdt zonder stil te staan naar voren
        assert!(afstand(0) > 2.0, "{}", afstand(0));
        assert!(afstand(T) < afstand(0) - 0.05, "beweegt direct tijdens de Opbouw");
        assert!((1..8).all(|s| afstand(s * T) < afstand((s - 1) * T)), "steeds naar voren");
        // en staat na de Opbouw (ruim 8 seconden voor 60 en 90 Zetels die elk samen hun kleur
        // krijgen) stil op totaal A
        assert!(afstand(9 * T) < 0.05);
        assert!(afstand(11 * T) < 0.05);
    }

    #[test]
    fn elke_vaste_camerarit_blijft_in_de_ruimte() {
        let r = ruimte();
        for rit in gedeeld::vaste_ritten::vaste() {
            let buiten: Vec<usize> = rit.punten().iter().enumerate().filter(|(_, p)| !r.bevat([p[0], p[1], p[2]], 0.1)).map(|(i, _)| i).collect();
            assert!(buiten.is_empty(), "{}: {} standen buiten de ruimte, de eerste op tik {:?}", rit.naam, buiten.len(), buiten.first());
        }
    }

    #[test]
    fn herhalen_begint_opnieuw_zonder_knip() {
        let mut stand = Stand::default();
        let mut v = 0;
        // een rondje van vier seconden
        let rond: Vec<[f32; 6]> = (0..=400)
            .map(|i| {
                let a = i as f32 / 400.0 * std::f32::consts::TAU;
                [1.5 * a.sin(), 3.0, -4.0 + 1.5 * (1.0 - a.cos()), 0.0, -0.3, 0.9]
            })
            .collect();
        doe(&mut stand, &mut v, Opdracht::ZetOefenen { aan: true });
        doe(&mut stand, &mut v, Opdracht::ZetOpnemen { aan: true, voor: None, opname: None });
        doe(&mut stand, &mut v, Opdracht::ZetOpnemen { aan: false, voor: None, opname: Some(rond) });
        let eigen = stand.cameraritten.iter().find(|r| !r.vast).unwrap();
        let r = eigen.letter.clone();
        let mut b = eigen.bijschaving;
        b.eind = gedeeld::camerarit::RitEind::Herhalen;
        b.begin = gedeeld::camerarit::RitBegin::Knippen;
        doe(&mut stand, &mut v, Opdracht::BijschaafCamerarit { letter: r.clone(), bijschaving: b });
        let mut regie = Cameraregie::nieuw(&stand, 0, ruimte());
        doe(&mut stand, &mut v, kies(&r, false));
        regie.volg(&stand, 0);
        let p = |tik: u64| regie.beeld(tik).ether.stand.positie;
        let snede = regie.beeld(0).ether.snede;
        for ronde in 1..4 {
            assert!(len(sub(p(ronde * 4 * T), p(0))) < 1e-3, "ronde {ronde}");
            assert!(len(sub(p(ronde * 4 * T + T), p(T))) < 1e-3, "ronde {ronde}");
        }
        assert_eq!(regie.beeld(13 * T).ether.snede, snede, "herhalen is geen knip");
    }

    #[test]
    fn na_een_opname_speelt_de_camerarit_meteen_af_in_het_voorbeeld() {
        let mut stand = Stand::default();
        let mut v = 0;
        let mut regie = Cameraregie::nieuw(&stand, 0, ruimte());
        oefen(&mut stand, &mut v, &mut regie, 0, true);
        let mut tik = 0;
        doe(&mut stand, &mut v, Opdracht::ZetOpnemen { aan: true, voor: None, opname: None });
        regie.volg(&stand, tik);
        let rijden = stuur_beide(&mut regie, &mut tik, 2 * T, VOORUIT);
        assert_eq!(regie.beeld(tik).opname, Some(2 * T as u32), "100 standen per seconde");
        let opname = regie.opname().unwrap().to_vec();
        assert_eq!(opname.len(), 2 * T as usize);
        let eerste = rijden[0].1;
        assert!((opname[0][2] - eerste.positie[2]).abs() < 1e-3, "de stand van het Voorbeeld");
        assert!(rijden.iter().all(|(e, _)| *e == standpunt(&stand, "A")), "de Ether blijft staan");

        doe(&mut stand, &mut v, Opdracht::ZetOpnemen { aan: false, voor: None, opname: Some(opname.clone()) });
        regie.volg(&stand, tik);
        assert_eq!(regie.beeld(tik).opname, None);
        // het Voorbeeld gaat vanaf de Ether (A) naar het begin van de rit en rijdt hem
        let b = regie.beeld(tik);
        assert!(ongeveer(b.voorbeeld.stand, standpunt(&stand, "A")));
        let eind = gedeeld::camerarit::als_stand(opname.last().unwrap());
        let r = stand.cameraritten.iter().find(|r| !r.vast).unwrap();
        let klaar = tik + 2 * T + (r.duur_s() * T as f32) as u64;
        assert!(len(sub(regie.beeld(klaar + 1).voorbeeld.stand.positie, eind.positie)) < 0.02);
        assert!(regie.beeld(tik + 3 * T).voorbeeld_rit.is_some(), "de groene streep op de balk");
        // de Ether stond al die tijd stil
        assert_eq!(regie.beeld(klaar).ether.stand, standpunt(&stand, "A"));
    }

    #[test]
    fn de_stick_neemt_het_voorbeeld_over_als_het_tijdens_oefenen_afspeelt() {
        let mut stand = Stand::default();
        let mut v = 0;
        let r = met_rit(&mut stand, &mut v);
        let mut regie = Cameraregie::nieuw(&stand, 0, ruimte());
        oefen(&mut stand, &mut v, &mut regie, 0, true);
        doe(&mut stand, &mut v, Opdracht::ProbeerInVoorbeeld { letter: r });
        regie.volg(&stand, 0);
        let mut tik = 0;
        let los = stuur_beide(&mut regie, &mut tik, T, Stuur::LOS);
        let hier = los.last().unwrap().1;
        assert!(!ongeveer(hier, standpunt(&stand, "A")), "speelt af");
        let na = stuur_beide(&mut regie, &mut tik, 2, VOORUIT);
        // de camera was midden in de overgang (een paar cm per tik): hooguit één tik verder
        let tik_eerder = len(sub(hier.positie, los[los.len() - 2].1.positie));
        assert!(len(sub(na[0].1.positie, hier.positie)) < 1.5 * tik_eerder, "geen sprong");
        // nog een Stand erbij: het afspelen begint niet opnieuw
        doe(&mut stand, &mut v, kies("D", false));
        regie.volg(&stand, tik);
        assert!(len(sub(regie.beeld(tik).voorbeeld.stand.positie, na[1].1.positie)) < 1e-4);
    }

    #[test]
    fn probeer_in_voorbeeld_beweegt_vanaf_de_ether_en_de_ether_blijft() {
        let mut stand = Stand::default();
        let mut v = 0;
        let mut regie = Cameraregie::nieuw(&stand, 0, ruimte());
        doe(&mut stand, &mut v, kies("D", true));
        regie.volg(&stand, 0);
        doe(&mut stand, &mut v, Opdracht::ProbeerInVoorbeeld { letter: "F".into() });
        regie.volg(&stand, 10);
        assert!(ongeveer(regie.beeld(10).voorbeeld.stand, standpunt(&stand, "D")));
        let half = regie.beeld(10 + T).voorbeeld.stand;
        assert!(!ongeveer(half, standpunt(&stand, "D")) && !ongeveer(half, standpunt(&stand, "F")));
        assert!(ongeveer(regie.beeld(10 + 2 * T).voorbeeld.stand, standpunt(&stand, "F")));
        assert!(ongeveer(regie.beeld(10 + 2 * T).ether.stand, standpunt(&stand, "D")));
        // een nieuwe klaargezette Graphic stopt het afspelen
        let graphic = Graphic::Titelkaart { kop: "Voorbeeldgegevens".into(), regel: String::new() };
        doe(&mut stand, &mut v, Opdracht::ZetKlaar { graphic, standpunt: Some("G".into()) });
        regie.volg(&stand, 3 * T);
        assert!(ongeveer(regie.beeld(3 * T).voorbeeld.stand, standpunt(&stand, "G")));
    }

    #[test]
    fn klaargezette_camerarit_wacht_op_beginpunt_in_voorbeeld_en_start_bij_take_op_live() {
        let mut stand = Stand::default();
        let mut v = 0;
        let r = met_rit(&mut stand, &mut v);
        let mut regie = Cameraregie::nieuw(&stand, 0, ruimte());

        // Zet Camerarit klaar in Preview
        doe(&mut stand, &mut v, Opdracht::ZetCameraKlaar { letter: Some(r.clone()) });
        regie.volg(&stand, 0);

        // Live blijft op A; Voorbeeld staat stil op het beginpunt van de rit (-2.0)
        assert!(ongeveer(regie.beeld(0).ether.stand, standpunt(&stand, "A")));
        assert!((regie.beeld(0).voorbeeld.stand.positie[0] + 2.0).abs() < 1e-3);
        assert!((regie.beeld(2 * T).voorbeeld.stand.positie[0] + 2.0).abs() < 1e-3, "wacht stil op beginpunt");

        // Take met Fade (Overvloeien): Live knipt naar beginpunt en rijdt de rit
        doe(&mut stand, &mut v, Opdracht::ZetOvergang {
            overgang: Some(OvergangSoort::Overvloeien),
            overvloei_ms: Some(600),
        });
        doe(&mut stand, &mut v, Opdracht::Toon { versie: None });
        regie.volg(&stand, 3 * T);
        assert!((regie.beeld(3 * T).ether.stand.positie[0] + 2.0).abs() < 1e-3);
        assert!((regie.beeld(4 * T).ether.stand.positie[0] + 1.0).abs() < 1e-3, "rit rijdt nu live");
    }

    /// Een Stand in Provinciale Staten met de regie op Standpunt A in de Zaal.
    fn ps() -> (Stand, u64, Cameraregie) {
        let mut stand = Stand::default();
        let mut v = 0;
        doe(&mut stand, &mut v, Opdracht::ZetUitzendmodus { modus: gedeeld::Uitzendmodus::ProvincialeStaten });
        let regie = Cameraregie::nieuw(&stand, 0, Ruimte::van_profiel(&stand.zaalprofiel));
        (stand, v, regie)
    }

    fn kaartstandpunten(stand: &Stand) -> Vec<Standpunt> {
        stand.standpunten.iter().filter(|s| s.wereld == Wereld::Kaart).cloned().collect()
    }

    #[test]
    fn de_camera_gaat_naar_elk_van_de_veertien_kaart_standpunten_zoals_het_kaartbestand_zegt() {
        let (mut stand, mut v, mut regie) = ps();
        let kaart = kaartstandpunten(&stand);
        assert_eq!(kaart.len(), 14);
        assert_eq!(kaart, kaart::vaste_standpunten(&kaart::Kaartindeling::uit_json(kaart::KAARTBESTAND).unwrap()));
        let mut tik = 0;
        for s in &kaart {
            doe(&mut stand, &mut v, kies(&s.letter, false));
            regie.volg(&stand, tik);
            tik += 2 * T;
            let b = regie.beeld(tik);
            assert_eq!(b.ether.wereld, Wereld::Kaart, "{}", s.letter);
            assert_eq!(b.ether.provincie, s.provincie, "{}", s.letter);
            assert!(ongeveer(b.ether.stand, s.stand), "{}: {:?} tegen {:?}", s.letter, b.ether.stand, s.stand);
        }
    }

    #[test]
    fn van_de_zaal_naar_de_kaart_knipt_de_camera_en_wisselt_hij_van_wereld() {
        let (mut stand, mut v, mut regie) = ps();
        let voor = regie.beeld(0).ether;
        assert_eq!(voor.wereld, Wereld::Zaal);
        doe(&mut stand, &mut v, Opdracht::ZetCameraKlaar { letter: Some(kaart::NEDERLAND.into()) });
        doe(&mut stand, &mut v, Opdracht::Toon { versie: None });
        regie.volg(&stand, 10);
        let na = regie.beeld(10).ether;
        assert_eq!(na.wereld, Wereld::Kaart);
        assert_ne!(na.snede, voor.snede, "een knip: de Renderer vult niets in");
        let nl = standpunt(&stand, kaart::NEDERLAND);
        assert!(ongeveer(na.stand, nl), "meteen op Nederland totaal, buiten de ruimte van de Zaal");
        assert!(na.stand.positie[1] > 100.0, "honderden km boven de Kaart: {:?}", na.stand.positie);

        // en terug knipt hij naar A in de Zaal
        doe(&mut stand, &mut v, Opdracht::ZetCameraKlaar { letter: Some("A".into()) });
        doe(&mut stand, &mut v, Opdracht::Toon { versie: None });
        regie.volg(&stand, 20);
        let terug = regie.beeld(20).ether;
        assert_eq!(terug.wereld, Wereld::Zaal);
        assert_eq!(terug.provincie, None);
        assert_ne!(terug.snede, na.snede);
        assert!(ongeveer(terug.stand, standpunt(&stand, "A")));
    }

    #[test]
    fn binnen_de_kaart_zoomt_de_camera_in_een_komma_acht_seconden_met_een_lichte_uitzoomboog() {
        let (mut stand, mut v, mut regie) = ps();
        doe(&mut stand, &mut v, kies("kaart-PV20", true));
        regie.volg(&stand, 0);
        let snede = regie.beeld(0).ether.snede;
        doe(&mut stand, &mut v, kies("kaart-PV29", false));
        regie.volg(&stand, T);
        let (a, b) = (standpunt(&stand, "kaart-PV20"), standpunt(&stand, "kaart-PV29"));
        let halverwege = regie.beeld(T + 90).ether;
        assert_eq!(halverwege.snede, snede, "geen knip binnen de Kaart");
        assert_eq!(halverwege.provincie, Some(Onderdeel::PV29));
        assert!(ongeveer(halverwege.stand, kaart::tussen(&a, &b, 0.5)));
        assert!(halverwege.stand.positie[1] > (a.positie[1] * b.positie[1]).sqrt() * 1.2, "uitzoom-boog");
        assert!(!ongeveer(regie.beeld(T + 179).ether.stand, b));
        assert!(ongeveer(regie.beeld(T + 180).ether.stand, b), "na 1,8 s aangekomen");
    }

    #[test]
    fn de_server_rekent_ook_de_camera_van_de_videowand_uit() {
        let (mut stand, mut v, mut regie) = ps();
        // de wand begint meteen op heel Nederland (ADR 0001), los van de Ether in de Zaal
        let b = regie.beeld(0);
        let wand = b.videowand.expect("in Provinciale Staten een wandcamera");
        assert_eq!((b.ether.wereld, wand.wereld, wand.provincie), (Wereld::Zaal, Wereld::Kaart, None));
        assert!(ongeveer(wand.stand, standpunt(&stand, kaart::NEDERLAND)));

        // een tik op Utrecht: de wand zoomt in 1,8 s, zonder knip, en de Ether blijft staan
        doe(&mut stand, &mut v, Opdracht::TikVideowandProvincie { provincie: Some(Onderdeel::PV26) });
        regie.volg(&stand, T);
        let halverwege = regie.beeld(T + 90).videowand.unwrap();
        assert_eq!(halverwege.snede, wand.snede, "geen knip binnen de Kaart");
        assert_eq!(halverwege.provincie, Some(Onderdeel::PV26));
        let (nl, ut) = (standpunt(&stand, kaart::NEDERLAND), standpunt(&stand, "kaart-PV26"));
        assert!(ongeveer(halverwege.stand, kaart::tussen(&nl, &ut, 0.5)));
        assert!(ongeveer(regie.beeld(T + 180).videowand.unwrap().stand, ut));
        assert_eq!(regie.beeld(T + 180).ether.wereld, Wereld::Zaal);

        // in Meerderheid ligt heel Nederland achter de tegels
        doe(&mut stand, &mut v, Opdracht::ZetVideowandStand { stand: gedeeld::videowand::Wandstand::Meerderheid });
        regie.volg(&stand, 3 * T);
        assert!(ongeveer(regie.beeld(5 * T).videowand.unwrap().stand, nl));

        // in de Tweede Kamer is er geen Videowand
        doe(&mut stand, &mut v, Opdracht::ZetUitzendmodus { modus: gedeeld::Uitzendmodus::TweedeKamer });
        regie.volg(&stand, 6 * T);
        assert_eq!(regie.beeld(6 * T).videowand, None);
    }

    #[test]
    fn het_voorbeeld_toont_een_klaargezet_kaart_standpunt_terwijl_de_ether_in_de_zaal_blijft() {
        let (mut stand, mut v, mut regie) = ps();
        doe(&mut stand, &mut v, Opdracht::ZetCameraKlaar { letter: Some("kaart-PV26".into()) });
        regie.volg(&stand, 5);
        let b = regie.beeld(5);
        assert_eq!(b.ether.wereld, Wereld::Zaal);
        assert_eq!(b.voorbeeld.wereld, Wereld::Kaart);
        assert_eq!(b.voorbeeld.provincie, Some(Onderdeel::PV26));
        assert!(ongeveer(b.voorbeeld.stand, standpunt(&stand, "kaart-PV26")));
    }

    /// VOORBEELDGEGEVENS: een verzonnen prognose voor Utrecht.
    const UTRECHT: &str = r##"{
      "partijen": [
        {"sleutel":"glpvda","naam":"GroenLinks-PvdA","kort":"GL-PvdA","kleur":"#d0302b","doet_mee_in":["PV26"]},
        {"sleutel":"vvd","naam":"VVD","kort":"VVD","kleur":"#1f3c88","doet_mee_in":["PV26"]}
      ],
      "sets": [
        {"id":"ps2027-PV26","onderdeel":"PV26","jaar":2027,"soort":"prognose","label":"Utrecht prognose","zetels":{"glpvda":14,"vvd":8}}
      ]
    }"##;

    #[test]
    fn bij_partij_uitgelicht_staat_de_provincie_vrij_van_de_naam_bovenin() {
        let (mut stand, mut v, mut regie) = ps();
        let invoer = gedeeld::cijfers::Invoer::uit_json(UTRECHT);
        doe(&mut stand, &mut v, Opdracht::LeesInvoer { bestand: "proef.json".into(), ontvangen: "21.00".into(), invoer });
        let graphic = Graphic::PartijUitgelicht {
            set: "ps2027-PV26".into(),
            partij: "glpvda".into(),
            cijfers: None,
            zonder_verloopgrafiek: false,
        };
        doe(&mut stand, &mut v, Opdracht::ZetKlaar { graphic, standpunt: None });
        regie.volg(&stand, 10);
        let vast = stand.standpunt("kaart-PV26").unwrap().clone();
        let voorbeeld = stand.vrij_kaartstandpunt(vast.clone(), true).stand;
        assert!(!ongeveer(voorbeeld, vast.stand), "de naam bovenin telt mee");
        assert!(ongeveer(regie.beeld(10).voorbeeld.stand, voorbeeld));

        doe(&mut stand, &mut v, Opdracht::Toon { versie: None });
        regie.volg(&stand, 20);
        let ether = stand.vrij_kaartstandpunt(vast.clone(), false).stand;
        assert!(ongeveer(ether, voorbeeld), "de Ether toont wat het Voorbeeld liet zien");
        let b = regie.beeld(20 + 2 * T);
        assert_eq!(b.ether.provincie, Some(Onderdeel::PV26));
        assert!(ongeveer(b.ether.stand, ether));

        // de Videowand heeft geen naam bovenin: die blijft op het vaste Standpunt
        doe(&mut stand, &mut v, Opdracht::TikVideowandProvincie { provincie: Some(Onderdeel::PV26) });
        regie.volg(&stand, 3 * T);
        assert!(ongeveer(regie.beeld(5 * T).videowand.unwrap().stand, vast.stand));
    }

    #[test]
    fn de_vrije_camera_op_de_kaart_blijft_boven_het_land_en_niet_in_de_zaal() {
        let (mut stand, mut v, mut regie) = ps();
        doe(&mut stand, &mut v, kies(kaart::NEDERLAND, true));
        regie.volg(&stand, 0);
        doe(&mut stand, &mut v, Opdracht::ZetVrijeCamera { aan: true });
        regie.volg(&stand, 0);
        let mut tik = 0;
        let start = regie.beeld(0).ether.stand;
        let vooruit = Stuur { links: [0.0, 1.0], snel: true, ..Stuur::LOS };
        let standen = stuur(&mut regie, &mut tik, 2 * T, vooruit);
        let eind = standen.last().unwrap();
        assert_eq!(regie.beeld(tik).ether.wereld, Wereld::Kaart);
        let afstand = ((eind.positie[0] - start.positie[0]).powi(2) + (eind.positie[2] - start.positie[2]).powi(2)).sqrt();
        assert!(afstand > 20.0, "rijdt in km, niet in meter: {afstand}");
        assert!((eind.positie[1] - start.positie[1]).abs() < 1e-3, "de ruimte van de Zaal klemt niet");
        let omlaag = Stuur { omlaag: 1.0, snel: true, ..Stuur::LOS };
        let standen = stuur(&mut regie, &mut tik, 60 * T, omlaag);
        assert!(standen.iter().all(|s| s.positie[1] >= 2.0), "nooit door de Kaart");
    }

    fn ar_live() -> (Stand, u64, Cameraregie) {
        let (mut stand, mut v, mut regie) = ps();
        stand.gebruik_studio(Some(serde_json::from_value(serde_json::json!({
            "naam": "Proefstudio",
            "standen": [
                {"nummer": 3, "naam": "Totaal", "overscan": 1.15, "stand": {"positie": [0.0, 2.0, 8.0], "draai": 0.0, "helling": 0.0, "beeldhoek": 0.6}},
                {"nummer": 6, "naam": "Tafel", "overscan": 1.15, "stand": {"positie": [2.0, 1.7, 6.5], "draai": 0.3, "helling": 0.0, "beeldhoek": 0.26}}
            ]
        })).unwrap()));
        doe(&mut stand, &mut v, Opdracht::ZetStudiobeweging { beweging: Studiobeweging::In, tempo: None });
        zet_ar(&mut stand, &mut v, Onderdeel::PV27, "studio-6");
        doe(&mut stand, &mut v, Opdracht::Toon { versie: None });
        regie.volg(&stand, 0);
        (stand, v, regie)
    }

    fn zet_ar(stand: &mut Stand, v: &mut u64, provincie: Onderdeel, standpunt: &str) {
        doe(stand, v, Opdracht::ZetArKlaar { ar: Arbeeld::Provincie { provincie }, standpunt: Some(standpunt.into()) });
    }

    #[test]
    fn een_andere_provincie_op_dezelfde_studiocamera_laat_de_zoom_doorlopen() {
        let (mut stand, mut v, mut regie) = ar_live();
        let vast = standpunt(&stand, "studio-6");
        let ongestoord = regie.clone();
        assert!(regie.beeld(8 * T).ether.stand.beeldhoek < vast.beeldhoek * 0.99, "hij zoomt in");
        zet_ar(&mut stand, &mut v, Onderdeel::PV26, "studio-6");
        regie.volg(&stand, 8 * T);
        let b = regie.beeld(8 * T);
        assert_eq!(b.voorbeeld.stand, b.ether.stand, "het Voorbeeld toont het kader dat Take houdt");
        // ook met Knippen als overgang springt het kader niet terug
        doe(&mut stand, &mut v, Opdracht::ZetOvergang { overgang: Some(OvergangSoort::Knippen), overvloei_ms: None });
        doe(&mut stand, &mut v, Opdracht::Toon { versie: None });
        regie.volg(&stand, 9 * T);
        for tik in [9 * T, 12 * T, 90 * T] {
            assert_eq!(regie.beeld(tik).ether, ongestoord.beeld(tik).ether);
        }
    }

    #[test]
    fn een_andere_studiocamera_wacht_in_het_voorbeeld_en_begint_bij_take() {
        let (mut stand, mut v, mut regie) = ar_live();
        zet_ar(&mut stand, &mut v, Onderdeel::PV27, "studio-3");
        regie.volg(&stand, 8 * T);
        let vast = standpunt(&stand, "studio-3");
        assert_eq!(regie.beeld(30 * T).voorbeeld.stand, vast);
        doe(&mut stand, &mut v, Opdracht::Toon { versie: None });
        regie.volg(&stand, 30 * T);
        assert_eq!(regie.beeld(30 * T).ether.stand, vast);
        assert!(regie.beeld(38 * T).ether.stand.beeldhoek < vast.beeldhoek * 0.99);
    }

    #[test]
    fn stil_en_uitzoomen_beginnen_waar_de_studiocamera_is() {
        let (mut stand, mut v, mut regie) = ar_live();
        let (vast, snede) = (standpunt(&stand, "studio-6"), regie.beeld(0).ether.snede);
        let hier = regie.beeld(10 * T).ether.stand;
        doe(&mut stand, &mut v, Opdracht::ZetStudiobeweging { beweging: Studiobeweging::Stil, tempo: None });
        regie.volg(&stand, 10 * T);
        assert_eq!(regie.beeld(40 * T).ether.stand, hier, "Stil laat het kader staan");
        doe(&mut stand, &mut v, Opdracht::ZetStudiobeweging { beweging: Studiobeweging::Uit, tempo: None });
        regie.volg(&stand, 40 * T);
        assert!((regie.beeld(40 * T).ether.stand.beeldhoek - hier.beeldhoek).abs() < 1e-6);
        assert!(regie.beeld(120 * T).ether.stand.beeldhoek > vast.beeldhoek);
        assert_eq!(regie.beeld(120 * T).ether.snede, snede, "geen knip");
    }

    /// Wat de Stand over een camerasleutel zegt, is wat de camera doet. Anders blijft hij stil staan.
    #[test]
    fn het_voorbeeld_begint_voor_elke_sleutel_waar_de_stand_zegt() {
        let toets = |stand: Stand, mut v: u64, r: Ruimte, sleutels: &[&str]| {
            for sleutel in sleutels {
                let mut stand = stand.clone();
                let mut regie = Cameraregie::nieuw(&stand, 0, r.clone());
                doe(&mut stand, &mut v, Opdracht::ZetCameraKlaar { letter: Some((*sleutel).into()) });
                regie.volg(&stand, 1);
                let begin = stand.camerastand_van(sleutel).unwrap();
                let b = regie.beeld(1).voorbeeld;
                assert!(ongeveer(b.stand, begin), "{sleutel}: {:?} in plaats van {begin:?}", b.stand);
                assert_eq!((b.wereld, b.provincie), stand.wereld_en_provincie_van(sleutel), "{sleutel}");
            }
        };
        let families = [
            "A", "G", "E1", "Q", "boven-het-paneel", "aanschuiven-10-20", "partij-vast-10-20", "partij-boog-10-20", "partij-langs-10-20",
            "zaal-opbouw", "zaal-veeg", "coalitie-grens", "coalitie-langs", "paneel-zweef", "paneel-indalen",
        ];
        let plek = Some(Camerastand::uit_graden([1.0, 2.5, -4.0], 10.0, -8.0, 50.0));
        let (mut stand, mut v) = (Stand::default(), 0);
        doe(&mut stand, &mut v, Opdracht::BewaarStandpunt { naam: "Close-up".into(), stand: plek });
        toets(stand.clone(), v, ruimte(), &families);
        toets(stand, v, ruimte(), &["stoel-2-3-1", "stoel-langs-2-3-1", "stoel-indalen-2-3-1"]);
        let (mut stand, mut v, regie) = ps();
        doe(&mut stand, &mut v, Opdracht::BewaarStandpunt { naam: "Close-up".into(), stand: plek });
        toets(stand, v, regie.ruimte, &[&families[..], &["kaart-NL", "kaart-PV26"]].concat());
    }
}

//! De studio in één beeld (de Ether of het Voorbeeld) in de tijd: het paneel dat uit de tafel komt, de inhoud die wisselt
//! en het land dat van en naar de Kaart vliegt. Alles is een rekensom: [`Set::stap`] geeft een [`Opzet`] terug.

use std::collections::BTreeMap;

use gedeeld::ar::{Arbeeld, Paneeltekst};
use gedeeld::camera::Camerapunt;
use gedeeld::kaart::{DIKTE, LIFT, Wereld, indeling as kaartindeling};
use gedeeld::onderdeel::Onderdeel;
use gedeeld::sjabloon::Stijl;
use gedeeld::{Kleur, Stand};
use glam::{Affine3A, Quat, Vec3, Vec4};
use heaven_asset::{FontId, ImageId};

use super::net::{self, Net, Rij, licht};
use super::opzet::{Achter, Ding, Nieuw, Opzet, Scherven, Soort, Vlakbeeld};
use super::pakket::{Pakket, Plek};
use super::paneel;
use super::podium::Indeling;
use super::podiumset::{Podiumstaat, Verloop, plat};
use super::ruimte::{Houding, Kijk, uitloop, vloei, zacht};
use super::vlucht::{VERHOUDING, kadreer, kadreer_in, rechtop, vlucht};
use super::vormen::{self, Vormen};
use crate::kaart::{Landstaat, SPRONG_AAN, eindkleur, randkleur};
use crate::layout2d::vel::Vel;
use crate::layout2d::{Beeld, Beelden, Letterkast};

/// Hoe dicht de kleur van het glas is: de rest is de studio erachter.
const GLASTINT: f32 = 0.62;
/// De kleur en de dichtheid van het glas op het podium: lichter, zoals achter de grafieken van het programma.
const PODIUMGLAS: [f32; 3] = [0.30, 0.28, 0.38];
const PODIUMTINT: f32 = 0.62;
/// De lijst om het glas.
const LIJST: Kleur = Kleur { r: 214, g: 226, b: 255 };
/// Een ledwand in de studio is iets donkerder dan het beeld zelf.
const LEDWAND: Kleur = Kleur { r: 230, g: 230, b: 235 };
/// Zoveel draait het paneel van de camera weg, zodat je de dikte van het land ziet.
const WEGDRAAIEN: f32 = 0.32;
/// Seconden bij snelheid 100: de plaat komt omhoog, en de inhoud wisselt.
const PLAAT_DUUR: f32 = 0.6;
const WISSEL_DUUR: f32 = 0.25;
/// Wanneer de Provincies komen, hun kleur krijgen en wanneer de tekst verschijnt.
const LAND_START: f32 = 0.35;
const KLEUR_START: f32 = 0.85;
const TEKST_START: f32 = 1.0;
/// Het land staat iets boven de plaat, en is dikker dan op de Kaart.
const LAND_DIKTE: f32 = 2.6;
/// Deze tijd is alles er.
const KLAAR: f32 = 10.0;

/// Welk beeld van de Stand een studio toont.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bron {
    Ether,
    /// Wat er na Take te zien is. Staat er meteen, zonder beweging.
    Klaar,
}

/// De lettertypes en de logo's die er nu zijn, om te zien of de tekst opnieuw getekend moet worden.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Middelen {
    pub letters: Vec<FontId>,
    pub logos: Vec<Option<ImageId>>,
}

/// Wat een studio weet over dit beeld.
pub struct Invoer<'a> {
    pub stand: &'a Stand,
    /// Telt op bij elke andere Stand, en als er een logo of een lettertype binnenkomt.
    pub versie: u64,
    pub middelen: &'a Middelen,
    /// Of de Regie de Eerste Kamer op de ledwand zette, en daar cijfers voor zijn.
    pub eigen_ledwand: bool,
    pub punt: Camerapunt,
    /// Tijdens de sprong tussen het paneel en de Kaart: hoeveel seconden het land onderweg is naar de Kaart. Terug loopt
    /// dezelfde tijd achteruit.
    pub sprong: Option<f32>,
    /// Seconden sinds het vorige beeld, op de klok van deze uitgang.
    pub dt: f32,
    pub pakket: Option<&'a Pakket>,
    /// Bij een Bewegende camera: waar de tracking hem vond. `None` zolang hij hem kwijt is.
    pub gevonden: Option<Kijk>,
    pub indeling: (&'a Indeling, u32),
    /// Of het beeld van een camerastand al op de kaart staat, of van een Bewegende camera.
    pub binnen: &'a dyn Fn(Achter) -> bool,
    pub beelden: &'a Beelden,
    /// Waar de kaart op de ledwand komt.
    pub wandkaart: Beeld,
}

#[derive(Clone, PartialEq)]
struct Gebouwd {
    tekst: Paneeltekst,
    stijl: Stijl,
    middelen: Middelen,
    vormen: Vormen,
}

#[derive(PartialEq)]
enum Bordbron {
    Podium,
    Zetellijn,
}

pub struct Set {
    bron: Bron,
    kijk: Kijk,
    achter: Option<Achter>,
    zichtbaar: bool,
    snede: Option<u32>,
    /// Of het paneel al naar deze camera gedraaid is; daarna blijft het staan.
    gericht: bool,
    /// Waar het paneel in de studio staat, en hoe ver het blad ervoor doorloopt.
    paneelplek: Houding,
    voor: f32,
    /// De laatste camera op de Kaart met de Provincie die dan omhoog staat: daar vliegt het land heen, of vandaan.
    kaartcamera: Option<(Kijk, Option<Onderdeel>)>,
    /// Wat er op het paneel staat, hoe ver de plaat omhoog is, hoe lang de inhoud er al staat, en hoe ver hij weg is.
    getoond: Option<Arbeeld>,
    plaat: f32,
    tijd: f32,
    weg: f32,
    gebouwd: Option<Gebouwd>,
    podium: Podiumstaat,
    lijn: super::zetellijn::Zetellijn,
    bordbron: Bordbron,
    kleuren: Option<(Arbeeld, BTreeMap<Onderdeel, Kleur>)>,
    /// De vormen van het laatste [`Nieuw::blokken`]: eerst de lijst, dan de blokken van het paneel en die van het podium.
    net: Net,
    /// Hoeveel blokken van het paneel erin zitten, en de hoeveelste bouw van het podium.
    net_van: Option<(usize, u32)>,
    /// De laatste [`Invoer::versie`] die in beeld kwam.
    versie: Option<u64>,
}

fn op_kleur(k: Kleur, dekking: f32) -> Vec4 {
    licht(k).extend(dekking)
}

/// De volgorde waarin de Provincies opkomen, van zuid naar noord.
fn rangen() -> &'static [usize; 12] {
    static RANGEN: std::sync::OnceLock<[usize; 12]> = std::sync::OnceLock::new();
    RANGEN.get_or_init(|| {
        let zuid = |o: Onderdeel| kaartindeling().provincies.iter().find(|k| k.code == o).map_or(0.0, |k| k.labelpunt[1]);
        let mut volgorde: Vec<usize> = (0..12).collect();
        volgorde.sort_by(|a, b| zuid(Onderdeel::PROVINCIES[*a]).total_cmp(&zuid(Onderdeel::PROVINCIES[*b])));
        let mut uit = [0; 12];
        for (rang, i) in volgorde.into_iter().enumerate() {
            uit[i] = rang;
        }
        uit
    })
}

impl Set {
    pub fn nieuw(bron: Bron) -> Self {
        Self {
            bron,
            kijk: Kijk { plek: Vec3::ZERO, draai: Quat::IDENTITY, hoek: 0.4 },
            achter: None,
            zichtbaar: false,
            snede: None,
            gericht: false,
            paneelplek: Houding::NUL,
            voor: 1.0,
            kaartcamera: None,
            getoond: None,
            plaat: 0.0,
            tijd: 0.0,
            weg: 0.0,
            gebouwd: None,
            podium: Podiumstaat::default(),
            lijn: Default::default(),
            bordbron: Bordbron::Podium,
            kleuren: None,
            net: Net::default(),
            net_van: None,
            versie: None,
        }
    }

    /// Het studiobeeld dat nu in beeld is; ook als het land al onderweg is naar de Kaart.
    pub fn achter(&self) -> Option<Achter> {
        self.achter
    }

    /// Onthoudt waar de Kaart staat, ook als de studio niet te zien is. Het paneel is dan weg.
    pub fn rust(&mut self, punt: &Camerapunt) {
        self.volg_kaart(punt);
        self.lijn = Default::default();
        (self.zichtbaar, self.getoond, self.plaat) = (false, None, 0.0);
    }

    fn volg_kaart(&mut self, punt: &Camerapunt) {
        if punt.wereld == Wereld::Kaart {
            self.kaartcamera = Some((Kijk::van(&punt.stand), punt.provincie));
        }
    }

    /// Eén beeld verder. Roep hem alleen aan als er iets van de studio te zien is, en anders [`Set::rust`].
    pub fn stap(&mut self, i: &Invoer, letters: &mut Letterkast) -> (Opzet, Nieuw) {
        self.volg_kaart(&i.punt);
        let zichtbaar = i.punt.wereld == Wereld::Studio;
        let net_in_beeld = zichtbaar && !std::mem::replace(&mut self.zichtbaar, zichtbaar);
        let plek = i.pakket.map_or(Plek { positie: [0.0; 3], breedte: 0.9, voor: 0.6 }, |p| p.plek);
        let mut toon_achter = !zichtbaar;
        if zichtbaar {
            toon_achter = self.volg_camera(i, plek, net_in_beeld);
        }
        // zonder houvast geen paneel, en ook niet laten zakken: het zou op de verkeerde plek zakken
        let veilig = self.compact(i.stand).is_none_or(|compact| {
            // Gebruik alleen de ingemeten plek van deze camera. De algemene plek kan vóór een gast liggen.
            i.pakket
                .and_then(|p| p.bij(&i.punt.stand))
                .is_some_and(|(_, s)| s.plek.is_some() && !s.podium)
                && i.punt.feed.is_none()
                && i.stand
                    .standpunt(&compact.standpunt)
                    .is_some_and(|s| s.stand.positie == i.punt.stand.positie)
        });
        let houvast = veilig && (i.punt.feed.is_none() || i.gevonden.is_some());
        if !houvast && i.sprong.is_none() {
            (self.getoond, self.plaat, self.gebouwd) = (None, 0.0, None);
        }
        let wand = i.stand.studio.as_ref().and_then(|s| s.ledwand);
        let doel = i
            .stand
            .ar_in_beeld(self.bron == Bron::Klaar)
            .filter(|_| zichtbaar && houvast)
            .map(|ar| if i.punt.feed.is_some() || wand.is_none() { ar.zonder_zetellijn().unwrap_or(ar) } else { ar });
        self.wissel(i, doel);
        if !self.getoond.as_ref().is_some_and(Arbeeld::is_zetellijn) {
            self.lijn = Default::default();
        }

        let scherven = i.sprong.map(|t| Scherven {
            zee: licht(i.stand.stijl.kaart.zee),
            dicht: ((t - 0.08) / 0.5).clamp(0.0, 1.0),
            afstand: self.kijk.plek.distance(self.paneelplek.plek) * 1.3,
        });
        let mut opzet =
            Opzet { kijk: self.kijk, achter: self.achter.filter(|_| toon_achter), scherven, dingen: Vec::new(), tafel: None };
        let mut nieuw = Nieuw::default();
        if let Some(ar) = &self.getoond
            && ar.is_zetellijn()
        {
            if let (Some(pakket), Some(Achter::Stand(_))) = (i.pakket, opzet.achter) {
                if self.bordbron != Bordbron::Zetellijn {
                    self.lijn = Default::default();
                    self.bordbron = Bordbron::Zetellijn;
                }
                self.lijn.bouw(i, ar, letters, &mut nieuw);
                let aan = vloei(self.plaat) * (1.0 - vloei(self.weg));
                self.lijn.teken(i, pakket, &mut opzet, self.bron == Bron::Klaar, aan);
            }
            return (opzet, nieuw);
        }
        let mut wanden = Vec::new();
        if let Some(w) = wand.filter(|_| i.eigen_ledwand && i.punt.feed.is_none()) {
            let vorm = Houding::op(w.positie).groot(Vec3::new(w.breedte, w.hoogte, 1.0)).vorm();
            let rijen = vec![Rij::nieuw(vorm, op_kleur(LEDWAND, 1.0))];
            wanden.push(Ding { soort: Soort::Vlakken(Vlakbeeld::Ledwand), rijen, gespiegeld: false });
        }
        let Some(ar) = self.getoond.clone() else {
            opzet.dingen = wanden;
            return (opzet, nieuw);
        };
        self.toon(i, &ar, plek, wanden, &mut opzet, &mut nieuw, letters);
        (opzet, nieuw)
    }

    /// Neemt de camera over, en zet het paneel bij een nieuwe camera recht. Geeft of zijn beeld er is.
    fn volg_camera(&mut self, i: &Invoer, plek: Plek, net_in_beeld: bool) -> bool {
        let mut kijk = i.gevonden;
        let (mut eigen, mut op_podium, mut groot_scherm) = ((plek.positie, 1.0, 1.0), false, false);
        let achter = match i.punt.feed {
            Some(nummer) => Some(Achter::Camera(nummer)),
            None => i.pakket.and_then(|p| p.bij(&i.punt.stand)).map(|(n, s)| {
                if let Some(p) = s.plek {
                    let maat = s.plek_breedte.unwrap_or(plek.breedte) / plek.breedte;
                    eigen = (p, maat, s.plek_voor.map_or(maat, |v| v / plek.voor.max(0.05)));
                }
                (op_podium, groot_scherm) = (s.podium, s.groot_scherm);
                kijk = Some(Kijk::scheef(&i.punt.stand, s.kanteling));
                Achter::Stand(n)
            }),
        };
        if self.snede != Some(i.punt.snede) || net_in_beeld {
            (self.snede, self.gericht) = (Some(i.punt.snede), false);
        }
        // tot de tracking een bewegende camera terugvindt, vliegt het land naar waar hij ongeveer staat
        if kijk.is_none() && i.sprong.is_some() && !self.gericht {
            kijk = Some(Kijk::van(&i.punt.stand));
        }
        if let Some(kijk) = kijk {
            // na een knip kijkt het paneel naar de nieuwe camera; daarna blijft het staan
            if !self.gericht {
                if self.podium.aan != op_podium {
                    (self.podium.aan, self.gebouwd) = (op_podium, None);
                }
                (self.podium.groot_scherm, self.podium.oog) = (groot_scherm, kijk.plek);
                let (waar, maat, voor) = eigen;
                let naar = kijk.plek - Vec3::from(waar);
                let hoek = naar.x.atan2(naar.z);
                let draai = Quat::from_rotation_y(hoek - WEGDRAAIEN.copysign(hoek));
                self.paneelplek = Houding { plek: waar.into(), draai, maat: Vec3::splat(maat) };
                self.voor = voor;
                self.gericht = true;
            }
            self.kijk = kijk;
        }
        let achter = achter.filter(|a| (i.binnen)(*a));
        if achter.is_some() {
            self.achter = achter;
        }
        achter.is_some()
    }

    /// Laat de plaat stijgen of zakken, en wisselt wat erop staat.
    fn wissel(&mut self, i: &Invoer, doel: Option<Arbeeld>) {
        let dt = i.dt * f32::from(i.stand.stijl.snelheid.max(1)) / 100.0;
        if self.bron == Bron::Klaar {
            // het Voorbeeld toont meteen hoe het na Take staat
            if doel != self.getoond {
                (self.getoond, self.gebouwd) = (doel.clone(), None);
            }
            (self.plaat, self.tijd, self.weg) = (f32::from(u8::from(doel.is_some())), KLAAR, 0.0);
        } else if i.sprong.is_some() {
            // het paneel vliegt met wat erop staat; terug naar de studio staat het er meteen al
            if let Some(ar) = i.stand.ar_in_beeld(false) {
                if self.getoond.as_ref() != Some(&ar) {
                    (self.getoond, self.gebouwd) = (Some(ar), None);
                }
                (self.plaat, self.tijd, self.weg) = (1.0, KLAAR, 0.0);
            } else {
                // wie meteen na Take doorgaat, ziet het land onderweg zijn kleur krijgen
                self.tijd += dt;
            }
        } else {
            let richting = if doel.is_some() { 1.0 } else { -1.3 };
            self.plaat = (self.plaat + richting * dt / PLAAT_DUUR).clamp(0.0, 1.0);
            if doel.as_ref().is_some_and(Arbeeld::is_zetellijn) && self.getoond.as_ref().is_some_and(Arbeeld::is_zetellijn) {
                self.getoond = doel;
                self.weg = 0.0;
            } else if doel != self.getoond && doel.is_some() {
                // eerst gaat de oude inhoud weg
                self.weg += dt / WISSEL_DUUR;
                if self.getoond.is_none() || self.weg >= 1.0 {
                    let tijd = if self.plaat > 0.9 { LAND_START } else { 0.0 };
                    (self.getoond, self.tijd, self.weg, self.gebouwd) = (doel, tijd, 0.0, None);
                }
            } else {
                self.weg = 0.0;
                self.tijd += dt;
                if self.plaat == 0.0 && doel.is_none() {
                    self.getoond = None;
                }
            }
        }
    }

    #[expect(clippy::too_many_arguments, reason = "de opzet en wat er nieuw is, worden hier samen gevuld")]
    fn toon(
        &mut self,
        i: &Invoer,
        ar: &Arbeeld,
        plek: Plek,
        ledwand: Vec<Ding>,
        opzet: &mut Opzet,
        nieuw: &mut Nieuw,
        letters: &mut Letterkast,
    ) {
        let stand = i.stand;
        let dt = i.dt * f32::from(stand.stijl.snelheid.max(1)) / 100.0;
        let op_podium = self.podium.aan;
        let (b, h) = (plek.breedte, plek.breedte * VERHOUDING);
        let feed = i.punt.feed.is_some();
        let gewijzigd = self.versie.replace(i.versie) != Some(i.versie);
        self.bouw(i, ar, b, gewijzigd, letters, nieuw);

        let wand = stand.studio.as_ref().and_then(|s| s.ledwand);
        let omhoog = uitloop(self.plaat);
        let inhoud = 1.0 - vloei(self.weg);
        let (midden, schaal, waar) = if op_podium {
            let (plek, vak) = self.podium.landbegin(ar, wand, i.indeling.0);
            self.paneelplek = plek;
            kadreer_in(ar, vak)
        } else {
            kadreer(ar, b, h)
        };
        // het glas komt omhoog vanaf de tafel; op het podium hangt hier alleen het land dat wegvliegt
        let open = if op_podium { 1.0 } else { omhoog.max(0.001) };
        let mut hier = self.paneelplek.groot(self.paneelplek.maat * Vec3::new(1.0, open, 1.0)).vorm();
        // hoe ver het land onderweg is naar de Kaart
        let mut ver = 0.0;
        if let (Some(t), Some((kaart, _))) = (i.sprong, self.kaartcamera) {
            ver = zacht(t / SPRONG_AAN);
            let (knoop, paneel) = vlucht(ver, self.kijk, self.paneelplek, kaart, waar.extend(0.004), midden, schaal);
            hier = knoop.vorm() * paneel.vorm();
        }
        // glas, lijst en tekst blijven niet hangen als het land vertrekt
        let blijft = |begin: f32, duur: f32| i.sprong.map_or(1.0, |t| 1.0 - vloei((t - begin) / duur));
        let zicht = (self.plaat * 3.0).min(1.0);

        // een camera die beweegt toont de echte schermen al
        let podium = if feed {
            super::podiumset::Podiumdeel::default()
        } else {
            let v = Verloop {
                tijd: self.tijd,
                dt,
                omhoog,
                inhoud,
                blijft: blijft(0.0, 0.25),
                meteen: self.bron == Bron::Klaar,
                vliegt: i.sprong.is_some(),
            };
            self.podium.beweeg(i.pakket, wand, i.indeling.0, i.eigen_ledwand, &v)
        };

        let vlakken = |beeld, rijen: Vec<Rij>, gespiegeld| Ding { soort: Soort::Vlakken(beeld), rijen, gespiegeld };
        let d = &mut opzet.dingen;
        // de zaal van de Eerste Kamer hangt achter de ledwand, en de andere schermen ervoor
        let (kamer, schermen): (Vec<_>, Vec<_>) =
            podium.wanden.into_iter().partition(|w| w.soort == Soort::Vlakken(Vlakbeeld::Kamer));
        d.extend(kamer.into_iter().chain(ledwand).chain(schermen));

        let voet = omhoog * blijft(0.0, 0.2);
        let mut vloer = podium.vloer;
        if !op_podium
            && !i
                .pakket
                .and_then(|p| p.bij(&i.punt.stand))
                .is_some_and(|(_, s)| s.zonder_contact)
        {
            // Een korte kern aan de voet en een zachte uitloop tot de voorrand van het blad.
            let ruimte = (plek.voor * self.voor).max(0.0);
            for (breed, diep, sterkte) in [(1.26, 0.30, 0.34), (1.08, 0.075, 0.62)] {
                let diepte = ruimte.min(diep);
                let schaduw = hier
                    * Houding::op([0.0, 0.004, 0.12 * diepte]).vorm()
                    * plat()
                    * Affine3A::from_scale(Vec3::new(b * breed, diepte, 1.0));
                vloer.push(Rij::nieuw(schaduw, Vec4::new(0.0, 0.0, 0.0, sterkte * voet)));
            }
        }
        d.push(vlakken(Vlakbeeld::Vlek, vloer, false));
        if !op_podium && voet > 0.0 {
            let diep = plek.voor.max(0.05) * self.voor;
            let maat = Vec3::new(b * 1.5 * self.paneelplek.maat.x, diep, 1.0);
            // de voet van het paneel is de bovenkant van het vlak
            let blad = Houding::op(self.paneelplek.plek + Vec3::new(0.0, 0.003, diep / 2.0)).vorm()
                * plat()
                * Affine3A::from_scale(maat);
            d.push(Ding { soort: Soort::Spiegeling, rijen: vec![Rij::nieuw(blad, Vec4::splat(voet))], gespiegeld: false });
            opzet.tafel = Some(self.paneelplek.plek.y);
        }

        // het paneel zelf
        let (lijst, blokken) = self.blokrijen(hier, b, h, op_podium, zicht * blijft(0.15, 0.5), inhoud);
        let aantal = self.aantal_rijen();
        let weg = |n: usize| std::iter::repeat_n(Rij::WEG, n);
        let mut voorgrond: Vec<Rij> = weg(lijst.len()).chain(blokken).collect();
        voorgrond.extend(podium.blokken);
        voorgrond.resize(aantal, Rij::WEG);
        d.push(Ding { soort: Soort::Blokken, rijen: voorgrond, gespiegeld: !op_podium });
        let land = self.land(i, ar, gewijzigd, hier, (midden, schaal, waar.extend(0.004)), ver, inhoud, podium.land);
        d.extend(land.map(|l| Ding { soort: Soort::Land(Box::new(l)), rijen: Vec::new(), gespiegeld: !op_podium }));

        // het glas kijkt door naar hetzelfde beeld als de achtergrond
        if self.achter.is_some() {
            let k = &stand.stijl.kleuren;
            let (tint, vorm) = if op_podium {
                let glas = Vec3::from(PODIUMGLAS);
                let mengsel = (als_scherm(k.achtergrond).lerp(glas, 0.75), PODIUMTINT);
                let vorm = Houding::op([0.0, super::podium::HOOG / 2.0, 0.0]).groot(Vec3::new(
                    super::podium::BREED,
                    super::podium::HOOG,
                    1.0,
                ));
                (als_licht(mengsel.0).extend(mengsel.1), podium.glas.map(|g| g * vorm.vorm()))
            } else {
                let vorm = Houding::op([0.0, h / 2.0, -0.004]).groot(Vec3::new(b, h, 1.0));
                (licht(k.vlak).extend(GLASTINT), Some(hier * vorm.vorm()))
            };
            let dekking = zicht * blijft(0.15, 0.5);
            if let Some(vorm) = vorm.filter(|_| dekking > 0.0) {
                let rijen = vec![Rij::nieuw(vorm, Vec3::ONE.extend(dekking))];
                d.push(Ding { soort: Soort::Glas(tint), rijen, gespiegeld: !op_podium });
            }
        }
        if !op_podium {
            let rijen = lijst.into_iter().chain(weg(aantal - 4)).collect();
            d.push(Ding { soort: Soort::Blokken, rijen, gespiegeld: true });
            let f = vloei((self.tijd - TEKST_START) / 0.35) * inhoud * zicht * blijft(0.0, 0.25);
            let vorm = Houding::op([0.0, h / 2.0, 0.004]).groot(Vec3::new(b, h, 1.0)).vorm();
            d.push(vlakken(Vlakbeeld::Tekst, vec![Rij::nieuw(hier * vorm, Vec4::splat(f))], true));
        }
        d.push(vlakken(Vlakbeeld::Bord, podium.tekst, false));
        d.retain(|d| matches!(d.soort, Soort::Land(_)) || d.rijen.iter().any(Rij::zichtbaar));
    }

    /// Maakt de tekst en de vormen opnieuw als de cijfers, de Stijl of de logo's veranderden.
    fn compact<'a>(&self, s: &'a Stand) -> Option<&'a gedeeld::avond::Compact> {
        if self.bron == Bron::Klaar && s.klaar_ar.is_some() {
            s.avond.klaar.as_ref()
        } else {
            s.avond.ether.as_ref()
        }
    }

    fn bouw(&mut self, i: &Invoer, ar: &Arbeeld, b: f32, gewijzigd: bool, letters: &mut Letterkast, nieuw: &mut Nieuw) {
        let stand = i.stand;
        if !self.podium.aan && (self.gebouwd.is_none() || gewijzigd) {
            let tekst = self
                .compact(stand)
                .filter(|c| c.ar == *ar)
                .map_or_else(|| stand.paneeltekst(ar), |c| c.inhoud.clone());
            let stoelen = if *ar == Arbeeld::EersteKamerZaal {
                stand.stoelen_op_paneel()
            } else {
                Vec::new()
            };
            let vormen = vormen::vormen(ar, &tekst, &stoelen, &stand.stijl, b);
            let gebouwd = Gebouwd { tekst, stijl: stand.stijl.clone(), middelen: i.middelen.clone(), vormen };
            if self.gebouwd.as_ref() != Some(&gebouwd) {
                let mut vel = Vel::nieuw(letters, i.beelden, None);
                paneel::teken(&mut vel, &gebouwd.tekst, ar, &gebouwd.stijl);
                nieuw.tekst = Some(vel.streken);
                self.gebouwd = Some(gebouwd);
            }
        }
        if i.punt.feed.is_none() {
            let anders =
                (gewijzigd || !self.podium.toont(ar, i.indeling.1)) && self.podium.bouw(stand, ar, i.middelen, i.indeling);
            nieuw.wandkaart = self.podium.wandkaart();
            // de tekst ligt over de kaart op de ledwand, dus die gaat mee
            let terug = std::mem::replace(&mut self.bordbron, Bordbron::Podium) != Bordbron::Podium;
            if anders || terug || nieuw.wandkaart.is_some() {
                nieuw.bord = Some(self.podium.bord(letters, i.beelden, i.wandkaart));
            }
        }
        let paneel = self.gebouwd.as_ref().map_or(0, |g| g.vormen.lijst.len());
        let van = Some((paneel, self.podium.gebouwd));
        if std::mem::replace(&mut self.net_van, van) != van {
            let latten = std::iter::repeat_with(net::lat).take(4);
            let mut net = Net::default();
            for (rij, vorm) in
                latten.chain(std::iter::repeat_with(net::kubus).take(paneel)).chain(self.podium.vormen()).enumerate()
            {
                net.erbij(&vorm, rij as u32);
            }
            if net != self.net {
                self.net = net.clone();
                nieuw.blokken = Some(net);
            }
        }
    }

    fn aantal_rijen(&self) -> usize {
        self.net.punten.last().map_or(0, |p| p.rij as usize + 1)
    }

    /// De vier latten om het glas, en de blokken bij een beeld zonder land.
    fn blokrijen(&self, hier: Affine3A, b: f32, h: f32, op_podium: bool, dekking: f32, inhoud: f32) -> (Vec<Rij>, Vec<Rij>) {
        const DIK: f32 = 0.006;
        let lat = |maat: Vec3, voet: Vec3, vol: f32| {
            Rij::nieuw(hier * Houding::op(voet).groot(maat).vorm(), op_kleur(LIJST, vol * dekking))
        };
        let lijst = vec![
            lat(Vec3::new(b, DIK, 0.016), Vec3::new(0.0, h - DIK / 2.0, 0.0), 0.95),
            lat(Vec3::new(b, DIK, 0.016), Vec3::ZERO, 0.55),
            lat(Vec3::new(DIK, h, 0.016), Vec3::new(-b / 2.0, 0.0, 0.0), 0.6),
            lat(Vec3::new(DIK, h, 0.016), Vec3::new(b / 2.0, 0.0, 0.0), 0.6),
        ];
        let Some(v) = self.gebouwd.as_ref().map(|g| &g.vormen) else { return (lijst, Vec::new()) };
        let blok = |f: &vormen::Vorm| {
            let op = uitloop((self.tijd - LAND_START - f.na) / 0.6) * inhoud;
            if op_podium || op <= 0.0 { Rij::WEG } else { Rij::nieuw(hier * v.vlak * f.plek(op).vorm(), op_kleur(f.kleur, 1.0)) }
        };
        (lijst, v.lijst.iter().map(blok).collect())
    }

    /// Het land: op het paneel, onderweg naar de Kaart, of op het glas van het podium.
    #[expect(clippy::too_many_arguments, reason = "de plek van het land en hoe ver het is")]
    fn land(
        &mut self,
        i: &Invoer,
        ar: &Arbeeld,
        gewijzigd: bool,
        hier: Affine3A,
        (midden, schaal, waar): (Vec3, f32, Vec3),
        ver: f32,
        inhoud: f32,
        op_glas: Option<Landstaat>,
    ) -> Option<Landstaat> {
        let stijl = &i.stand.stijl.kaart;
        let kaartbeeld = ar.kaartbeeld();
        if gewijzigd || self.kleuren.as_ref().is_none_or(|k| k.0 != *ar) {
            let kleuren = if let Some(c) = self.compact(i.stand).filter(|c| c.ar == *ar) {
                c.kleuren
                    .iter()
                    .filter_map(|(p, k)| k.parse().ok().map(|k| (*p, k)))
                    .collect()
            } else {
                kaartbeeld
                    .as_ref()
                    .map(|kb| kb.kleuren(&i.stand.cijfers, stijl).provincies)
                    .unwrap_or_default()
            };
            self.kleuren = Some((ar.clone(), kleuren));
        }
        let kleuren = self.kleuren.as_ref().map(|k| &k.1);
        let op_podium = self.podium.aan;
        // op de Kaart ligt het land plat met het zuiden naar je toe; hier staat het rechtop
        let maat = Vec3::new(schaal, schaal * (LAND_DIKTE + (1.0 - LAND_DIKTE) * ver), schaal);
        let land = hier * Houding { plek: waar - rechtop() * (midden * maat), draai: rechtop(), maat }.vorm();
        // op het podium staat het land al op het glas of in het beeld van de ledwand, tot het naar de Kaart vliegt
        if kaartbeeld.is_none() || (op_podium && i.sprong.is_none()) {
            return op_glas;
        }
        let mut staat = Landstaat::default();
        staat.plaats(land.into());
        let mut te_zien = false;
        let alleen = ar.provincie();
        for (p, o) in Onderdeel::PROVINCIES.into_iter().enumerate() {
            let rang = if alleen.is_none() { rangen()[p] as f32 } else { 0.0 };
            let op = uitloop((self.tijd - LAND_START - rang * 0.035) / 0.45) * inhoud;
            if alleen.is_some_and(|q| q != o) || op <= 0.0 {
                staat.verberg(o);
                continue;
            }
            // op de Kaart staat de gekozen Provincie iets omhoog
            let omhoog = match (i.sprong, self.kaartcamera) {
                (Some(t), Some((_, Some(q)))) if q == o => LIFT * vloei((t - 0.7) / (SPRONG_AAN - 0.7)),
                _ => 0.0,
            };
            te_zien = true;
            // elk blok groeit uit de plaat naar voren
            staat.hoogte(o, op.max(0.01), (op - 1.0) * DIKTE * 0.4 + omhoog);
            let vol = eindkleur(kleuren.and_then(|k| k.get(&o)).copied(), false, stijl);
            let kleur = eindkleur(None, false, stijl).lerp(vol, vloei((self.tijd - KLEUR_START - rang * 0.05) / 0.4));
            // het glas op het podium heeft soms eigen kleuren; onderweg worden het die van de Kaart
            let kleur = self.podium.landkleur(o).filter(|_| op_podium).map_or(kleur, |k| licht(k).lerp(kleur, ver));
            // op de ledwand zijn de grenzen wit
            let wit = if op_podium { 1.0 - ver } else { 0.0 };
            staat.provincie(o, kleur, randkleur(kleur, stijl).lerp(Vec3::ONE, wit), kleur);
            if alleen.is_some() {
                staat.groeven(o, kleur * 0.3, 0.5 * op);
            }
        }
        te_zien.then_some(staat)
    }
}

/// Een kleur in de getallen van het scherm, en terug naar licht: zo mengt de Stijl het glas van het podium.
fn als_scherm(k: Kleur) -> Vec3 {
    Vec3::new(f32::from(k.r), f32::from(k.g), f32::from(k.b)) / 255.0
}

fn als_licht(c: Vec3) -> Vec3 {
    let k = (c.clamp(Vec3::ZERO, Vec3::ONE) * 255.0).round();
    licht(Kleur { r: k.x as u8, g: k.y as u8, b: k.z as u8 })
}

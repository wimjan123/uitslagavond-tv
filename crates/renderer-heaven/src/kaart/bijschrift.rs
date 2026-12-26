//! De namen, de uitslagen en de legenda bij de Kaart, als streken.
//!
//! In het totaalbeeld staan de uitslagen in één leesrichting naast het land. Na een rit naar een Provincie komt haar
//! zetelverdeling onder de Kaart. Met Graphics of op de Videowand blijven de labels op het land, en wijkt de legenda uit
//! voor de zichtbare Blokken.

use std::collections::BTreeMap;

use gedeeld::Kleur;
use gedeeld::camera::Camerastand;
use gedeeld::kaart::{self, DIKTE};
use gedeeld::kaartbeeld::{self, Labelvak, Legenda};
use gedeeld::onderdeel::Onderdeel;
use gedeeld::sjabloon::{Plek, Stijl, Uitlijning, luminantie};
use glam::{Vec2, Vec3, vec2};
use heaven_asset::{Fill, Gradient, Ink, Mix, Place, Rect, Stroke};

use super::laag::{Gegevens, KLEUR_DUUR};
use super::{Kaart, zetels};
use crate::layout2d::vel::{Letter, Vel, inkt, vak};

/// Letters van legenda en labels, in pixels bij 1080 beeldlijnen.
const LEGENDA_TITEL: f32 = 24.0;
const LEGENDA_TEKST: f32 = 21.0;
const LEGENDA_VAK: f32 = 22.0;
/// De ruimte in de legenda: aan de randen, tussen de vakken, na de titel, en tussen een vak en zijn tekst.
const LEGENDA_RAND: f32 = 24.0;
const LEGENDA_GAT: f32 = 14.0;
const LEGENDA_NA_TITEL: f32 = 10.0;
const LEGENDA_NA_VAK: f32 = 8.0;
/// De letters van een label; nooit kleiner dan [`Stijl::kleinste_letter`] ([`labelletters`]).
const LABEL_NAAM: f32 = 24.0;
const LABEL_WAARDE: f32 = 22.0;
/// Hoe dicht de achtergrond van de legenda is.
const LEGENDA_DEKKING: f32 = 0.98;
/// Een label staat op een plaatje in Vlak, zodat Accent ook leesbaar is op een lichte Provincie
/// (Binnen, of een lichte partijkleur): zo dicht, met deze ruimte rond de tekst, zonder ronding. De
/// Renderer mengt lineair: bij 0,82 bleef op Binnen een middengrijs plaatje over waarop Accent
/// net onder 4:1 kwam; bij 0,92 is dat ruim 6:1 (en Hoofd bijna 10:1).
const LABEL_DEKKING: f32 = 0.92;
const LABEL_RUIMTE: Vec2 = vec2(12.0, 4.0);
const LABEL_GAT: f32 = 18.0;
/// De lichtblauwe tekst van kolomkoppen en van een legenda zonder balk.
const LICHTBLAUW: Kleur = Kleur { r: 150, g: 220, b: 252 };
/// Donkerder dan dit is de zee donker genoeg om tekst zonder vlak op te zetten.
const DONKERE_ZEE: f32 = 0.05;

/// De kolommen naast het land: waar ze beginnen, hoe breed ze samen zijn, en waar de partij en de zetels staan.
pub(super) const KOLOMMEN_LINKS: f32 = 106.0;
pub(super) const KOLOMMEN_BOVEN: i32 = 114;
pub(super) const KOLOMBREEDTE: f32 = 544.0;
const RIJ_BOVEN: f32 = 213.0;
const RIJ_STAP: f32 = 60.0;
const RIJ_HOOG: f32 = 52.0;
const PARTIJ: f32 = 235.0;
const PARTIJ_VAK: f32 = 18.0;
const PARTIJ_NAAM: f32 = PARTIJ + 29.0;
/// Rechts blijft ruimte voor de zetels.
const PARTIJ_BREED: f32 = KOLOMBREEDTE - PARTIJ_NAAM - 64.0;

/// Waar de tekst bij het land staat.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Opmaak {
    OpKaart,
    NaastLand,
    OnderProvincie,
}

/// Waar een label in beeld staat, in pixels van 1920 × 1080.
#[derive(Clone, Debug, PartialEq)]
pub struct Label {
    pub provincie: Onderdeel,
    /// Het midden: op het labelpunt, of ernaast als het anders een ander label raakt ([`kaartbeeld::schik_labels`]).
    pub midden: [f32; 2],
    pub maat: [f32; 2],
    /// De korte naam van de grootste Partij, in een kolom, en de waarde ernaast.
    pub partij: String,
    pub waarde: String,
    /// Hoe dekkend de uitslag is tijdens de opbouw; de naam staat er dan al.
    pub uitslag: f32,
}

/// Alle tekst bij de Kaart in één beeld.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bijschriften {
    /// In pixels van 1920 × 1080, zonder de dekking hieronder.
    pub streken: Vec<Stroke>,
    /// Hoe dekkend alles samen is: het vloeit mee met de Kaart en met de camerarit.
    pub dekking: f32,
    pub labels: Vec<Label>,
    pub legenda: Option<(Legenda, Plek)>,
    /// Hoeveel Zetels er als Stoelen onder de Provincie staan.
    pub stoelen: u32,
}

/// Of de camera zo staat dat de kolommen naast het land passen: op het vaste Standpunt, of er vlakbij.
pub(super) fn staat_naast_het_land(s: &Camerastand) -> bool {
    let nl = kaart::standpunten()[0].stand;
    let vlakbij = Vec3::from(s.positie).distance(Vec3::from(nl.positie)) < 80.0
        && [(s.draai, nl.draai), (s.helling, nl.helling), (s.beeldhoek, nl.beeldhoek)].iter().all(|(a, b)| (a - b).abs() < 0.01);
    let links = || kaart::omvang_in_beeld(s, kaart::indeling().bbox, DIKTE).map(|o| (o[0] + 1.0) * 960.0);
    vlakbij && links().is_some_and(|x| x >= KOLOMMEN_LINKS + KOLOMBREEDTE + 12.0)
}

/// Waar een punt van de Kaart in beeld komt, in pixels van 1920 × 1080.
fn in_beeld(stand: &Camerastand, [x, z]: [f32; 2], y: f32) -> Option<[f32; 2]> {
    let [nx, ny] = stand.in_beeld([x, y, z])?;
    (nx.abs() < 1.1 && ny.abs() < 1.1).then_some([(nx + 1.0) * 960.0, (1.0 - ny) * 540.0])
}

/// De grootte van naam en waarde in een label: de vaste maat, of de kleinste letter van de Stijl
/// als die groter is.
fn labelletters(stijl: &Stijl) -> [f32; 2] {
    let kleinste = f32::from(stijl.kleinste_letter);
    [LABEL_NAAM.max(kleinste), LABEL_WAARDE.max(kleinste)]
}

/// Plan nieuwe uitslagen per partij achter de bestaande groepen. Een correctie
/// van het zetelaantal verschuift geen enkele eerder geplande provincie.
pub(super) fn vul_aan(
    tijden: &mut [f32; 12],
    oud: &BTreeMap<Onderdeel, (String, u64)>,
    nieuw: &BTreeMap<Onderdeel, (String, u64)>,
    nu: f32,
) {
    const STAP: f32 = 0.19;
    let mut volgende = 0.0;
    let mut laatste = None;
    for (i, p) in Onderdeel::PROVINCIES.iter().enumerate() {
        let Some((partij, _)) = nieuw.get(p) else {
            tijden[i] = 0.0;
            continue;
        };
        if oud.contains_key(p) && tijden[i] + STAP >= volgende {
            volgende = tijden[i] + STAP;
            laatste = Some(partij);
        }
    }
    let mut resterend: Vec<_> = Onderdeel::PROVINCIES
        .iter()
        .enumerate()
        .filter(|(_, p)| !oud.contains_key(p))
        .filter_map(|(i, p)| Some((i, &nieuw.get(p)?.0)))
        .collect();
    while let Some(&(_, partij)) = resterend.first() {
        if laatste.is_some_and(|vorige| vorige != partij) {
            volgende += KLEUR_DUUR;
        }
        volgende = volgende.max(nu);
        resterend.retain(|&(i, sleutel)| {
            if sleutel != partij {
                return true;
            }
            tijden[i] = volgende;
            volgende += STAP;
            false
        });
        laatste = Some(partij);
    }
}

/// Een naam die niet past, afgekapt met een beletselteken: het corps van de Stijl blijft staan.
fn afgekapt(vel: &mut Vel, naam: &str, l: Letter, ruimte: f32) -> String {
    if vel.breed(naam, l) <= ruimte {
        return naam.into();
    }
    let mut over: Vec<char> = naam.chars().collect();
    while over.pop().is_some() {
        let kort = format!("{}…", over.iter().collect::<String>().trim_end());
        if vel.breed(&kort, l) <= ruimte {
            return kort;
        }
    }
    String::new()
}

/// Alle tekst van `kaart` in dit beeld. Zonder Kaart in beeld is er niets.
pub(super) fn teken(vel: &mut Vel, kaart: &Kaart, g: &Gegevens) -> Bijschriften {
    let dekking = kaart.tekstdekking();
    if kaart.dekking <= 0.0 {
        return Bijschriften::default();
    }
    let stoelen = kaart.stoelen_totaal();
    if stoelen > 0 {
        vel.rond(vak(0.0, 580.0, 1920.0, 500.0), 0.0, onderschaduw());
    }
    let vrij = kaart.opmaak != Opmaak::OpKaart && luminantie(g.stijl.kaart.zee) < DONKERE_ZEE;
    if let Some((legenda, plek)) = &kaart.legenda {
        if kaart.kolommen() {
            teken_kolomkoppen(vel, *plek, &g.stijl);
        } else {
            teken_legenda(vel, legenda, *plek, &g.stijl, vrij);
        }
    }
    let labels = zet_labels(vel, kaart, g);
    for (label, opbouw) in &labels {
        teken_label(vel, label, opbouw, kaart, g, vrij);
        if stoelen > 0 {
            zetels::teken(vel, &kaart.stoelen, &g.stijl, label.midden.into(), kaart.stoel_tijd);
        }
    }
    Bijschriften {
        streken: std::mem::take(&mut vel.streken),
        dekking,
        labels: labels.into_iter().map(|(l, _)| l).collect(),
        legenda: kaart.legenda.clone(),
        stoelen,
    }
}

/// Een verloop naar donker, zodat de zetelverdeling leesbaar is over het land.
fn onderschaduw() -> Fill {
    let donker = |dekking| inkt(Kleur { r: 7, g: 21, b: 46 }, dekking);
    let stops = vec![(0.0, donker(0.0)), (0.42, donker(0.78)), (1.0, donker(0.94))];
    Fill::Gradient(Gradient { angle: std::f32::consts::PI, stops, mix: Mix::Screen })
}

fn teken_kolomkoppen(vel: &mut Vel, plek: Plek, stijl: &Stijl) {
    let l = vel.letter(&stijl.lettertypes.tekst, f32::from(stijl.kleinste_letter).max(22.0), inkt(LICHTBLAUW, 1.0));
    let kolom = |x: f32| vak(plek.x as f32 + x, plek.y as f32, KOLOMBREEDTE - x, plek.hoogte as f32);
    vel.schrijf_in(kolom(0.0), "Provincie", l, Uitlijning::Links);
    vel.schrijf_in(kolom(PARTIJ), "Grootste partij", l, Uitlijning::Links);
    vel.schrijf_in(kolom(0.0), "Zetels", l, Uitlijning::Rechts);
}

/// De balk met de titel en de kleurvakken, in het midden van zijn plek: die is ruim geschat.
fn teken_legenda(vel: &mut Vel, legenda: &Legenda, plek: Plek, stijl: &Stijl, vrij: bool) {
    let (font, tint) = if vrij { (&stijl.lettertypes.tekst, LICHTBLAUW) } else { (&stijl.lettertypes.kop, stijl.kleuren.hoofd) };
    let titel = vel.letter(font, LEGENDA_TITEL, inkt(tint, 1.0));
    let tekst = vel.letter(&stijl.lettertypes.tekst, LEGENDA_TEKST, inkt(stijl.kleuren.tekst, 1.0));
    let titelbreedte = vel.breed(&legenda.titel, titel) + LEGENDA_NA_TITEL;
    let breedtes: Vec<f32> = legenda
        .vakken
        .iter()
        .map(|v| LEGENDA_VAK + if v.tekst.is_empty() { 0.0 } else { LEGENDA_NA_VAK + vel.breed(&v.tekst, tekst) })
        .collect();
    let breed = 2.0 * LEGENDA_RAND + titelbreedte + breedtes.iter().map(|b| LEGENDA_GAT + b).sum::<f32>();
    let (boven, hoog) = (plek.y as f32, plek.hoogte as f32);
    let mut x = plek.x as f32 + (plek.breedte as f32 - breed) / 2.0;
    if !vrij {
        vel.vlak(vak(x, boven, breed, hoog), inkt(stijl.kleuren.vlak, LEGENDA_DEKKING));
    }
    x += LEGENDA_RAND;
    vel.schrijf_in(vak(x, boven, titelbreedte, hoog), &legenda.titel, titel, Uitlijning::Links);
    x += titelbreedte + LEGENDA_GAT;
    for (v, breed) in legenda.vakken.iter().zip(breedtes) {
        let kleur = v.kleur.map_or_else(|| van_licht(super::eindkleur(None, false, &stijl.kaart)), |k| inkt(k, 1.0));
        vel.vlak(vak(x, boven + (hoog - LEGENDA_VAK) / 2.0, LEGENDA_VAK, LEGENDA_VAK), kleur);
        vel.schrijf_in(vak(x + LEGENDA_VAK + LEGENDA_NA_VAK, boven, breed, hoog), &v.tekst, tekst, Uitlijning::Links);
        x += breed + LEGENDA_GAT;
    }
}

/// Een kleur in lineair licht als inkt voor een streek.
fn van_licht(k: Vec3) -> Ink {
    let scherm = |c: f32| if c <= 0.0031308 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 };
    [scherm(k.x), scherm(k.y), scherm(k.z), 1.0]
}

/// De letters van naam en waarde in een label.
struct Labelopbouw {
    naam: (&'static str, Letter),
    waarde: Letter,
}

/// Waar de labels staan: alleen dat van de opgetilde Provincie, of alle twaalf bij heel Nederland, en waar ze elkaar
/// zouden raken iets uit elkaar.
fn zet_labels(vel: &mut Vel, kaart: &Kaart, g: &Gegevens) -> Vec<(Label, Labelopbouw)> {
    if !kaart.labels_aan {
        return Vec::new();
    }
    let (stijl, focus) = (&g.stijl, kaart.tekstfocus());
    let [naam_px, waarde_px] = labelletters(stijl);
    let (k, l) = (&stijl.kleuren, &stijl.lettertypes);
    let (naam, waarde) = match kaart.opmaak {
        Opmaak::OpKaart => ((&l.kop, naam_px), (&l.cijfers, waarde_px, k.accent)),
        Opmaak::NaastLand => ((&l.tekst, waarde_px), (&l.cijfers, waarde_px.max(24.0), k.hoofd)),
        Opmaak::OnderProvincie => ((&l.tekst, naam_px.max(30.0)), (&l.tekst, waarde_px.max(24.0), k.tekst)),
    };
    let naam = vel.letter(naam.0, naam.1, inkt(k.hoofd, 1.0));
    let mut uit = Vec::new();
    for (i, p) in Onderdeel::PROVINCIES.into_iter().enumerate() {
        let Some(kader) = kaart::indeling().provincies.iter().find(|k| k.code == p) else { continue };
        let gekozen = focus.is_none_or(|f| f == p);
        let anker = in_beeld(&kaart.camera, kaart::naar_kaart(kader.labelpunt), DIKTE + kaart.lift[i]);
        let Some(anker) = anker.filter(|_| gekozen) else { continue };
        let uitslag = kaart.rijdekking(i);
        let waarde = vel.letter(waarde.0, waarde.1, inkt(waarde.2, uitslag));
        let tekst = &kaart.waarden[i];
        let (nb, wb) = (vel.breed(&kader.naam, naam), vel.breed(tekst, waarde));
        // zonder waarde neemt die ook geen ruimte in
        let erbij = |maat: f32| if tekst.is_empty() { 0.0 } else { maat };
        let maat = match kaart.opmaak {
            Opmaak::OpKaart => vec2(nb.max(wb), naam.regel() + erbij(waarde.regel())) + 2.0 * LABEL_RUIMTE,
            Opmaak::NaastLand => vec2(KOLOMBREEDTE, RIJ_HOOG),
            Opmaak::OnderProvincie => {
                vec2(nb + erbij(LABEL_GAT + wb), naam.regel().max(erbij(waarde.regel()))) + 2.0 * LABEL_RUIMTE
            }
        };
        let winnaar = kaart.kleuren.winnaars.get(&p).filter(|_| kaart.kolommen());
        let partij = winnaar.map_or(String::new(), |(sleutel, _)| {
            let kort = g.cijfers.partij(sleutel).map_or(sleutel.as_str(), |p| &p.kort);
            let l = vel.letter(&stijl.lettertypes.tekst, waarde_px, inkt(k.hoofd, 1.0));
            afgekapt(vel, kort, l, PARTIJ_BREED - 4.0)
        });
        let label = Label { provincie: p, midden: anker, maat: maat.into(), partij, waarde: tekst.clone(), uitslag };
        uit.push((i, label, Labelopbouw { naam: (&kader.naam, naam), waarde }));
    }
    let vakken: Vec<_> = uit.iter().map(|(_, l, _)| Labelvak { anker: l.midden, maat: l.maat }).collect();
    for ((i, label, _), plek) in uit.iter_mut().zip(kaartbeeld::schik_labels(&vakken)) {
        label.midden = match kaart.opmaak {
            Opmaak::OpKaart => plek,
            Opmaak::NaastLand => [KOLOMMEN_LINKS + KOLOMBREEDTE / 2.0, RIJ_BOVEN + *i as f32 * RIJ_STAP],
            Opmaak::OnderProvincie => [960.0, if kaart.stoelen.is_empty() { 786.0 } else { 715.0 }],
        };
    }
    uit.into_iter().map(|(_, l, o)| (l, o)).collect()
}

fn teken_label(vel: &mut Vel, label: &Label, opbouw: &Labelopbouw, kaart: &Kaart, g: &Gegevens, vrij: bool) {
    let (maat, midden) = (Vec2::from(label.maat), Vec2::from(label.midden));
    let plaat = Rect::new(midden - maat / 2.0, midden + maat / 2.0);
    if !vrij {
        vel.vlak(plaat, inkt(g.stijl.kleuren.vlak, LABEL_DEKKING));
    }
    let ((naam, letter), waarde) = (opbouw.naam, opbouw.waarde);
    match kaart.opmaak {
        Opmaak::OpKaart => {
            let regel = |boven: f32, l: Letter| vak(plaat.low.x, plaat.low.y + LABEL_RUIMTE.y + boven, maat.x, l.regel());
            vel.schrijf_in(regel(0.0, letter), naam, letter, Uitlijning::Midden);
            vel.schrijf_in(regel(letter.regel(), waarde), &label.waarde, waarde, Uitlijning::Midden);
        }
        Opmaak::OnderProvincie => {
            let binnen = plaat.grow(-LABEL_RUIMTE);
            vel.schrijf_in(binnen, naam, letter, Uitlijning::Links);
            vel.schrijf_in(binnen, &label.waarde, waarde, Uitlijning::Rechts);
        }
        Opmaak::NaastLand => {
            vel.schrijf_in(plaat, naam, letter, Uitlijning::Links);
            vel.schrijf_in(plaat, &label.waarde, waarde, Uitlijning::Rechts);
            if label.partij.is_empty() {
                return;
            }
            if let Some(kleur) = kaart.kleuren.provincies.get(&label.provincie) {
                let blokje = vak(plaat.low.x + PARTIJ, midden.y - PARTIJ_VAK / 2.0, PARTIJ_VAK, PARTIJ_VAK);
                vel.vlak(blokje, inkt(*kleur, label.uitslag));
            }
            let partij = letter.in_inkt(inkt(g.stijl.kleuren.hoofd, label.uitslag));
            let cel = vak(plaat.low.x + PARTIJ_NAAM, plaat.low.y, PARTIJ_BREED, maat.y);
            vel.schrijf_in(cel, &label.partij, partij, Uitlijning::Links);
        }
    }
}

impl Bijschriften {
    /// De streken voor een beeld van deze breedte.
    pub(super) fn op_maat(&self, breedte: u32) -> Vec<Stroke> {
        if self.dekking <= 0.0 || self.streken.is_empty() {
            return Vec::new();
        }
        let mut streken = self.streken.clone();
        crate::layout2d::vel::op_pixels(&mut streken, breedte as f32 / 1920.0);
        if self.dekking < 1.0 { vec![Stroke::Group { place: Place::faded(self.dekking), strokes: streken }] } else { streken }
    }
}

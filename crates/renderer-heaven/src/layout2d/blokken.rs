//! Tekent de inhoud van één ingevuld Blok op een [`Vel`], met (0, 0) linksboven in de Plek van het Blok. Hier staan de
//! gewone Blokken; de grafieken hebben hun eigen bestand. Een nieuw Blok: een tak in [`teken_inhoud`].

use gedeeld::Kleur;
use gedeeld::sjabloon::{
    Getalwaarde, IngevuldBlok, IngevuldVerloop, Inhoud, LETTER_VET, LICHT_VANAF, Partijlabel, Uitlijning, Zeteldeel, luminantie,
};
use glam::{Vec2, vec2};
use heaven_asset::{Border, Fill, Gradient, Ink, Mix, Place, Rect, Stroke};

use super::animatie::zacht_uit;
use super::glasplaten::{Glas, Platentijd};
use super::strook::Strooktijd;
use super::vel::{Letter, Vel, WIT, deel, inkt, met_dekking, plaats, vak};
use super::{grafieken, kabinetsteller, stemming, strook, zetelbalk};

/// Waar de inhoud van een Blok in zijn beweging is.
#[derive(Clone, Copy, Debug)]
pub(super) struct Tijdstip<'a> {
    /// Hoe ver optellen is: 0 bij nul, 1 bij het eigen getal.
    pub teller: f32,
    /// Bij Bijwerken: wat er stond, zolang getallen tellen en balken schuiven.
    pub vorig: Option<Vorig<'a>>,
    /// Hoe groot een Getal is door de puls bij een meerderheid.
    pub puls: f32,
    /// Seconden sinds de Graphic in beeld begon te komen, bij snelheid 100: dan groeien de kolommen.
    pub groei: f32,
    /// Waar de Opbouw in de Zaal is.
    pub strook: Strooktijd<'a>,
    pub platen: Platentijd,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Vorig<'a> {
    pub inhoud: &'a Inhoud,
    /// Hoe ver onderweg van de oude naar de nieuwe stand, 0 tot 1.
    pub voortgang: f32,
}

impl Tijdstip<'_> {
    /// Alles staat er.
    pub fn klaar(uitzendtijd: f64) -> Self {
        Tijdstip {
            teller: 1.0,
            vorig: None,
            puls: 1.0,
            groei: f32::INFINITY,
            strook: Strooktijd::Vol,
            platen: Platentijd { komst: 1.0, vertrek: 0.0, uitzendtijd },
        }
    }
}

/// Een getal onderweg van `van` naar `naar`.
pub(super) fn tel(van: i64, naar: i64, voortgang: f32) -> i64 {
    van + ((naar - van) as f32 * voortgang).round() as i64
}

/// Of donkere letters op deze kleur beter te lezen zijn dan witte ([`gedeeld::sjabloon::tekst_op`]).
pub(super) fn is_licht(k: Kleur) -> bool {
    luminantie(k) > LICHT_VANAF
}

/// Wit of donker: wat leesbaar is op deze kleur.
pub(super) fn leesbaar_op(k: Kleur) -> Ink {
    if is_licht(k) { inkt(Kleur { r: 0x0d, g: 0x12, b: 0x20 }, 1.0) } else { WIT }
}

/// De kleur van een deel van een grafiek, met zijn eigen dekking.
pub(super) fn deelkleur(d: &Zeteldeel) -> Ink {
    inkt(d.kleur, deel(d.dekking))
}

fn verloopvulling(v: &IngevuldVerloop) -> Fill {
    let (van, tot) = (deel(v.van), deel(v.tot).max(deel(v.van)));
    Fill::Gradient(Gradient {
        angle: f32::from(v.richting).to_radians(),
        stops: vec![(van, inkt(v.begin, deel(v.begin_dekking))), (tot, inkt(v.eind, deel(v.eind_dekking)))],
        mix: Mix::Screen,
    })
}

/// Tekent het Blok met deze `breedte`: bij een Vlak om Tekst smaller dan zijn Plek.
pub(super) fn teken_inhoud(vel: &mut Vel, blok: &IngevuldBlok, breedte: f32, t: &Tijdstip) {
    let (b, h) = (breedte, blok.plek.hoogte as f32);
    let heel = vak(0.0, 0.0, b, h);
    let k = inkt(blok.kleur, 1.0);
    match &blok.inhoud {
        Inhoud::Vlak { hoek, dekking, verloop, draaiing, rand, om_tekst: _ } => {
            if *dekking == 0 && verloop.is_none() && rand.is_none() || b <= 0.0 {
                return;
            }
            let rect = vel.in_beeld(heel);
            let kaart = Stroke::Card {
                rect,
                radii: [f32::from(*hoek); 4],
                fill: verloop.as_ref().map_or(Fill::Ink(met_dekking(k, deel(*dekking))), verloopvulling),
                border: rand.map(|(rk, rd, dikte)| Border { wide: f32::from(dikte), ink: inkt(rk, deel(rd)) }),
            };
            if *draaiing == 0 {
                vel.streken.push(kaart);
            } else {
                let plek = Place::turned(rect.middle(), f32::from(*draaiing).to_radians(), Vec2::ONE);
                vel.groep(plek, |vel| vel.streken.push(kaart));
            }
        }
        Inhoud::Glasplaten { dekking, vervaag_rechts } => {
            if let Some(pass) = vel.glasplaten {
                let glas = Glas::op(blok.kleur, vec2(b, h), *dekking, *vervaag_rechts, t.platen);
                let data = bytemuck::bytes_of(&glas).into();
                vel.streken.push(Stroke::Own { rect: vel.in_beeld(heel), pass, data, images: [None; 4] });
            }
        }
        Inhoud::Lijn { dekking } => vel.vlak(heel, met_dekking(k, deel(*dekking))),
        Inhoud::Tekst { tekst, letter, grootte, uitlijning, een_regel } => {
            let l = vel.letter(letter, f32::from(*grootte), k);
            if *een_regel {
                let l = vel.passend(tekst, l, b);
                vel.schrijf_in(heel, tekst, l, *uitlijning);
            } else {
                let regels = vel.regels(tekst, l, b);
                vel.schrijf_regels(heel, &regels, l, *uitlijning);
            }
        }
        Inhoud::Getal { waarde, letter, grootte, uitlijning, .. } => {
            let tekst = getal_op(waarde, t);
            let l = vel.letter(letter, f32::from(*grootte), k);
            // past het niet (de teller op 100 of meer), dan wordt de letter kleiner
            let l = vel.passend(&tekst, l, b);
            if t.puls == 1.0 {
                vel.schrijf_in(heel, &tekst, l, *uitlijning);
            } else {
                let breed = vel.breed(&tekst, l);
                let midden = vel.hoek + vec2(plaats(b, breed, *uitlijning) + breed / 2.0, h / 2.0);
                vel.groep(Place::turned(midden, 0.0, Vec2::splat(t.puls)), |vel| vel.schrijf_in(heel, &tekst, l, *uitlijning));
            }
        }
        Inhoud::Partijlogo { logo, kort, kleur, hoek } => {
            if let Some(beeld) = vel.beeld(logo.as_deref()) {
                vel.passend_beeld(heel, beeld, Uitlijning::Midden, 1.0);
            } else {
                vel.rond(heel, f32::from(*hoek), Fill::Ink(inkt(*kleur, 1.0)));
                let grootte = if kort.chars().count() > 4 { h * 0.22 } else { h * 0.32 };
                let l = vel.letter(LETTER_VET, grootte.round(), leesbaar_op(*kleur));
                let l = vel.passend(kort, l, b);
                vel.schrijf_in(heel, kort, l, Uitlijning::Midden);
            }
        }
        Inhoud::Foto { foto, naam: _, hoek, voorletters, vlakkleur, letter } => {
            let hoek = f32::from(*hoek);
            if let Some(beeld) = vel.beeld(foto.as_deref()) {
                // Een portret staat vrijstaand op het paneel ([`super::vrijstaand`]): even hoog als het vlak tot
                // [`PORTRET_ZICHTBAAR`] van de foto, in het midden, en nooit breder dan het vlak. Zo zijn hoofd en
                // schouders te zien; de onderkant valt weg in het verloop eronder.
                let maat = beeld.maat * (h / (beeld.maat.y * PORTRET_ZICHTBAAR)).min(b / beeld.maat.x);
                let hoog = maat.y.min(h);
                let part = Rect::new(Vec2::ZERO, vec2(1.0, hoog / maat.y));
                let foto = vak((b - maat.x) / 2.0, 0.0, maat.x, hoog);
                if hoek > 0.0 {
                    vel.geknipt(heel, hoek, |vel| vel.deel_van_beeld(foto, beeld, part, 1.0));
                } else {
                    vel.deel_van_beeld(foto, beeld, part, 1.0);
                }
            } else {
                // geen foto: de voorletters in de kleur van het Blok op de partijkleur; op een donkere partijkleur in wit
                vel.rond(heel, hoek, Fill::Ink(inkt(*vlakkleur, 1.0)));
                let l = vel.letter(letter, (h * 0.5).round(), if is_licht(*vlakkleur) { k } else { WIT });
                let l = vel.passend(voorletters, l, b);
                vel.schrijf_in(heel, voorletters, l, Uitlijning::Midden);
            }
        }
        Inhoud::Partijregel { logo, kort, partijkleur, letter, grootte, tekst, tekstletter, tekstgrootte } => {
            // op één regel: het logo of de korte naam op een vlak dat om de naam past, dan de tekst
            let mut x = 0.0;
            if let Some(beeld) = vel.beeld(logo.as_deref()) {
                let breed = beeld.maat.x * (heel.size() / beeld.maat).min_element();
                vel.passend_beeld(heel, beeld, Uitlijning::Links, 1.0);
                x = breed + 16.0;
            } else if !kort.is_empty() {
                let l = vel.letter(letter, f32::from(*grootte), leesbaar_op(*partijkleur));
                let breed = vel.breed(kort, l) + 28.0;
                vel.vlak(vak(0.0, 0.0, breed, h), inkt(*partijkleur, 1.0));
                vel.schrijf_in(vak(14.0, 0.0, breed, h), kort, l, Uitlijning::Links);
                x = breed + 16.0;
            }
            let l = vel.letter(tekstletter, f32::from(*tekstgrootte), k);
            let l = vel.passend(tekst, l, b - x);
            vel.schrijf_in(vak(x, 0.0, b - x, h), tekst, l, Uitlijning::Links);
        }
        Inhoud::Programmalogo { logo, tekst, letter, dekking } => {
            if let Some(beeld) = vel.beeld(logo.as_deref()) {
                vel.passend_beeld(heel, beeld, Uitlijning::Rechts, deel(*dekking));
            } else {
                let l = vel.letter(letter, (h * 0.3).round(), met_dekking(k, deel(*dekking)));
                let l = vel.passend(tekst, l, b);
                vel.schrijf_in(heel, tekst, l, Uitlijning::Rechts);
            }
        }
        // De achtergrond van een Sjabloon: vult de hele Plek, het midden blijft in beeld.
        Inhoud::Afbeelding { bestand, dekking } => {
            if let Some(beeld) = vel.beeld(Some(bestand)) {
                let zichtbaar = heel.size() / (beeld.maat * (heel.size() / beeld.maat).max_element());
                let low = (Vec2::ONE - zichtbaar) / 2.0;
                vel.deel_van_beeld(heel, beeld, Rect::new(low, low + zichtbaar), deel(*dekking));
            }
        }
        Inhoud::Partijlabels { labels, letter, naamletter, grootte, tekstkleur, naamkleur, kaartjes } => {
            let g = f32::from(*grootte);
            if *kaartjes {
                // de naam in Tekst, net als het getal: geel is voor koppen
                let letters = [
                    vel.letter(letter, (g * 1.5).round(), inkt(*tekstkleur, 1.0)),
                    vel.letter(naamletter, g, inkt(*tekstkleur, 1.0)),
                ];
                teken_kaartjes(vel, labels, letters, k, b, h);
            } else if !labels.is_empty() {
                let letters = [
                    vel.letter(letter, (g * 1.4).round(), inkt(*tekstkleur, 1.0)),
                    vel.letter(naamletter, g, inkt(*naamkleur, 1.0)),
                ];
                teken_labels(vel, labels, letters, k, b, h);
            }
        }
        Inhoud::Opbouwlabel { labels, letter, naamletter, grootte, tekstkleur, naamkleur } => {
            let Some((kleur, sinds)) = t.strook.aan_de_beurt() else { return };
            let Some(label) = labels.iter().find(|l| l.kleur == kleur) else { return };
            let g = f32::from(*grootte);
            let zetels = vel.letter(letter, (g * 2.1).round(), inkt(*tekstkleur, 1.0));
            let naam = vel.letter(naamletter, g, inkt(*naamkleur, 1.0));
            let f = zacht_uit(sinds / OPBOUWLABEL_S);
            let mut plek = Place::turned(vel.in_beeld(heel).middle(), 0.0, Vec2::splat(0.94 + 0.06 * f));
            plek.turn.translation.y += (24.0 * (1.0 - f)).round();
            vel.groep(plek, |vel| teken_opbouwlabel(vel, label, zetels, naam, met_dekking(k, 0.94), b, h));
        }
        Inhoud::Zetelbalk { .. } => zetelbalk::teken(vel, &blok.inhoud, k, b, h, t.vorig),
        Inhoud::Zetelstrook { .. } => strook::teken(vel, &blok.inhoud, k, b, &t.strook),
        Inhoud::Uitslaggrafiek { .. } => grafieken::teken_uitslag(vel, &blok.inhoud, b, h, t.vorig),
        Inhoud::Kolommengrafiek { .. } => grafieken::teken_kolommen(vel, &blok.inhoud, b, h, t.groei),
        Inhoud::Verloopgrafiek { .. } => grafieken::teken_verloop(vel, &blok.inhoud, k, b, h, t.groei),
        Inhoud::Duidingsgrafiek { .. } => grafieken::teken_duiding(vel, &blok.inhoud, k, b, h),
        Inhoud::Kabinetsteller { .. } => kabinetsteller::teken(vel, &blok.inhoud, k, b, t.teller),
        Inhoud::Stemmingsbalk { .. } => stemming::teken_balk(vel, &blok.inhoud, k, b, h),
        Inhoud::Uitkomst { .. } => stemming::teken_uitkomst(vel, &blok.inhoud, k, b),
        Inhoud::Fractielijst { .. } => stemming::teken_fractielijst(vel, &blok.inhoud, b, h),
        Inhoud::Namenlijst { .. } => stemming::teken_namenlijst(vel, &blok.inhoud, k, b, h),
    }
}

/// Hoe lang het grote label van een Partij in de Opbouw over zijn komst doet, in seconden.
const OPBOUWLABEL_S: f32 = 0.3;

/// Welk deel van een portretfoto, van boven af, in het fotovlak past: de rest valt onder het vlak. Driekwart: hoofd en
/// schouders groot, zoals een nieuwsportret (council ronde 6).
const PORTRET_ZICHTBAAR: f32 = 0.75;

/// Wat een Getal nu toont: bij optellen vanaf nul, bij Bijwerken vanaf het oude getal.
fn getal_op(waarde: &Getalwaarde, t: &Tijdstip) -> String {
    let Some(doel) = waarde.getal() else { return waarde.tekst() };
    let nu = match t.vorig {
        Some(Vorig { inhoud: Inhoud::Getal { waarde: oud, .. }, voortgang }) => tel(oud.getal().unwrap_or(0), doel, voortgang),
        _ => tel(0, doel, t.teller),
    };
    waarde.tekst_bij(nu)
}

/// Ruimte tussen de kaartjes van Partijlabels, en om de rij heen.
const KAARTJE_TUSSEN: f32 = 6.0;
/// Het kleurteken bovenaan een kaartje: een balkje in de partijkleur, even breed op elk kaartje (hooguit het kaartje
/// min 12 px), midden boven het getal. Een band over het hele kaartje werd bij een lange naam breder en las als een
/// tweede grafiek (council ronde 4).
const KAARTJE_BAND: f32 = 12.0;
const KAARTJE_TEKEN: f32 = 56.0;

/// De Zetels en de korte naam van een label, elk als ze aan staan, met hun letter.
fn labelregels(l: &Partijlabel, [zetels, naam]: [Letter; 2]) -> Vec<(String, Letter)> {
    l.zetels.map(|z| (z.to_string(), zetels)).into_iter().chain(l.kort.clone().map(|k| (k, naam))).collect()
}

/// Eén rij kaartjes in de volgorde van de Stoelen van links naar rechts, op één donkere balk zodat de Zaal er niet
/// doorheen schijnt: per Partij een band in de partijkleur bovenaan, de Zetels en daaronder de naam. Een kaartje is zo
/// breed als wat erop moet, zodat een lange naam als GL-PvdA niet kleiner hoeft dan de rest.
fn teken_kaartjes(vel: &mut Vel, labels: &[Partijlabel], letters: [Letter; 2], vlakkleur: Ink, b: f32, h: f32) {
    vel.vlak(vak(0.0, 0.0, b, h), met_dekking(vlakkleur, 0.97));
    let regels: Vec<_> = labels.iter().map(|l| labelregels(l, letters)).collect();
    let nodig: Vec<f32> = regels.iter().map(|r| r.iter().map(|(t, l)| vel.breed(t, *l)).fold(0.0, f32::max) + 20.0).collect();
    let ruimte = b - KAARTJE_TUSSEN * (labels.len() as f32 + 1.0);
    let totaal = nodig.iter().sum::<f32>().max(1.0);
    let (mut x, hoog) = (KAARTJE_TUSSEN, h - 2.0 * KAARTJE_TUSSEN);
    for ((label, regels), nodig) in labels.iter().zip(regels).zip(nodig) {
        let breed = (nodig * ruimte / totaal).floor();
        let teken = KAARTJE_TEKEN.min(breed - 12.0).max(0.0);
        vel.vlak(vak(x + ((breed - teken) / 2.0).round(), KAARTJE_TUSSEN, teken, KAARTJE_BAND), inkt(label.kleur, 1.0));
        let regels: Vec<_> = regels.into_iter().map(|(t, l)| (vel.passend(&t, l, breed - 10.0), t)).collect();
        let som: f32 = regels.iter().map(|(l, _)| l.regel()).sum();
        let mut y = KAARTJE_TUSSEN + KAARTJE_BAND + (hoog - KAARTJE_BAND - som) / 2.0;
        for (l, tekst) in regels {
            vel.schrijf_in(vak(x, y, breed, l.regel()), &tekst, l, Uitlijning::Midden);
            y += l.regel();
        }
        x += breed + KAARTJE_TUSSEN;
    }
}

/// Onder elk deel van de Zetelbalk: een streep in de partijkleur, daaronder de Zetels in de cijferletter en de korte
/// naam in Hoofd.
fn teken_labels(vel: &mut Vel, labels: &[Partijlabel], letters: [Letter; 2], vlakkleur: Ink, b: f32, h: f32) {
    const RAND: f32 = 40.0;
    const TUSSEN: f32 = 18.0;
    const STREEP: f32 = 8.0;
    vel.vlak(vak(0.0, 0.0, b, h), met_dekking(vlakkleur, 0.93));
    let regels: Vec<_> = labels.iter().map(|l| labelregels(l, letters)).collect();
    let eigen: Vec<f32> = regels.iter().map(|r| r.iter().map(|(t, l)| vel.breed(t, *l)).fold(0.0, f32::max)).collect();
    let n = labels.len() as f32;
    // wat over is, verdelen de labels gelijk
    let extra = ((b - 2.0 * RAND - TUSSEN * (n - 1.0) - eigen.iter().sum::<f32>()) / n).max(0.0);
    let mut x = RAND;
    for ((label, regels), eigen) in labels.iter().zip(regels).zip(eigen) {
        let breed = eigen + extra;
        let som: f32 = regels.iter().map(|(_, l)| l.regel() + 2.0).sum();
        let mut y = (h - STREEP - 4.0 - som) / 2.0;
        vel.vlak(vak(x, y, breed, STREEP), inkt(label.kleur, 1.0));
        y += STREEP + 4.0;
        for (tekst, l) in regels {
            vel.schrijf(x, y + 2.0, &tekst, l);
            y += l.regel() + 2.0;
        }
        x += breed + TUSSEN;
    }
}

/// Het grote label van de Opbouw, midden in de Plek: een streep in de partijkleur, de Zetels en de naam.
fn teken_opbouwlabel(vel: &mut Vel, label: &Partijlabel, zetels: Letter, naam: Letter, vlak: Ink, b: f32, h: f32) {
    let getal = label.zetels.map(|z| z.to_string()).unwrap_or_default();
    let kort = label.kort.as_deref().unwrap_or_default();
    let klein = naam.op((naam.grootte * 0.58).round()).in_inkt(met_dekking(zetels.inkt, 0.75));
    let woord = match label.zetels {
        Some(1) => "zetel",
        Some(_) => "zetels",
        None => "",
    };
    let getal_b = vel.breed(&getal, zetels);
    let kolom_b = vel.breed(kort, naam).max(vel.breed(woord, klein));
    let breed = 18.0 + 34.0 + getal_b + 36.0 + kolom_b + 50.0;
    let x = (b - breed) / 2.0;
    vel.vlak(vak(x, 0.0, breed, h), vlak);
    vel.vlak(vak(x, 0.0, 18.0, h), inkt(label.kleur, 1.0));
    vel.schrijf_in(vak(x + 52.0, 0.0, getal_b, h), &getal, zetels, Uitlijning::Links);
    let kolom = [(kort, naam), (woord, klein)];
    let som: f32 = kolom.iter().filter(|(t, _)| !t.is_empty()).map(|(_, l)| l.regel()).sum();
    let mut y = (h - som) / 2.0;
    for (tekst, l) in kolom.into_iter().filter(|(t, _)| !t.is_empty()) {
        vel.schrijf(x + 52.0 + getal_b + 36.0, y, tekst, l);
        y += l.regel();
    }
}

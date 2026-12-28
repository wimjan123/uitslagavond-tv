//! Het Blok Kabinetsteller (`docs/vormgeving.md`, Kabinetsstand): de Zetels van het Kabinet in de Eerste en de Tweede
//! Kamer, elk met een smalle balk en een streep in Accent bij de Meerderheid. `Klein` staat in twee regels rechtsboven,
//! `Groot` in twee kolommen onderin.

use gedeeld::sjabloon::{Inhoud, KLEINSTE_LETTER, Kamerteller, RESTDEKKING, Tellerformaat, Uitlijning};
use heaven_asset::Ink;

use super::blokken::tel;
use super::vel::{Letter, Vel, deel, inkt, met_dekking, vak};

/// De letters en kleuren van een Kabinetsteller.
struct Tellerletters {
    /// Het getal en de gevulde balk (de kleur van het Blok, standaard Hoofd).
    cijfers: Letter,
    /// De namen, de regels en de rest van de balk (Tekst uit de Stijl).
    naam: Letter,
    /// De streep bij de Meerderheid en "meerderheid" (Accent uit de Stijl).
    accent: Ink,
    kleinste: f32,
    /// Hoe ver het optellen is.
    teller: f32,
}

/// Plek en maten van een balk met de streep bij de Meerderheid, in pixels.
struct Balkmaat {
    x: f32,
    y: f32,
    breed: f32,
    dik: f32,
    /// Hoe ver de streep boven en onder de balk uitsteekt.
    uitsteek: f32,
    streepdikte: f32,
}

/// Hoeveel groter alles in de kleine teller wordt als de Stijl een grotere kleinste letter vraagt dan Inkt: letters en
/// opbouw groeien naar verhouding mee. Nooit kleiner.
pub(super) fn schaal_van(kleinste: f32) -> f32 {
    (kleinste / f32::from(KLEINSTE_LETTER)).max(1.0)
}

/// De gevulde breedte van de balk en het midden van de streep bij de Meerderheid, in pixels van een balk van `breed`.
/// Meer Zetels dan de Kamer heeft, vult hooguit de hele balk.
fn balkmaten(k: &Kamerteller, breed: f32) -> (f32, f32) {
    let totaal = k.totaal.max(1) as f32;
    let op = |zetels: u32| ((zetels as f32 / totaal).min(1.0) * breed).round();
    (op(k.zetels), op(k.drempel))
}

pub(super) fn teken(vel: &mut Vel, inhoud: &Inhoud, k: Ink, b: f32, teller: f32) {
    let Inhoud::Kabinetsteller { formaat, kamers, letter, naamletter, tekstkleur, accentkleur, kleinste_letter } = inhoud else {
        return;
    };
    if kamers.is_empty() {
        return;
    }
    let l = Tellerletters {
        cijfers: vel.letter(letter, 0.0, k),
        naam: vel.letter(naamletter, 0.0, inkt(*tekstkleur, 1.0)),
        accent: inkt(*accentkleur, 1.0),
        kleinste: f32::from(*kleinste_letter),
        teller,
    };
    match formaat {
        Tellerformaat::Klein => klein(vel, kamers, &l, b),
        Tellerformaat::Groot => groot(vel, kamers, &l, b),
    }
}

fn balk(vel: &mut Vel, k: &Kamerteller, l: &Tellerletters, m: Balkmaat) {
    let (vol, streep) = balkmaten(k, m.breed);
    vel.vlak(vak(m.x, m.y, m.breed, m.dik), met_dekking(l.naam.inkt, deel(RESTDEKKING)));
    vel.vlak(vak(m.x, m.y, vol, m.dik), met_dekking(l.cijfers.inkt, 0.92));
    let x = m.x + streep - m.streepdikte / 2.0;
    vel.vlak(vak(x, m.y - m.uitsteek, m.streepdikte, m.dik + 2.0 * m.uitsteek), l.accent);
}

/// Twee regels rechtsboven: per Kamer de naam links, rechts het getal met "/ 38" erachter, en daaronder een balk van 4 px
/// met de streep bij de Meerderheid. Bovenaan "Kabinet". Met een grotere kleinste letter in de Stijl groeit alles naar
/// verhouding mee ([`schaal_van`]).
fn klein(vel: &mut Vel, kamers: &[Kamerteller], l: &Tellerletters, b: f32) {
    let s = schaal_van(l.kleinste);
    vel.schrijf(0.0, 0.0, "Kabinet", l.naam.op(24.0 * s).in_inkt(l.cijfers.inkt));
    for (n, k) in kamers.iter().enumerate() {
        let top = (32.0 + n as f32 * 52.0) * s;
        vel.schrijf_in(vak(0.0, top, b, 40.0 * s), &k.naam, l.naam.op(24.0 * s), Uitlijning::Links);
        let zetels = tel(0, k.zetels.into(), l.teller).to_string();
        let drempel = format!("/ {}", k.drempel);
        let rij = [(zetels.as_str(), l.cijfers.op(38.0 * s)), (&drempel, l.cijfers.op(22.0 * s).in_inkt(l.naam.inkt))];
        let breed = vel.rijmaat(&rij, 6.0 * s).x;
        vel.schrijf_rij(b - breed, top - 4.0 * s, &rij, 6.0 * s);
        balk(vel, k, l, Balkmaat { x: 0.0, y: top + 42.0 * s, breed: b, dik: 4.0 * s, uitsteek: 6.0 * s, streepdikte: 3.0 * s });
    }
}

/// Twee kolommen naast elkaar: per Kamer de naam, het getal groot met rechts het tekort (in Accent) en bij de Eerste
/// Kamer het verschil met de vergelijkingsset, en onderin een balk van 10 px met de streep bij de Meerderheid en het
/// getal van de Meerderheid erboven. Een tekst kleiner dan de kleinste letter van de Stijl krijgt die letter; de opbouw
/// blijft.
fn groot(vel: &mut Vel, kamers: &[Kamerteller], l: &Tellerletters, b: f32) {
    const TUSSEN: f32 = 96.0;
    let n = kamers.len() as f32;
    let kolom = ((b - TUSSEN * (n - 1.0)) / n).floor();
    let minstens = |g: f32| l.kleinste.max(g);
    for (i, k) in kamers.iter().enumerate() {
        let x = i as f32 * (kolom + TUSSEN);
        vel.schrijf(x, 0.0, &k.naam, l.naam.op(minstens(30.0)));
        // het getal, en rechts daarvan het tekort en het verschil
        let zetels = tel(0, k.zetels.into(), l.teller).to_string();
        let getal = l.cijfers.op(112.0);
        vel.schrijf_in(vak(x, 34.0, kolom, 124.0), &zetels, getal, Uitlijning::Links);
        // de regels staan achter het hele getal, zodat ze niet schuiven terwijl het optelt
        let regels_x = x + vel.breed(&k.zetels.to_string(), getal) + 28.0;
        let tekort = l.cijfers.op(minstens(30.0)).in_inkt(l.accent);
        let onder = l.naam.op(minstens(28.0));
        let y = 34.0 + (124.0 - tekort.regel() - 6.0 - onder.regel()) / 2.0;
        vel.schrijf(regels_x, y, &k.regel(), tekort);
        let tekst = k.verschilregel().unwrap_or_else(|| format!("van de {} zetels", k.totaal));
        vel.schrijf(regels_x, y + tekort.regel() + 6.0, &tekst, onder);
        // de balk met de streep bij de Meerderheid en haar getal erboven
        let drempel = l.cijfers.op(minstens(24.0)).in_inkt(l.accent);
        let streep = balkmaten(k, kolom).1;
        vel.schrijf_in(vak(x + streep, 160.0, 0.0, drempel.regel()), &k.drempel.to_string(), drempel, Uitlijning::Midden);
        balk(vel, k, l, Balkmaat { x, y: 200.0, breed: kolom, dik: 10.0, uitsteek: 8.0, streepdikte: 4.0 });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kamer(zetels: u32, totaal: u32, drempel: u32) -> Kamerteller {
        Kamerteller { naam: "Eerste Kamer".into(), zetels, totaal, drempel, verschil: None }
    }

    #[test]
    fn de_balk_vult_naar_rato_en_de_streep_staat_bij_de_meerderheid() {
        // 30 van 75 Zetels op een balk van 750 px: 300 px gevuld, de streep bij 38 op 380 px
        assert_eq!(balkmaten(&kamer(30, 75, 38), 750.0), (300.0, 380.0));
        // de Tweede Kamer: 76 van 150
        assert_eq!(balkmaten(&kamer(62, 150, 76), 300.0), (124.0, 152.0));
        // nooit voorbij het eind
        assert_eq!(balkmaten(&kamer(80, 75, 38), 750.0).0, 750.0);
        assert_eq!(balkmaten(&kamer(0, 0, 0), 100.0), (0.0, 0.0));
    }

    #[test]
    fn een_grotere_kleinste_letter_in_de_stijl_laat_de_kleine_teller_meegroeien() {
        assert_eq!(schaal_van(22.0), 1.0, "Inkt: zoals ontworpen");
        assert_eq!(schaal_van(16.0), 1.0, "nooit kleiner dan het ontwerp");
        // een Stijl met minstens 30 px: "/ 38" van 22 naar 30 en de rest naar verhouding
        assert!((22.0 * schaal_van(30.0) - 30.0).abs() < 1e-4);
    }
}

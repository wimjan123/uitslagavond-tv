//! Het Blok Kabinetsteller (`docs/vormgeving.md`, Kabinetsstand): de Zetels van het Kabinet in de
//! Eerste en de Tweede Kamer, elk met een smalle balk en een streep in Accent bij de Meerderheid.
//! `Klein` staat in twee regels rechtsboven, `Groot` in twee kolommen onderin.
//! [`crate::blokken::bouw_inhoud`] roept [`bouw`] aan met de lege inhoudsknoop `binnen`.

use bevy::prelude::*;
use gedeeld::sjabloon::{Getalwaarde, Kamerteller, RESTDEKKING, Tellerformaat, Uitlijning};

use crate::bestanden::Bestanden;
use crate::blokken::{Deel, Teller, tekst_deel};

/// De letters en kleuren van een Kabinetsteller.
pub struct Tellerletters<'a> {
    pub cijfers: &'a str,
    pub naam: &'a str,
    /// Het getal en de gevulde balk (de kleur van het Blok, standaard Hoofd).
    pub hoofd: Color,
    /// De namen, de regels en de rest van de balk (Tekst uit de Stijl).
    pub tekst: Color,
    /// De streep bij de Meerderheid en "meerderheid" (Accent uit de Stijl).
    pub accent: Color,
    /// De kleinste letter uit de Stijl ([`gedeeld::sjabloon::Stijl::kleinste_letter`]).
    pub kleinste: f32,
    /// Hoe ver de animatie erin of eruit is (0 tot 1).
    pub dekking: f32,
}

/// Plek en maten van een balk met de streep bij de Meerderheid, in pixels.
struct Balkmaat {
    left: f32,
    top: f32,
    breedte: f32,
    dik: f32,
    /// Hoe ver de streep boven en onder de balk uitsteekt.
    uitsteek: f32,
    streepdikte: f32,
}

/// De kleinste letter van het ontwerp in Inkt (`/ 38` in de kleine teller).
const KLEINSTE_IN_INKT: f32 = gedeeld::sjabloon::KLEINSTE_LETTER as f32;

/// Hoeveel groter alles in de kleine teller wordt als de Stijl een grotere kleinste letter
/// vraagt dan Inkt: letters en opbouw groeien naar verhouding mee. Nooit kleiner.
pub fn schaal(kleinste: f32) -> f32 {
    (kleinste / KLEINSTE_IN_INKT).max(1.0)
}

/// De gevulde breedte van de balk en het midden van de streep bij de Meerderheid, in pixels van
/// een balk van `breedte`. Meer Zetels dan de Kamer heeft, vult hooguit de hele balk.
pub fn balkmaten(k: &Kamerteller, breedte: f32) -> (f32, f32) {
    let totaal = k.totaal.max(1) as f32;
    let vul = (k.zetels as f32 / totaal).min(1.0) * breedte;
    let streep = (k.drempel as f32 / totaal).min(1.0) * breedte;
    (vul.round(), streep.round())
}

/// Tekent de Kabinetsteller in `binnen` (`b` pixels breed). Leeg: niets.
pub fn bouw(
    commands: &mut Commands,
    bestanden: &mut Bestanden,
    binnen: Entity,
    formaat: Tellerformaat,
    kamers: &[Kamerteller],
    l: &Tellerletters,
    b: f32,
) {
    match formaat {
        Tellerformaat::Klein => klein(commands, bestanden, binnen, kamers, l, b),
        Tellerformaat::Groot => groot(commands, bestanden, binnen, kamers, l, b),
    }
}

/// Een knoop op een vaste plek in `ouder`.
fn op(left: f32, top: f32, width: f32, height: f32) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: Val::Px(left.round()),
        top: Val::Px(top.round()),
        width: Val::Px(width.round()),
        height: Val::Px(height.round()),
        ..default()
    }
}

/// Een vlak in een kleur dat meedoet met de animatie.
fn vlak(commands: &mut Commands, ouder: Entity, node: Node, kl: Color, dekking: f32) -> Entity {
    commands
        .spawn((ChildOf(ouder), node, BackgroundColor(kl.with_alpha(kl.alpha() * dekking)), Deel { kleur: kl }))
        .id()
}

/// Het getal van een Kamer: telt op met de animatie erin.
fn getal(commands: &mut Commands, bestanden: &mut Bestanden, ouder: Entity, k: &Kamerteller, l: &Tellerletters, grootte: f32) {
    let t = tekst_deel(commands, bestanden, ouder, &k.zetels.to_string(), l.cijfers, grootte, l.hoofd, Uitlijning::Rechts, l.dekking);
    commands.entity(t).insert((
        TextLayout::no_wrap(),
        Teller {
            waarde: Getalwaarde::Getal { waarde: i64::from(k.zetels), plus: false, achter: String::new() },
            van: 0,
            bijwerken: None,
        },
    ));
}

/// De balk van een Kamer, met de streep bij de Meerderheid.
fn balk(commands: &mut Commands, ouder: Entity, k: &Kamerteller, l: &Tellerletters, m: Balkmaat) {
    let Balkmaat { left, top, breedte, dik, uitsteek, streepdikte } = m;
    let dekking = l.dekking;
    let (vul, streep) = balkmaten(k, breedte);
    let rest = l.tekst.with_alpha(f32::from(RESTDEKKING) / 100.0);
    vlak(commands, ouder, op(left, top, breedte, dik), rest, dekking);
    if vul > 0.0 {
        vlak(commands, ouder, op(left, top, vul, dik), l.hoofd.with_alpha(0.92), dekking);
    }
    let x = left + streep - streepdikte / 2.0;
    vlak(commands, ouder, op(x, top - uitsteek, streepdikte, dik + 2.0 * uitsteek), l.accent, dekking);
}

/// Twee regels rechtsboven: per Kamer de naam links, rechts het getal met "/ 38" erachter, en
/// daaronder een balk van 4 px met de streep bij de Meerderheid. Bovenaan "Kabinet". Met een
/// grotere kleinste letter in de Stijl groeit alles naar verhouding mee ([`schaal`]).
fn klein(commands: &mut Commands, bestanden: &mut Bestanden, binnen: Entity, kamers: &[Kamerteller], l: &Tellerletters, b: f32) {
    let dekking = l.dekking;
    if kamers.is_empty() {
        return;
    }
    let s = schaal(l.kleinste);
    let kop = commands.spawn((ChildOf(binnen), op(0.0, 0.0, b, 28.0 * s))).id();
    let t = tekst_deel(commands, bestanden, kop, "Kabinet", l.naam, 24.0 * s, l.hoofd, Uitlijning::Links, dekking);
    commands.entity(t).insert(TextLayout::no_wrap());
    for (n, k) in kamers.iter().enumerate() {
        let top = (32.0 + n as f32 * 52.0) * s;
        let naam = commands.spawn((ChildOf(binnen), Node { align_items: AlignItems::Center, ..op(0.0, top, b, 40.0 * s) })).id();
        let t = tekst_deel(commands, bestanden, naam, &k.naam, l.naam, 24.0 * s, l.tekst, Uitlijning::Links, dekking);
        commands.entity(t).insert(TextLayout::no_wrap());
        let cijfers = commands
            .spawn((
                ChildOf(binnen),
                Node {
                    flex_direction: FlexDirection::Row,
                    justify_content: JustifyContent::FlexEnd,
                    align_items: AlignItems::Baseline,
                    column_gap: Val::Px(6.0 * s),
                    ..op(0.0, top - 4.0 * s, b, 44.0 * s)
                },
            ))
            .id();
        getal(commands, bestanden, cijfers, k, l, 38.0 * s);
        let t = tekst_deel(commands, bestanden, cijfers, &format!("/ {}", k.drempel), l.cijfers, 22.0 * s, l.tekst, Uitlijning::Rechts, dekking);
        commands.entity(t).insert(TextLayout::no_wrap());
        balk(commands, binnen, k, l, Balkmaat { left: 0.0, top: top + 42.0 * s, breedte: b, dik: 4.0 * s, uitsteek: 6.0 * s, streepdikte: 3.0 * s });
    }
}

/// Twee kolommen naast elkaar: per Kamer de naam, het getal groot met rechts het tekort (in
/// Accent) en bij de Eerste Kamer het verschil met de vergelijkingsset, en onderin een balk van
/// 10 px met de streep bij de Meerderheid en het getal van de Meerderheid erboven. Een tekst
/// kleiner dan de kleinste letter van de Stijl krijgt die letter; de opbouw blijft.
fn groot(commands: &mut Commands, bestanden: &mut Bestanden, binnen: Entity, kamers: &[Kamerteller], l: &Tellerletters, b: f32) {
    let dekking = l.dekking;
    if kamers.is_empty() {
        return;
    }
    const TUSSEN: f32 = 96.0;
    let n = kamers.len() as f32;
    let kolom = ((b - TUSSEN * (n - 1.0)) / n).floor();
    for (i, k) in kamers.iter().enumerate() {
        let x = i as f32 * (kolom + TUSSEN);
        let kop = commands.spawn((ChildOf(binnen), op(x, 0.0, kolom, 40.0))).id();
        let t = tekst_deel(commands, bestanden, kop, &k.naam, l.naam, l.kleinste.max(30.0), l.tekst, Uitlijning::Links, dekking);
        commands.entity(t).insert(TextLayout::no_wrap());
        // het getal, en rechts daarvan het tekort en het verschil
        let rij = commands
            .spawn((
                ChildOf(binnen),
                Node {
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    column_gap: Val::Px(28.0),
                    ..op(x, 34.0, kolom, 124.0)
                },
            ))
            .id();
        getal(commands, bestanden, rij, k, l, 112.0);
        let regels = commands
            .spawn((ChildOf(rij), Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(6.0), ..default() }))
            .id();
        let tekort = commands.spawn((ChildOf(regels), Node::default())).id();
        let t = tekst_deel(commands, bestanden, tekort, &k.regel(), l.cijfers, l.kleinste.max(30.0), l.accent, Uitlijning::Links, dekking);
        commands.entity(t).insert(TextLayout::no_wrap());
        let onder = commands.spawn((ChildOf(regels), Node::default())).id();
        let tekst = k.verschilregel().unwrap_or_else(|| format!("van de {} zetels", k.totaal));
        let t = tekst_deel(commands, bestanden, onder, &tekst, l.naam, l.kleinste.max(28.0), l.tekst, Uitlijning::Links, dekking);
        commands.entity(t).insert(TextLayout::no_wrap());
        // de balk met de streep bij de Meerderheid en haar getal erboven
        let (_, streep) = balkmaten(k, kolom);
        let label = commands
            .spawn((ChildOf(binnen), Node { justify_content: JustifyContent::Center, ..op(x + streep - 40.0, 160.0, 80.0, 28.0) }))
            .id();
        let t = tekst_deel(commands, bestanden, label, &k.drempel.to_string(), l.cijfers, l.kleinste.max(24.0), l.accent, Uitlijning::Midden, dekking);
        commands.entity(t).insert(TextLayout::no_wrap());
        balk(commands, binnen, k, l, Balkmaat { left: x, top: 200.0, breedte: kolom, dik: 10.0, uitsteek: 8.0, streepdikte: 4.0 });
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
        assert_eq!(schaal(22.0), 1.0, "Inkt: zoals ontworpen");
        assert_eq!(schaal(16.0), 1.0, "nooit kleiner dan het ontwerp");
        // NvdD: minstens 30 px, dus "/ 38" van 22 naar 30 en de rest naar verhouding
        assert!((22.0 * schaal(30.0) - 30.0).abs() < 1e-4);
    }
}

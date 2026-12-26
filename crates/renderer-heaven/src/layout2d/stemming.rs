//! De Blokken van de Sjablonen voor Stemmingen (`docs/vormgeving.md`, Stemming): de Stemmingsbalk, de Uitkomst, de
//! Fractielijst en de Namenlijst.

use gedeeld::Kleur;
use gedeeld::sjabloon::{Fractielabel, Inhoud, Naamgroep, STEM_TEGEN, STEM_VOOR, Uitlijning};
use heaven_asset::Ink;

use super::blokken::{is_licht, leesbaar_op};
use super::vel::{Letter, Vel, WIT, inkt, met_dekking, vak};

/// Ruimte tussen voor en tegen in de balk, in pixels.
const TUSSEN: f32 = 3.0;
/// De ondergrond van een label of tegel van een Fractie: wit op 7 procent over het paneel, zodat de tegels niet het
/// lichtste vlak in beeld zijn.
const NEUTRAAL: Ink = [1.0, 1.0, 1.0, 0.07];
/// De streep in de partijkleur links in een label of tegel.
const STREEP: f32 = 10.0;

/// De tekst op een vlak in een stemkleur: `licht` (wit of de kleur van het Blok) op tegen, donker op het lichte voor.
fn op_stem(stem: Kleur, licht: Ink) -> Ink {
    if is_licht(stem) { leesbaar_op(stem) } else { licht }
}

/// De meerderheid van de uitgebrachte stemmen (de helft plus een, naar beneden afgerond) en waar die op de balk ligt, als
/// deel van de breedte. Geen stemmen: geen drempel.
fn drempel(voor: u16, tegen: u16) -> Option<(u16, f32)> {
    let n = voor + tegen;
    (n > 0).then(|| {
        let m = n / 2 + 1;
        (m, f32::from(m) / f32::from(n))
    })
}

/// Waar voor overgaat in tegen, als deel van de breedte.
fn wissel(voor: u16, tegen: u16) -> f32 {
    let totaal = f32::from(voor) + f32::from(tegen);
    if totaal == 0.0 { 0.5 } else { f32::from(voor) / totaal }
}

/// De voor-tegenbalk: "101 voor" en "49 tegen" in hun kant, en een streep bij de meerderheid van de stemmen.
pub(super) fn teken_balk(vel: &mut Vel, inhoud: &Inhoud, k: Ink, b: f32, h: f32) {
    let Inhoud::Stemmingsbalk { voor, tegen, algemene_stemmen, letter, tekstletter, tekstkleur } = inhoud else { return };
    let breed_voor = if *tegen == 0 { b } else { (b * wissel(*voor, *tegen) - TUSSEN / 2.0).max(0.0) };
    // de getallen 50 en de woorden 40 pixels bij een balk van 72 hoog (council ronde 5: "voor" en "tegen" waren met 34 te
    // klein naast het getal)
    let tekst = inkt(*tekstkleur, 1.0);
    let letters =
        [vel.letter(letter, (h * 50.0 / 72.0).round(), tekst), vel.letter(tekstletter, (h * 40.0 / 72.0).round(), tekst)];
    let op = |stem: Kleur| letters.map(|l| l.in_inkt(op_stem(stem, tekst)));
    if *voor > 0 {
        vel.vlak(vak(0.0, 0.0, breed_voor, h), inkt(STEM_VOOR, 1.0));
        let (getal, [l1, l2]) = (voor.to_string(), op(STEM_VOOR));
        let woord = if *algemene_stemmen { "voor, met algemene stemmen" } else { "voor" };
        vel.schrijf_rij_midden(22.0, 0.0, h, &[(&getal, l1), (woord, l2)], 12.0);
    }
    if *tegen > 0 {
        let links = if *voor == 0 { 0.0 } else { breed_voor + TUSSEN };
        vel.vlak(vak(links, 0.0, b - links, h), inkt(STEM_TEGEN, 1.0));
        let (getal, [l1, l2]) = (tegen.to_string(), op(STEM_TEGEN));
        let rij = [(getal.as_str(), l1), ("tegen", l2)];
        let breed = vel.rijmaat(&rij, 12.0).x;
        vel.schrijf_rij_midden(b - 22.0 - breed, 0.0, h, &rij, 12.0);
    }
    // De drempel: een meerderheid van de uitgebrachte stemmen, op dezelfde schaal als de balk (bij 150 stemmen 76). Een
    // streep van 8 breed, 14 pixels boven en onder de balk uit, met het getal erboven in Accent, zoals bij de Zetelbalk
    // (council ronde 5).
    if let Some((drempel, deel)) = drempel(*voor, *tegen) {
        let x = (b * deel).round();
        vel.vlak(vak(x - 4.0, -14.0, 8.0, h + 28.0), k);
        let l = vel.letter(letter, 30.0, k);
        vel.schrijf_in(vak(x, -50.0, 0.0, l.regel()), &drempel.to_string(), l, Uitlijning::Midden);
    }
}

/// "AANGENOMEN" of "VERWORPEN" op een vlak in de stemkleur, rechtsboven in de Plek.
pub(super) fn teken_uitkomst(vel: &mut Vel, inhoud: &Inhoud, k: Ink, b: f32) {
    let Inhoud::Uitkomst { tekst, achter, letter, grootte } = inhoud else { return };
    if tekst.is_empty() {
        return;
    }
    const RAND: f32 = 28.0;
    let l = vel.letter(letter, f32::from(*grootte), op_stem(*achter, k));
    let l = vel.passend(tekst, l, b - 2.0 * RAND);
    let breed = vel.breed(tekst, l) + 2.0 * RAND;
    vel.vlak(vak(b - breed, 0.0, breed, 14.0 + l.regel() + 12.0), inkt(*achter, 1.0));
    vel.schrijf(b - breed + RAND, 14.0, tekst, l);
}

/// De schalen waarmee iets krimpt tot het past: steeds 4 procent kleiner, nooit kleiner dan de helft.
fn krimpschalen() -> impl Iterator<Item = f32> {
    std::iter::successors(Some(1f32), |s| (*s > 0.5).then(|| (s * 0.96).max(0.5)))
}

/// Ruimte tussen de labels onder de balk: naast elkaar en tussen de rijen.
const LABEL_TUSSEN: (f32, f32) = (10.0, 12.0);
/// Ruimte links en rechts, en boven en onder de korte naam in een label.
const LABEL_RAND: (f32, f32) = (14.0, 4.0);
/// De smalste ruimte voor de labels van één kant onder de balk.
const MINSTE_KANT: f32 = 260.0;

/// Waar de labels voor tegen beginnen, in pixels: bij de wissel van de balk (`wissel`, deel van de breedte), zodat een
/// label nooit onder de andere kant staat; alleen als een kant smaller wordt dan [`MINSTE_KANT`] schuift de grens op.
/// Past een kant niet, dan krimpen zijn labels.
fn grens_onder_balk(b: f32, wissel: f32) -> f32 {
    (b * wissel).clamp(MINSTE_KANT, (b - MINSTE_KANT).max(MINSTE_KANT))
}

/// De korte naam, en bij een verdeelde Fractie het aantal Kamerleden aan deze kant erachter. Onder de balk is geen ruimte
/// voor een aantal bij elke Fractie: de balk zelf geeft de totalen.
fn naam_met_aantal(f: &Fractielabel) -> String {
    match f.aantal {
        Some(n) if f.zetels > 0 => format!("{}\u{2002}{n} van {}", f.kort, f.zetels),
        Some(n) => format!("{}\u{2002}{n}", f.kort),
        None => f.kort.clone(),
    }
}

/// De Fracties die voor en tegen stemden: als labels onder de balk, of in twee kolommen met een tegel per Fractie.
pub(super) fn teken_fractielijst(vel: &mut Vel, inhoud: &Inhoud, b: f32, h: f32) {
    let Inhoud::Fractielijst { voor, tegen, aantal_voor, aantal_tegen, letter, tekstletter, grootte, onder_balk, tekstkleur } =
        inhoud
    else {
        return;
    };
    let l = vel.letter(letter, f32::from(*grootte), WIT);
    if *onder_balk {
        // Onder de balk: voor links tot vlak voor de wissel, tegen erna en rechts uitgelijnd, tegen de rand van zijn kant.
        let w = grens_onder_balk(b, wissel(*aantal_voor, *aantal_tegen));
        if tegen.is_empty() {
            teken_kant(vel, voor, l, 0.0, w - 30.0, h, false);
        } else if voor.is_empty() {
            teken_kant(vel, tegen, l, 0.0, b, h, true);
        } else {
            teken_kant(vel, voor, l, 0.0, w - 30.0, h, false);
            teken_kant(vel, tegen, l, w + 20.0, b - w - 20.0, h, true);
        }
        return;
    }
    let woorden = vel.letter(tekstletter, 40.0, inkt(*tekstkleur, 1.0));
    teken_tegels(vel, [(voor, *aantal_voor), (tegen, *aantal_tegen)], l, woorden, b);
}

/// De labels van één kant onder de balk, in rijen van `breed`; passen ze niet in `hoog`, dan krimpen ze samen.
fn teken_kant(vel: &mut Vel, labels: &[Fractielabel], l: Letter, x: f32, breed: f32, hoog: f32, rechts: bool) {
    let namen: Vec<String> = labels.iter().map(naam_met_aantal).collect();
    let rand = 2.0 * LABEL_RAND.0 + STREEP;
    let mut rijen: Vec<(f32, Vec<(usize, f32)>)> = Vec::new();
    let mut kleiner = l;
    for schaal in krimpschalen() {
        kleiner = l.op((l.grootte * schaal).round());
        rijen.clear();
        for (i, naam) in namen.iter().enumerate() {
            let w = vel.breed(naam, kleiner) + rand;
            match rijen.last_mut() {
                Some((vol, rij)) if *vol + LABEL_TUSSEN.0 + w <= breed => {
                    *vol += LABEL_TUSSEN.0 + w;
                    rij.push((i, w));
                }
                _ => rijen.push((w, vec![(i, w)])),
            }
        }
        let n = rijen.len() as f32;
        let nodig = n * (kleiner.regel() + 2.0 * LABEL_RAND.1 + LABEL_TUSSEN.1) - LABEL_TUSSEN.1;
        if nodig <= hoog + 0.5 && rijen.iter().all(|(vol, _)| *vol <= breed + 0.5) {
            break;
        }
    }
    let label_h = kleiner.regel() + 2.0 * LABEL_RAND.1;
    for (n, (vol, rij)) in rijen.into_iter().enumerate() {
        let y = n as f32 * (label_h + LABEL_TUSSEN.1);
        let mut x = if rechts { x + breed - vol } else { x };
        for (i, w) in rij {
            // Een neutraal vlak met links een streep in de partijkleur en de korte naam in wit. Zo trekt een Fractie met één
            // stem niet evenveel kleur als een met 26.
            vel.vlak(vak(x, y, w, label_h), NEUTRAAL);
            vel.vlak(vak(x, y, STREEP, label_h), inkt(labels[i].kleur, 1.0));
            vel.schrijf(x + STREEP + LABEL_RAND.0, y + LABEL_RAND.1, &namen[i], kleiner);
            x += w + LABEL_TUSSEN.0;
        }
    }
}

/// De hoogte van een tegel in de Fractielijst met twee kolommen, en hoeveel er naast elkaar staan.
const TEGEL_HOOG: f32 = 112.0;
const TEGELS_PER_RIJ: f32 = 3.0;
/// De grootste letter van een naam over twee regels in een tegel, zodat het aantal eronder past.
const TWEE_REGELS: f32 = 30.0;

/// De breedte van de kop "101 voor" in een kolom van `kolom` breed: naar rato van zijn deel van de grootste kant, zodat
/// twee keer zoveel stemmen ook twee keer zo breed is, maar nooit smaller dan het getal en het woord nodig hebben.
fn kop_breedte(kolom: f32, aantal: u16, meeste: u16) -> f32 {
    (kolom * f32::from(aantal) / f32::from(meeste.max(1))).max(240.0).min(kolom).round()
}

/// De letter van de namen in de tegels: zo groot als `l`, maar zo klein dat elke naam past, op één regel of (met een
/// spatie) over twee regels van hooguit [`TWEE_REGELS`].
fn tegelletter(vel: &mut Vel, namen: &[&str], l: Letter, ruimte: f32) -> Letter {
    let mut grootte = l.grootte;
    for naam in namen {
        let op_een = vel.passend(naam, l, ruimte).grootte;
        let past = if op_een < l.grootte && naam.contains(' ') {
            let op_twee = naam.split(' ').map(|woord| vel.passend(woord, l.op(l.grootte.min(TWEE_REGELS)), ruimte).grootte);
            op_twee.fold(TWEE_REGELS, f32::min).max(op_een)
        } else {
            op_een
        };
        grootte = grootte.min(past);
    }
    l.op(grootte)
}

/// Twee kolommen: een kop in de stemkleur met "101 voor", zo breed als zijn aandeel, daaronder per Fractie een tegel met
/// haar logo of naam en haar aantal stemmen.
fn teken_tegels(vel: &mut Vel, kanten: [(&Vec<Fractielabel>, u16); 2], l: Letter, woorden: Letter, b: f32) {
    let kolom = (b - 48.0) / 2.0;
    let meeste = kanten[0].1.max(kanten[1].1);
    // Eén letter voor alle tegels aan beide kanten, zodat geen naam kleiner of groter staat dan de rest (council-ronde 7),
    // en of er een naam over twee regels loopt.
    let tegel = ((kolom - 24.0 * (TEGELS_PER_RIJ - 1.0)) / TEGELS_PER_RIJ).floor();
    let ruimte = tegel - 24.0;
    // ook van een Fractie waarvan het logo nog niet binnen is
    let met_naam = |f: &&Fractielabel| vel.beeld(f.logo.as_deref()).is_none();
    let namen: Vec<&str> = kanten.iter().flat_map(|(f, _)| f.iter()).filter(met_naam).map(|f| f.kort.as_str()).collect();
    let l = tegelletter(vel, &namen, l, ruimte);
    let regels = if namen.iter().all(|n| vel.breed(n, l) <= ruimte) { 1.0 } else { 2.0 };
    for (n, ((labels, aantal), (woord, achter))) in
        kanten.into_iter().zip([("voor", STEM_VOOR), ("tegen", STEM_TEGEN)]).enumerate()
    {
        let x = n as f32 * (kolom + 48.0);
        vel.vlak(vak(x, 0.0, kop_breedte(kolom, aantal, meeste), 72.0), inkt(achter, 1.0));
        let kl = op_stem(achter, woorden.inkt);
        let getal = Letter { grootte: 50.0, inkt: kl, ..l };
        vel.schrijf_rij_midden(x + 22.0, 0.0, 72.0, &[(&aantal.to_string(), getal), (woord, woorden.in_inkt(kl))], 12.0);
        for (i, f) in labels.iter().enumerate() {
            let x = x + (i % TEGELS_PER_RIJ as usize) as f32 * (tegel + 24.0);
            let y = 96.0 + (i / TEGELS_PER_RIJ as usize) as f32 * (TEGEL_HOOG + 12.0);
            let beeld = vel.beeld(f.logo.as_deref());
            // de naam in een vak zo hoog als de langste naam in het raster nodig heeft, zodat de aantallen in alle tegels op
            // één lijn staan
            let boven = if beeld.is_some() { 64.0 } else { (regels * l.regel()).round() };
            let onder = if f.stemmen > 0 { l.regel() } else { 0.0 };
            let top = y + (TEGEL_HOOG - boven - onder) / 2.0;
            let mut kl = woorden.inkt;
            if let Some(beeld) = beeld {
                vel.passend_beeld(vak(x + 8.0, top, tegel - 16.0, boven), beeld, Uitlijning::Midden, 1.0);
            } else {
                kl = WIT;
                vel.vlak(vak(x, y, tegel, TEGEL_HOOG), NEUTRAAL);
                vel.vlak(vak(x, y, STREEP, TEGEL_HOOG), inkt(f.kleur, 1.0));
                let naam = vel.regels(&f.kort, l, ruimte);
                vel.schrijf_regels(vak(x + 12.0, top, ruimte, boven), &naam, l, Uitlijning::Midden);
            }
            if f.stemmen > 0 {
                let aantal = f.stemmen.to_string();
                vel.schrijf_in(vak(x, top + boven, tegel, onder), &aantal, l.in_inkt(kl), Uitlijning::Midden);
            }
        }
    }
}

/// Ruimte tussen de korte naam, de namen en het aantal in een regel van de Namenlijst.
const NAAM_TUSSEN: f32 = 16.0;
/// De hoogte van de uitleg onder de Namenlijst.
const UITLEG_HOOG: f32 = 54.0;

/// Eén kolom van de Namenlijst bij een schaal: per Fractie de regels met namen van wie anders stemde, en de hoogte.
struct Namenkolom<'a> {
    rijen: Vec<(Vec<&'a str>, f32)>,
    hoog: f32,
}

/// Twee kolommen, voor links en tegen rechts, als een tabel: elke Fractie op een eigen regel met haar korte naam en aantal,
/// en daartussen de namen van wie anders stemde. Past het niet, dan krimpt alles.
pub(super) fn teken_namenlijst(vel: &mut Vel, inhoud: &Inhoud, k: Ink, b: f32, h: f32) {
    let Inhoud::Namenlijst { voor, tegen, aantal_voor, aantal_tegen, letter, naamletter, grootte } = inhoud else { return };
    let g = f32::from(*grootte);
    let fractie = vel.letter(letter, g, WIT);
    let namen = vel.letter(naamletter, g, k);
    // Staan er namen, dan zegt een regel onderaan waarom: die stemden anders dan hun Fractie. Die regel staat onder de
    // kortste kolom, zodat de tabel er geen ruimte voor inlevert.
    let met_namen = voor.iter().chain(tegen).any(|n| !n.namen.is_empty());
    let uitleg = if met_namen && voor.len() == tegen.len() { UITLEG_HOOG } else { 0.0 };
    let kolom = ((b - 48.0) / 2.0).floor();
    if met_namen {
        let x = if voor.len() > tegen.len() { kolom + 48.0 } else { 0.0 };
        let l = namen.op(30.0).in_inkt(met_dekking(k, 0.75));
        vel.schrijf(x, h - UITLEG_HOOG + 10.0, "Met naam: stemde anders dan de eigen fractie", l);
    }
    let kanten = [(voor, *aantal_voor, "voor", STEM_VOOR), (tegen, *aantal_tegen, "tegen", STEM_TEGEN)];
    let lijsten = kanten.map(|(groepen, ..)| groepen.iter().map(|n| n.namen.join(", ")).collect::<Vec<_>>());
    let marge = 2.0 * 12.0 + STREEP;

    let mut opmaak: Option<(f32, f32, [Namenkolom; 2])> = None;
    for schaal in krimpschalen() {
        let op = |l: Letter| l.op((l.grootte * schaal).round());
        // Het vak met de korte naam: overal zo breed als de langste, zodat de namen van afwijkers op één lijn beginnen, en
        // nooit breder dan de helft van de kolom.
        let kort = voor.iter().chain(tegen).map(|n| vel.breed(&n.fractie.kort, op(fractie))).fold(0.0, f32::max).min(kolom * 0.5);
        let kolommen = [0, 1].map(|i| {
            let mut hoog = 0.0;
            let rijen: Vec<_> = kanten[i]
                .0
                .iter()
                .zip(&lijsten[i])
                .map(|(groep, lijst)| {
                    let getal = vel.breed(&groep.fractie.stemmen.to_string(), op(fractie));
                    // de namen lopen in hun eigen ruimte door naar een tweede regel, nooit onder de korte naam of het aantal
                    let ruimte = kolom - marge - kort - getal - 2.0 * NAAM_TUSSEN;
                    let regels = if lijst.is_empty() { Vec::new() } else { vel.regels(lijst, op(namen), ruimte) };
                    let rij_h = op(fractie).regel().max(regels.len() as f32 * op(namen).regel());
                    hoog += rij_h + 4.0;
                    (regels, rij_h)
                })
                .collect();
            if !rijen.is_empty() {
                hoog += kop_hoogte(vel, g, schaal, fractie, namen) + 8.0;
            }
            Namenkolom { rijen, hoog }
        });
        let past = kolommen.iter().all(|k| k.hoog <= h - uitleg + 0.5);
        opmaak = Some((schaal, kort, kolommen));
        if past {
            break;
        }
    }
    let Some((schaal, kort, kolommen)) = opmaak else { return };
    let op = |l: Letter| l.op((l.grootte * schaal).round());
    let (fractie_l, namen_l) = (op(fractie), op(namen));
    let te_hoog = kolommen.iter().any(|k| k.hoog > h - uitleg + 0.5);
    let teken = |vel: &mut Vel| {
        for (n, ((groepen, aantal, woord, achter), opmaak)) in kanten.into_iter().zip(&kolommen).enumerate() {
            if groepen.is_empty() {
                continue;
            }
            let x = n as f32 * (kolom + 48.0);
            let kop_h = kop_hoogte(vel, g, schaal, fractie, namen);
            vel.vlak(vak(x, 0.0, kop_breedte(kolom, aantal, (*aantal_voor).max(*aantal_tegen)), kop_h), inkt(achter, 1.0));
            let kl = op_stem(achter, WIT);
            let [getal, woordletter] = kopletters(g, schaal, fractie.in_inkt(kl), namen.in_inkt(kl));
            vel.schrijf_rij(x + 18.0, 4.0, &[(&aantal.to_string(), getal), (woord, woordletter)], 10.0);
            let mut y = kop_h + 12.0;
            for (Naamgroep { fractie: f, .. }, (regels, rij_h)) in groepen.iter().zip(&opmaak.rijen) {
                vel.vlak(vak(x, y, kolom, *rij_h), NEUTRAAL);
                vel.vlak(vak(x, y, STREEP, *rij_h), inkt(f.kleur, 1.0));
                let links = x + STREEP + 12.0;
                vel.schrijf(links, y, &f.kort, fractie_l);
                for (i, regel) in regels.iter().enumerate() {
                    vel.schrijf(links + kort + NAAM_TUSSEN, y + i as f32 * namen_l.regel(), regel, namen_l);
                }
                let getal = vak(x, y, kolom - 12.0, fractie_l.regel());
                vel.schrijf_in(getal, &f.stemmen.to_string(), fractie_l, Uitlijning::Rechts);
                y += rij_h + 4.0;
            }
        }
    };
    if te_hoog {
        vel.geknipt(vak(0.0, 0.0, b, h), 0.0, teken);
    } else {
        teken(vel);
    }
}

/// Het getal en het woord in de kop van een kolom van de Namenlijst.
fn kopletters(g: f32, schaal: f32, fractie: Letter, namen: Letter) -> [Letter; 2] {
    [fractie.op(((g * 1.4).round() * schaal).round()), namen.op((g.round() * schaal).round())]
}

fn kop_hoogte(vel: &mut Vel, g: f32, schaal: f32, fractie: Letter, namen: Letter) -> f32 {
    let [getal, woord] = kopletters(g, schaal, fractie, namen);
    vel.rijmaat(&[("0", getal), ("voor", woord)], 10.0).y + 8.0
}

#[cfg(test)]
mod tests {
    use super::super::letters::Letterkast;
    use super::super::vel::Beelden;
    use super::*;
    use gedeeld::sjabloon::LETTER_KOP;

    #[test]
    fn alle_tegels_krijgen_een_letter_die_bij_de_langste_naam_past() {
        let (mut kast, beelden) = (Letterkast::ingebouwd(), Beelden::new());
        let mut vel = Vel::nieuw(&mut kast, &beelden, None);
        let l = vel.letter(LETTER_KOP, 40.0, WIT);
        // korte namen: de gewone letter
        assert_eq!(tegelletter(&mut vel, &["D66", "VVD", "CDA"], l, 224.0).grootte, 40.0);
        // "Groep Markuszower" over twee regels, en dan staat ook D66 in die letter
        let klein = tegelletter(&mut vel, &["D66", "Groep Markuszower", "Lid Keijzer"], l, 224.0);
        assert!((28.0..=TWEE_REGELS).contains(&klein.grootte), "{}", klein.grootte);
        assert!(vel.breed("Lid Keijzer", klein) <= 224.0, "Lid Keijzer op een regel in dezelfde letter");
        assert_eq!(vel.regels("Groep Markuszower", klein, 224.0), ["Groep", "Markuszower"]);
        // een lang woord zonder spatie krimpt tot het op een regel past
        let klein = tegelletter(&mut vel, &["D66", "Partijvoordedieren"], l, 224.0);
        assert!(vel.breed("Partijvoordedieren", klein) <= 224.0 && klein.grootte < 40.0);
    }

    #[test]
    fn de_drempel_is_een_meerderheid_van_de_uitgebrachte_stemmen() {
        assert_eq!(drempel(81, 69), Some((76, 76.0 / 150.0)));
        // niet iedereen stemde: 140 stemmen, meerderheid 71
        assert_eq!(drempel(70, 70).map(|d| d.0), Some(71));
        assert_eq!(drempel(101, 0).map(|d| d.0), Some(51));
        assert_eq!(drempel(0, 0), None);
    }

    #[test]
    fn de_labels_staan_altijd_onder_hun_eigen_kant_van_de_balk() {
        let b = 1632.0;
        assert_eq!(grens_onder_balk(b, 101.0 / 150.0), b * 101.0 / 150.0);
        assert_eq!(grens_onder_balk(b, 81.0 / 150.0), b * 81.0 / 150.0);
        // een heel kleine kant houdt ruimte voor zijn labels
        assert_eq!(grens_onder_balk(b, 2.0 / 150.0), MINSTE_KANT);
        assert_eq!(grens_onder_balk(b, 1.0), b - MINSTE_KANT);
    }

    #[test]
    fn wat_niet_past_krimpt_in_stapjes_tot_de_helft() {
        let schalen: Vec<f32> = krimpschalen().collect();
        assert_eq!(schalen[..2], [1.0, 0.96]);
        assert_eq!(schalen.last(), Some(&0.5));
        assert!(schalen.windows(2).all(|s| s[1] < s[0]));
    }
}

//! Tekent één ingevuld Blok als UI in Bevy: de acht gewone Blokken.
//!
//! Elk Blok is een knoop op zijn plek in het 1080p-beeld ([`BlokKnoop`]) met daarin de inhoud
//! ([`Binnen`]). De animatie verschuift, schaalt en knipt de buitenste knoop en zet de
//! doorzichtigheid op elk [`Deel`]. Een nieuw Blok: een tak in [`bouw_inhoud`].

use bevy::prelude::*;
use bevy::ui::{ColorStop, Gradient, InterpolationColorSpace, LinearGradient};
use gedeeld::Kleur;
use gedeeld::sjabloon::{Getalwaarde, IngevuldBlok, IngevuldVerloop, Inhoud, Uitlijning, Zeteldeel};
use gedeeld::zetelbalk::Pijl;

use crate::bestanden::Bestanden;

/// De knoop van een Blok op zijn plek. `index` is de plaats in het Sjabloon.
#[derive(Component)]
pub struct BlokKnoop {
    pub index: usize,
}

/// De inhoud van een Blok, even groot als de plek. Bij Bijwerken bouwt de Renderer hem opnieuw.
#[derive(Component)]
pub struct Binnen;

/// Een deel met een kleur. De animatie zet daar de doorzichtigheid op.
#[derive(Component, Clone, Copy)]
pub struct Deel {
    pub kleur: Color,
}

/// Een tekst in dit lettertype (bestandsnaam). Zolang het niet binnen is: het ingebouwde.
#[derive(Component)]
pub struct Letter(pub String);

/// Een getal dat telt: bij optellen vanaf nul, bij Bijwerken vanaf het oude getal.
#[derive(Component)]
pub struct Teller {
    pub waarde: Getalwaarde,
    pub van: i64,
    /// Voortgang van Bijwerken (0 tot 1); `None`: de teller volgt de animatie erin.
    pub bijwerken: Option<(f32, f32)>,
}

/// De teller van de Coalitiebouwer haalt een meerderheid: hij groeit even en komt terug
/// ([`crate::animatie::puls`]). `tijd` begint negatief: zo lang wacht de puls nog.
#[derive(Component)]
pub struct Puls {
    pub tijd: f32,
    pub duur: f32,
}

/// Een deel van de Zetelbalk dat van breedte verandert bij Bijwerken.
#[derive(Component)]
pub struct Segment {
    pub van: f32,
    pub naar: f32,
}

/// Een kleurverloop met de kleuren van het eindbeeld. De animatie zet de doorzichtigheid op elke
/// kleur.
#[derive(Component, Clone)]
pub struct Verloopdeel {
    pub hoek: f32,
    pub kleuren: Vec<(Color, f32)>,
}

impl Verloopdeel {
    fn van(v: &IngevuldVerloop) -> Self {
        let k = |c: Kleur, d: u8| kleur(c).with_alpha(f32::from(d) / 100.0);
        Verloopdeel {
            hoek: f32::from(v.richting).to_radians(),
            kleuren: vec![
                (k(v.begin, v.begin_dekking), f32::from(v.van)),
                (k(v.eind, v.eind_dekking), f32::from(v.tot)),
            ],
        }
    }

    /// Het verloop bij deze doorzichtigheid; tussen de kleuren gelijkmatig in sRGB, zoals CSS.
    pub fn bij(&self, dekking: f32) -> BackgroundGradient {
        let stops = self
            .kleuren
            .iter()
            .map(|(c, punt)| ColorStop::new(c.with_alpha(c.alpha() * dekking), Val::Percent(*punt)))
            .collect();
        BackgroundGradient(vec![Gradient::Linear(LinearGradient {
            color_space: InterpolationColorSpace::Srgba,
            ..LinearGradient::new(self.hoek, stops)
        })])
    }
}

/// Het label van één Partij in het grote label van de Opbouw: te zien zolang haar kleur in de
/// Zaal oplicht.
#[derive(Component, Clone, Copy)]
pub struct Opbouwkaart {
    pub kleur: Kleur,
}

/// De kleur van de rand van een Vlak in het eindbeeld.
#[derive(Component, Clone, Copy)]
pub struct Randkleur(pub Color);

/// Ruimte tussen de kaartjes van Partijlabels, en om de rij heen.
const KAARTJE_TUSSEN: f32 = 6.0;
/// Het kleurteken bovenaan een kaartje: een balkje in de partijkleur, even breed op elk kaartje
/// (hooguit het kaartje min 12 px), midden boven het getal. Een band over het hele kaartje werd
/// bij een lange naam breder en las als een tweede grafiek (council ronde 4).
const KAARTJE_BAND: f32 = 12.0;
const KAARTJE_TEKEN: f32 = 56.0;

/// De breedte van elk kaartje van Partijlabels in `ruimte`: naar wat erop moet (de naam of het
/// getal, het breedste), zodat een lange naam als GL-PvdA niet kleiner hoeft dan de rest. Hele
/// pixels; samen nooit breder dan `ruimte`.
fn kaartjesbreedtes(labels: &[gedeeld::sjabloon::Partijlabel], g: f32, ruimte: f32) -> Vec<f32> {
    let nodig: Vec<f32> = labels
        .iter()
        .map(|l| {
            let naam = l.kort.as_deref().map_or(0.0, |k| k.chars().count() as f32 * 0.6 * g);
            let getal = l.zetels.map_or(0.0, |z| z.to_string().len() as f32 * 0.62 * g * 1.5);
            naam.max(getal) + 20.0
        })
        .collect();
    let totaal: f32 = nodig.iter().sum::<f32>().max(1.0);
    nodig.iter().map(|n| (n * ruimte / totaal).floor()).collect()
}

/// Een tekst die op één regel blijft: de letter krimpt tot hij in `breedte` past.
#[derive(Component, Clone, Copy)]
pub struct Krimp {
    pub grootte: f32,
    pub breedte: f32,
}

/// De lettergrootte waarbij een tekst die bij lettergrootte `nu` zo `breed` is, in `beschikbaar`
/// past; nooit groter dan de eigen `grootte`. Hele pixels, zodat het niet blijft schuiven.
pub fn krimp(grootte: f32, nu: f32, breed: f32, beschikbaar: f32) -> f32 {
    if breed <= 0.0 {
        return nu;
    }
    (nu * beschikbaar / breed).floor().min(grootte)
}

/// De breedte van een Vlak om Tekst, in pixels van het 1080p-beeld; tot de tekst er is: 0.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct Pasbreedte(pub f32);

/// Een Blok dat op een beeld wacht dat nog niet binnen is; daarna bouwt de Renderer het opnieuw.
#[derive(Component)]
pub struct WachtOpBeeld(pub String);

pub fn kleur(k: Kleur) -> Color {
    Color::srgb_u8(k.r, k.g, k.b)
}

/// Wit of donker: wat leesbaar is op deze kleur.
pub fn leesbaar_op(k: Kleur) -> Color {
    if is_licht(k) {
        Color::srgb_u8(0x0d, 0x12, 0x20)
    } else {
        Color::WHITE
    }
}

/// Of donkere letters op deze kleur beter te lezen zijn dan witte ([`gedeeld::sjabloon::tekst_op`]).
pub fn is_licht(k: Kleur) -> bool {
    gedeeld::sjabloon::luminantie(k) > gedeeld::sjabloon::LICHT_VANAF
}

/// De knoop van een Blok op zijn plek, met de inhoud erin.
pub fn bouw_blok(
    commands: &mut Commands,
    bestanden: &mut Bestanden,
    beelden: &Assets<Image>,
    ouder: Entity,
    index: usize,
    blok: &IngevuldBlok,
    dekking: f32,
) -> Entity {
    let p = blok.plek;
    let knoop = commands
        .spawn((
            ChildOf(ouder),
            BlokKnoop { index },
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(p.x as f32),
                top: Val::Px(p.y as f32),
                width: Val::Px(p.breedte as f32),
                height: Val::Px(p.hoogte as f32),
                ..default()
            },
            UiTransform::default(),
        ))
        .id();
    if matches!(blok.inhoud, Inhoud::Vlak { om_tekst: Some(_), .. }) {
        commands.entity(knoop).insert(Pasbreedte(0.0));
    }
    bouw_inhoud(commands, bestanden, beelden, knoop, blok, dekking, None);
    knoop
}

/// De oude delen van een Zetelbalk of Uitslaggrafiek bij Bijwerken, en hoe lang dat duurt.
pub struct Vorig<'a> {
    pub delen: &'a [Zeteldeel],
    pub duur: f32,
}

/// Tussen de delen van een Zetelbalk, in pixels.
const TUSSENRUIMTE: f32 = 3.0;
/// Waar de as van de Uitslaggrafiek begint: de korte namen staan ervoor, rechts uitgelijnd.
const AS_X: f32 = 300.0;
/// Waar de baan van de Winst-en-verliesgrafiek begint, met de korte namen ervoor.
const AS_X_MIDDEN: f32 = 200.0;
/// Ruimte aan beide kanten van de baan van de Winst-en-verliesgrafiek voor het getal naast de
/// langste balk, zoals "−20 nu 0" en "+12 nieuw".
const GETALRUIMTE: f32 = 110.0;

/// Een rij van de Uitslaggrafiek die bij Bijwerken van `van` naar `naar` schuift (de afstand
/// van boven in pixels), als hij van plek wisselt.
#[derive(Component)]
pub struct Rijplek {
    pub van: f32,
    pub naar: f32,
}

/// Winst of verlies als tekst: "+17", "0" of "−20" met een echt minteken.
fn winsttekst(verschil: i32) -> String {
    Getalwaarde::Getal { waarde: i64::from(verschil), plus: true, achter: String::new() }.tekst()
}

/// Een label onder een Zetelbalk dat alleen te zien is als het in zijn deel past: zo breed is
/// het deel, in pixels van het 1080p-beeld.
#[derive(Component)]
pub struct PastIn(pub f32);

/// De lettertypes en kleuren van de labels onder een Zetelbalk.
struct Labelletters<'a> {
    cijfers: &'a str,
    naam: &'a str,
    tekst: Color,
    naam_kleur: Color,
}

/// Elk deel met zijn breedte voor en na Bijwerken, en de Zetels ervoor. Zonder Bijwerken staat
/// alles meteen op zijn plek; bij Bijwerken groeit een nieuw deel vanaf nul en krimpt een deel
/// dat weg is naar nul.
fn met_vorige<'a>(
    delen: &'a [Zeteldeel],
    vorig: Option<&Vorig<'a>>,
    breed: impl Fn(&Zeteldeel) -> f32,
) -> Vec<(&'a Zeteldeel, f32, f32, Option<u16>)> {
    let oud = |d: &Zeteldeel| vorig.and_then(|v| v.delen.iter().find(|o| o.partij == d.partij));
    let mut alle: Vec<_> = delen
        .iter()
        .map(|d| match (vorig, oud(d)) {
            (None, _) => (d, breed(d), breed(d), None),
            (Some(_), None) => (d, 0.0, breed(d), Some(0)),
            (Some(_), Some(o)) => (d, breed(o), breed(d), Some(o.zetels)),
        })
        .collect();
    if let Some(v) = vorig {
        for o in v.delen.iter().filter(|o| !delen.iter().any(|d| d.partij == o.partij)) {
            alle.push((o, breed(o), 0.0, Some(o.zetels)));
        }
    }
    alle
}

/// Hoe ver de tweede rij labels onder de eerste staat, in pixels.
const LABELRIJ: f32 = 46.0;

/// Op welke rij het label van elk deel staat en hoeveel ruimte het heeft, in pixels. `delen` is
/// per deel: waar het begint, hoe breed het is en de geschatte breedte van zijn label (geen label:
/// `None`). De breedste delen kiezen eerst: een label komt op de eerste rij als het daar niemand
/// raakt, anders (met `twee_rijen`) op de tweede, anders nergens. Zijn ruimte loopt tot het
/// volgende label op dezelfde rij, zodat "9 JA21" onder de Coalitiebalk ook past als het deel van
/// JA21 smaller is (mockup `3-zetelbalk.jpg`).
fn labelrijen(delen: &[(f32, f32, Option<f32>)], b: f32, twee_rijen: bool) -> Vec<Option<(usize, f32)>> {
    const RUIMTE: f32 = 10.0;
    let mut volgorde: Vec<usize> = (0..delen.len()).filter(|&i| delen[i].2.is_some()).collect();
    volgorde.sort_by(|&a, &b| delen[b].1.total_cmp(&delen[a].1).then(a.cmp(&b)));
    let mut rijen: Vec<Option<usize>> = vec![None; delen.len()];
    let mut bezet: [Vec<(f32, f32)>; 2] = [Vec::new(), Vec::new()];
    for i in volgorde {
        let (x, _, Some(breed)) = delen[i] else { continue };
        let stuk = (x, x + breed + RUIMTE);
        let vrij = |r: &Vec<(f32, f32)>| r.iter().all(|&(a, z)| stuk.1 <= a || stuk.0 >= z);
        if let Some(r) = (0..if twee_rijen { 2 } else { 1 }).find(|&r| vrij(&bezet[r])) {
            bezet[r].push(stuk);
            rijen[i] = Some(r);
        }
    }
    rijen
        .iter()
        .enumerate()
        .map(|(i, rij)| {
            let rij = (*rij)?;
            let volgende = (i + 1..delen.len()).find(|&j| rijen[j] == Some(rij)).map_or(b, |j| delen[j].0);
            Some((rij, volgende - delen[i].0))
        })
        .collect()
}

/// Waar het label van een deel van een losse Zetelbalk staat.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Labelplek {
    /// In het deel zelf, als het erin past.
    Binnen,
    /// Onder de balk op rij `rij`, links op `x`, met een blokje in de partijkleur ervoor.
    Onder { rij: usize, x: f32 },
    /// Nergens: het past nergens.
    Geen,
}

/// De marge van een label in een deel van de Zetelbalk, links en rechts.
const BINNEN_MARGE: f32 = 12.0;
/// Het blokje in de partijkleur voor een label onder de Zetelbalk, en de ruimte erachter.
const BLOKJE: f32 = 18.0;
const BLOKJE_TUSSEN: f32 = 8.0;

/// Waar elk label van een losse Zetelbalk staat. `delen` is per deel: waar het begint, hoe breed
/// het is en de geschatte breedte van zijn label (geen label: `None`). Past een label in zijn
/// deel, dan staat het erin; anders onder de balk met een blokje in de partijkleur ervoor, zo dat
/// het label onder het midden van zijn deel staat, op de eerste of tweede rij waar plaats is.
fn labelplekken(delen: &[(f32, f32, Option<f32>)], b: f32) -> Vec<Labelplek> {
    const RUIMTE: f32 = 12.0;
    let mut eind = [f32::NEG_INFINITY; 2];
    // waar de labels op de eerste rij beginnen: een label op de tweede rij lijnt daarop uit,
    // als dat hooguit zoveel pixels van zijn eigen plek is
    const UITLIJNEN: f32 = 72.0;
    let mut kolommen: Vec<f32> = Vec::new();
    delen
        .iter()
        .map(|&(x, breed, label)| {
            let Some(w) = label else { return Labelplek::Geen };
            if w + 2.0 * BINNEN_MARGE <= breed {
                return Labelplek::Binnen;
            }
            let midden = x + breed / 2.0;
            // onder de balk komt er een blokje in de partijkleur voor
            let w = w + BLOKJE + BLOKJE_TUSSEN;
            let gewenst = (midden - BLOKJE / 2.0).clamp(0.0, (b - w).max(0.0));
            for (rij, e) in eind.iter_mut().enumerate() {
                let mut links = gewenst.max(*e);
                // op de tweede rij recht onder het dichtstbijzijnde label erboven beginnen, als
                // het daar nog onder zijn eigen deel staat: kolommen in plaats van een trap
                if rij == 1
                    && let Some(&k) = kolommen
                        .iter()
                        .filter(|&&k| k >= *e && (k - gewenst).abs() <= UITLIJNEN && k <= midden && k + w >= midden && k + w <= b)
                        .min_by(|a, c| (*a - links).abs().total_cmp(&(*c - links).abs()))
                {
                    links = k;
                }
                // het label moet onder zijn deel beginnen: het blokje onder het midden
                if links <= midden && links + w >= midden {
                    *e = links + w + RUIMTE;
                    if rij == 0 {
                        kolommen.push(links);
                    }
                    return Labelplek::Onder { rij, x: links };
                }
            }
            Labelplek::Geen
        })
        .collect()
}

/// Waar een label in zijn deel begint, in pixels vanaf de linkerkant: naast de lijn van de
/// meerderheid als die er anders doorheen loopt. `lijn` is waar die lijn staat, ook vanaf links.
fn naast_lijn(lijn: Option<f32>, breed: f32, label: f32) -> f32 {
    const NAAST: f32 = 14.0;
    match lijn {
        Some(l) if l + NAAST > BINNEN_MARGE && l - NAAST < BINNEN_MARGE + label && l + NAAST + label <= breed => l + NAAST,
        _ => BINNEN_MARGE,
    }
}

/// De geschatte breedte van een label onder een Zetelbalk bij letter `g`: de Zetels in de
/// cijferletter, 8 pixels ruimte en de korte naam.
fn geschat_label(d: &Zeteldeel, g: f32) -> f32 {
    let cijfers = d.zetels.to_string().len() as f32;
    (cijfers * 0.62 + d.kort.chars().count() as f32 * 0.6) * g + 8.0
}

/// Een getal dat bij Bijwerken telt vanaf `was`.
fn teller(zetels: u16, was: Option<u16>, duur: Option<f32>) -> Teller {
    Teller {
        waarde: Getalwaarde::Getal { waarde: i64::from(zetels), plus: false, achter: String::new() },
        van: was.map_or(0, i64::from),
        bijwerken: was.zip(duur).map(|(_, d)| (0.0, d)),
    }
}

/// De Zetels in de cijferletter en Tekst, de korte naam in Hoofd, en bij Twee sets het pijltje
/// op een regel eronder.
#[allow(clippy::too_many_arguments)]
fn zetellabel(
    commands: &mut Commands,
    bestanden: &mut Bestanden,
    label: Entity,
    d: &Zeteldeel,
    was: Option<u16>,
    duur: Option<f32>,
    l: &Labelletters,
    grootte: f32,
    dekking: f32,
) {
    let regel = commands
        .spawn((
            ChildOf(label),
            Node {
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Baseline,
                column_gap: Val::Px(8.0),
                ..default()
            },
        ))
        .id();
    let t = tekst_deel(commands, bestanden, regel, &d.zetels.to_string(), l.cijfers, grootte, l.tekst, Uitlijning::Links, dekking);
    commands.entity(t).insert((TextLayout::no_wrap(), teller(d.zetels, was, duur)));
    let t = tekst_deel(commands, bestanden, regel, &d.kort, l.naam, grootte, l.naam_kleur, Uitlijning::Links, dekking);
    commands.entity(t).insert(TextLayout::no_wrap());
    if let Some(p) = d.pijl {
        let (teken, getal) = match p {
            Pijl::Omhoog(n) => ("\u{25B2}", n.to_string()),
            Pijl::Omlaag(n) => ("\u{25BC}", n.to_string()),
            Pijl::Gelijk => ("=", String::new()),
        };
        let pijl = commands
            .spawn((
                ChildOf(label),
                Node {
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Baseline,
                    column_gap: Val::Px(4.0),
                    ..default()
                },
            ))
            .id();
        let t = tekst_deel(commands, bestanden, pijl, teken, gedeeld::sjabloon::LETTER_VET, (grootte * 0.7).round(), l.naam_kleur, Uitlijning::Links, dekking);
        commands.entity(t).insert(TextLayout::no_wrap());
        if !getal.is_empty() {
            let t = tekst_deel(commands, bestanden, pijl, &getal, l.cijfers, grootte, l.naam_kleur, Uitlijning::Links, dekking);
            commands.entity(t).insert(TextLayout::no_wrap());
        }
    }
}

/// De inhoud van een Blok in `knoop`. `vorig`: de oude delen van een Zetelbalk of
/// Uitslaggrafiek bij Bijwerken.
#[allow(clippy::too_many_arguments)]
pub fn bouw_inhoud(
    commands: &mut Commands,
    bestanden: &mut Bestanden,
    beelden: &Assets<Image>,
    knoop: Entity,
    blok: &IngevuldBlok,
    dekking: f32,
    vorig: Option<Vorig>,
) {
    let p = blok.plek;
    let (b, h) = (p.breedte as f32, p.hoogte as f32);
    let vol = Node {
        position_type: PositionType::Absolute,
        left: Val::Px(0.0),
        top: Val::Px(0.0),
        width: Val::Px(b),
        height: Val::Px(h),
        align_items: AlignItems::Center,
        ..default()
    };
    let binnen = commands.spawn((ChildOf(knoop), Binnen, vol.clone())).id();
    let k = kleur(blok.kleur);
    // Een vlak in een kleur, met ronde hoeken.
    let vlak = |commands: &mut Commands, kl: Color, hoek: u16, node: Node| {
        commands.entity(binnen).insert((
            BackgroundColor(kl.with_alpha(kl.alpha() * dekking)),
            Deel { kleur: kl },
            Node {
                border_radius: BorderRadius::all(Val::Px(f32::from(hoek))),
                ..node
            },
        ));
    };
    let midden = Node {
        justify_content: JustifyContent::Center,
        ..vol.clone()
    };
    match &blok.inhoud {
        Inhoud::Vlak {
            hoek,
            dekking: d,
            verloop,
            draaiing,
            rand,
            om_tekst: _,
        } => {
            let mut node = vol;
            if let Some((rk, rd, dikte)) = rand {
                let rk = kleur(*rk).with_alpha(f32::from(*rd) / 100.0);
                node.border = UiRect::all(Val::Px(f32::from(*dikte)));
                commands
                    .entity(binnen)
                    .insert((Randkleur(rk), BorderColor::all(rk.with_alpha(rk.alpha() * dekking))));
            }
            if *draaiing != 0 {
                commands.entity(binnen).insert(UiTransform::from_rotation(Rot2::degrees(
                    f32::from(*draaiing),
                )));
            }
            match verloop {
                Some(v) => {
                    let deel = Verloopdeel::van(v);
                    commands.entity(binnen).insert((
                        deel.bij(dekking),
                        deel,
                        Node {
                            border_radius: BorderRadius::all(Val::Px(f32::from(*hoek))),
                            ..node
                        },
                    ));
                }
                None => vlak(commands, k.with_alpha(f32::from(*d) / 100.0), *hoek, node),
            }
        }
        Inhoud::Glasplaten { dekking: d, vervaag_rechts } => {
            commands.entity(binnen).insert(vol);
            commands.entity(binnen).insert(crate::glasplaten::Platenveld::nieuw(blok, *d, *vervaag_rechts, dekking));
        }
        Inhoud::Lijn { dekking: d } => vlak(commands, k.with_alpha(f32::from(*d) / 100.0), 0, vol),
        Inhoud::Tekst {
            tekst,
            letter,
            grootte,
            uitlijning,
            een_regel,
        } => {
            commands.entity(binnen).insert(Node {
                justify_content: rechtvaardig(*uitlijning),
                ..vol
            });
            let t = tekst_deel(
                commands,
                bestanden,
                binnen,
                tekst,
                letter,
                f32::from(*grootte),
                k,
                *uitlijning,
                dekking,
            );
            if *een_regel {
                commands.entity(t).insert((
                    TextLayout::no_wrap().with_justify(rechtvaardig_tekst(*uitlijning)),
                    Node {
                        flex_shrink: 0.0,
                        ..default()
                    },
                    Krimp {
                        grootte: f32::from(*grootte),
                        breedte: b,
                    },
                ));
            }
        }
        Inhoud::Getal {
            waarde,
            letter,
            grootte,
            uitlijning,
            meerderheid: _,
        } => {
            commands.entity(binnen).insert(Node {
                justify_content: rechtvaardig(*uitlijning),
                ..vol
            });
            let t = tekst_deel(
                commands,
                bestanden,
                binnen,
                &waarde.tekst(),
                letter,
                f32::from(*grootte),
                k,
                *uitlijning,
                dekking,
            );
            // een getal blijft op één regel; past het niet (de teller op 100 of meer), dan wordt
            // de letter kleiner
            commands.entity(t).insert((
                Teller {
                    waarde: waarde.clone(),
                    van: 0,
                    bijwerken: None,
                },
                TextLayout::no_wrap().with_justify(rechtvaardig_tekst(*uitlijning)),
                Node {
                    flex_shrink: 0.0,
                    ..default()
                },
                Krimp {
                    grootte: f32::from(*grootte),
                    breedte: b,
                },
            ));
        }
        Inhoud::Zetelbalk {
            delen,
            letter,
            meerderheidslijn,
            totaal_zetels,
            naamletter,
            labels,
            twee_labelrijen,
            tekstkleur,
            naamkleur,
        } => {
            commands.entity(binnen).insert(Node {
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Stretch,
                ..vol
            });
            let breed = |d: &Zeteldeel| f32::from(d.zetels) / *totaal_zetels as f32;
            let letters = Labelletters {
                cijfers: letter,
                naam: naamletter,
                tekst: kleur(*tekstkleur),
                naam_kleur: kleur(*naamkleur),
            };
            let delen = met_vorige(delen, vorig.as_ref(), breed);
            let mut x = 0.0;
            let plaatsen: Vec<(f32, f32, Option<f32>)> = delen
                .iter()
                .map(|(d, _, naar, _)| {
                    let begin = x;
                    x += naar * b;
                    let label = *labels && *naar > 0.0 && d.partij.is_some() && !d.kort.is_empty();
                    (begin, naar * b, label.then(|| geschat_label(d, 30.0)))
                })
                .collect();
            let rijen = labelrijen(&plaatsen, b, false);
            let plekken = if *twee_labelrijen { labelplekken(&plaatsen, b) } else { Vec::new() };
            for (n, ((d, van, naar, was), plaats)) in delen.into_iter().zip(rijen).enumerate() {
                let kl = kleur(d.kleur).with_alpha(f32::from(d.dekking) / 100.0);
                let seg = commands
                    .spawn((
                        ChildOf(binnen),
                        Segment { van, naar },
                        Node {
                            width: Val::Percent(van * 100.0),
                            flex_shrink: 0.0,
                            ..default()
                        },
                    ))
                    .id();
                // het vlak, met 3 pixels tussenruimte naar het volgende deel
                commands.spawn((
                    ChildOf(seg),
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(0.0),
                        top: Val::Px(0.0),
                        bottom: Val::Px(0.0),
                        right: Val::Px(TUSSENRUIMTE),
                        ..default()
                    },
                    BackgroundColor(kl.with_alpha(kl.alpha() * dekking)),
                    Deel { kleur: kl },
                ));
                // De losse Zetelbalk: het label in het deel, of eronder met een tikje.
                match plekken.get(n) {
                    Some(Labelplek::Binnen) => {
                        let op = leesbaar_op(d.kleur);
                        let binnen_letters = Labelletters { tekst: op, naam_kleur: op, ..letters };
                        // loopt de lijn van de meerderheid door het label, dan begint het erachter
                        let (x, breed, label) = plaatsen[n];
                        let lijn = meerderheidslijn.map(|m| b * m as f32 / *totaal_zetels as f32);
                        let links = naast_lijn(lijn.map(|l| l - x), breed, label.unwrap_or(0.0));
                        let label = commands
                            .spawn((
                                ChildOf(seg),
                                Node {
                                    position_type: PositionType::Absolute,
                                    left: Val::Px(links),
                                    top: Val::Px(0.0),
                                    height: Val::Px(h),
                                    flex_direction: FlexDirection::Column,
                                    justify_content: JustifyContent::Center,
                                    ..default()
                                },
                            ))
                            .id();
                        zetellabel(commands, bestanden, label, &d, was, vorig.as_ref().map(|v| v.duur), &binnen_letters, 30.0, dekking);
                        continue;
                    }
                    Some(&Labelplek::Onder { rij, x: links }) => {
                        // een blokje in de partijkleur voor het label, zodat je het zonder lijntje
                        // aan zijn deel koppelt
                        let onder = h + 16.0 + rij as f32 * LABELRIJ;
                        let label = commands
                            .spawn((
                                ChildOf(binnen),
                                Node {
                                    position_type: PositionType::Absolute,
                                    left: Val::Px(links.round()),
                                    top: Val::Px(onder),
                                    flex_direction: FlexDirection::Row,
                                    align_items: AlignItems::Center,
                                    column_gap: Val::Px(BLOKJE_TUSSEN),
                                    ..default()
                                },
                            ))
                            .id();
                        let pk = kleur(d.kleur);
                        commands.spawn((
                            ChildOf(label),
                            Node { width: Val::Px(BLOKJE), height: Val::Px(BLOKJE), flex_shrink: 0.0, ..default() },
                            BackgroundColor(pk.with_alpha(dekking)),
                            Deel { kleur: pk },
                        ));
                        let tekst = commands.spawn((ChildOf(label), Node { flex_direction: FlexDirection::Column, ..default() })).id();
                        zetellabel(commands, bestanden, tekst, &d, was, vorig.as_ref().map(|v| v.duur), &letters, 30.0, dekking);
                        continue;
                    }
                    Some(Labelplek::Geen) => continue,
                    None => {}
                }
                // zonder korte naam geen label: Zetels zonder Partij, en in de Coalitiebalk de
                // Partijen buiten de coalitie
                if let Some((rij, ruimte)) = plaats {
                    let label = commands
                        .spawn((
                            ChildOf(seg),
                            Node {
                                position_type: PositionType::Absolute,
                                left: Val::Px(0.0),
                                top: Val::Px(h + 20.0 + rij as f32 * LABELRIJ),
                                flex_direction: FlexDirection::Column,
                                align_items: AlignItems::FlexStart,
                                ..default()
                            },
                            PastIn(ruimte),
                        ))
                        .id();
                    zetellabel(commands, bestanden, label, d, was, vorig.as_ref().map(|v| v.duur), &letters, 30.0, dekking);
                }
            }
            if let Some(meerderheid) = meerderheidslijn {
                let x = b * *meerderheid as f32 / *totaal_zetels as f32;
                commands.spawn((
                    ChildOf(binnen),
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px((x - 4.0).round()),
                        top: Val::Px(-16.0),
                        width: Val::Px(8.0),
                        height: Val::Px(h + 32.0),
                        ..default()
                    },
                    BackgroundColor(k.with_alpha(dekking)),
                    Deel { kleur: k },
                ));
                let label = commands
                    .spawn((
                        ChildOf(binnen),
                        Node {
                            position_type: PositionType::Absolute,
                            left: Val::Px((x + 16.0).round()),
                            top: Val::Px(-44.0),
                            ..default()
                        },
                    ))
                    .id();
                let t = tekst_deel(commands, bestanden, label, &meerderheid.to_string(), letter, 30.0, k, Uitlijning::Links, dekking);
                commands.entity(t).insert(TextLayout::no_wrap());
            }
        }
        Inhoud::Uitslaggrafiek {
            rijen,
            as_in_het_midden,
            schaal,
            stap,
            letter,
            naamletter,
            tekstkleur,
            rasterkleur,
        } => {
            if rijen.is_empty() {
                return;
            }
            let midden = *as_in_het_midden;
            let schaal = (*schaal).max(1) as f32;
            // De korte namen staan voor `as_x`. Rechts daarvan de baan; met de as in het midden
            // houdt de baan aan beide kanten ruimte voor het getal naast de langste balk.
            let as_x = if midden { AS_X_MIDDEN } else { AS_X };
            let baan = b - as_x;
            let (nul, lengte) = if midden {
                let half = ((baan - 2.0 * GETALRUIMTE) / 2.0).floor();
                (GETALRUIMTE + half, half)
            } else {
                (0.0, baan)
            };
            let rij_van = |n: usize| (h / n as f32).min(45.0).floor();
            let rij = rij_van(rijen.len());
            let rk = kleur(*rasterkleur).with_alpha(0.22);
            let tk = kleur(*tekstkleur);
            let raster_hoogte = (rij * rijen.len() as f32 + 16.0).min(h);
            let raster = |commands: &mut Commands, x: f32, kl: Color| {
                commands.spawn((
                    ChildOf(binnen),
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px((as_x + x).round()),
                        top: Val::Px(0.0),
                        width: Val::Px(2.0),
                        height: Val::Px(raster_hoogte),
                        ..default()
                    },
                    BackgroundColor(kl.with_alpha(kl.alpha() * dekking)),
                    Deel { kleur: kl },
                ));
            };
            for z in (0..schaal as u32).step_by((*stap).max(1) as usize) {
                let x = lengte * z as f32 / schaal;
                if !midden {
                    raster(commands, x, rk);
                } else if z == 0 {
                    // de as zelf, in Tekst op 70 procent
                    raster(commands, nul, tk.with_alpha(0.7));
                } else {
                    raster(commands, nul - x, rk);
                    raster(commands, nul + x, rk);
                }
            }
            // Bij Bijwerken: waar elke rij stond, zodat hij naar zijn nieuwe plek schuift.
            let oude_rijen: Vec<&Zeteldeel> = vorig
                .as_ref()
                .map(|v| v.delen.iter().filter(|d| d.zetels > 0 || d.winst.is_some()).collect())
                .unwrap_or_default();
            let oude_plek = |d: &Zeteldeel| {
                let i = oude_rijen.iter().position(|o| o.partij == d.partij)?;
                Some(8.0 + rij_van(oude_rijen.len()) * i as f32)
            };
            let duur = vorig.as_ref().map(|v| v.duur);
            let breed = |d: &Zeteldeel| f32::from(d.zetels) / schaal;
            let alle = if midden {
                // elke rij, ook met nul verschil; een rij die weggaat verdwijnt meteen
                rijen.iter().map(|d| (d, 0.0, 0.0, None)).collect()
            } else {
                met_vorige(rijen, vorig.as_ref(), breed)
                    .into_iter()
                    .filter(|(_, _, naar, _)| *naar > 0.0)
                    .collect::<Vec<_>>()
            };
            for (i, (d, van, naar, was)) in alle.into_iter().enumerate() {
                let top = 8.0 + rij * i as f32;
                let regel = commands
                    .spawn((
                        ChildOf(binnen),
                        Rijplek { van: oude_plek(d).unwrap_or(top), naar: top },
                        Node {
                            position_type: PositionType::Absolute,
                            left: Val::Px(0.0),
                            top: Val::Px(oude_plek(d).unwrap_or(top)),
                            width: Val::Px(b),
                            height: Val::Px(rij),
                            flex_direction: FlexDirection::Row,
                            align_items: AlignItems::Center,
                            ..default()
                        },
                    ))
                    .id();
                let naam = commands
                    .spawn((
                        ChildOf(regel),
                        Node {
                            width: Val::Px(as_x - 22.0),
                            margin: UiRect::right(Val::Px(22.0)),
                            justify_content: JustifyContent::FlexEnd,
                            flex_shrink: 0.0,
                            ..default()
                        },
                    ))
                    .id();
                let t = tekst_deel(commands, bestanden, naam, &d.kort, naamletter, 32.0, tk, Uitlijning::Rechts, dekking);
                commands.entity(t).insert(TextLayout::no_wrap().with_justify(Justify::Right));
                let baan_id = commands
                    .spawn((
                        ChildOf(regel),
                        Node {
                            width: Val::Px(baan),
                            height: Val::Px(rij),
                            flex_direction: FlexDirection::Row,
                            align_items: AlignItems::Center,
                            flex_shrink: 0.0,
                            ..default()
                        },
                    ))
                    .id();
                let balk = |commands: &mut Commands, ouder: Entity, van: f32, naar: f32| {
                    let kl = kleur(d.kleur).with_alpha(f32::from(d.dekking) / 100.0);
                    commands.spawn((
                        ChildOf(ouder),
                        Segment { van, naar },
                        Node {
                            width: Val::Percent(van * 100.0),
                            height: Val::Px(32.0),
                            flex_shrink: 0.0,
                            ..default()
                        },
                        BackgroundColor(kl.with_alpha(kl.alpha() * dekking)),
                        Deel { kleur: kl },
                    ));
                };
                let getal_vak = |commands: &mut Commands, ouder: Entity, marge: UiRect| {
                    commands
                        .spawn((
                            ChildOf(ouder),
                            Node {
                                margin: marge,
                                flex_direction: FlexDirection::Row,
                                align_items: AlignItems::Baseline,
                                column_gap: Val::Px(8.0),
                                flex_shrink: 0.0,
                                ..default()
                            },
                        ))
                        .id()
                };
                let Some(w) = d.winst else {
                    balk(commands, baan_id, van, naar);
                    let getal = getal_vak(commands, baan_id, UiRect::left(Val::Px(16.0)));
                    let t = tekst_deel(commands, bestanden, getal, &d.zetels.to_string(), letter, 34.0, tk, Uitlijning::Links, dekking);
                    commands.entity(t).insert((TextLayout::no_wrap(), teller(d.zetels, was, duur)));
                    continue;
                };
                // Winst naar rechts, verlies naar links: twee balken vanaf de as, waarvan er
                // hooguit één te zien is. Bij Bijwerken krimpt de ene en groeit de andere.
                let oud = vorig.as_ref().map(|v| {
                    v.delen
                        .iter()
                        .find(|o| o.partij == d.partij)
                        .and_then(|o| o.winst)
                        .map_or(0, |o| o.verschil)
                });
                let deel = |v: i32| v.unsigned_abs() as f32 / schaal;
                let (links_naar, rechts_naar) = (deel(w.verschil.min(0)), deel(w.verschil.max(0)));
                let (links_van, rechts_van) =
                    oud.map_or((links_naar, rechts_naar), |o| (deel(o.min(0)), deel(o.max(0))));
                let kant = |commands: &mut Commands, x: f32, eind: bool| {
                    commands
                        .spawn((
                            ChildOf(baan_id),
                            Node {
                                position_type: PositionType::Absolute,
                                left: Val::Px(x),
                                width: Val::Px(lengte),
                                height: Val::Px(rij),
                                flex_direction: FlexDirection::Row,
                                align_items: AlignItems::Center,
                                // een getal dat niet past, steekt naar buiten uit
                                justify_content: if eind { JustifyContent::FlexEnd } else { JustifyContent::FlexStart },
                                ..default()
                            },
                        ))
                        .id()
                };
                let links = kant(commands, nul - lengte, true);
                let rechts = kant(commands, nul, false);
                let getal = if w.verschil < 0 {
                    let g = getal_vak(commands, links, UiRect::right(Val::Px(16.0)));
                    balk(commands, links, links_van, links_naar);
                    balk(commands, rechts, rechts_van, rechts_naar);
                    g
                } else {
                    balk(commands, links, links_van, links_naar);
                    balk(commands, rechts, rechts_van, rechts_naar);
                    getal_vak(commands, rechts, UiRect::left(Val::Px(14.0)))
                };
                let nul_kleur = kleur(*rasterkleur);
                let t = tekst_deel(
                    commands,
                    bestanden,
                    getal,
                    &winsttekst(w.verschil),
                    letter,
                    34.0,
                    if w.verschil == 0 { nul_kleur } else { tk },
                    Uitlijning::Links,
                    dekking,
                );
                commands.entity(t).insert((
                    TextLayout::no_wrap(),
                    Teller {
                        waarde: Getalwaarde::Getal { waarde: i64::from(w.verschil), plus: true, achter: String::new() },
                        van: i64::from(oud.unwrap_or(w.verschil)),
                        bijwerken: oud.zip(duur).map(|(_, d)| (0.0, d)),
                    },
                ));
                // een nieuwe Partij: "nieuw"; een Partij die verdwijnt: "nu 0"
                let erbij = if w.nieuw {
                    Some("nieuw")
                } else if d.zetels == 0 && w.verschil < 0 {
                    Some("nu 0")
                } else {
                    None
                };
                if let Some(e) = erbij {
                    let t = tekst_deel(commands, bestanden, getal, e, naamletter, 30.0, nul_kleur, Uitlijning::Links, dekking);
                    commands.entity(t).insert(TextLayout::no_wrap());
                }
            }
        }
        Inhoud::Partijlogo {
            logo,
            kort,
            kleur: pk,
            hoek,
        } => {
            commands.entity(binnen).insert(midden.clone());
            if let Some(beeld) = logo
                .as_deref()
                .and_then(|l| beeld_of_wacht(commands, bestanden, knoop, l))
            {
                beeld_deel(commands, binnen, beeld, beelden, b, h, false, dekking, 1.0);
            } else {
                vlak(commands, kleur(*pk), *hoek, midden);
                let grootte = if kort.chars().count() > 4 {
                    h * 0.22
                } else {
                    h * 0.32
                };
                let t = tekst_deel(
                    commands,
                    bestanden,
                    binnen,
                    kort,
                    gedeeld::sjabloon::LETTER_VET,
                    grootte.round(),
                    leesbaar_op(*pk),
                    Uitlijning::Midden,
                    dekking,
                );
                commands
                    .entity(t)
                    .insert(TextLayout::no_wrap().with_justify(Justify::Center));
            }
        }
        Inhoud::Foto {
            foto,
            naam: _,
            hoek,
            voorletters,
            vlakkleur,
            letter,
        } => {
            let foto_node = Node {
                overflow: Overflow::clip(),
                border_radius: BorderRadius::all(Val::Px(f32::from(*hoek))),
                ..midden
            };
            if let Some(beeld) = foto
                .as_deref()
                .and_then(|f| beeld_of_wacht(commands, bestanden, knoop, f))
            {
                // Een portret staat vrijstaand op het paneel (`crate::vrijstaand`): even hoog als
                // het vlak tot [`PORTRET_ZICHTBAAR`] van de foto, in het midden, en nooit breder
                // dan het vlak. Zo zijn hoofd en schouders te zien; de onderkant valt weg in het
                // verloop eronder.
                commands.entity(binnen).insert(Node { align_items: AlignItems::FlexStart, ..foto_node.clone() });
                let (bw, bh) = beelden.get(&beeld).map_or((b, h), |i| (i.width() as f32, i.height() as f32));
                let schaal = (h / (bh * PORTRET_ZICHTBAAR)).min(b / bw);
                commands.spawn((
                    ChildOf(binnen),
                    ImageNode { image: beeld, color: Color::WHITE.with_alpha(dekking), image_mode: NodeImageMode::Stretch, ..default() },
                    Node { width: Val::Px((bw * schaal).round()), height: Val::Px((bh * schaal).round()), flex_shrink: 0.0, ..default() },
                    Deel { kleur: Color::WHITE },
                ));
            } else {
                commands.entity(binnen).insert(foto_node.clone());
                // geen foto: de voorletters in de kleur van het Blok op de partijkleur; op een
                // donkere partijkleur in wit
                vlak(commands, kleur(*vlakkleur), *hoek, foto_node);
                let k = if is_licht(*vlakkleur) { k } else { Color::WHITE };
                let t = tekst_deel(
                    commands,
                    bestanden,
                    binnen,
                    voorletters,
                    letter,
                    (h * 0.5).round(),
                    k,
                    Uitlijning::Midden,
                    dekking,
                );
                commands
                    .entity(t)
                    .insert(TextLayout::no_wrap().with_justify(Justify::Center));
            }
        }
        Inhoud::Partijregel {
            logo,
            kort,
            partijkleur,
            letter,
            grootte,
            tekst,
            tekstletter,
            tekstgrootte,
        } => {
            // op één regel: het logo of de korte naam op een vlak dat om de naam past, dan de tekst
            commands.entity(binnen).insert(Node {
                column_gap: Val::Px(16.0),
                ..vol
            });
            if let Some(beeld) = logo
                .as_deref()
                .and_then(|l| beeld_of_wacht(commands, bestanden, knoop, l))
            {
                let vak = commands
                    .spawn((
                        ChildOf(binnen),
                        Node {
                            height: Val::Px(h),
                            flex_shrink: 0.0,
                            align_items: AlignItems::Center,
                            ..default()
                        },
                    ))
                    .id();
                beeld_deel(commands, vak, beeld, beelden, b, h, false, dekking, 1.0);
            } else if !kort.is_empty() {
                let pk = kleur(*partijkleur);
                let chip = commands
                    .spawn((
                        ChildOf(binnen),
                        Node {
                            height: Val::Px(h),
                            padding: UiRect::horizontal(Val::Px(14.0)),
                            align_items: AlignItems::Center,
                            flex_shrink: 0.0,
                            ..default()
                        },
                        BackgroundColor(pk.with_alpha(dekking)),
                        Deel { kleur: pk },
                    ))
                    .id();
                let t = tekst_deel(
                    commands,
                    bestanden,
                    chip,
                    kort,
                    letter,
                    f32::from(*grootte),
                    leesbaar_op(*partijkleur),
                    Uitlijning::Links,
                    dekking,
                );
                commands.entity(t).insert(TextLayout::no_wrap());
            }
            if !tekst.is_empty() {
                let t = tekst_deel(
                    commands,
                    bestanden,
                    binnen,
                    tekst,
                    tekstletter,
                    f32::from(*tekstgrootte),
                    k,
                    Uitlijning::Links,
                    dekking,
                );
                commands.entity(t).insert(TextLayout::no_wrap());
            }
        }
        Inhoud::Partijlabels {
            labels,
            letter,
            naamletter,
            grootte,
            tekstkleur,
            naamkleur: _,
            kaartjes: true,
        } => {
            // Eén rij kaartjes in de volgorde van de Stoelen van links naar rechts, op één donkere
            // balk zodat de Zaal er niet doorheen schijnt: per Partij een band in de partijkleur
            // bovenaan, de Zetels en daaronder de naam.
            commands.entity(binnen).insert((
                Node {
                    flex_direction: FlexDirection::Row,
                    column_gap: Val::Px(KAARTJE_TUSSEN),
                    padding: UiRect::all(Val::Px(KAARTJE_TUSSEN)),
                    align_items: AlignItems::Stretch,
                    ..vol
                },
                BackgroundColor(k.with_alpha(0.97 * dekking)),
                Deel { kleur: k.with_alpha(0.97) },
            ));
            // de naam in Tekst, net als het getal: geel is voor koppen
            let (tk, nk) = (kleur(*tekstkleur), kleur(*tekstkleur));
            let g = f32::from(*grootte);
            let breedtes = kaartjesbreedtes(labels, g, b - KAARTJE_TUSSEN * (labels.len() as f32 + 1.0));
            for (l, breed) in labels.iter().zip(breedtes) {
                let kaartje = commands
                    .spawn((
                        ChildOf(binnen),
                        Node {
                            width: Val::Px(breed),
                            flex_shrink: 0.0,
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::Center,
                            justify_content: JustifyContent::Center,
                            padding: UiRect::top(Val::Px(KAARTJE_BAND)),
                            overflow: Overflow::clip(),
                            ..default()
                        },
                    ))
                    .id();
                let pk = kleur(l.kleur);
                commands.spawn((
                    ChildOf(kaartje),
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(((breed - KAARTJE_TEKEN.min(breed - 12.0)) / 2.0).round()),
                        width: Val::Px(KAARTJE_TEKEN.min(breed - 12.0).max(0.0)),
                        top: Val::Px(0.0),
                        height: Val::Px(KAARTJE_BAND),
                        ..default()
                    },
                    BackgroundColor(pk.with_alpha(dekking)),
                    Deel { kleur: pk },
                ));
                let regels = [
                    l.zetels.map(|z| (z.to_string(), letter, (g * 1.5).round(), tk)),
                    l.kort.as_deref().map(|t| (t.to_string(), naamletter, g, nk)),
                ];
                for (tekst, letter, grootte, kl) in regels.into_iter().flatten() {
                    let t = tekst_deel(commands, bestanden, kaartje, &tekst, letter, grootte, kl, Uitlijning::Midden, dekking);
                    commands.entity(t).insert((TextLayout::no_wrap(), Krimp { grootte, breedte: breed - 10.0 }));
                }
            }
        }
        Inhoud::Opbouwlabel {
            labels,
            letter,
            naamletter,
            grootte,
            tekstkleur,
            naamkleur,
        } => {
            // Per Partij een label midden in de Plek, verborgen tot haar kleur in de Zaal oplicht
            // (zie `crate::graphic::toon_opbouwlabel`).
            let (tk, nk) = (kleur(*tekstkleur), kleur(*naamkleur));
            let g = f32::from(*grootte);
            let vlakkleur = k.with_alpha(0.94);
            for l in labels {
                let plaats = commands
                    .spawn((
                        ChildOf(binnen),
                        Opbouwkaart { kleur: l.kleur },
                        Visibility::Hidden,
                        Node {
                            position_type: PositionType::Absolute,
                            left: Val::Px(0.0),
                            top: Val::Px(0.0),
                            width: Val::Percent(100.0),
                            height: Val::Percent(100.0),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Stretch,
                            ..default()
                        },
                        UiTransform::default(),
                    ))
                    .id();
                let kaart = commands
                    .spawn((
                        ChildOf(plaats),
                        Node {
                            flex_direction: FlexDirection::Row,
                            align_items: AlignItems::Center,
                            padding: UiRect::right(Val::Px(50.0)),
                            ..default()
                        },
                        BackgroundColor(vlakkleur.with_alpha(vlakkleur.alpha() * dekking)),
                        Deel { kleur: vlakkleur },
                    ))
                    .id();
                let pk = kleur(l.kleur);
                commands.spawn((
                    ChildOf(kaart),
                    Node {
                        width: Val::Px(18.0),
                        height: Val::Percent(100.0),
                        margin: UiRect::right(Val::Px(34.0)),
                        ..default()
                    },
                    BackgroundColor(pk.with_alpha(dekking)),
                    Deel { kleur: pk },
                ));
                if let Some(z) = l.zetels {
                    let t = tekst_deel(commands, bestanden, kaart, &z.to_string(), letter, (g * 2.1).round(), tk, Uitlijning::Links, dekking);
                    commands.entity(t).insert(TextLayout::no_wrap());
                }
                let kolom = commands
                    .spawn((
                        ChildOf(kaart),
                        Node {
                            flex_direction: FlexDirection::Column,
                            margin: UiRect::left(Val::Px(36.0)),
                            ..default()
                        },
                    ))
                    .id();
                if let Some(kort) = l.kort.as_deref() {
                    let t = tekst_deel(commands, bestanden, kolom, kort, naamletter, g, nk, Uitlijning::Links, dekking);
                    commands.entity(t).insert(TextLayout::no_wrap());
                }
                if l.zetels.is_some() {
                    let woord = if l.zetels == Some(1) { "zetel" } else { "zetels" };
                    let zacht = tk.with_alpha(0.75);
                    let t = tekst_deel(commands, bestanden, kolom, woord, naamletter, (g * 0.58).round(), zacht, Uitlijning::Links, dekking);
                    commands.entity(t).insert(TextLayout::no_wrap());
                }
            }
        }
        Inhoud::Partijlabels {
            labels,
            letter,
            naamletter,
            grootte,
            tekstkleur,
            naamkleur,
            kaartjes: false,
        } => {
            if labels.is_empty() {
                return;
            }
            // Onder elk deel van de Zetelbalk: een streep in de partijkleur, daaronder de Zetels in de cijferletter en de korte naam in Hoofd.
            vlak(
                commands,
                k.with_alpha(0.93),
                0,
                Node {
                    flex_direction: FlexDirection::Row,
                    padding: UiRect::axes(Val::Px(40.0), Val::Px(18.0)),
                    column_gap: Val::Px(18.0),
                    align_items: AlignItems::Stretch,
                    ..vol
                },
            );
            let (tk, nk) = (kleur(*tekstkleur), kleur(*naamkleur));
            let g = f32::from(*grootte);
            for l in labels {
                let pk = kleur(l.kleur);
                let label = commands
                    .spawn((
                        ChildOf(binnen),
                        Node {
                            flex_grow: 1.0,
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::FlexStart,
                            justify_content: JustifyContent::Center,
                            row_gap: Val::Px(2.0),
                            ..default()
                        },
                    ))
                    .id();
                commands.spawn((
                    ChildOf(label),
                    Node {
                        width: Val::Percent(100.0),
                        height: Val::Px(8.0),
                        margin: UiRect::bottom(Val::Px(4.0)),
                        flex_shrink: 0.0,
                        ..default()
                    },
                    BackgroundColor(pk.with_alpha(dekking)),
                    Deel { kleur: pk },
                ));
                let regels = [
                    l.zetels.map(|z| (z.to_string(), letter, (g * 1.4).round(), tk)),
                    l.kort.as_deref().map(|t| (t.to_string(), naamletter, g, nk)),
                ];
                for (tekst, letter, grootte, kl) in regels.into_iter().flatten() {
                    let t = tekst_deel(
                        commands,
                        bestanden,
                        label,
                        &tekst,
                        letter,
                        grootte,
                        kl,
                        Uitlijning::Links,
                        dekking,
                    );
                    commands.entity(t).insert(TextLayout::no_wrap());
                }
            }
        }
        Inhoud::Zetelstrook {
            meerderheid,
            totaal_zetels,
            delen,
            labels,
            letter,
            naamletter,
            tekstkleur,
            naamkleur,
            vlakkleur,
        } => bouw_zetelstrook(
            commands,
            bestanden,
            binnen,
            Strookletters { cijfers: letter, naam: naamletter, tekst: kleur(*tekstkleur), naam_kleur: kleur(*naamkleur), vlak: kleur(*vlakkleur) },
            delen,
            labels,
            *meerderheid,
            *totaal_zetels,
            k,
            b,
            dekking,
        ),
        Inhoud::Kolommengrafiek {
            kolommen,
            logos: Some(logos),
            letter,
            naamletter,
            tekstkleur,
            naamkleur,
            ..
        } => bouw_staven_op_glas(
            commands,
            bestanden,
            beelden,
            knoop,
            binnen,
            Strookletters { cijfers: letter, naam: naamletter, tekst: kleur(*tekstkleur), naam_kleur: kleur(*naamkleur), vlak: k },
            kolommen,
            logos,
            b,
            h,
            dekking,
        ),
        Inhoud::Kolommengrafiek {
            kolommen,
            logos: None,
            vergelijking,
            letter,
            naamletter,
            tekstkleur,
            naamkleur,
        } => bouw_kolommen(
            commands,
            bestanden,
            binnen,
            Strookletters { cijfers: letter, naam: naamletter, tekst: kleur(*tekstkleur), naam_kleur: kleur(*naamkleur), vlak: k },
            kolommen,
            vergelijking.as_deref(),
            b,
            h,
            dekking,
        ),
        Inhoud::Verloopgrafiek {
            kolommen,
            partijkleur,
            letter,
            naamletter,
            tekstkleur,
            naamkleur,
            vlakkleur,
            dekking: vlakdekking,
            kleinste_letter,
        } => {
            if kolommen.is_empty() {
                return;
            }
            let vk = kleur(*vlakkleur).with_alpha(f32::from(*vlakdekking) / 100.0);
            commands.entity(binnen).insert((
                BackgroundColor(vk.with_alpha(vk.alpha() * dekking)),
                Deel { kleur: vk },
                vol.clone(),
            ));
            let vorm = Verloopvorm {
                letters: Strookletters { cijfers: letter, naam: naamletter, tekst: kleur(*tekstkleur), naam_kleur: kleur(*naamkleur), vlak: k },
                partijkleur: kleur(*partijkleur),
                b,
                h,
                dekking,
                schaal: crate::kabinetsteller::schaal(f32::from(*kleinste_letter)),
            };
            bouw_verloop(commands, bestanden, binnen, kolommen, &vorm);
        }
        Inhoud::Duidingsgrafiek { rijen, streep, letter, naamletter, tekstkleur, naamkleur, accentkleur } => bouw_duiding(
            commands,
            bestanden,
            binnen,
            Strookletters { cijfers: letter, naam: naamletter, tekst: kleur(*tekstkleur), naam_kleur: kleur(*naamkleur), vlak: k },
            kleur(*accentkleur),
            rijen,
            streep.as_ref(),
            (b, h),
            dekking,
        ),
        Inhoud::Kabinetsteller { formaat, kamers, letter, naamletter, tekstkleur, accentkleur, kleinste_letter } => crate::kabinetsteller::bouw(
            commands,
            bestanden,
            binnen,
            *formaat,
            kamers,
            &crate::kabinetsteller::Tellerletters {
                cijfers: letter,
                naam: naamletter,
                hoofd: k,
                tekst: kleur(*tekstkleur),
                accent: kleur(*accentkleur),
                kleinste: f32::from(*kleinste_letter),
                dekking,
            },
            b,
        ),
        Inhoud::Stemmingsbalk { .. }
        | Inhoud::Uitkomst { .. }
        | Inhoud::Fractielijst { .. }
        | Inhoud::Namenlijst { .. } => crate::stemmingsblokken::bouw(
            commands,
            bestanden,
            beelden,
            knoop,
            binnen,
            k,
            (b, h),
            &blok.inhoud,
            dekking,
        ),
        Inhoud::Programmalogo {
            logo,
            tekst,
            letter,
            dekking: d,
        } => {
            commands.entity(binnen).insert(Node {
                justify_content: JustifyContent::FlexEnd,
                ..vol
            });
            let d = f32::from(*d) / 100.0;
            if let Some(beeld) = logo
                .as_deref()
                .and_then(|l| beeld_of_wacht(commands, bestanden, knoop, l))
            {
                beeld_deel(commands, binnen, beeld, beelden, b, h, false, dekking, d);
            } else {
                let t = tekst_deel(
                    commands,
                    bestanden,
                    binnen,
                    tekst,
                    letter,
                    (h * 0.3).round(),
                    k.with_alpha(d),
                    Uitlijning::Rechts,
                    dekking,
                );
                commands
                    .entity(t)
                    .insert(TextLayout::no_wrap().with_justify(Justify::Right));
            }
        }
        // De achtergrond van een Sjabloon: vult de hele Plek, het midden blijft in beeld.
        Inhoud::Afbeelding { bestand, dekking: d } => {
            commands.entity(binnen).insert(Node {
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                overflow: Overflow::clip(),
                ..vol
            });
            if let Some(beeld) = beeld_of_wacht(commands, bestanden, knoop, bestand) {
                beeld_deel(commands, binnen, beeld, beelden, b, h, true, dekking, f32::from(*d) / 100.0);
            }
        }
    }
}

/// Maten van de Verloopgrafiek binnen haar Plek, in pixels van het 1080p-beeld (zonder ronding,
/// `docs/vormgeving.md`). De letters groeien mee met de kleinste letter van de Stijl
/// ([`crate::kabinetsteller::schaal`]); de kolommen passen zich aan.
const VERLOOP_RAND: f32 = 24.0;
const VERLOOP_KOP: f32 = 22.0;
const VERLOOP_GETAL: f32 = 34.0;
const VERLOOP_JAAR: f32 = 24.0;
/// Hoe zichtbaar een historische kolom is tegen de gekozen set (1).
pub(crate) const VERLOOP_GEDIMD: f32 = 0.5;

/// Hoe de Verloopgrafiek eruitziet: letters en kleuren, partijkleur, maat van het Blok, dekking
/// van de animatie en de schaal van de letters.
struct Verloopvorm<'a> {
    letters: Strookletters<'a>,
    partijkleur: Color,
    b: f32,
    h: f32,
    dekking: f32,
    schaal: f32,
}

/// De Verloopgrafiek: een kop, per verkiezing een compacte kolom in de partijkleur die vanaf de
/// basislijn groeit met de Zetels erboven en het jaartal eronder; de historische kolommen gedimd,
/// de gekozen set rechts vol. De kleur van het Blok is die van de basislijn.
fn bouw_verloop(
    commands: &mut Commands,
    bestanden: &mut Bestanden,
    binnen: Entity,
    kolommen: &[gedeeld::sjabloon::Verloopkolom],
    v: &Verloopvorm,
) {
    let Verloopvorm { letters: l, partijkleur, b, h, dekking, schaal: s } = *v;
    let (kop_letter, getal_letter, jaar_letter) = (VERLOOP_KOP * s, VERLOOP_GETAL * s, VERLOOP_JAAR * s);
    let kop = tekst_deel(commands, bestanden, binnen, "Zetels per verkiezing", l.naam, kop_letter, l.naam_kleur, Uitlijning::Links, dekking);
    commands.entity(kop).insert((
        TextLayout::no_wrap(),
        Node { position_type: PositionType::Absolute, left: Val::Px(VERLOOP_RAND), top: Val::Px(18.0), ..default() },
    ));
    let breedte = b - 2.0 * VERLOOP_RAND;
    let basis = h - VERLOOP_RAND - jaar_letter - 10.0;
    let boven = 18.0 + kop_letter + 14.0;
    let hoogste = kolommen.iter().map(|k| f32::from(k.zetels)).fold(1.0, f32::max);
    let schaal = ((basis - boven - getal_letter - 8.0) / hoogste).max(0.0);
    let cw = breedte / kolommen.len() as f32;
    let bw = (cw * 0.56).min(64.0).round();
    let lijn = l.vlak.with_alpha(0.35);
    commands.spawn((
        ChildOf(binnen),
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(VERLOOP_RAND),
            top: Val::Px(basis),
            width: Val::Px(breedte),
            height: Val::Px(2.0),
            ..default()
        },
        BackgroundColor(lijn.with_alpha(lijn.alpha() * dekking)),
        Deel { kleur: lijn },
    ));
    for (i, k) in kolommen.iter().enumerate() {
        let links = (VERLOOP_RAND + i as f32 * cw).round();
        let pk = if k.nu { partijkleur } else { partijkleur.with_alpha(partijkleur.alpha() * VERLOOP_GEDIMD) };
        let getalkleur = if k.nu { l.tekst } else { l.naam_kleur };
        let stapel = commands
            .spawn((
                ChildOf(binnen),
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(links),
                    width: Val::Px(cw.round()),
                    bottom: Val::Px(h - basis),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::FlexEnd,
                    ..default()
                },
            ))
            .id();
        let getal = tekst_deel(commands, bestanden, stapel, "0", l.cijfers, getal_letter, getalkleur, Uitlijning::Midden, dekking);
        commands.entity(getal).insert((TextLayout::no_wrap(), Node { margin: UiRect::bottom(Val::Px(4.0)), ..default() }));
        commands.spawn((
            ChildOf(stapel),
            Node {
                width: Val::Px(bw),
                height: Val::Px(0.0),
                ..default()
            },
            BackgroundColor(pk.with_alpha(pk.alpha() * dekking)),
            Deel { kleur: pk },
            Groei {
                doel: (f32::from(k.zetels) * schaal).round(),
                start: 0.45 + i as f32 * 0.08,
                duur: 0.9,
                zetels: k.zetels,
                getal: Some(getal),
                klaar: false,
            },
        ));
        let jaarkleur = if k.nu { l.tekst } else { l.naam_kleur };
        let jaar = tekst_deel(commands, bestanden, binnen, &k.jaar, l.naam, jaar_letter, jaarkleur, Uitlijning::Midden, dekking);
        commands.entity(jaar).insert((
            TextLayout::no_wrap().with_justify(Justify::Center),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(links),
                top: Val::Px(basis + 8.0),
                width: Val::Px(cw.round()),
                ..default()
            },
        ));
    }
}

/// Meer rijen dan dit staan in twee kolommen.
const DUIDING_ONDER_ELKAAR: usize = 8;
const DUIDING_KOLOMRUIMTE: f32 = 96.0;
const DUIDING_NAAM: f32 = 270.0;
const DUIDING_GETAL: f32 = 300.0;
/// Ruimte voor het getal boven de streep.
const DUIDING_STREEP: f32 = 48.0;

/// De rijen van een Duiding: links de naam, een balk op een lichte baan en rechts het getal met de noot
/// eronder. Het neutrale begin van de balk is het deel dat er al was.
#[expect(clippy::too_many_arguments, reason = "elk groot Blok krijgt zijn letters, kleuren, maat en dekking")]
fn bouw_duiding(
    commands: &mut Commands,
    bestanden: &mut Bestanden,
    binnen: Entity,
    l: Strookletters,
    accent: Color,
    rijen: &[gedeeld::duiding::Duidingsrij],
    streep: Option<&(u16, String)>,
    (b, h): (f32, f32),
    dekking: f32,
) {
    if rijen.is_empty() {
        return;
    }
    let kolommen = if rijen.len() > DUIDING_ONDER_ELKAAR { 2 } else { 1 };
    let per_kolom = rijen.len().div_ceil(kolommen);
    let breed = (b - (kolommen - 1) as f32 * DUIDING_KOLOMRUIMTE) / kolommen as f32;
    let baan = breed - DUIDING_NAAM - DUIDING_GETAL;
    let boven = if streep.is_some() { DUIDING_STREEP } else { 0.0 };
    let rij = ((h - boven) / per_kolom as f32).min(136.0).floor();
    let balk = (rij * 0.42).round();
    let vlak = |commands: &mut Commands, [x, y, bb, hh]: [f32; 4], kl: Color| {
        commands.spawn((
            ChildOf(binnen),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(x.round()),
                top: Val::Px(y.round()),
                width: Val::Px(bb.round()),
                height: Val::Px(hh),
                ..default()
            },
            BackgroundColor(kl.with_alpha(kl.alpha() * dekking)),
            Deel { kleur: kl },
        ));
    };
    for (i, r) in rijen.iter().enumerate() {
        let links = (i / per_kolom) as f32 * (breed + DUIDING_KOLOMRUIMTE);
        let y = boven + (i % per_kolom) as f32 * rij;
        let regel = |commands: &mut Commands, x: f32, bb: f32, kolom: FlexDirection| {
            commands
                .spawn((
                    ChildOf(binnen),
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(x),
                        top: Val::Px(y),
                        width: Val::Px(bb),
                        height: Val::Px(rij),
                        flex_direction: kolom,
                        align_items: if kolom == FlexDirection::Row { AlignItems::Center } else { AlignItems::FlexStart },
                        justify_content: if kolom == FlexDirection::Row { JustifyContent::FlexStart } else { JustifyContent::Center },
                        ..default()
                    },
                ))
                .id()
        };
        let naamvak = regel(commands, links, DUIDING_NAAM - 16.0, FlexDirection::Row);
        // een lange naam krijgt een kleinere letter: ongeveer 0,58 keer de grootte per teken
        let past = |t: &str, grootte: f32, ruimte: f32| (ruimte / (t.chars().count().max(1) as f32 * 0.58)).min(grootte);
        let naam = tekst_deel(commands, bestanden, naamvak, &r.naam, l.naam, past(&r.naam, 34.0, DUIDING_NAAM - 16.0), l.tekst, Uitlijning::Links, dekking);
        commands.entity(naam).insert(TextLayout::no_wrap());
        let (x, top) = (links + DUIDING_NAAM, y + (rij - balk) / 2.0);
        let deel = |d: u16| baan * f32::from(d) / 1000.0;
        vlak(commands, [x, top, baan, balk], l.naam_kleur.with_alpha(0.14));
        if r.basis > 0 {
            vlak(commands, [x, top, deel(r.basis) - 3.0, balk], l.naam_kleur.with_alpha(0.62));
        }
        if r.tot > r.basis {
            let eigen = r.kleur.as_deref().and_then(|k| k.parse::<Kleur>().ok()).map(kleur);
            let kl = eigen.unwrap_or(if r.nadruk { l.tekst } else { l.vlak.with_alpha(0.7) });
            vlak(commands, [x + deel(r.basis), top, deel(r.tot - r.basis), balk], kl);
        }
        let getalvak = regel(commands, links + breed - DUIDING_GETAL + 24.0, DUIDING_GETAL - 24.0, FlexDirection::Column);
        // de markering is er voor een Partij die het haalt; een Provincie met een uitslag is gewoon wit
        let kl = if r.nadruk && r.kleur.is_some() { accent } else { l.tekst };
        // in de cijferletter is elke komma zo breed als een cijfer: alleen voor hele getallen
        let letter = if r.getal.chars().all(|c| c.is_ascii_digit()) { l.cijfers } else { l.naam };
        let getal = tekst_deel(commands, bestanden, getalvak, &r.getal, letter, past(&r.getal, 40.0, DUIDING_GETAL - 24.0), kl, Uitlijning::Links, dekking);
        commands.entity(getal).insert(TextLayout::no_wrap());
        if !r.noot.is_empty() {
            let noot = tekst_deel(commands, bestanden, getalvak, &r.noot, l.naam, 24.0, l.naam_kleur, Uitlijning::Links, dekking);
            commands.entity(noot).insert(TextLayout::no_wrap());
        }
    }
    if let Some((plek, tekst)) = streep {
        let x = DUIDING_NAAM + baan * f32::from(*plek) / 1000.0;
        vlak(commands, [x - 2.0, boven - 6.0, 4.0, rij * per_kolom as f32 + 6.0], accent);
        let vak = commands
            .spawn((
                ChildOf(binnen),
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(x - 60.0),
                    top: Val::Px(0.0),
                    width: Val::Px(120.0),
                    justify_content: JustifyContent::Center,
                    ..default()
                },
            ))
            .id();
        tekst_deel(commands, bestanden, vak, tekst, if tekst.chars().all(|c| c.is_ascii_digit()) { l.cijfers } else { l.naam }, 32.0, accent, Uitlijning::Midden, dekking);
    }
}

/// De lettertypes en kleuren van de Zetelstrook en de Kolommengrafiek.
#[derive(Clone, Copy)]
struct Strookletters<'a> {
    cijfers: &'a str,
    naam: &'a str,
    /// De getallen.
    tekst: Color,
    /// De korte namen.
    naam_kleur: Color,
    /// Het vlak van het label boven de strook.
    vlak: Color,
}

/// Een vakje van de Zetelstrook: het vlak in de partijkleur erin vult van onder op het moment dat
/// zijn Stoel in de Zaal zijn kleur krijgt. `plek` is zijn plaats in het deel van zijn Partij (0
/// links, 1 rechts).
#[derive(Component)]
pub struct Strookvak {
    pub rang: usize,
    pub kleur: Kleur,
    pub plek: f32,
}

/// Het label boven de Zetelstrook met de Partij die in de Opbouw aan de beurt is. Het schuift
/// naar het midden van haar deel van de strook; `zicht` (0 tot 1) schuift het van onder in beeld.
#[derive(Component)]
pub struct Ruiter {
    pub partijen: Vec<Ruiterpartij>,
    /// De breedte van de strook.
    pub breedte: f32,
    pub x: Option<f32>,
    pub zicht: f32,
    pub kleurstreep: Entity,
    pub naam: Entity,
    pub getal: Entity,
}

/// Een Partij in de Zetelstrook: haar kleur, haar korte naam en Zetels als die aan staan, en het
/// midden van haar deel van de strook in pixels.
#[derive(Clone)]
pub struct Ruiterpartij {
    pub kleur: Kleur,
    pub kort: Option<String>,
    pub zetels: u16,
    pub toon_zetels: bool,
    pub midden: f32,
}

/// Een Partij in het scorebord onder de Zetelstrook: komt van links naar rechts in beeld als ze
/// in de Opbouw aan de beurt komt, en haar getal telt mee met haar vakjes.
#[derive(Component)]
pub struct Scorevak {
    pub kleur: Kleur,
    pub zetels: u16,
    pub breedte: f32,
    pub getal: Option<Entity>,
}

/// Een kolom van de Kolommengrafiek die groeit tot `doel` pixels hoog, `start` seconden nadat de
/// Graphic in beeld begon te komen, in `duur` seconden; het getal erboven telt mee.
#[derive(Component)]
pub struct Groei {
    pub doel: f32,
    pub start: f32,
    pub duur: f32,
    pub zetels: u16,
    pub getal: Option<Entity>,
    pub klaar: bool,
}

/// Maten van de Zetelstrook binnen zijn Plek, in pixels van het 1080p-beeld.
pub(crate) const RUITER_HOOG: f32 = 58.0;
pub(crate) const RUITER_PUNT: f32 = 12.0;
const STROOK_Y: f32 = 96.0;
const STROOK_HOOG: f32 = 16.0;
const SCOREBORD_Y: f32 = 142.0;

#[allow(clippy::too_many_arguments)]
fn bouw_zetelstrook(
    commands: &mut Commands,
    bestanden: &mut Bestanden,
    binnen: Entity,
    l: Strookletters,
    delen: &[Zeteldeel],
    labels: &[gedeeld::sjabloon::Partijlabel],
    meerderheid: u32,
    totaal_zetels: u32,
    k: Color,
    b: f32,
    dekking: f32,
) {
    let totaal = delen.iter().map(|d| u32::from(d.zetels)).sum::<u32>().max(totaal_zetels);
    let cw = b / totaal as f32;
    let gat = if cw >= 8.0 { 2.0 } else { 1.0 };
    let leeg = k.with_alpha(0.16);
    let mut plaats = 0u32;
    let mut partijen = Vec::new();
    for d in delen {
        let pk = kleur(d.kleur).with_alpha(f32::from(d.dekking) / 100.0);
        let partij = d.partij.is_some();
        if partij {
            let label = labels.iter().find(|l| Some(&l.partij) == d.partij.as_ref());
            partijen.push(Ruiterpartij {
                kleur: d.kleur,
                kort: label.and_then(|l| l.kort.clone()),
                zetels: d.zetels,
                toon_zetels: label.is_some_and(|l| l.zetels.is_some()),
                midden: (plaats as f32 + f32::from(d.zetels) / 2.0) * cw,
            });
        }
        for j in 0..d.zetels {
            let x0 = ((plaats + u32::from(j)) as f32 * cw).round();
            let x1 = ((plaats + u32::from(j) + 1) as f32 * cw - gat).round();
            let vak = commands
                .spawn((
                    ChildOf(binnen),
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(x0),
                        top: Val::Px(STROOK_Y),
                        width: Val::Px((x1 - x0).max(1.0)),
                        height: Val::Px(STROOK_HOOG),
                        ..default()
                    },
                    BackgroundColor(leeg.with_alpha(leeg.alpha() * dekking)),
                    Deel { kleur: leeg },
                ))
                .id();
            if partij {
                let n = f32::from(d.zetels.max(2) - 1);
                commands.spawn((
                    ChildOf(vak),
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(0.0),
                        bottom: Val::Px(0.0),
                        width: Val::Percent(100.0),
                        height: Val::Percent(100.0),
                        ..default()
                    },
                    BackgroundColor(pk.with_alpha(pk.alpha() * dekking)),
                    Deel { kleur: pk },
                    Strookvak { rang: (plaats + u32::from(j)) as usize, kleur: d.kleur, plek: f32::from(j) / n },
                ));
            }
        }
        plaats += u32::from(d.zetels);
    }
    // de streep bij 76, met het getal erboven
    // in het gat na de 76e Zetel, zoals bij de Zetelbalk
    let grens_x = (meerderheid as f32 * cw - gat / 2.0 - 1.0).round();
    commands.spawn((
        ChildOf(binnen),
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(grens_x),
            top: Val::Px(STROOK_Y - 12.0),
            width: Val::Px(2.0),
            height: Val::Px(STROOK_HOOG + 24.0),
            ..default()
        },
        BackgroundColor(k.with_alpha(dekking)),
        Deel { kleur: k },
    ));
    let meerderheidslabel = commands
        .spawn((
            ChildOf(binnen),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(grens_x - 40.0),
                top: Val::Px(STROOK_Y - 46.0),
                width: Val::Px(82.0),
                justify_content: JustifyContent::Center,
                ..default()
            },
        ))
        .id();
    let t = tekst_deel(commands, bestanden, meerderheidslabel, &meerderheid.to_string(), l.cijfers, 26.0, k, Uitlijning::Midden, dekking);
    commands.entity(t).insert(TextLayout::no_wrap());

    // het scorebord: per Partij haar kleur, Zetels en korte naam, op gelijke afstand
    if !labels.is_empty() {
        let lw = (b / labels.len() as f32).floor();
        let getal_g = if lw >= 90.0 { 46.0 } else { (lw * 0.5).floor().max(26.0) };
        for (i, lab) in labels.iter().enumerate() {
            let vak = commands
                .spawn((
                    ChildOf(binnen),
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(i as f32 * lw),
                        top: Val::Px(SCOREBORD_Y),
                        width: Val::Px(lw),
                        height: Val::Px(124.0),
                        overflow: Overflow::clip(),
                        ..default()
                    },
                ))
                .id();
            let pk = kleur(lab.kleur);
            commands.spawn((
                ChildOf(vak),
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(0.0),
                    top: Val::Px(0.0),
                    width: Val::Px((lw - 20.0).max(8.0)),
                    height: Val::Px(5.0),
                    ..default()
                },
                BackgroundColor(pk.with_alpha(dekking)),
                Deel { kleur: pk },
            ));
            let kolom = commands
                .spawn((
                    ChildOf(vak),
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(0.0),
                        top: Val::Px(10.0),
                        width: Val::Px(lw - 8.0),
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::FlexStart,
                        ..default()
                    },
                ))
                .id();
            let getal = lab.zetels.map(|z| {
                let t = tekst_deel(commands, bestanden, kolom, &z.to_string(), l.cijfers, getal_g, l.tekst, Uitlijning::Links, dekking);
                commands.entity(t).insert(TextLayout::no_wrap());
                t
            });
            if let Some(kort) = lab.kort.as_deref() {
                let t = tekst_deel(commands, bestanden, kolom, kort, l.naam, 28.0, l.naam_kleur, Uitlijning::Links, dekking);
                commands.entity(t).insert((TextLayout::no_wrap(), Node { flex_shrink: 0.0, ..default() }, Krimp { grootte: 28.0, breedte: lw - 10.0 }));
            }
            commands.entity(vak).insert(Scorevak {
                kleur: lab.kleur,
                zetels: lab.zetels.unwrap_or(0),
                breedte: lw,
                getal,
            });
        }
    }

    // het label boven de strook: alleen tijdens de Opbouw (zie `crate::graphic::volg_opbouw`)
    if labels.is_empty() || partijen.is_empty() {
        return;
    }
    let raam = commands
        .spawn((
            ChildOf(binnen),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                width: Val::Px(b),
                height: Val::Px(RUITER_HOOG + RUITER_PUNT),
                overflow: Overflow::clip(),
                ..default()
            },
        ))
        .id();
    let ruiter = commands
        .spawn((
            ChildOf(raam),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                ..default()
            },
            UiTransform::from_translation(Val2::px(0.0, RUITER_HOOG + RUITER_PUNT)),
        ))
        .id();
    let vlak = l.vlak.with_alpha(0.9);
    let kaart = commands
        .spawn((
            ChildOf(ruiter),
            Node {
                height: Val::Px(RUITER_HOOG),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                padding: UiRect::right(Val::Px(18.0)),
                ..default()
            },
            BackgroundColor(vlak.with_alpha(vlak.alpha() * dekking)),
            Deel { kleur: vlak },
        ))
        .id();
    let eerste = kleur(partijen[0].kleur);
    let kleurstreep = commands
        .spawn((
            ChildOf(kaart),
            Node {
                width: Val::Px(8.0),
                height: Val::Percent(100.0),
                margin: UiRect::right(Val::Px(16.0)),
                ..default()
            },
            BackgroundColor(eerste.with_alpha(dekking)),
            Deel { kleur: eerste },
        ))
        .id();
    let naam = tekst_deel(commands, bestanden, kaart, "", l.naam, 32.0, l.tekst, Uitlijning::Links, dekking);
    commands.entity(naam).insert(TextLayout::no_wrap());
    let getal = tekst_deel(commands, bestanden, kaart, "", l.cijfers, 40.0, l.tekst, Uitlijning::Links, dekking);
    commands.entity(getal).insert((TextLayout::no_wrap(), Node { margin: UiRect::left(Val::Px(16.0)), ..default() }));
    let punt = Color::WHITE.with_alpha(0.7);
    commands.spawn((
        ChildOf(ruiter),
        Node {
            width: Val::Px(2.0),
            height: Val::Px(RUITER_PUNT),
            ..default()
        },
        BackgroundColor(punt.with_alpha(punt.alpha() * dekking)),
        Deel { kleur: punt },
    ));
    commands.entity(ruiter).insert(Ruiter {
        partijen,
        breedte: b,
        x: None,
        zicht: 0.0,
        kleurstreep,
        naam,
        getal,
    });
}

/// Hoe ver een stippellijn om een kolom loopt en hoe groot de gaten zijn, in pixels.
const STIP: f32 = 8.0;
const STIP_GAT: f32 = 6.0;

/// Een gestippelde lijn van 2 px van (`x`, `y`) over `lengte` pixels, liggend of staand.
#[allow(clippy::too_many_arguments)]
fn stippellijn(commands: &mut Commands, ouder: Entity, x: f32, y: f32, lengte: f32, liggend: bool, kl: Color, dekking: f32) {
    let mut a = 0.0;
    while a < lengte {
        let l = STIP.min(lengte - a);
        let (left, top, w, h) = if liggend { (x + a, y, l, 2.0) } else { (x, y + a, 2.0, l) };
        commands.spawn((
            ChildOf(ouder),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(left.round()),
                top: Val::Px(top.round()),
                width: Val::Px(w.round().max(1.0)),
                height: Val::Px(h.round().max(1.0)),
                ..default()
            },
            BackgroundColor(kl.with_alpha(kl.alpha() * dekking)),
            Deel { kleur: kl },
        ));
        a += STIP + STIP_GAT;
    }
}

/// De Kolommengrafiek: per Partij een staande kolom die vanaf de basislijn groeit, met de Zetels
/// erboven, de korte naam eronder en met een vergelijkingsset haar Zetels daarin als
/// gestippelde omtrek en het verschil onder de naam.
#[allow(clippy::too_many_arguments)]
fn bouw_kolommen(
    commands: &mut Commands,
    bestanden: &mut Bestanden,
    binnen: Entity,
    l: Strookletters,
    kolommen: &[Zeteldeel],
    vergelijking: Option<&str>,
    b: f32,
    h: f32,
    dekking: f32,
) {
    if kolommen.is_empty() {
        return;
    }
    let vorige = |d: &Zeteldeel| d.winst.map(|w| (i32::from(d.zetels) - w.verschil).max(0) as f32);
    let basis = h - 104.0;
    let boven = if vergelijking.is_some() { 64.0 } else { 16.0 };
    let hoogste = kolommen
        .iter()
        .map(|d| f32::from(d.zetels).max(vorige(d).unwrap_or(0.0)))
        .fold(1.0, f32::max);
    // ruimte voor het getal boven de hoogste kolom; een te laag Blok laat geen ruimte voor
    // kolommen: dan blijven ze plat, niet negatief
    let schaal = ((basis - boven - 66.0) / hoogste).clamp(0.0, 18.0);
    let n = kolommen.len() as f32;
    let cw = b / n;
    let bw = (cw * 0.6).min(74.0).round();
    let getal_g = if cw >= 100.0 { 46.0 } else { (cw * 0.44).floor().max(24.0) };
    let naam_g = if cw >= 100.0 { 28.0 } else { (cw * 0.27).floor().max(20.0) };
    // de uitleg bij de omtrek, rechtsboven
    if let Some(naam) = vergelijking {
        let uitleg = commands
            .spawn((
                ChildOf(binnen),
                Node {
                    position_type: PositionType::Absolute,
                    right: Val::Px(0.0),
                    top: Val::Px(0.0),
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    column_gap: Val::Px(14.0),
                    ..default()
                },
            ))
            .id();
        let teken = commands
            .spawn((ChildOf(uitleg), Node { width: Val::Px(26.0), height: Val::Px(30.0), ..default() }))
            .id();
        let lijn = l.naam_kleur;
        stippellijn(commands, teken, 0.0, 0.0, 30.0, false, lijn, dekking);
        stippellijn(commands, teken, 24.0, 0.0, 30.0, false, lijn, dekking);
        stippellijn(commands, teken, 0.0, 0.0, 26.0, true, lijn, dekking);
        let t = tekst_deel(commands, bestanden, uitleg, naam, l.naam, 28.0, l.naam_kleur, Uitlijning::Links, dekking);
        commands.entity(t).insert(TextLayout::no_wrap());
    }
    // de basislijn
    let as_kleur = Color::WHITE.with_alpha(0.35);
    commands.spawn((
        ChildOf(binnen),
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(0.0),
            top: Val::Px(basis),
            width: Val::Px(b),
            height: Val::Px(2.0),
            ..default()
        },
        BackgroundColor(as_kleur.with_alpha(as_kleur.alpha() * dekking)),
        Deel { kleur: as_kleur },
    ));
    for (i, d) in kolommen.iter().enumerate() {
        let links = (i as f32 * cw).round();
        let midden = i as f32 * cw + cw / 2.0;
        let pk = kleur(d.kleur).with_alpha(f32::from(d.dekking) / 100.0);
        // de omtrek van de vergelijkingsset, achter de kolom en iets breder
        if let Some(v) = vorige(d).filter(|v| *v > 0.0) {
            let oh = (v * schaal).round();
            let (x0, x1) = ((midden - bw / 2.0 - 7.0).round(), (midden + bw / 2.0 + 5.0).round());
            let lijn = pk.with_alpha(0.9);
            stippellijn(commands, binnen, x0, basis - oh, oh, false, lijn, dekking);
            stippellijn(commands, binnen, x1, basis - oh, oh, false, lijn, dekking);
            stippellijn(commands, binnen, x0, basis - oh, x1 - x0 + 2.0, true, lijn, dekking);
        }
        // de kolom met het getal erboven: samen op de basislijn, zodat het getal meegroeit
        let stapel = commands
            .spawn((
                ChildOf(binnen),
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(links),
                    width: Val::Px(cw.round()),
                    bottom: Val::Px(h - basis),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::FlexEnd,
                    ..default()
                },
            ))
            .id();
        let getal = tekst_deel(commands, bestanden, stapel, "0", l.cijfers, getal_g, l.tekst, Uitlijning::Midden, dekking);
        commands.entity(getal).insert((TextLayout::no_wrap(), Node { margin: UiRect::bottom(Val::Px(6.0)), ..default() }));
        commands.spawn((
            ChildOf(stapel),
            Node {
                width: Val::Px(bw),
                height: Val::Px(0.0),
                ..default()
            },
            BackgroundColor(pk.with_alpha(pk.alpha() * dekking)),
            Deel { kleur: pk },
            Groei {
                doel: (f32::from(d.zetels) * schaal).round(),
                start: 0.35 + i as f32 * 0.06,
                duur: 1.1,
                zetels: d.zetels,
                getal: Some(getal),
                klaar: false,
            },
        ));
        // de naam en het verschil onder de basislijn
        let onder = commands
            .spawn((
                ChildOf(binnen),
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(links),
                    top: Val::Px(basis + 14.0),
                    width: Val::Px(cw.round()),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: Val::Px(2.0),
                    ..default()
                },
            ))
            .id();
        let t = tekst_deel(commands, bestanden, onder, &d.kort, l.naam, naam_g, l.naam_kleur, Uitlijning::Midden, dekking);
        commands.entity(t).insert((TextLayout::no_wrap(), Node { flex_shrink: 0.0, ..default() }, Krimp { grootte: naam_g, breedte: cw - 8.0 }));
        if let Some(w) = d.winst {
            let (tekst, kl) = if w.nieuw {
                ("nieuw".to_string(), l.naam_kleur)
            } else if w.verschil > 0 {
                (winsttekst(w.verschil), l.tekst)
            } else {
                (winsttekst(w.verschil), l.naam_kleur.with_alpha(0.8))
            };
            let t = tekst_deel(commands, bestanden, onder, &tekst, l.cijfers, naam_g, kl, Uitlijning::Midden, dekking);
            commands.entity(t).insert(TextLayout::no_wrap());
        }
    }
}

/// De kleuren van winst en verlies boven een staaf: licht genoeg voor de donkere plaat.
const WINST_OP_GLAS: Color = Color::srgb(0.36, 0.82, 0.55);
const VERLIES_OP_GLAS: Color = Color::srgb(1.0, 0.36, 0.42);

/// De Kolommengrafiek op een glazen plaat: per Partij een staaf op een as met haar logo erop, de
/// Zetels erboven en daarboven het verschil met de vergelijkingsset.
#[allow(clippy::too_many_arguments)]
fn bouw_staven_op_glas(
    commands: &mut Commands,
    bestanden: &mut Bestanden,
    beelden: &Assets<Image>,
    knoop: Entity,
    binnen: Entity,
    l: Strookletters,
    kolommen: &[Zeteldeel],
    logos: &[Option<String>],
    b: f32,
    h: f32,
    dekking: f32,
) {
    if kolommen.is_empty() {
        return;
    }
    let rand = 24.0;
    let cw = (b - 2.0 * rand) / kolommen.len() as f32;
    let bw = (cw * 0.56).min(96.0).round();
    let logo = (cw * 0.98).min(84.0).round();
    let letter = (cw * 0.62).clamp(24.0, 46.0).round();
    // onder de as steekt het logo uit; boven de hoogste staaf passen de Zetels en het verschil
    let as_y = (h - 34.0 - logo * 0.8).round();
    let top = 30.0 + 2.5 * letter;
    let hoogste = kolommen.iter().map(|d| d.zetels).max().unwrap_or(1).max(1);
    let schaal = ((as_y - top) / f32::from(hoogste)).max(0.0);
    let streep = |commands: &mut Commands, y: f32, hoog: f32, k: Color| {
        commands.spawn((
            ChildOf(binnen),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(rand * 0.5),
                top: Val::Px(y.round()),
                width: Val::Px(b - rand),
                height: Val::Px(hoog),
                ..default()
            },
            BackgroundColor(k.with_alpha(k.alpha() * dekking)),
            Deel { kleur: k },
        ));
    };
    for i in 1..=3 {
        streep(commands, as_y - (as_y - top) * i as f32 / 3.0, 2.0, l.naam_kleur.with_alpha(0.22));
    }
    streep(commands, as_y, 3.0, l.naam_kleur);
    for (i, d) in kolommen.iter().enumerate() {
        let links = rand + i as f32 * cw;
        let pk = kleur(d.kleur).with_alpha(f32::from(d.dekking) / 100.0);
        // het verschil, de Zetels en de staaf staan samen op de as en groeien samen
        let stapel = commands
            .spawn((
                ChildOf(binnen),
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(links.round()),
                    width: Val::Px(cw.round()),
                    bottom: Val::Px(h - as_y),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    ..default()
                },
            ))
            .id();
        let mut getal = |commands: &mut Commands, tekst: &str, k: Color| {
            let t = tekst_deel(commands, bestanden, stapel, tekst, l.cijfers, letter, k, Uitlijning::Midden, dekking);
            commands.entity(t).insert((TextLayout::no_wrap(), bevy::text::LineHeight::RelativeToFont(1.12)));
            t
        };
        if let Some(w) = d.winst.filter(|w| w.verschil != 0) {
            let k = if w.verschil > 0 { WINST_OP_GLAS } else { VERLIES_OP_GLAS };
            getal(commands, &winsttekst(w.verschil), k);
        }
        let zetels = getal(commands, "0", l.naam_kleur);
        commands.spawn((
            ChildOf(stapel),
            Node { width: Val::Px(bw), height: Val::Px(0.0), ..default() },
            BackgroundColor(pk.with_alpha(pk.alpha() * dekking)),
            Deel { kleur: pk },
            Groei {
                doel: (f32::from(d.zetels) * schaal).round(),
                start: 0.35 + i as f32 * 0.03,
                duur: 0.8,
                zetels: d.zetels,
                getal: Some(zetels),
                klaar: false,
            },
        ));
        let vak = commands
            .spawn((
                ChildOf(binnen),
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px((links + (cw - logo) / 2.0).round()),
                    top: Val::Px((as_y - logo * 0.2).round()),
                    width: Val::Px(logo),
                    height: Val::Px(logo),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    border_radius: BorderRadius::MAX,
                    ..default()
                },
            ))
            .id();
        let beeld = logos.get(i).cloned().flatten().and_then(|n| beeld_of_wacht(commands, bestanden, knoop, &n));
        if let Some(beeld) = beeld {
            beeld_deel(commands, vak, beeld, beelden, logo, logo, false, dekking, 1.0);
        } else {
            // zonder logo: de korte naam in een cirkel in de partijkleur
            commands.entity(vak).insert((BackgroundColor(pk.with_alpha(pk.alpha() * dekking)), Deel { kleur: pk }));
            let g = (logo * 0.30).round();
            let t = tekst_deel(commands, bestanden, vak, &d.kort, l.cijfers, g, leesbaar_op(d.kleur), Uitlijning::Midden, dekking);
            commands.entity(t).insert((TextLayout::no_wrap(), Node { flex_shrink: 0.0, ..default() }, Krimp { grootte: g, breedte: logo * 0.84 }));
        }
    }
}

fn rechtvaardig_tekst(u: Uitlijning) -> Justify {
    match u {
        Uitlijning::Links => Justify::Left,
        Uitlijning::Midden => Justify::Center,
        Uitlijning::Rechts => Justify::Right,
    }
}

fn rechtvaardig(u: Uitlijning) -> JustifyContent {
    match u {
        Uitlijning::Links => JustifyContent::FlexStart,
        Uitlijning::Midden => JustifyContent::Center,
        Uitlijning::Rechts => JustifyContent::FlexEnd,
    }
}

/// Een tekst in `ouder`. Het lettertype vraagt de Renderer bij de server op als het er nog niet is.
#[allow(clippy::too_many_arguments)]
pub(crate) fn tekst_deel(
    commands: &mut Commands,
    bestanden: &mut Bestanden,
    ouder: Entity,
    tekst: &str,
    letter: &str,
    grootte: f32,
    kl: Color,
    uitlijning: Uitlijning,
    dekking: f32,
) -> Entity {
    bestanden.vraag(letter);
    let font = bestanden
        .letter(letter)
        .unwrap_or_else(|| bestanden.reserve());
    let justify = rechtvaardig_tekst(uitlijning);
    commands
        .spawn((
            ChildOf(ouder),
            Text::new(tekst),
            TextFont::from_font_size(grootte).with_font(font),
            TextColor(kl.with_alpha(kl.alpha() * dekking)),
            TextLayout::justify(justify),
            Node {
                max_width: Val::Percent(100.0),
                ..default()
            },
            Letter(letter.to_string()),
            Deel { kleur: kl },
        ))
        .id()
}

/// Het beeld als het binnen is; anders vraagt de Renderer het op en wacht het Blok erop.
pub(crate) fn beeld_of_wacht(
    commands: &mut Commands,
    bestanden: &mut Bestanden,
    knoop: Entity,
    naam: &str,
) -> Option<Handle<Image>> {
    bestanden.vraag(naam);
    let b = bestanden.beeld(naam);
    if b.is_none() {
        commands
            .entity(knoop)
            .insert(WachtOpBeeld(naam.to_string()));
    }
    b
}

/// Welk deel van een portretfoto, van boven af, in het fotovlak past: de rest valt onder het vlak.
/// Driekwart: hoofd en schouders groot, zoals een nieuwsportret (council ronde 6).
const PORTRET_ZICHTBAAR: f32 = 0.75;

/// Een beeld in `ouder`: passend (logo's) of vullend en bijgesneden (foto's).
#[allow(clippy::too_many_arguments)]
pub(crate) fn beeld_deel(
    commands: &mut Commands,
    ouder: Entity,
    beeld: Handle<Image>,
    beelden: &Assets<Image>,
    b: f32,
    h: f32,
    vullend: bool,
    dekking: f32,
    eigen_dekking: f32,
) -> Entity {
    let (bw, bh) = beelden
        .get(&beeld)
        .map_or((b, h), |i| (i.width() as f32, i.height() as f32));
    let schaal = if vullend {
        (b / bw).max(h / bh)
    } else {
        (b / bw).min(h / bh)
    };
    commands
        .spawn((
        ChildOf(ouder),
        ImageNode {
            image: beeld,
            color: Color::WHITE.with_alpha(eigen_dekking * dekking),
            image_mode: NodeImageMode::Stretch,
            ..default()
        },
        Node {
            width: Val::Px((bw * schaal).round()),
            height: Val::Px((bh * schaal).round()),
            flex_shrink: 0.0,
            ..default()
        },
        Deel {
            kleur: Color::WHITE.with_alpha(eigen_dekking),
        },
    ))
        .id()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn een_label_mag_doorlopen_over_de_delen_erna_zonder_label() {
        // (begin, breedte, label): D66, CDA, JA21, dan de rest van de Coalitiebalk zonder label
        let delen = [
            (0.0, 200.0, Some(150.0)),
            (200.0, 100.0, Some(90.0)),
            (300.0, 50.0, Some(120.0)),
            (350.0, 300.0, None),
            (650.0, 350.0, None),
        ];
        // de lijn loopt door het label: dan begint het erachter, als het daar past
        assert_eq!(naast_lijn(Some(20.0), 220.0, 110.0), 34.0);
        assert_eq!(naast_lijn(Some(20.0), 130.0, 110.0), BINNEN_MARGE);
        assert_eq!(naast_lijn(Some(400.0), 220.0, 110.0), BINNEN_MARGE);
        assert_eq!(naast_lijn(None, 220.0, 110.0), BINNEN_MARGE);
        let r = labelrijen(&delen, 1000.0, false);
        assert_eq!(r[0], Some((0, 200.0)), "tot het volgende label");
        assert_eq!(r[2], Some((0, 700.0)), "de laatste in de coalitie loopt door tot het eind");
        assert_eq!(r[3], None);
        assert_eq!(labelrijen(&[], 1000.0, false), Vec::new());
    }

    #[test]
    fn de_grootste_partijen_krijgen_eerst_een_plek_en_de_rest_gaat_naar_de_tweede_rij_of_valt_weg() {
        // twee smalle delen vooraan, dan een groot deel dat ze anders zou verliezen
        let delen = [(0.0, 20.0, Some(80.0)), (20.0, 20.0, Some(80.0)), (40.0, 40.0, Some(80.0)), (80.0, 400.0, Some(120.0))];
        let twee = labelrijen(&delen, 1000.0, true);
        assert_eq!(twee[3], Some((0, 920.0)), "het grote deel staat op de eerste rij");
        assert_eq!(twee[2], Some((1, 960.0)), "het op een na grootste op de tweede rij");
        assert_eq!(twee[0], None, "botst op beide rijen");
        let een = labelrijen(&delen, 1000.0, false);
        assert_eq!(een[3], Some((0, 920.0)));
        assert_eq!(een[2], None, "zonder tweede rij valt het weg");
    }

    #[test]
    fn een_label_staat_in_zijn_deel_als_het_past_en_anders_eronder_onder_zijn_midden() {
        // de linkerkant van de uitslag van 2025: SP 3, PvdD 3, GL-PvdA 20, DENK 3, Volt 1 (1632 breed)
        let z = |n: f32| n * 1632.0 / 150.0;
        let mut x = 0.0;
        let delen: Vec<(f32, f32, Option<f32>)> = [(3.0, 62.0), (3.0, 98.0), (20.0, 171.0), (3.0, 98.0), (1.0, 98.0)]
            .iter()
            .map(|&(zetels, label)| {
                let deel = (x, z(zetels), Some(label));
                x += z(zetels);
                deel
            })
            .collect();
        let p = labelplekken(&delen, 1632.0);
        assert_eq!(p[2], Labelplek::Binnen, "GL-PvdA past in haar deel");
        assert!(matches!(p[0], Labelplek::Onder { rij: 0, .. }));
        assert!(matches!(p[1], Labelplek::Onder { rij: 1, .. }), "PvdD botst met SP en gaat een rij lager");
        assert!(matches!(p[3], Labelplek::Onder { rij: 0, .. }));
        assert!(matches!(p[4], Labelplek::Onder { rij: 1, .. }));
        for (plek, (begin, breed, label)) in p.iter().zip(&delen) {
            if let Labelplek::Onder { x, .. } = plek {
                let midden = begin + breed / 2.0;
                assert!(*x <= midden && x + label.unwrap() >= midden, "het label staat onder het midden van zijn deel");
            }
        }
        // een label op de tweede rij begint recht onder het label erboven als dat kan, zodat
        // de labels in kolommen staan en niet trapsgewijs (council-ronde 7)
        let x = |i: usize| match p[i] {
            Labelplek::Onder { x, .. } => x,
            _ => f32::NAN,
        };
        assert_eq!(x(1), x(0), "PvdD onder SP");
        assert_eq!(x(4), x(3), "Volt onder DENK");
    }

    #[test]
    fn een_tekst_die_niet_past_krimpt_tot_hij_past_en_groeit_terug_tot_zijn_eigen_grootte() {
        // 92 pixels, 2000 breed, 1640 beschikbaar: 75 pixels
        assert_eq!(krimp(92.0, 92.0, 2000.0, 1640.0), 75.0);
        // daarna blijft het staan: bij 75 pixels is hij 1630 breed
        assert_eq!(krimp(92.0, 75.0, 1630.0, 1640.0), 75.0);
        // een kortere tekst (Bijwerken): terug naar de eigen grootte, niet groter
        assert_eq!(krimp(92.0, 75.0, 300.0, 1640.0), 92.0);
        // nog niet gemeten: niets veranderen
        assert_eq!(krimp(92.0, 92.0, 0.0, 1640.0), 92.0);
    }
}

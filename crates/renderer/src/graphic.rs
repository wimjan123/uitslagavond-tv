//! De Graphic-laag: tekent de klaargezette Graphic of de Graphic in de Ether over het beeld.
//!
//! Een Graphic is een ingevuld Sjabloon, en een Sjabloon bestaat uit Blokken (ADR 0003): de
//! laag tekent alleen Blokken ([`crate::blokken`]). Elke camera met een [`Bron`] krijgt een
//! eigen laag. De Ether-laag animeert: een nieuwe Graphic komt Blok voor Blok in beeld, bij een
//! wissel gaat de oude eerst weg, en Bijwerken laat alles vloeiend naar de nieuwe stand gaan.
//! De laag van het Voorbeeld toont meteen het eindbeeld. Een laag die halverwege de uitzending
//! begint, toont ook meteen het eindbeeld (ADR 0001).
//!
//! Een Graphic in de Ether houdt haar vorm (Sjabloon en Stijl) tot de volgende Toon; alleen de
//! gegevens werken bij. De server bewaart de Stijl van het moment van Toon bij de Graphic
//! ([`gedeeld::GraphicInBeeld::stijl`]), zodat ook een Renderer die halverwege start de oude vorm
//! tekent. Zo ook het Sjabloon ([`gedeeld::GraphicInBeeld::sjabloon`]): een Sjabloon dat de
//! omroep bewerkte, geldt in de Ether pas bij de volgende Toon. Het Voorbeeld toont altijd de
//! nieuwste vorm. De achtergrond van het Sjabloon tekent de laag als eerste Blok
//! ([`Sjabloon::met_achtergrond`]).

use bevy::prelude::*;
use gedeeld::Stand;
use gedeeld::cijfers::Cijfers;
use bevy::post_process::dof::{DepthOfField, DepthOfFieldMode};
use gedeeld::sjabloon::{Achtergrond, IngevuldBlok, Inhoud, Invulling, Plek, Sjabloon, Stijl, vaste_sjablonen};

use crate::animatie::{Aard, Tijden, Toestand, op_hele_pixels, zacht_uit};
use crate::bestanden::Bestanden;
use crate::blokken::{
    Binnen, BlokKnoop, Deel, Groei, Krimp, Letter, Opbouwkaart, Pasbreedte, PastIn, Puls, Randkleur, Rijplek, Ruiter,
    Scorevak, Segment, Strookvak, Teller,
    Verloopdeel, Vorig, WachtOpBeeld, bouw_blok, bouw_inhoud, krimp,
};
use crate::volging::Standen;
use crate::zaal::Opbouwstand;

pub struct GraphicPlugin;

impl Plugin for GraphicPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<crate::zaal::Profiel>().init_resource::<crate::beeld::OvervloeiStand>();
        app.insert_resource(Sjablonen(vaste_sjablonen()))
            .add_systems(
                Update,
                (
                    maak_laag,
                    vraag_vooraf.run_if(resource_changed::<Standen>),
                    volg_stand
                        .run_if(|standen: Res<Standen>, overvloei: Res<crate::beeld::OvervloeiStand>| standen.is_changed() || overvloei.is_changed())
                        .after(crate::beeld::animeer_overvloei),
                    voer_overgang,
                    // vóór animeer: de naambalk heeft zijn breedte al in het eerste beeld van de lijn
                    pas_om_tekst,
                    animeer,
                    tel_en_schuif,
                    pulseer,
                    toon_opbouwlabel,
                    volg_opbouw,
                    groei,
                    zet_letters,
                    krimp_teksten,
                    crate::stemmingsblokken::pas_in,
                    verberg_wat_niet_past,
                    wacht_op_beelden,
                )
                    .chain(),
            )
            .add_systems(Update, maak_onscherp.after(voer_overgang));
    }
}

/// De vaste Sjablonen, op `id`: voor een Wens zonder eigen Sjabloon (een proef, of een Stand van
/// vóór #62).
#[derive(Resource)]
pub struct Sjablonen(pub Vec<Sjabloon>);

impl Sjablonen {
    fn zoek(&self, id: &str) -> Option<&Sjabloon> {
        self.0.iter().find(|s| s.id == id)
    }
}

/// Welke Graphic een camera toont.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bron {
    /// De klaargezette Graphic: het Voorbeeld.
    Klaar,
    /// De Graphic in de Ether.
    Ether,
    /// Het eigen beeld van de Videowand: de PS-zetelbalk van de opgetilde Provincie (#74).
    Videowand,
}

/// Wat een laag hoort te tonen.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Wens {
    /// Het volgnummer van de Toon: een nieuwe Toon is altijd een wissel.
    pub toon: u64,
    /// De versie van de Graphic: een nieuwere versie van dezelfde Toon is Bijwerken.
    pub versie: u64,
    pub invulling: Invulling,
    /// De cijfers die de Graphic zelf vasthoudt (zoals een Zetelverdeling); zonder: die van de
    /// Stand.
    pub cijfers: Option<Cijfers>,
    /// De vorm: in de Ether de Stijl van het moment van Toon, in het Voorbeeld de nieuwste.
    pub stijl: Stijl,
    /// Het Sjabloon met zijn achtergrond: in de Ether dat van het moment van Toon, in het
    /// Voorbeeld het nieuwste. Zonder: het vaste Sjabloon uit [`Sjablonen`].
    pub sjabloon: Option<Sjabloon>,
}

impl Wens {
    fn cijfers<'a>(&'a self, stand: &'a Stand) -> &'a Cijfers {
        self.cijfers.as_ref().unwrap_or(&stand.cijfers)
    }

    fn sjabloon<'a>(&'a self, sjablonen: &'a Sjablonen) -> Option<&'a Sjabloon> {
        self.sjabloon.as_ref().or_else(|| sjablonen.zoek(&self.invulling.sjabloon))
    }
}

/// De laag over het beeld van één camera.
#[derive(Component)]
pub struct Laag {
    bron: Bron,
    /// Wat de laag hoort te tonen; [`volg_stand`] zet het, [`voer_overgang`] voert het uit.
    pub gewenst: Option<Wens>,
    /// Wat de laag nu toont; `None` voor de eerste Stand.
    getoond: Option<Option<Wens>>,
}

/// Eén Graphic in beeld, met de fase van zijn animatie.
#[derive(Component)]
pub struct Kaart {
    fase: Fase,
    /// Seconden sinds het begin van de fase.
    tijd: f32,
    tijden: Tijden,
    /// De vorm waarmee de Graphic in beeld kwam.
    sjabloon: Sjabloon,
    stijl: Stijl,
    /// Wat elk Blok nu toont.
    blokken: Vec<IngevuldBlok>,
    /// Hoe zichtbaar de Partijlabels zijn (0 tot 1): in de Ether wachten ze op het eind van een
    /// Opbouw in de Zaal.
    na_opbouw: f32,
    /// In de Ether: de Opbouw in de Zaal is voor deze Graphic begonnen (de Zetelstrook wacht
    /// er tot dan op).
    opbouw_gezien: bool,
    /// De Graphic kwam met Erin in beeld (niet meteen in Staat): de Kolommengrafiek groeit dan
    /// door in Staat, ook als de Blokken al klaar zijn.
    kwam_erin: bool,
    /// Vooraf berekend eindtijdstip van `Fase::Erin`.
    erin_klaar: f32,
    /// Of een van de Blokken een `Vlak` met `om_tekst` heeft.
    heeft_pasbreedte: bool,
    /// Of de eindtoestand van `Fase::Staat` al op alle knopen en nakomelingen gezet is.
    rust: bool,
}

/// Hoe lang de Partijlabels na een Opbouw over hun komst doen, in seconden.
const NA_OPBOUW_S: f32 = 0.5;
/// Hoe lang het grote label van een Partij in de Opbouw over zijn komst doet, in seconden.
const OPBOUWLABEL_S: f32 = 0.3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Fase {
    /// Wacht zoveel seconden tot de vorige Graphic weg is.
    Wacht(f32),
    Erin,
    Staat,
    Eruit,
}

/// Een Blok dat bij Bijwerken van inhoud wisselt: het vervaagt, krijgt de nieuwe inhoud, en
/// komt terug.
#[derive(Component)]
pub struct Wissel {
    tijd: f32,
    duur: f32,
    nieuw: Option<IngevuldBlok>,
}

fn maak_laag(mut commands: Commands, cameras: Query<(Entity, &Bron), Added<Bron>>) {
    for (camera, bron) in &cameras {
        commands.spawn((
            Laag {
                bron: *bron,
                gewenst: None,
                getoond: None,
            },
            UiTargetCamera(camera),
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                ..default()
            },
        ));
    }
}

/// Vraagt lettertypes en logo's al op zodra de Stand ze noemt, zodat ze er bij Toon zijn.
fn vraag_vooraf(standen: Res<Standen>, mut bestanden: ResMut<Bestanden>) {
    let Some(s) = &standen.huidig else { return };
    let stand = &s.stand;
    let ether = stand.ether.as_ref().map(|e| &e.stijl);
    for naam in stand.stijl.bestanden().chain(ether.into_iter().flat_map(Stijl::bestanden)) {
        bestanden.vraag(naam);
    }
    // eigen lettertypes en afbeeldingen van bewerkte Sjablonen, ook van de kopie in de Ether
    let sjablonen = stand.sjablonen.iter().map(|b| &b.sjabloon);
    for naam in sjablonen.chain(stand.ether.iter().filter_map(|e| e.sjabloon.as_ref())).flat_map(Sjabloon::eigen_bestanden) {
        bestanden.vraag(&naam);
    }
    for logo in stand
        .cijfers
        .partijen
        .iter()
        .filter_map(|p| p.logo.as_deref())
    {
        bestanden.vraag(logo);
    }
}

/// Een laag die niet de Stand volgt: een proef zet [`Laag::gewenst`] zelf.
#[derive(Component)]
pub struct HandGestuurd;

fn volg_stand(standen: Res<Standen>, overvloei: Res<crate::beeld::OvervloeiStand>, mut lagen: Query<&mut Laag, Without<HandGestuurd>>) {
    let Some(huidig) = &standen.huidig else {
        return;
    };
    let stand = &huidig.stand;
    for mut laag in &mut lagen {
        // bij de sprong vanaf het AR-paneel vliegt eerst het land, daarna komen de cijfers
        if laag.bron == Bron::Ether && overvloei.graphic_wacht() {
            continue;
        }
        laag.gewenst = wens_van(stand, laag.bron);
    }
}

/// Wat de laag van deze Bron hoort te tonen.
pub(crate) fn wens_van(stand: &Stand, bron: Bron) -> Option<Wens> {
    match bron {
        Bron::Ether => stand.ether.as_ref().map(|e| Wens {
            toon: e.getoond,
            versie: e.versie,
            invulling: e.graphic.invulling(),
            cijfers: e.graphic.cijfers(),
            stijl: e.stijl.clone(),
            sjabloon: e
                .sjabloon
                .as_ref()
                .map(Sjabloon::met_achtergrond)
                .or_else(|| stand.sjabloon(&e.graphic.sjabloon_id()).map(|s| s.met_achtergrond())),
        }),
        Bron::Klaar => stand.graphic_voor_voorbeeld().map(|k| Wens {
            toon: 0,
            versie: k.versie,
            invulling: k.graphic.invulling(),
            cijfers: k.graphic.cijfers(),
            stijl: stand.stijl.clone(),
            sjabloon: stand.sjabloon(&k.graphic.sjabloon_id()).map(|s| s.met_achtergrond()),
        }),
        Bron::Videowand => crate::videowand::zetelbalk(stand).map(|g| Wens {
            toon: stand.videowand.sinds,
            versie: stand.videowand.sinds,
            invulling: g.invulling(),
            cijfers: g.cijfers(),
            stijl: stand.stijl.clone(),
            sjabloon: stand.sjabloon(&g.sjabloon_id()).map(|s| s.met_achtergrond()),
        }),
    }
}

/// De plekken van de Blokken die de Graphic van deze Bron echt in beeld zet (zonder een lege
/// Kabinetsteller met zijn waas, en zonder de achtergrond van het Sjabloon): daar wijkt de
/// legenda van de Kaart voor uit.
pub(crate) fn zichtbare_plekken(stand: &Stand, bron: Bron, profiel: &gedeeld::zaalprofiel::Zaalprofiel) -> Vec<Plek> {
    let blokken = match bron {
        Bron::Ether => stand.blokken_in_beeld(false, profiel),
        Bron::Klaar => stand.blokken_in_beeld(true, profiel),
        Bron::Videowand => {
            let Some(wens) = wens_van(stand, bron) else { return Vec::new() };
            let Some(sjabloon) = stand.sjabloon(&wens.invulling.sjabloon) else { return Vec::new() };
            sjabloon.vul_in_voor(&wens.invulling, wens.cijfers(stand), &wens.stijl, profiel)
        }
    };
    gedeeld::sjabloon::zichtbare_plekken(&blokken)
}

/// De Stand waarin de laag de gegevens opzoekt. Zonder Stand: de standaardstijl, geen cijfers.
fn stand_van(standen: &Standen) -> std::borrow::Cow<'_, Stand> {
    match &standen.huidig {
        Some(s) => std::borrow::Cow::Borrowed(&s.stand),
        None => std::borrow::Cow::Owned(Stand::default()),
    }
}

#[allow(clippy::too_many_arguments)]
fn voer_overgang(
    profiel: Res<crate::zaal::Profiel>,
    mut commands: Commands,
    standen: Res<Standen>,
    sjablonen: Res<Sjablonen>,
    mut bestanden: ResMut<Bestanden>,
    beelden: Res<Assets<Image>>,
    mut lagen: Query<(Entity, &mut Laag, Option<&Children>)>,
    mut kaarten: Query<(&mut Kaart, &Children)>,
    knopen: Query<&BlokKnoop>,
) {
    // Nog geen Stand van de server: nog niets beslissen. Anders telt "niets in beeld" als het
    // begin en zou de eerste Stand na het opstarten erin animeren in plaats van meteen het
    // eindbeeld te tonen (ADR 0001).
    if standen.huidig.is_none() {
        return;
    }
    let standen_veranderd = standen.is_changed();
    let stand = stand_van(&standen);
    for (laag_id, mut laag, kinderen) in &mut lagen {
        if !standen_veranderd && !laag.is_changed() {
            continue;
        }
        // Snel vergelijken op referentie zonder eerst zware Wens-structuren te klonen.
        if laag.bron == Bron::Klaar {
            if laag.getoond.as_ref() == Some(&laag.gewenst) && !standen_veranderd {
                continue;
            }
        } else if laag.getoond.as_ref() == Some(&laag.gewenst) {
            continue;
        }
        let kaart_ids: Vec<Entity> = kinderen
            .into_iter()
            .flatten()
            .copied()
            .filter(|k| kaarten.contains(*k))
            .collect();
        let vorig = laag.getoond.clone();
        let nieuw = laag.gewenst.clone();
        let bouw = |commands: &mut Commands, bestanden: &mut Bestanden, wens: &Wens, fase: Fase| {
            let Some(sjabloon) = wens.sjabloon(&sjablonen) else {
                warn!("onbekend Sjabloon: {}", wens.invulling.sjabloon);
                return;
            };
            spawn_kaart(
                commands,
                bestanden,
                &beelden,
                laag_id,
                sjabloon,
                &wens.invulling,
                wens.cijfers(&stand),
                &wens.stijl,
                &profiel.0,
                fase,
            );
        };

        // Het Voorbeeld en de eerste Stand: meteen het eindbeeld.
        if laag.bron == Bron::Klaar || vorig.is_none() {
            // Het Voorbeeld volgt ook de Stijl en de cijfers, maar rekent alleen na een wijziging.
            if vorig.as_ref() == Some(&nieuw) && !standen.is_changed() {
                continue;
            }
            let zelfde_vorm = match (&nieuw, kaart_ids.first().and_then(|k| kaarten.get(*k).ok())) {
                (Some(w), Some((kaart, _))) => {
                    w.sjabloon(&sjablonen).is_some_and(|s| {
                        *s == kaart.sjabloon
                            && w.stijl == kaart.stijl
                            && s.vul_in_voor(&w.invulling, w.cijfers(&stand), &w.stijl, &profiel.0) == kaart.blokken
                    })
                }
                (None, None) => true,
                _ => false,
            };
            if vorig.is_none() || !zelfde_vorm {
                for k in &kaart_ids {
                    commands.entity(*k).despawn();
                }
                if let Some(w) = &nieuw {
                    bouw(&mut commands, &mut bestanden, w, Fase::Staat);
                }
            }
            laag.getoond = Some(nieuw);
            continue;
        }
        let vorig = vorig.flatten();
        if vorig == nieuw {
            continue;
        }
        let aanwezig: Vec<Entity> = kaart_ids
            .iter()
            .copied()
            .filter(|k| kaarten.get(*k).is_ok_and(|(k, _)| k.fase != Fase::Eruit))
            .collect();
        let bijwerken = matches!((&vorig, &nieuw), (Some(v), Some(n)) if v.toon == n.toon);
        match &nieuw {
            Some(n) if bijwerken && aanwezig.len() == 1 => {
                let (mut kaart, blokken) = kaarten.get_mut(aanwezig[0]).expect("aanwezig");
                let nieuwe = kaart
                    .sjabloon
                    .vul_in_voor(&n.invulling, n.cijfers(&stand), &kaart.stijl, &profiel.0);
                if kaart.sjabloon.id != n.invulling.sjabloon || kaart.blokken.len() != nieuwe.len() {
                    vertrek(&mut kaart);
                    let wacht = kaart.tijden.eruit_klaar(kaart.blokken.len());
                    bouw(&mut commands, &mut bestanden, n, Fase::Wacht(wacht));
                } else {
                    werk_bij(
                        &mut commands,
                        &mut bestanden,
                        &beelden,
                        &mut kaart,
                        blokken,
                        &knopen,
                        nieuwe,
                    );
                }
            }
            _ => {
                let mut wacht = 0.0f32;
                for k in &aanwezig {
                    let (mut kaart, _) = kaarten.get_mut(*k).expect("aanwezig");
                    vertrek(&mut kaart);
                    wacht = wacht.max(kaart.tijden.eruit_klaar(kaart.blokken.len()));
                }
                if let Some(n) = &nieuw {
                    let fase = if aanwezig.is_empty() {
                        Fase::Erin
                    } else {
                        Fase::Wacht(wacht)
                    };
                    bouw(&mut commands, &mut bestanden, n, fase);
                }
            }
        }
        laag.getoond = Some(nieuw);
    }
}

/// De grootste onscherpte van de Zaal achter een Sjabloon met de achtergrond Zaal donker, in
/// pixels van het 1080p-beeld. Met 22 bleven de Stoelen achter een stemmingstabel te scherp
/// (council-ronde 4).
const ONSCHERP_PX: f32 = 40.0;
/// Hoe lang de Zaal erover doet om onscherp of weer scherp te worden, in seconden.
const ONSCHERP_S: f32 = 0.5;
/// Achter Zaal donker verliest de Zaal ook zijn kleur en wordt hij donkerder: zoveel van de
/// verzadiging blijft over, en zoveel stops gaat de belichting omlaag. Met alleen onscherpte
/// stonden achter de stemmingstabellen grote groene en rode vlekken (gemiddeld RGB 23, 40, 32
/// tegen 5, 4, 4 achter Uitslag per partij, council-ronde 5).
const ONSCHERP_VERZADIGING: f32 = 0.12;
const ONSCHERP_STOPS: f32 = 3.5;

/// De kleurcorrectie van de Zaal achter Zaal donker, bij onscherpte `f` (0 tot 1).
fn kleurcorrectie_achter_donker(f: f32) -> bevy::render::view::ColorGrading {
    let mut k = crate::beeld::BEELD.kleurcorrectie();
    k.global.post_saturation = 1.0 - (1.0 - ONSCHERP_VERZADIGING) * f;
    k.global.exposure = -ONSCHERP_STOPS * f;
    k
}

/// Hoe onscherp de Zaal achter een laag nu is, van 0 (scherp) tot 1.
#[derive(Component, Default)]
struct Onscherp(f32);

/// Achter een Sjabloon met [`Achtergrond::ZaalDonker`] wordt de Zaal ook onscherp: scherptediepte
/// op de camera van de laag, scherp vlak voor de lens, dus de hele Zaal vaag. De Graphic zelf
/// blijft scherp (de laag komt na de nabewerking). In de Ether groeit en slinkt de onscherpte
/// mee met het in en uit beeld gaan; een Graphic die al staat (het Voorbeeld, of het eindbeeld na
/// het opstarten) is meteen onscherp.
fn maak_onscherp(
    mut commands: Commands,
    tijd: Res<Time>,
    mut lagen: Query<(Entity, &Laag, &UiTargetCamera, Option<&Children>, Option<&mut Onscherp>)>,
    kaarten: Query<&Kaart>,
    mut kleur: Query<&mut bevy::render::view::ColorGrading>,
    kaartsets: Query<&crate::kaart::Kaartset>,
) {
    for (id, laag, camera, kinderen, onscherp) in &mut lagen {
        let (mut heeft_actief, mut heeft_staat) = (false, false);
        for k in kinderen.into_iter().flatten() {
            if let Ok(k) = kaarten.get(*k)
                && k.sjabloon.achtergrond == Achtergrond::ZaalDonker
            {
                if k.fase != Fase::Eruit {
                    heeft_actief = true;
                }
                if k.fase == Fase::Staat {
                    heeft_staat = true;
                }
            }
        }
        // bij een wissel tussen twee van zulke Graphics blijft de Zaal onscherp
        let doel = if heeft_actief { 1.0 } else { 0.0 };
        // een Graphic die er al staat (het Voorbeeld, of het eindbeeld na het opstarten): meteen
        let meteen = laag.bron == Bron::Klaar || heeft_staat;
        let Some(mut nu) = onscherp else {
            commands.entity(id).insert(Onscherp(0.0));
            continue;
        };
        let vorig = nu.0;
        nu.0 = if meteen {
            doel
        } else {
            let stap = tijd.delta_secs() / ONSCHERP_S;
            if doel > nu.0 { (nu.0 + stap).min(doel) } else { (nu.0 - stap).max(doel) }
        };
        if nu.0 == vorig {
            continue;
        }
        if let Ok(mut k) = kleur.get_mut(camera.entity()) {
            *k = kleurcorrectie_achter_donker(zacht_uit(nu.0));
        }
        let onscherp = DepthOfField {
            mode: DepthOfFieldMode::Gaussian,
            focal_distance: 0.2,
            aperture_f_stops: 0.5,
            max_circle_of_confusion_diameter: ONSCHERP_PX * zacht_uit(nu.0),
            ..default()
        };
        // Zaal donker geldt voor de wereld die in beeld is: ook de Kaart van dit beeld wordt
        // onscherp (donker wordt hij al door het vlak van de achtergrond)
        for set in kaartsets.iter().filter(|s| s.bron == laag.bron) {
            let Ok(mut kaartcamera) = commands.get_entity(set.camera()) else { continue };
            if nu.0 > 0.0 {
                kaartcamera.insert(onscherp.clone());
            } else {
                kaartcamera.remove::<DepthOfField>();
            }
        }
        let Ok(mut camera) = commands.get_entity(camera.entity()) else { continue };
        if nu.0 > 0.0 {
            camera.insert((onscherp, crate::lens::ZaalOnscherp));
        } else {
            camera.remove::<(DepthOfField, crate::lens::ZaalOnscherp)>();
        }
    }
}

fn vertrek(kaart: &mut Kaart) {
    kaart.fase = Fase::Eruit;
    kaart.tijd = 0.0;
    kaart.rust = false;
}

/// Bouwt een Graphic op uit de Blokken van zijn Sjabloon.
#[allow(clippy::too_many_arguments)]
pub(crate) fn spawn_kaart(
    commands: &mut Commands,
    bestanden: &mut Bestanden,
    beelden: &Assets<Image>,
    laag: Entity,
    sjabloon: &Sjabloon,
    invulling: &Invulling,
    cijfers: &Cijfers,
    stijl: &Stijl,
    profiel: &gedeeld::zaalprofiel::Zaalprofiel,
    fase: Fase,
) -> Entity {
    let blokken = sjabloon.vul_in_voor(invulling, cijfers, stijl, profiel);
    let tijden = Tijden::new(&stijl.beweging, stijl.snelheid, sjabloon.snelheid);
    let animaties: Vec<_> = blokken.iter().map(|b| b.animatie).collect();
    let erin_klaar = tijden.erin_klaar(&animaties);
    let heeft_pasbreedte = blokken.iter().any(|b| matches!(b.inhoud, Inhoud::Vlak { om_tekst: Some(_), .. }));
    let kaart = commands
        .spawn((
            ChildOf(laag),
            Kaart {
                fase,
                tijd: 0.0,
                tijden,
                sjabloon: sjabloon.clone(),
                stijl: stijl.clone(),
                blokken: blokken.clone(),
                na_opbouw: 1.0,
                opbouw_gezien: false,
                kwam_erin: false,
                erin_klaar,
                heeft_pasbreedte,
                rust: false,
            },
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                ..default()
            },
        ))
        .id();
    let begin = if fase == Fase::Staat { 1.0 } else { 0.0 };
    for (i, b) in blokken.iter().enumerate() {
        bouw_blok(commands, bestanden, beelden, kaart, i, b, begin);
    }
    kaart
}

/// Bijwerken: elk Blok gaat vloeiend naar zijn nieuwe inhoud. Getallen tellen, de Zetelbalk
/// schuift, de rest vervaagt en komt terug met de nieuwe inhoud.
fn werk_bij(
    commands: &mut Commands,
    bestanden: &mut Bestanden,
    beelden: &Assets<Image>,
    kaart: &mut Kaart,
    kinderen: &Children,
    knopen: &Query<&BlokKnoop>,
    nieuwe: Vec<IngevuldBlok>,
) {
    let duur = kaart.tijden.bijwerken();
    for knoop in kinderen.iter() {
        let Ok(BlokKnoop { index }) = knopen.get(knoop) else {
            continue;
        };
        let (Some(oud), Some(nieuw)) = (kaart.blokken.get(*index), nieuwe.get(*index)) else {
            continue;
        };
        if oud == nieuw {
            continue;
        }
        match (&oud.inhoud, &nieuw.inhoud) {
            (
                Inhoud::Getal {
                    waarde: a,
                    letter: la,
                    grootte: ga,
                    meerderheid: was_meerderheid,
                    ..
                },
                Inhoud::Getal {
                    waarde: b,
                    letter: lb,
                    grootte: gb,
                    meerderheid,
                    ..
                },
            ) if a.getal().is_some()
                && b.getal().is_some()
                && (la, ga) == (lb, gb)
                && oud.kleur == nieuw.kleur =>
            {
                // haalt de coalitie net een meerderheid: na het tellen een puls
                let puls = (*meerderheid && !*was_meerderheid).then_some(duur);
                commands.queue(stel_teller_in(
                    knoop,
                    a.getal().unwrap_or(0),
                    b.clone(),
                    duur,
                    puls,
                ));
            }
            (Inhoud::Zetelbalk { delen: oude_delen, .. }, Inhoud::Zetelbalk { .. })
            | (Inhoud::Uitslaggrafiek { rijen: oude_delen, .. }, Inhoud::Uitslaggrafiek { .. }) => {
                herbouw(commands, knoop);
                bouw_inhoud(
                    commands,
                    bestanden,
                    beelden,
                    knoop,
                    nieuw,
                    1.0,
                    Some(Vorig { delen: oude_delen, duur }),
                );
                commands.entity(knoop).insert(Schuift { tijd: 0.0, duur });
            }
            _ => {
                commands.entity(knoop).insert(Wissel {
                    tijd: 0.0,
                    duur: duur * 0.6,
                    nieuw: Some(nieuw.clone()),
                });
            }
        }
    }
    kaart.blokken = nieuwe;
    kaart.rust = false;
}

/// De Zetelbalk schuift naar de nieuwe breedtes, en de rijen van een Uitslaggrafiek naar hun
/// nieuwe plek.
#[derive(Component)]
pub struct Schuift {
    tijd: f32,
    duur: f32,
}

/// Zet de teller in het Blok `knoop` op tellen van `van` naar het nieuwe getal.
fn stel_teller_in(
    knoop: Entity,
    van: i64,
    waarde: gedeeld::sjabloon::Getalwaarde,
    duur: f32,
    puls_na: Option<f32>,
) -> impl Command {
    move |world: &mut World| {
        let tellers: Vec<Entity> = world
            .query_filtered::<(Entity, &ChildOf), With<Teller>>()
            .iter(world)
            .filter(|(_, ouder)| {
                world
                    .get::<ChildOf>(ouder.parent())
                    .is_some_and(|o| o.parent() == knoop)
            })
            .map(|(e, _)| e)
            .collect();
        for t in tellers {
            if let Some(mut teller) = world.get_mut::<Teller>(t) {
                *teller = Teller {
                    waarde: waarde.clone(),
                    van,
                    bijwerken: Some((0.0, duur)),
                };
            }
            if let Some(na) = puls_na {
                world.entity_mut(t).insert(Puls { tijd: -na, duur: PULS * duur });
            }
        }
    }
}

/// Duur van de puls bij een meerderheid, als deel van de duur van Bijwerken (zie
/// [`Tijden::bijwerken`]): zo schaalt hij mee met de Beweging en de snelheid.
const PULS: f32 = 0.66;

/// De teller groeit even en komt terug als de coalitie een meerderheid haalt.
fn pulseer(mut commands: Commands, tijd: Res<Time>, mut tellers: Query<(Entity, &mut Puls, &mut UiTransform)>) {
    for (e, mut p, mut transform) in &mut tellers {
        p.tijd += tijd.delta_secs();
        let schaal = Vec2::splat(crate::animatie::puls(p.tijd, p.duur));
        if transform.scale != schaal {
            transform.scale = schaal;
        }
        if p.tijd >= p.duur {
            commands.entity(e).remove::<Puls>();
        }
    }
}

/// Haalt de inhoud van een Blok weg, zodat hij opnieuw gebouwd kan worden.
fn herbouw(commands: &mut Commands, knoop: Entity) {
    commands.queue(move |world: &mut World| {
        let binnen: Vec<Entity> = world
            .get::<Children>(knoop)
            .map(|c| {
                c.iter()
                    .filter(|k| world.get::<Binnen>(*k).is_some())
                    .collect()
            })
            .unwrap_or_default();
        for b in binnen {
            world.entity_mut(b).despawn();
        }
    });
}

/// Zet elk Blok in de stand van zijn animatie.
#[allow(clippy::type_complexity)]
fn animeer(
    mut commands: Commands,
    tijd: Res<Time>,
    schaal: Option<Res<UiScale>>,
    mut bestanden: ResMut<Bestanden>,
    beelden: Res<Assets<Image>>,
    mut kaarten: Query<(Entity, &mut Kaart, &Children, &ChildOf)>,
    lagen: Query<&Laag>,
    opbouw: Option<Res<Opbouwstand>>,
    mut knopen: Query<
        (
            &BlokKnoop,
            &mut Node,
            &mut UiTransform,
            Option<&mut Wissel>,
            Option<&Children>,
            Option<Ref<Pasbreedte>>,
        ),
        Without<Binnen>,
    >,
    mut binnen: Query<&mut Node, With<Binnen>>,
    kinderen: Query<&Children>,
    mut delen: Query<(
        &Deel,
        Option<&mut BackgroundColor>,
        Option<&mut TextColor>,
        Option<&mut ImageNode>,
    )>,
    mut tellers: Query<(&mut Teller, &mut Text)>,
    mut verlopen: Query<(&Verloopdeel, &mut BackgroundGradient)>,
    mut randen: Query<(&Randkleur, &mut BorderColor)>,
    mut platenvelden: Query<&mut crate::glasplaten::Platenveld>,
) {
    let dt = tijd.delta_secs();
    let schaal_veranderd = schaal.as_ref().is_some_and(|s| s.is_changed());
    let schaal = schaal.map_or(1.0, |s| s.0);
    let opbouw_bezig = opbouw.is_some_and(|o| o.bezig);
    for (kaart_id, mut kaart, blok_ids, laag) in &mut kaarten {
        kaart.tijd += dt;
        // In de Ether wachten de Partijlabels op het eind van een Opbouw in de Zaal.
        let ether = lagen.get(laag.parent()).is_ok_and(|l| l.bron == Bron::Ether);
        if ether && opbouw_bezig {
            kaart.opbouw_gezien = true;
        }
        let oude_na_opbouw = kaart.na_opbouw;
        kaart.na_opbouw = if ether && opbouw_bezig && kaart.fase != Fase::Eruit {
            0.0
        } else {
            (kaart.na_opbouw + dt / NA_OPBOUW_S).min(1.0)
        };
        if kaart.na_opbouw != oude_na_opbouw {
            kaart.rust = false;
        }
        let n = kaart.blokken.len();
        match kaart.fase {
            Fase::Wacht(duur) if kaart.tijd >= duur => {
                kaart.fase = Fase::Erin;
                kaart.tijd = 0.0;
                kaart.rust = false;
            }
            Fase::Erin => {
                if kaart.tijd >= kaart.erin_klaar {
                    kaart.fase = Fase::Staat;
                    kaart.kwam_erin = true;
                    kaart.rust = false;
                }
            }
            Fase::Eruit if kaart.tijd >= kaart.tijden.eruit_klaar(n) => {
                commands.entity(kaart_id).despawn();
                continue;
            }
            _ => {}
        }
        if kaart.fase == Fase::Staat && kaart.na_opbouw >= 1.0 && kaart.rust && !schaal_veranderd {
            let iets_actief = blok_ids.iter().any(|k| {
                knopen
                    .get(k)
                    .is_ok_and(|(_, _, _, w, _, p)| w.is_some() || p.is_some_and(|p| p.is_changed()))
            });
            if !iets_actief {
                continue;
            }
        }
        let mut had_wissel_of_pas = false;
        for knoop in blok_ids.iter() {
            let Ok((BlokKnoop { index }, mut node, mut vorm, wissel, knoop_kinderen, pas)) =
                knopen.get_mut(knoop)
            else {
                continue;
            };
            let Some(blok) = kaart.blokken.get(*index) else {
                continue;
            };
            if wissel.is_some() || pas.as_ref().is_some_and(|p| p.is_changed()) {
                had_wissel_of_pas = true;
            }
            let animatie = blok.animatie;
            let aard = Aard::van(&blok.inhoud);
            let p = blok.plek;
            let is_partijlabels = matches!(blok.inhoud, Inhoud::Partijlabels { .. });
            let t = match kaart.fase {
                Fase::Wacht(_) => kaart.tijden.erin(&animatie, aard, 0.0),
                Fase::Erin => kaart.tijden.erin(&animatie, aard, kaart.tijd),
                Fase::Staat => Toestand::VOL,
                Fase::Eruit => kaart.tijden.eruit(&animatie, aard, *index, n, kaart.tijd),
            };
            // Wissel bij Bijwerken: weg, nieuwe inhoud, terug.
            let mut wissel_dekking = 1.0;
            if let Some(mut w) = wissel {
                w.tijd += dt;
                let f = (w.tijd / w.duur).min(1.0);
                if f >= 0.5 {
                    if let Some(nieuw) = w.nieuw.take() {
                        herbouw(&mut commands, knoop);
                        bouw_inhoud(
                            &mut commands,
                            &mut bestanden,
                            &beelden,
                            knoop,
                            &nieuw,
                            0.0,
                            None,
                        );
                    }
                }
                wissel_dekking = (2.0 * f - 1.0).abs();
                if f >= 1.0 {
                    commands.entity(knoop).remove::<Wissel>();
                }
            }

            let b = pas.as_deref().map_or(p.breedte as f32, |p| p.0);
            let h = p.hoogte as f32;
            let schuif = op_hele_pixels(t.schuif, schaal);
            let doel_vorm = UiTransform {
                translation: Val2::px(schuif.x, schuif.y),
                scale: Vec2::splat(t.schaal),
                ..default()
            };
            if *vorm != doel_vorm {
                *vorm = doel_vorm;
            }
            let knip = t.breedte < 1.0 || t.hoogte < 1.0 || t.onthul > 0.0;
            // Openen vanuit lijn: nooit dunner dan de lijn.
            let zichtbaar = if t.hoogte < 1.0 {
                (h * t.hoogte).max(t.lijn.min(h))
            } else {
                h
            };
            let open = ((h - zichtbaar) / 2.0).round();
            let breedte = Val::Px((b * t.breedte).round());
            let hoogte = Val::Px(zichtbaar.round());
            let top = Val::Px(p.y as f32 + open);
            let overflow = if knip {
                Overflow::clip()
            } else {
                Overflow::visible()
            };
            if node.width != breedte
                || node.height != hoogte
                || node.top != top
                || node.overflow != overflow
            {
                node.width = breedte;
                node.height = hoogte;
                node.top = top;
                node.overflow = overflow;
            }
            let na_opbouw = if is_partijlabels { kaart.na_opbouw } else { 1.0 };
            let dekking = t.dekking * wissel_dekking * na_opbouw;
            for k in knoop_kinderen.into_iter().flatten() {
                if let Ok(mut bn) = binnen.get_mut(*k) {
                    let top = Val::Px(-open + (t.onthul * h).round());
                    if bn.top != top {
                        bn.top = top;
                    }
                }
                for d in std::iter::once(*k).chain(kinderen.iter_descendants(*k)) {
                    if let Ok((v, mut g)) = verlopen.get_mut(d) {
                        g.set_if_neq(v.bij(dekking));
                    }
                    if let Ok(mut veld) = platenvelden.get_mut(d) {
                        veld.zichtbaar = dekking;
                        veld.weg = kaart.fase == Fase::Eruit;
                    }
                    if let Ok((r, mut rand)) = randen.get_mut(d) {
                        rand.set_if_neq(BorderColor::all(r.0.with_alpha(r.0.alpha() * dekking)));
                    }
                    if let Ok((deel, achtergrond, tekst, beeld)) = delen.get_mut(d) {
                        let c = deel.kleur.with_alpha(deel.kleur.alpha() * dekking);
                        // Een tekst of beeld heeft ook een achtergrond; die blijft leeg.
                        match (tekst, beeld, achtergrond) {
                            (Some(mut tk), _, _) => {
                                tk.set_if_neq(TextColor(c));
                            }
                            (None, Some(mut bl), _) => {
                                if bl.color != c {
                                    bl.color = c;
                                }
                            }
                            (None, None, Some(mut a)) => {
                                a.set_if_neq(BackgroundColor(c));
                            }
                            (None, None, None) => {}
                        }
                    }
                    // Optellen: het getal loopt mee met de animatie erin.
                    if let Ok((teller, mut tekst)) = tellers.get_mut(d) {
                        if teller.bijwerken.is_none() {
                            if let Some(doel) = teller.waarde.getal() {
                                let nu = if animatie.erin == gedeeld::sjabloon::Erin::Optellen
                                    && t.teller < 1.0
                                {
                                    (doel as f32 * t.teller).round() as i64
                                } else {
                                    doel
                                };
                                let s = teller.waarde.tekst_bij(nu);
                                if tekst.0 != s {
                                    tekst.0 = s;
                                }
                            }
                        }
                    }
                }
            }
        }
        if kaart.fase == Fase::Staat && kaart.na_opbouw >= 1.0 && !had_wissel_of_pas {
            kaart.rust = true;
        }
    }
}

/// Het grote label van de Opbouw: in de Ether alleen het label van de Partij met de kleur die in
/// de Zaal oplicht. Het schuift kort omhoog als het komt. In het Voorbeeld en na de Opbouw is het
/// weg.
fn toon_opbouwlabel(
    opbouw: Option<Res<Opbouwstand>>,
    mut labels: Query<(Entity, &Opbouwkaart, &mut Visibility, &mut UiTransform)>,
    nieuw: Query<(), Added<Opbouwkaart>>,
    ouders: Query<&ChildOf>,
    lagen: Query<&Laag>,
) {
    if labels.is_empty() || (opbouw.as_ref().is_none_or(|o| !o.is_changed()) && nieuw.is_empty()) {
        return;
    }
    let stap = opbouw.and_then(|o| o.stap.filter(|_| o.bezig));
    for (e, kaart, mut zicht, mut vorm) in &mut labels {
        let ether = || ouders.iter_ancestors(e).any(|a| lagen.get(a).is_ok_and(|l| l.bron == Bron::Ether));
        let t = stap.filter(|(k, _)| *k == kaart.kleur && ether()).map(|(_, t)| t);
        zicht.set_if_neq(if t.is_some() { Visibility::Inherited } else { Visibility::Hidden });
        if let Some(t) = t {
            let f = zacht_uit((t / OPBOUWLABEL_S).min(1.0));
            let doel = UiTransform {
                translation: Val2::px(0.0, (24.0 * (1.0 - f)).round()),
                scale: Vec2::splat(0.94 + 0.06 * f),
                ..default()
            };
            vorm.set_if_neq(doel);
        }
    }
}

/// Hoe de Zetelstrook erbij staat.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Strookmodus {
    /// In de Ether, vlak voor de Opbouw in de Zaal begint: alles nog leeg.
    Wacht,
    /// Loopt mee met de Opbouw, zoveel seconden na zijn begin.
    Mee(f32),
    /// Alles staat er (het Voorbeeld, of na de Opbouw).
    Vol,
}

/// Hoeveel Zetels van stap `k` (met `n` Zetels) op `t` seconden hun kleur hebben: een vakje telt
/// vanaf de helft van zijn vullen.
fn geteld(o: &crate::kleurgolf::Opbouw, k: usize, n: u16, t: f32) -> u16 {
    let laatste = f32::from(n.max(2) - 1);
    (0..n).filter(|j| o.vak(k, f32::from(*j) / laatste, t) >= 0.5).count() as u16
}

/// Laat de Zetelstrook meelopen met de Opbouw in de Zaal: elk vakje vult op het moment dat zijn
/// Stoel zijn kleur krijgt, het label boven de strook rijdt mee naar de Partij die aan de beurt
/// is, en het scorebord komt per Partij van links naar rechts in beeld met een getal dat meetelt.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn volg_opbouw(
    tijd: Res<Time>,
    opbouw: Option<Res<Opbouwstand>>,
    ouders: Query<&ChildOf>,
    kaarten: Query<&Kaart>,
    lagen: Query<&Laag>,
    mut vakken: Query<(Entity, &Strookvak, &mut Node), (Without<Scorevak>, Without<Ruiter>)>,
    mut scores: Query<(Entity, &Scorevak, &mut Node), (Without<Strookvak>, Without<Ruiter>)>,
    mut ruiters: Query<
        (Entity, &mut Ruiter, &mut Node, &mut UiTransform, &ComputedNode),
        (Without<Strookvak>, Without<Scorevak>),
    >,
    mut teksten: Query<&mut Text>,
    mut delen: Query<&mut Deel>,
) {
    if vakken.is_empty() && scores.is_empty() && ruiters.is_empty() {
        return;
    }
    let dt = tijd.delta_secs();
    let stand = opbouw.as_deref().filter(|o| o.bezig);
    let modus = |e: Entity| -> Strookmodus {
        let Some(kaart) = ouders.iter_ancestors(e).find_map(|a| kaarten.get(a).ok()) else {
            return Strookmodus::Vol;
        };
        let ether = ouders.iter_ancestors(e).any(|a| lagen.get(a).is_ok_and(|l| l.bron == Bron::Ether));
        if !ether {
            return Strookmodus::Vol;
        }
        if let Some(o) = stand {
            return Strookmodus::Mee(o.tijd);
        }
        let jong = matches!(kaart.fase, Fase::Wacht(_)) || (kaart.fase == Fase::Erin && kaart.tijd < 1.5);
        if jong && !kaart.opbouw_gezien { Strookmodus::Wacht } else { Strookmodus::Vol }
    };
    let mut onthouden: Vec<(Entity, Strookmodus)> = Vec::new();
    let mut modus_van = |e: Entity| -> Strookmodus {
        let kaart = ouders.iter_ancestors(e).find(|a| kaarten.contains(*a));
        if let Some(m) = onthouden.iter().find(|(k, _)| Some(*k) == kaart).map(|(_, m)| *m) {
            return m;
        }
        let m = modus(e);
        if let Some(k) = kaart {
            onthouden.push((k, m));
        }
        m
    };
    for (e, vak, mut node) in &mut vakken {
        let f = match modus_van(e) {
            Strookmodus::Wacht => 0.0,
            Strookmodus::Vol => 1.0,
            Strookmodus::Mee(t) => stand
                .map(|o| o.opbouw.vak_in_strook(vak.rang, vak.kleur, vak.plek, t))
                .unwrap_or(1.0),
        };
        let h = Val::Percent((f * 100.0).round());
        if node.height != h {
            node.height = h;
        }
    }
    for (e, score, mut node) in &mut scores {
        let (zicht, n) = match modus_van(e) {
            Strookmodus::Wacht => (0.0, 0),
            Strookmodus::Vol => (1.0, score.zetels),
            Strookmodus::Mee(t) => match stand.and_then(|o| o.opbouw.stap_van_kleur(score.kleur).map(|k| (o, k))) {
                Some((o, k)) => (zacht_uit((t - o.opbouw.begin(k)) / 0.6), geteld(&o.opbouw, k, score.zetels, t)),
                None => (1.0, score.zetels),
            },
        };
        let w = Val::Px((score.breedte * zicht).round());
        if node.width != w {
            node.width = w;
        }
        if let Some(mut tekst) = score.getal.and_then(|g| teksten.get_mut(g).ok()) {
            let s = n.to_string();
            if tekst.0 != s {
                tekst.0 = s;
            }
        }
    }
    for (e, mut r, mut node, mut vorm, maat) in &mut ruiters {
        let beurt = match modus_van(e) {
            Strookmodus::Mee(_) => stand.and_then(|o| {
                let (kleur, _) = o.stap?;
                // het label noemt meteen al haar Zetels; het scorebord telt mee
                let p = r.partijen.iter().position(|p| p.kleur == kleur)?;
                Some((p, r.partijen[p].zetels))
            }),
            _ => None,
        };
        let doel = if beurt.is_some() { 1.0 } else { 0.0 };
        r.zicht = if doel > r.zicht { (r.zicht + dt / 0.35).min(1.0) } else { (r.zicht - dt / 0.4).max(0.0) };
        if let Some((p, n)) = beurt {
            let partij = r.partijen[p].clone();
            let x = match r.x {
                Some(x) if r.zicht > 0.0 => x + (partij.midden - x) * (1.0 - (-dt * 7.0).exp()),
                _ => partij.midden,
            };
            r.x = Some(x);
            if let Ok(mut t) = teksten.get_mut(r.naam) {
                let s = partij.kort.clone().unwrap_or_default();
                if t.0 != s {
                    t.0 = s;
                }
            }
            if let Ok(mut t) = teksten.get_mut(r.getal) {
                let s = if partij.toon_zetels { n.to_string() } else { String::new() };
                if t.0 != s {
                    t.0 = s;
                }
            }
            if let Ok(mut d) = delen.get_mut(r.kleurstreep) {
                let c = crate::blokken::kleur(partij.kleur);
                if d.kleur != c {
                    d.kleur = c;
                }
            }
        }
        let w = maat.size().x * maat.inverse_scale_factor();
        let links = Val::Px((r.x.unwrap_or(0.0) - w / 2.0).clamp(0.0, (r.breedte - w).max(0.0)).round());
        if node.left != links {
            node.left = links;
        }
        let y = ((crate::blokken::RUITER_HOOG + crate::blokken::RUITER_PUNT) * (1.0 - zacht_uit(r.zicht))).round();
        vorm.set_if_neq(UiTransform::from_translation(Val2::px(0.0, y)));
    }
}

/// Laat de kolommen van de Kolommengrafiek groeien, met hun getal dat meetelt, op de tijd van hun
/// Graphic: niet terwijl de Graphic nog wacht tot de vorige weg is.
fn groei(
    ouders: Query<&ChildOf>,
    kaarten: Query<&Kaart>,
    mut kolommen: Query<(Entity, &mut Groei, &mut Node)>,
    mut teksten: Query<&mut Text>,
) {
    for (e, mut g, mut node) in &mut kolommen {
        if g.klaar {
            continue;
        }
        // buiten een Graphic, zoals op de ledwand, staan de kolommen er meteen
        let kaart = ouders.iter_ancestors(e).find_map(|a| kaarten.get(a).ok());
        let t = kaart.map_or(f32::MAX, |kaart| match kaart.fase {
            Fase::Wacht(_) => 0.0,
            // in Staat loopt de tijd van Erin door: de kolommen groeien langer dan de Blokken
            Fase::Erin => kaart.tijd / kaart.tijden.rek,
            Fase::Staat if kaart.kwam_erin => kaart.tijd / kaart.tijden.rek,
            Fase::Staat | Fase::Eruit => f32::MAX,
        });
        let f = zacht_uit(((t - g.start) / g.duur).clamp(0.0, 1.0));
        let h = Val::Px((g.doel * f).round());
        if node.height != h {
            node.height = h;
        }
        if let Some(mut tekst) = g.getal.and_then(|n| teksten.get_mut(n).ok()) {
            let s = ((f32::from(g.zetels) * f).round() as u16).to_string();
            if tekst.0 != s {
                tekst.0 = s;
            }
        }
        if f >= 1.0 && kaart.is_none_or(|k| k.fase == Fase::Staat) {
            g.klaar = true;
        }
    }
}

/// Bijwerken van getallen en de Zetelbalk.
fn tel_en_schuif(
    mut commands: Commands,
    tijd: Res<Time>,
    mut tellers: Query<(&mut Teller, &mut Text)>,
    mut schuivers: Query<(Entity, &mut Schuift)>,
    kinderen: Query<&Children>,
    mut segmenten: Query<(&Segment, &mut Node), Without<Rijplek>>,
    mut rijen: Query<(&Rijplek, &mut Node), Without<Segment>>,
) {
    let dt = tijd.delta_secs();
    for (mut teller, mut tekst) in &mut tellers {
        let Some((t, duur)) = teller.bijwerken else {
            continue;
        };
        let t = (t + dt).min(duur);
        let doel = teller.waarde.getal().unwrap_or(0);
        let nu = teller.van + ((doel - teller.van) as f32 * zacht_uit(t / duur)).round() as i64;
        let s = teller.waarde.tekst_bij(nu);
        if tekst.0 != s {
            tekst.0 = s;
        }
        teller.bijwerken = if t >= duur { None } else { Some((t, duur)) };
    }
    for (knoop, mut s) in &mut schuivers {
        s.tijd += dt;
        let f = zacht_uit(s.tijd / s.duur);
        for d in kinderen.iter_descendants(knoop) {
            if let Ok((seg, mut node)) = segmenten.get_mut(d) {
                let w = Val::Percent((seg.van + (seg.naar - seg.van) * f) * 100.0);
                if node.width != w {
                    node.width = w;
                }
            }
            // een rij die van plek wisselt, schuift erheen
            if let Ok((rij, mut node)) = rijen.get_mut(d) {
                let top = Val::Px((rij.van + (rij.naar - rij.van) * f).round());
                if node.top != top {
                    node.top = top;
                }
            }
        }
        if s.tijd >= s.duur {
            commands.entity(knoop).remove::<Schuift>();
        }
    }
}

/// Een tekst die op één regel moet blijven, krijgt een kleinere letter tot hij past.
fn krimp_teksten(mut teksten: Query<(&Krimp, &ComputedNode, &mut TextFont), Or<(Changed<ComputedNode>, Added<Krimp>)>>) {
    for (k, node, mut font) in &mut teksten {
        let bevy::text::FontSize::Px(nu) = font.font_size else {
            continue;
        };
        let breed = node.size.x * node.inverse_scale_factor;
        let nieuw = krimp(k.grootte, nu, breed, k.breedte);
        if (nieuw - nu).abs() >= 1.0 {
            font.font_size = bevy::text::FontSize::Px(nieuw);
        }
    }
}

/// Een label onder een Zetelbalk is alleen te zien als het in zijn deel past, met wat ruimte
/// tot het label van het volgende deel.
fn verberg_wat_niet_past(mut labels: Query<(&PastIn, &ComputedNode, &mut Visibility), Or<(Changed<ComputedNode>, Added<PastIn>)>>) {
    const RUIMTE: f32 = 10.0;
    for (past, node, mut zicht) in &mut labels {
        let breed = node.size.x * node.inverse_scale_factor;
        // nog niet gemeten (het eerste beeld na Bijwerken): nog niet tonen, anders flitst hij
        let nieuw = if breed > 0.0 && breed + RUIMTE <= past.0 { Visibility::Inherited } else { Visibility::Hidden };
        zicht.set_if_neq(nieuw);
    }
}

/// Een Vlak om Tekst wordt zo breed als de teksten erin, en schuift vloeiend mee als die
/// veranderen (Bijwerken).
fn pas_om_tekst(
    tijd: Res<Time>,
    kaarten: Query<(&Kaart, &Children)>,
    mut knopen: Query<(&BlokKnoop, Option<&mut Pasbreedte>, &Children)>,
    mut binnen: Query<&mut Node, With<Binnen>>,
    kinderen: Query<&Children>,
    teksten: Query<&ComputedNode, With<Text>>,
) {
    let stap = (tijd.delta_secs() * 14.0).min(1.0);
    for (kaart, ids) in &kaarten {
        if !kaart.heeft_pasbreedte {
            continue;
        }
        // De breedte van de tekst van elk Blok, op plaats in het Sjabloon.
        let mut breedtes = vec![None; kaart.blokken.len()];
        for knoop in ids.iter() {
            let Ok((BlokKnoop { index }, _, kids)) = knopen.get(knoop) else {
                continue;
            };
            let b = kids
                .iter()
                .flat_map(|k| std::iter::once(k).chain(kinderen.iter_descendants(k)))
                .find_map(|d| teksten.get(d).ok())
                .map(|n| n.size.x * n.inverse_scale_factor);
            if let Some(slot) = breedtes.get_mut(*index) {
                *slot = b;
            }
        }
        for knoop in ids.iter() {
            let Ok((BlokKnoop { index }, Some(mut pas), kids)) = knopen.get_mut(knoop) else {
                continue;
            };
            let Some(IngevuldBlok {
                plek,
                inhoud: Inhoud::Vlak {
                    om_tekst: Some(om), ..
                },
                ..
            }) = kaart.blokken.get(*index)
            else {
                continue;
            };
            let teksten: Vec<_> = om
                .blokken
                .iter()
                .filter_map(|&n| {
                    let blok = kaart.blokken.get(usize::from(n))?;
                    let Inhoud::Tekst { uitlijning, .. } = &blok.inhoud else {
                        return None;
                    };
                    Some((blok.plek, *uitlijning, breedtes[usize::from(n)]?))
                })
                .collect();
            if teksten.iter().all(|(_, _, b)| *b <= 0.0) {
                continue;
            }
            let doel = om.breedte(*plek, teksten).round();
            // De eerste keer meteen; daarna (Bijwerken) vloeiend.
            let nu = if pas.0 <= 0.0 {
                doel
            } else {
                let v = pas.0 + (doel - pas.0) * stap;
                if (v - doel).abs() < 0.5 { doel } else { v }
            };
            if pas.0 != nu {
                pas.0 = nu;
            }
            for k in kids.iter() {
                if let Ok(mut n) = binnen.get_mut(k) {
                    let w = Val::Px(nu.round());
                    if n.width != w {
                        n.width = w;
                    }
                }
            }
        }
    }
}

/// Een lettertype dat later binnenkomt, vervangt het ingebouwde.
fn zet_letters(
    bestanden: Res<Bestanden>,
    mut alle: Query<(Ref<Letter>, &mut TextFont)>,
) {
    let nieuw_bestand = bestanden.is_changed();
    for (letter, mut font) in &mut alle {
        if !nieuw_bestand && !letter.is_changed() {
            continue;
        }
        if let Some(h) = bestanden.letter(&letter.0) {
            let bron = bevy::text::FontSource::Handle(h);
            if font.font != bron {
                font.font = bron;
            }
        }
    }
}

/// Een logo of foto dat later binnenkomt: het Blok wordt opnieuw gebouwd, met het beeld.
fn wacht_op_beelden(
    mut commands: Commands,
    mut bestanden: ResMut<Bestanden>,
    beelden: Res<Assets<Image>>,
    wachtend: Query<(Entity, &WachtOpBeeld, &BlokKnoop, &ChildOf)>,
    mut kaarten: Query<&mut Kaart>,
) {
    for (knoop, wacht, BlokKnoop { index }, ouder) in &wachtend {
        if bestanden.beeld(&wacht.0).is_none() {
            continue;
        }
        let Ok(mut kaart) = kaarten.get_mut(ouder.parent()) else {
            continue;
        };
        if *index >= kaart.blokken.len() {
            continue;
        }
        kaart.rust = false;
        let dekking = if kaart.fase == Fase::Staat { 1.0 } else { 0.0 };
        let blok = &kaart.blokken[*index];
        commands.entity(knoop).remove::<WachtOpBeeld>();
        herbouw(&mut commands, knoop);
        bouw_inhoud(
            &mut commands,
            &mut bestanden,
            &beelden,
            knoop,
            blok,
            dekking,
            None,
        );
    }
}

/// De Graphic-laag zonder GPU: alleen de logica die kiest tussen eindbeeld en animatie.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::bestanden::BestandenPlugin;
    use gedeeld::{GenummerdeStand, Graphic, GraphicInBeeld};

    fn app(kopie: &std::path::Path) -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .init_asset::<Font>()
            .init_resource::<Standen>()
            .add_plugins((BestandenPlugin { kopie: kopie.to_owned(), bron: None }, GraphicPlugin));
        app.world_mut().spawn(Bron::Ether);
        app.update();
        app
    }

    /// Een Titelkaart in de Ether (voorbeeldgegevens), getoond bij volgnummer `toon`.
    fn in_de_ether(volgnummer: u64, toon: u64, kop: &str) -> GenummerdeStand {
        GenummerdeStand {
            volgnummer,
            stand: Stand {
                ether: Some(GraphicInBeeld {
                    id: toon,
                    versie: toon,
                    graphic: Graphic::Titelkaart { kop: kop.into(), regel: "Voorbeeldgegevens".into() },
                    standpunt: None,
                    getoond: toon,
                    sinds_ms: 0,
                    getoond_door: "Proef".into(),
                    stijl: Stijl::default(),
                    sjabloon: None,
                }),
                ..Default::default()
            },
        }
    }

    /// Zoals de volging een Stand binnenkrijgt.
    fn ontvang(app: &mut App, s: GenummerdeStand) {
        let mut standen = app.world_mut().resource_mut::<Standen>();
        let vorige = standen.huidig.replace(s);
        standen.vorige = vorige;
        app.update();
        app.update();
    }

    fn kaarten(app: &mut App) -> Vec<(Entity, Fase)> {
        let world = app.world_mut();
        world.query::<(Entity, &Kaart)>().iter(world).map(|(e, k)| (e, k.fase)).collect()
    }

    #[test]
    fn een_renderer_die_halverwege_start_toont_meteen_het_eindbeeld_en_houdt_het_bij_herverbinden() {
        let kopie = tempfile::tempdir().unwrap();
        let mut app = app(kopie.path());

        // Opgestart terwijl er al een Graphic in de Ether staat: meteen het eindbeeld.
        ontvang(&mut app, in_de_ether(7, 5, "Al in beeld"));
        let eerst = kaarten(&mut app);
        assert_eq!(eerst.len(), 1);
        assert_eq!(eerst[0].1, Fase::Staat);

        // De server viel weg en kwam terug: dezelfde Stand nog eens verandert niets in beeld.
        ontvang(&mut app, in_de_ether(7, 5, "Al in beeld"));
        assert_eq!(kaarten(&mut app), eerst);

        // Een nieuwe Toon daarna animeert wel: de oude gaat eruit, de nieuwe wacht en komt erin.
        ontvang(&mut app, in_de_ether(8, 8, "Nieuw"));
        let mut fasen: Vec<Fase> = kaarten(&mut app).into_iter().map(|(_, f)| f).collect();
        fasen.sort_by_key(|f| format!("{f:?}"));
        assert!(fasen.contains(&Fase::Eruit), "{fasen:?}");
        assert!(!fasen.contains(&Fase::Staat), "{fasen:?}");
    }

    fn stijlen(app: &mut App) -> Vec<Stijl> {
        let world = app.world_mut();
        world.query::<&Kaart>().iter(world).map(|k| k.stijl.clone()).collect()
    }

    /// Een Renderer die halverwege start (zoals de Reserve), na een nieuwe Stijl: de Graphic in
    /// de Ether staat er in haar eigen vorm, niet in de nieuwe Stijl van de Stand.
    #[test]
    fn de_graphic_in_de_ether_houdt_haar_eigen_stijl_ook_na_een_herstart() {
        let kopie = tempfile::tempdir().unwrap();
        let mut app = app(kopie.path());
        let mut nieuw = Stijl::default();
        nieuw.kleuren.hoofd = "#ffd400".parse().unwrap(); // voorbeeldkleur
        let mut s = in_de_ether(9, 5, "Oude vorm");
        s.stand.stijl = nieuw.clone();
        ontvang(&mut app, s.clone());
        assert_eq!(stijlen(&mut app), [Stijl::default()]);

        // Bijwerken van dezelfde Toon houdt de vorm; een nieuwe Toon neemt de nieuwe vorm.
        let e = s.stand.ether.as_mut().unwrap();
        e.versie = 10;
        e.graphic = Graphic::Titelkaart { kop: "Oude vorm, bijgewerkt".into(), regel: "Voorbeeldgegevens".into() };
        s.volgnummer = 10;
        ontvang(&mut app, s.clone());
        assert_eq!(stijlen(&mut app), [Stijl::default()]);

        let e = s.stand.ether.as_mut().unwrap();
        (e.getoond, e.stijl) = (11, nieuw.clone());
        s.volgnummer = 11;
        ontvang(&mut app, s);
        assert!(stijlen(&mut app).contains(&nieuw));
    }

    /// Een eigen Sjabloon (voorbeeldgegevens): een kop uit een invulveld op de Zaal, donker en
    /// onscherp.
    fn eigen_sjabloon(kop_grootte: u16) -> Sjabloon {
        use gedeeld::sjabloon::{self as sj, Blok, Kleurkeuze, Stijlkleur, Stijlletter, Stoelen, Tekstbron};
        Sjabloon {
            id: "eigen-proef".into(),
            naam: "Proef".into(),
            groep: "Eigen".into(),
            snelheid: 100,
            blokken: vec![Blok {
                plek: sj::plek(140, 790, 1000, 100),
                soort: sj::tekst(Tekstbron::Veld("kop".into()), Stijlletter::Kop, kop_grootte),
                kleur: Kleurkeuze::Stijl(Stijlkleur::Hoofd),
                animatie: sj::animatie(sj::Erin::Vervagen, sj::Eruit::Vervagen, 0),
            }],
            achtergrond: Achtergrond::ZaalDonker,
            stoelen: Stoelen::Houden,
            standpunt: None,
            kleurovergang: None,
        }
    }

    /// De Graphic in de Ether tekent de kopie van haar Sjabloon, ook als de omroep het Sjabloon
    /// daarna bewerkte; het Voorbeeld tekent het bewerkte. Beide met de achtergrond als eerste
    /// Blok, en achter Zaal donker is de Zaal onscherp.
    #[test]
    fn de_ether_tekent_haar_kopie_van_het_sjabloon_en_het_voorbeeld_het_nieuwste() {
        let kopie = tempfile::tempdir().unwrap();
        let mut app = app(kopie.path());
        let voorbeeld = app.world_mut().spawn(Bron::Klaar).id();
        app.update();
        let graphic = Graphic::Eigen {
            id: "eigen-proef".into(),
            velden: [("kop".into(), "Voorbeeldgegevens".into())].into(),
            set: None,
            partij: None,
            cijfers: None,
        };
        let mut s = in_de_ether(3, 2, "");
        let e = s.stand.ether.as_mut().unwrap();
        e.graphic = graphic.clone();
        e.sjabloon = Some(eigen_sjabloon(80));
        s.stand.sjablonen.push(gedeeld::sjabloon::BewerktSjabloon { sjabloon: eigen_sjabloon(60), standaard: None });
        s.stand.klaar = Some(gedeeld::KlaargezetteGraphic {
            id: 2,
            versie: 3,
            graphic,
            standpunt: None,
            standpunt_van_sjabloon: None,
            klaargezet_door: "Proef".into(),
            gewijzigd_door: "Vormgeving".into(),
        });
        ontvang(&mut app, s);

        let world = app.world_mut();
        let mut grootten: Vec<(Bron, u16, Inhoud)> = world
            .query::<(&Kaart, &ChildOf)>()
            .iter(world)
            .map(|(k, ouder)| {
                let bron = world.get::<Laag>(ouder.parent()).unwrap().bron;
                let Inhoud::Tekst { grootte, .. } = &k.blokken[1].inhoud else { panic!("{:?}", k.blokken[1]) };
                (bron, *grootte, k.blokken[0].inhoud.clone())
            })
            .collect();
        grootten.sort_by_key(|(b, ..)| *b == Bron::Klaar);
        assert_eq!(grootten.iter().map(|(b, g, _)| (*b, *g)).collect::<Vec<_>>(), [(Bron::Ether, 80), (Bron::Klaar, 60)]);
        assert!(matches!(grootten[0].2, Inhoud::Vlak { dekking: gedeeld::sjabloon::DONKER, .. }), "{:?}", grootten[0].2);
        app.update();
        assert!(app.world().get::<DepthOfField>(voorbeeld).is_some(), "het Voorbeeld is meteen onscherp");
    }

    #[test]
    fn achter_zaal_donker_verliest_de_zaal_zijn_kleur_en_wordt_donkerder() {
        let gewoon = crate::beeld::BEELD.kleurcorrectie();
        let scherp = kleurcorrectie_achter_donker(0.0);
        assert_eq!((scherp.global.post_saturation, scherp.global.exposure), (gewoon.global.post_saturation, gewoon.global.exposure));
        let donker = kleurcorrectie_achter_donker(1.0);
        assert!(donker.global.post_saturation <= 0.15, "bijna grijs: {}", donker.global.post_saturation);
        assert!(donker.global.exposure <= -1.0, "donkerder: {}", donker.global.exposure);
        assert_eq!(donker.midtones.saturation, gewoon.midtones.saturation, "de rest van de correctie blijft");
    }
}


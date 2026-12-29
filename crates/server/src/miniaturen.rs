//! Miniaturen: de kleine, echte beelden achter de keuzes op het dashboard ([`gedeeld::miniatuur`]).
//!
//! Elke Werkplek meldt van welke keuzes ze een beeld toont. De server rekent bij elke nieuwe Stand uit welke Miniatuur
//! daarbij hoort en vraagt de Renderer met rol Voorbeeld om wat er nog niet is. Wat binnenkomt staat in de map
//! `miniaturen` onder zijn sleutel. Zonder zo'n Renderer blijven de beelden van eerder werken zolang ze kloppen.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use gedeeld::GenummerdeStand;
use gedeeld::miniatuur::{self, MAX_BYTES, MAX_WENSEN, Miniatuurstatus, Miniatuurvraag, Miniatuurwens};
use tokio::sync::watch;

use crate::{Gedeeld, kamerleden, nu_ms};

/// Zo lang wacht de server na een verandering: cijfers komen vaak met meer tegelijk binnen.
const EVEN: Duration = Duration::from_millis(80);
/// Zoveel Miniaturen blijven bewaard. Wat nu op een dashboard staat, blijft altijd.
const BEWAARD: usize = 800;

pub(crate) struct Miniaturen {
    map: PathBuf,
    /// Per verbinding van een Werkplek.
    wensen: watch::Sender<BTreeMap<u64, Vec<Miniatuurwens>>>,
    pub(crate) overzicht: watch::Sender<Arc<Overzicht>>,
    er_zijn: Mutex<BTreeSet<String>>,
    /// Telt wat er binnenkomt.
    binnen: watch::Sender<u64>,
}

#[derive(Debug, Default, PartialEq)]
pub(crate) struct Overzicht {
    werkplekken: BTreeMap<u64, Vec<Miniatuurstatus>>,
    pub(crate) vragen: Vec<Miniatuurvraag>,
}

impl Overzicht {
    pub(crate) fn van(&self, verbinding: u64) -> &[Miniatuurstatus] {
        self.werkplekken.get(&verbinding).map_or(&[], Vec::as_slice)
    }
}

/// Vergeet de wensen van een Werkplek als haar verbinding dichtgaat.
pub(crate) struct Kijker {
    g: Arc<Gedeeld>,
    verbinding: u64,
}

impl Kijker {
    pub(crate) fn nieuw(g: Arc<Gedeeld>, verbinding: u64) -> Self {
        Self { g, verbinding }
    }

    pub(crate) fn wens(&self, mut wensen: Vec<Miniatuurwens>) {
        wensen.truncate(MAX_WENSEN);
        self.g.miniaturen.wensen.send_if_modified(|w| w.insert(self.verbinding, wensen.clone()).as_ref() != Some(&wensen));
    }

    pub(crate) fn beelden(&self) -> Vec<Miniatuurstatus> {
        self.g.miniaturen.overzicht.borrow().van(self.verbinding).to_vec()
    }
}

impl Drop for Kijker {
    fn drop(&mut self) {
        self.g.miniaturen.wensen.send_if_modified(|w| w.remove(&self.verbinding).is_some());
    }
}

impl Miniaturen {
    pub(crate) fn open(map: PathBuf) -> Self {
        let er_zijn = bestanden(&map).into_iter().map(|(_, sleutel)| sleutel).collect();
        Self {
            map,
            wensen: watch::channel(BTreeMap::new()).0,
            overzicht: watch::channel(Arc::default()).0,
            er_zijn: Mutex::new(er_zijn),
            binnen: watch::channel(0).0,
        }
    }

    fn pad(&self, sleutel: &str) -> PathBuf {
        self.map.join(format!("{sleutel}.jpg"))
    }

    /// Bewaart een Miniatuur van de Renderer: een byte, de sleutel en een JPEG.
    pub(crate) fn neem(g: &Arc<Gedeeld>, bericht: Bytes) -> Result<(), String> {
        let sleutel = bericht.get(1..17).and_then(|s| std::str::from_utf8(s).ok()).filter(|s| miniatuur::geldige_sleutel(s));
        let sleutel = sleutel.ok_or("Miniatuur zonder geldige sleutel")?.to_owned();
        let jpeg = bericht.slice(17..);
        if !jpeg.starts_with(&[0xff, 0xd8]) || jpeg.len() > MAX_BYTES {
            return Err("een Miniatuur is een JPEG, en niet te groot".into());
        }
        let g = g.clone();
        tokio::spawn(async move {
            let m = &g.miniaturen;
            let bewaard = async {
                tokio::fs::create_dir_all(&m.map).await?;
                kamerleden::schrijf_veilig(&m.pad(&sleutel), &jpeg).await
            };
            if let Err(e) = bewaard.await {
                tracing::error!("Miniatuur {sleutel} niet bewaard: {e:#}");
                return;
            }
            let aantal = {
                let mut er_zijn = m.er_zijn.lock().expect("miniaturen");
                er_zijn.insert(sleutel);
                er_zijn.len()
            };
            m.binnen.send_modify(|n| *n += 1);
            if aantal > BEWAARD + BEWAARD / 8 {
                m.ruim_op();
            }
        });
        Ok(())
    }

    /// Haalt de oudste weg, behalve wat nu op een dashboard staat.
    fn ruim_op(&self) {
        let overzicht = self.overzicht.borrow().clone();
        let nodig: BTreeSet<&str> = overzicht.werkplekken.values().flatten().map(|b| b.sleutel.as_str()).collect();
        let mut alle = bestanden(&self.map);
        alle.sort();
        let teveel = alle.len().saturating_sub(BEWAARD);
        for (_, sleutel) in alle.iter().filter(|(_, s)| !nodig.contains(s.as_str())).take(teveel) {
            self.er_zijn.lock().expect("miniaturen").remove(sleutel);
            let _ = std::fs::remove_file(self.pad(sleutel));
        }
    }
}

fn bestanden(map: &std::path::Path) -> Vec<(SystemTime, String)> {
    let Ok(lijst) = std::fs::read_dir(map) else { return Vec::new() };
    lijst
        .flatten()
        .filter_map(|b| {
            let sleutel = b.file_name().to_str()?.strip_suffix(".jpg").filter(|s| miniatuur::geldige_sleutel(s))?.to_owned();
            Some((b.metadata().ok()?.modified().ok()?, sleutel))
        })
        .collect()
}

/// Wat er bij deze Stand voor elke Opdracht uitkwam: de vraag en het aantal beelden, of niets als de Opdracht nu niet kan.
#[derive(Default)]
struct Rekening {
    volgnummer: Option<(u64, u64)>,
    uit: HashMap<String, Option<(Miniatuurvraag, u16)>>,
}

impl Rekening {
    fn reken(&mut self, stand: &GenummerdeStand, wensen: &BTreeMap<u64, Vec<Miniatuurwens>>, dag_ms: u64, er_zijn: &BTreeSet<String>) -> Overzicht {
        let nu = Some((stand.volgnummer, dag_ms));
        if self.volgnummer != nu {
            self.volgnummer = nu;
            self.uit.clear();
        }
        let mut overzicht = Overzicht::default();
        let mut vragen: Vec<(u16, Miniatuurvraag)> = Vec::new();
        for (verbinding, lijst) in wensen {
            let mut beelden = Vec::new();
            for wens in lijst {
                let naam = serde_json::to_string(&wens.opdracht).unwrap_or_default();
                let uit = self.uit.entry(naam).or_insert_with(|| {
                    let m = stand.stand.miniatuur(&wens.opdracht, dag_ms).ok()?;
                    let aantal = m.beelden() as u16;
                    Some((Miniatuurvraag { sleutel: m.sleutel, opdracht: wens.opdracht.clone(), dag_ms }, aantal))
                });
                let Some((vraag, aantal)) = uit else { continue };
                let klaar = er_zijn.contains(&vraag.sleutel);
                if !klaar && !vragen.iter().any(|(_, v)| v.sleutel == vraag.sleutel) {
                    vragen.push((*aantal, vraag.clone()));
                }
                beelden.push(Miniatuurstatus { id: wens.id.clone(), sleutel: vraag.sleutel.clone(), klaar, beelden: *aantal });
            }
            overzicht.werkplekken.insert(*verbinding, beelden);
        }
        // een Filmstrook duurt veel langer: eerst alles wat stilstaat
        vragen.sort_by_key(|(aantal, _)| *aantal);
        overzicht.vragen = vragen.into_iter().map(|(_, v)| v).collect();
        overzicht
    }
}

/// Houdt het overzicht bij, tot de server stopt.
pub(crate) async fn volg(g: Arc<Gedeeld>) {
    let mut gestopt = g.gestopt.clone();
    let mut standen = g.uitzending.subscribe();
    let mut wensen = g.miniaturen.wensen.subscribe();
    let mut binnen = g.miniaturen.binnen.subscribe();
    let mut rekening = Rekening::default();
    loop {
        tokio::select! {
            _ = gestopt.changed() => return,
            r = standen.changed() => if r.is_err() { return },
            r = wensen.changed() => if r.is_err() { return },
            r = binnen.changed() => if r.is_err() { return },
        }
        tokio::time::sleep(EVEN).await;
        let stand = standen.borrow_and_update().stand.clone();
        let nu = wensen.borrow_and_update().clone();
        binnen.mark_unchanged();
        let er_zijn = g.miniaturen.er_zijn.lock().expect("miniaturen").clone();
        let dag_ms = miniatuur::dag(nu_ms());
        let gerekend = tokio::task::spawn_blocking(move || {
            let overzicht = rekening.reken(&stand, &nu, dag_ms, &er_zijn);
            (rekening, overzicht)
        });
        let Ok((terug, overzicht)) = gerekend.await else {
            tracing::error!("de Miniaturen zijn niet uit te rekenen");
            rekening = Rekening::default();
            continue;
        };
        rekening = terug;
        g.miniaturen.overzicht.send_if_modified(|oud| {
            let anders = **oud != overzicht;
            if anders {
                *oud = Arc::new(overzicht);
            }
            anders
        });
    }
}

/// Eén Miniatuur. Onder dezelfde sleutel staat altijd hetzelfde beeld.
pub(crate) async fn haal(State(g): State<Arc<Gedeeld>>, Path(sleutel): Path<String>) -> Response {
    if !miniatuur::geldige_sleutel(&sleutel) {
        return (StatusCode::BAD_REQUEST, "ongeldige sleutel").into_response();
    }
    match tokio::fs::read(g.miniaturen.pad(&sleutel)).await {
        Ok(jpeg) => {
            let koppen = [(header::CONTENT_TYPE, "image/jpeg"), (header::CACHE_CONTROL, "private, max-age=31536000, immutable")];
            (koppen, jpeg).into_response()
        }
        Err(_) => (StatusCode::NOT_FOUND, "deze Miniatuur is er niet").into_response(),
    }
}

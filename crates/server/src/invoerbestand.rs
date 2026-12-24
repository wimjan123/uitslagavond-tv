//! Volgt het Stoelenplan, één invoerbestand of een map met losse JSON-invoerbestanden.
//!
//! De server kijkt elke 200 ms of de inhoud anders is. Een nieuwe inhoud leest hij pas in als
//! die bij de volgende keer kijken nog gelijk is, zodat een half geschreven bestand niet als
//! onleesbaar binnenkomt.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use gedeeld::cijfers::Invoer;
use gedeeld::stoelenplan::Stoelenplan;
use gedeeld::{Afzender, Opdracht};

use crate::Gedeeld;

const KIJKEN: Duration = Duration::from_millis(200);

/// De cijfers uit een bestand of uit de JSON-bestanden direct in een map.
pub(crate) fn volg(g: Arc<Gedeeld>, pad: PathBuf) {
    let gedeeld = g.clone();
    volg_bestanden(g, pad, true, move |naam, inhoud| {
        let invoer = Invoer::uit_json(inhoud);
        // Na een herstart staat dit bestand al in de Stand, met wat de Regie daarna veranderde.
        if gedeeld.uitzending.borrow().stand.stand.cijfers.al_gelezen(naam, &invoer) {
            return Ok(None);
        }
        let afzender = Afzender::Invoerbestand { pad: naam.into() };
        Ok(Some((afzender, Opdracht::LeesInvoer {
            bestand: naam.into(),
            ontvangen: jiff::ZonedDateTime::now().strftime("%H.%M.%S").to_string(),
            invoer,
        })))
    });
}

/// Het bestand met het Stoelenplan. Een onleesbaar bestand laat het Stoelenplan zoals het was.
pub(crate) fn volg_stoelenplan(g: Arc<Gedeeld>, pad: PathBuf) {
    volg_bestanden(g, pad, false, |naam, inhoud| {
        let afzender = Afzender::Stoelenplan { pad: naam.into() };
        Ok(Some((afzender, Opdracht::LeesStoelenplan {
            bestand: naam.into(),
            stoelenplan: Stoelenplan::uit_json(inhoud)?,
        })))
    });
}

#[derive(Default)]
struct GevolgdBestand {
    verwerkt: Option<Vec<u8>>,
    verwerkt_meta: Option<(u64, std::time::SystemTime)>,
    kandidaat: Option<Vec<u8>>,
    ontbrak: bool,
}

impl GevolgdBestand {
    async fn lees_wijziging(&mut self, pad: &Path) -> Option<&[u8]> {
        // Sla schijfleesacties over als lengte en wijzigingstijd onveranderd en ruim in het verleden zijn.
        let meta = match tokio::fs::metadata(pad).await {
            Ok(m) => {
                let sig = m.modified().ok().map(|t| (m.len(), t));
                if self.kandidaat.is_none()
                    && let Some((len, modified)) = sig
                    && self.verwerkt_meta == Some((len, modified))
                    && modified.elapsed().is_ok_and(|d| d > Duration::from_secs(2))
                {
                    return None;
                }
                sig
            }
            Err(e) => {
                self.kandidaat = None;
                self.verwerkt_meta = None;
                if !self.ontbrak {
                    tracing::warn!("{} niet te lezen: {e}", pad.display());
                    self.ontbrak = true;
                }
                return None;
            }
        };
        match tokio::fs::read(pad).await {
            Ok(inhoud) => {
                self.ontbrak = false;
                if self.verwerkt.as_ref() == Some(&inhoud) {
                    self.kandidaat = None;
                    self.verwerkt_meta = meta;
                } else if self.kandidaat.as_ref() == Some(&inhoud) {
                    self.verwerkt = self.kandidaat.take();
                    self.verwerkt_meta = meta;
                    return self.verwerkt.as_deref();
                } else {
                    self.kandidaat = Some(inhoud);
                }
            }
            Err(e) => {
                self.kandidaat = None;
                self.verwerkt_meta = None;
                if !self.ontbrak {
                    tracing::warn!("{} niet te lezen: {e}", pad.display());
                    self.ontbrak = true;
                }
            }
        }
        None
    }
}

async fn json_bestanden(map: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut map = tokio::fs::read_dir(map).await?;
    let mut bestanden = Vec::new();
    while let Some(item) = map.next_entry().await? {
        let pad = item.path();
        if pad.extension().is_some_and(|ext| ext == "json") && !item.file_type().await?.is_dir() {
            bestanden.push(pad);
        }
    }
    bestanden.sort();
    Ok(bestanden)
}

fn volg_bestanden(
    g: Arc<Gedeeld>,
    pad: PathBuf,
    kan_map_zijn: bool,
    lees: impl Fn(&str, &str) -> Result<Option<(Afzender, Opdracht)>, String> + Send + 'static,
) {
    tokio::spawn(async move {
        let mut gestopt = g.gestopt.clone();
        let mut gevolgd = BTreeMap::<PathBuf, GevolgdBestand>::new();
        let mut is_map = false;
        let mut map_onleesbaar = false;
        loop {
            if kan_map_zijn && !is_map {
                is_map = tokio::fs::metadata(&pad).await.is_ok_and(|m| m.is_dir());
            }
            let bestanden = if is_map { json_bestanden(&pad).await } else { Ok(vec![pad.clone()]) };
            match bestanden {
                Ok(bestanden) => {
                    map_onleesbaar = false;
                    gevolgd.retain(|bestand, _| bestanden.binary_search(bestand).is_ok());
                    for bestand in bestanden {
                        let gevolgd = gevolgd.entry(bestand.clone()).or_default();
                        let Some(inhoud) = gevolgd.lees_wijziging(&bestand).await else { continue };
                        let naam = bestand.to_string_lossy();
                        let uitkomst = match lees(&naam, &String::from_utf8_lossy(inhoud)) {
                            Ok(None) => Ok(()),
                            Ok(Some((afzender, opdracht))) => g.voer_uit(&afzender, &opdracht).await.map(|_| ()),
                            Err(e) => Err(e),
                        };
                        if let Err(e) = uitkomst {
                            tracing::error!("{naam} niet ingelezen: {e}");
                        }
                    }
                }
                Err(e) if !map_onleesbaar => {
                    tracing::warn!("{} niet te lezen: {e}", pad.display());
                    map_onleesbaar = true;
                }
                Err(_) => {}
            }
            tokio::select! {
                _ = tokio::time::sleep(KIJKEN) => {}
                _ = gestopt.changed() => return,
            }
        }
    });
}

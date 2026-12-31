//! De map van de server op schijf: de Stand als leesbare JSON en het logboek van Opdrachten.

use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use anyhow::Context;
use gedeeld::{Afzender, GenummerdeStand, Opdracht};
use serde::Serialize;

const STAND: &str = "stand.json";
const LOGBOEK: &str = "logboek.jsonl";

pub struct Opslag {
    map: PathBuf,
    stand_pad: PathBuf,
    tijdelijk_pad: PathBuf,
    logboek: File,
    /// Hergebruikte schrijfbuffer voor `stand.json` en `logboek.jsonl`.
    stand_buf: Vec<u8>,
    log_buf: Vec<u8>,
}

/// Eén regel in het logboek.
#[derive(Serialize)]
struct Regel<'a> {
    tijd: String,
    afzender: &'a Afzender,
    opdracht: &'a Opdracht,
    #[serde(skip_serializing_if = "Option::is_none")]
    volgnummer: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    geweigerd: Option<&'a str>,
}

impl Opslag {
    pub fn open(map: &Path) -> anyhow::Result<Self> {
        fs::create_dir_all(map).with_context(|| format!("map {} maken", map.display()))?;
        let logboek = OpenOptions::new()
            .create(true)
            .append(true)
            .open(map.join(LOGBOEK))
            .context("logboek openen")?;
        Ok(Self {
            map: map.to_owned(),
            stand_pad: map.join(STAND),
            tijdelijk_pad: map.join(format!("{STAND}.nieuw")),
            logboek,
            stand_buf: Vec::new(),
            log_buf: Vec::new(),
        })
    }

    /// De bewaarde Stand, of een lege Stand met volgnummer 0 als er nog niets is.
    pub fn lees_stand(&self) -> anyhow::Result<GenummerdeStand> {
        let pad = self.map.join(STAND);
        match fs::read_to_string(&pad) {
            Ok(tekst) => {
                let mut s: GenummerdeStand = serde_json::from_str(&tekst)
                    .with_context(|| format!("{} is geen geldige Stand", pad.display()))?;
                // Oudere bestanden hebben alleen een versie op de Graphic.
                if s.stand.voorbeeldversie == 0 && s.stand.heeft_voorbeeld() {
                    s.stand.voorbeeldversie = s.volgnummer;
                    if let Some(k) = &s.stand.klaar {
                        s.stand.voorbeeld_door = k.gewijzigd_door.clone();
                    }
                }
                s.stand.stijl = s.stand.stijl.na_laden();
                gedeeld::presets::nummer_ar_apart(&mut s.stand.presets);
                for zaal in s.stand.instellingen_per_zaal.values_mut() {
                    gedeeld::presets::nummer_ar_apart(&mut zaal.presets);
                }
                s.stand.vul_vaste_ritten_aan();
                gedeeld::camera::ververs_vaste_standpunten(&mut s.stand.standpunten);
                Ok(s)
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(GenummerdeStand::default()),
            Err(e) => Err(e).with_context(|| format!("{} lezen", pad.display())),
        }
    }

    /// Schrijft de Stand naar schijf. Eerst naar een los bestand, dan hernoemen: zo staat er
    /// na een stroomstoring altijd een hele Stand.
    pub fn schrijf_stand(&mut self, stand: &GenummerdeStand) -> anyhow::Result<()> {
        // Eerst de hele tekst in de hergebruikte buffer: rechtstreeks naar het bestand is een
        // schrijfactie per teken JSON, en dat kostte bij elke Opdracht een halve seconde.
        self.stand_buf.clear();
        serde_json::to_writer_pretty(&mut self.stand_buf, stand)?;
        self.stand_buf.push(b'\n');
        let mut f = File::create(&self.tijdelijk_pad).context("Stand schrijven")?;
        f.write_all(&self.stand_buf)?;
        f.sync_all()?;
        fs::rename(&self.tijdelijk_pad, &self.stand_pad).context("Stand vastleggen")?;
        Ok(())
    }

    pub fn log(
        &mut self,
        afzender: &Afzender,
        opdracht: &Opdracht,
        uitkomst: Result<u64, &str>,
    ) -> anyhow::Result<()> {
        let regel = Regel {
            tijd: jiff::Timestamp::now().to_string(),
            afzender,
            opdracht,
            volgnummer: uitkomst.ok(),
            geweigerd: uitkomst.err(),
        };
        self.log_buf.clear();
        serde_json::to_writer(&mut self.log_buf, &regel)?;
        self.log_buf.push(b'\n');
        self.logboek.write_all(&self.log_buf).context("logboek schrijven")?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gedeeld::{Herkomst, Uitzendmodus};

    #[test]
    fn oude_ar_presets_krijgen_ook_in_de_andere_zaal_eigen_nummers() {
        let map = tempfile::tempdir().unwrap();
        let opslag = Opslag::open(map.path()).unwrap();
        let stand = gedeeld::Stand::default();
        let zaal = &stand.zaalprofielen.eerste_kamer.naam;
        let oud = serde_json::json!({
            "volgnummer": 7,
            "stand": {
                "instellingen_per_zaal": {
                    (zaal): {
                        "standpunten": [], "cameraritten": [],
                        "presets": [{
                            "nummer": 1, "ar": {"soort": "Nederland"}, "zonder_graphic": true,
                            "graphic": {"sjabloon": "Titelkaart", "kop": "AR", "regel": ""},
                            "bewaard_ms": 1, "bewaard_door": "Regie"
                        }]
                    }
                }
            }
        });
        fs::write(map.path().join(STAND), oud.to_string()).unwrap();

        let mut s = opslag.lees_stand().unwrap().stand;
        assert!(s.presets.is_empty());
        let h = Herkomst { door: "Regie", volgnummer: 8, tijd_ms: 2 };
        s.voer_uit(&Opdracht::ZetUitzendmodus { modus: Uitzendmodus::ProvincialeStaten }, &h).unwrap();
        assert_eq!(s.presets[0].nummer, 1001);
    }
}

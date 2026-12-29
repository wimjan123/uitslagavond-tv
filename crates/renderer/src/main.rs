//! De Renderer: tekent één beeld en volgt de Stand van de server (ADR 0001).
//!
//!     uitslagavond-renderer --rol ether --server 127.0.0.1:7400 --sleutel <sleutel>
//!     uitslagavond-renderer --rol ether --zaal <map> --zonder-venster --beeld ether.png
//!     uitslagavond-renderer --rol ether --zaal <map> --zonder-venster --meet 600
//!
//!     uitslagavond-renderer --rol voorbeeld --zaal <map> --server 127.0.0.1:7400
//!     uitslagavond-renderer --rol ether --volledig-scherm --monitor HDMI-A-1 --beeldformaat 1080p50
//!
//! Zonder venster tekent hij in een beeld in het geheugen; met `--beeld` slaat hij dat op zodra de Stand binnen is en stopt
//! dan. Met `--reeks <map>` slaat hij een reeks beelden op, zoals een camera-overgang (zie `scripts/camera-reeks.sh`). Met
//! `--meet` meet hij de tijd per beeld. De map van `--zaal` is een zaalpakket dat met `renderer-heaven pak` is ingepakt;
//! zonder `--zaal` is er geen Zaal in beeld. De rol Voorbeeld draait altijd zonder venster en stuurt kleine beelden naar het
//! dashboard. De rol Videowand tekent het eigen beeld van de Videowand en stuurt elke tik als Opdracht:
//!
//!     uitslagavond-renderer --rol videowand --volledig-scherm --monitor HDMI-A-2

use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

use anyhow::Result;
use clap::{Parser, ValueEnum};
use gedeeld::Rol;
use heaven_asset::App;
use renderer::bestanden::standaard_kopie;
use renderer::opname::{self, Reeks, in_tempo};
use renderer::scherm::{self, Beeldformaat, Monitorkeuze, Schermkeuze};
use renderer::uitzending::{Instelling, Uitzending, foutcode};
use renderer::voorbeeld;

/// Het beeld zonder venster: 1080p, 50 per seconde.
const MAAT: [u32; 2] = [1920, 1080];
const TEMPO: f64 = 50.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
enum RolKeuze {
    Ether,
    Reserve,
    Voorbeeld,
    Videowand,
}

#[derive(Debug, Parser)]
#[command(name = "uitslagavond-renderer", version = gedeeld::VERSIE, about = "De Renderer van uitslagavond-tv")]
struct Opties {
    /// Welk beeld deze Renderer tekent.
    #[arg(long, value_enum)]
    rol: RolKeuze,
    /// Adres van de server.
    #[arg(long, env = "UITSLAGAVOND_SERVER", default_value = "127.0.0.1:7400")]
    server: String,
    /// De gedeelde sleutel van de server.
    #[arg(long, env = "UITSLAGAVOND_SLEUTEL", hide_env_values = true)]
    sleutel: String,
    /// Teken zonder venster, in een beeld in het geheugen. De rol Voorbeeld doet dat altijd.
    #[arg(long)]
    zonder_venster: bool,
    /// Sla een PNG op met vier monsters per pixel zodra de Stand binnen is, en stop dan (alleen zonder venster).
    #[arg(long)]
    beeld: Option<PathBuf>,
    /// Wacht met opslaan tot de Stand minstens dit volgnummer heeft.
    #[arg(long, default_value_t = 0)]
    volgnummer: u64,
    /// Toon rol, volgnummer en verbinding in de hoek (voor proeven, niet voor de Ether).
    #[arg(long)]
    info: bool,
    /// Map met de Zaal uit `zaal/maak.sh`.
    #[arg(long, env = "UITSLAGAVOND_ZAAL")]
    zaal: Option<PathBuf>,
    /// Map met het Studiopakket voor AR, hetzelfde als bij de server.
    #[arg(long, env = "UITSLAGAVOND_STUDIO")]
    studio: Option<PathBuf>,
    /// Meet zoveel seconden de tijd per beeld (zonder venster) en stop dan met een rapport.
    #[arg(long, requires = "zonder_venster", conflicts_with = "beeld")]
    meet: Option<u64>,
    /// Sla PNG's op met vier monsters per pixel (alleen zonder venster). Volgt vanaf de Stand met
    /// `--volgnummer` de server `--reeks-seconden` lang met `--reeks-elke-ms` als gewenst interval.
    #[arg(long, requires = "zonder_venster", conflicts_with_all = ["beeld", "meet"])]
    reeks: Option<PathBuf>,
    #[arg(long, default_value_t = 100, requires = "reeks")]
    reeks_elke_ms: u64,
    #[arg(long, default_value_t = 3, requires = "reeks")]
    reeks_seconden: u64,
    /// Schrijf het rapport van `--meet` ook naar dit JSON-bestand.
    #[arg(long, requires = "meet")]
    uitslag: Option<PathBuf>,
    /// Map voor de eigen kopie van lettertypes, logo's en foto's van de server.
    /// Standaard `~/.cache/uitslagavond-tv/bestanden`.
    #[arg(long, env = "UITSLAGAVOND_KOPIE")]
    kopie: Option<PathBuf>,
    /// Hoeveel beelden per seconde hij zonder venster tekent. Zet dit laag voor een Ether waar niemand
    /// naar kijkt, zoals bij oefenen op één pc: dan houdt het Voorbeeld de videokaart voor zich.
    #[arg(long)]
    tempo: Option<f64>,
    /// Randloos volledig scherm, zonder muispijl, op de monitor van `--monitor` (beeldmachine).
    #[arg(long, conflicts_with = "zonder_venster")]
    volledig_scherm: bool,
    /// Monitor voor `--volledig-scherm`: `hoofdscherm`, een nummer of een naam zoals `HDMI-A-1`.
    /// De Renderer noemt de monitors bij de start in het logboek.
    #[arg(long, env = "UITSLAGAVOND_MONITOR", default_value = "hoofdscherm")]
    monitor: Monitorkeuze,
    /// Het beeld van het venster, zoals `1080p50` of `720p59.94`. Zet dezelfde verversing in de
    /// scherminstellingen; wijkt het scherm af, dan meldt de Renderer dat in het logboek.
    #[arg(long, env = "UITSLAGAVOND_BEELDFORMAAT", default_value = "1080p50")]
    beeldformaat: Beeldformaat,
}

impl Opties {
    fn rol(&self) -> Rol {
        match self.rol {
            RolKeuze::Ether => Rol::Ether,
            RolKeuze::Reserve => Rol::Reserve,
            RolKeuze::Voorbeeld => Rol::Voorbeeld,
            RolKeuze::Videowand => Rol::Videowand,
        }
    }

    fn zonder_venster(&self) -> bool {
        self.zonder_venster || self.rol == RolKeuze::Voorbeeld
    }

    fn maat(&self) -> [u32; 2] {
        match self.rol() {
            Rol::Voorbeeld => voorbeeld::KLEIN,
            _ if self.zonder_venster() => MAAT,
            // Ook voor een 720p-mixer blijft de Zaal ten minste Full HD. Het venster
            // past het eindbeeld aan het gevraagde schermformaat aan.
            Rol::Ether | Rol::Reserve if self.beeldformaat.hoogte < MAAT[1] => MAAT,
            _ => [self.beeldformaat.breedte, self.beeldformaat.hoogte],
        }
    }
}

fn main() -> ExitCode {
    let o = Opties::parse();
    if o.beeld.is_some() && !o.zonder_venster() {
        eprintln!("--beeld werkt alleen met --zonder-venster.");
        return ExitCode::from(2);
    }
    heaven_asset::configure(App::new("uitslagavond-tv", "Uitslagavond"));
    draai(o).unwrap_or_else(|fout| foutcode(&fout))
}

fn draai(o: Opties) -> Result<ExitCode> {
    let (rol, zonder_venster) = (o.rol(), o.zonder_venster());
    let is_voorbeeld = rol == Rol::Voorbeeld;
    let maat = o.maat();
    // het Voorbeeld staat op gewone beeldschermen van 60 Hz, de Ether is 50 beelden per seconde
    let tempo = o.tempo.unwrap_or(if is_voorbeeld { voorbeeld::PER_SECONDE } else { TEMPO });
    let i = Instelling {
        rol,
        server: o.server,
        sleutel: o.sleutel,
        zaal: o.zaal,
        studio: o.studio,
        kopie: o.kopie.unwrap_or_else(standaard_kopie),
        info: o.info,
        maat,
        opslaan: o.beeld.is_some() || o.reeks.is_some(),
    };
    if !zonder_venster {
        let keuze = Schermkeuze { formaat: o.beeldformaat, monitor: o.monitor, volledig_scherm: o.volledig_scherm };
        return scherm::draai(&i, keuze);
    }
    if is_voorbeeld && o.beeld.is_none() && o.reeks.is_none() && o.meet.is_none() {
        voorbeeld::draai(&i, tempo)?;
        return Ok(ExitCode::SUCCESS);
    }
    let mut u = Uitzending::open(&i, None)?;
    let mut op_tijd = true;
    if let Some(pad) = o.beeld {
        opname::neem_beeld(&mut u, maat, tempo, o.volgnummer, &pad)?;
    } else if let Some(map) = o.reeks {
        let (elke, duur) = (Duration::from_millis(o.reeks_elke_ms), Duration::from_secs(o.reeks_seconden));
        opname::neem_reeks(&mut u, maat, tempo, &Reeks { map, volgnummer: o.volgnummer, elke, duur })?;
    } else if let Some(seconden) = o.meet {
        op_tijd = opname::meet(&mut u, Duration::from_secs(seconden), o.uitslag.as_deref())?;
    } else {
        in_tempo(tempo, |nu| u.beeld(nu).map(|_| true))?;
    }
    u.sluit();
    Ok(if op_tijd { ExitCode::SUCCESS } else { ExitCode::FAILURE })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lees(opties: &str) -> Result<Opties, clap::Error> {
        Opties::try_parse_from(format!("uitslagavond-renderer --sleutel geheim {opties}").split_whitespace())
    }

    #[test]
    fn de_opties_van_de_scripts_en_de_diensten_werken() {
        let o = lees("--rol ether --volledig-scherm").unwrap();
        assert_eq!((o.rol(), o.volledig_scherm, o.zonder_venster()), (Rol::Ether, true, false));
        let o = lees("--rol voorbeeld").unwrap();
        assert!(o.zonder_venster() && !o.zonder_venster, "het Voorbeeld heeft nooit een venster");
        let o = lees("--rol ether --server 127.0.0.1:7401 --zonder-venster --info --beeld uit/ether.png --volgnummer 2").unwrap();
        assert_eq!((o.server.as_str(), o.info, o.volgnummer), ("127.0.0.1:7401", true, 2));
        let o = lees("--rol ether --zaal z --zonder-venster --reeks uit --volgnummer 2 --reeks-elke-ms 40 --reeks-seconden 5");
        let o = o.unwrap();
        assert_eq!((o.reeks_elke_ms, o.reeks_seconden), (40, 5));
        assert!(lees("--rol ether --zaal z --zonder-venster --meet 600 --uitslag uit/meting.json").is_ok());
        let o = lees("--rol videowand --volledig-scherm --monitor HDMI-A-2 --beeldformaat 720p59.94").unwrap();
        assert_eq!((o.monitor, o.beeldformaat.breedte), (Monitorkeuze::Naam("HDMI-A-2".into()), 1280));
    }

    #[test]
    fn de_ether_en_reserve_rekenen_op_ten_minste_full_hd() {
        for rol in ["ether", "reserve"] {
            let o = lees(&format!("--rol {rol} --beeldformaat 720p50")).unwrap();
            assert_eq!(o.maat(), [1920, 1080]);
            assert_eq!(o.beeldformaat.hoogte, 720);
            assert_eq!(lees(&format!("--rol {rol} --beeldformaat 2160p25")).unwrap().maat(), [3840, 2160]);
        }
        assert_eq!(lees("--rol voorbeeld").unwrap().maat(), [1280, 720]);
        assert_eq!(lees("--rol videowand --beeldformaat 720p50").unwrap().maat(), [1280, 720]);
    }

    #[test]
    fn de_standaarden_zijn_die_van_de_uitzending() {
        // de omgeving van deze machine telt niet mee
        for naam in ["UITSLAGAVOND_SERVER", "UITSLAGAVOND_MONITOR", "UITSLAGAVOND_BEELDFORMAAT"] {
            if std::env::var_os(naam).is_some() {
                return;
            }
        }
        let o = lees("--rol reserve").unwrap();
        assert_eq!((o.server.as_str(), o.monitor), ("127.0.0.1:7400", Monitorkeuze::Hoofdscherm));
        assert_eq!((o.beeldformaat.to_string(), o.reeks_elke_ms, o.reeks_seconden), ("1080p50".to_string(), 100, 3));
        assert_eq!((o.tempo, o.volgnummer), (None, 0));
    }

    #[test]
    fn opties_die_niet_samengaan_zijn_een_fout() {
        for fout in [
            "",
            "--rol ether --meet 10",
            "--rol ether --reeks uit",
            "--rol ether --zonder-venster --volledig-scherm",
            "--rol ether --zonder-venster --meet 10 --beeld a.png",
            "--rol ether --zonder-venster --reeks uit --meet 10",
            "--rol ether --reeks-elke-ms 20",
            "--rol ether --beeldformaat 1080i50",
        ] {
            assert!(lees(fout).is_err(), "{fout}");
        }
    }
}

//! Beeldproef en meting op een vaste beeldklok van 50 Hz, zonder venster.
use anyhow::{Context, Result, bail, ensure};
use gedeeld::{
    Graphic, GraphicInBeeld, Kleur, Rol, Stand,
    camera::{Camerapunt, Camerastand, Stoelbeweging},
    persoonskaart::Wie,
    sjabloon::{Kleurovergang, Opbouwwijze, Overgangsvorm},
    zaalprofiel::Zaalprofiel,
};
use heaven_asset::App;
use heaven_render::{Base, Frame, Quality, Settle};
use renderer::{
    app::{Uitgang, pak},
    camera::{assen, projecteer},
    klok::Beeldklok,
    kwaliteit::Kwaliteit,
    opname::{Draaiboek, Opname, lees_op_maat},
    samenstelling::Getekend,
    zaal::{Beeld, Volging, Zaal},
};
use serde_json::json;
use std::{fs, path::Path, sync::Arc, time::Instant};
const MAAT: [u32; 2] = [1920, 1080];
const START: usize = 25;
const KLEUREN: [&str; 5] = ["#d4202c", "#00ae41", "#0a2cca", "#ff7a00", "#95c11f"];

fn verdeling(p: &Zaalprofiel, stap: usize) -> Vec<Kleur> {
    let mut kleuren = vec![gedeeld::sjabloon::GRIJS; p.stoelaantal];
    for (r, &i) in p.stoelvolgorde.iter().enumerate() {
        kleuren[i] = KLEUREN[(r * 5 / p.stoelaantal + stap) % 5].parse().unwrap();
    }
    kleuren
}

fn toon(s: &mut Stand, graphic: Graphic) {
    s.ether = Some(GraphicInBeeld {
        id: 1,
        versie: 1,
        graphic,
        standpunt: None,
        getoond: 1,
        sinds_ms: 0,
        getoond_door: String::new(),
        stijl: s.stijl.clone(),
        sjabloon: None,
    });
}

struct Proef {
    naam: String,
    begin: Stand,
    eind: Stand,
    route: Vec<Camerastand>,
    totaal: usize,
    volging: Volging,
    klok: Beeldklok,
}

impl Proef {
    fn nieuw(p: &Arc<Zaalprofiel>, naam: &str) -> Result<Self> {
        let mut begin = Stand { zaalprofiel: p.clone(), ..Stand::default() };
        if p.stoelaantal == 75 {
            begin.uitzendmodus = gedeeld::Uitzendmodus::ProvincialeStaten;
        }
        let mut route = vec![p.standpunt("A").context("Standpunt A")?.stand];
        if matches!(naam, "kleurgolf" | "vervagen") {
            begin.stoelkleuren = verdeling(p, 2);
        }
        let mut eind = begin.clone();
        let duur = match naam {
            "kleurgolf" | "vervagen" | "opbouw" => {
                let vorm = match naam {
                    "opbouw" => Overgangsvorm::Opbouw,
                    "vervagen" => Overgangsvorm::Vervagen,
                    _ => Overgangsvorm::Golf,
                };
                eind.stoelkleuren = verdeling(p, 0);
                eind.kleurovergang = Kleurovergang::standaard(vorm);
                if naam == "opbouw" {
                    eind.kleurovergang.opbouw = Opbouwwijze::Vloeiend;
                    let mut v = Volging::default();
                    v.volg(p, &begin, Rol::Ether, &Beeldklok::default());
                    v.volg(p, &eind, Rol::Ether, &Beeldklok::default());
                    f64::from(v.opbouw().unwrap().opbouw.duur())
                } else {
                    eind.kleurovergang.duur_ms as f64 / 1000.
                }
            }
            "rit" => {
                route = p.cameraritten.iter().find(|r| r.letter == "Q").context("Camerarit Q")?.baan().standen;
                (route.len() - 1) as f64 / 100.
            }
            "knip" => {
                route.push(p.standpunt("D").context("Standpunt D")?.stand);
                0.
            }
            "persoon" => {
                let stoel = p.stoelen[p.stoelvolgorde[p.stoelaantal * 43 / 100]].stoel;
                route[0] = Stoelbeweging::Shot.stand_op_in(stoel, 0., p).context("Persoonskaart")?;
                toon(
                    &mut eind,
                    Graphic::Persoonskaart {
                        wie: Wie::Kamerlid { id: "proef".into() },
                        regel: String::new(),
                        extra: Default::default(),
                        gegevens: Some(serde_json::from_value(json!({"naam":"Proef","voorletters":"P","stoel":stoel}))?),
                    },
                );
                0.5
            }
            "titel" => {
                toon(&mut eind, Graphic::Titelkaart { kop: "Proef".into(), regel: String::new() });
                1.
            }
            "coalitie" => {
                eind.stoelkleuren = verdeling(p, 0);
                for i in p.stoelvolgorde.iter().skip(p.meerderheid as usize) {
                    eind.stoelkleuren[*i] = gedeeld::sjabloon::GRIJS;
                }
                toon(
                    &mut eind,
                    Graphic::Coalitie { set: "proef".into(), partijen: vec![], zonder_tk_context: false, cijfers: None },
                );
                1.
            }
            letter => {
                route[0] = p.standpunt(letter).context("onbekende proef of Standpunt")?.stand;
                0.
            }
        };
        Ok(Self {
            naam: naam.into(),
            begin,
            eind,
            route,
            totaal: START + (duur * 50.).ceil() as usize + 51,
            volging: Volging::default(),
            klok: Beeldklok::default(),
        })
    }

    fn beeld(&mut self, z: &Zaal, i: usize, meting: bool, maat: [u32; 2]) -> Beeld {
        if i == 0 {
            self.volging.volg(&z.profiel, &self.begin, Rol::Ether, &self.klok);
        }
        if i == START || (meting && self.naam == "kleurgolf" && i > START && (i - START).is_multiple_of(50)) {
            let s = if self.naam == "kleurgolf" && (i - START) / 50 % 2 == 1 { &self.begin } else { &self.eind };
            self.volging.volg(&z.profiel, s, Rol::Ether, &self.klok);
        }
        let knip = self.naam == "knip" && i >= START;
        let laatste = self.route.len() - 1;
        let tik = i.saturating_sub(START) * 2;
        let index = if self.naam == "knip" {
            usize::from(knip)
        } else if meting && laatste > 0 {
            laatste - (tik % (2 * laatste)).abs_diff(laatste)
        } else {
            tik.min(laatste)
        };
        let punt = Camerapunt {
            stand: self.route[index],
            snede: u32::from(knip),
            wereld: Default::default(),
            provincie: None,
            feed: None,
        };
        self.volging.beeld(z, punt, maat, &self.klok)
    }
}

fn meet(uit: &mut Uitgang, z: &Zaal, proef: &mut Proef, map: &Path, modus: &str, start_app: Instant) -> Result<()> {
    let maat = uit.kaart().1.size();
    let mut getekend = Getekend::default();
    let mut b = proef.beeld(z, 0, false, maat);
    uit.warm(&mut b)?;
    uit.ander_beeld(&Frame { base: Base::Clear([0.1, 0.2, 0.3, 1.]), ..Default::default() })?;
    uit.wacht();
    let start_s = start_app.elapsed().as_secs_f64();
    let mut piek = uit.geheugen();
    let meting = modus == "meet";
    let n = match modus {
        "meet" => 1500,
        "stil" => 1,
        _ => proef.totaal,
    };
    let mut ms = Vec::with_capacity(n);
    let mut eerste = 0.;
    let mut projectie = vec![];
    let reset = std::env::var("ZAAL_RECONSTRUCTIE").as_deref() == Ok("dlss-reset");
    let mut vorige_kleuren = b.stoelen;
    for i in 0..n {
        let start = Instant::now();
        proef.klok.stap(std::time::Duration::from_millis(20));
        let mut beeld = proef.beeld(z, i, meting, maat);
        // Controleproef: gooi bij elke kleurwijziging ook het oude beeld van de rest van de Zaal weg.
        if reset && vorige_kleuren != beeld.stoelen {
            beeld.frame.cut = true;
            vorige_kleuren.clone_from(&beeld.stoelen);
        }
        getekend.volg_zaal(&mut beeld);
        uit.teken(&mut beeld, false)?;
        uit.wacht();
        let duur = start.elapsed().as_secs_f64() * 1000.;
        ms.push(duur);
        piek = piek.max(uit.geheugen());
        if i == 0 {
            eerste = duur;
        }
        if !meting {
            let rgba = lees_op_maat(uit, MAAT)?;
            image::save_buffer(map.join(format!("{i:04}.png")), &rgba, MAAT[0], MAAT[1], image::ColorType::Rgba8)?;
            if i == n - 1 {
                for (rang, &index) in z.profiel.stoelvolgorde.iter().enumerate() {
                    let rug = assen(z.profiel.stoelen[index].positie) - glam::Vec3::Z * 0.16;
                    if let Some((xy, _)) = projecteer(&beeld.frame.camera, MAAT, rug) {
                        projectie.push(
                            json!({"rang":rang,"index":index,"xy":xy.to_array(),"kleur":proef.eind.stoelkleuren.get(index)}),
                        );
                    }
                }
            }
        }
    }
    if !meting {
        fs::write(map.join("stoelen.json"), serde_json::to_vec(&projectie)?)?;
    }
    fs::write(map.join("tijden.json"), serde_json::to_vec(&ms)?)?;
    ms.sort_by(f64::total_cmp);
    let rapport = json!({"proef":proef.naam,"beelden":n,"p50_ms":ms[n.div_ceil(2)-1],"p99_ms":ms[(n*99).div_ceil(100)-1],
        "max_ms":ms[n-1],"boven_20ms":ms.iter().filter(|v|**v>20.).count(),"eerste_ms":eerste,
        "pakket_s":uit.pakket_s,"start_s":start_s,"vram_bytes":piek,"methode":uit.methode(),"tekenmaat":maat,"reset_bij_kleur":reset,
        "lampen":z.lampen.len(),"dingen":z.dingen.len()});
    println!("{rapport}");
    fs::write(map.join("rapport.json"), serde_json::to_vec_pretty(&rapport)?)?;
    Ok(())
}

/// De Graphics uit een draaiboek ([`Draaiboek`]): alleen het laatste beeld (`stil`) of allemaal (`reeks`).
fn graphics(modus: &str, boek: &Path, bestanden: &Path, uitmap: &Path, zaal: Option<&Path>) -> Result<()> {
    let boek: Draaiboek = serde_json::from_slice(&fs::read(boek)?)?;
    fs::create_dir_all(uitmap)?;
    ensure!(uitmap.read_dir()?.next().is_none(), "uitvoermap al gebruikt");
    let mut opname = Opname::open(zaal.map(Into::into), bestanden.into(), MAAT)?;
    let mut ms = vec![];
    let bewaar = |opname: &mut Opname, naam: String| -> Result<()> {
        let rgba = opname.lees()?;
        Ok(image::save_buffer(uitmap.join(naam), &rgba, MAAT[0], MAAT[1], image::ColorType::Rgba8)?)
    };
    opname.speel(&boek, |opname, i, tijden| {
        ms.extend(tijden.iter().filter(|t| t.name == "words").map(|t| t.ms));
        if modus == "reeks" { bewaar(opname, format!("{i:04}.png")) } else { Ok(()) }
    })?;
    if modus == "stil" {
        bewaar(&mut opname, "stil.png".into())?;
    }
    opname.sluit();
    ms.sort_by(f32::total_cmp);
    if let Some(max) = ms.last() {
        println!("{}", json!({"beelden":ms.len(),"p50_ms_2d":ms[ms.len()/2],"p99_ms_2d":ms[ms.len()*99/100],"max_ms_2d":max}));
    }
    Ok(())
}

fn main() -> Result<()> {
    heaven_asset::configure(App::new("uitslagavond-tv", "Uitslagavond"));
    let args: Vec<_> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [op, map] if op == "pak" => pak(Path::new(map)),
        [modus, map, naam, uitmap] if matches!(modus.as_str(), "stil" | "reeks" | "meet") => {
            let uitmap = Path::new(uitmap);
            fs::create_dir_all(uitmap)?;
            ensure!(uitmap.read_dir()?.next().is_none(), "uitvoermap al gebruikt");
            let start = Instant::now();
            let (maat, methode) = match std::env::var("ZAAL_RECONSTRUCTIE").as_deref() {
                Ok("volledig") => (MAAT, Kwaliteit::Live.methode()),
                Ok("dlss" | "dlss-reset") => (MAAT, Settle::Network(Quality::Quality)),
                Ok("eigen") => (MAAT, Kwaliteit::Voorbeeld.methode()),
                Err(std::env::VarError::NotPresent) => {
                    let kwaliteit = Kwaliteit::voor(Rol::Ether, modus != "meet");
                    (kwaliteit.tekenmaat(MAAT), kwaliteit.methode())
                }
                _ => bail!("onbekende ZAAL_RECONSTRUCTIE"),
            };
            let (mut uit, z) = Uitgang::open(Path::new(map), maat, methode)?;
            let mut proef = Proef::nieuw(&z.profiel, naam)?;
            let resultaat = meet(&mut uit, &z, &mut proef, uitmap, modus, start);
            uit.sluit();
            resultaat
        }
        [soort, modus, boek, bestanden, uitmap, zaal @ ..]
            if soort == "graphic" && matches!(modus.as_str(), "stil" | "reeks") && zaal.len() <= 1 =>
        {
            graphics(modus, Path::new(boek), Path::new(bestanden), Path::new(uitmap), zaal.first().map(Path::new))
        }
        _ => bail!(
            "gebruik: renderer-heaven pak MAP | (stil|reeks|meet) MAP PROEF UITMAP | graphic (stil|reeks) DRAAIBOEK BESTANDEN UITMAP [ZAAL]"
        ),
    }
}

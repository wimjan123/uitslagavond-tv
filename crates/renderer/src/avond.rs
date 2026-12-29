//! Momenten op de beeldklok. Er wordt nooit een beweging uit de serverhistorie afgespeeld.
use crate::klok::{Beeldklok, Beeldtijd};
use gedeeld::{
    Graphic, Rol, Stand,
    avond::{Analysebeeld, Analysekeuze},
    sjabloon::Stijl,
};
use std::collections::BTreeMap;

#[derive(Default)]
pub(crate) struct Avond {
    vorig: Option<Standbeeld>,
    pub melding: Option<(Beeldtijd, String)>,
    pub herkomst: Option<gedeeld::onderdeel::Onderdeel>,
    pub verschuiving: Option<Beeldtijd>,
    pub grens: Option<Beeldtijd>,
    pub analyse: Option<(Analysebeeld, Option<Analysekeuze>, Beeldtijd)>,
    pub stijl: Stijl,
    pub speelt: bool,
    pub terug: bool,
    pub wijzer: Option<([u16; 2], Beeldtijd)>,
    gewezen: Option<u64>,
    pub bron: Option<(String, bool)>,
}

struct Standbeeld {
    take: u64,
    versie: u64,
    onderdeel: gedeeld::onderdeel::Onderdeel,
    aantallen: BTreeMap<String, u16>,
    combinatie: Option<(Vec<String>, bool, u32)>,
}
impl Standbeeld {
    fn van(s: &Stand) -> Option<Self> {
        let e = s.ether.as_ref()?;
        let g = &e.graphic;
        let z = g.zetelstand()?;
        let d = s.zaalprofiel.meerderheid;
        let combinatie =
            matches!(g, Graphic::Coalitie { .. } | Graphic::Coalitiebalk { .. } | Graphic::Kabinetsstand { .. }).then(
                || {
                    let mut partijen = g.invulling().coalitie;
                    partijen.sort();
                    let meerderheid = gedeeld::coalitie::Telling::van_voor(&z.set, &partijen, d).meerderheid();
                    (partijen, meerderheid, d)
                },
            );
        Some(Self {
            take: e.getoond,
            versie: e.versie,
            onderdeel: z.set.onderdeel,
            aantallen: z.set.zetels.clone(),
            combinatie,
        })
    }
}
impl Avond {
    pub fn volg(&mut self, s: &Stand, rol: Rol, klok: &Beeldklok) {
        let nu = klok.nu();
        self.stijl =
            if matches!(rol, Rol::Voorbeeld | Rol::Videowand) { s.stijl.clone() } else { s.stijl_van_ether().clone() };
        let g = match rol {
            Rol::Videowand => crate::videowand::zetelbalk(s),
            Rol::Voorbeeld => s.graphic_voor_voorbeeld().map(|g| &g.graphic),
            _ => s.ether.as_ref().map(|e| &e.graphic),
        };
        let mut analyse = if let Some(Graphic::Analyse { keuze, beeld: Some(b) }) = g {
            Some((**b).clone()).map(|b| (b, Some(keuze.clone())))
        } else {
            None
        };
        if rol == Rol::Videowand {
            self.speelt = s.avond.speelt_sinds.is_some();
            self.terug = !s.avond.momenten.is_empty() && !s.videowand.aanraking_vergrendeld;
            if let Some((hoogte, b)) = &s.avond.wandkaart {
                analyse = Some((b.clone(), Some(if *hoogte { Analysekeuze::Hoogte } else { Analysekeuze::Oppervlak })));
            } else if let Some(m) = s.avond.momenten.iter().find(|m| Some(m.nummer) == s.avond.wand) {
                analyse = Some((m.inhoud.clone(), None));
            } else if let Some(r) = &s.avond.gemeente {
                analyse =
                    Some((Analysebeeld { kop: r.naam.clone(), regel: r.waarde.clone(), ..Default::default() }, None));
            }
            if self.gewezen.replace(s.avond.gewezen).is_some_and(|oud| oud != s.avond.gewezen) {
                self.wijzer = s.avond.wijzer.map(|p| (p, nu));
            }
        }
        if self.analyse.as_ref().map(|(b, k, _)| (b, k)) != analyse.as_ref().map(|(b, k)| (b, k)) {
            self.analyse = analyse.map(|(b, k)| (b, k, nu));
        }
        self.bron = g
            .and_then(Graphic::zetelstand)
            .filter(|z| !z.set.id.is_empty())
            .map(|z| (z.set.bronregel(), z.set.verwacht()));
        if !matches!(rol, Rol::Ether | Rol::Reserve) {
            return;
        }
        let oud = self.vorig.take();
        self.vorig = Standbeeld::van(s);
        if let (Some(a), Some(b)) = (&oud, &self.vorig)
            && a.take == b.take
            && a.onderdeel == b.onderdeel
        {
            if a.versie == b.versie && a.combinatie == b.combinatie {
                return;
            }
            self.grens = match (&a.combinatie, &b.combinatie) {
                (Some((_, m, d)), Some((_, n, e))) if m != n && d == e => Some(nu),
                _ => None,
            };
            self.melding = None;
            self.verschuiving = None;
            if s.avond.bijgewerkt == Some(b.versie)
                && a.versie != b.versie
                && let Some(z) = g.and_then(Graphic::zetelstand)
            {
                let correctie = s.avond.correctie == Some(b.versie);
                let mut verschillen = Vec::new();
                for p in a.aantallen.keys().chain(b.aantallen.keys().filter(|p| !a.aantallen.contains_key(*p))) {
                    let oud = a.aantallen.get(p).copied().unwrap_or_default();
                    let nieuw = b.aantallen.get(p).copied().unwrap_or_default();
                    let delta = i32::from(nieuw) - i32::from(oud);
                    if delta == 0 {
                        continue;
                    }
                    let naam = z.partijen.iter().find(|q| q.sleutel == *p).map_or(p, |q| &q.kort);
                    let tekst = if correctie {
                        format!("{naam} {oud} naar {nieuw}")
                    } else {
                        format!(
                            "{naam} {} {} {}",
                            if delta > 0 { "wint" } else { "verliest" },
                            delta.abs(),
                            if delta.abs() == 1 { "zetel" } else { "zetels" }
                        )
                    };
                    verschillen.push((delta.abs(), tekst));
                }
                if !verschillen.is_empty() {
                    verschillen.sort_by_key(|v| std::cmp::Reverse(v.0));
                    let mut tekst = verschillen.iter().take(3).map(|v| v.1.as_str()).collect::<Vec<_>>().join(" · ");
                    if verschillen.len() > 3 {
                        tekst.push_str(&format!(" · en {} andere partijen", verschillen.len() - 3))
                    }
                    self.herkomst = z.set.info.as_ref().and_then(|i| i.herkomst);
                    if let Some(p) = self.herkomst
                        && let Some(provincie) = gedeeld::kaart::indeling().provincies.iter().find(|q| q.code == p)
                    {
                        tekst.insert_str(0, &format!("{} · ", provincie.naam));
                    }
                    if correctie {
                        tekst.insert_str(0, "Correctie · ")
                    }
                    self.melding = Some((nu, tekst));
                    self.verschuiving = Some(nu);
                }
            }
        } else {
            self.melding = None;
            self.grens = None;
            self.verschuiving = None;
        }
    }
}

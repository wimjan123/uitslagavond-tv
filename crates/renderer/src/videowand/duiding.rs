//! Duiding en tijdelijke accenten op de uitgangen, met dezelfde maten als de Videowand.
use super::*;

impl crate::avond::Avond {
    pub(crate) fn teken(
        &self,
        f: &mut Frame,
        letters: &mut Letterkast,
        breedte: u32,
        nu: crate::klok::Beeldtijd,
        wand: bool,
    ) {
        let leeg = layout2d::Beelden::new();
        let mut t = Tekenaar { vel: Vel::nieuw(letters, &leeg, None), stijl: &self.stijl };
        let k = &self.stijl.kleuren;
        let l = &self.stijl.lettertypes;
        let (vlak, tekst, accent) = (inkt(k.vlak, 0.97), inkt(k.hoofd, 1.), inkt(k.accent, 1.));
        if let Some((b, keuze, begin)) = &self.analyse {
            use gedeeld::avond::Analysekeuze::*;
            if wand {
                if b.rijen.is_empty() {
                    t.vlak(Vak::nieuw(240., 534., 1440., 118.), vlak, None);
                    t.tekst(Vak::nieuw(270., 541., 1380., 50.), &l.kop, 38., tekst, &b.kop, Uitlijning::Links);
                    t.tekst(Vak::nieuw(270., 593., 1380., 48.), &l.tekst, 34., accent, &b.regel, Uitlijning::Links);
                } else {
                    t.vlak(Vak::nieuw(0., 0., 1920., 1080.), inkt(k.vlak, 1.), None);
                    t.tekst(Vak::nieuw(102., 830., 1710., 86.), &l.kop, 64., tekst, &b.kop, Uitlijning::Links);
                    t.tekst(Vak::nieuw(102., 924., 1710., 48.), &l.tekst, 34., accent, &b.regel, Uitlijning::Links);
                    if keuze.is_some() {
                        t.tekst(terugvak(3), &l.tekst, 28., tekst, "Nederland", Uitlijning::Midden);
                    } else if self.terug {
                        for (i, naam) in ["Vorige", if self.speelt { "Pauze" } else { "Afspelen" }, "Volgende", "Nu"]
                            .into_iter()
                            .enumerate()
                        {
                            t.vlak(terugvak(i), vlak, Some((1., accent)));
                            t.tekst(terugvak(i), &l.tekst, 27., tekst, naam, Uitlijning::Midden);
                        }
                    }
                }
            }
            if !b.rijen.is_empty() || !b.stippen.is_empty() {
                t.vlak(Vak::nieuw(180., 108., 1560., 646.), vlak, None);
                let top = b
                    .rijen
                    .iter()
                    .map(|r| r.getal.unsigned_abs())
                    .max()
                    .unwrap_or(1)
                    .max(u32::from(b.referentie.unwrap_or(0)))
                    .max(1) as f32;
                if matches!(keuze, Some(Oppervlak | Hoogte)) {
                    t.stemmenkaart(
                        b,
                        matches!(keuze, Some(Hoogte)),
                        crate::kleurgolf::zacht((nu.sinds(*begin) / 1.5).clamp(0., 1.)),
                        top,
                    );
                } else if let Some((x, y)) = &b.assen {
                    t.vlak(Vak::nieuw(288., 410., 1344., 2.), inkt(k.hoofd, 0.4), None);
                    t.vlak(Vak::nieuw(959., 187., 2., 460.), inkt(k.hoofd, 0.4), None);
                    t.tekst(Vak::nieuw(326., 118., 1268., 55.), &l.kop, 30., tekst, y, Uitlijning::Midden);
                    t.tekst(Vak::nieuw(326., 674., 1268., 55.), &l.kop, 30., tekst, x, Uitlijning::Midden);
                    let punten = b
                        .rijen
                        .iter()
                        .map(|r| {
                            let [a, b] = r.plaats.unwrap_or_default();
                            Vec2::new(960. + 5.8 * a as f32, 410. - 2. * b as f32)
                        })
                        .collect::<Vec<_>>();
                    for paar in omtrek(&punten).windows(2) {
                        t.vel.streken.push(Stroke::line(paar[0], paar[1], 2., inkt(k.hoofd, 0.45)));
                    }
                    let mut bezet = Vec::<Vec2>::new();
                    for (r, p) in b.rijen.iter().zip(punten) {
                        let mut label = p;
                        let mut keuzes = (0..8)
                            .flat_map(|i| {
                                (-6..=6).map(move |j| {
                                    Vec2::new((p.x + j as f32 * 176.).clamp(350., 1570.), 220. + 54. * i as f32)
                                })
                            })
                            .collect::<Vec<_>>();
                        keuzes.sort_by(|a, b| a.distance_squared(p).total_cmp(&b.distance_squared(p)));
                        for q in keuzes {
                            if !bezet.iter().any(|v| (q.y - v.y).abs() < 53. && (q.x - v.x).abs() < 173.) {
                                label = q;
                                break;
                            }
                        }
                        bezet.push(label);
                        t.vel.streken.push(Stroke::line(p, label, 2., accent));
                        t.vlak(Vak::nieuw(label.x - 84., label.y - 25., 168., 50.), vlak, Some((2., tekst)));
                        t.vlak(
                            Vak::nieuw(label.x - 82., label.y - 23., 10., 46.),
                            inkt(r.kleur.parse().unwrap_or(k.accent), 1.),
                            None,
                        );
                        t.tekst(
                            Vak::nieuw(label.x - 69., label.y - 23., 142., 46.),
                            &l.kop,
                            31.,
                            tekst,
                            &r.naam,
                            Uitlijning::Midden,
                        );
                    }
                } else if let (Some(a), Some(z)) = (b.stippen.first(), b.stippen.last()) {
                    let x = |n: u16| {
                        if a == z { 960. } else { 312. + 1296. * (n - a) as f32 / (z - a) as f32 }
                    };
                    t.vlak(Vak::nieuw(275., 635., 1370., 2.), tekst, None);
                    let ruimte = 1296. / f32::from((z - a).max(1));
                    let straal = (ruimte * 0.44).min(10.);
                    let mut laatste_x = 0.;
                    let mut laatste = None;
                    let mut hoogte = 0;
                    for &n in &b.stippen {
                        if laatste != Some(n) {
                            if n == *a || n == *z || (x(n) - laatste_x >= 76. && x(*z) - x(n) >= 76.) {
                                laatste_x = x(n);
                                t.tekst(
                                    Vak::nieuw(x(n) - 40., 652., 80., 46.),
                                    &l.kop,
                                    32.,
                                    tekst,
                                    &n.to_string(),
                                    Uitlijning::Midden,
                                );
                            }
                            laatste = Some(n);
                            hoogte = 0;
                        }
                        t.stip(x(n), 610. - hoogte as f32 * (straal * 2. + 3.), straal, accent);
                        hoogte += 1;
                    }
                } else {
                    let stap = (548. / b.rijen.len() as f32).min(94.);
                    for (i, r) in b.rijen.iter().enumerate() {
                        let y = 431. + (i as f32 - b.rijen.len() as f32 / 2.) * stap;
                        let kleur = inkt(r.kleur.parse().unwrap_or(k.accent), 1.);
                        let stuk = 520. * r.getal.unsigned_abs() as f32 / top;
                        let breed = if r.getal == 0 { 700. } else { 485. };
                        t.tekst(Vak::nieuw(250., y, breed, stap), &l.kop, 37., tekst, &r.naam, Uitlijning::Links);
                        t.tekst(
                            Vak::nieuw(250. + breed, y, 1420. - breed, stap),
                            &l.tekst,
                            37.,
                            tekst,
                            &r.waarde,
                            Uitlijning::Rechts,
                        );
                        if stuk > 0. {
                            let x = if matches!(keuze, Some(Stromen { .. })) { 1050. } else { 760. };
                            let lengte = if matches!(keuze, Some(Stromen { .. })) { stuk * 0.52 } else { stuk };
                            t.vlak(
                                Vak::nieuw(
                                    if r.getal < 0 { x - lengte } else { x },
                                    y + stap * 0.32,
                                    lengte,
                                    stap * 0.36,
                                ),
                                kleur,
                                None,
                            )
                        }
                        if let Some(n) = b.referentie {
                            let lengte = 520. * n as f32 / top;
                            if b.contour && lengte > 0. {
                                t.vlak(
                                    Vak::nieuw(760., y + stap * 0.21, lengte, stap * 0.58),
                                    [0.; 4],
                                    Some((2., tekst)),
                                );
                            } else {
                                t.vlak(Vak::nieuw(758. + lengte, y + stap * 0.18, 4., stap * 0.64), tekst, None);
                            }
                        }
                    }
                }
            }
        } else if let Some((begin, tekstje)) = &self.melding
            && nu.sinds(*begin) < 6.
        {
            t.vlak(Vak::nieuw(130., 48., 1660., 76.), vlak, None);
            let x = if let Some(provincie) = self.herkomst {
                // Eén korte oplichting. Nooit zelf een verband afleiden uit de binnenkomsttijd.
                let f = (nu.sinds(*begin) / 1.2).clamp(0., 1.);
                let sterkte = 0.55 + 0.45 * (f * std::f32::consts::PI).sin();
                let midden = Vec2::new(192., 86.);
                let teken = |p: Vec2| midden + (p - Vec2::new(960., 432.)) * 0.105;
                for &(code, a, b) in contouren() {
                    let (breedte, kleur) =
                        if code == provincie { (2.6, inkt(k.accent, sterkte)) } else { (1., inkt(k.hoofd, 0.28)) };
                    t.vel.streken.push(Stroke::line(teken(a), teken(b), breedte, kleur));
                }
                238.
            } else {
                156.
            };
            t.tekst(Vak::nieuw(x, 51., 1764. - x, 70.), &l.kop, 39., tekst, tekstje, Uitlijning::Midden);
        } else if let Some((bron, verwacht)) = &self.bron {
            fn heeft(s: &[Stroke], bron: &str) -> bool {
                s.iter().any(|s| match s {
                    Stroke::Write { text, .. } => text.contains(bron),
                    Stroke::Group { strokes, .. } => heeft(strokes, bron),
                    _ => false,
                })
            }
            if !heeft(&f.words, bron) {
                let y = if wand { 116. } else { 48. };
                let w = (bron.chars().count() as f32 * 16. + 56.).clamp(410., 1480.);
                t.vlak(Vak::nieuw(960. - w / 2., y, w, 53.), vlak, None);
                t.vlak(
                    Vak::nieuw(973. - w / 2., y + 16., 20., 20.),
                    if *verwacht { [0.; 4] } else { accent },
                    Some((2., accent)),
                );
                t.tekst(Vak::nieuw(999. - w / 2., y, w - 52., 53.), &l.tekst, 28., tekst, bron, Uitlijning::Midden);
            }
        }
        if wand && self.terug && self.analyse.as_ref().is_none_or(|(b, _, _)| b.rijen.is_empty()) {
            t.vlak(terugvak(0), inkt(k.vlak, 0.65), None);
            t.tekst(terugvak(0), &l.tekst, 26., tekst, "Terugblik", Uitlijning::Midden);
        }
        if wand
            && let Some(([x, y], begin)) = self.wijzer
            && nu.sinds(begin) < 1.6
        {
            t.stip(x as f32, y as f32, 24., inkt(k.accent, 0.56));
            t.stip(x as f32, y as f32, 9., tekst);
        }
        op_pixels(&mut t.vel.streken, breedte as f32 / BREEDTE);
        f.words.extend(t.vel.streken);
    }
}

impl Tekenaar<'_> {
    fn stip(&mut self, x: f32, y: f32, r: f32, k: Ink) {
        self.vel.streken.push(Stroke::Card {
            rect: vak(x - r, y - r, 2. * r, 2. * r),
            radii: [r; 4],
            fill: Fill::Ink(k),
            border: None,
        })
    }

    fn stemmenkaart(&mut self, b: &gedeeld::avond::Analysebeeld, hoogte: bool, f: f32, top: f32) {
        let (k, l) = (&self.stijl.kleuren, &self.stijl.lettertypes);
        let (tekst, accent) = (inkt(k.hoofd, 1.), inkt(k.accent, 0.94));
        self.vel.streken.extend(contouren().iter().map(|(_, a, b)| Stroke::line(*a, *b, 1.6, inkt(k.hoofd, 0.46))));
        for (i, r) in b.rijen.iter().enumerate() {
            let Some(p) = kaart::svgkaart().provincies.iter().find(|p| p.naam == r.naam) else {
                continue;
            };
            let [x, y] = kaartpunt(p.labelpunt).to_array();
            let aandeel = r.getal as f32 / top;
            let (x0, y0) = if x < 960. { (242., 167.) } else { (1262., 167.) };
            let n = b.rijen[..i]
                .iter()
                .filter(|v| {
                    kaart::svgkaart()
                        .provincies
                        .iter()
                        .any(|q| q.naam == v.naam && (kaartpunt(q.labelpunt).x < 960.) == (x < 960.))
                })
                .count();
            let regel = y0 + n as f32 * 67.;
            let letter = (b'A' + i as u8) as char;
            self.tekst(
                Vak::nieuw(x0, regel, 310., 52.),
                &l.tekst,
                28.,
                tekst,
                &format!("{letter}   {}", r.naam),
                Uitlijning::Links,
            );
            self.tekst(Vak::nieuw(x0 + 305., regel, 144., 52.), &l.kop, 29., accent, &r.waarde, Uitlijning::Rechts);
            let midden = if hoogte {
                let h = 78. * aandeel * f;
                self.vlak(Vak::nieuw(x - 12., y - h, 24., h.max(1.)), accent, None);
                self.stip(x, y, 4., tekst);
                y + 17.
            } else {
                let straal = 32. * (1. - f + f * aandeel).sqrt();
                self.stip(x, y, straal, accent);
                if straal < 14. { y + straal + 15. } else { y }
            };
            self.tekst(
                Vak::nieuw(x - 17., midden - 16., 34., 32.),
                &l.kop,
                22.,
                if hoogte || midden != y { tekst } else { inkt(k.vlak, 1.) },
                &letter.to_string(),
                Uitlijning::Midden,
            );
        }
    }
}

/// Convexe omtrek van de geselecteerde punten, met ruimte voor de labels.
fn omtrek(punten: &[Vec2]) -> Vec<Vec2> {
    let mut hoeken = punten
        .iter()
        .flat_map(|p| {
            [Vec2::new(-95., -34.), Vec2::new(95., -34.), Vec2::new(95., 34.), Vec2::new(-95., 34.)].map(|d| *p + d)
        })
        .collect::<Vec<_>>();
    hoeken.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    hoeken.dedup();
    let mut rand = Vec::new();
    for _ in 0..2 {
        let start = rand.len();
        for p in &hoeken {
            while rand.len() >= start + 2 {
                let b: Vec2 = rand[rand.len() - 1];
                let a: Vec2 = rand[rand.len() - 2];
                if (b - a).perp_dot(*p - b) > 0. {
                    break;
                }
                rand.pop();
            }
            rand.push(*p);
        }
        rand.pop();
        hoeken.reverse();
    }
    if let Some(&eerste) = rand.first() {
        rand.push(eerste)
    }
    rand
}

pub(super) fn kaartpunt(p: [f64; 2]) -> Vec2 {
    let [x, y, w, h] = kaart::svgkaart().view_box;
    Vec2::new(960. + ((p[0] - x - w / 2.) * 0.00189) as f32, 432. + ((p[1] - y - h / 2.) * 0.00189) as f32)
}
fn contouren() -> &'static Vec<(gedeeld::onderdeel::Onderdeel, Vec2, Vec2)> {
    static LIJNEN: std::sync::OnceLock<Vec<(gedeeld::onderdeel::Onderdeel, Vec2, Vec2)>> = std::sync::OnceLock::new();
    LIJNEN.get_or_init(|| {
        let mut lijnen = Vec::new();
        for p in &kaart::svgkaart().provincies {
            for deel in p.pad.split('M').skip(1) {
                let mut punten = deel.trim().trim_end_matches('Z').split_whitespace().filter_map(|s| {
                    let (x, y) = s.split_once(',')?;
                    Some(kaartpunt([x.parse().ok()?, y.parse().ok()?]))
                });
                let Some(begin) = punten.next() else { continue };
                let mut vorig = begin;
                for punt in punten.chain([begin]) {
                    if vorig.distance(punt) > 9. || (punt == begin && punt != vorig) {
                        lijnen.push((p.code, vorig, punt));
                        vorig = punt;
                    }
                }
            }
        }
        lijnen
    })
}

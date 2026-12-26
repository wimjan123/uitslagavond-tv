//! De Kleurovergang in de Zaal, als rekensom: bij een nieuwe verdeling blijven de Stoelen staan en
//! verandert alleen hun kleur. Als Golf van links naar rechts (besluit #7), door Vervagen, alle
//! Stoelen tegelijk, of als Opbouw, één Partij tegelijk. De snelheid van de Stijl maakt de
//! overgang korter of langer.

use gedeeld::Kleur;
use gedeeld::opbouw::Tempo;
use gedeeld::sjabloon::{Kleurovergang, Opbouwwijze, Overgangsvorm};

/// Het deel van de golf waarin één Stoel van de oude naar de nieuwe kleur overvloeit.
const OVERVLOEI: f32 = 0.25;

/// Bij de Opbouw: hoe snel de zachte gloed van een Stoel wegzakt nadat hij zijn kleur kreeg, en
/// hoe snel een Partij na haar beurt niet meer de lichtste is, als deel van de tijd per Partij.
const GLOED_WEG: f32 = gedeeld::opbouw::BOOG_GLOED_UITLOOP;

/// De duur van de overgang in seconden bij deze snelheid van de Stijl (in procent); bij de
/// Opbouw de tijd per Partij.
pub fn duur(overgang: Kleurovergang, snelheid: u16) -> f32 {
    f32::from(overgang.duur_ms) / 1000.0 * 100.0 / f32::from(snelheid.max(10))
}

/// Hoe ver de Stoel op plaats `rang` van links (0 tot en met `laatste`) is op `t` seconden in een
/// overgang van `duur` seconden: 0 nog de oude kleur, 1 de nieuwe.
pub fn voortgang(vorm: Overgangsvorm, rang: usize, laatste: usize, t: f32, duur: f32) -> f32 {
    match vorm {
        Overgangsvorm::Golf => {
            let deel = rang as f32 / laatste.max(1) as f32;
            let start = deel * (1.0 - OVERVLOEI) * duur;
            ((t - start) / (OVERVLOEI * duur)).clamp(0.0, 1.0)
        }
        // de Opbouw rekent zelf (zie [`Opbouw`]); hier telt hij als Vervagen
        Overgangsvorm::Vervagen | Overgangsvorm::Opbouw => zacht((t / duur.max(1e-3)).clamp(0.0, 1.0)),
    }
}

/// In PS loopt ook de zachte Vervaging langs de U-boog.
pub fn vervaag_langs_boog(rang: usize, laatste: usize, t: f32, duur: f32) -> f32 {
    let start = rang as f32 / laatste.max(1) as f32 * duur * 0.5;
    zacht(((t - start) / (duur * 0.5).max(1e-3)).clamp(0.0, 1.0))
}

/// De Opbouw (zie [`gedeeld::opbouw`]): eerst worden alle Stoelen donker (de inleiding), dan krijgt
/// elke stap zijn kleur, de grootste groep eerst, en houdt die. Een stap is een groep Stoelen met
/// dezelfde nieuwe kleur; hoe zijn Stoelen hun kleur krijgen, zegt de [`Opbouwwijze`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Opbouw {
    /// De kleur van elke stap, op volgorde.
    pub stappen: Vec<Kleur>,
    /// De stap van elke Stoel; `None`: hij krijgt geen kleur en gaat in de inleiding meteen
    /// naar zijn eigen leer.
    pub stap_van: Vec<Option<usize>>,
    /// Seconden per Partij uit de Kleurovergang; de beurt van een Partij hangt ook af van haar
    /// aantal Stoelen ([`gedeeld::opbouw::stapduur`]).
    pub per_stap: f32,
    /// Het tempo van de Opbouwwijze.
    tempo: Tempo,
    /// Wanneer elke stap begint en hoe lang hij duurt, in seconden.
    begin: Vec<f32>,
    lengte: Vec<f32>,
    /// In welk deel van zijn beurt de Stoelen van elke stap van links naar rechts beginnen.
    spreiding: Vec<f32>,
    /// Wanneer elke Stoel zijn kleur begint te krijgen, in seconden.
    stoel_begin: Vec<f32>,
    /// Alleen bij de U-boog: de stoelindex bij elk vakje van de Zetelstrook.
    stoelvolgorde: Vec<usize>,
}

/// Waar een Stoel in de Opbouw is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Opbouwdeel {
    /// Van de oude kleur naar de wachtkleur (of zijn eigen leer), 0 tot 1.
    Donker(f32),
    /// Van de wachtkleur naar de nieuwe kleur, 0 tot 1.
    Oplichten(f32),
}

impl Opbouw {
    /// De stappen bij deze nieuwe kleuren (in de volgorde van [`gedeeld::Stoel::alle`]) en de
    /// plaats van elke Stoel van links naar rechts: per kleur een stap, de grootste eerst, bij
    /// gelijke grootte de meest linkse eerst.
    pub fn nieuw(naar: &[Option<Kleur>], rang: &[usize], per_stap: f32, wijze: Opbouwwijze) -> Self {
        let groepen = gedeeld::opbouw::groepen(naar, rang);
        let stappen: Vec<_> = groepen.iter().map(|&(kleur, n, _)| (kleur, n)).collect();
        let stap_van = naar.iter().map(|k| k.and_then(|k| stappen.iter().position(|&(kleur, _)| kleur == k))).collect();
        Self::bouw(&stappen, stap_van, rang, per_stap, wijze, Vec::new())
    }

    pub fn langs_boog(
        naar: &[Option<Kleur>],
        rang: &[usize],
        stoelvolgorde: &[usize],
        per_stap: f32,
        wijze: Opbouwwijze,
    ) -> Self {
        let (stappen, stap_van) = gedeeld::opbouw::stappen_langs_boog(naar, stoelvolgorde);
        let per_stap = gedeeld::opbouw::tijd_per_boog(&stappen, per_stap, wijze);
        Self::bouw(&stappen, stap_van, rang, per_stap, wijze, stoelvolgorde.to_vec())
    }

    fn bouw(
        groepen: &[(Kleur, usize)],
        stap_van: Vec<Option<usize>>,
        rang: &[usize],
        per_stap: f32,
        wijze: Opbouwwijze,
        stoelvolgorde: Vec<usize>,
    ) -> Self {
        let tempo = gedeeld::opbouw::tempo(wijze);
        let stappen: Vec<Kleur> = groepen.iter().map(|&(kleur, _)| kleur).collect();
        let lengte: Vec<f32> = groepen.iter().map(|&(_, n)| gedeeld::opbouw::stapduur(n, per_stap, wijze)).collect();
        // zonder vaste spreiding staan n Stoelen op gelijke afstand in de beurt, de eerste aan
        // het begin: de volgende Partij volgt dan in hetzelfde ritme
        let spreiding: Vec<f32> = groepen.iter().map(|&(_, n)| gedeeld::opbouw::spreiding(wijze, n)).collect();
        let mut begin = Vec::with_capacity(lengte.len());
        let mut t = gedeeld::opbouw::INLEIDING * per_stap;
        for l in &lengte {
            begin.push(t);
            t += l;
        }
        // binnen een stap: van de meest linkse tot de meest rechtse Stoel
        let mut randen = vec![(usize::MAX, 0usize); stappen.len()];
        for (i, k) in stap_van.iter().enumerate() {
            if let Some(k) = *k {
                let r = rang.get(i).copied().unwrap_or(i);
                randen[k] = (randen[k].0.min(r), randen[k].1.max(r));
            }
        }
        let stoel_begin = stap_van
            .iter()
            .enumerate()
            .map(|(i, k)| match *k {
                Some(k) => {
                    let (links, rechts) = randen[k];
                    let r = rang.get(i).copied().unwrap_or(i);
                    let plek = (r - links) as f32 / (rechts - links).max(1) as f32;
                    begin[k] + plek * spreiding[k] * lengte[k]
                }
                None => 0.0,
            })
            .collect();
        Opbouw { stappen, stap_van, per_stap, tempo, begin, lengte, spreiding, stoel_begin, stoelvolgorde }
    }

    /// Hoe lang één Stoel erover doet om zijn kleur te krijgen, in seconden.
    fn oplichten(&self) -> f32 {
        self.tempo.oplichten * self.per_stap
    }

    fn inleiding(&self) -> f32 {
        gedeeld::opbouw::INLEIDING * self.per_stap
    }

    /// Wanneer de laatste stap voorbij is.
    fn alle_stappen(&self) -> f32 {
        self.inleiding() + self.lengte.iter().sum::<f32>()
    }

    /// Hoe lang de hele Opbouw duurt: tot de laatste Partij niet meer actief is en de gloed van de
    /// laatste Stoel helemaal weg is. Eerder stoppen liet een restje gloed op de Stoelen staan.
    pub fn duur(&self) -> f32 {
        let laatste_gloed = self
            .stap_van
            .iter()
            .zip(&self.stoel_begin)
            .filter(|(k, _)| k.is_some())
            .map(|(_, s)| s + self.oplichten())
            .fold(0.0, f32::max);
        self.alle_stappen().max(laatste_gloed) + GLOED_WEG * self.per_stap
    }

    /// Hoe lang stap `k` duurt, in seconden.
    pub fn lengte(&self, k: usize) -> f32 {
        self.lengte.get(k).copied().unwrap_or(self.per_stap)
    }

    /// Hoe sterk Stoel `i` op `t` seconden zacht gloeit (0 tot 1): op het moment dat hij zijn
    /// kleur krijgt het sterkst, daarna zakt het rustig weg.
    pub fn gloed(&self, i: usize, t: f32) -> f32 {
        let Some(start) = self.stap_van.get(i).copied().flatten().map(|_| self.stoel_begin[i]) else {
            return 0.0;
        };
        let top = start + self.oplichten();
        if t < start {
            0.0
        } else if t < top {
            zacht((t - start) / (self.oplichten()))
        } else {
            1.0 - zacht(((t - top) / (GLOED_WEG * self.per_stap)).min(1.0))
        }
    }

    /// Hoe ver Stoel `i` op `t` seconden bij de Partij hoort die aan de beurt is (0 tot 1): dat
    /// komt op met zijn kleur, blijft tot het eind van haar beurt en zakt daarna rustig weg.
    pub fn actief(&self, i: usize, t: f32) -> f32 {
        let Some(k) = self.stap_van.get(i).copied().flatten() else { return 0.0 };
        let start = self.stoel_begin[i];
        let top = start + self.oplichten();
        // de laatste Stoel van een korte beurt is pas na het eind van de beurt op zijn top: dan
        // zakt hij vanaf daar weg, zonder sprong
        let uit = (self.begin[k] + self.lengte[k]).max(top);
        if t < start {
            0.0
        } else if t < top {
            zacht((t - start) / (self.oplichten()))
        } else if t < uit {
            1.0
        } else {
            1.0 - zacht(((t - uit) / (GLOED_WEG * self.per_stap)).min(1.0))
        }
    }

    /// Waar Stoel `i` is op `t` seconden.
    pub fn deel(&self, i: usize, t: f32) -> Opbouwdeel {
        let inleiding = self.inleiding();
        match self.stap_van.get(i).copied().flatten() {
            Some(_) if t >= inleiding => {
                let start = self.stoel_begin[i];
                Opbouwdeel::Oplichten(zacht(((t - start) / (self.oplichten())).clamp(0.0, 1.0)))
            }
            _ => Opbouwdeel::Donker(zacht((t / inleiding.max(1e-3)).clamp(0.0, 1.0))),
        }
    }

    pub fn vak_in_strook(&self, rang: usize, kleur: Kleur, plek: f32, tijd: f32) -> f32 {
        if let Some(&stoel) = self.stoelvolgorde.get(rang)
            && self.stap_van[stoel].is_some_and(|stap| self.stappen[stap] == kleur)
        {
            return match self.deel(stoel, tijd) {
                Opbouwdeel::Donker(_) => 0.0,
                Opbouwdeel::Oplichten(deel) => deel,
            };
        }
        self.stap_van_kleur(kleur).map_or(1.0, |stap| self.vak(stap, plek, tijd))
    }

    /// De stap met deze kleur.
    pub fn stap_van_kleur(&self, k: Kleur) -> Option<usize> {
        self.stappen.iter().position(|s| *s == k)
    }

    /// Wanneer stap `k` begint, in seconden.
    pub fn begin(&self, k: usize) -> f32 {
        self.begin.get(k).copied().unwrap_or(0.0)
    }

    /// Hoe ver een Zetel van stap `k` op plaats `plek` in haar blok (0 de meest linkse, 1 de
    /// meest rechtse) op `t` seconden zijn kleur heeft (0 tot 1): op hetzelfde moment als de
    /// Stoel op die plaats in de Zaal, voor de Zetelstrook van de Zetelverdeling.
    pub fn vak(&self, k: usize, plek: f32, t: f32) -> f32 {
        let (Some(begin), Some(lengte)) = (self.begin.get(k), self.lengte.get(k)) else { return 1.0 };
        let start = begin + plek.clamp(0.0, 1.0) * self.spreiding[k] * lengte;
        zacht(((t - start) / (self.oplichten())).clamp(0.0, 1.0))
    }

    /// De stap die op `t` seconden aan de beurt is, met de seconden sinds hij begon; `None` in de
    /// inleiding en na de laatste stap.
    pub fn stap(&self, t: f32) -> Option<(usize, f32)> {
        (0..self.stappen.len()).find_map(|k| {
            let na = t - self.begin[k];
            (na >= 0.0 && na < self.lengte[k]).then_some((k, na))
        })
    }
}

/// Zacht starten en stoppen.
pub fn zacht(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    use Overgangsvorm::{Golf, Vervagen};

    fn golf(rang: usize, laatste: usize, t: f32, duur: f32) -> f32 {
        voortgang(Golf, rang, laatste, t, duur)
    }

    #[test]
    fn de_golf_loopt_in_een_seconde_van_links_naar_rechts() {
        let d = duur(Kleurovergang::default(), 100);
        assert_eq!(d, 1.0);
        // de meest linkse Stoel begint meteen en is na een kwart seconde klaar
        assert_eq!(golf(0, 149, 0.0, d), 0.0);
        assert_eq!(golf(0, 149, 0.25, d), 1.0);
        // de meest rechtse begint na driekwart seconde en is na een seconde klaar
        assert_eq!(golf(149, 149, 0.75, d), 0.0);
        assert!(golf(149, 149, 0.875, d) > 0.4 && golf(149, 149, 0.875, d) < 0.6);
        assert_eq!(golf(149, 149, 1.0, d), 1.0);
        // halverwege: links klaar, rechts nog niet begonnen
        assert_eq!(golf(20, 149, 0.5, d), 1.0);
        assert_eq!(golf(130, 149, 0.5, d), 0.0);
    }

    #[test]
    fn de_snelheid_van_de_stijl_maakt_de_golf_korter_of_langer() {
        let g = Kleurovergang::default();
        assert_eq!(duur(g, 200), 0.5);
        assert_eq!(duur(g, 50), 2.0);
        assert_eq!(golf(149, 149, 0.5, duur(g, 200)), 1.0);
    }

    fn k(r: u8) -> Option<Kleur> {
        Some(Kleur { r, g: 0, b: 0 })
    }

    #[test]
    fn de_opbouw_begint_met_de_grootste_partij_en_bij_gelijke_grootte_links() {
        // van links naar rechts: twee van 1, drie van 2, geen kleur, twee van 3
        let naar = [k(1), k(1), k(2), k(2), k(2), None, k(3), k(3)];
        let rang: Vec<usize> = (0..naar.len()).collect();
        let o = Opbouw::nieuw(&naar, &rang, 1.0, Opbouwwijze::Vullen);
        assert_eq!(o.stappen, [k(2), k(1), k(3)].map(Option::unwrap));
        assert_eq!(o.stap_van, [Some(1), Some(1), Some(0), Some(0), Some(0), None, Some(2), Some(2)]);
        // een halve stap donker, drie beurten (0,72 + 0,68 + 0,68); de laatste Stoel krijgt zijn
        // kleur op 0,7 van de laatste beurt en gloeit dan nog op en weer weg
        let laatste = 0.5 + 0.72 + 0.68 + 0.7 * 0.68;
        assert!((o.duur() - (laatste + 0.45 + GLOED_WEG)).abs() < 1e-5, "{}", o.duur());
        let eind = o.duur();
        assert!((0..naar.len()).all(|i| o.gloed(i, eind) == 0.0 && o.actief(i, eind) == 0.0), "aan het eind gloeit niets meer");
    }

    #[test]
    fn in_de_opbouw_licht_elke_stap_pas_op_als_hij_aan_de_beurt_is_en_houdt_zijn_kleur() {
        let naar = [k(1), k(2), k(2), None];
        let o = Opbouw::nieuw(&naar, &[0, 1, 2, 3], 1.5, Opbouwwijze::Vullen);
        let inleiding = 0.75;
        // eerst wordt alles donker, ook de Stoel zonder kleur (die gaat naar zijn leer)
        assert_eq!(o.deel(0, 0.0), Opbouwdeel::Donker(0.0));
        assert_eq!(o.deel(3, inleiding), Opbouwdeel::Donker(1.0));
        assert_eq!(o.stap(0.5), None);
        // stap 0 (de twee van kleur 2) licht op, de Stoel van kleur 1 wacht nog donker
        let stap0 = o.lengte(0);
        assert!((stap0 - 1.5 * 0.68).abs() < 1e-5);
        assert_eq!(o.deel(1, inleiding + 0.68), Opbouwdeel::Oplichten(1.0));
        assert_eq!(o.deel(0, inleiding + 0.3), Opbouwdeel::Oplichten(0.0));
        assert_eq!(o.stap(inleiding + 0.3).map(|s| s.0), Some(0));
        // stap 1 begint na stap 0
        assert_eq!(o.stap(inleiding + stap0 + 0.01).map(|s| s.0), Some(1));
        // en stap 0 houdt zijn kleur
        assert_eq!(o.deel(1, o.duur()), Opbouwdeel::Oplichten(1.0));
        assert_eq!(o.stap(o.duur()), None, "na de laatste stap");
    }

    #[test]
    fn een_partij_vult_haar_blok_van_links_naar_rechts() {
        let naar = [k(1); 10];
        let rang: Vec<usize> = (0..10).collect();
        let o = Opbouw::nieuw(&naar, &rang, 1.5, Opbouwwijze::Vullen);
        let begin = 0.75;
        assert_eq!(o.deel(0, begin), Opbouwdeel::Oplichten(0.0));
        let Opbouwdeel::Oplichten(links) = o.deel(0, begin + 0.5) else { panic!() };
        let Opbouwdeel::Oplichten(rechts) = o.deel(9, begin + 0.5) else { panic!() };
        assert!(links > 0.5 && rechts == 0.0, "links al bijna in kleur, rechts nog niet: {links} {rechts}");
    }

    #[test]
    fn de_gloed_is_zacht_en_een_partij_is_tot_het_eind_van_haar_beurt_actief() {
        let o = Opbouw::nieuw(&[k(1), k(2), k(2), None], &[0, 1, 2, 3], 1.0, Opbouwwijze::Vullen);
        // stap 0 (kleur 2) van 0,5 tot 1,14, stap 1 (kleur 1) daarna
        assert_eq!(o.gloed(1, 0.4), 0.0);
        assert_eq!(o.gloed(1, 0.95), 1.0, "op zijn sterkst als hij zijn kleur heeft");
        assert!(o.gloed(1, 1.2) > 0.0 && o.gloed(1, 1.2) < 1.0, "daarna zakt hij weg");
        assert_eq!(o.gloed(1, 1.6), 0.0);
        assert_eq!(o.actief(1, 1.1), 1.0, "tot het eind van haar beurt");
        assert!(o.actief(1, 1.3) > 0.0 && o.actief(1, 1.3) < 1.0, "zakt daarna weg");
        assert_eq!(o.actief(1, 1.8), 0.0);
        assert_eq!(o.actief(3, 1.0), 0.0, "zonder kleur niets");
        // de rechtse Stoel van kleur 2 is pas na het eind van de beurt op zijn top: geen sprong
        let mut vorige = 0.0;
        for i in 0..400 {
            let a = o.actief(2, i as f32 * 0.005);
            assert!((a - vorige).abs() < 0.05, "sprong op {}: {vorige} naar {a}", i as f32 * 0.005);
            vorige = a;
        }
    }

    #[test]
    fn bij_samen_krijgen_alle_stoelen_van_een_partij_tegelijk_hun_kleur() {
        let naar = [k(1); 10];
        let rang: Vec<usize> = (0..10).collect();
        let o = Opbouw::nieuw(&naar, &rang, 1.5, Opbouwwijze::Samen);
        for t in [0.75, 1.0, 1.3, 2.0] {
            assert!((0..10).all(|i| o.deel(i, t) == o.deel(0, t)), "op {t} allemaal gelijk");
            assert_eq!(o.vak(0, 0.0, t), o.vak(0, 1.0, t));
        }
        assert_eq!(o.deel(9, o.duur()), Opbouwdeel::Oplichten(1.0));
    }

    #[test]
    fn vloeiend_licht_stoel_voor_stoel_op_in_een_gelijk_ritme_ook_over_de_partijen_heen() {
        // drie van kleur 1, dan twee van kleur 2
        let naar = [k(1), k(1), k(1), k(2), k(2)];
        let rang: Vec<usize> = (0..5).collect();
        let o = Opbouw::nieuw(&naar, &rang, 1.0, Opbouwwijze::Vloeiend);
        let begin: Vec<f32> = (0..5).map(|i| o.stoel_begin[i]).collect();
        assert!(begin.windows(2).all(|w| w[1] > w[0]), "van links naar rechts: {begin:?}");
        // binnen een Partij even ver uit elkaar, en de volgende Partij sluit aan zonder sprong
        let binnen = begin[1] - begin[0];
        assert!((begin[2] - begin[1] - binnen).abs() < 1e-5);
        let over = begin[3] - begin[2];
        assert!(over > 0.0 && over < 2.0 * binnen, "{binnen} {over}");
        // elke Stoel vloeit lang over: er zijn er meer tegelijk onderweg
        let t = begin[2] + 0.1;
        let onderweg = (0..5).filter(|&i| matches!(o.deel(i, t), Opbouwdeel::Oplichten(x) if x > 0.0 && x < 1.0)).count();
        assert!(onderweg >= 3, "{onderweg}");
        // de Zetelstrook loopt gelijk op met de Stoelen
        assert!(
            (o.vak(0, 0.5, begin[1] + 0.3)
                - match o.deel(1, begin[1] + 0.3) {
                    Opbouwdeel::Oplichten(x) => x,
                    _ => panic!(),
                })
            .abs()
                < 1e-5
        );
    }

    #[test]
    fn vervagen_laat_alle_stoelen_tegelijk_en_zacht_overvloeien() {
        let d = duur(Kleurovergang::standaard(Vervagen), 100);
        assert_eq!(d, 1.5);
        for rang in [0, 75, 149] {
            assert_eq!(voortgang(Vervagen, rang, 149, 0.0, d), 0.0);
            assert_eq!(voortgang(Vervagen, rang, 149, 0.75, d), 0.5, "halverwege, links en rechts gelijk");
            assert_eq!(voortgang(Vervagen, rang, 149, d, d), 1.0);
        }
        // zacht: in het eerste tiende nog maar een paar procent
        assert!(voortgang(Vervagen, 0, 149, 0.15, d) < 0.05);
    }
}

#[cfg(test)]
mod eerste_kamer {
    use super::*;

    #[test]
    fn de_u_boog_volgt_de_vulvolgorde_ook_bij_herhaalde_kleuren() {
        let profiel = gedeeld::zaalprofiel::eerste_kamer_proef();
        let mut rang = vec![0; profiel.stoelaantal];
        for (r, &i) in profiel.stoelvolgorde.iter().enumerate() {
            rang[i] = r;
        }
        let rood: Kleur = "#cc0000".parse().unwrap();
        let blauw: Kleur = "#0044cc".parse().unwrap();
        let naar: Vec<_> = profiel.verdeel([(rood, 1), (blauw, 73), (rood, 1)]).into_iter().map(Some).collect();
        let eerste = profiel.stoelvolgorde[0];
        let laatste = profiel.stoelvolgorde[74];
        for wijze in [Opbouwwijze::Samen, Opbouwwijze::Vullen, Opbouwwijze::Vloeiend] {
            let opbouw = Opbouw::langs_boog(&naar, &rang, &profiel.stoelvolgorde, 1.5, wijze);
            assert!((opbouw.duur() - 20.0).abs() < 0.001);
            assert!(opbouw.vak_in_strook(0, rood, 0.0, 10.0) > 0.99);
            assert_eq!(opbouw.vak_in_strook(74, rood, 0.0, 10.0), 0.0);
            assert_eq!(opbouw.deel(laatste, 20.0), Opbouwdeel::Oplichten(1.0));
        }
        assert_eq!(voortgang(Overgangsvorm::Golf, rang[eerste], 74, 0.5, 1.0), 1.0);
        assert_eq!(voortgang(Overgangsvorm::Golf, rang[laatste], 74, 0.5, 1.0), 0.0);
        assert_eq!(vervaag_langs_boog(rang[eerste], 74, 0.5, 1.0), 1.0);
        assert_eq!(vervaag_langs_boog(rang[laatste], 74, 0.5, 1.0), 0.0);
        assert_eq!(vervaag_langs_boog(rang[laatste], 74, 1.0, 1.0), 1.0);
    }
}

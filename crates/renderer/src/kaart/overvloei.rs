//! De wissel tussen de Zaal, de Kaart en de studio in de Ether (ADR 0005), op de klok van de uitgang.
//!
//! Binnen één wereld komt het nieuwe beeld op uit een donkere doek. Bij een wissel van wereld vloeit het oude beeld echt
//! over in het nieuwe. Staat het AR-paneel in beeld, dan vliegt het land zelf: de sprong.

use gedeeld::Stand;
use gedeeld::kaart::Wereld;
use heaven_asset::Ink;

use super::vloei;
use crate::klok::{Beeldklok, Beeldtijd};

/// Vanaf hier, in seconden van de sprong, ligt het land van het AR-paneel precies op dat van de
/// Kaart. In de rest van de tijd neemt de Kaart het over.
pub const SPRONG_AAN: f32 = 1.2;
/// Vanaf hier komen de cijfers in volledig beeld op.
const SPRONG_CIJFERS: f32 = 0.85;
const DOEK: [f32; 3] = [0.05, 0.06, 0.08];
const DOEK_DEKKING: f32 = 0.92;

/// Volgt de Take met Overvloeien in de Stand. Eén per uitgang.
#[derive(Clone, Copy, Debug, Default)]
pub struct Overvloei {
    laatste: Option<u64>,
    begin: Option<Beeldtijd>,
    wissel: Wissel,
}

impl Overvloei {
    /// Roep aan bij elke nieuwe Stand. `wereld` is waar de camera van de Ether nu staat: die volgt de server iets later
    /// dan de Stand. De eerste Stand begint geen overvloeier.
    pub fn volg(&mut self, stand: &Stand, wereld: Wereld, klok: &Beeldklok) {
        let c = &stand.camera;
        let nieuw = self.laatste.is_some_and(|l| c.overvloei_sinds > l);
        if self.laatste.is_none() || nieuw {
            self.laatste = Some(c.overvloei_sinds);
        }
        if nieuw {
            let (naar, _) = stand.wereld_en_provincie_van(&c.standpunt);
            let duur = (f32::from(c.overvloei_nu_ms.unwrap_or(c.overvloei_ms)) / 1000.0).max(0.15);
            self.begin = Some(klok.nu());
            self.wissel = Wissel { resterend: duur, duur, van: wereld, naar: (naar != wereld).then_some(naar), sprong: c.sprong };
        } else if c.knip && c.sinds > c.overvloei_sinds {
            // een Cut na het begin van de overvloeier: meteen het nieuwe beeld
            self.begin = None;
        }
    }

    /// Hoe ver de overvloeier in dit beeld is.
    pub fn nu(&self, klok: &Beeldklok) -> Wissel {
        let voorbij = self.begin.map_or(f32::INFINITY, |b| klok.nu().sinds(b));
        Wissel { resterend: (self.wissel.duur - voorbij).max(0.0), ..self.wissel }
    }
}

/// Een overvloeier op één moment. Zonder overvloeier staat alleen de wereld van de camera in beeld.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Wissel {
    resterend: f32,
    duur: f32,
    /// Bij een wissel van wereld: waar de Ether vandaan komt en heen gaat.
    van: Wereld,
    naar: Option<Wereld>,
    sprong: bool,
}

impl Wissel {
    /// Bij een wissel van wereld: waar hij heen gaat en hoe ver hij is (0 tot 1, zacht begin en eind).
    pub fn wereldwissel(&self) -> Option<(Wereld, f32)> {
        let naar = self.naar.filter(|_| self.resterend > 0.0)?;
        Some((naar, vloei(1.0 - self.resterend / self.duur)))
    }

    /// Tijdens de sprong tussen het AR-paneel en de Kaart: hoeveel seconden hij onderweg is naar de
    /// Kaart. Terug naar de studio loopt dezelfde tijd achteruit.
    pub fn sprong(&self) -> Option<f32> {
        let naar = self.naar.filter(|_| self.sprong && self.resterend > 0.0)?;
        Some(if naar == Wereld::Kaart { self.duur - self.resterend } else { self.resterend })
    }

    /// Of het land nog bij het AR-paneel hoort en de Kaart alleen haar achtergrond toont, en hoe
    /// zichtbaar de namen en de legenda van de Kaart zijn.
    pub fn kaart_bij_sprong(&self) -> (bool, f32) {
        self.sprong().map_or((false, 1.0), |t| (t < SPRONG_AAN, self.na_sprong(t)))
    }

    fn na_sprong(&self, t: f32) -> f32 {
        vloei((t - SPRONG_AAN) / (self.duur - SPRONG_AAN).max(0.01))
    }

    /// Of een Graphic nog wacht tot het land op zijn plek is.
    pub fn graphic_wacht(&self) -> bool {
        self.naar == Some(Wereld::Kaart) && self.sprong().is_some_and(|t| t < SPRONG_CIJFERS)
    }

    /// Of de Ether iets van de Zaal kan tonen als haar camera in `wereld` staat.
    pub fn zaal_te_zien(&self, wereld: Wereld) -> bool {
        match self.wereldwissel() {
            Some((naar, _)) => naar == Wereld::Zaal || self.van == Wereld::Zaal,
            None => wereld == Wereld::Zaal,
        }
    }

    /// Hoe dekkend een wereld in de Ether over de werelden eronder ligt; `zichtbaar` is of de camera
    /// er staat. De Zaal ligt onderop, dan de Kaart, dan de studio: bij een wissel vloeit de
    /// bovenste van de twee op of weg en blijft de onderste staan.
    pub fn dekking(&self, wereld: Wereld, zichtbaar: bool) -> f32 {
        let Some((naar, f)) = self.wereldwissel() else { return f32::from(u8::from(zichtbaar)) };
        if let Some(t) = self.sprong() {
            return match wereld {
                Wereld::Zaal => 0.0,
                Wereld::Kaart => 1.0,
                Wereld::Studio => 1.0 - self.na_sprong(t),
            };
        }
        let hoogte = |w: Wereld| match w {
            Wereld::Zaal => 0,
            Wereld::Kaart => 1,
            Wereld::Studio => 2,
        };
        if wereld != self.van && wereld != naar {
            0.0
        } else if hoogte(wereld) < hoogte(self.van).max(hoogte(naar)) {
            1.0
        } else if wereld == naar {
            f
        } else {
            1.0 - f
        }
    }

    /// De doek over het hele beeld, ook over de Graphics, bij een overvloeier binnen één wereld.
    pub fn doek(&self) -> Option<Ink> {
        let loopt = self.naar.is_none() && self.resterend > 0.0;
        let [r, g, b] = DOEK;
        loopt.then(|| [r, g, b, vloei(self.resterend / self.duur) * DOEK_DEKKING])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gedeeld::kaart::NEDERLAND;
    use std::time::Duration;

    #[test]
    fn bij_een_wereldwissel_vloeit_alleen_de_bovenste_wereld() {
        let wissel = |van, naar| Wissel { resterend: 0.25, duur: 1.0, van, naar: Some(naar), sprong: false };
        let f = 0.84375; // driekwart onderweg, met zacht begin en eind
        let dek = |o: &Wissel| [Wereld::Kaart, Wereld::Studio].map(|w| o.dekking(w, false));
        assert_eq!(dek(&wissel(Wereld::Zaal, Wereld::Kaart)), [f, 0.0]);
        assert_eq!(dek(&wissel(Wereld::Kaart, Wereld::Zaal)), [1.0 - f, 0.0]);
        assert_eq!(dek(&wissel(Wereld::Zaal, Wereld::Studio)), [0.0, f]);
        // de Kaart blijft onder de studio staan tot die er helemaal overheen ligt, en andersom
        assert_eq!(dek(&wissel(Wereld::Kaart, Wereld::Studio)), [1.0, f]);
        assert_eq!(dek(&wissel(Wereld::Studio, Wereld::Kaart)), [1.0, 1.0 - f]);
        let rust = Wissel::default();
        assert_eq!((rust.dekking(Wereld::Studio, true), rust.dekking(Wereld::Kaart, false)), (1.0, 0.0));
    }

    #[test]
    fn de_eerste_stand_vloeit_niet_over_en_een_take_wel_een_keer() {
        let (mut o, mut klok) = (Overvloei::default(), Beeldklok::default());
        let mut s = Stand::default();
        s.camera.overvloei_sinds = 7;
        o.volg(&s, Wereld::Zaal, &klok);
        assert_eq!(o.nu(&klok).wereldwissel(), None);
        assert_eq!(o.nu(&klok).doek(), None);
        // binnen de Zaal: uit een donkere doek
        s.camera.overvloei_sinds = 8;
        s.camera.overvloei_nu_ms = Some(800);
        o.volg(&s, Wereld::Zaal, &klok);
        assert_eq!(o.nu(&klok).doek().unwrap()[3], DOEK_DEKKING);
        klok.stap(Duration::from_millis(900));
        o.volg(&s, Wereld::Zaal, &klok);
        assert_eq!(o.nu(&klok).doek(), None);
        // naar de Kaart: geen doek
        let h = gedeeld::Herkomst { door: "Proef", volgnummer: 1, tijd_ms: 0 };
        let ps = gedeeld::Opdracht::ZetUitzendmodus { modus: gedeeld::Uitzendmodus::ProvincialeStaten };
        s.voer_uit(&ps, &h).unwrap();
        s.camera.overvloei_nu_ms = Some(800);
        s.camera.standpunt = NEDERLAND.into();
        s.camera.overvloei_sinds = 9;
        o.volg(&s, Wereld::Zaal, &klok);
        klok.stap(Duration::from_millis(400));
        assert_eq!(o.nu(&klok).wereldwissel(), Some((Wereld::Kaart, 0.5)));
        assert_eq!(o.nu(&klok).doek(), None);
        klok.stap(Duration::from_millis(400));
        assert_eq!(o.nu(&klok).wereldwissel(), None);
    }

    #[test]
    fn een_cut_breekt_een_overvloeier_af_en_een_rit_niet() {
        let (mut o, mut klok, mut s) = (Overvloei::default(), Beeldklok::default(), Stand::default());
        o.volg(&s, Wereld::Zaal, &klok);
        (s.camera.overvloei_sinds, s.camera.sinds, s.camera.knip) = (5, 5, true);
        o.volg(&s, Wereld::Zaal, &klok);
        klok.stap(Duration::from_millis(100));
        assert!(o.nu(&klok).doek().is_some());
        (s.camera.sinds, s.camera.knip) = (6, false);
        o.volg(&s, Wereld::Zaal, &klok);
        assert!(o.nu(&klok).doek().is_some());
        (s.camera.sinds, s.camera.knip) = (7, true);
        o.volg(&s, Wereld::Zaal, &klok);
        assert_eq!(o.nu(&klok).doek(), None);
    }

    #[test]
    fn bij_de_sprong_hoort_het_land_eerst_bij_het_paneel() {
        let op = |t: f32, naar, van| Wissel { resterend: 1.5 - t, duur: 1.5, van, naar: Some(naar), sprong: true };
        let heen = |t| op(t, Wereld::Kaart, Wereld::Studio);
        assert_eq!(heen(0.5).kaart_bij_sprong(), (true, 0.0));
        assert!(heen(0.5).graphic_wacht() && !heen(1.0).graphic_wacht());
        assert_eq!(heen(1.0).dekking(Wereld::Studio, false), 1.0);
        let (zonder_land, namen) = heen(1.35).kaart_bij_sprong();
        assert!(!zonder_land && (0.45..0.55).contains(&namen), "{namen}");
        // terug loopt dezelfde tijd achteruit
        assert!((op(0.3, Wereld::Studio, Wereld::Kaart).sprong().unwrap() - 1.2).abs() < 1e-6);
    }
}

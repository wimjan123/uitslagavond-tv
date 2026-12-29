//! Alleen de gekozen schermuitgang verstuurt OSC. Nooit wachten op netwerk of DNS.
use crate::{klok::Beeldtijd, zaal::Volging};
use gedeeld::{Rol, Stand, ar::Arbeeld, avond::Geluid};
use std::net::{Ipv4Addr, UdpSocket};

#[derive(Default, PartialEq, Clone)]
struct Beeld {
    stap: Option<(Beeldtijd, usize)>,
    zetels: Option<Beeldtijd>,
    grens: Option<Beeldtijd>,
    paneel: Option<Arbeeld>,
    versie: Option<(u64, u64)>,
}
#[derive(Default)]
pub(crate) struct Zender {
    socket: Option<UdpSocket>,
    vorig: Option<Beeld>,
    keuze: Geluid,
    wachtrij: std::collections::VecDeque<(Beeldtijd, &'static str, u64)>,
    beeld: u64,
    nummer: u64,
    storing: bool,
}
fn osc(naam: &str, nummer: u64, beeld: u64) -> Vec<u8> {
    let mut bytes = format!("/uitslag/{naam}\0").into_bytes();
    while !bytes.len().is_multiple_of(4) {
        bytes.push(0)
    }
    bytes.extend_from_slice(b",hh\0");
    bytes.extend_from_slice(&nummer.to_be_bytes());
    bytes.extend_from_slice(&beeld.to_be_bytes());
    bytes
}
impl Zender {
    pub fn stap(
        &mut self,
        rol: Rol,
        s: &Stand,
        v: &Volging,
        nu: Beeldtijd,
        paneel: bool,
        actief: bool,
    ) -> Option<bool> {
        self.beeld += 1;
        let g = &s.avond.geluid;
        if !actief || !matches!(rol, Rol::Ether | Rol::Reserve) || g.uitgang != Some(rol) || self.keuze != *g {
            self.wachtrij.clear();
            self.vorig = None;
            self.socket = None;
            self.storing = false;
            self.keuze = g.clone();
            if !actief || g.uitgang != Some(rol) || !matches!(rol, Rol::Ether | Rol::Reserve) {
                return None;
            }
        }
        let stap = v
            .opbouw()
            .filter(|o| o.overgeslagen.is_none())
            .and_then(|o| o.opbouw.stap(nu.sinds(o.begin)).map(|(i, _)| (o.begin, i)));
        let snelheid = s.stijl_van_ether().snelheid.max(10) as f32 / 100.;
        let nu_beeld = Beeld {
            stap,
            zetels: v.avond.verschuiving.filter(|t| nu.sinds(*t) * snelheid >= 0.35),
            grens: v.avond.grens.filter(|t| nu.sinds(*t) * snelheid >= v.avond.stijl.accenttijden()[0]),
            paneel: s.ar_in_beeld(false),
            versie: s.ether.as_ref().map(|e| (e.getoond, e.versie)),
        };
        let oud = self.vorig.replace(nu_beeld.clone())?;
        if oud.versie != nu_beeld.versie || (oud.stap.is_some() && v.opbouw().is_none_or(|o| o.overgeslagen.is_some()))
        {
            self.wachtrij.clear()
        }
        // Een uitgestelde aanwijzing vervalt ook als Tracking vóór het verzendmoment terugkomt.
        if !paneel || oud.paneel != nu_beeld.paneel {
            self.wachtrij.retain(|(_, naam, _)| *naam != "paneel");
        }
        let naam = if g.meerderheid && nu_beeld.grens.is_some() && oud.grens != nu_beeld.grens {
            Some("meerderheid")
        } else if g.zetels
            && nu_beeld.zetels.is_some()
            && oud.zetels != nu_beeld.zetels
            && (!g.meerderheid || v.avond.grens != nu_beeld.zetels)
        {
            Some("zetels")
        } else if g.stappen && stap.is_some() && stap != oud.stap {
            Some("stap")
        } else if g.paneel && paneel && nu_beeld.paneel.is_some() && nu_beeld.paneel != oud.paneel {
            Some("paneel")
        } else {
            None
        };
        if let Some(naam) = naam {
            if self.wachtrij.len() >= 16 {
                self.wachtrij.pop_front();
            }
            self.wachtrij.push_back((nu, naam, self.beeld));
        }
        let mut melding = None;
        while let Some(&(tijd, naam, beeld)) = self.wachtrij.front() {
            let laat = nu.sinds(tijd) - g.vertraging_ms as f32 / 1000.;
            if laat < 0. {
                break;
            }
            self.wachtrij.pop_front();
            if laat > 0.042 || (naam == "paneel" && (!paneel || nu_beeld.paneel.is_none())) {
                continue;
            }
            self.nummer += 1;
            let fout = self.verstuur(naam, beeld).is_err();
            if fout != self.storing {
                melding = Some(fout);
                self.storing = fout
            }
        }
        melding
    }
    fn verstuur(&mut self, naam: &str, beeld: u64) -> std::io::Result<()> {
        if self.socket.is_none() {
            let ip = std::env::var("UITSLAGAVOND_OSC_HOST")
                .unwrap_or_else(|_| "127.0.0.1".into())
                .parse::<Ipv4Addr>()
                .map_err(|_| std::io::Error::other("ongeldig OSC-adres"))?;
            let s = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))?;
            s.set_nonblocking(true)?;
            s.connect((ip, self.keuze.poort))?;
            self.socket = Some(s)
        }
        self.socket.as_ref().unwrap().send(&osc(naam, self.nummer, beeld)).map(|_| ())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::klok::Beeldklok;
    use std::time::Duration;

    #[test]
    fn osc_per_beeld_een_signaal_en_geen_herhaling_na_herstel() {
        let ontvanger = UdpSocket::bind("127.0.0.1:0").unwrap();
        ontvanger.set_read_timeout(Some(Duration::from_millis(100))).unwrap();
        let mut z = Zender::default();
        let mut s = Stand::default();
        let mut v = Volging::default();
        let mut klok = Beeldklok::default();
        let mut bytes = [0; 256];
        s.avond.geluid = Geluid {
            uitgang: Some(Rol::Ether),
            meerderheid: true,
            zetels: true,
            poort: ontvanger.local_addr().unwrap().port(),
            ..Default::default()
        };
        v.avond.grens = Some(klok.nu());
        v.avond.verschuiving = Some(klok.nu());
        for _ in 0..22 {
            z.stap(Rol::Ether, &s, &v, klok.nu(), false, true);
            klok.stap(Duration::from_millis(20));
        }
        let n = ontvanger.recv(&mut bytes).unwrap();
        assert_eq!(&bytes[..n], osc("meerderheid", 1, 16));
        z.stap(Rol::Ether, &s, &v, klok.nu(), false, false);
        z.stap(Rol::Ether, &s, &v, klok.nu(), false, true);
        z.stap(Rol::Reserve, &s, &v, klok.nu(), false, true);
        assert!(ontvanger.recv(&mut bytes).is_err());
    }

    #[test]
    fn geen_verlaat_signaal_na_trackingverlies() {
        let mut z = Zender::default();
        let mut s = Stand::default();
        s.avond.geluid =
            Geluid { uitgang: Some(Rol::Ether), poort: 9000, paneel: true, vertraging_ms: 100, ..Default::default() };
        let v = Volging::default();
        let nu = Beeldklok::default().nu();
        z.stap(Rol::Ether, &s, &v, nu, false, true);
        s.ether_ar = Some(Arbeeld::Nederland);
        z.stap(Rol::Ether, &s, &v, nu, true, true);
        assert_eq!(z.wachtrij.len(), 1);
        z.stap(Rol::Ether, &s, &v, nu, false, true);
        z.stap(Rol::Ether, &s, &v, nu, true, true);
        assert!(z.wachtrij.is_empty());
    }

    #[test]
    fn onderbroken_vertraging_komt_niet_terug() {
        let mut z = Zender::default();
        let mut s = Stand::default();
        s.avond.geluid =
            Geluid { uitgang: Some(Rol::Reserve), poort: 9000, paneel: true, vertraging_ms: 100, ..Default::default() };
        let v = Volging::default();
        let nu = Beeldklok::default().nu();
        z.stap(Rol::Reserve, &s, &v, nu, false, true);
        s.ether_ar = Some(Arbeeld::Nederland);
        z.stap(Rol::Reserve, &s, &v, nu, true, true);
        assert_eq!(z.wachtrij.len(), 1);
        s.avond.geluid.uitgang = None;
        z.stap(Rol::Reserve, &s, &v, nu, false, true);
        assert!(z.wachtrij.is_empty());
    }
}

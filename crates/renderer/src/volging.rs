//! Haalt de Stand binnen via de volger en bewaart de vorige en de huidige Stand.

use std::sync::Mutex;

use bevy::prelude::*;
use gedeeld::GenummerdeStand;
use gedeeld::Rol;
use crate::camera::Camerabeelden;
use gedeeld::volger::{Beeldzender, Gebeurtenis, Volger, volg};

pub struct VolgingPlugin {
    pub server: String,
    pub sleutel: String,
    pub rol: Rol,
}

impl Plugin for VolgingPlugin {
    fn build(&self, app: &mut App) {
        let volger = volg(&self.server, &self.sleutel, self.rol);
        if self.rol == Rol::Videowand {
            app.insert_resource(crate::videowand::Wanduitgang::naar(volger.opdrachtzender()));
        }
        app.insert_resource(crate::ar::Trackinguitgang(Some(volger.trackingzender())));
        app.insert_resource(Zender(volger.beeldzender()))
            .insert_resource(Volging(Mutex::new(volger)))
            .add_systems(PreUpdate, ontvang);
    }
}

#[derive(Resource)]
struct Volging(Mutex<Volger>);

/// Stuurt kleine beelden terug naar de server (alleen voor de rol Voorbeeld).
#[derive(Resource)]
pub struct Zender(pub Beeldzender);

/// De laatste twee Standen. Uit het verschil kiest de Renderer later zijn animatie;
/// de eerste Stand na het opstarten toont hij meteen als eindbeeld.
#[derive(Resource, Default)]
pub struct Standen {
    pub vorige: Option<GenummerdeStand>,
    pub huidig: Option<GenummerdeStand>,
}

#[derive(Resource, Default, Clone, PartialEq, Eq)]
pub enum Verbinding {
    #[default]
    Zoeken,
    Verbonden,
    Geweigerd(String),
    Verbroken(String),
}

/// Bij een geëxporteerd model liggen de stoelindices en cameraruimte lokaal vast.
#[derive(Resource)]
pub struct VastZaalpakket(pub bool);

fn ontvang(
    vast: Res<VastZaalpakket>,
    mut profiel: ResMut<crate::zaal::Profiel>,
    volging: Res<Volging>,
    mut standen: ResMut<Standen>,
    mut verbinding: ResMut<Verbinding>,
    mut camera: ResMut<Camerabeelden>,
    mut einde: MessageWriter<AppExit>,
) {
    let volger = volging.0.lock().expect("volger");
    while let Ok(g) = volger.gebeurtenissen.try_recv() {
        match g {
            Gebeurtenis::Stand(mut s) => {
                let verwacht = s.stand.zaalprofiel_naam.as_deref()
                    .unwrap_or(&gedeeld::zaalprofiel::STANDAARD.naam);
                if !vast.0 {
                    let lokaal = s.stand.zaalprofielen.voor(s.stand.uitzendmodus);
                    if !std::sync::Arc::ptr_eq(&profiel.0, &lokaal) {
                        profiel.0 = lokaal;
                    }
                }
                if vast.0 && profiel.0.naam != verwacht {
                    error!("de server gebruikt zaalprofiel {verwacht}; start de Renderer met dat zaalpakket (--zaal)");
                    einde.write(AppExit::from_code(2));
                    return;
                }
                s.stand.zaalprofiel = profiel.0.clone();
                let vorige = standen.huidig.replace(s);
                standen.vorige = vorige;
            }
            Gebeurtenis::Camera { beeld, ontvangen } => camera.neem(beeld, ontvangen),
            Gebeurtenis::Verbonden => {
                info!("verbonden met de server");
                *verbinding = Verbinding::Verbonden;
            }
            Gebeurtenis::Geweigerd(r) => {
                error!("de server weigert: {r}");
                *verbinding = Verbinding::Geweigerd(r);
            }
            Gebeurtenis::Uitgevoerd(_) => {}
            Gebeurtenis::Weigering(r) => warn!("de server voert een Opdracht van deze Renderer niet uit: {r}"),
            Gebeurtenis::Verbroken(r) => {
                if *verbinding != Verbinding::Verbroken(r.clone()) {
                    warn!("geen verbinding met de server: {r}");
                }
                *verbinding = Verbinding::Verbroken(r);
            }
        }
    }
}

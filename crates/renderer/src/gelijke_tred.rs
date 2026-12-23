//! Houdt een Renderer zonder venster in gelijke tred met de videokaart. Met een venster doet het
//! scherm dat. Zonder venster stapelden de beelden zich op zodra de videokaart vol zat: het beeld liep
//! seconden achter en het geheugen liep vol met tientallen MB per seconde.

use std::collections::VecDeque;

use bevy::prelude::*;
use bevy::render::render_resource::PollType;
use bevy::render::renderer::{RenderDevice, RenderQueue};
use bevy::render::{Render, RenderApp, RenderSystems};

/// Zoveel beelden mogen tegelijk op de videokaart wachten.
const ONDERWEG: usize = 2;

pub struct GelijkeTredPlugin;

impl Plugin for GelijkeTredPlugin {
    fn build(&self, app: &mut App) {
        let Some(app) = app.get_sub_app_mut(RenderApp) else { return };
        let mut onderweg = VecDeque::new();
        app.add_systems(
            Render,
            (move |apparaat: Res<RenderDevice>, rij: Res<RenderQueue>| {
                // een lege opdracht na die van dit beeld: is die klaar, dan is het beeld dat ook
                onderweg.push_back(rij.submit([]));
                if onderweg.len() > ONDERWEG
                    && let Err(e) = apparaat.poll(PollType::Wait { submission_index: onderweg.pop_front(), timeout: None })
                {
                    warn_once!("de videokaart meldt niet dat een beeld klaar is: {e}");
                }
            })
            .in_set(RenderSystems::PostCleanup),
        );
    }
}

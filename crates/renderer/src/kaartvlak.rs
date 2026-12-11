//! Het materiaal van de Kaart en de keuzes van het kaartontwerp.
//!
//! Elk bovenvlak en elke wand van een gemeente heeft een eigen [`Kaartvlak`]: onverlicht, zodat de
//! partijkleur precies in beeld komt, met een overgang die als front vanuit het midden van de
//! Provincie loopt (`kaartvlak.wesl`). De kleuren zelf rekent de CPU uit in Oklab: een sluier over
//! wat nog niet zeker is, en dimmen naar de zee voor de Provincies naast de opgetilde.

use bevy::color::Oklaba;
use bevy::pbr::{Material, MaterialPipeline, MaterialPipelineKey};
use bevy::mesh::MeshVertexBufferLayoutRef;
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError};
use bevy::shader::ShaderRef;

pub(crate) const SHADER: Handle<Shader> = bevy::asset::uuid_handle!("6f0a1c52-9a7e-4d38-9b0e-3c4f7d2a8e61");

pub struct KaartvlakPlugin;

impl Plugin for KaartvlakPlugin {
    fn build(&self, app: &mut App) {
        let _ = app
            .world_mut()
            .resource_mut::<Assets<Shader>>()
            .insert(SHADER.id(), Shader::from_wesl(include_str!("kaartvlak.wesl"), "uitslagavond_renderer/kaartvlak.wesl"));
        app.add_plugins(MaterialPlugin::<Kaartvlak>::default()).init_resource::<Kaartontwerp>();
    }
}

/// Bindless: alle vlakken staan in één buffer, zodat Bevy de 682 vlakken van een Kaartset
/// gebundeld tekent (met een eigen bindgroep per vlak kostte een beeld 8 ms meer).
#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
#[data(0, Vlakgegevens, binding_array(10))]
#[bindless]
pub struct Kaartvlak {
    pub g: Vlakgegevens,
}

impl From<&Kaartvlak> for Vlakgegevens {
    fn from(k: &Kaartvlak) -> Self {
        k.g
    }
}

/// Zie `kaartvlak.wesl`.
#[derive(ShaderType, Clone, Copy, Debug, Default, PartialEq)]
pub struct Vlakgegevens {
    pub van: Vec4,
    pub naar: Vec4,
    pub front: Vec4,
    pub extra: Vec4,
}

impl Material for Kaartvlak {
    fn fragment_shader() -> ShaderRef {
        ShaderRef::Handle(SHADER)
    }

    fn enable_shadows() -> bool {
        false
    }

    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

/// Welke grenzen de Kaart tekent.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Grensstijl {
    /// Alle ringen van elke Provincie, ook langs de kust en om elk eiland (variant B).
    #[cfg_attr(not(test), expect(dead_code, reason = "alleen de proefbank vergelijkt nog met variant B"))]
    Alles,
    /// Alleen de grenzen tussen twee Provincies, vereenvoudigd tot deze afwijking in km (0: niet).
    Binnen(f32),
}

/// De keuzes van het kaartontwerp. Standaard het ontwerp zoals het uit de experimenten kwam
/// (`docs/kaart-herontwerp.md`); de proefbank zet varianten.
#[derive(Resource, Clone, Debug, PartialEq)]
pub struct Kaartontwerp {
    /// Hoeveel sluier over een Provincie ligt waarvan de cijfers nog niet zeker zijn: 0 geen, 1
    /// helemaal licht en zonder kleur.
    pub sluier: f32,
    /// Een gedimde Provincie: hoeveel van haar lichtheid boven de zee ze houdt, en hoeveel van
    /// haar kleur (Oklab), zie [`dim`].
    pub dim_licht: f32,
    pub dim_kleur: f32,
    /// Dimmen zoals variant B: grijs en 80% naar de zee.
    pub dim_oud: bool,
    /// Hoe lang de kleur van één Provincie overgaat, en hoeveel later de volgende begint.
    pub overgang_s: f32,
    pub na_elkaar_s: f32,
    /// Nieuwe cijfers lopen als front vanuit het midden van de Provincie (anders overal tegelijk).
    pub front: bool,
    /// Hoe licht het randje op het front is.
    pub randlicht: f32,
    pub grenzen: Grensstijl,
}

impl Default for Kaartontwerp {
    fn default() -> Self {
        Kaartontwerp {
            sluier: 0.5,
            dim_licht: 0.1,
            dim_kleur: 0.15,
            dim_oud: false,
            overgang_s: 0.9,
            na_elkaar_s: 0.12,
            front: true,
            randlicht: 0.12,
            grenzen: Grensstijl::Binnen(0.15),
        }
    }
}

impl Kaartontwerp {
    /// Past een variant toe uit tekst als `sluier=0.35,grenzen=alles`.
    #[cfg(test)]
    pub fn met(mut self, variant: &str) -> Self {
        for deel in variant.split(',').map(str::trim).filter(|d| !d.is_empty()) {
            let (k, v) = deel.split_once('=').unwrap_or((deel, ""));
            let getal = || v.parse::<f32>().unwrap_or_else(|_| panic!("geen getal in {deel}"));
            match k {
                "sluier" => self.sluier = getal(),
                "dim_licht" => self.dim_licht = getal(),
                "dim_kleur" => self.dim_kleur = getal(),
                "dim_oud" => self.dim_oud = v != "0",
                "overgang_s" => self.overgang_s = getal(),
                "na_elkaar_s" => self.na_elkaar_s = getal(),
                "front" => self.front = v != "0",
                "randlicht" => self.randlicht = getal(),
                "grenzen" => {
                    self.grenzen = match v {
                        "alles" => Grensstijl::Alles,
                        _ => Grensstijl::Binnen(v.strip_prefix("binnen").unwrap_or(v).trim_start_matches(':').parse().unwrap_or(0.0)),
                    }
                }
                _ => panic!("onbekende keuze {k}"),
            }
        }
        self
    }

    #[cfg(test)]
    pub fn variant_uit_omgeving(app: &mut App) {
        let variant = std::env::var("UITSLAGAVOND_VARIANT").unwrap_or_default();
        app.insert_resource(Kaartontwerp::default().met(&variant));
    }
}

fn oklab(c: LinearRgba) -> Oklaba {
    Oklaba::from(c)
}

fn lineair(c: Oklaba) -> LinearRgba {
    let l = LinearRgba::from(c);
    LinearRgba::rgb(l.red.max(0.0), l.green.max(0.0), l.blue.max(0.0))
}

/// Een sluier over een kleur: lichter en minder kleurig, voor elke tint even sterk.
pub fn sluier(c: LinearRgba, mate: f32) -> LinearRgba {
    if mate <= 0.0 {
        return c;
    }
    let o = oklab(c);
    lineair(Oklaba::new(o.lightness + (0.92 - o.lightness) * mate, o.a * (1.0 - mate), o.b * (1.0 - mate), 1.0))
}

/// Een gedimde kleur: zijn lichtheid (Oklab) schuift naar die van de `zee` tot een deel `licht`
/// van het verschil, en hij houdt een deel `kleur` van zijn kleur. Zo zakt elke kleur, ook een
/// heel lichte, onder een gekozen Provincie zonder cijfers en blijft hij net boven de zee.
pub fn dim(c: LinearRgba, zee: LinearRgba, licht: f32, kleur: f32) -> LinearRgba {
    let (o, z) = (oklab(c), oklab(zee).lightness);
    lineair(Oklaba::new(z + (o.lightness - z) * licht, o.a * kleur, o.b * kleur, 1.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn de_sluier_maakt_lichter_en_minder_kleurig_en_nul_laat_de_kleur_staan() {
        let rood = LinearRgba::rgb(0.6, 0.02, 0.03);
        assert_eq!(sluier(rood, 0.0), rood);
        let (o, s) = (oklab(rood), oklab(sluier(rood, 0.5)));
        assert!(s.lightness > o.lightness + 0.1);
        assert!(s.a.hypot(s.b) < o.a.hypot(o.b) * 0.6);
    }

    #[test]
    fn dimmen_schuift_naar_de_lichtheid_van_de_zee() {
        let groen = LinearRgba::rgb(0.3, 0.5, 0.02);
        let zee = LinearRgba::rgb(0.005, 0.02, 0.05);
        let d = oklab(dim(groen, zee, 0.1, 0.3)).lightness;
        let (g, z) = (oklab(groen).lightness, oklab(zee).lightness);
        assert!((d - (z + (g - z) * 0.1)).abs() < 1e-3, "{d}");
    }

    #[test]
    fn een_variant_zet_alleen_wat_hij_noemt() {
        let o = Kaartontwerp::default().met("sluier=0.35,grenzen=alles");
        assert_eq!(o.sluier, 0.35);
        assert_eq!(o.grenzen, Grensstijl::Alles);
        assert_eq!(o.dim_licht, Kaartontwerp::default().dim_licht);
        assert_eq!(Kaartontwerp::default().met("grenzen=binnen:0.3").grenzen, Grensstijl::Binnen(0.3));
    }
}

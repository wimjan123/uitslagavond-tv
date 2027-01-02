//! De grens met Vulkan. Alle camera's gebruiken dezelfde vormen, ook bij een knip.
use crate::{
    camera::assen,
    licht,
    zaal::{Beeld, Leer, Vloer, Zaal},
};
use anyhow::{Context, Result, ensure};
use gedeeld::zaalprofiel::Zaalprofiel;
use glam::{Affine3A, Quat, Vec2, Vec3};
use heaven_asset::{
    ImageId,
    blob::Blobs,
    pack::{Material, Mesh},
};
use heaven_bake::Store;
use heaven_gpu::{Gpu, Next, Swapchain};
use heaven_render::{Base, Frame, MaterialId, Plane, RenderConfig, Renderer, Settle, ShapeId, Thing, Timing};
use raw_window_handle::{RawDisplayHandle, RawWindowHandle};
use serde::Deserialize;
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::Arc,
    time::Instant,
};

/// De instelling van de engine voor elke uitgang, met de shaders en de kleurtabellen van de plek waar het programma staat.
pub fn instelling(maat: [u32; 2], methode: Settle) -> RenderConfig {
    let programma = std::env::current_exe().ok();
    instelling_bij(programma.as_deref().and_then(Path::parent), maat, methode)
}

/// In een pakket van `uitrol/maak-pakket.sh` staan `shaders/app`, `shaders/engine` en `assets` naast `bin/`. Wat daar niet
/// staat, komt uit de broncode waarmee dit programma gebouwd is.
fn instelling_bij(bin: Option<&Path>, maat: [u32; 2], methode: Settle) -> RenderConfig {
    let ernaast = |naam: &str| -> Option<PathBuf> { bin.map(|b| b.join("..").join(naam)).filter(|map| map.is_dir()) };
    let eigen = ernaast("shaders/app").unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("shaders"));
    let mut config = RenderConfig::new(maat, methode).with_extra_shaders(eigen);
    if let Some(map) = ernaast("shaders/engine") {
        config = config.with_shaders(map);
    }
    if let Some(map) = ernaast("assets") {
        config = config.with_assets(map);
    }
    config
}

#[derive(Deserialize)]
struct Pakket {
    onderdelen: Vec<Onderdeel>,
    #[serde(default)]
    neutraal_stiksel: bool,
    materialen: BTreeMap<String, Material>,
    texturen: Vec<String>,
    lampen: Vec<licht::Bron>,
}
#[derive(Deserialize)]
struct Onderdeel {
    vorm: String,
    positie: [f32; 3],
    draai: [f32; 4],
    schaal: [f32; 3],
    schil: bool,
    stoel: Option<usize>,
    wapen: Option<[f32; 3]>,
    #[serde(default)]
    wapen_op_leer: bool,
}
impl Pakket {
    fn lees(map: &Path) -> Result<Self> {
        Blobs::open(&map.join("zaal.heav"))?.header()
    }
}

pub fn pak(map: &Path) -> Result<()> {
    let _ = Zaalprofiel::laad(map)?;
    let pakket = Pakket::lees(map)?;
    let store = Store::new(map);
    for t in pakket.texturen {
        store.texture(&t)?;
    }
    let vormen: std::collections::BTreeSet<_> = pakket.onderdelen.iter().map(|o| &o.vorm).collect();
    for v in vormen {
        store.mesh(v)?;
    }
    Ok(())
}

#[derive(Default)]
struct Bewaard(Option<[u32; 2]>);
impl Bewaard {
    fn kies(&self, maat: [u32; 2], rust: bool) -> Base {
        if rust && self.0 == Some(maat) { Base::Keep } else { Base::Trace }
    }
}

struct Bekleding {
    index: usize,
    id: MaterialId,
    factor: f32,
    wapen: bool,
}
struct Afwerking {
    id: MaterialId,
    grijs: f32,
    wapen: bool,
    vloer: bool,
}

pub struct Uitgang {
    pub pakket_s: f64,
    renderer: Renderer,
    gpu: Gpu,
    bewaard: Bewaard,
    bekleding: Vec<Bekleding>,
    afwerking: Vec<Afwerking>,
    vorig: Vec<Leer>,
    voeten: ImageId,
    vloer: Vloer,
    licht: Option<[f32; 3]>,
}

// In een middenpad staan de cijfers tussen twee tafels op de lijn.
// Reserveer daar ruimte naar rato van de afstand tot het beginpunt.
fn plaats_getal(plek: [f32; 3], lijn: &[[f32; 3]]) -> Vec3 {
    let mut midden = assen(plek).truncate();
    let mut schaal = 1.;
    if let [a, .., b] = lijn {
        let van = assen(*a).truncate();
        let naar = assen(*b).truncate();
        if (midden - van).dot(midden - naar) < 0. {
            schaal = (midden.distance(van) / 1.65).min(1.);
            midden += (midden - van) * (1. - schaal) * 0.75;
        }
    }
    midden.extend(schaal)
}

#[test]
fn getal_past_in_het_middenpad_en_blijft_voor_de_boog_op_ware_grootte() {
    let lijn = [[0., 0., 3.3], [0., 0., -3.1]];
    let plek = plaats_getal([0., 0., 2.4], &lijn);
    assert!(plek.y - plek.z > -2.7 && plek.y + plek.z < -1.4);
    let p = gedeeld::zaalprofiel::standaard();
    let plek = p.meerderheidsgetal.unwrap();
    assert_eq!(plaats_getal(plek, &p.meerderheidslijn), assen(plek).with_z(1.));
}

const MASKER: usize = 512;
fn voetlicht(voeten: &[Vec2]) -> Vec<u8> {
    let mut px = vec![0u8; MASKER * MASKER * 4];
    let schaal = MASKER as f32 / 40.;
    for voet in voeten {
        let p = *voet * schaal + Vec2::splat(MASKER as f32 * 0.5);
        let bereik = |x: f32| (x - schaal).max(0.) as usize..((x + schaal).ceil() as usize).min(MASKER);
        for y in bereik(p.y) {
            for x in bereik(p.x) {
                let d = p.distance(Vec2::new(x as f32 + 0.5, y as f32 + 0.5)) / schaal;
                let f = crate::kleurgolf::zacht(((1. - d) / 0.65).clamp(0., 1.));
                let i = (y * MASKER + x) * 4;
                px[i] = px[i].max((255. * f.sqrt()) as u8);
                px[i + 3] = 255;
            }
        }
    }
    px
}

impl Uitgang {
    /// Zonder Zaal: voor Graphics over een kleur of een afbeelding, en voor een andere wereld ([`Self::ander_beeld`]).
    pub fn zonder_zaal(maat: [u32; 2], methode: Settle) -> Result<Self> {
        Self::voor_scherm(None, maat, methode)
    }

    /// Zoals [`Self::zonder_zaal`], met `scherm` om in een venster te kunnen tekenen.
    pub fn voor_scherm(scherm: Option<RawDisplayHandle>, maat: [u32; 2], methode: Settle) -> Result<Self> {
        let mut gpu = Gpu::new(scherm)?;
        let mut renderer = Renderer::with_config(&mut gpu, instelling(maat, methode))?;
        let voeten = renderer.plane(&gpu, [MASKER as u32; 2], Plane::Rgba8Srgb)?;
        renderer.name_image("voeten", voeten)?;
        Ok(Self {
            pakket_s: 0.,
            renderer,
            gpu,
            bewaard: Default::default(),
            bekleding: vec![],
            afwerking: vec![],
            vorig: vec![],
            voeten,
            vloer: Default::default(),
            licht: None,
        })
    }

    pub fn open(map: &Path, maat: [u32; 2], methode: Settle) -> Result<(Self, Zaal)> {
        let mut uit = Self::zonder_zaal(maat, methode)?;
        let zaal = uit.laad_zaal(map)?;
        Ok((uit, zaal))
    }

    /// Zet de Zaal uit deze map op de videokaart. Eén Zaal per uitgang.
    pub fn laad_zaal(&mut self, map: &Path) -> Result<Zaal> {
        let (r, gpu) = (&mut self.renderer, &mut self.gpu);
        let start = Instant::now();
        let p = Zaalprofiel::laad(map)?;
        let pakket = Pakket::lees(map)?;
        let store = Store::new(map);
        for t in &pakket.texturen {
            r.texture(gpu, t, 4096, || store.texture(t))?;
        }
        let mut standaard = BTreeMap::new();
        let mut afwerking = vec![];
        for (naam, m) in &pakket.materialen {
            let mut m = m.clone();
            let vloer = m.kind == "zaal" && (naam.contains("tapijt") || naam.contains("vloer") || naam == "plint");
            if vloer {
                m.textures.insert("voeten".into(), "voeten".into());
                if let Some(plek) = p.meerderheidsgetal {
                    m.textures.insert("getal".into(), "/getal".into());
                    let cijfer = plaats_getal(plek, &p.meerderheidslijn);
                    m.values.insert("cijfer".into(), cijfer.to_array().to_vec());
                }
                if let Some(t) = &p.vloertreden {
                    m.values.insert("treden".into(), vec![t.vanaf, t.diepte, t.hoogte, t.aantal as f32]);
                }
            }
            let wapen = p.materialen.stoelwapen.as_ref() == Some(naam);
            let grijs =
                p.materialen.desaturatie.get(naam).copied().unwrap_or(if p.materialen.is_bekleding(naam) { 1. } else { 0. });
            let id = r.material(m);
            if r.painted(id).kind == "zaal" {
                afwerking.push(Afwerking { id, grijs, wapen, vloer });
            }
            standaard.insert(naam.clone(), id);
        }
        let mut zaal = Zaal {
            scherp: p.stoelen.iter().map(|s| assen(s.positie)).collect(),
            profiel: Arc::clone(&p),
            lampen: licht::bundel(&pakket.lampen),
            dingen: vec![],
            schil: vec![],
        };
        let mut vormen: BTreeMap<String, (ShapeId, Mesh)> = BTreeMap::new();
        let mut bekleding = vec![];
        let mut aanwezig = vec![false; p.stoelaantal];
        for o in pakket.onderdelen {
            if !vormen.contains_key(&o.vorm) {
                let data = store.mesh(&o.vorm)?;
                let mesh: Mesh = data.header()?;
                let ids = mesh
                    .parts
                    .iter()
                    .map(|d| standaard.get(&d.material).copied().context("onbekend materiaal"))
                    .collect::<Result<_>>()?;
                let vorm = r.shape(gpu, &o.vorm, &data, ids)?;
                vormen.insert(o.vorm.clone(), (vorm, mesh));
            }
            let (vorm, mesh) = &vormen[&o.vorm];
            let mut materials = vec![];
            for deel in &mesh.parts {
                let naam = &deel.material;
                let mut id = standaard[naam];
                if let Some(index) = o.stoel {
                    ensure!(index < p.stoelaantal, "Stoel buiten profiel");
                    let m = &p.materialen;
                    let sticker = m.stoelwapen.as_ref() == Some(naam);
                    let wapen = sticker || (o.wapen_op_leer && m.is_bekleding(naam));
                    let factor = if m.is_bekleding(naam) {
                        aanwezig[index] = true;
                        1.
                    } else if sticker {
                        1.
                    } else if m.bies.as_ref() == Some(naam) {
                        0.45
                    } else if m.naad.as_ref() == Some(naam) {
                        // Op de nieuwe naadkaart staat alleen de schaduw van de draad.
                        // Oude pakketten bevatten de volledige donkerblauwe leerkleur.
                        if pakket.neutraal_stiksel { 1. } else { 0.3 }
                    } else {
                        0.
                    };
                    if factor > 0. {
                        // Bij oude pakketten draagt een losse sticker het wapen. Bij een
                        // opdruk blijven de onderliggende nerf en reflecties doorlopen.
                        let mut materiaal = if sticker {
                            mesh.parts
                                .iter()
                                .find(|d| m.is_bekleding(&d.material))
                                .map(|d| pakket.materialen[&d.material].clone())
                                .context("Stoelwapen zonder bekleding")?
                        } else {
                            pakket.materialen[naam].clone()
                        };
                        if wapen {
                            let inkt = m
                                .stoelwapen
                                .as_ref()
                                .and_then(|n| pakket.materialen.get(n))
                                .and_then(|m| m.textures.get("albedo"))
                                .context("Stoelwapen zonder textuur")?;
                            materiaal.textures.insert("wapen".into(), inkt.clone());
                        }
                        id = r.material(materiaal);
                        bekleding.push(Bekleding { index, id, factor, wapen });
                    }
                }
                materials.push(id);
            }
            let [x, y, z, w] = o.draai;
            let [a, b, c] = o.schaal;
            let place = Affine3A::from_scale_rotation_translation(
                Vec3::new(a, c, b),
                Quat::from_xyzw(x, -z, y, w).normalize(),
                assen(o.positie),
            );
            if let (Some(i), Some(wapen)) = (o.stoel, o.wapen) {
                zaal.scherp[i] = place.transform_point3(assen(wapen));
            }
            let i = zaal.dingen.len();
            if o.schil {
                zaal.schil.push(i);
            }
            zaal.dingen.push(Thing {
                id: i as u64 + 1,
                shape: *vorm,
                materials,
                place,
                bend: None,
                seen: true,
                shadow: true,
                person: false,
            });
        }
        ensure!(aanwezig.iter().all(|v| *v), "bekleding ontbreekt op een Stoel");
        (self.bekleding, self.afwerking) = (bekleding, afwerking);
        self.pakket_s = start.elapsed().as_secs_f64();
        Ok(zaal)
    }

    fn schilder(&mut self, beeld: &Beeld) -> Result<()> {
        ensure!(self.bekleding.iter().all(|b| b.index < beeld.stoelen.len()), "volg eerst een Stand met het juiste Zaalprofiel");
        let r = &mut self.renderer;
        for b in &self.bekleding {
            let leer = beeld.stoelen[b.index];
            let zelfde_inkt = !b.wapen || self.licht.is_some_and(|l| l[2] == beeld.nabij);
            if zelfde_inkt && self.vorig.get(b.index) == Some(&leer) {
                continue;
            }
            let mut m = r.painted(b.id).clone();
            if b.wapen {
                m.values.insert("nabij".into(), vec![beeld.nabij]);
            }
            m.values.insert("bekleding".into(), vec![1.]);
            m.values.insert("kleur".into(), (leer.kleur * b.factor).to_array().to_vec());
            m.values.insert("straling".into(), (leer.straling * b.factor).to_array().to_vec());
            r.repaint(b.id, m);
        }
        self.vorig.clone_from(&beeld.stoelen);
        let v = &beeld.vloer;
        if self.vloer.voeten != v.voeten && !v.voeten.is_empty() {
            r.update_texture(self.voeten, &voetlicht(&v.voeten))?;
        }
        let licht = [beeld.dim, beeld.neutraal, beeld.nabij];
        for a in &self.afwerking {
            if self.licht == Some(licht) && (!a.vloer || self.vloer == *v) {
                continue;
            }
            let mut m = r.painted(a.id).clone();
            m.values.insert("dim".into(), vec![if a.wapen { 1. - beeld.nabij } else { beeld.dim }]);
            m.values.insert("grijs".into(), vec![a.grijs * beeld.neutraal]);
            if a.vloer {
                m.values.insert("lijn".into(), v.lijn.to_vec());
                m.values.insert("accent".into(), v.accent.to_array().to_vec());
                m.values.insert("opbouw".into(), v.opbouw.to_array().to_vec());
                m.values.insert("titel".into(), v.titel.to_array().to_vec());
            }
            r.repaint(a.id, m);
        }
        self.licht = Some(licht);
        self.vloer.clone_from(v);
        Ok(())
    }

    /// Een venster om in te tekenen, op de verversing van het scherm.
    ///
    /// # Safety
    /// Het venster moet langer bestaan dan wat hier uitkomt.
    pub unsafe fn venster(&self, scherm: RawDisplayHandle, venster: RawWindowHandle, maat: [u32; 2]) -> Result<Swapchain> {
        // SAFETY: de aanroeper houdt het venster open.
        unsafe { Swapchain::new(&self.gpu, scherm, venster, maat, true) }
    }

    /// Zet het laatste beeld in het venster, met behoud van de verhouding. `false`: het venster is veranderd en vraagt om
    /// [`Swapchain::resize`].
    pub fn toon(&mut self, venster: &Swapchain, plek: &Next) -> Result<bool> {
        let (cmd, _) = self.gpu.begin()?;
        venster.put_fit(&cmd, plek, self.renderer.picture());
        self.gpu.submit(Some(plek.given), Some(plek.drawn))?;
        venster.show(&self.gpu, plek)
    }

    pub fn formaat(&mut self, maat: [u32; 2]) -> Result<()> {
        self.bewaard = Bewaard::default();
        self.renderer.resize(&mut self.gpu, maat)
    }

    /// Ook als de uitzending op de Kaart begint, eerst de hele trace inclusief DLSS laten lopen.
    pub fn warm(&mut self, b: &mut Beeld) -> Result<()> {
        for i in 0..8 {
            b.frame.cut = i == 0;
            b.frame.stationary = i > 0;
            self.teken(b, false)?;
        }
        b.frame.stationary = false;
        self.wacht();
        ensure!(
            !matches!(self.renderer.settle, Settle::Network(_)) || self.renderer.has_network(),
            "DLSS Ray Reconstruction niet beschikbaar"
        );
        Ok(())
    }
    /// De videokaart, voor wat andere delen erop zetten: beelden, lettertypes en shaders.
    pub fn kaart(&mut self) -> (&mut Gpu, &mut Renderer) {
        (&mut self.gpu, &mut self.renderer)
    }
    pub fn gpu(&self) -> &Gpu {
        &self.gpu
    }
    /// Geeft de tijden die de videokaart nam voor een eerder beeld, per onderdeel.
    pub fn teken(&mut self, b: &mut Beeld, rust: bool) -> Result<Vec<Timing>> {
        let maat = self.renderer.size();
        b.frame.base = self.bewaard.kies(maat, rust && !b.frame.cut);
        let trace = matches!(b.frame.base, Base::Trace);
        if trace {
            self.schilder(b)?;
        }
        let (_, tijden) = self.renderer.draw(&mut self.gpu, &b.frame)?;
        if trace {
            self.bewaard.0 = Some(maat);
        }
        Ok(tijden)
    }
    pub fn ander_beeld(&mut self, frame: &Frame) -> Result<Vec<Timing>> {
        ensure!(matches!(frame.base, Base::Clear(_) | Base::Unlit(_)), "gebruik teken voor een Zaal");
        Ok(self.renderer.draw(&mut self.gpu, frame)?.1)
    }
    pub fn wacht(&self) {
        self.renderer.wait(&self.gpu);
    }
    pub fn lees(&mut self) -> Result<Vec<u8>> {
        self.renderer.read(&mut self.gpu)
    }
    pub fn geheugen(&self) -> u64 {
        self.gpu.memory()
    }
    pub fn methode(&self) -> String {
        self.renderer.settles()
    }
    pub fn sluit(self) {
        self.renderer.close(&self.gpu)
    }
}

#[test]
fn keep_vereist_een_gelukt_beeld_op_deze_maat() {
    let maat = [1920, 1080];
    let mut b = Bewaard::default();
    assert!(matches!(b.kies(maat, true), Base::Trace));
    b.0 = Some(maat);
    assert!(matches!(b.kies(maat, true), Base::Keep));
    assert!(matches!(b.kies([1280, 720], true), Base::Trace));
    assert!(matches!(b.kies(maat, false), Base::Trace));
}

#[cfg(test)]
mod tests {
    use super::*;
    use heaven_render::{Quality, engine_assets_dir, engine_shaders_dir};
    use std::fs;

    const MAAT: [u32; 2] = [1920, 1080];
    const METHODE: Settle = Settle::Own(Quality::Quality);

    #[test]
    fn een_pakket_gebruikt_zijn_eigen_shaders_en_kleurtabellen() {
        let pakket = tempfile::tempdir().unwrap();
        let bin = pakket.path().join("bin");
        for map in ["bin", "shaders/app", "shaders/engine", "assets"] {
            fs::create_dir_all(pakket.path().join(map)).unwrap();
        }
        let config = instelling_bij(Some(&bin), MAAT, METHODE);
        let echt = |map: &Path| map.canonicalize().unwrap();
        let wil = |map: &str| echt(&pakket.path().join(map));
        assert_eq!(config.extra_shaders.iter().map(|m| echt(m)).collect::<Vec<_>>(), [wil("shaders/app")]);
        assert_eq!(echt(&config.shaders), wil("shaders/engine"));
        assert_eq!(echt(&config.assets), wil("assets"));
        assert_eq!(config.size, MAAT);
    }

    #[test]
    fn zonder_pakket_komt_alles_uit_de_broncode() {
        let leeg = tempfile::tempdir().unwrap();
        for bin in [None, Some(leeg.path())] {
            let config = instelling_bij(bin, MAAT, METHODE);
            let [eigen] = &config.extra_shaders[..] else { panic!("één map met eigen shaders") };
            assert!(eigen.join("looks/zaal.slang").is_file(), "{}", eigen.display());
            assert_eq!(config.shaders, engine_shaders_dir());
            assert_eq!(config.assets, engine_assets_dir());
        }
        // De bestanden die het pakketscript meeneemt.
        for naam in ["agx.heav", "film.heav"] {
            assert!(engine_assets_dir().join(naam).is_file(), "{naam}");
        }
    }
}

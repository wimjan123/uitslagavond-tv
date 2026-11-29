//! De afwerking van de Zaal na het laden, zodat hij leest als een studio en niet als een game:
//! matter en minder oranje hout, matte stof op de Stoelen, een rustiger tapijt, een donkerder en
//! koeler plafond, en mipmaps voor alle texturen (zonder flikkert een fijn patroon in de verte
//! bij compressie). Het model zelf blijft zoals `zaal/maak.sh` het bakte.
//!
//! Dit gebeurt in het eerste beeld waarin een materiaal in de wereld komt, vóór de Stoelen en de
//! dimmer van de Zaal (`zaal.rs`) de kleur ervan onthouden.

use std::collections::HashSet;

use bevy::gltf::GltfMaterialName;
use bevy::image::{ImageFilterMode, ImageSampler};
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;

/// Wat de Renderer per soort materiaal bijstelt.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Afwerking {
    /// Hoeveel van de verzadiging van de kleur overblijft (1 is zoals het model).
    pub verzadiging: f32,
    /// Factor op de kleur per kanaal (lineair): donkerder of koeler.
    pub kleur: [f32; 3],
    /// Vaste ruwheid in plaats van de ruwheidstextuur; `None` laat het model staan.
    pub ruwheid: Option<f32>,
    /// Hoe sterk het oppervlak spiegelt (Bevy: 0,5 is 4 procent, het standaardgeval).
    pub glans: Option<f32>,
    /// Contrast van de kleurtextuur rond haar gemiddelde (1 is zoals het model).
    pub contrast: f32,
    /// Hoe vaak de texturen herhalen (1 is zoals het model): hoger is een fijner patroon.
    pub fijner: f32,
    /// Hoe sterk de normal map het oppervlak laat golven (1 is zoals het model).
    pub relief: f32,
    /// Metaal (0 tot 1) in plaats van de textuur, samen met [`Afwerking::ruwheid`]; `None` is
    /// geen metaal.
    pub metaal: Option<f32>,
}

const GEWOON: Afwerking = Afwerking {
    verzadiging: 1.0,
    kleur: [1.0, 1.0, 1.0],
    ruwheid: None,
    glans: None,
    contrast: 1.0,
    fijner: 1.0,
    relief: 1.0,
    metaal: None,
};

/// Fineer en perenhout: iets donkerder, zijdeglans gelakt (een smalle glans op de randen van de
/// bladen, geen plastic) en met een fijnere nerf. Met de grove nerf en mat lak lazen de bureaus in
/// een close-up als egale vlakken (council-ronde 4). De tint komt daarna uit `zaal.rs`: één
/// honingkleurig perenhout voor al het hout.
pub const HOUT: Afwerking = Afwerking {
    verzadiging: 1.0,
    kleur: [0.95, 0.95, 0.95],
    ruwheid: Some(0.4),
    glans: Some(0.45),
    fijner: 1.8,
    ..GEWOON
};

/// Het blad van de bureaus: donkerder dan het hout eromheen, met een zachte glans, zodat blad en
/// rand van elkaar verschillen (council-ronde 4: hout en bekleding waren één egale kleur). De
/// tint komt uit `zaal.rs`: hetzelfde perenhout als de rest, want op de foto's is het blad hout.
/// Als grijsbruin leer las het van dichtbij als een doffe, zalmkleurige plaat.
pub const BLADLEER: Afwerking = Afwerking {
    verzadiging: 1.0,
    kleur: [0.7, 0.7, 0.7],
    ruwheid: Some(0.55),
    glans: Some(0.35),
    ..GEWOON
};

/// De stof van de balies: mat, zonder witte glimlichten in een close-up.
pub const STOF: Afwerking = Afwerking {
    ruwheid: Some(0.82),
    glans: Some(0.22),
    ..GEWOON
};

/// Het leer van de Stoelen: mat zoals [`STOF`], maar met meer nerf en meer verschil in kleur. De
/// textuur uit het model is bijna vlak (de normal map wijkt gemiddeld minder dan 1 procent af),
/// dus in een close-up waren alle rugleuningen even glad en glansden ze gelijk, als in een
/// game-render (council-ronde 5). Iets minder ruw dan de stof, zodat het sleutellicht van een
/// close-up een zachte glans geeft die met de vorm van de rugleuning en de nerf verloopt, in plaats
/// van een egale matte kleur (ronde 6).
pub const STOELLEER: Afwerking = Afwerking {
    contrast: 2.6,
    relief: 4.0,
    ruwheid: Some(0.7),
    ..STOF
};

/// Het tapijt: grijsgroen en donkerder dan het model, met de lichte vegen in de pool bijna zo
/// sterk als in het model, zoals op foto zaal-3. Met minder dan de helft van het contrast las het
/// als een vlakke game-vloer (council-ronde 4).
pub const TAPIJT: Afwerking = Afwerking {
    kleur: [0.62, 0.63, 0.55],
    contrast: 0.9,
    ..GEWOON
};

/// Het plafond: iets donkerder dan het model, een rustige achtergrond achter de Graphics bovenin,
/// maar warm beige zoals op de foto's (koeler en op 60 procent las het als grijs beton). Vanuit de
/// studio (Standpunt A) is het plafond niet in beeld.
pub const PLAFOND: Afwerking = Afwerking {
    verzadiging: 0.9,
    kleur: [0.8, 0.79, 0.77],
    ..GEWOON
};

/// De publiekstribune met het witte balkonfront: donkerder, zodat in het totaalbeeld de boog
/// van de Kamerbanken het lichtste deel is en niet het balkon erboven (council-ronde 3). Daar
/// staat geen informatie, en bovenin komen de Graphics.
pub const TRIBUNE: Afwerking = Afwerking {
    verzadiging: 0.75,
    kleur: [0.55, 0.55, 0.56],
    ..GEWOON
};

/// Het geborsteld aluminium van de hanglampen en hun buizen en kastjes: glanzend metaal dat het
/// daklicht spiegelt, zoals op de foto's. Uit het model kwam het als volledig ruw metaal (glTF zonder
/// ruwheid), dat in de Renderer las als matgrijze kokers.
pub const LAMPMETAAL: Afwerking = Afwerking {
    kleur: [1.45, 1.45, 1.45],
    ruwheid: Some(0.28),
    metaal: Some(1.0),
    ..GEWOON
};

/// De wand achter de banken: iets rustiger.
pub const WAND: Afwerking = Afwerking {
    kleur: [0.8, 0.8, 0.82],
    ..GEWOON
};

/// De afwerking bij een materiaal uit het model.
pub fn afwerking(materiaal: &str) -> Option<Afwerking> {
    Some(match materiaal {
        "perenhout" | "perenhout_blad" | "middenvak_blad" | "middenvak_paneel"
        | "middenvak_katheder" | "balies_kastje" | "balies_kader" | "balies_kap"
        | "balies_bladrand" => HOUT,
        "desk_leer" => BLADLEER,
        m if m.starts_with("balies_fineer_") => HOUT,
        "stoel_leer" | "stoel_bies" | "stoel_naad" => STOELLEER,
        "balies_leer" => STOF,
        "tapijt" => TAPIJT,
        "plafond" | "daklicht_plafond" => PLAFOND,
        "tribune_band" | "tribune_stof" | "tribune_stof_zij" | "tribune_achter" | "tribune_kop"
        | "tribune_trede" | "tribune_tapijt" | "tribune_frame" | "tribune_lamel" | "tribune_rooster" => TRIBUNE,
        "wand" => WAND,
        "daklicht_alu" | "daklicht_kastje" | "daklicht_buis" => LAMPMETAAL,
        _ => return None,
    })
}

impl Afwerking {
    /// De nieuwe kleur (lineair, alfa blijft).
    pub fn kleur(&self, k: LinearRgba) -> LinearRgba {
        let grijs = 0.2126 * k.red + 0.7152 * k.green + 0.0722 * k.blue;
        let v = self.verzadiging;
        let [r, g, b] = self.kleur;
        LinearRgba::new(
            (grijs + (k.red - grijs) * v) * r,
            (grijs + (k.green - grijs) * v) * g,
            (grijs + (k.blue - grijs) * v) * b,
            k.alpha,
        )
    }

    fn stel_bij(&self, m: &mut StandardMaterial) {
        m.base_color = self.kleur(LinearRgba::from(m.base_color)).into();
        if let Some(r) = self.ruwheid {
            // de textuur draagt ook metaal; zonder `metaal` zijn deze materialen geen metaal
            m.metallic_roughness_texture = None;
            m.perceptual_roughness = r;
            m.metallic = self.metaal.unwrap_or(0.0);
        }
        if let Some(g) = self.glans {
            m.reflectance = g;
        }
        if self.fijner != 1.0 {
            // na een textuurtransform uit het model, zodat zijn herhaling blijft
            m.uv_transform = bevy::math::Affine2::from_scale(Vec2::splat(self.fijner)) * m.uv_transform;
        }
    }
}

pub struct AfwerkingPlugin;

impl Plugin for AfwerkingPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, werk_af.in_set(Afgewerkt));
    }
}

/// Na deze set zijn de materialen in de wereld afgewerkt.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct Afgewerkt;

/// Werkt elk materiaal één keer af zodra het in de wereld komt, en geeft elke textuur van de Zaal
/// mipmaps.
fn werk_af(
    nieuw: Query<(&GltfMaterialName, &MeshMaterial3d<StandardMaterial>), Added<GltfMaterialName>>,
    mut materialen: ResMut<Assets<StandardMaterial>>,
    mut beelden: ResMut<Assets<Image>>,
    mut klaar: Local<HashSet<AssetId<StandardMaterial>>>,
    mut klare_beelden: Local<HashSet<AssetId<Image>>>,
) {
    for (naam, materiaal) in &nieuw {
        if !klaar.insert(materiaal.0.id()) {
            continue;
        }
        let Some(mut m) = materialen.get_mut(&materiaal.0) else {
            klaar.remove(&materiaal.0.id());
            continue;
        };
        let a = afwerking(&naam.0).unwrap_or(GEWOON);
        a.stel_bij(&mut m);
        let texturen = [
            (m.base_color_texture.clone(), a.contrast),
            (m.metallic_roughness_texture.clone(), 1.0),
            (m.emissive_texture.clone(), 1.0),
            (m.occlusion_texture.clone(), 1.0),
        ];
        let normaal = m.normal_map_texture.clone().map(|h| (h, a.relief));
        for (h, contrast) in texturen.into_iter().filter_map(|(h, c)| Some((h?, c))) {
            if !klare_beelden.insert(h.id()) {
                continue;
            }
            let Some(mut beeld) = beelden.get_mut(&h) else {
                continue;
            };
            if contrast != 1.0 {
                verlaag_contrast(&mut beeld, contrast);
            }
            maak_mipmaps(&mut beeld);
        }
        if let Some((h, relief)) = normaal.filter(|(h, _)| klare_beelden.insert(h.id())) {
            let Some(mut beeld) = beelden.get_mut(&h) else {
                continue;
            };
            if relief != 1.0 {
                versterk_relief(&mut beeld, relief);
            }
            maak_mipmaps(&mut beeld);
        }
    }
}

fn srgb_naar_lineair(b: u8) -> f32 {
    let c = f32::from(b) / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn lineair_naar_srgb(c: f32) -> u8 {
    let c = c.clamp(0.0, 1.0);
    let s = if c <= 0.003_130_8 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    };
    (s * 255.0).round() as u8
}

/// Haalt het contrast van een kleurtextuur (RGBA8) terug rond haar gemiddelde, in lineair licht.
fn verlaag_contrast(beeld: &mut Image, contrast: f32) {
    let srgb = beeld.texture_descriptor.format == TextureFormat::Rgba8UnormSrgb;
    if !srgb && beeld.texture_descriptor.format != TextureFormat::Rgba8Unorm {
        return;
    }
    let Some(data) = beeld.data.as_mut() else {
        warn!("textuur zonder pixels in het geheugen: contrast blijft");
        return;
    };
    let naar = |b: u8| {
        if srgb {
            srgb_naar_lineair(b)
        } else {
            f32::from(b) / 255.0
        }
    };
    let terug = |c: f32| {
        if srgb {
            lineair_naar_srgb(c)
        } else {
            (c.clamp(0.0, 1.0) * 255.0).round() as u8
        }
    };
    let pixels = data.len() / 4;
    let mut som = [0.0f64; 3];
    for p in data.chunks_exact(4) {
        for k in 0..3 {
            som[k] += f64::from(naar(p[k]));
        }
    }
    let gem = som.map(|s| (s / pixels.max(1) as f64) as f32);
    for p in data.chunks_exact_mut(4) {
        for k in 0..3 {
            p[k] = terug(gem[k] + (naar(p[k]) - gem[k]) * contrast);
        }
    }
}

/// Laat een normal map (RGBA8, lineair) `factor` keer zo sterk golven: de schuinte van elke
/// normaal keer de factor, daarna weer lengte 1.
fn versterk_relief(beeld: &mut Image, factor: f32) {
    if beeld.texture_descriptor.format != TextureFormat::Rgba8Unorm {
        return;
    }
    let Some(data) = beeld.data.as_mut() else {
        warn!("normal map zonder pixels in het geheugen: reliëf blijft");
        return;
    };
    for p in data.chunks_exact_mut(4) {
        let n = Vec3::new(f32::from(p[0]), f32::from(p[1]), f32::from(p[2])) / 127.5 - Vec3::ONE;
        let n = Vec3::new(n.x * factor, n.y * factor, n.z.max(0.0)).normalize_or(Vec3::Z);
        for (k, c) in n.to_array().into_iter().enumerate() {
            p[k] = ((c + 1.0) * 127.5).round().clamp(0.0, 255.0) as u8;
        }
    }
}

/// Maakt de mipmaps van een RGBA8-textuur zonder mipmaps (zoals een JPEG uit het model): elk
/// niveau het gemiddelde van vier pixels, voor een kleurtextuur in lineair licht. Daarbij
/// filtert de GPU schuin en tot 16 keer anisotroop, zodat het tapijt in de verte scherp blijft
/// zonder te flikkeren.
pub fn maak_mipmaps(beeld: &mut Image) {
    let d = &beeld.texture_descriptor;
    let srgb = d.format == TextureFormat::Rgba8UnormSrgb;
    if (!srgb && d.format != TextureFormat::Rgba8Unorm)
        || d.mip_level_count != 1
        || d.size.depth_or_array_layers != 1
    {
        return;
    }
    let (mut w, mut h) = (d.size.width as usize, d.size.height as usize);
    let Some(data) = beeld.data.as_mut() else {
        warn!("textuur zonder pixels in het geheugen: geen mipmaps");
        return;
    };
    if data.len() != w * h * 4 {
        return;
    }
    let mut niveaus = 1;
    let mut vorig: Vec<f32> = data
        .iter()
        .enumerate()
        .map(|(i, b)| {
            if srgb && i % 4 != 3 {
                srgb_naar_lineair(*b)
            } else {
                f32::from(*b) / 255.0
            }
        })
        .collect();
    while w > 1 || h > 1 {
        let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
        let mut nieuw = vec![0.0f32; nw * nh * 4];
        for y in 0..nh {
            for x in 0..nw {
                let (x0, y0) = ((2 * x).min(w - 1), (2 * y).min(h - 1));
                let (x1, y1) = ((2 * x + 1).min(w - 1), (2 * y + 1).min(h - 1));
                for k in 0..4 {
                    let p = |px: usize, py: usize| vorig[(py * w + px) * 4 + k];
                    nieuw[(y * nw + x) * 4 + k] =
                        (p(x0, y0) + p(x1, y0) + p(x0, y1) + p(x1, y1)) / 4.0;
                }
            }
        }
        data.extend(nieuw.iter().enumerate().map(|(i, c)| {
            if srgb && i % 4 != 3 {
                lineair_naar_srgb(*c)
            } else {
                (c.clamp(0.0, 1.0) * 255.0).round() as u8
            }
        }));
        vorig = nieuw;
        (w, h) = (nw, nh);
        niveaus += 1;
    }
    beeld.texture_descriptor.mip_level_count = niveaus;
    // de sampler uit het model houdt zijn herhaling; zonder eigen sampler blijft de standaard
    if let ImageSampler::Descriptor(s) = &mut beeld.sampler {
        s.min_filter = ImageFilterMode::Linear;
        s.mag_filter = ImageFilterMode::Linear;
        s.mipmap_filter = ImageFilterMode::Linear;
        s.anisotropy_clamp = 16;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::asset::RenderAssetUsages;
    use bevy::render::render_resource::{Extent3d, TextureDimension};

    #[test]
    fn hout_wordt_iets_donkerder_en_houdt_zijn_tint() {
        // het perenhout uit het model, lineair
        let hout = LinearRgba::rgb(1.0, 0.503, 0.06);
        let na = HOUT.kleur(hout);
        assert!(na.red < hout.red && na.green < hout.green, "donkerder: {na:?}");
        assert!(
            (na.green / na.red - hout.green / hout.red).abs() < 1e-4,
            "dezelfde tint: {na:?}"
        );
    }

    #[test]
    fn mipmaps_lopen_tot_een_pixel_en_middelen_in_lineair_licht() {
        // een dambord van zwart en wit, 4 bij 2: het kleinste niveau is middengrijs in licht
        let pixels: Vec<u8> = (0..8)
            .flat_map(|i| {
                if (i + i / 4) % 2 == 0 {
                    [0, 0, 0, 255]
                } else {
                    [255; 4]
                }
            })
            .collect();
        let mut beeld = Image::new(
            Extent3d {
                width: 4,
                height: 2,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            pixels,
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::default(),
        );
        maak_mipmaps(&mut beeld);
        assert_eq!(beeld.texture_descriptor.mip_level_count, 3);
        let data = beeld.data.as_ref().unwrap();
        // 4x2 + 2x1 + 1x1 pixels
        assert_eq!(data.len(), (8 + 2 + 1) * 4);
        let laatste = &data[data.len() - 4..];
        // de helft van het licht is in sRGB 188, niet 128
        assert_eq!(laatste[0], 188);
        assert_eq!(laatste[3], 255);
    }

    #[test]
    fn minder_contrast_houdt_het_gemiddelde() {
        let mut beeld = Image::new(
            Extent3d {
                width: 2,
                height: 1,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            vec![0, 0, 0, 255, 200, 200, 200, 255],
            TextureFormat::Rgba8Unorm,
            RenderAssetUsages::default(),
        );
        verlaag_contrast(&mut beeld, 0.5);
        assert_eq!(
            beeld.data.unwrap(),
            vec![50, 50, 50, 255, 150, 150, 150, 255]
        );
    }

    #[test]
    fn meer_relief_maakt_een_schuine_normaal_schuiner_en_laat_een_vlakke_staan() {
        // een vlakke normaal (128, 128, 255) en een iets schuine (140, 128, 254)
        let mut beeld = Image::new(
            Extent3d {
                width: 2,
                height: 1,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            vec![128, 128, 255, 255, 140, 128, 254, 255],
            TextureFormat::Rgba8Unorm,
            RenderAssetUsages::default(),
        );
        versterk_relief(&mut beeld, 4.0);
        let d = beeld.data.unwrap();
        assert!((i32::from(d[0]) - 128).abs() <= 1 && d[2] >= 254, "vlak blijft vlak: {:?}", &d[..4]);
        assert!(d[4] > 160, "schuiner: {:?}", &d[4..8]);
        let n = Vec3::new(f32::from(d[4]), f32::from(d[5]), f32::from(d[6])) / 127.5 - Vec3::ONE;
        assert!((n.length() - 1.0).abs() < 0.02, "lengte 1: {n}");
    }
}


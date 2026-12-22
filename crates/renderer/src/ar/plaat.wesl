// Het beeld van de studio met zijn diepte. Elk punt van de studio komt zo op zijn echte afstand te
// staan: wat vóór het AR-paneel staat, dekt het af. De shader rekent per sample van de MSAA, zodat
// die rand glad is.
import bevy_pbr::render::mesh_view_bindings::view;

struct Plaat {
    // de assen van de camera van het beeld, met achter rechts en op de halve maat op 1 meter
    rechts: vec4<f32>,
    op: vec4<f32>,
    // met de meters per stap van de dieptekaart
    vooruit: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> plaat: Plaat;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var beeld: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var beeld_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var diepte: texture_2d<u32>;

// waar de vier samples in een pixel liggen
const SAMPLES = array<vec2<f32>, 4>(
    vec2<f32>(-0.125, -0.375),
    vec2<f32>(0.375, -0.125),
    vec2<f32>(-0.375, 0.125),
    vec2<f32>(0.125, 0.375),
);

struct Uit {
    @location(0) kleur: vec4<f32>,
    @builtin(frag_depth) diepte: f32,
}

@fragment
fn fragment(@builtin(position) plek: vec4<f32>, @builtin(sample_index) sample: u32) -> Uit {
    var samples = SAMPLES;
    let p = (plek.xy + samples[sample & 3u] - view.viewport.xy) / view.viewport.zw;
    let ver = view.world_from_clip * vec4<f32>(p.x * 2.0 - 1.0, 1.0 - p.y * 2.0, 0.5, 1.0);
    let straal = ver.xyz / ver.w - view.world_position;
    let langs = dot(straal, plaat.vooruit.xyz);
    let uv = vec2<f32>(
        0.5 + 0.5 * dot(straal, plaat.rechts.xyz) / (langs * plaat.rechts.w),
        0.5 - 0.5 * dot(straal, plaat.op.xyz) / (langs * plaat.op.w),
    );
    var uit: Uit;
    uit.kleur = vec4<f32>(textureSampleLevel(beeld, beeld_sampler, uv, 0.0).rgb, 1.0);
    let maat = vec2<f32>(textureDimensions(diepte));
    let stap = textureLoad(diepte, vec2<i32>(clamp(uv * maat, vec2<f32>(0.0), maat - 1.0)), 0).r;
    // zonder diepte is er alleen achtergrond: oneindig ver weg
    uit.diepte = 0.0;
    if (stap > 0u) {
        let punt = view.world_position + straal * (f32(stap) * plaat.vooruit.w / langs);
        let clip = view.clip_from_world * vec4<f32>(punt, 1.0);
        uit.diepte = clip.z / clip.w;
    }
    return uit;
}

// Het beeld van de studio, voor de achtergrond en voor wat je door het glas van het AR-paneel ziet.
import bevy_pbr::render::mesh_view_bindings::view;
import bevy_pbr::render::forward_io::VertexOutput;

struct Studiobeeld {
    // de assen van de camera van het beeld, met achter rechts en op de halve maat op 1 meter
    rechts: vec4<f32>,
    op: vec4<f32>,
    // met de meters per stap van de dieptekaart
    vooruit: vec4<f32>,
    // de kleur van het glas met zijn dekking
    glas: vec4<f32>,
    // x: 1 bij video, die het beeld precies vult; y: hoe ver het paneel omhoog is; z: op welke
    // afstand de scherven staan, in meter
    soort: vec4<f32>,
    // bij de sprong naar de Kaart: de kleur van haar achtergrond, en hoe ver de scherven dicht zijn
    sprong: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> s: Studiobeeld;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var beeld: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var beeld_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var diepte: texture_2d<u32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(4) var kleur: texture_2d<f32>;

fn naar_lineair(c: vec3<f32>) -> vec3<f32> {
    return select(pow((c + 0.055) / 1.055, vec3<f32>(2.4)), c / 12.92, c <= vec3<f32>(0.04045));
}

// de richting waarin een punt van het beeld kijkt, vanaf de camera
fn straal_bij(p: vec2<f32>) -> vec3<f32> {
    let ver = view.world_from_clip * vec4<f32>(p.x * 2.0 - 1.0, 1.0 - p.y * 2.0, 0.5, 1.0);
    return ver.xyz / ver.w - view.world_position;
}

fn plek_in_beeld(p: vec2<f32>) -> vec2<f32> {
    if (s.soort.x > 0.5) {
        return p;
    }
    let straal = straal_bij(p);
    let langs = dot(straal, s.vooruit.xyz);
    return vec2<f32>(
        0.5 + 0.5 * dot(straal, s.rechts.xyz) / (langs * s.rechts.w),
        0.5 - 0.5 * dot(straal, s.op.xyz) / (langs * s.op.w),
    );
}

fn kleur_op(uv: vec2<f32>) -> vec3<f32> {
    let a = textureSampleLevel(beeld, beeld_sampler, uv, 0.0);
    if (s.soort.x < 0.5) {
        return a.rgb;
    }
    // video: helderheid en kleur apart, BT.709 met het bereik 16 tot 235
    let y = (a.r * 255.0 - 16.0) / 219.0;
    let c = (textureSampleLevel(kleur, beeld_sampler, uv, 0.0).rg * 255.0 - 128.0) / 224.0;
    let rgb = vec3<f32>(y + 1.5748 * c.y, y - 0.1873 * c.x - 0.4681 * c.y, y + 1.8556 * c.x);
    return naar_lineair(clamp(rgb, vec3<f32>(0.0), vec3<f32>(1.0)));
}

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

const KANTEN = array<f32, 8>(-900.0, 60.0, 330.0, 720.0, 960.0, 1330.0, 1690.0, 2900.0);
const BEURT = array<f32, 7>(3.0, 1.0, 0.0, 2.0, 4.0, 5.0, 6.0);

// Schuine scherven schuiven om en om van boven en van onder dicht. Geeft hoeveel van dit punt al
// bij de Kaart hoort, en het licht op hun rand.
fn scherven(p: vec2<f32>) -> vec2<f32> {
    var kanten = KANTEN;
    var beurt = BEURT;
    let schuin = 0.418879;
    let q = p * vec2<f32>(1920.0, 1080.0) - vec2<f32>(0.0, 540.0);
    let u = q.x * cos(schuin) + q.y * sin(schuin);
    let v = q.y * cos(schuin) - q.x * sin(schuin);
    var dicht = 0.0;
    var licht = 0.0;
    for (var i = 0u; i < 7u; i++) {
        let t = clamp((s.sprong.w - beurt[i] / 6.0 * 0.4) / 0.6, 0.0, 1.0);
        if (t <= 0.0) {
            continue;
        }
        let ver = 1.0 - pow(1.0 - t, 3.0);
        let grens = -1500.0 + 3000.0 * ver;
        let opzij = min(u - kanten[i], kanten[i + 1u] - u) + select(0.0, 3.0, t >= 0.999);
        let d = min(opzij, select(v + grens, grens - v, (i & 1u) == 1u));
        dicht = max(dicht, clamp(d / 1.6 + 0.5, 0.0, 1.0));
        licht = max(licht, exp(-(d * d) / 4.84) * sqrt(1.0 - ver));
    }
    return vec2<f32>(dicht, licht);
}

// De achtergrond. Elk punt van de studio komt op zijn echte afstand te staan: wat vóór het paneel
// staat, dekt het af. Hij rekent per sample van de MSAA, zodat die rand glad is.
@fragment
fn achtergrond(@builtin(position) plek: vec4<f32>, @builtin(sample_index) sample: u32) -> Uit {
    var samples = SAMPLES;
    let p = (plek.xy + samples[sample & 3u] - view.viewport.xy) / view.viewport.zw;
    let uv = plek_in_beeld(p);
    var uit: Uit;
    uit.kleur = vec4<f32>(kleur_op(uv), 1.0);
    let maat = vec2<f32>(textureDimensions(diepte));
    let stap = textureLoad(diepte, vec2<i32>(clamp(uv * maat, vec2<f32>(0.0), maat - 1.0)), 0).r;
    // zonder diepte is er alleen achtergrond: oneindig ver weg
    uit.diepte = 0.0;
    if (stap > 0u) {
        let straal = straal_bij(p);
        let punt = view.world_position + straal * (f32(stap) * s.vooruit.w / dot(straal, s.vooruit.xyz));
        let clip = view.clip_from_world * vec4<f32>(punt, 1.0);
        uit.diepte = clip.z / clip.w;
    }
    if (s.sprong.w > 0.0) {
        // waar een scherf ligt, is dit beeld doorzichtig en zie je de Kaart eronder
        let scherf = scherven(p);
        let rand = scherf.y * 0.55;
        uit.kleur = vec4<f32>(mix(mix(uit.kleur.rgb, s.sprong.rgb, scherf.x), vec3<f32>(0.75, 0.88, 1.0), rand), max(1.0 - scherf.x, rand));
        if (scherf.x > 0.5) {
            let clip = view.clip_from_view * vec4<f32>(0.0, 0.0, -s.soort.z, 1.0);
            uit.diepte = clip.z / clip.w;
        }
    }
    return uit;
}

// Matglas: de studio erachter is zacht te zien, met de kleur van het glas erover en een lichte
// glans die meeschuift met de camera.
@fragment
fn glas(in: VertexOutput) -> @location(0) vec4<f32> {
    let p = (in.position.xy - view.viewport.xy) / view.viewport.zw;
    var som = vec3<f32>(0.0);
    var gewicht = 0.0;
    for (var i = 0u; i < 28u; i++) {
        let r = sqrt((f32(i) + 0.5) / 28.0);
        let hoek = f32(i) * 2.39996;
        let w = 1.0 - 0.7 * r;
        let weg = vec2<f32>(cos(hoek), sin(hoek)) * r * 0.016 * vec2<f32>(0.5625, 1.0);
        som += kleur_op(plek_in_beeld(clamp(p + weg, vec2<f32>(0.001), vec2<f32>(0.999)))) * w;
        gewicht += w;
    }
    var c = mix(som / gewicht, s.glas.rgb, s.glas.a);
    let naar = normalize(view.world_position - in.world_position.xyz);
    // twee schuine banen licht, zoals een lamp in de ruit
    let schuin = in.uv.x * 0.85 + in.uv.y + naar.x * 1.4;
    let baan = smoothstep(0.0, 0.07, fract(schuin * 0.62) - 0.40) * smoothstep(0.0, 0.07, 0.56 - fract(schuin * 0.62))
        + 0.6 * smoothstep(0.0, 0.03, fract(schuin * 0.62) - 0.60) * smoothstep(0.0, 0.03, 0.65 - fract(schuin * 0.62));
    c += vec3<f32>(0.55, 0.68, 1.0) * baan * 0.028;
    // naar de rand vangt het glas meer licht
    let rand = min(min(in.uv.x, 1.0 - in.uv.x), min(in.uv.y, 1.0 - in.uv.y));
    c += vec3<f32>(0.50, 0.62, 1.0) * 0.06 * exp(-rand * 34.0);
    c += vec3<f32>(0.40, 0.52, 1.0) * 0.018 * (1.0 - in.uv.y);
    return vec4<f32>(c, clamp(s.soort.y * 3.0, 0.0, 1.0));
}

// Het paneel in het glanzende blad van de tafel: het spiegelbeeld is apart getekend, met dezelfde
// camera. Verder van de voet is het waziger en zwakker.
@fragment
fn spiegeling(in: VertexOutput) -> @location(0) vec4<f32> {
    let p = (in.position.xy - view.viewport.xy) / view.viewport.zw;
    let ver = in.uv.y;
    var som = vec4<f32>(0.0);
    for (var i = 0u; i < 20u; i++) {
        let r = sqrt((f32(i) + 0.5) / 20.0);
        let hoek = f32(i) * 2.39996;
        let weg = vec2<f32>(cos(hoek) * 0.5625 * 0.55, sin(hoek)) * r * (0.003 + 0.030 * ver);
        som += textureSampleLevel(beeld, beeld_sampler, p + weg, 0.0);
    }
    let c = som / 20.0;
    let opzij = smoothstep(0.0, 0.10, in.uv.x) * smoothstep(0.0, 0.10, 1.0 - in.uv.x);
    let sterk = 0.30 * pow(1.0 - ver, 1.3) * opzij * s.soort.y;
    return vec4<f32>(c.rgb * sterk, c.a * sterk * 0.55);
}

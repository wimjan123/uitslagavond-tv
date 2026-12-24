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
// cos(0.418879) en sin(0.418879)
const COS_SCHUIN: f32 = 0.91354547;
const SIN_SCHUIN: f32 = 0.40673662;

// Vooraf berekende 28-taps spiraal voor het matglas: (weg.x, weg.y, genormaliseerd gewicht)
const GLAS_TAPS = array<vec3<f32>, 28>(
    vec3<f32>(0.00120268, 0.00000000, 0.06073099),
    vec3<f32>(-0.00153601, 0.00250154, 0.05614316),
    vec3<f32>(0.00023509, -0.00476261, 0.05298443),
    vec3<f32>(0.00193607, 0.00448925, 0.05041691),
    vec3<f32>(-0.00355288, -0.00111717, 0.04819680),
    vec3<f32>(0.00336556, -0.00380617, 0.04621248),
    vec3<f32>(-0.00112564, 0.00744473, 0.04440175),
    vec3<f32>(-0.00214697, -0.00734868, 0.04272572),
    vec3<f32>(0.00465791, 0.00302387, 0.04115818),
    vec3<f32>(-0.00484568, 0.00355625, 0.03968044),
    vec3<f32>(0.00233580, -0.00887448, 0.03827864),
    vec3<f32>(0.00172641, 0.00978381, 0.03694214),
    vec3<f32>(-0.00520296, -0.00535991, 0.03566260),
    vec3<f32>(0.00610347, -0.00238595, 0.03443329),
    vec3<f32>(-0.00372465, 0.00941944, 0.03324874),
    vec3<f32>(-0.00086086, -0.01180560, 0.03210437),
    vec3<f32>(0.00528307, 0.00791486, 0.03099635),
    vec3<f32>(-0.00710903, 0.00052333, 0.02992144),
    vec3<f32>(0.00518521, -0.00917435, 0.02887682),
    vec3<f32>(-0.00034647, 0.01333815, 0.02786008),
    vec3<f32>(-0.00493441, -0.01051074, 0.02686909),
    vec3<f32>(0.00781611, 0.00186863, 0.02590198),
    vec3<f32>(-0.00662219, 0.00819243, 0.02495712),
    vec3<f32>(0.00180905, -0.01430083, 0.02403303),
    vec3<f32>(0.00418620, 0.01298517, 0.02312841),
    vec3<f32>(-0.00818272, -0.00463961, 0.02224206),
    vec3<f32>(0.00794796, -0.00652972, 0.02137293),
    vec3<f32>(-0.00344267, 0.01462773, 0.02052005),
);

// Vooraf berekende 20-taps spiraal voor de spiegeling in de tafel
const SPIEGEL_TAPS = array<vec2<f32>, 20>(
    vec2<f32>(0.04891648, 0.00000000),
    vec2<f32>(-0.06247401, 0.18499129),
    vec2<f32>(0.00956197, -0.35219985),
    vec2<f32>(0.07874567, 0.33198455),
    vec2<f32>(-0.14450649, -0.08261572),
    vec2<f32>(0.13688744, -0.28146971),
    vec2<f32>(-0.04578334, 0.55054517),
    vec2<f32>(-0.08732389, -0.54344257),
    vec2<f32>(0.18945146, 0.22361800),
    vec2<f32>(-0.19708845, 0.26298812),
    vec2<f32>(0.09500424, -0.65627675),
    vec2<f32>(0.07021851, 0.72352270),
    vec2<f32>(-0.21162020, -0.39637099),
    vec2<f32>(0.24824671, -0.17644370),
    vec2<f32>(-0.15149276, 0.69657720),
    vec2<f32>(-0.03501367, -0.87303568),
    vec2<f32>(0.21487863, 0.58531215),
    vec2<f32>(-0.28914603, 0.03870060),
    vec2<f32>(0.21089811, -0.67845234),
    vec2<f32>(-0.01409199, 0.98636971),
);

// Schuine scherven schuiven om en om van boven en van onder dicht. Geeft hoeveel van dit punt al
// bij de Kaart hoort, en het licht op hun rand.
fn scherven(p: vec2<f32>) -> vec2<f32> {
    var kanten = KANTEN;
    var beurt = BEURT;
    let q = p * vec2<f32>(1920.0, 1080.0) - vec2<f32>(0.0, 540.0);
    let u = q.x * COS_SCHUIN + q.y * SIN_SCHUIN;
    let v = q.y * COS_SCHUIN - q.x * SIN_SCHUIN;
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
    let is_video = s.soort.x > 0.5;
    var straal = vec3<f32>(0.0);
    var langs = 1.0;
    var uv = p;
    if (!is_video) {
        straal = straal_bij(p);
        langs = dot(straal, s.vooruit.xyz);
        uv = vec2<f32>(
            0.5 + 0.5 * dot(straal, s.rechts.xyz) / (langs * s.rechts.w),
            0.5 - 0.5 * dot(straal, s.op.xyz) / (langs * s.op.w),
        );
    }
    var uit: Uit;
    uit.kleur = vec4<f32>(kleur_op(uv), 1.0);
    let maat = vec2<f32>(textureDimensions(diepte));
    let stap = textureLoad(diepte, vec2<i32>(clamp(uv * maat, vec2<f32>(0.0), maat - 1.0)), 0).r;
    // zonder diepte is er alleen achtergrond: oneindig ver weg
    uit.diepte = 0.0;
    if (stap > 0u) {
        if (is_video) {
            straal = straal_bij(p);
            langs = dot(straal, s.vooruit.xyz);
        }
        let punt = view.world_position + straal * (f32(stap) * s.vooruit.w / langs);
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
    let is_video = s.soort.x > 0.5;
    // lineaire basis voor straal_bij(q), zodat de 28-taps lus geen 28 mat4-vermenigvuldigingen doet
    let m0 = view.world_from_clip[0];
    let m1 = view.world_from_clip[1];
    let basis = view.world_from_clip[2] * 0.5 + view.world_from_clip[3] - m0 + m1;
    let dx = m0 * 2.0;
    let dy = m1 * -2.0;
    let inv_rx = 0.5 / s.rechts.w;
    let inv_ry = 0.5 / s.op.w;
    var taps = GLAS_TAPS;
    var som = vec3<f32>(0.0);
    for (var i = 0u; i < 28u; i++) {
        let tap = taps[i];
        let q = clamp(p + tap.xy, vec2<f32>(0.001), vec2<f32>(0.999));
        var uv = q;
        if (!is_video) {
            let ver = basis + dx * q.x + dy * q.y;
            let straal = ver.xyz / ver.w - view.world_position;
            let inv_langs = 1.0 / dot(straal, s.vooruit.xyz);
            uv = vec2<f32>(
                0.5 + dot(straal, s.rechts.xyz) * inv_langs * inv_rx,
                0.5 - dot(straal, s.op.xyz) * inv_langs * inv_ry,
            );
        }
        som += kleur_op(uv) * tap.z;
    }
    var c = mix(som, s.glas.rgb, s.glas.a);
    let naar = normalize(view.world_position - in.world_position.xyz);
    // twee schuine banen licht, zoals een lamp in de ruit
    let schuin = in.uv.x * 0.85 + in.uv.y + naar.x * 1.4;
    let f = fract(schuin * 0.62);
    let baan = smoothstep(0.0, 0.07, f - 0.40) * smoothstep(0.0, 0.07, 0.56 - f)
        + 0.6 * smoothstep(0.0, 0.03, f - 0.60) * smoothstep(0.0, 0.03, 0.65 - f);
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
    let straal = 0.003 + 0.030 * ver;
    var taps = SPIEGEL_TAPS;
    var som = vec4<f32>(0.0);
    for (var i = 0u; i < 20u; i++) {
        som += textureSampleLevel(beeld, beeld_sampler, p + taps[i] * straal, 0.0);
    }
    let c = som * 0.05;
    let opzij = smoothstep(0.0, 0.10, in.uv.x) * smoothstep(0.0, 0.10, 1.0 - in.uv.x);
    let sterk = 0.30 * pow(1.0 - ver, 1.3) * opzij * s.soort.y;
    return vec4<f32>(c.rgb * sterk, c.a * sterk * 0.55);
}

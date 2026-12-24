// Glasplaten die in de diepte tuimelen (zie glasplaten.rs). Per plaat snijdt de kijkstraal van deze
// pixel het vlak van de plaat; de afstand tot de rand geeft de rand, de vulling en de onscherpte.
// De per-beeld constante positie, rotatie en glans van de 15 platen staan vooraf berekend in het uniform.
import bevy_ui_render::ui_vertex_output::UiVertexOutput;

struct PlaatUniform {
    // r[0] (xyz) en dot(oog - midden, r[0]) (w)
    u_as: vec4<f32>,
    // r[1] (xyz) en dot(oog - midden, r[1]) (w)
    v_as: vec4<f32>,
    // normaal = r[2] (xyz) en dot(midden - oog, normaal) (w)
    normaal_d: vec4<f32>,
    // halve maat (x, y), waas (z), 0.62 * glans (w)
    maat_waas_glans: vec4<f32>,
}

struct Glas {
    kleur: vec4<f32>,
    // x: 5.0 * schaal (halve dikte); y: ongebruikt; z en w: de maat in pixels van 1920 bij 1080
    plek: vec4<f32>,
    // x: (1 - vertrek) * smoothstep(0, 0.35, komst) * kleur.a; w: deel van de breedte dat rechts wegloopt
    stand: vec4<f32>,
    platen: array<PlaatUniform, 15>,
}

@group(1) @binding(0) var<uniform> g: Glas;

const AANTAL: u32 = 15u;
const BRANDPUNT: f32 = 1500.0;
// mix(1.0, 0.35, clamp(s.plek.z / 1100.0, 0.0, 1.0)) per plaat
const DIEP = array<f32, 15>(
    0.84636364,
    0.94681818,
    0.75181818,
    0.92909091,
    0.69272727,
    0.53909091,
    0.79909091,
    0.88181818,
    0.62181818,
    0.91136364,
    0.82272727,
    0.72818182,
    0.64545455,
    0.46818182,
    0.37954545,
);

// hoe dekkend de rand is op afstand `d` (in pixels) van de rand
fn lijn(d: f32, waas: f32) -> f32 {
    return (1.0 - smoothstep(1.0, 1.0 + waas, abs(d))) * min(1.0, 4.0 / (1.0 + waas));
}

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let alfa_basis = g.stand.x;
    if (alfa_basis <= 0.0) {
        return vec4<f32>(0.0);
    }
    let p = (in.uv - 0.5) * g.plek.zw;
    let straal = vec3<f32>(p, BRANDPUNT);
    let inv_straal_len = inverseSqrt(dot(straal, straal));
    let dikte = g.plek.x;
    var diepen = DIEP;
    var som = vec3<f32>(0.0);
    var dekking = 0.0;
    for (var i = 0u; i < AANTAL; i++) {
        let pl = g.platen[i];
        let noemer = dot(straal, pl.normaal_d.xyz);
        let abs_noemer = abs(noemer);
        if (abs_noemer < 24.0) {
            continue;
        }
        let inv_noemer = 1.0 / noemer;
        let schuin = clamp(abs_noemer * inv_straal_len, 0.12, 1.0);
        let maat = pl.maat_waas_glans.xy;
        let waas_per_t = pl.maat_waas_glans.z / schuin;
        let glans_k = pl.maat_waas_glans.w;
        let sr0 = dot(straal, pl.u_as.xyz);
        let sr1 = dot(straal, pl.v_as.xyz);
        let inv_my = 0.5 * sign(noemer) / maat.y;
        var vulling = 0.0;
        var rand = 0.0;
        for (var kant = 0u; kant < 2u; kant++) {
            let offset = select(-dikte, dikte, kant == 1u);
            let t = (pl.normaal_d.w + offset) * inv_noemer;
            if (t <= 0.05) {
                continue;
            }
            let q = vec2<f32>(pl.u_as.w + t * sr0, pl.v_as.w + t * sr1);
            let d2 = abs(q) - maat;
            let d = max(d2.x, d2.y);
            let w = waas_per_t * t;
            if (d >= 1.0 + w) {
                continue;
            }
            let in_plaat = 1.0 - smoothstep(-w, w, d);
            let verloop = 0.35 + 0.65 * clamp(0.5 + q.y * inv_my, 0.0, 1.0);
            vulling = max(vulling, in_plaat * (0.05 + glans_k * verloop));
            rand = max(rand, lijn(d, w) * (0.30 + 0.45 * verloop));
        }
        if (vulling + rand <= 0.0) {
            continue;
        }
        let a = clamp(vulling + rand, 0.0, 1.0) * diepen[i];
        let kleur = mix(g.kleur.rgb, vec3<f32>(1.0), clamp(vulling * 0.7 + rand * 0.25, 0.0, 0.8));
        som = som * (1.0 - a) + kleur * a;
        dekking = dekking + a * (1.0 - dekking);
    }
    let rechts = select(1.0, 1.0 - smoothstep(1.0 - g.stand.w, 1.0, in.uv.x), g.stand.w > 0.0);
    let alfa = dekking * rechts * alfa_basis;
    return vec4<f32>(som / max(dekking, 0.0001), alfa);
}

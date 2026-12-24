// De achtergrond van de Kaart, in beeldruimte: de zee met twee zachte gloeden en daarin traag
// bewegende glasscherven. Gemengd in sRGB, zoals een vormgever het in een tekenprogramma ziet.
import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::view;

struct Achtergrond {
    zee_fase: vec4<f32>,
    gloed_scherven: vec4<f32>,
    // vooraf berekende gloedmiddens: (x1, y1, x2, y2)
    licht_plek: vec4<f32>,
    // per scherf: (midden.x, midden.y, cos(hoek), sin(hoek))
    scherven: array<vec4<f32>, 13>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> a: Achtergrond;

const AANTAL: u32 = 13u;
// per scherf: halve maat (x, y), waas (max(vorm.y * 1.6, 1.0)), dekking (negatief = alleen omlijning)
const SCHERVEN_MAAT = array<vec4<f32>, 13>(
    vec4<f32>(95.0, 65.0, 14.4, 0.34),
    vec4<f32>(60.0, 115.0, 11.2, -0.16),
    vec4<f32>(30.0, 210.0, 16.0, 0.13),
    vec4<f32>(25.0, 150.0, 17.6, 0.12),
    vec4<f32>(45.0, 110.0, 25.6, 0.20),
    vec4<f32>(130.0, 9.0, 4.8, 0.20),
    vec4<f32>(45.0, 6.0, 3.2, 0.30),
    vec4<f32>(9.0, 115.0, 6.4, 0.16),
    vec4<f32>(165.0, 95.0, 4.8, -0.10),
    vec4<f32>(120.0, 75.0, 8.0, -0.07),
    vec4<f32>(130.0, 85.0, 22.4, 0.12),
    vec4<f32>(90.0, 55.0, 19.2, 0.10),
    vec4<f32>(75.0, 47.0, 16.0, 0.10),
);

fn gloed(p: vec2<f32>, midden: vec2<f32>, inv_straal: vec2<f32>) -> f32 {
    let d = 1.0 - min(length((p - midden) * inv_straal), 1.0);
    return d * d * (3.0 - 2.0 * d);
}

fn naar_lineair(c: vec3<f32>) -> vec3<f32> {
    return select(pow((c + 0.055) / 1.055, vec3<f32>(2.4)), c / 12.92, c <= vec3<f32>(0.04045));
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let p = (in.position.xy - view.viewport.xy) / view.viewport.zw * vec2<f32>(1920.0, 1080.0);
    let zee = a.zee_fase.rgb;
    let licht = gloed(p, a.licht_plek.xy, vec2<f32>(0.001, 0.00125))
        + 0.85 * gloed(p, a.licht_plek.zw, vec2<f32>(1.0 / 900.0, 1.0 / 700.0));
    var kleur = mix(zee, a.gloed_scherven.rgb, min(licht, 1.0));
    let scherven_sterk = a.gloed_scherven.w;
    if (scherven_sterk > 0.0) {
        let glas = mix(a.gloed_scherven.rgb, vec3<f32>(1.0), 0.72);
        var maten = SCHERVEN_MAAT;
        for (var i = 0u; i < AANTAL; i++) {
            let s = a.scherven[i];
            let m = maten[i];
            let q = p - s.xy;
            let r = vec2<f32>(q.x * s.z + q.y * s.w, q.y * s.z - q.x * s.w);
            let d = abs(r) - m.xy;
            let buiten = max(d.x, d.y);
            let waas = m.z;
            if (m.w < 0.0) {
                let ab = abs(buiten);
                if (ab < 1.5 + waas) {
                    let vlak = 1.0 - smoothstep(1.5, 1.5 + waas, ab);
                    kleur = mix(kleur, glas, vlak * (-m.w) * scherven_sterk);
                }
            } else if (buiten < waas) {
                let vlak = 1.0 - smoothstep(-waas, waas, buiten);
                kleur = mix(kleur, glas, vlak * m.w * scherven_sterk);
            }
        }
    }
    // ver weg loopt de vloer over in de kleur achter de camera
    let ver = smoothstep(1400.0, 2800.0, length(in.world_position.xz));
    return vec4<f32>(naar_lineair(mix(kleur, zee, ver)), 1.0);
}

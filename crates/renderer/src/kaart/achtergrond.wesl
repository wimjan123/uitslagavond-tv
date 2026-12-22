// De achtergrond van de Kaart, in beeldruimte: de zee met twee zachte gloeden en daarin traag
// bewegende glasscherven. Gemengd in sRGB, zoals een vormgever het in een tekenprogramma ziet.
import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::view;

struct Achtergrond {
    zee_fase: vec4<f32>,
    gloed_scherven: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> a: Achtergrond;

// midden en halve maat in pixels van 1920 bij 1080
struct Scherf {
    plek: vec4<f32>,
    // draai in graden, waas in pixels, dekking, 1 = alleen een omlijning
    vorm: vec4<f32>,
}

const AANTAL: u32 = 13u;
const SCHERVEN = array<Scherf, 13>(
    Scherf(vec4<f32>(1785.0, 505.0, 95.0, 65.0), vec4<f32>(38.0, 9.0, 0.34, 0.0)),
    Scherf(vec4<f32>(1388.0, 75.0, 60.0, 115.0), vec4<f32>(-8.0, 7.0, 0.16, 1.0)),
    Scherf(vec4<f32>(1530.0, 270.0, 30.0, 210.0), vec4<f32>(28.0, 10.0, 0.13, 0.0)),
    Scherf(vec4<f32>(1685.0, 330.0, 25.0, 150.0), vec4<f32>(28.0, 11.0, 0.12, 0.0)),
    Scherf(vec4<f32>(1695.0, 710.0, 45.0, 110.0), vec4<f32>(8.0, 16.0, 0.20, 0.0)),
    Scherf(vec4<f32>(1190.0, 1009.0, 130.0, 9.0), vec4<f32>(-14.0, 3.0, 0.20, 0.0)),
    Scherf(vec4<f32>(1315.0, 991.0, 45.0, 6.0), vec4<f32>(-14.0, 2.0, 0.30, 0.0)),
    Scherf(vec4<f32>(1509.0, 955.0, 9.0, 115.0), vec4<f32>(24.0, 4.0, 0.16, 0.0)),
    Scherf(vec4<f32>(1865.0, 955.0, 165.0, 95.0), vec4<f32>(-24.0, 3.0, 0.10, 1.0)),
    Scherf(vec4<f32>(1050.0, 1005.0, 120.0, 75.0), vec4<f32>(20.0, 5.0, 0.07, 1.0)),
    Scherf(vec4<f32>(70.0, 845.0, 130.0, 85.0), vec4<f32>(24.0, 14.0, 0.12, 0.0)),
    Scherf(vec4<f32>(420.0, 95.0, 90.0, 55.0), vec4<f32>(-28.0, 12.0, 0.10, 0.0)),
    Scherf(vec4<f32>(635.0, 867.0, 75.0, 47.0), vec4<f32>(32.0, 10.0, 0.10, 0.0)),
);

fn gloed(p: vec2<f32>, midden: vec2<f32>, straal: vec2<f32>) -> f32 {
    let d = 1.0 - min(length((p - midden) / straal), 1.0);
    return d * d * (3.0 - 2.0 * d);
}

fn naar_lineair(c: vec3<f32>) -> vec3<f32> {
    return select(pow((c + 0.055) / 1.055, vec3<f32>(2.4)), c / 12.92, c <= vec3<f32>(0.04045));
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let p = (in.position.xy - view.viewport.xy) / view.viewport.zw * vec2<f32>(1920.0, 1080.0);
    let t = a.zee_fase.w;
    let zee = a.zee_fase.rgb;
    let licht = gloed(p, vec2<f32>(115.0 + 60.0 * sin(t), 454.0), vec2<f32>(1000.0, 800.0))
        + 0.85 * gloed(p, vec2<f32>(1978.0, 1123.0 - 50.0 * cos(t)), vec2<f32>(900.0, 700.0));
    var kleur = mix(zee, a.gloed_scherven.rgb, min(licht, 1.0));
    let glas = mix(a.gloed_scherven.rgb, vec3<f32>(1.0), 0.72);
    var scherven = SCHERVEN;
    if (a.gloed_scherven.w > 0.0) {
        for (var i = 0u; i < AANTAL; i++) {
            let s = scherven[i];
            // elke scherf heeft een eigen richting en komt na een ronde terug op zijn plek
            let eigen = f32(i) * 2.4;
            let q = p - s.plek.xy - 26.0 * vec2<f32>(sin(t + eigen), 0.45 * cos(t + eigen));
            let hoek = radians(s.vorm.x + 2.5 * sin(t + eigen * 1.7));
            let r = vec2<f32>(q.x * cos(hoek) + q.y * sin(hoek), q.y * cos(hoek) - q.x * sin(hoek));
            let d = abs(r) - s.plek.zw;
            let buiten = max(d.x, d.y);
            let waas = max(s.vorm.y * 1.6, 1.0);
            var vlak = 1.0 - smoothstep(-waas, waas, buiten);
            if (s.vorm.w > 0.5) {
                vlak = 1.0 - smoothstep(1.5, 1.5 + waas, abs(buiten));
            }
            kleur = mix(kleur, glas, vlak * s.vorm.z * a.gloed_scherven.w);
        }
    }
    // ver weg loopt de vloer over in de kleur achter de camera
    let ver = smoothstep(1400.0, 2800.0, length(in.world_position.xz));
    return vec4<f32>(naar_lineair(mix(kleur, zee, ver)), 1.0);
}

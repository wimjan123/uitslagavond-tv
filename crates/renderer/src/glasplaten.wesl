// Glasplaten die in de diepte tuimelen (zie glasplaten.rs). Per plaat snijdt de kijkstraal van deze
// pixel het vlak van de plaat; de afstand tot de rand geeft de rand, de vulling en de onscherpte.
import bevy_ui_render::ui_vertex_output::UiVertexOutput;

struct Glas {
    kleur: vec4<f32>,
    // y: extra onscherpte in pixels; z en w: de maat in pixels van 1920 bij 1080
    plek: vec4<f32>,
    // lus in radialen, komst 0 tot 1, vertrek 0 tot 1, deel van de breedte dat rechts wegloopt
    stand: vec4<f32>,
}

@group(1) @binding(0) var<uniform> g: Glas;

struct Plaat {
    // plek in het veld (-1 tot 1) en diepte in pixels achter het beeld
    plek: vec3<f32>,
    // halve breedte en hoogte
    maat: vec2<f32>,
    // beginhoeken, en hoeveel hele rondjes per lus om de lange as
    hoek: vec3<f32>,
    rondjes: f32,
}

const AANTAL: u32 = 15u;
const PLATEN = array<Plaat, 15>(
    Plaat(vec3<f32>(-0.86, -0.30, 260.0), vec2<f32>(92.0, 44.0), vec3<f32>(0.5, 0.3, 0.62), 11.0),
    Plaat(vec3<f32>(-0.62, 0.72, 90.0), vec2<f32>(38.0, 92.0), vec3<f32>(-0.4, 0.8, 0.38), -13.0),
    Plaat(vec3<f32>(-0.48, -0.78, 420.0), vec2<f32>(22.0, 150.0), vec3<f32>(0.2, 1.1, -0.55), 9.0),
    Plaat(vec3<f32>(-0.16, -0.92, 120.0), vec2<f32>(56.0, 110.0), vec3<f32>(0.7, 0.2, 0.14), 12.0),
    Plaat(vec3<f32>(-0.22, 0.86, 520.0), vec2<f32>(80.0, 40.0), vec3<f32>(1.0, 0.5, -0.8), -10.0),
    Plaat(vec3<f32>(0.10, 0.28, 780.0), vec2<f32>(64.0, 34.0), vec3<f32>(0.3, 1.3, 0.9), 8.0),
    Plaat(vec3<f32>(0.30, -0.62, 340.0), vec2<f32>(70.0, 38.0), vec3<f32>(-0.8, 0.6, 1.1), -12.0),
    Plaat(vec3<f32>(0.44, 0.80, 200.0), vec2<f32>(104.0, 48.0), vec3<f32>(0.9, -0.4, -0.32), 11.0),
    Plaat(vec3<f32>(0.60, -0.86, 640.0), vec2<f32>(28.0, 130.0), vec3<f32>(0.1, 0.9, 0.5), 9.0),
    Plaat(vec3<f32>(0.74, 0.10, 150.0), vec2<f32>(48.0, 96.0), vec3<f32>(-0.5, 1.0, -0.42), -14.0),
    Plaat(vec3<f32>(0.90, -0.42, 300.0), vec2<f32>(84.0, 46.0), vec3<f32>(0.6, -0.7, 0.72), 10.0),
    Plaat(vec3<f32>(0.88, 0.70, 460.0), vec2<f32>(60.0, 30.0), vec3<f32>(1.2, 0.3, -0.9), -9.0),
    Plaat(vec3<f32>(-0.94, 0.34, 600.0), vec2<f32>(54.0, 28.0), vec3<f32>(0.4, -1.0, -0.2), 13.0),
    Plaat(vec3<f32>(-0.36, 0.12, 900.0), vec2<f32>(44.0, 90.0), vec3<f32>(-0.9, 0.7, 0.3), 8.0),
    Plaat(vec3<f32>(0.20, -0.12, 1050.0), vec2<f32>(90.0, 40.0), vec3<f32>(0.8, -0.9, -0.6), -8.0),
);

const BRANDPUNT: f32 = 1500.0;

fn draai(h: vec3<f32>) -> mat3x3<f32> {
    let c = cos(h);
    let s = sin(h);
    let x = mat3x3<f32>(1.0, 0.0, 0.0, 0.0, c.x, s.x, 0.0, -s.x, c.x);
    let y = mat3x3<f32>(c.y, 0.0, -s.y, 0.0, 1.0, 0.0, s.y, 0.0, c.y);
    let z = mat3x3<f32>(c.z, s.z, 0.0, -s.z, c.z, 0.0, 0.0, 0.0, 1.0);
    return z * y * x;
}

// hoe dekkend de rand is op afstand `d` (in pixels) van de rand
fn lijn(d: f32, dik: f32, waas: f32) -> f32 {
    return (1.0 - smoothstep(dik, dik + waas, abs(d))) * min(1.0, (dik * 2.0 + 2.0) / (dik + waas));
}

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    var platen = PLATEN;
    let half = g.plek.zw * 0.5;
    let p = (in.uv - 0.5) * g.plek.zw;
    let lus = g.stand.x;
    // snel op gang en zacht uitlopen
    let rest = pow(1.0 - g.stand.y, 3.0);
    let weg = g.stand.z * g.stand.z;
    // een laag paneel krijgt minder en kleinere platen dan het hele beeld
    let schaal = clamp(g.plek.w / 760.0, 0.62, 1.25);
    let licht = normalize(vec3<f32>(-0.35, -0.75, -0.55));
    var som = vec3<f32>(0.0);
    var dekking = 0.0;
    for (var i = 0u; i < AANTAL; i++) {
        let s = platen[i];
        let n = f32(i);
        let ver = 1.0 + s.plek.z / BRANDPUNT;
        // van buiten naar binnen, en bij het vertrek verder door
        let spreid = 1.0 + 1.5 * rest + 0.7 * weg;
        var midden = vec3<f32>(s.plek.xy * half * spreid * ver, s.plek.z - 500.0 * rest);
        midden += vec3<f32>(sin(lus * 7.0 + n * 2.4), cos(lus * 6.0 + n * 1.7), 0.0) * 16.0;
        let extra = (rest * 4.2 + weg * 1.6) * select(-1.0, 1.0, (i & 1u) == 0u);
        let r = draai(s.hoek + vec3<f32>(lus * s.rondjes + extra, 0.35 * sin(lus * 9.0 + n) + extra * 0.4, 0.12 * sin(lus * 5.0 + n * 3.1)));
        let maat = s.maat * schaal;
        let normaal = r[2];
        // hoe verder van het scherpe vlak, hoe zachter
        let waas = 1.3 + abs(midden.z - 160.0) * 0.016 + g.plek.y;
        // de kijkstraal begint op het brandpunt vóór het beeld
        let straal = vec3<f32>(p, BRANDPUNT);
        let oog = vec3<f32>(0.0, 0.0, -BRANDPUNT);
        var vulling = 0.0;
        var rand = 0.0;
        for (var kant = 0u; kant < 2u; kant++) {
            // de voor- en achterkant van het glas
            let c = midden + normaal * (f32(kant) * 2.0 - 1.0) * 5.0 * schaal;
            let noemer = dot(straal, normaal);
            if (abs(noemer) < 24.0) {
                continue;
            }
            let t = dot(c - oog, normaal) / noemer;
            if (t <= 0.05) {
                continue;
            }
            let lokaal = oog + straal * t - c;
            let q = vec2<f32>(dot(lokaal, r[0]), dot(lokaal, r[1]));
            // op een schuine plaat is een pixel in beeld meer dan een pixel op de plaat
            let schuin = clamp(abs(noemer) / length(straal), 0.12, 1.0);
            let d2 = abs(q) - maat;
            let d = max(d2.x, d2.y);
            let w = waas * t / schuin;
            let in_plaat = 1.0 - smoothstep(-w, w, d);
            // het licht glijdt over de plaat als hij naar de lamp draait
            let glans = pow(abs(dot(normaal, licht)), 5.0);
            let verloop = 0.35 + 0.65 * clamp(0.5 + 0.5 * q.y / maat.y * sign(noemer), 0.0, 1.0);
            vulling = max(vulling, in_plaat * (0.05 + 0.62 * glans * verloop));
            rand = max(rand, lijn(d, 1.0, w) * (0.30 + 0.45 * verloop));
        }
        let diep = mix(1.0, 0.35, clamp(s.plek.z / 1100.0, 0.0, 1.0));
        let a = clamp(vulling + rand, 0.0, 1.0) * diep;
        // waar het licht op valt, wordt het glas witter
        let kleur = mix(g.kleur.rgb, vec3<f32>(1.0), clamp(vulling * 0.7 + rand * 0.25, 0.0, 0.8));
        som = som * (1.0 - a) + kleur * a;
        dekking = dekking + a * (1.0 - dekking);
    }
    let rechts = select(1.0, 1.0 - smoothstep(1.0 - g.stand.w, 1.0, in.uv.x), g.stand.w > 0.0);
    let alfa = dekking * rechts * (1.0 - g.stand.z) * smoothstep(0.0, 0.35, g.stand.y) * g.kleur.a;
    return vec4<f32>(som / max(dekking, 0.0001), alfa);
}

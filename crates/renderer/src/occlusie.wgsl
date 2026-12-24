// Occlusie uit de diepte (zie occlusie.rs): hoeken, plooien en de vloer naast een bureau worden
// iets donkerder. Vast patroon, geen ruis: stil beeld blijft stil, ook na compressie.

struct Instellingen {
    // near van de camera (omgekeerde, oneindige diepte: diepte = near / afstand)
    near: f32,
    // tan van de halve beeldhoek, horizontaal en verticaal
    tan_x: f32,
    tan_y: f32,
    // straal in meter waarbinnen iets afdekt
    straal: f32,
    // 0 geen occlusie, 1 volle occlusie
    sterkte: f32,
    // wat dichterbij is dan dit (meter) wordt donkerder, tot voorgrond_donker
    voorgrond: f32,
    voorgrond_donker: f32,
    _c: f32,
    // omhoog in de ruimte van de camera
    omhoog: vec4<f32>,
    // het midden van de Zaal op de vloer (de oorsprong van de wereld) in de ruimte van de camera
    oorsprong: vec4<f32>,
    treden: vec4<f32>,
    achter: vec4<f32>,
    // lichtkringen: midden (xyz) en straal (w), en het extra licht per kanaal
    kring_a: vec4<f32>,
    kring_a_licht: vec4<f32>,
    kring_b: vec4<f32>,
    kring_b_licht: vec4<f32>,
    // lichtstrook: begin met halve breedte (w), eind met de halve breedte van de kern (w), en
    // het extra licht met dat van de kern (w)
    strook_van: vec4<f32>,
    strook_naar: vec4<f32>,
    strook_licht: vec4<f32>,
    // bloklicht: extra licht (rgb) en het aantal voeten (w), binnen- en buitenstraal (x, y), en
    // de voeten van de Stoelen
    blok_licht: vec4<f32>,
    blok_straal: vec4<f32>,
    blok: array<vec4<f32>, 48>,
}

@group(0) @binding(0) var bron: texture_2d<f32>;
@group(0) @binding(1) var bron_sampler: sampler;
@group(0) @binding(2) var<uniform> s: Instellingen;
@group(1) @binding(0) var diepte: texture_depth_multisampled_2d;

const AANTAL: i32 = 16;
// Vooraf berekende Vogel-spiraal: vec2(cos(i * GULDEN_HOEK), sin(i * GULDEN_HOEK)) * sqrt((i + 0.5) / 16)
const SPIRAAL = array<vec2<f32>, 16>(
    vec2<f32>(0.17677670, 0.00000000),
    vec2<f32>(-0.22577219, 0.20682582),
    vec2<f32>(0.03455805, -0.39377118),
    vec2<f32>(0.28457122, 0.37117276),
    vec2<f32>(-0.52222319, -0.09237393),
    vec2<f32>(0.49469539, -0.31468471),
    vec2<f32>(-0.16546593, 0.61552500),
    vec2<f32>(-0.31556147, -0.60759440),
    vec2<f32>(0.68464216, 0.25003022),
    vec2<f32>(-0.71225609, 0.29400896),
    vec2<f32>(0.34335450, -0.73372862),
    vec2<f32>(0.25373024, 0.80893199),
    vec2<f32>(-0.76474589, -0.44318588),
    vec2<f32>(0.89713398, -0.19723239),
    vec2<f32>(-0.54750691, 0.77877223),
    vec2<f32>(-0.12648677, -0.97608970),
);
// zoveel van de lichtstrook valt op een stootbord (een vlak dat opzij kijkt), en zoveel licht komt
// er daar bovenop: het stootbord is veel donkerder dan het tapijt, dus alleen lichter maken liet
// donkere strepen in de lijn
const STOOTBORD: f32 = 0.85;
const STOOTBORD_EIGEN: f32 = 0.04;

// De plek in de ruimte van de camera bij een pixel; z negatief, voor de camera.
fn plek_van_diepte(p: vec2<i32>, d: f32, schaal_xy: vec2<f32>, verschuif_xy: vec2<f32>) -> vec3<f32> {
    let z = s.near / max(d, 1e-7);
    let xy = (vec2<f32>(p) * schaal_xy + verschuif_xy) * z;
    return vec3<f32>(xy.x, xy.y, -z);
}

fn plek(px: vec2<i32>, max_px: vec2<i32>, schaal_xy: vec2<f32>, verschuif_xy: vec2<f32>) -> vec3<f32> {
    let p = clamp(px, vec2<i32>(0), max_px);
    let d = textureLoad(diepte, p, 0);
    return plek_van_diepte(p, d, schaal_xy, verschuif_xy);
}

// Wat er van v overblijft als je de hoogte eruit haalt.
fn vlak(v: vec3<f32>) -> vec3<f32> {
    return v - s.omhoog.xyz * dot(v, s.omhoog.xyz);
}

// Hoogte van de trede op deze plek boven de vloer van de Zaal.
fn hoogte_trede(v: vec3<f32>) -> f32 {
    let r = select(length(vlak(v)), dot(v, s.achter.xyz), s.achter.w == 1.0);
    return s.treden.z * clamp(ceil((r - s.treden.x) / s.treden.y), 0.0, s.treden.w);
}

fn op_de_vloer(p: vec3<f32>) -> f32 {
    let v = p - s.oorsprong.xyz;
    let boven = dot(v, s.omhoog.xyz) - hoogte_trede(v);
    return 1.0 - smoothstep(0.06, 0.16, abs(boven));
}

// Op de treden of het stootbord ertussen: de lichtstrook bij 76 loopt over de stootborden door, zodat
// hij één gloed is en geen losse stukken tussen de bureaus (council-ronde 7).
fn op_de_treden(p: vec3<f32>) -> f32 {
    let v = p - s.oorsprong.xyz;
    let boven = dot(v, s.omhoog.xyz) - hoogte_trede(v);
    let buiten = max(boven - 0.02, -s.treden.z - boven);
    return 1.0 - smoothstep(0.04, 0.12, buiten);
}

// Hoeveel van het bloklicht op punt p valt: een zachte schijf rond de dichtstbijzijnde voet.
fn bloklicht(p: vec3<f32>) -> f32 {
    let n = i32(s.blok_licht.w);
    var dichtst_sq = 1e12;
    for (var i = 0; i < n; i++) {
        let dv = vlak(p - s.blok[i].xyz);
        dichtst_sq = min(dichtst_sq, dot(dv, dv));
    }
    return 1.0 - smoothstep(s.blok_straal.x, s.blok_straal.y, sqrt(dichtst_sq));
}

// Hoeveel van een lichtkring op punt p valt: 1 in het midden, zacht naar 0 aan de rand.
fn kring(p: vec3<f32>, k: vec4<f32>) -> f32 {
    if (k.w <= 0.0) {
        return 0.0;
    }
    let r = length(vlak(p - k.xyz)) / k.w;
    return 1.0 - smoothstep(0.65, 1.0, r);
}

// Hoeveel van de lichtstrook op punt p valt: zacht over de breedte, met zachte uiteinden.
fn strook(p: vec3<f32>) -> f32 {
    let half = s.strook_van.w;
    if (half <= 0.0) {
        return 0.0;
    }
    let ab = vlak(s.strook_naar.xyz - s.strook_van.xyz);
    let lengte = max(length(ab), 1e-4);
    let langs = ab / lengte;
    let v = vlak(p - s.strook_van.xyz);
    let t = dot(v, langs);
    let opzij = length(v - langs * t);
    let breed = 1.0 - smoothstep(0.15, 1.0, opzij / half);
    let kern = 1.0 - smoothstep(0.6, 1.4, opzij / max(s.strook_naar.w, 1e-3));
    let einden = smoothstep(-0.4, 0.1, t) * (1.0 - smoothstep(lengte - 0.1, lengte + 0.4, t));
    return (breed * breed + kern * s.strook_licht.w) * einden;
}

@fragment
fn fragment(@builtin(position) positie: vec4<f32>, @location(0) uv: vec2<f32>) -> @location(0) vec4<f32> {
    let kleur = textureSample(bron, bron_sampler, uv);
    let dim = vec2<i32>(textureDimensions(diepte));
    let px = vec2<i32>(positie.xy);
    let d = textureLoad(diepte, px, 0);
    // niets getekend (achtergrond)
    if (d <= 0.0) {
        return kleur;
    }
    let maat = vec2<f32>(dim);
    let max_px = dim - vec2<i32>(1);
    let inv_maat = 1.0 / maat;
    let schaal_xy = vec2<f32>(2.0 * s.tan_x, -2.0 * s.tan_y) * inv_maat;
    let verschuif_xy = vec2<f32>(s.tan_x * (inv_maat.x - 1.0), s.tan_y * (1.0 - inv_maat.y));
    let p = plek_van_diepte(px, d, schaal_xy, verschuif_xy);

    // de normaal uit de buren, aan de kant die het minst verspringt (randen van voorwerpen)
    let l = plek(px - vec2<i32>(1, 0), max_px, schaal_xy, verschuif_xy);
    let r = plek(px + vec2<i32>(1, 0), max_px, schaal_xy, verschuif_xy);
    let o = plek(px + vec2<i32>(0, 1), max_px, schaal_xy, verschuif_xy);
    let b = plek(px - vec2<i32>(0, 1), max_px, schaal_xy, verschuif_xy);
    let dx = select(p - l, r - p, abs(r.z - p.z) < abs(p.z - l.z));
    let dy = select(p - b, o - p, abs(o.z - p.z) < abs(p.z - b.z));
    var n = normalize(cross(dx, dy));
    if (dot(n, -p) < 0.0) {
        n = -n;
    }

    // de straal in pixels: zoveel meter op deze afstand
    let afstand = -p.z;
    let straal_px = clamp(s.straal / (afstand * s.tan_y) * maat.y * 0.5, 3.0, 90.0);

    // licht op de vloer: alleen wat naar boven kijkt en op de vloer ligt
    let boven = smoothstep(0.55, 0.9, dot(n, s.omhoog.xyz));
    var licht = vec3<f32>(0.0);
    if (boven > 0.0) {
        licht = s.kring_a_licht.rgb * kring(p, s.kring_a) + s.kring_b_licht.rgb * kring(p, s.kring_b);
        if (s.blok_licht.w > 0.0) {
            licht += s.blok_licht.rgb * bloklicht(p);
        }
        licht *= boven * op_de_vloer(p);
    }
    // de lichtstrook ook op de stootborden: die kijken opzij, naar de camera
    var eigen = vec3<f32>(0.0);
    if (s.strook_van.w > 0.0) {
        let st = strook(p) * op_de_treden(p);
        licht += s.strook_licht.rgb * st * max(boven, STOOTBORD);
        if (boven < 1.0) {
            eigen = s.strook_licht.rgb * st * (1.0 - boven) * STOOTBORD_EIGEN;
        }
    }
    // de voorgrond donkerder (de Persoonskaart): het bureau vooraan trekt dan niet het oog
    let voor = s.voorgrond_donker * (1.0 - smoothstep(0.6, 0.92, -p.z / max(s.voorgrond, 1e-3)));
    let verlicht = kleur.rgb * (1.0 + licht) * (1.0 - voor) + eigen;
    if (s.sterkte <= 0.0) {
        return vec4<f32>(verlicht, kleur.a);
    }

    let inv_straal = 1.0 / s.straal;
    var spiraal = SPIRAAL;
    var dicht = 0.0;
    for (var i = 0; i < AANTAL; i++) {
        let verschuiving = spiraal[i] * straal_px;
        let q = plek(px + vec2<i32>(round(verschuiving)), max_px, schaal_xy, verschuif_xy);
        let v = q - p;
        let lengte = length(v);
        // alleen wat dichtbij is dekt af; verder weg loopt het zacht uit
        let bereik = 1.0 - smoothstep(0.5, 1.0, lengte * inv_straal);
        // hoe ver het punt boven het vlak uitsteekt, als hoek: een vlak dekt zichzelf niet af
        dicht += max(dot(v, n) / max(lengte, 1e-4) - 0.15, 0.0) * bereik;
    }
    let ao = clamp(1.0 - dicht * (1.5 / f32(AANTAL)), 0.0, 1.0);
    let factor = mix(1.0, ao, s.sterkte);
    return vec4<f32>(verlicht * factor, kleur.a);
}

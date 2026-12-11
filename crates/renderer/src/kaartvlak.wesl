// Het vlak van een gemeente op de Kaart (zie kaartvlak.rs): onverlicht, zodat de partijkleur
// precies in beeld komt. Een overgang van kleur loopt als front vanuit het midden van de
// Provincie naar buiten, met een dun lichtrandje dat verdwijnt als hij klaar is. Zonder front
// (straal 0) gaat het hele vlak tegelijk over. Geen ruis: stil beeld blijft stil, ook na
// compressie.

import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_bindings::mesh;

struct Vlakgegevens {
    // de kleur waar de overgang begint en eindigt (lineair); a is ongebruikt
    van: vec4<f32>,
    naar: vec4<f32>,
    // het midden van het front (x, z in km), zijn straal (0: alles tegelijk) en de voortgang
    front: vec4<f32>,
    // helderheid (bovenvlak 1, wand minder), lichtrandje, ongebruikt, ongebruikt
    extra: vec4<f32>,
}

@if(BINDLESS) {
struct Vlakindex {
    vlak: u32,
}
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<storage> vlakindex: array<Vlakindex>;
@group(constants::MATERIAL_BIND_GROUP) @binding(10) var<storage> vlakken: array<Vlakgegevens>;
}
@else {
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> enkel_vlak: Vlakgegevens;
}

fn gegevens(in: VertexOutput) -> Vlakgegevens {
@if(BINDLESS)
    let slot = mesh[in.instance_index].material_and_lightmap_bind_group_slot & 0xffffu;
@if(BINDLESS)
    return vlakken[vlakindex[slot].vlak];
@else
    return enkel_vlak;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let vlak = gegevens(in);
    let p = in.world_position.xz;
    let voortgang = clamp(vlak.front.w, 0.0, 1.0);
    let straal = vlak.front.z;
    var t = voortgang;
    var rand = 0.0;
    if (straal > 0.0 && voortgang < 1.0) {
        let d = distance(p, vlak.front.xy);
        let zacht = max(straal * 0.15, 1.0);
        let bereik = voortgang * (straal + zacht);
        t = 1.0 - smoothstep(bereik - zacht, bereik, d);
        rand = exp(-abs(d - (bereik - zacht * 0.5)) / (zacht * 0.4)) * sin(3.14159265 * voortgang);
    }
    // lineair mengen: in Oklab zakt de kleurkracht halverwege even diep (docs/kaart-herontwerp.md),
    // en met het front staat een Provincie toch nooit helemaal in een tussenkleur
    let kleur = mix(vlak.van.rgb, vlak.naar.rgb, t) + vec3<f32>(rand * vlak.extra.y);
    var licht = 1.0;
    if (vlak.extra.x < 1.0) {
        // een wand: wat lichter waar hij naar het licht (zuidwest, boven de camera) kijkt
        let n = normalize(in.world_normal);
        licht = vlak.extra.x * (0.7 + 0.6 * max(dot(n, normalize(vec3<f32>(-0.6, 0.0, 0.8))), 0.0));
    }
    return vec4<f32>(max(kleur * licht, vec3<f32>(0.0)), 1.0);
}

// Het glas ligt in beeldruimte, het studiolicht volgt de vloer onder de camera.
import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::view;

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> zee_fase: vec4<f32>;

fn glas(x: f32, breedte: f32) -> f32 {
    return smoothstep(-0.002, 0.002, x) * (1.0 - smoothstep(0.0, breedte, x));
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let uv = in.position.xy / view.viewport.zw;
    let t = zee_fase.w;
    let blauw = vec3<f32>(0.008, 0.025, 0.18);
    let cyaan = vec3<f32>(0.032, 0.17, 0.28);
    let x = uv.x + 0.34 * uv.y;
    let a = x - 0.49 - 0.065 * sin(t);
    let b = x - 1.02 - 0.08 * cos(t);
    let c = uv.x - 0.33 * uv.y - 0.49 + 0.055 * sin(t + 1.2);
    let licht = 0.5 + 0.5 * cos(5.0 * x + 0.8 * cos(t));
    let gloed = blauw * (0.25 + 0.44 * licht + 0.52 * glas(c, 0.36));
    let lagen = cyaan * (0.30 * glas(a, 0.21) + 0.46 * glas(b, 0.25) + 0.14 * glas(-c, 0.29));
    let rand = min(in.uv, vec2<f32>(1.0) - in.uv);
    let masker = smoothstep(0.0, 0.09, min(rand.x, rand.y)) * smoothstep(0.28, 0.84, uv.x + 0.56 * (1.0 - uv.y));
    let zee = zee_fase.rgb;
    let kleur = zee * in.color.rgb + masker * (gloed + lagen) * (1.0 - max(zee.r, max(zee.g, zee.b)));
    return vec4<f32>(kleur, 1.0);
}

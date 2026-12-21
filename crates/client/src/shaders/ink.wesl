// Flat poster shading: a base color, one hard shadow tone and a bright top tone.
// Vertex color alpha picks the surface: 1 = lit, 0.85 = indoors, 0.5 = sea, 0 = glowing.
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings as view_bindings,
    shadows::fetch_directional_shadow,
};

@if(GHOST)
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> solid: vec4<f32>;

// Other players: thins the surface into a screen of dots, like a halftone print.
@if(GHOST)
fn is_gap(pixel: vec2<f32>) -> bool {
    let p = vec2<f32>(pixel.x + pixel.y, pixel.x - pixel.y) * 0.7854;
    let dots = 0.5 + 0.25 * (cos(p.x) + cos(p.y));
    return dots >= solid.x * 1.02;
}

fn hash(p: vec2<f32>) -> f32 {
    let q = fract(p * vec2<f32>(0.1031, 0.1030));
    let d = dot(q, q.yx + 33.33);
    return fract((q.x + d) * (q.y + d) * 17.17);
}

@fragment
fn fragment(in: VertexOutput) -> FragmentOutput {
@if(GHOST) {
    if is_gap(in.position.xy) {
        discard;
    }
}
    let world = in.world_position;
    let to_eye = view_bindings::view.world_position.xyz - world.xyz;
    let distance = length(to_eye);
@if(VERTEX_COLORS)
    let paint = in.color;
@else
    let paint = vec4<f32>(1.0, 0.0, 1.0, 1.0);
    var color = paint.rgb;

    if paint.a > 0.75 {
        let normal = normalize(in.world_normal);
        let view = view_bindings::view.view_from_world;
        let view_z = dot(vec4<f32>(view[0].z, view[1].z, view[2].z, view[3].z), world);
        let sun = view_bindings::lights.directional_lights[0].direction_to_light;
        let facing = dot(normal, sun);
        let shadow = fetch_directional_shadow(0u, world, normal, view_z, in.position.xy);
        // Inside a car there is light everywhere.
        let indoors = paint.a < 0.95;
        let open = select(shadow, 1.0, indoors);
        let lit = smoothstep(0.4, 0.6, open) * smoothstep(0.02, 0.06, facing);
        let bright = mix(0.86, 1.04, step(0.55, facing));
        let dark = paint.rgb * vec3<f32>(0.40, 0.33, 0.60) + vec3<f32>(0.012, 0.006, 0.035);
        let shade = mix(dark, paint.rgb * 0.8, select(0.0, 0.5, indoors));
        color = mix(shade, paint.rgb * bright, lit);
    } else if paint.a > 0.25 {
        // Long flat glints that drift slowly.
        let t = view_bindings::globals.time;
        let row = floor(world.x * 0.35);
        let along = world.z * 0.035 + hash(vec2<f32>(row, 3.0)) * 40.0 + t * 0.25;
        let glint = step(0.80, hash(vec2<f32>(row, floor(along))));
        let taper = step(abs(fract(along) - 0.5) * 2.0, 0.85);
        color = mix(color, vec3<f32>(1.0, 0.62, 0.34), glint * taper * 0.55);
    }

    // Distance fades into the horizon color in soft steps.
    let haze = 1.0 - exp(-pow(distance / 900.0, 1.6));
    let stepped = mix(haze, floor(haze * 9.0) / 9.0, 0.5);
    let glow_keep = select(1.0, 0.35, paint.a < 0.25);
    color = mix(color, vec3<f32>(1.0, 0.60, 0.33), stepped * glow_keep);

    var out: FragmentOutput;
    out.color = vec4<f32>(color, 1.0);
    return out;
}

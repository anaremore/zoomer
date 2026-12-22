// Leaves the gaps out of the depth buffer and shadows too.
import bevy_pbr::prepass::io as prepass_io;
import bevy_pbr::prepass::bindings::previous_view_uniforms;
import bevy_pbr::render::mesh_view_bindings::view;

// The same as in `ink.wesl`.
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> solid: vec4<f32>;

/// Thins the surface into a screen of dots, like a halftone print.
fn is_gap(pixel: vec2<f32>) -> bool {
    let p = vec2<f32>(pixel.x + pixel.y, pixel.x - pixel.y) * 0.7854;
    let dots = 0.5 + 0.25 * (cos(p.x) + cos(p.y));
    return dots >= solid.x * 1.02;
}

@if(PREPASS_FRAGMENT)
@fragment
fn fragment(in: prepass_io::VertexOutput) -> prepass_io::FragmentOutput {
    if is_gap(in.position.xy) {
        discard;
    }
    var out: prepass_io::FragmentOutput;
@if(NORMAL_PREPASS)
    out.normal = vec4(in.world_normal * 0.5 + vec3(0.5), 1.0);
@if(MOTION_VECTOR_PREPASS) {
    let now = view.unjittered_clip_from_world * in.world_position;
    let before = previous_view_uniforms.unjittered_clip_from_world * in.previous_world_position;
    out.motion_vector = (now.xy / now.w - before.xy / before.w) * vec2(0.5, -0.5);
}
    return out;
}
@else
@fragment
fn fragment(in: prepass_io::VertexOutput) {
    if is_gap(in.position.xy) {
        discard;
    }
}

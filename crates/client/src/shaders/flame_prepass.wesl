// The same as in `flame.wesl` for the depth of things.
import bevy_pbr::prepass::io as prepass_io;
import bevy_pbr::prepass::bindings::previous_view_uniforms;
import bevy_pbr::render::{mesh_functions, mesh_view_bindings::view, view_transformations::position_world_to_clip};
import zoomer::shaders::fire::{burning, is_gap, laid};

@vertex
fn vertex(in: prepass_io::Vertex) -> prepass_io::VertexOutput {
    var out: prepass_io::VertexOutput;
@if(VERTEX_UVS_A) {
    let place = mesh_functions::get_world_from_local(in.instance_index);
    let at = burning(in.position, in.uv, place, mesh_functions::get_tag(in.instance_index));
    out.world_position = laid(place, at);
    out.uv = in.uv;
@if(MOTION_VECTOR_PREPASS)
    // Only the way of the car blurs it, or the tips would be gone.
    out.previous_world_position = laid(mesh_functions::get_previous_world_from_local(in.instance_index), at);
}
    out.position = position_world_to_clip(out.world_position.xyz);
@if(UNCLIPPED_DEPTH_ORTHO_EMULATION) {
    out.unclipped_depth = out.position.z;
    out.position.z = min(out.position.z, 1.0);
}
@if(NORMAL_PREPASS_OR_DEFERRED_PREPASS)
    out.world_normal = vec3<f32>(0.0, 1.0, 0.0);
@if(VERTEX_COLORS)
    out.color = in.color;
@if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = in.instance_index;
    return out;
}

@if(PREPASS_FRAGMENT)
@fragment
fn fragment(in: prepass_io::VertexOutput) -> prepass_io::FragmentOutput {
    if is_gap(in.position.xy, mesh_functions::get_tag(in.instance_index)) {
        discard;
    }
    // The rim of light has no depth and doesn't move anything.
@if(VERTEX_COLORS) {
    if in.color.a < 0.9 {
        discard;
    }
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
    if is_gap(in.position.xy, mesh_functions::get_tag(in.instance_index)) {
        discard;
    }
    // The rim of light has no depth and doesn't move anything.
@if(VERTEX_COLORS) {
    if in.color.a < 0.9 {
        discard;
    }
}
}

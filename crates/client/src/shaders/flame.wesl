// The fire of whoever boosts. The mesh is a straight one, and this bends it, lets it wave and lets go of the pipe.
// What each flame does now is in the tag and the size of its instance, see `flame::Pose`.
import bevy_pbr::render::{
    forward_io::{Vertex, VertexOutput},
    mesh_functions,
    mesh_view_bindings::view,
    view_transformations::position_world_to_clip,
};
import zoomer::shaders::fire::{burning, is_gap, laid};
import zoomer::shaders::look::{look, haze_color};

@vertex
fn vertex(in: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let place = mesh_functions::get_world_from_local(in.instance_index);
@if(VERTEX_UVS_A) {
    out.world_position = laid(place, burning(in.position, in.uv, place, mesh_functions::get_tag(in.instance_index)));
    out.uv = in.uv;
}
    out.position = position_world_to_clip(out.world_position.xyz);
@if(VERTEX_COLORS)
    out.color = in.color;
@if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = in.instance_index;
    return out;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    if is_gap(in.position.xy, mesh_functions::get_tag(in.instance_index)) {
        discard;
    }
    // It glows, so all it has of `ink.wesl` is the haze.
    let from_eye = in.world_position.xyz - view.world_position.xyz;
    let haze = 1.0 - exp(-pow(length(from_eye) / look.haze.a, 1.6));
    let stepped = mix(haze, floor(haze * 9.0) / 9.0, 0.5);
@if(VERTEX_COLORS)
    return vec4<f32>(mix(in.color.rgb, haze_color(from_eye), stepped * look.haze_sun.a), in.color.a);
@else
    return vec4<f32>(1.0, 0.0, 1.0, 1.0);
}

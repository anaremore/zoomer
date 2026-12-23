// The same as `crowd_ink.wesl` for the depth of things and for shadows.
import bevy_pbr::prepass::io::{Vertex, VertexOutput};
import bevy_pbr::render::view_transformations::position_world_to_clip;
import bevy_render::globals::Globals;
import zoomer::shaders::crowd::placed;

@group(0) @binding(1) var<uniform> globals: Globals;

@vertex
fn vertex(in: Vertex) -> VertexOutput {
    var out: VertexOutput;
@if(VERTEX_UVS_A) {
    out.world_position = vec4<f32>(placed(in.position, vec3<f32>(0.0, 1.0, 0.0), in.uv, globals.time).at, 1.0);
    out.uv = in.uv;
}
    out.position = position_world_to_clip(out.world_position.xyz);
@if(UNCLIPPED_DEPTH_ORTHO_EMULATION) {
    out.unclipped_depth = out.position.z;
    out.position.z = min(out.position.z, 1.0);
}
@if(VERTEX_COLORS)
    out.color = in.color;
@if(MOTION_VECTOR_PREPASS)
    // Only the camera blurs them.
    out.previous_world_position = out.world_position;
@if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = in.instance_index;
    return out;
}

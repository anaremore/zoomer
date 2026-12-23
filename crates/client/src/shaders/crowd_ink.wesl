// Puts a crowd in its place. The rest is as in `ink.wesl`.
import bevy_pbr::render::{
    forward_io::{Vertex, VertexOutput},
    mesh_view_bindings::globals,
    view_transformations::position_world_to_clip,
};
import zoomer::shaders::crowd::placed;

@vertex
fn vertex(in: Vertex) -> VertexOutput {
    var out: VertexOutput;
@if(VERTEX_UVS_A && VERTEX_NORMALS) {
    let it = placed(in.position, in.normal, in.uv, globals.time);
    out.world_position = vec4<f32>(it.at, 1.0);
    out.world_normal = it.normal;
    out.uv = in.uv;
}
    out.position = position_world_to_clip(out.world_position.xyz);
@if(VERTEX_COLORS)
    out.color = in.color;
@if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = in.instance_index;
    return out;
}

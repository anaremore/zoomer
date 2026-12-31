// Puts a crowd in its place. The rest is as in `ink.wesl`.
import bevy_pbr::render::{
    forward_io::{Vertex, VertexOutput},
    view_transformations::position_world_to_clip,
};
import zoomer::shaders::crowd_joints::{faces, joint_of};

@vertex
fn vertex(in: Vertex) -> VertexOutput {
    var out: VertexOutput;
@if(VERTEX_UVS_A && VERTEX_NORMALS) {
    let joint = joint_of(in.uv);
    out.world_position = vec4<f32>(vec4<f32>(in.position, 1.0) * joint, 1.0);
    out.world_normal = faces(joint, in.normal);
    out.uv = in.uv;
}
    out.position = position_world_to_clip(out.world_position.xyz);
@if(VERTEX_COLORS)
    out.color = in.color;
@if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = in.instance_index;
    return out;
}

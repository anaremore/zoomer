// What the camera behind the car sees, on the glass of a mirror.
import bevy_pbr::render::forward_io::{VertexOutput, FragmentOutput};

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var behind: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var behind_sampler: sampler;

@fragment
fn fragment(in: VertexOutput) -> FragmentOutput {
    let color = textureSample(behind, behind_sampler, in.uv).rgb;
    var out: FragmentOutput;
    // A touch cooler and darker than the world itself.
    out.color = vec4<f32>(color * vec3<f32>(0.90, 0.92, 0.98), 1.0);
    return out;
}

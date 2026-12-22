// Rain in the air and the spray that wheels throw up. Both are flat pieces of paper that
// turn towards the camera. They are placed here, so that thousands cost next to nothing.
// See `rain.rs` for how the meshes are made.
import bevy_pbr::render::{
    forward_io::{Vertex, VertexOutput, FragmentOutput},
    mesh_functions,
    mesh_view_bindings as view_bindings,
    view_transformations::position_world_to_clip,
};
import zoomer::shaders::look::haze_color;

struct Air {
    /// How the drops move past the camera, in m/s, and the time in the world in seconds.
    fall: vec4<f32>,
    /// The share of the drops there is, how close to the camera they come, and how strong
    /// the spray is.
    much: vec4<f32>,
}
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> air: Air;

// The space around the camera that is full of rain, and how fast it comes down.
const BOX: vec3<f32> = vec3<f32>(34.0, 15.0, 34.0);
const DOWN: vec3<f32> = vec3<f32>(1.4, -12.0, 0.8);

@vertex
fn vertex(in: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let eye = view_bindings::view.world_position.xyz;
    let view = view_bindings::view.world_from_view;
    let time = air.fall.w;
    var world = vec3<f32>(0.0);
    var alpha = 0.0;
    if in.normal.y < 0.5 {
        // Drops stay where they are in the world and only fall. Whoever drives on finds new
        // ones ahead in place of those left behind.
        let ahead = -normalize(view[2].xz + vec2<f32>(0.0001, 0.0));
        let middle = eye + vec3<f32>(ahead.x, 0.0, ahead.y) * BOX.z * 0.42;
        world = middle + (fract(in.position + (DOWN * time - middle) / BOX) - 0.5) * BOX;
        let far = distance(world, eye);
        let long = air.fall.xyz * 0.030;
        let streak = long * min(1.0, 0.8 / max(length(long), 0.01));
        let side = normalize(cross(streak, world - eye) + vec3<f32>(0.0001, 0.0, 0.0));
        // Never thinner than a line on the screen.
        world += streak * (in.uv.y - 0.5) + side * in.uv.x * max(0.004, far * 0.0009);
        alpha = 0.42 * step(in.normal.x, air.much.x)
            * smoothstep(air.much.y, air.much.y + 2.5, far) * (1.0 - smoothstep(15.0, 27.0, far));
    } else {
        // A puff leaves the wheel, grows, and is gone at the end of the plume.
        let place = mesh_functions::get_world_from_local(in.instance_index);
        let age = fract(in.normal.x + time * 2.6);
        let high = length(place[1].xyz);
        let size = high * in.normal.z * mix(0.22, 0.62, age);
        let up = mix(0.12, 0.62, age * (0.5 + 0.5 * in.position.y));
        let across = in.position.x * (1.0 + 0.35 * age * in.position.z);
        world = (place * vec4<f32>(across, up, age, 1.0)).xyz;
        world += (view[0].xyz * in.uv.x + view[1].xyz * (in.uv.y * 2.0 - 1.0)) * size;
        let fast = smoothstep(0.8, 2.6, length(place[2].xyz));
        alpha = 0.34 * air.much.z * fast * (1.0 - age) * smoothstep(2.5, 6.0, distance(world, eye));
    }
    out.world_position = vec4<f32>(world, 1.0);
    out.world_normal = vec3<f32>(in.normal.y, alpha, 0.0);
    out.uv = in.uv;
    out.position = position_world_to_clip(world);
    return out;
}

@fragment
fn fragment(in: VertexOutput) -> FragmentOutput {
    let from_eye = in.world_position.xyz - view_bindings::view.world_position.xyz;
    let edge = length(vec2<f32>(in.uv.x, in.uv.y * 2.0 - 1.0));
    let is_spray = in.world_normal.x > 0.5;
    let shape = select(1.0, 1.0 - smoothstep(0.86, 1.0, edge), is_spray);
    // The color of the sky, a little brighter.
    let color = mix(haze_color(normalize(from_eye)), vec3<f32>(0.86, 0.90, 0.98), select(0.30, 0.22, is_spray));
    var out: FragmentOutput;
    out.color = vec4<f32>(color, in.world_normal.y * shape);
    return out;
}

// Drawn smoke, glints and sparks: flat pieces of paper that turn towards the camera. See
// `epic/puffs.rs`. A corner has the middle of its piece as its position, then what it is, its age
// from 0 to 1 and a number to tell it from others as its normal, and its own way out as uv.
import bevy_pbr::render::{
    forward_io::{Vertex, VertexOutput, FragmentOutput},
    mesh_view_bindings as view_bindings,
    view_transformations::position_world_to_clip,
};
import zoomer::shaders::look::{look, haze_color};

@vertex
fn vertex(in: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let view = view_bindings::view.world_from_view;
    let turn = vec2<f32>(cos(in.normal.z), sin(in.normal.z));
    let to = vec2<f32>(in.uv.x * turn.x - in.uv.y * turn.y, in.uv.x * turn.y + in.uv.y * turn.x);
    let world = in.position + view[0].xyz * to.x + view[1].xyz * to.y;
    out.world_position = vec4<f32>(world, 1.0);
    out.world_normal = in.normal;
    out.uv = sign(in.uv);
    out.color = in.color;
    out.position = position_world_to_clip(world);
    return out;
}

// How far inside a cloud of five balls this is.
fn cloud(p: vec2<f32>, seed: f32) -> f32 {
    var most = 0.50 - length(p);
    for (var i = 0; i < 5; i++) {
        let a = f32(i) * 1.2566 + seed;
        let r = 0.27 + 0.13 * fract(sin(seed * 7.1 + f32(i) * 3.7) * 43.7);
        most = max(most, r - length(p - vec2<f32>(cos(a), sin(a)) * 0.50));
    }
    return most;
}

fn dots(pixel: vec2<f32>, amount: f32) -> f32 {
    let size = max(view_bindings::view.viewport.w / 210.0, 3.2);
    let p = mat2x2<f32>(0.7071, 0.7071, -0.7071, 0.7071) * pixel / size;
    let r = sqrt(clamp(amount, 0.0, 1.0)) * 0.74;
    return 1.0 - smoothstep(r - 0.12, r + 0.12, length(fract(p) - 0.5));
}

@fragment
fn fragment(in: VertexOutput) -> FragmentOutput {
    let kind = in.world_normal.x;
    let age = in.world_normal.y;
    let seed = in.world_normal.z;
    let from_eye = in.world_position.xyz - view_bindings::view.world_position.xyz;
    let far = length(from_eye);
    var color = in.color.rgb;
    var solid = in.color.a;
    if kind < 0.5 {
        // Smoke. The piece is turned, and the light on it isn't.
        let view = view_bindings::view.world_from_view;
        let sun = view_bindings::lights.directional_lights[0].direction_to_light;
        let seen = vec2<f32>(dot(sun, view[0].xyz), dot(sun, view[1].xyz) + 0.5);
        let turn = vec2<f32>(cos(seed), sin(seed));
        let light = normalize(vec2<f32>(seen.x * turn.x + seen.y * turn.y, seen.y * turn.x - seen.x * turn.y));
        let deep = cloud(in.uv, seed);
        if deep < 0.0 {
            discard;
        }
        let lit = smoothstep(0.0, 0.03, cloud(in.uv + light * 0.30, seed) - 0.02);
        let shade = color * mix(look.shade.rgb, vec3<f32>(0.62, 0.55, 0.72), 0.5) + look.deep.rgb;
        color = mix(shade, color * look.light.rgb, lit);
        // A line around it, only a darker tone of its own.
        color = mix(color * 0.52, color, smoothstep(0.035, 0.055, deep));
        // It opens in printed holes, from the edge inwards, and is gone.
        let hole = smoothstep(0.25, 1.0, age) * 1.25 - deep * 0.9;
        solid *= 1.0 - dots(in.position.xy, hole);
    } else if kind < 1.5 {
        // A glint with four points.
        let a = abs(in.uv);
        let d = pow(a.x + 0.0001, 0.5) + pow(a.y + 0.0001, 0.5);
        solid *= 1.0 - smoothstep(0.92, 1.0, d);
        color = mix(vec3<f32>(1.0, 0.98, 0.90), color, smoothstep(0.35, 0.75, d));
    } else {
        // A flake of fire: a hot middle and a colored edge.
        let d = abs(in.uv.x) * 1.15 + abs(in.uv.y);
        solid *= 1.0 - smoothstep(0.94, 1.0, d);
        color = mix(vec3<f32>(1.0, 0.93, 0.70), color, smoothstep(0.40, 0.48, d + age * 0.45));
    }
    if solid < 0.01 {
        discard;
    }
    let haze = 1.0 - exp(-pow(far / look.haze.a, 1.6));
    var out: FragmentOutput;
    out.color = vec4<f32>(mix(color, haze_color(from_eye), haze), solid);
    return out;
}

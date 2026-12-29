// Drawn smoke, glints and sparks. See `epic/puffs.rs`, and `paper.wesl` for their shapes.
import bevy_pbr::render::mesh_view_bindings as view_bindings;
import zoomer::shaders::look::{look, haze_color};
import zoomer::shaders::paper::{Paper, age_of, cloud, gleam, is_paper, kind_of, unfold};

@vertex
fn vertex(
    @location(0) position: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) what: vec2<f32>,
    @location(5) color: vec4<f32>,
) -> Paper {
    return unfold(position, uv, what, color);
}

@fragment
fn fragment(in: Paper) -> @location(0) vec4<f32> {
    if !is_paper(in) {
        discard;
    }
    let kind = kind_of(in);
    let seed = in.what.y;
    let from_eye = in.world - view_bindings::view.world_position.xyz;
    var color = in.color.rgb;
    if kind < 0.5 {
        // The piece is turned, and the light on it isn't.
        let view = view_bindings::view.world_from_view;
        let sun = view_bindings::lights.directional_lights[0].direction_to_light;
        let seen = vec2<f32>(dot(sun, view[0].xyz), dot(sun, view[1].xyz) + 0.5);
        let turn = vec2<f32>(cos(seed), sin(seed));
        let light = normalize(vec2<f32>(seen.x * turn.x + seen.y * turn.y, seen.y * turn.x - seen.x * turn.y));
        let deep = cloud(in.uv, seed);
        let lit = smoothstep(0.0, 0.03, cloud(in.uv + light * 0.30, seed) - 0.02);
        let shade = color * mix(look.shade.rgb, vec3<f32>(0.62, 0.55, 0.72), 0.5) + look.deep.rgb;
        color = mix(shade, color * look.light.rgb, lit);
        // A line around it, only a darker tone of its own.
        color = mix(color * 0.52, color, smoothstep(0.035, 0.055, deep));
    } else if kind < 1.5 {
        let d = pow(abs(in.uv.x) + 0.0001, 0.5) + pow(abs(in.uv.y) + 0.0001, 0.5);
        color = mix(vec3<f32>(1.0, 0.98, 0.90), color, smoothstep(0.35, 0.75, d));
    } else if kind > 2.5 {
        // Three flat tones, from cream in the middle to its own at the tips.
        let d = gleam(in.uv);
        color = mix(vec3<f32>(1.0, 0.80, 0.27), color, smoothstep(0.80, 0.82, d));
        color = mix(vec3<f32>(1.0, 0.98, 0.88), color, smoothstep(0.62, 0.64, d));
    } else {
        // A flake of fire: a hot middle and a colored edge.
        let d = abs(in.uv.x) * 1.15 + abs(in.uv.y);
        color = mix(vec3<f32>(1.0, 0.93, 0.70), color, smoothstep(0.40, 0.48, d + age_of(in) * 0.45));
    }
    let haze = 1.0 - exp(-pow(length(from_eye) / look.haze.a, 1.6));
    return vec4<f32>(mix(color, haze_color(from_eye), haze), 1.0);
}

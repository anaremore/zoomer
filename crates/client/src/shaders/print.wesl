// Final pass over the whole picture: speed lines, edge darkening, paper grain.
import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;

@group(0) @binding(0) var screen_texture: texture_2d<f32>;
@group(0) @binding(1) var texture_sampler: sampler;

struct Print {
    /// x = speed 0..1, y = time, z = white flash 0..1, w = effect strength
    settings: vec4<f32>,
    /// The ball: x across, y and z from and to down the screen, w how wide, all but x in heights
    ball: vec4<f32>,
    /// How black and white everything else is, 0..1
    gray: f32,
}
@group(0) @binding(2) var<uniform> print: Print;

fn hash(p: vec2<f32>) -> f32 {
    var q = fract(vec3<f32>(p.x, p.y, p.x) * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let size = vec2<f32>(textureDimensions(screen_texture));
    var color = textureSample(screen_texture, texture_sampler, in.uv).rgb;
    // The warm ink sits a hair off from the cool one, a little more towards the edges.
    let slip = (0.45 + 1.1 * length(in.uv - 0.5)) * size.y / 900.0 / size;
    color.r = textureSample(screen_texture, texture_sampler, in.uv + slip * vec2<f32>(1.0, 0.5)).r;
    color.b = textureSample(screen_texture, texture_sampler, in.uv - slip * vec2<f32>(1.0, 0.5)).b;
    if print.gray > 0.0 {
        let near = vec2<f32>((in.uv.x - print.ball.x) * size.x / size.y, in.uv.y - clamp(in.uv.y, print.ball.y, print.ball.z));
        let around = 1.0 - smoothstep(0.85, 1.15, length(near) / max(print.ball.w, 0.0001));
        // Only what is pink: red with some blue and hardly any green.
        let pink = smoothstep(0.08, 0.2, (min(color.r, color.b) - color.g) / max(color.r, 0.001));
        let light = dot(color, vec3<f32>(0.2126, 0.7152, 0.0722));
        color = mix(color, vec3<f32>(light), print.gray * (1.0 - around * pink));
    }
    let speed = print.settings.x * print.settings.w;

    // Streaks away from the vanishing point, only near the edges. Each runs outwards and fades
    // within 0.4 s, at its own time. That goes evenly into the 100 s after which the time starts over.
    let p = (in.uv - vec2<f32>(0.5, 0.44)) * vec2<f32>(size.x / size.y, 1.0);
    let r = length(p);
    if r > 0.5 && speed > 0.0 {
        let angle = atan2(p.y, p.x) * 34.0;
        let ray = floor(angle);
        let turns = print.settings.y / 0.4 + hash(vec2<f32>(ray, 3.0));
        let pick = hash(vec2<f32>(ray, floor(turns) % 250.0));
        let shown = (pick - 1.0 + 0.46 * speed) * 100.0;
        if shown > 0.0 {
            let age = fract(turns);
            let start = (0.50 + 0.25 * fract(pick * 173.0)) * (1.0 + 0.5 * age);
            let thickness = min(clamp((r - start) * 1.8, 0.0, 0.2), (start + 0.45 - r) * 1.2);
            let soft = 34.0 / (r * size.y);
            let line = min(shown, 1.0)
                * clamp(2.0 * thickness / soft, 0.0, 1.0)
                * clamp((thickness - abs(fract(angle) - 0.5)) / soft + 0.5, 0.0, 1.0)
                * min(age * 6.0, 1.0)
                * (1.0 - smoothstep(0.5, 1.0, age));
            color = mix(color, vec3<f32>(1.0, 0.93, 0.82), line * 0.75);
        }
    }

    let edge = length((in.uv - 0.5) * vec2<f32>(1.0, 0.9));
    color *= mix(vec3<f32>(1.0), vec3<f32>(0.74, 0.64, 0.78), smoothstep(0.42, 0.80, edge));
    // Paper: soft fibers that stay put, under the fine grain.
    let fiber = hash(floor(in.position.xy * vec2<f32>(0.16, 0.55))) + hash(floor(in.position.xy * vec2<f32>(0.5, 0.13)));
    color *= 0.985 + 0.015 * fiber;
    let grain = hash(floor(in.position.xy / 1.5) + floor(print.settings.y * 10.0));
    color *= 0.972 + 0.056 * grain;
    color = mix(color, vec3<f32>(1.0, 0.95, 0.85), print.settings.z * 0.35);
    return vec4<f32>(color, 1.0);
}

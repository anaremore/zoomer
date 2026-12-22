// Flat poster shading: a base color, one hard shadow tone and a bright top tone, with
// ink lines around things and printed dots in the shade.
// Vertex color alpha picks the surface: 1 = lit, 0.85 = indoors, 0.5 = sea, 0 = glowing,
// 2 = car paint, 3 = glass, 4 = leaves. See `art::Surface`.
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings as view_bindings,
    shadows::fetch_directional_shadow,
};
import bevy_pbr::prepass::utils::prepass_depth;

// Where the painted sun stands, see `sky.wesl`.
const SUN: vec3<f32> = vec3<f32>(-0.1969, 0.1346, -0.9711);
const INK: vec3<f32> = vec3<f32>(0.020, 0.011, 0.045);

@if(GHOST)
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> solid: vec4<f32>;

// Other players: thins the surface into a screen of dots, like a halftone print.
@if(GHOST)
fn is_gap(pixel: vec2<f32>) -> bool {
    let p = vec2<f32>(pixel.x + pixel.y, pixel.x - pixel.y) * 0.7854;
    let dots = 0.5 + 0.25 * (cos(p.x) + cos(p.y));
    return dots >= solid.x * 1.02;
}

fn hash(p: vec2<f32>) -> f32 {
    let q = fract(p * vec2<f32>(0.1031, 0.1030));
    let d = dot(q, q.yx + 33.33);
    return fract((q.x + d) * (q.y + d) * 17.17);
}

// Printed dots on a slanted grid: how much of this pixel is covered, for an area that
// should be `amount` dark.
fn dots(pixel: vec2<f32>, amount: f32) -> f32 {
    let size = max(view_bindings::view.viewport.w / 210.0, 3.2);
    let p = mat2x2<f32>(0.7071, 0.7071, -0.7071, 0.7071) * pixel / size;
    let d = length(fract(p) - 0.5);
    let r = sqrt(clamp(amount, 0.0, 1.0)) * 0.74;
    return 1.0 - smoothstep(r - 0.12, r + 0.12, d);
}

// How strongly this pixel lies on the near side of an edge, 0..1. A flat surface has
// evenly changing depth, so only real edges and creases show up.
fn edge(at: vec4<f32>, distance: f32) -> f32 {
@if(DEPTH_PREPASS) {
    let size = view_bindings::view.viewport.zw;
    // Thick up close, thin far away.
    let width = size.y / 900.0 * mix(0.9, 2.1, clamp(9.0 / distance, 0.0, 1.0));
    let here = prepass_depth(at, 0u);
    var most = 0.0;
    let steps = array<vec2<f32>, 4>(
        vec2<f32>(1.0, 0.0), vec2<f32>(0.0, 1.0), vec2<f32>(0.7, 0.7), vec2<f32>(0.7, -0.7),
    );
    for (var i = 0; i < 4; i++) {
        let step = vec4<f32>(steps[i] * width, 0.0, 0.0);
        if any(at.xy + step.xy >= size) || any(at.xy - abs(step.xy) < vec2<f32>(0.0)) {
            continue;
        }
        let around = prepass_depth(at + step, 0u) + prepass_depth(at - step, 0u);
        most = max(most, (2.0 * here - around) / max(here, 1e-7));
    }
    return smoothstep(0.045, 0.11, most);
}
@else {
    return 0.0;
}
}

// Distant things take the color of the sky behind them: gold near the sun, dusty rose
// away from it. `sky.wesl` ends in the same colors at the horizon.
fn haze_color(dir: vec3<f32>) -> vec3<f32> {
    let near_sun = dot(normalize(dir.xz), normalize(SUN.xz));
    return mix(vec3<f32>(0.86, 0.47, 0.36), vec3<f32>(1.0, 0.63, 0.34), smoothstep(0.2, 0.95, near_sun));
}

@fragment
fn fragment(in: VertexOutput) -> FragmentOutput {
@if(GHOST) {
    if is_gap(in.position.xy) {
        discard;
    }
}
    let world = in.world_position;
    let to_eye = view_bindings::view.world_position.xyz - world.xyz;
    let distance = length(to_eye);
    let eye = to_eye / distance;
@if(VERTEX_COLORS)
    let paint = in.color;
@else
    let paint = vec4<f32>(1.0, 0.0, 1.0, 1.0);
    var color = paint.rgb;
    let normal = normalize(in.world_normal);

    if paint.a > 0.75 {
        let view = view_bindings::view.view_from_world;
        let view_z = dot(vec4<f32>(view[0].z, view[1].z, view[2].z, view[3].z), world);
        let sun = view_bindings::lights.directional_lights[0].direction_to_light;
        let facing = dot(normal, sun);
        let is_paint = paint.a > 1.5 && paint.a < 2.5;
        let is_glass = paint.a > 2.5 && paint.a < 3.5;
        let is_leaves = paint.a > 3.5;
        // Inside a car there is light everywhere.
        let indoors = paint.a < 0.95;
        // Whatever faces away from the sun is dark without asking the shadow map. Only
        // paint also uses the answer for its highlight.
        var open = 1.0;
        if !indoors && (facing > 0.02 || is_paint) {
            let shadow = fetch_directional_shadow(0u, world, normal, view_z, in.position.xy);
            open = smoothstep(0.4, 0.6, shadow);
        }
        let lit = open * smoothstep(0.02, 0.06, facing);
        let bright = mix(0.86, 1.04, step(0.55, facing));
        let dark = paint.rgb * vec3<f32>(0.40, 0.33, 0.60) + vec3<f32>(0.012, 0.006, 0.035);
        var shade = mix(dark, paint.rgb * 0.8, select(0.0, 0.5, indoors));
        // Light bounces off the ground and the sky into the shade.
        shade += paint.rgb * select(0.0, 0.07, normal.y > 0.5) * vec3<f32>(1.0, 0.55, 0.9);
        var light = paint.rgb * bright;
        if is_leaves {
            shade = paint.rgb * vec3<f32>(0.36, 0.42, 0.62) + vec3<f32>(0.008, 0.010, 0.030);
            light = paint.rgb * mix(0.92, 1.28, step(0.62, facing));
            // The sun shines through the rim of every crown.
            let through = smoothstep(0.45, 0.75, dot(normal, SUN)) * smoothstep(0.75, 0.35, dot(normal, eye));
            shade = mix(shade, vec3<f32>(0.62, 0.42, 0.10), through * 0.8);
        }
        // Where round things turn away from the light, dots carry it into the shade.
        let near = 1.0 - smoothstep(60.0, 160.0, distance);
        let turn = smoothstep(0.42, 0.04, facing) * 0.50;
        let printed = near > 0.0 && !indoors;
        if printed {
            light = mix(light, shade, dots(in.position.xy, turn) * near * 0.55);
        }
        color = mix(shade, light, lit);
        // Shadows on the ground are printed too, one tone over the other.
        if printed {
            let speck = dots(in.position.xy, 0.16) * (1.0 - lit) * near;
            color = mix(color, mix(shade, paint.rgb, 0.22), speck * 0.55);
        }

        if is_paint || is_glass {
            // The sky in the paintwork: a bright band above a hard horizon.
            let bounce = reflect(-eye, normal);
            let up = bounce.y;
            let glancing = pow(1.0 - max(dot(normal, eye), 0.0), 3.0);
            let sky = mix(haze_color(bounce), vec3<f32>(0.62, 0.23, 0.32), smoothstep(0.18, 0.62, up));
            if is_paint {
                let band = smoothstep(0.03, 0.05, up) * (1.0 - smoothstep(0.42, 0.44, up));
                color = mix(color, sky, band * (0.10 + 0.55 * glancing));
                // One crisp highlight where the lamp of the sun would be.
                let shine = max(dot(bounce, sun), 0.0);
                color = mix(color, vec3<f32>(1.0, 0.93, 0.78), smoothstep(0.955, 0.965, shine) * open * 0.85);
            } else {
                let stripe = step(0.62, fract((world.x + world.z) * 0.22 + world.y * 0.55));
                let gleam = smoothstep(0.02, 0.05, up) * (0.30 + 0.5 * glancing);
                color = mix(paint.rgb * 0.75, sky, gleam * mix(0.55, 1.0, stripe));
            }
        }
        // A rim of low sun around everything that stands before it.
        if !indoors {
            let rim = smoothstep(0.62, 0.74, 1.0 - max(dot(normal, eye), 0.0))
                * smoothstep(0.30, 0.45, dot(normal, SUN)) * smoothstep(0.1, 0.6, dot(-eye, SUN));
            let up_close = 1.0 - smoothstep(70.0, 200.0, distance);
            color = mix(color, vec3<f32>(1.0, 0.78, 0.45), rim * up_close * select(0.35, 0.85, is_paint || is_glass) * step(normal.y, 0.97));
        }
    } else if paint.a > 0.25 {
        let t = view_bindings::globals.time;
        let dir = -eye;
        // Darker close by, more sky in it further out.
        color = mix(paint.rgb * vec3<f32>(0.62, 0.72, 0.92), paint.rgb * vec3<f32>(1.35, 1.25, 1.15), smoothstep(20.0, 420.0, distance));
        // Swell: long flat waves in two tones.
        let across = world.z * 0.42 + sin(world.x * 0.045 + t * 0.35) * 1.3;
        let row = floor(across);
        let along = world.x * 0.060 + hash(vec2<f32>(row, 3.0)) * 40.0 + t * (0.10 + 0.12 * hash(vec2<f32>(row, 8.0)));
        let wave = hash(vec2<f32>(row, floor(along)));
        // Each stroke is a lens, thin at both ends, so it holds up from close by.
        let reach = abs(fract(along) - 0.5) * 2.0 / (0.35 + 0.65 * hash(vec2<f32>(floor(along), row)));
        let thick = abs(fract(across) - 0.5) * 2.0;
        let taper = step(thick, (1.0 - reach * reach) * 0.92);
        let fade = 1.0 - smoothstep(250.0, 700.0, distance);
        color = mix(color, color * vec3<f32>(0.62, 0.68, 0.82), step(0.66, wave) * taper * fade);
        color = mix(color, vec3<f32>(0.72, 0.42, 0.36), step(wave, 0.10) * taper * 0.55);
        // The road of light under the sun.
        let off = abs(atan2(dir.x, -dir.z) + 0.2);
        let glitter = 1.0 - smoothstep(0.015, 0.20 + 14.0 / distance, off);
        color = mix(color, vec3<f32>(1.0, 0.80, 0.50), step(1.0 - glitter * 0.8, hash(vec2<f32>(floor(along * 2.0), row))) * taper);
    }

    // Distance fades into the horizon color in soft steps.
    let haze = 1.0 - exp(-pow(distance / 900.0, 1.6));
    let stepped = mix(haze, floor(haze * 9.0) / 9.0, 0.5);
    let glow_keep = select(1.0, 0.35, paint.a < 0.25);
    color = mix(color, haze_color(-eye), stepped * glow_keep);

    // Ink around things. It gets lighter with distance and never touches what glows.
    if paint.a > 0.75 && distance < 420.0 {
        let line = edge(in.position, distance) * (1.0 - smoothstep(40.0, 420.0, distance)) * 0.86;
        color = mix(color, mix(INK, paint.rgb * 0.16, 0.45), line);
    }

    var out: FragmentOutput;
    out.color = vec4<f32>(color, 1.0);
    return out;
}

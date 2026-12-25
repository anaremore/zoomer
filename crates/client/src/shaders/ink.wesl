// Flat poster shading: a base color, one hard shadow tone and a bright top tone, with
// ink lines around things and printed dots in the shade.
// Vertex color alpha picks the surface: 1 = lit, 0.85 = indoors, 0.5 = sea, 0 = glowing,
// 2 = car paint, 3 = glass, 4 = leaves, 5 = wet ground, 6 to 9 = paint that moves, 10 = a
// piece of mirror, 11 = felt, 12 = your own ball,
// 13 = a dimple in it, 14 to 15 = painted as the lamps of a room show it. See `art::Surface`.
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_functions,
    mesh_view_bindings as view_bindings,
    shadows::fetch_directional_shadow,
};
import bevy_pbr::prepass::utils::prepass_depth;
import zoomer::shaders::living::{Living, dots, from_balls, headlights, living, mirror};
import zoomer::shaders::look::{look, haze_color};
import zoomer::shaders::ground::drawn;
import zoomer::shaders::leaves::bunches;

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

// How strongly this pixel lies on the near side of an edge, 0..1. A flat surface has
// evenly changing depth, so only real edges and creases show up.
fn edge(at: vec4<f32>, distance: f32) -> f32 {
@if(DEPTH_PREPASS) {
    let size = view_bindings::view.viewport.zw;
    // Thick up close, thin far away.
    let width = size.y / 900.0 * mix(0.9, 2.1, clamp(9.0 / distance, 0.0, 1.0));
    let here = prepass_depth(at, 0u);
    var most = 0.0;
    // Every edge crosses one of the two, and each more costs as much again.
    let steps = array<vec2<f32>, 2>(vec2<f32>(1.0, 0.0), vec2<f32>(0.0, 1.0));
    for (var i = 0; i < 2; i++) {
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

// The lamps around a piece of wet ground, see `art::Lamps`: x, y, z and half width, then color and how far
// its light falls on the ground.
@if(!GHOST)
struct Lamps {
    count: vec4<f32>,
    list: array<vec4<f32>, 48>,
}
@if(!GHOST)
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var<storage, read> all_lamps: array<Lamps>;

// Light on wet ground: a pool under each lamp with a hard edge, and its reflection, a
// streak that reaches for whoever looks at it, broken up by ripples.
@if(!GHOST)
fn wet_ground(mine: u32, base: vec3<f32>, world: vec3<f32>, eye: vec3<f32>, pixel: vec2<f32>) -> vec3<f32> {
    var color = base;
    let from_eye = world.xz - eye.xz;
    let away = length(from_eye);
    let up = max(eye.y - world.y, 0.0);
    // The sky in it, more so at a glance.
    let glance = 1.0 - up / max(length(world - eye), 0.01);
    color = mix(color, look.wet.rgb, look.wet.a * smoothstep(0.80, 1.0, glance));
    // Ripples are bands across the view that get longer further out.
    let band = floor(log2(max(away, 1.0)) * 13.0);
    let ripple = hash(vec2<f32>(band, 5.0)) - 0.5;
    let gap = hash(vec2<f32>(band, 9.0));
    for (var i = 0u; i < u32(all_lamps[mine].count.x); i++) {
        let place = all_lamps[mine].list[i * 2u];
        let tint = all_lamps[mine].list[i * 2u + 1u];
        let from_lamp = distance(world, place.xyz);
        if tint.a > 0.0 {
            let d = length(world.xz - place.xz) / tint.a;
            if d < 1.0 && abs(place.y - world.y) < 14.0 {
                let pool = 0.10 + 0.13 * step(d, 0.72) + 0.15 * step(d, 0.42) + 0.10 * dots(pixel, 1.0 - d);
                color += (base * 2.2 + 0.03) * tint.rgb * pool;
            }
        }
        if look.wet.a <= 0.0 {
            continue;
        }
        let to_lamp = place.xz - eye.xz;
        let far = length(to_lamp);
        let height = place.y - world.y;
        if height < 0.3 || far < 1.0 || far > 230.0 {
            continue;
        }
        let way = to_lamp / far;
        let along = dot(from_eye, way);
        // Where a mirror would show it. Rough water smears it along the view.
        let mirror = far * up / (up + height);
        let stretch = along / max(mirror, 0.1);
        if along < 0.5 || along > far || stretch < 0.45 {
            continue;
        }
        let across = from_eye.x * way.y - from_eye.y * way.x + ripple * (0.25 + along * 0.012);
        let wide = (place.w * along / far + 0.05) * (0.75 + 0.5 * gap);
        let tail = 1.0 - smoothstep(1.0, 3.4, stretch);
        let head = smoothstep(0.45, 0.80, stretch);
        let on = step(abs(across), wide) * step(0.92 - 0.95 * head * tail, gap);
        color = mix(color, tint.rgb, on * 1.13 * look.wet.a * (1.0 - smoothstep(120.0, 230.0, far)));
    }
    return color;
}

// Warm pools under the lamps on felt, with a hard edge like those on wet ground. By day there are none.
@if(!GHOST)
fn lamplight(mine: u32, base: vec3<f32>, world: vec3<f32>, pixel: vec2<f32>) -> vec3<f32> {
    let dark = smoothstep(0.02, 0.35, look.light.a);
    var sum = vec3<f32>(0.0);
    if dark <= 0.0 {
        return sum;
    }
    for (var i = 0u; i < u32(all_lamps[mine].count.x); i++) {
        let place = all_lamps[mine].list[i * 2u];
        let tint = all_lamps[mine].list[i * 2u + 1u];
        let d = length(world.xz - place.xz) / max(tint.a, 0.01);
        if d < 1.0 {
            sum = max(sum, tint.rgb * (0.22 + 0.20 * step(d, 0.70) + 0.22 * step(d, 0.38) + 0.12 * dots(pixel, 1.0 - d)));
        }
    }
    return (base * 1.5 + 0.015) * sum * dark;
}

// The color of felt: mown in checks, with a line for every half meter of height and arrows that
// slide the way a ball would roll.
fn felt(base: vec3<f32>, world: vec3<f32>, normal: vec3<f32>, distance: f32) -> vec3<f32> {
    let mown = floor(world.xz / 3.0);
    let check = abs(fract((mown.x + mown.y) * 0.5) * 2.0);
    var color = base * mix(0.95, 1.045, check);
    let fine = 1.0 - smoothstep(6.0, 22.0, distance);
    color *= 1.0 + (hash(floor(world.xz * vec2<f32>(28.0, 11.0))) - 0.5) * 0.11 * fine;
    let fall = normal.xz / max(normal.y, 0.2);
    let steep = length(fall);
    if steep < 0.012 {
        return color;
    }
    let mark = mix(color * 1.25 + 0.05, vec3<f32>(1.0, 0.95, 0.80), 0.35);
    // Thin close by and far away.
    let height = world.y * 2.0;
    let width = max(fwidth(height) * 1.4, steep * 0.10);
    let line = 1.0 - smoothstep(width * 0.6, width, abs(fract(height) - 0.5));
    let near = 1.0 - smoothstep(60.0, 150.0, distance);
    color = mix(color, mark, line * 0.36 * near * step(width, 0.45));
    // Each has a place of its own on the ground, so they go round a hill without a seam.
    let way = fall / steep;
    let cell = floor(world.xz / 3.4);
    let offset = world.xz - (cell + 0.5) * 3.4;
    // Faster where it is steeper, but in steps: where the slope begins, stripes would pile up over time.
    let pace = 0.22 + floor(min(steep, 0.7) * 4.0 + 0.5) / 4.0 * 1.1;
    let beat = fract(view_bindings::globals.time * pace + hash(cell));
    let along = dot(offset, way) - (beat - 0.5) * 1.5;
    let across = dot(offset, vec2<f32>(-way.y, way.x));
    let tip = along + abs(across) * 0.9;
    let soft = max(fwidth(tip), 0.02);
    let arrow = smoothstep(-0.02 - soft, -0.02, tip) * (1.0 - smoothstep(0.36, 0.36 + soft, tip)) * step(abs(across), 0.68);
    let clear = (1.0 - smoothstep(0.4, 1.2, soft)) * smoothstep(0.0, 0.25, beat) * (1.0 - smoothstep(0.75, 1.0, beat));
    return mix(color, mark, arrow * smoothstep(0.012, 0.07, steep) * 0.7 * near * clear);
}

// Your own ball. It has the three tones and the printed dots of everything else, but in a light of
// its own that comes from above, from the sun and a little from the eye: it must never be dark.
fn ball(base: vec3<f32>, normal: vec3<f32>, eye: vec3<f32>, pixel: vec2<f32>, distance: f32, gloss: f32) -> vec3<f32> {
    let sun = view_bindings::lights.directional_lights[0].direction_to_light;
    let lamp = normalize(sun + vec3<f32>(0.0, 0.9, 0.0) + eye * 0.6);
    let facing = dot(normal, lamp);
    let near = 1.0 - smoothstep(60.0, 160.0, distance);
    let shade = base * vec3<f32>(0.62, 0.50, 0.70) + vec3<f32>(0.020, 0.0, 0.035);
    var color = mix(shade, base, smoothstep(0.10, 0.14, facing));
    color = mix(color, shade, dots(pixel, smoothstep(0.50, 0.12, facing) * 0.50) * near * 0.60);
    // The sunny side, and one crisp highlight.
    color = mix(color, base * 1.06 + vec3<f32>(0.10, 0.07, 0.04), step(0.80, facing) * 0.55);
    let shine = dot(reflect(-eye, normal), lamp);
    return mix(color, vec3<f32>(1.0, 0.93, 0.82), smoothstep(0.955, 0.965, shine) * 0.80 * gloss);
}

// One tone laid over the other where more light than `start` falls, with printed dots in between.
fn tone(much: f32, start: f32, pixel: vec2<f32>) -> f32 {
    let share = clamp((much - start) / 0.10 + 0.5, 0.0, 1.0);
    return select(dots(pixel, share), share, share <= 0.0 || share >= 1.0);
}

// Things in a room without sun: dark, in the light of its lamps, and right under them.
fn lamplit(base: vec3<f32>, much: f32, pixel: vec2<f32>) -> vec3<f32> {
    let dark = base * vec3<f32>(0.33, 0.26, 0.38) + vec3<f32>(0.007, 0.003, 0.014);
    let warm = base * vec3<f32>(0.66, 0.52, 0.48) + vec3<f32>(0.004, 0.002, 0.004);
    let color = mix(dark, warm, tone(much, 0.32, pixel));
    return mix(color, base * vec3<f32>(1.20, 1.02, 0.80), tone(much, 0.64, pixel)) * (0.94 + 0.12 * much);
}

// What a thing knows about itself. The low 8 bits: how much of a vehicle has turned to gold,
// 0..64, see `epic::midas`, and 128 while it brakes, see `brakes`. The rest: which lamps are around, see `art::lit_by`.
fn tag_of(instance: u32) -> u32 {
    return mesh_functions::get_tag(instance);
}

@fragment
fn fragment(in: VertexOutput) -> FragmentOutput {
    // Which way this looks in the space that the paint of a car that moves is in.
@if(VERTEX_COLORS)
    let way = normalize(cross(dpdx(in.color.rgb), dpdy(in.color.rgb)) + vec3<f32>(0.0, 1e-12, 0.0));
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
    var paint = in.color;
@else
    var paint = vec4<f32>(1.0, 0.0, 1.0, 1.0);
    let normal = normalize(in.world_normal);

    var alive = Living(paint.rgb, vec3<f32>(0.0), 0.0);
@if(VERTEX_COLORS) {
    if paint.a > 5.5 && paint.a < 9.5 {
        alive = living(paint.a, paint.rgb, way, normal, eye, distance);
        paint = vec4<f32>(alive.base, 2.0);
    } else if paint.a > 9.5 && paint.a < 10.5 {
        paint = vec4<f32>(mirror(paint.rgb, normal, eye), 0.0);
    }
}
    let is_lamplit = paint.a > 13.5;
    if is_lamplit {
        paint = vec4<f32>(lamplit(paint.rgb, paint.a - 14.0, in.position.xy), 0.0);
    }
    let is_ball = paint.a > 11.5;
    if is_ball {
        paint = vec4<f32>(ball(paint.rgb, normal, eye, in.position.xy, distance, step(paint.a, 12.5)), 0.0);
    }
    let is_felt = paint.a > 10.5;
    if is_felt {
        paint = vec4<f32>(felt(paint.rgb, world.xyz, normal, distance), 1.0);
    }
    let tag = tag_of(in.instance_index);
    let gold = tag & 127u;
    if gold > 0u {
        // It spreads in dots, like everything that is printed.
        if dots(in.position.xy, f32(gold) / 48.0) > 0.5 {
            let place = mesh_functions::get_world_from_local(in.instance_index);
            let out = world.xyz - place[3].xyz;
            let turn = mat3x3<f32>(place[0].xyz, place[1].xyz, place[2].xyz);
            let made = living(9.0, out * turn, normal * turn, normal, eye, distance);
            // What was dark stays a little darker, or there would be no windows left.
            let was = 0.55 + 0.45 * smoothstep(0.02, 0.25, dot(paint.rgb, vec3<f32>(0.21, 0.72, 0.07)));
            alive = Living(made.base * was, made.glow * was, made.share);
            paint = vec4<f32>(alive.base, 2.0);
        }
    }
    // What is painted on wet ground has the same number, but is brighter.
    if abs(paint.a - 1.04) < 0.02 || (abs(paint.a - 5.0) < 0.1 && dot(paint.rgb, vec3<f32>(0.21, 0.72, 0.07)) < 0.30) {
        paint = vec4<f32>(drawn(paint.rgb, world.xyz, normal, eye, distance), paint.a);
    }
    var color = paint.rgb;
    // Tail lamps, known by their red: see `scene::TAIL`. By day they are off until somebody brakes.
    if paint.a < 0.05 && !is_lamplit && paint.r > 0.80 && paint.r < 0.94 && paint.g < 0.03 && paint.b < 0.04 {
        let night = clamp(look.light.a * 2.5, 0.0, 1.0);
        let off = paint.rgb * mix(0.62, 0.86, night);
        color = select(off, vec3<f32>(1.0, 0.085, 0.055), (tag & 128u) > 0u);
    }

    if look.rain.x > 0.0 && normal.y > 0.7 && (paint.a > 4.5 || abs(paint.a - 1.0) < 0.05) {
        // Everything that the rain falls on is darker, asphalt more than the lines on it.
        let bright = dot(paint.rgb, vec3<f32>(0.21, 0.72, 0.07));
        paint = vec4<f32>(paint.rgb * mix(1.0, mix(0.52, 0.90, smoothstep(0.08, 0.55, bright)), look.rain.x), paint.a);
    }

    if look.rain.z > 0.0 && normal.y > 0.7 && (paint.a > 4.5 || abs(paint.a - 1.0) < 0.05) {
        // Ice in patches, with thin frost between them. What is painted on the road shows through.
        let p = world.xz * 0.21;
        let patches = sin(p.x * 1.3 + 2.1 * sin(p.y * 0.61)) + sin(p.y * 0.83 + 1.7 * sin(p.x * 0.9 + 1.3));
        let bright = dot(paint.rgb, vec3<f32>(0.21, 0.72, 0.07));
        let share = mix(0.34, 0.86, smoothstep(-0.25, 0.15, patches)) * (1.0 - 0.7 * smoothstep(0.25, 0.6, bright));
        paint = vec4<f32>(mix(paint.rgb, vec3<f32>(0.40, 0.55, 0.70), share * look.rain.z), paint.a);
    }

    if paint.a > 0.75 {
        let view = view_bindings::view.view_from_world;
        let view_z = dot(vec4<f32>(view[0].z, view[1].z, view[2].z, view[3].z), world);
        let sun = view_bindings::lights.directional_lights[0].direction_to_light;
        var facing = dot(normal, sun);
        let is_paint = paint.a > 1.5 && paint.a < 2.5;
        let is_glass = paint.a > 2.5 && paint.a < 3.5;
        let is_leaves = paint.a > 3.5 && paint.a < 4.5;
        if is_leaves {
            facing += bunches(world.xyz, distance);
        }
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
        let dark = paint.rgb * look.shade.rgb + look.deep.rgb;
        var shade = mix(dark, paint.rgb * 0.8, select(0.0, 0.5, indoors));
        // Light bounces off the ground and the sky into the shade.
        shade += paint.rgb * select(0.0, 0.07, normal.y > 0.5) * look.bounce.rgb;
        var light = paint.rgb * bright * look.light.rgb;
        if is_leaves {
            shade = paint.rgb * look.leaf_shade.rgb + look.leaf_deep.rgb;
            light = paint.rgb * mix(0.92, 1.28, step(0.62, facing)) * look.light.rgb;
            // The sun shines through the rim of every crown.
            let through = smoothstep(0.45, 0.75, dot(normal, look.sun.xyz)) * smoothstep(0.75, 0.35, dot(normal, eye));
            shade = mix(shade, look.leaf_glow.rgb, through * look.leaf_glow.a);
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
            let sky = mix(haze_color(bounce), look.gloss.rgb, smoothstep(0.18, 0.62, up));
            if is_paint {
                let band = smoothstep(0.03, 0.05, up) * (1.0 - smoothstep(0.42, 0.44, up));
                color = mix(color, sky, band * (0.10 + 0.55 * glancing) * (1.0 - alive.share));
                // One crisp highlight where the lamp of the sun would be.
                let shine = max(dot(bounce, sun), 0.0);
                color = mix(color, look.shine.rgb, smoothstep(0.955, 0.965, shine) * open * 0.85);
            } else {
                let stripe = step(0.62, fract((world.x + world.z) * 0.22 + world.y * 0.55));
                let gleam = smoothstep(0.02, 0.05, up) * (0.30 + 0.5 * glancing);
                color = mix(paint.rgb * 0.75, sky, gleam * mix(0.55, 1.0, stripe));
            }
        }
        // A rim of low sun around everything that stands before it.
        if !indoors {
            let rim = smoothstep(0.62, 0.74, 1.0 - max(dot(normal, eye), 0.0))
                * smoothstep(0.30, 0.45, dot(normal, look.sun.xyz)) * smoothstep(0.1, 0.6, dot(-eye, look.sun.xyz));
            let up_close = 1.0 - smoothstep(70.0, 200.0, distance);
            color = mix(color, look.rim.rgb, rim * look.rim.a * up_close * select(0.35, 0.85, is_paint || is_glass) * step(normal.y, 0.97));
        }
@if(!GHOST) {
        if is_felt {
            color += lamplight(tag >> 8u, paint.rgb, world.xyz, in.position.xy);
        } else if paint.a > 4.5 {
            color = wet_ground(tag >> 8u, color, world.xyz, view_bindings::view.world_position.xyz, in.position.xy);
        }
}
        color = mix(color, alive.glow, alive.share);
        color += from_balls(paint.rgb, world.xyz, normal, in.position.xy, view_z);
        if look.rain.y > 0.0 && distance < 34.0 && normal.y > 0.95 && (paint.a > 4.5 || abs(paint.a - 1.0) < 0.05) {
            // A drop lands: a ring that opens and is gone.
            let cell = world.xz * 1.35;
            let beat = view_bindings::globals.time * 2.2 + hash(floor(cell)) * 7.0;
            let spot = 0.3 + 0.4 * vec2<f32>(hash(floor(cell) + floor(beat)), hash(floor(cell) + floor(beat) + 19.0));
            let age = fract(beat);
            let off = abs(length(fract(cell) - spot) - age * 0.26);
            let ring = (1.0 - smoothstep(0.018, 0.045, off)) * (1.0 - age) * (1.0 - smoothstep(12.0, 34.0, distance));
            color = mix(color, haze_color(-eye), ring * 0.20 * look.rain.y);
        }
        if look.light.a > 0.0 && !indoors {
            color += (paint.rgb + 0.02) * vec3<f32>(5.2, 4.4, 2.8) * look.light.a * headlights(world.xyz);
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
        color = mix(color, look.foam.rgb, step(wave, 0.10) * taper * 0.55);
        // The road of light under the sun.
        let off = abs(atan2(dir.x, -dir.z) - look.disc.x);
        let glitter = 1.0 - smoothstep(0.015, 0.20 + 14.0 / distance, off);
        color = mix(color, look.glitter.rgb, step(1.0 - glitter * look.glitter.a, hash(vec2<f32>(floor(along * 2.0), row))) * taper);
    }

    // Distance fades into the horizon color in soft steps.
    let haze = 1.0 - exp(-pow(distance / look.haze.a, 1.6));
    let stepped = mix(haze, floor(haze * 9.0) / 9.0, 0.5);
    let glow_keep = select(1.0, look.haze_sun.a, paint.a < 0.25);
    color = mix(color, haze_color(-eye), stepped * glow_keep);

    // Ink around things. It gets lighter with distance and out in fog, and never touches what glows.
    if (paint.a > 0.75 || is_ball || is_lamplit) && distance < 420.0 {
        let clear = 1.0 - 0.65 * smoothstep(0.15, 0.90, stepped);
        let line = edge(in.position, distance) * (1.0 - smoothstep(40.0, 420.0, distance)) * 0.86 * clear;
        color = mix(color, mix(INK, paint.rgb * 0.16, 0.45), line);
    }

    var out: FragmentOutput;
    out.color = vec4<f32>(color, 1.0);
    return out;
}

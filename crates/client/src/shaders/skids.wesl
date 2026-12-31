// What tires leave on the ground. It is drawn as flat, crisp print like everything else, and only makes
// what is under it darker or brighter: see `skids.rs`, where the blending and the numbers of the skins are.
import bevy_pbr::render::{
    mesh_functions,
    mesh_view_bindings as view_bindings,
    view_transformations::position_world_to_clip,
};

// How many pieces there ever were (0 as long as none has to go), how many there can be, and the time, which
// stands still while nothing is wet.
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> now: vec4<f32>;

struct Corner {
    @builtin(instance_index) instance_index: u32,
    @location(0) place: vec3<f32>,
    @location(1) shape: vec3<f32>,
    @location(2) on: vec2<f32>,
    @location(3) kind: vec2<f32>,
    @location(4) way: vec4<f32>,
}

struct Mark {
    @builtin(position) position: vec4<f32>,
    @location(0) world: vec3<f32>,
    /// How much, how askew, half the width.
    @location(1) shape: vec3<f32>,
    @location(2) on: vec2<f32>,
    /// Which way is across.
    @location(3) way: vec2<f32>,
    @location(4) @interpolate(flat) skin: u32,
    /// Seconds since it was made.
    @location(5) age: f32,
    /// Of which shoe it is a print, from 1, and less than 0 for a left one. 0 for tires.
    @location(6) @interpolate(flat) shoe: f32,
}

@vertex
fn vertex(in: Corner) -> Mark {
    var out: Mark;
    let world = (mesh_functions::get_world_from_local(in.instance_index) * vec4<f32>(in.place, 1.0)).xyz;
    out.world = world;
    out.position = position_world_to_clip(world);
    // A little closer to the eye than the ground, which is cut into flat pieces and not quite where it should be.
    out.position.z *= 1.004;
    // The oldest thin out, so that nobody sees them go.
    let left = 1.0 - smoothstep(now.y * 0.78, now.y * 0.985, now.x - in.way.z);
    out.shape = vec3<f32>(in.shape.x * left, in.shape.yz);
    out.on = in.on;
    out.way = in.way.xy;
    out.skin = u32(in.kind.x + 0.5);
    out.age = now.z - in.kind.y;
    out.shoe = in.way.w;
    return out;
}

fn hash(p: vec2<f32>) -> f32 {
    let q = fract(p * vec2<f32>(0.1031, 0.1030));
    let d = dot(q, q.yx + 33.33);
    return fract((q.x + d) * (q.y + d) * 17.17);
}

/// How far a point is from an ellipse, less than 0 inside. Close enough for something round.
fn oval(p: vec2<f32>, middle: vec2<f32>, half: vec2<f32>) -> f32 {
    return (length((p - middle) / half) - 1.0) * min(half.x, half.y);
}

/// How far a point is from a line with round ends.
fn line(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let t = clamp(dot(p - a, b - a) / dot(b - a, b - a), 0.0, 1.0);
    return length(p - mix(a, b, t));
}

/// The sole of a right shoe, in centimeters from its middle, toes up: how far it is to its edge, and
/// how deep the tread is there, 0..1.
fn sole(shoe: i32, p: vec2<f32>) -> vec2<f32> {
    let ball = oval(p, vec2<f32>(0.0, 5.6), vec2<f32>(5.3, 8.6));
    let heel = oval(p, vec2<f32>(0.4, -9.3), vec2<f32>(4.2, 5.0));
    let arch = line(p, vec2<f32>(0.9, -8.0), vec2<f32>(0.9, 3.0)) - 3.3;
    let whole = min(min(ball, heel), arch);
    switch shoe {
        // Golf shoes: a smooth sole with spikes.
        case 1: {
            let cell = (fract((p + vec2<f32>(1.2, 0.0)) / vec2<f32>(3.2, 3.6)) - 0.5) * vec2<f32>(3.2, 3.6);
            return vec2<f32>(whole, mix(0.45, 1.0, step(length(cell), 0.85)));
        }
        // Sandals: one flat piece without an arch.
        case 2: {
            let flat = min(oval(p, vec2<f32>(0.2, 5.0), vec2<f32>(5.2, 9.2)), oval(p, vec2<f32>(0.2, -6.0), vec2<f32>(4.5, 8.2)));
            return vec2<f32>(flat, mix(0.6, 0.9, step(0.5, fract(p.y / 1.7))));
        }
        // Trainers and running shoes: zigzags.
        case 3, 7: {
            let zigzag = fract((p.y + abs(fract(p.x / 3.6) - 0.5) * 3.6) / 2.6);
            return vec2<f32>(whole, mix(0.35, 1.0, step(0.42, zigzag)));
        }
        // Boots: heavy bars, and a heel of its own.
        case 4, 8: {
            let front = max(ball - 0.5, -(p.y + 2.4));
            let back = max(heel - 0.6, p.y + 5.4);
            let bars = select(step(0.36, fract(p.y / 3.1)), 1.0, abs(p.x) < 1.0);
            return vec2<f32>(min(front, back), mix(0.3, 1.0, bars));
        }
        // Flippers: a fan with ribs.
        case 5: {
            let far = clamp((p.y + 25.0) / 50.0, 0.0, 1.0);
            let wide = mix(4.0, 11.5, smoothstep(0.1, 0.9, far));
            let fan = max(abs(p.x) - wide, abs(p.y) - 24.5 + abs(sin(p.x * 0.42)) * 1.6);
            let rib = abs(fract(p.x / wide * 1.5 + 0.5) - 0.5) * wide / 1.5;
            return vec2<f32>(fan, mix(0.45, 1.0, step(rib, 0.8)));
        }
        // Slippers: soft all over.
        default: {
            return vec2<f32>(oval(p, vec2<f32>(0.0, 0.0), vec2<f32>(7.0, 14.5)), 0.6);
        }
    }
}

/// A footprint. `u` is across, -1 to 1, and `v` along, from the heel to the toes.
fn print(in: Mark) -> vec4<f32> {
    let size = vec2<f32>(in.shape.z, in.shape.y * 0.5) * 100.0;
    let p = vec2<f32>(in.on.x * sign(in.shoe), in.on.y * 2.0 - 1.0) * size;
    let pixel = max(max(fwidth(p.x), fwidth(p.y)), 0.02);
    let fine = 1.0 - smoothstep(0.6, 1.6, pixel);
    let it = sole(i32(abs(in.shoe) + 0.5), p);
    let inside = smoothstep(pixel * 0.6, -pixel * 0.6, it.x);
    let tread = mix(0.75, it.y, fine);
    if in.skin == 11u {
        // It dries from the edge.
        let left = (1.0 - smoothstep(3.0, 13.0, in.age)) * in.shape.x;
        let shrinks = smoothstep(pixel, -pixel, it.x + (1.0 - left) * 2.0);
        return vec4<f32>(mix(vec3<f32>(1.0), vec3<f32>(0.62, 0.65, 0.74), tread), shrinks * smoothstep(0.0, 0.35, left));
    }
    if in.skin == 1u {
        let stays = 1.0 - smoothstep(0.4, 2.6, in.age);
        return vec4<f32>(vec3<f32>(1.22, 1.25, 1.30), inside * tread * stays);
    }
    var trough = vec3<f32>(0.72, 0.60, 0.54);
    var rim = vec3<f32>(1.12, 1.11, 1.08);
    var clear = 1.0;
    if in.skin == 6u {
        trough = vec3<f32>(0.54, 0.68, 0.88);
        rim = vec3<f32>(1.16, 1.13, 1.09);
    } else if in.skin == 7u {
        trough = vec3<f32>(0.76, 0.68, 0.62);
        clear = 0.6;
    } else if in.skin == 3u {
        clear = 0.6;
    }
    // The edge on the side of the sun throws its shadow in, and the other one is lit.
    let sun = view_bindings::lights.directional_lights[0].direction_to_light;
    let across = in.way;
    let ahead = vec2<f32>(across.y, -across.x);
    let to_sun = normalize(vec2<f32>(dot(across, sun.xz) * sign(in.shoe), dot(ahead, sun.xz)) + 0.0001);
    let shaded = 1.0 - smoothstep(-pixel, pixel, sole(i32(abs(in.shoe) + 0.5), p + to_sun * 1.3).x * -1.0);
    var tone = mix(vec3<f32>(1.0), trough, tread);
    tone *= mix(1.0, 0.80, shaded * fine);
    let heap = smoothstep(1.5 + pixel, 1.5 - pixel, it.x) * (1.0 - inside) * fine;
    tone = mix(rim, tone, inside);
    return vec4<f32>(tone, max(inside, heap * 0.8) * clear);
}

fn far(world: vec3<f32>) -> f32 {
    return 1.0 - smoothstep(70.0, 210.0, length(view_bindings::view.world_position.xyz - world));
}

@fragment
fn fragment(in: Mark) -> @location(0) vec4<f32> {
    if in.shoe != 0.0 {
        let foot = print(in);
        let cover = foot.a * clamp(in.shape.x * 4.0, 0.0, 1.0) * far(in.world);
        return vec4<f32>(mix(vec3<f32>(1.0), foot.rgb, clamp(cover, 0.0, 1.0)) * 0.5, 1.0);
    }
    let u = in.on.x;
    let away = abs(u);
    let along = in.on.y;
    let much = clamp(in.shape.x, 0.0, 1.0);
    let askew = in.shape.y;
    // How much of the mark, and how many meters of it, go into one pixel.
    let soft = max(fwidth(u), 0.001);
    let long = max(fwidth(along), 0.001);
    let fine = 1.0 - smoothstep(0.20, 0.65, soft);
    let close = fine * (1.0 - smoothstep(0.06, 0.22, long));
    let side = select(0.0, 31.0, u > 0.0);
    // The side of the sun, for ruts: the edge there throws its shadow into them.
    let sun = view_bindings::lights.directional_lights[0].direction_to_light;
    let sunny = u * sign(dot(in.way, sun.xz) + 0.0001);

    // Threads along the mark, each of which comes and goes on its own.
    let thread = floor((u * 0.5 + 0.5) * 9.0);
    let wear = hash(vec2<f32>(thread, floor(along * 0.45 + hash(vec2<f32>(thread, 3.0)) * 5.0)));
    let there = mix(much, smoothstep(wear * 0.8 - 0.04, wear * 0.8 + 0.10, much), fine);
    // An edge that is a little ragged.
    let ragged = hash(vec2<f32>(floor(along * 5.0), 7.0 + side));

    var tone = vec3<f32>(1.0);
    var cover = 0.0;
    switch in.skin {
        // Rubber, and on boards, where it stays on the ridges of the grain.
        case 0u, 9u: {
            let edge = 0.98 - 0.16 * ragged * close * (0.4 + askew);
            cover = smoothstep(edge + soft, edge - soft, away) * there;
            // The grooves of the tread, as long as the tire goes where it points.
            let groove = smoothstep(0.075 + soft, 0.075 - soft, abs(away - 0.36)) * fine;
            cover *= 1.0 - groove * 0.62 * (1.0 - smoothstep(0.12, 0.45, askew));
            tone = vec3<f32>(0.50, 0.47, 0.54);
            tone *= mix(1.0, 0.84, step(0.55, wear) * fine);
            if in.skin == 9u {
                let grain = hash(vec2<f32>(floor(u * 11.0), floor(along * 1.7)));
                cover *= mix(0.85, step(0.24, grain), close);
                tone = vec3<f32>(0.52, 0.45, 0.45);
            }
        }
        // Wiped wet asphalt: paler, with a bright rim of water, and soon gone.
        case 1u: {
            let stays = 1.0 - smoothstep(0.6, 3.2, in.age);
            let edge = 0.80 - 0.14 * ragged * close;
            let rim = smoothstep(edge - soft, edge + soft, away) * smoothstep(1.0, 1.0 - soft * 2.0, away);
            tone = mix(vec3<f32>(1.26, 1.28, 1.32), vec3<f32>(1.55, 1.62, 1.70), rim);
            cover = there * stays;
        }
        // A few pale scratches.
        case 2u: {
            let line = (u * 0.5 + 0.5) * 5.0;
            let which = floor(line);
            let middle = 0.25 + 0.5 * hash(vec2<f32>(which, floor(along * 0.35)));
            let thin = 0.10 + 0.13 * hash(vec2<f32>(which, floor(along * 1.3)));
            let gap = step(0.22, hash(vec2<f32>(which + 11.0, floor(along * 0.9))));
            let scratch = smoothstep(thin + soft * 2.5, thin - soft * 2.5, abs(line - which - middle)) * gap;
            tone = vec3<f32>(1.62, 1.60, 1.52);
            cover = mix(0.30, scratch, fine) * smoothstep(0.0, 0.5, much);
        }
        // Gravel, dirt, sand, snow and grass: a rut with the edges pushed up.
        case 3u, 4u, 5u, 6u, 7u: {
            var trough = vec3<f32>(0.66, 0.61, 0.62);
            var rim = vec3<f32>(1.24, 1.22, 1.18);
            var rough = 0.20;
            if in.skin == 4u {
                trough = vec3<f32>(0.72, 0.62, 0.56);
                rim = vec3<f32>(1.16, 1.15, 1.12);
                rough = 0.13;
            } else if in.skin == 5u {
                trough = vec3<f32>(0.82, 0.74, 0.68);
                rim = vec3<f32>(1.13, 1.12, 1.10);
                rough = 0.10;
            } else if in.skin == 6u {
                trough = vec3<f32>(0.70, 0.80, 0.92);
                rim = vec3<f32>(1.12, 1.10, 1.08);
                rough = 0.10;
            } else if in.skin == 7u {
                trough = vec3<f32>(0.70, 0.56, 0.50);
                rim = vec3<f32>(1.26, 1.20, 0.92);
                rough = 0.30;
            }
            // A tire that rolls presses its tread in, one that slides digs.
            let digs = smoothstep(0.42, 0.80, much);
            let wall = mix(0.60, 0.68, digs) - rough * (hash(vec2<f32>(floor(along * 7.0), side)) - 0.5) * close;
            let inside = smoothstep(wall + soft, wall - soft, away);
            let bar = step(0.5, fract(along * 5.5 + away * 0.8));
            var floor_tone = mix(vec3<f32>(1.0), trough, mix(0.62, 1.0, digs));
            floor_tone *= mix(1.0, mix(0.88, 1.06, bar), close * (1.0 - digs));
            // The shadow of the edge on the side of the sun.
            let shadow = smoothstep(wall * 0.42 - soft, wall * 0.42 + soft, sunny) * inside;
            floor_tone *= mix(1.0, 0.80, shadow * digs);
            // Clods on both sides, more of them on the side that the car slides to.
            let reach = wall + (1.0 - wall) * mix(0.30, 1.0, digs) * mix(0.8, hash(vec2<f32>(floor(along * 4.3), side + 5.0)), close);
            let heap = smoothstep(reach + soft, reach - soft, away) * (1.0 - inside);
            let lit = select(1.0, 0.55, sunny > 0.0);
            tone = mix(mix(vec3<f32>(1.0), rim, lit), floor_tone, inside);
            if in.skin == 3u {
                // Single stones, thrown up from the ground below.
                let cell = vec2<f32>(floor(u * in.shape.z * 14.0), floor(along * 14.0));
                tone *= mix(1.0, 1.22, step(0.86, hash(cell)) * close * digs);
            }
            cover = max(inside, heap * smoothstep(0.1, 0.5, much)) * smoothstep(0.0, 0.22, much);
        }
        // Felt that is rubbed the wrong way: a dark and a bright half.
        case 8u: {
            let edge = 0.94 - 0.10 * ragged * close;
            tone = mix(vec3<f32>(0.70, 0.76, 0.72), vec3<f32>(0.80, 0.85, 0.80), smoothstep(-soft, soft, sunny));
            tone = mix(tone, vec3<f32>(1.16, 1.14, 1.10), smoothstep(0.74 - soft, 0.74 + soft, away));
            cover = smoothstep(edge + soft, edge - soft, away) * there;
        }
        // Scuffs in dark varnish.
        default: {
            let edge = 0.96 - 0.2 * ragged * close;
            tone = mix(vec3<f32>(1.42, 1.38, 1.30), vec3<f32>(1.75, 1.66, 1.50), step(0.6, wear) * fine);
            cover = smoothstep(edge + soft, edge - soft, away) * there * 0.8;
        }
    }
    // The haze takes them before the ground.
    cover *= far(in.world);
    return vec4<f32>(mix(vec3<f32>(1.0), tone, clamp(cover, 0.0, 1.0)) * 0.5, 1.0);
}

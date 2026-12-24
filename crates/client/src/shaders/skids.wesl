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
    return out;
}

fn hash(p: vec2<f32>) -> f32 {
    let q = fract(p * vec2<f32>(0.1031, 0.1030));
    let d = dot(q, q.yx + 33.33);
    return fract((q.x + d) * (q.y + d) * 17.17);
}

@fragment
fn fragment(in: Mark) -> @location(0) vec4<f32> {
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
    let distance = length(view_bindings::view.world_position.xyz - in.world);
    cover *= 1.0 - smoothstep(70.0, 210.0, distance);
    return vec4<f32>(mix(vec3<f32>(1.0), tone, clamp(cover, 0.0, 1.0)) * 0.5, 1.0);
}

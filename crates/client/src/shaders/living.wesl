// Paint that moves, and the light that some balls throw. The pattern is made from the place on
// the car, which its mesh has in place of a color, so it stays there whatever the car does.
import bevy_pbr::render::{
    clustered_forward as clustered,
    mesh_view_bindings as view_bindings,
};
import super::look::{look, haze_color};

struct Living {
    /// What the light falls on.
    base: vec3<f32>,
    /// What shines by itself, and how much of it is seen instead.
    glow: vec3<f32>,
    share: f32,
}

fn hash3(p: vec3<f32>) -> vec3<f32> {
    var q = fract(p * vec3<f32>(0.1031, 0.1030, 0.0973));
    q += dot(q, q.yxz + 33.33);
    return fract((q.xxy + q.yxx) * q.zyx);
}

// Soft lumps, 0..1.
fn lumps(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    var all = 0.0;
    for (var k = 0u; k < 8u; k++) {
        let c = vec3<f32>(f32(k & 1u), f32((k >> 1u) & 1u), f32(k >> 2u));
        let w = mix(1.0 - u, u, c);
        all += hash3(i + c + 71.0).x * w.x * w.y * w.z;
    }
    return all;
}

// Flat on whichever side of the car this is.
fn unrolled(p: vec3<f32>, way: vec3<f32>) -> vec2<f32> {
    let a = abs(way);
    if a.x > a.y && a.x > a.z {
        return p.zy;
    }
    return select(p.xy, p.zx, a.y > a.z);
}

// A star with four points around the middle, `size` from there to a tip. `blur` is one pixel.
fn star(v: vec2<f32>, size: f32, blur: f32) -> f32 {
    let a = abs(v) / max(size, 0.0001);
    let d = pow(a.x + 0.0001, 0.55) + pow(a.y + 0.0001, 0.55);
    return 1.0 - smoothstep(1.0 - min(blur / max(size, 0.0001), 0.5) * 1.5, 1.0, d);
}

// Stars on a slanted grid. `share` of the squares have one, and `beat` makes them breathe.
fn stars(uv: vec2<f32>, cell: f32, share: f32, size: f32, beat: f32, blur: f32) -> f32 {
    let q = uv / cell;
    let id = floor(q);
    let r = hash3(vec3<f32>(id, cell * 91.0));
    if r.z > share {
        return 0.0;
    }
    let breath = 0.72 + 0.28 * sin(beat + r.x * 40.0);
    let long = size * (0.45 + 0.55 * r.y) * breath;
    let middle = 0.5 + (r.xy - 0.5) * 0.4;
    return star((fract(q) - middle) * cell, long, blur);
}

fn galaxy(p: vec3<f32>, way: vec3<f32>, t: f32, pixel: f32) -> Living {
    // Clouds in a few flat tones, that slowly turn into others.
    let q = vec3<f32>(p.x, p.y * 1.5, p.z) * 0.85;
    let bent = lumps(q * 1.2 + vec3<f32>(0.0, 0.0, t * 0.05));
    let c = lumps(q * 1.4 + bent * 1.7 + vec3<f32>(0.0, t * 0.035, -t * 0.06)) * 0.68 + lumps(q * 3.4 - vec3<f32>(0.0, 0.0, t * 0.08)) * 0.32;
    var base = vec3<f32>(0.010, 0.007, 0.055);
    base = mix(base, vec3<f32>(0.030, 0.020, 0.165), smoothstep(0.30, 0.32, c));
    base = mix(base, vec3<f32>(0.105, 0.045, 0.420), smoothstep(0.43, 0.445, c));
    base = mix(base, vec3<f32>(0.040, 0.300, 0.480), smoothstep(0.545, 0.557, c));
    base = mix(base, vec3<f32>(0.330, 0.720, 0.780), smoothstep(0.64, 0.65, c));
    // It all drifts to the tail, the big ones faster.
    let uv = unrolled(p, way);
    let drift = select(vec2<f32>(t, 0.0), vec2<f32>(0.0), abs(way.z) > max(abs(way.x), abs(way.y)));
    let near = 1.0 - smoothstep(0.006, 0.020, pixel);
    let small = stars(uv - drift * 0.07 + 3.1, 0.105, 0.42, 0.030, t * 1.3, pixel) * near;
    let large = stars(uv - drift * 0.13, 0.42, 0.55, 0.150, t * 1.1, pixel);
    let glow = mix(vec3<f32>(0.62, 0.72, 1.0), vec3<f32>(1.0, 0.93, 0.72), large);
    // The clouds have a light of their own, so that they are there at night too.
    return Living(base, mix(base * 1.25, glow, max(small, large)), max(0.45, max(small, large)));
}

fn lava(p: vec3<f32>, t: f32, pixel: f32) -> Living {
    // Slabs that float on something hot. The gaps between them are where two are as near.
    let q = p * vec3<f32>(2.1, 2.5, 1.9) + 0.35 * lumps(p * 2.7);
    let i = floor(q);
    let f = fract(q);
    var first = 9.0;
    var second = 9.0;
    var id = vec3<f32>(0.0);
    for (var k = 0; k < 27; k++) {
        let c = vec3<f32>(f32(k % 3), f32((k / 3) % 3), f32(k / 9)) - 1.0;
        let at = c + 0.15 + 0.70 * hash3(i + c + 19.0) - f;
        let d = dot(at, at);
        if d < first {
            second = first;
            first = d;
            id = i + c;
        } else if d < second {
            second = d;
        }
    }
    let gap = sqrt(second) - sqrt(first);
    // Heat runs through them from the nose to the tail.
    let heat = lumps(p * 1.3 - vec3<f32>(0.0, 0.0, t * 0.55));
    let wide = 0.050 + 0.15 * smoothstep(0.32, 0.72, heat);
    let blur = pixel * 2.5 + 0.004;
    let tone = hash3(id + 7.0).x;
    var base = mix(vec3<f32>(0.022, 0.011, 0.030), vec3<f32>(0.060, 0.026, 0.045), step(0.45, tone));
    // The edges of a slab are warm.
    base = mix(base, vec3<f32>(0.230, 0.045, 0.020), 1.0 - smoothstep(wide * 1.5, wide * 1.5 + blur, gap));
    let hot = 1.0 - smoothstep(wide, wide + blur, gap);
    let white = 1.0 - smoothstep(wide * 0.42, wide * 0.42 + blur, gap);
    return Living(base, mix(vec3<f32>(1.0, 0.255, 0.018), vec3<f32>(1.0, 0.76, 0.20), white), hot);
}

// Metal as a poster shows it: bands of sky and ground with hard edges, that never lie still.
fn metal(p: vec3<f32>, normal: vec3<f32>, eye: vec3<f32>, t: f32, tones: array<vec3<f32>, 6>, much: f32) -> vec3<f32> {
    let slow = vec3<f32>(p.z * 2.3 + t * 0.85, p.x * 2.9 - t * 0.6, p.y * 4.1 + t * 0.5);
    let roll = sin(slow.x + 1.6 * sin(slow.z) + 0.8 * sin(slow.y));
    let curl = sin(slow.y * 1.3 + 1.9 * sin(slow.x * 0.7 + slow.z));
    let bounce = reflect(-eye, normalize(normal + vec3<f32>(curl * 0.6, roll, curl) * much));
    let up = bounce.y + 0.10 * bounce.x;
    var color = tones[0];
    color = mix(color, tones[1], smoothstep(-0.40, -0.385, up));
    color = mix(color, tones[2], smoothstep(-0.06, -0.05, up));
    color = mix(color, tones[3], smoothstep(0.07, 0.08, up));
    color = mix(color, tones[4], smoothstep(0.36, 0.375, up));
    color = mix(color, tones[5], smoothstep(0.72, 0.735, up));
    return color;
}

fn chrome(p: vec3<f32>, normal: vec3<f32>, eye: vec3<f32>, t: f32) -> Living {
    let sky = look.gloss.rgb;
    let tones = array<vec3<f32>, 6>(
        vec3<f32>(0.44, 0.40, 0.50), vec3<f32>(0.17, 0.14, 0.24), vec3<f32>(0.022, 0.016, 0.050),
        vec3<f32>(0.95, 0.96, 1.0), mix(vec3<f32>(0.40, 0.55, 0.80), sky, 0.15), mix(vec3<f32>(0.12, 0.21, 0.46), sky, 0.2),
    );
    let color = metal(p, normal, eye, t, tones, 0.34);
    return Living(color, color, 0.80);
}

fn gold(p: vec3<f32>, way: vec3<f32>, normal: vec3<f32>, eye: vec3<f32>, t: f32, pixel: f32) -> Living {
    let tones = array<vec3<f32>, 6>(
        vec3<f32>(0.62, 0.29, 0.030), vec3<f32>(0.36, 0.125, 0.012), vec3<f32>(0.115, 0.030, 0.010),
        vec3<f32>(1.0, 0.86, 0.42), vec3<f32>(0.90, 0.46, 0.045), vec3<f32>(0.60, 0.245, 0.020),
    );
    let color = metal(p, normal, eye, t * 0.45, tones, 0.17);
    // A glint here and there, each for a moment.
    let uv = unrolled(p, way);
    let id = floor(uv / 0.40);
    let r = hash3(vec3<f32>(id, 5.0));
    let life = fract(t * 0.23 + r.x + dot(eye, vec3<f32>(0.9, 0.5, 0.7)));
    let long = 0.19 * sin(min(life * 5.5, 1.0) * 3.1416) * step(r.z, 0.62);
    let glint = star(fract(uv / 0.40) * 0.40 - 0.20 - (r.xy - 0.5) * 0.10, long, pixel);
    return Living(color, mix(color, vec3<f32>(1.0, 0.98, 0.86), glint), max(0.62, glint));
}

// What a surface of this number looks like. `p` is where on the car it is, and `way` where that
// part of the car looks, both in its own space.
fn living(kind: f32, p: vec3<f32>, way: vec3<f32>, normal: vec3<f32>, eye: vec3<f32>, far: f32) -> Living {
    let t = view_bindings::globals.time * (1.0 - look.sun.w);
    // About how large a pixel is there.
    let pixel = far * 1.1 / view_bindings::view.viewport.w;
    if kind < 6.5 {
        return galaxy(p, way, t, pixel);
    } else if kind < 7.5 {
        return lava(p, t, pixel);
    } else if kind < 8.5 {
        return chrome(p, normal, eye, t);
    }
    return gold(p, way, normal, eye, t, pixel);
}

// One flat piece of a disco ball: some of them always catch the light.
fn mirror(tint: vec3<f32>, normal: vec3<f32>, eye: vec3<f32>) -> vec3<f32> {
    let bounce = reflect(-eye, normal);
    let r = hash3(floor(bounce * 3.5) + 40.0).x;
    var color = mix(tint * 0.50, tint, step(0.22, r));
    color = mix(color, mix(tint, vec3<f32>(1.0, 0.93, 0.85), 0.42), step(0.70, r));
    return mix(color, vec3<f32>(1.0, 0.97, 0.90), step(0.91, r));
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

// The same as `REACH` in `shade`.
const GLOW_REACH: f32 = 2000.0;

// The light from under a car: brightest along the sills, then two steps down, and dots where it ends. The
// radius of the lamp also says which way the car looks and how large it is, see `shade::glow`.
fn from_below(code: f32, steep: f32, to: vec3<f32>, normal: vec3<f32>, pixel: vec2<f32>, indoors: bool) -> f32 {
    let all = floor((code - 3.0) * 1048576.0 + 0.5);
    let yaw = floor(all / 256.0) / 4096.0 * 3.14159265;
    let size = all % 256.0;
    let half = vec2<f32>(0.50 + 0.10 * (size % 8.0), 0.90 + 0.16 * floor(size / 8.0));
    let ahead = vec2<f32>(sin(yaw), cos(yaw));
    let on = abs(vec2<f32>(to.x * ahead.y - to.z * ahead.x, dot(to.xz, ahead)));
    let out = length(max(on - half + 0.35, vec2<f32>(0.0))) - 0.35;
    if out > 1.45 {
        return 0.0;
    }
    // Not up through the floor of the car itself. The floor of a hall that it stands in is lit.
    if indoors && (normal.y < 0.6 || abs(dot(to, normal)) > 0.045) {
        return 0.0;
    }
    if normal.y < 0.6 {
        // A little of it on the sills, and on whoever stands next to it.
        return 0.55 * step(to.y, 0.34) * step(out, 0.7);
    }
    let edge = 0.32 * dots(pixel, (1.45 - out) * 1.5) * step(0.95, out);
    // From the slope it lies on, or it would end at a straight line up and down the hill.
    // A wing on the car itself may be just as steep, but is high above the plane of its wheels.
    let near = step(abs(dot(to, normal)), 0.4) * step(abs(to.y - steep * dot(to.xz, ahead)), 0.5);
    return near * (0.42 * step(out, 0.95) + 0.55 * step(out, 0.55) + 0.85 * step(out, 0.22) + edge);
}

// A pool of light with soft steps, where `share` is 1 at its edge.
fn pool(share: f32) -> f32 {
    let near = 1.0 - sqrt(share);
    return 0.30 * step(0.08, near) + 0.35 * step(0.40, near) + 0.45 * step(0.62, near);
}

// What the balls that shine add to something of this color. Their lights are ordinary ones of
// the engine, which knows the few there are. The radius of a light says what kind it is:
// 1 and a bit throws spots that wander, 2 and a bit is a pool with soft steps, 3 and a bit is under a car, and 10 and more are
// headlights.
fn from_balls(base: vec3<f32>, world: vec3<f32>, normal: vec3<f32>, pixel: vec2<f32>, view_z: f32, indoors: bool) -> vec3<f32> {
    // Sand and snow throw back much more than a road, and would drown in it.
    let pale = 0.20 / max(dot(base, vec3<f32>(0.21, 0.72, 0.07)), 0.20);
    var sum = vec3<f32>(0.0);
    let ranges = clustered::unpack_clusterable_object_index_ranges(clustered::view_fragment_cluster_index(pixel, view_z, false));
    for (var i = ranges.first_point_light_index_offset; i < ranges.first_spot_light_index_offset; i++) {
        let id = clustered::get_clusterable_object_id(i);
        let place = view_bindings::clustered_lights.data[id].position_radius;
        if place.w > 9.0 {
            continue; // Headlights, see below.
        }
        let tint = view_bindings::clustered_lights.data[id].color_inverse_square_range;
        let to = world - place.xyz;
        if place.w > 2.9 {
            // Not even that of the longest car gets any further.
            if dot(to.xz, to.xz) > 61.0 {
                continue;
            }
            // By day there is not much to see of it.
            sum += tint.rgb * from_below(place.w, inverseSqrt(tint.w) - GLOW_REACH, to, normal, pixel, indoors) * mix(0.75, 1.0, clamp(look.light.a * 2.5, 0.0, 1.0)) * pale;
            continue;
        }
        // See `balls::light`.
        let reach = fract(place.w) * 100.0;
        let share = dot(to, to) / (reach * reach);
        if share >= 1.0 {
            continue;
        }
        let way = normalize(to);
        let faces = -dot(way, normal);
        if faces < 0.02 {
            continue;
        }
        if place.w > 1.5 {
            sum += tint.rgb * pool(share);
            continue;
        }
        // Rows of mirrors around the ball. Each throws one spot, and they all turn with it.
        let turn = view_bindings::globals.time * 0.42 * (1.0 - look.sun.w);
        let row_at = asin(clamp(way.y, -1.0, 1.0)) / 0.27;
        let row = floor(row_at);
        let around = max(floor(cos((row + 0.5) * 0.27) * 23.0), 3.0);
        let at = (atan2(way.z, way.x) + turn * select(1.0, -0.7, (i32(row) & 1) == 0)) / 6.28319 * around;
        let r = hash3(vec3<f32>((floor(at) % around + around) % around, row + 50.0, 3.0));
        if r.x > 0.60 {
            continue;
        }
        let off = vec2<f32>(fract(at) - 0.5, fract(row_at) - 0.5);
        let spot = 1.0 - smoothstep(0.30, 0.36, length(off));
        let color = mix(tint.rgb, vec3<f32>(dot(tint.rgb, vec3<f32>(0.33))) * vec3<f32>(1.25, 1.1, 0.9), step(0.40, r.x));
        sum += color * spot * (1.0 - share * share) * 1.35;
    }
    return (base * 1.9 + 0.045) * sum;
}

// The headlights of the car: two beams from its nose, each brighter in the middle, that get wider
// and fade out. See `scene::headlights`. The engine's sorting of lamps by place loses this one, as it
// doesn't shine like others, so look through the list itself. It has at most a handful of lamps, and
// after the first with headlights there may be old ones.
fn headlights(world: vec3<f32>) -> f32 {
    for (var i = 0u; i < min(arrayLength(&view_bindings::clustered_lights.data), 24u); i++) {
        let lamp = view_bindings::clustered_lights.data[i];
        if lamp.position_radius.w < 9.0 {
            continue;
        }
        // See `scene::aim`.
        let ahead = normalize(lamp.color_inverse_square_range.xz);
        let to = world - lamp.position_radius.xyz;
        let far = dot(to.xz, ahead);
        if far < 0.0 || to.y > 1.2 + far * 0.05 {
            return 0.0;
        }
        let across = to.x * ahead.y - to.z * ahead.x;
        // How far off the middle of the nearer beam, where 1 is its edge.
        let opens = select(0.15, 0.42, lamp.color_inverse_square_range.y > 0.0);
        let off = abs(abs(across) - (lamp.position_radius.w - 10.0)) / (0.30 + far * opens);
        let beam = 0.55 * (1.0 - smoothstep(0.88, 1.0, off)) + 0.45 * (1.0 - smoothstep(0.50, 0.62, off));
        return beam * smoothstep(0.0, 2.5, far) * (1.0 - smoothstep(22.0, 70.0, far));
    }
    return 0.0;
}

// How a boost flame moves. Shared by what draws it and what draws its depth.

// The same numbers as in `flame.rs`.
const LOOP: f32 = 4.0;
const INTO: f32 = 0.09;

const TAU: f32 = 6.2831853;
// The wave runs down it 13 times in a loop, and each lick 10 times, so that nothing jumps when that begins again.
const WAVES: f32 = 13.0;
const BEATS: f32 = 10.0;
const LICKS: f32 = 3.0;

// What `Pose::tag` has packed.
struct Pose {
    time: f32,
    bend: f32,
    gone: f32,
    solid: f32,
    calm: f32,
}

fn pose_of(tag: u32) -> Pose {
    return Pose(
        f32(tag & 4095u) / 4096.0 * LOOP,
        f32((tag >> 12u) & 127u) / 63.0 - 1.0,
        f32((tag >> 19u) & 63u) / 63.0,
        f32((tag >> 25u) & 31u) / 31.0,
        f32(tag >> 30u) / 3.0,
    );
}

// Other players who are close: holes as in `ink.wesl`.
fn is_gap(pixel: vec2<f32>, tag: u32) -> bool {
    let p = vec2<f32>(pixel.x + pixel.y, pixel.x - pixel.y) * 0.7854;
    return 0.5 + 0.25 * (cos(p.x) + cos(p.y)) >= pose_of(tag).solid * 1.02;
}

// Where the middle of it is so many meters behind the pipe. The wave gets wider on the way.
fn middle(it: Pose, z: f32) -> vec3<f32> {
    let sway = 0.075 * (0.35 + 0.65 * it.calm) * z * sin(z * 4.6 - it.time * WAVES / LOOP * TAU);
    return vec3<f32>(sway + it.bend * z * z * 0.5, 0.05 * z * z + sway * 0.45, z);
}

// A corner of the mesh in meters, seen from the pipe. For the sheets, `corner` is how far from the middle it is, and
// how far back next to the whole. For a lick `uv.x` is which one, from 1, and `uv.y` how far along it.
fn burning(corner: vec3<f32>, uv: vec2<f32>, place: mat4x4<f32>, tag: u32) -> vec3<f32> {
    let it = pose_of(tag);
    let long = length(place[2].xyz) / length(place[0].xyz) * (1.0 - 0.55 * it.gone);
    // Going out, its beginning leaves the pipe, and what is left gets thin.
    let begins = 0.95 * pow(it.gone, 1.3) - INTO;
    let thin = pow(1.0 - it.gone, 0.55);
    if uv.x < 0.5 {
        return middle(it, begins + corner.z * long) + vec3<f32>(corner.xy * thin, 0.0);
    }
    // Licks begin in the middle of it, run to its end and are gone there: nothing comes or goes at once.
    let beat = it.time / LOOP * BEATS + (uv.x - 1.0) / LICKS;
    let part = fract(beat);
    let round = floor(beat) % BEATS;
    // To both sides in turn, and rather up than down.
    let a = select(2.79, 0.35, (i32(round) + i32(uv.x)) % 2 == 0) + 0.45 * sin(round * 2.4 + uv.x);
    let grown = pow(sin(part * 3.14159), 0.7) * thin;
    let z = begins + (0.66 + 0.42 * part + 0.58 * grown * uv.y) * long;
    let away = (0.075 + 0.075 * part) * (0.6 + 1.3 * uv.y);
    return middle(it, z) + vec3<f32>(cos(a), sin(a), 0.0) * away + vec3<f32>(corner.xy * grown, 0.0);
}

// Puts it into the world. How long the flame is has been counted already.
fn laid(place: mat4x4<f32>, at: vec3<f32>) -> vec4<f32> {
    let shorter = length(place[0].xyz) / length(place[2].xyz);
    return place * vec4<f32>(at.xy, at.z * shorter, 1.0);
}

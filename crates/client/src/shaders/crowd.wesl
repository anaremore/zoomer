// People who watch, and how they move. The mesh has every limb of everybody hanging from its own joint, and says whose
// it is and which one. Where all those joints are is worked out here, once for each picture, so that a crowd costs the
// processor nothing and its many corners only have to look it up: see `crowd_joints.wesl`.
// See `crowd.rs`, and `people/rig.rs` for the joints.
import bevy_render::globals::Globals;

struct Guest {
    /// Where the feet are, and which way it looks.
    place: vec4<f32>,
    /// The height of the hips, then of the neck above them, half of the shoulders, and half of the hips.
    build: vec4<f32>,
    /// Upper arm, forearm, thigh, shin.
    limbs: vec4<f32>,
    /// A number of its own, what it has in its hand, the size of its head, and how it spends the time.
    who: vec4<f32>,
    /// For those who walk up and down: how far it is to the other end, how long they stay at each, and which way they look there.
    goes: vec4<f32>,
    /// Where those are whom one talks to, or for two who walk together the side one is on. Then how many they are times 4 and
    /// which of them this is, and a number that they share.
    talks: vec4<f32>,
}

struct Crowd {
    /// What to take from the time to get theirs, and when that stands still (or less than 0).
    clock: vec4<f32>,
    /// What has happened, when, and how much of it.
    mood: vec4<f32>,
    /// Between which two places along the course they have seen it.
    here: vec4<f32>,
    /// Where it was, and how far around it they have seen it. Everywhere if that is 0.
    spot: vec4<f32>,
    /// What they look at, and how fast it moves, with when it was there.
    ball: vec4<f32>,
    drift: vec4<f32>,
    /// Whether they look, and since when. Then whether the car moves, and since when.
    eyes: vec4<f32>,
    /// The car, and from how far away they look at it: 0 if nobody cares.
    car: vec4<f32>,
    /// How fast it moves, with when it was there.
    pace: vec4<f32>,
    /// How close it has to pass to frighten somebody, and how far it is sideways.
    near: vec4<f32>,
    /// How many beats a second the music has, how many there were when the clock began, and which of three kinds of song it is.
    music: vec4<f32>,
    guests: array<Guest, 240>,
}

@group(0) @binding(0) var<uniform> crowd: Crowd;
@group(0) @binding(1) var<uniform> globals: Globals;
/// What a corner that hangs from it has to be multiplied with, for all joints of the first, then of the next.
@group(0) @binding(2) var<storage, read_write> joints: array<mat3x4<f32>>;

/// `crowd::JOINTS`: those of `rig.rs`, and what else hangs from somebody.
const JOINTS: u32 = 19u;

const CHEER: f32 = 1.0;
const OOH: f32 = 2.0;
const CLAP: f32 = 3.0;
const READY: f32 = 4.0;

const CUP: f32 = 1.0;
const FAN: f32 = 2.0;
const PHONE: f32 = 3.0;
/// `crowd::SHOTS`: how many can take a picture one after the other, and the seconds from one of them to the next.
const SHOTS: f32 = 23.0;
const APART: f32 = 0.7;
const UMBRELLA: f32 = 4.0;
/// Something of their own in the right hand, or in both.
const TOOL: f32 = 5.0;
const TOOLS: f32 = 6.0;

// `crowd::Way`.
const WAVE: f32 = 1.0;
const DANCE: f32 = 2.0;
const LIE: f32 = 3.0;
const LEAN: f32 = 4.0;
const NOD: f32 = 5.0;
const FILM: f32 = 6.0;
const SPY: f32 = 7.0;
const CALL: f32 = 8.0;
const RAVE: f32 = 9.0;
const SIT: f32 = 10.0;
const PLAY: f32 = 11.0;
const POLISH: f32 = 12.0;
const SERVE: f32 = 13.0;
const PUTT: f32 = 14.0;
const LOUNGE: f32 = 15.0;

/// The arms of somebody who films, who looks at the picture, who looks through binoculars, and with a phone at the ear.
/// Then how much that changes with a longer upper arm and with wider shoulders, so that the hands of all are in place.
const FILMS: mat3x4<f32> = mat3x4<f32>(vec4<f32>(1.50, 0.10, 1.18, 0.41), vec4<f32>(-5.25, -1.25, 7.82, -1.39), vec4<f32>(1.84, 2.05, -1.25, 2.08));
const CHECKS: mat3x4<f32> = mat3x4<f32>(vec4<f32>(0.55, 0.21, 1.80, 0.51), vec4<f32>(-2.29, 1.19, 5.21, -0.69), vec4<f32>(1.66, -1.97, -1.65, 3.33));
const SPIES: mat3x4<f32> = mat3x4<f32>(vec4<f32>(1.67, -0.09, 1.25, 0.58), vec4<f32>(-6.53, -2.65, 11.32, -1.35), vec4<f32>(1.31, 1.73, -0.18, 1.66));
const CALLS: mat3x4<f32> = mat3x4<f32>(vec4<f32>(1.74, -0.32, 2.24, 0.38), vec4<f32>(-1.93, 0.13, 3.80, 0.22), vec4<f32>(0.67, 2.23, -0.32, 2.01));
/// Where the lips are in a head, and where the straw of a cup ends in the hand, see `crowd::gear`.
const LIPS: vec3<f32> = vec3<f32>(0.0, 0.122, -0.160);
const STRAW: vec3<f32> = vec3<f32>(0.0, -0.04, -0.185);
/// With a phone low in front of the belly.
const LOW: vec4<f32> = vec4<f32>(0.20, 0.12, 1.45, 0.35);
/// The other ones: under an umbrella, behind the head, on the knee, on the ground behind, in a pocket, and in front of the face.
const SHELTERS: vec4<f32> = vec4<f32>(0.36, 0.45, 2.08, 0.36);
const RESTS: vec4<f32> = vec4<f32>(3.25, -0.36, 1.88, 0.92);
const KNEE: vec4<f32> = vec4<f32>(0.41, 0.35, 1.29, 0.79);
const PROPS: vec4<f32> = vec4<f32>(-0.52, 0.39, 0.45, 0.9);
const POCKET: vec4<f32> = vec4<f32>(-0.42, 0.36, 1.18, 0.80);
const SHIELDS: vec4<f32> = vec4<f32>(1.17, 0.70, 1.33, -0.10);
/// On the hip, where more of that than of the shoulders counts.
const HIPS: mat3x4<f32> = mat3x4<f32>(vec4<f32>(-0.80, 0.27, 1.80, 0.47), vec4<f32>(0.45, -1.12, -0.86, -0.54), vec4<f32>(1.36, 3.89, -1.85, 0.78));
/// On the belly, before the eyes to read a watch, on top of the head, and up in the air.
const BELLY: vec4<f32> = vec4<f32>(0.10, 0.16, 1.42, 0.85);
const WATCH: vec4<f32> = vec4<f32>(0.72, 0.30, 1.72, 0.95);
const SCRATCHES: vec4<f32> = vec4<f32>(2.84, -0.81, 1.91, 1.51);
const STRETCHES: vec4<f32> = vec4<f32>(2.95, -0.06, 0.25, 0.6);

/// How somebody stands.
struct Pose {
    /// Of each arm: how far forward, out to the side (less than 0 once it points up), the bend of the elbow, and how far the forearm turns in.
    right: vec4<f32>,
    left: vec4<f32>,
    /// Which way the head looks and how far up, how far back the body leans, and to which side.
    head: vec4<f32>,
    /// How far forward the thighs are, the bend of the knees, how high off the ground, and how far the hips are to the side.
    legs: vec4<f32>,
    /// How much more of the first two for the left leg, then for the right one.
    feet: vec4<f32>,
    /// How far back somebody has stepped, which way they turned over their feet, whether they lie or sit there with their toes up, and
    /// how much further the shoulders turn.
    body: vec4<f32>,
    /// How far back the phone is tilted, or the hand with a cup. Whether its light is on, how busy somebody is with either, and how
    /// far both arms swing a club.
    does: vec4<f32>,
}

fn mixed(a: Pose, b: Pose, share: f32) -> Pose {
    return Pose(mix(a.right, b.right, share), mix(a.left, b.left, share), mix(a.head, b.head, share), mix(a.legs, b.legs, share), mix(a.feet, b.feet, share), mix(a.body, b.body, share), mix(a.does, b.does, share));
}

fn chance(seed: f32, k: f32) -> f32 {
    // Without a sine, as everybody asks for many of these.
    let p = fract(seed * 43.7581 + k * 0.618034);
    return fract(p * (p + 33.33) * 47.0);
}

/// 1 between two times, with soft ends.
fn during(t: f32, begins: f32, ends: f32, soft: f32) -> f32 {
    return smoothstep(begins, begins + soft, t) * (1.0 - smoothstep(ends, ends + soft * 1.6, t));
}

/// Hands that meet in front of the chest. `apart` goes from 0 to 1.
fn hands(apart: f32) -> vec4<f32> {
    return vec4<f32>(0.85, 0.22, 1.65, 0.80 - 0.85 * apart);
}

const STILL: vec4<f32> = vec4<f32>(0.0);

/// The arms of one with these limbs, see `FILMS`.
fn fitted(arms: mat3x4<f32>, guest: Guest) -> vec4<f32> {
    return arms * vec3<f32>(1.0, guest.limbs.x - 0.28, guest.build.z - 0.235);
}

/// A wave from the elbow, beside the head. Some raise the whole arm for it, and take their time.
fn waves(r: f32, t: f32) -> vec4<f32> {
    let high = step(chance(r, 24.0), 0.35);
    let swing = sin(t * mix(9.0, 6.5, high) + r * 9.0);
    return vec4<f32>(0.30, 1.25 + 0.65 * high, 1.62 - 0.74 * high + 0.40 * swing, -1.57);
}

/// The same with a paddle in each hand, far out to the sides and upright, so that whoever comes sees both of them.
fn signals(r: f32, t: f32) -> vec4<f32> {
    return vec4<f32>(0.10, 1.15, 0.55 + 0.40 * sin(t * 5.0 + r * 9.0), -1.57);
}

/// Which leg somebody stands on: 1 is the right one and -1 the other. They change with one quick, soft move.
fn weight(r: f32, t: f32) -> f32 {
    let steps = t / (4.5 + 3.0 * chance(r, 1.0)) + r * 50.0;
    let k = floor(steps);
    let was = select(-1.0, 1.0, chance(r, k + 39.0) < 0.5);
    let is = select(-1.0, 1.0, chance(r, k + 40.0) < 0.5);
    return mix(was, is, smoothstep(0.0, 0.17, steps - k));
}

/// Where the feet stay, for good: how much further out, how far behind the right one is and the left one ahead, and how
/// far the toes point out. Half of them stand on one leg, others with the feet apart, or with one in front.
fn spots(r: f32) -> vec3<f32> {
    let stand = chance(r, 21.0);
    let front = select(-1.0, 1.0, fract(stand * 16.0) < 0.5);
    let out = 0.10 + 0.20 * fract(stand * 7.0);
    if stand < 0.5 {
        return vec3<f32>(0.01, 0.03 * front, out);
    } else if stand < 0.72 {
        return vec3<f32>(0.045, 0.01 * front, out);
    }
    return vec3<f32>(0.02, 0.085 * front, out);
}

/// Whether both feet are on the ground.
fn stands(way: f32) -> bool {
    return !(way == LIE || way == LEAN || way == SIT || way == PLAY || way == LOUNGE);
}

fn idle(guest: Guest, t: f32) -> Pose {
    let who = guest.who;
    let r = who.x;
    let hip = HIPS * vec3<f32>(1.0, guest.limbs.x - 0.28, guest.build.w - 0.0825);
    let breath = sin(t * (1.6 + 0.5 * r) + r * 40.0);
    var leg = 0.0;
    var apart = 0.0;
    if stands(who.w) {
        leg = weight(r, t);
        let stand = chance(r, 21.0);
        apart = select(0.0, 1.0, stand >= 0.5 && stand < 0.72);
    }
    let glance = clamp(sin(t * (0.35 + 0.3 * chance(r, 2.0)) + r * 60.0) * 2.5, -1.0, 1.0);
    let hang = vec4<f32>(0.06 + breath * 0.02, 0.16 + breath * 0.015, 0.24, 0.0);
    var it = Pose(hang, hang, vec4<f32>(glance * 0.42, breath * 0.02, breath * 0.014, -0.035 * leg), vec4<f32>(0.0, 0.0, 0.0, leg * mix(0.058, 0.025, apart) + 0.005 * sin(t * 0.9 + r * 50.0)), STILL, STILL, STILL);
    // What somebody does now and then, each at a time of its own.
    let turns = t / (8.0 + 6.0 * chance(r, 3.0)) + r * 7.0;
    let turn = fract(turns);
    let habit = chance(r, 4.0);
    if who.y == CUP {
        it.left = select(it.left, select(hip, POCKET, habit < 0.35), habit < 0.55);
        it.right = vec4<f32>(0.25, 0.14, 1.35, 0.25);
        // Where the hand goes for it depends on the head, see `sips`.
        it.does.z = select(during(turn, 0.1, 0.24, 0.05), 0.0, who.w == LIE || who.w == SERVE);
    } else if who.y == FAN {
        let hot = during(turn, 0.1, 0.7, 0.05);
        it.right = mix(vec4<f32>(0.15, 0.14, 0.9, 0.2), vec4<f32>(0.73, 0.54, 2.10 + 0.22 * sin(t * 13.0), 0.12), hot);
        it.head.y += hot * 0.08;
    } else if (who.w == 0.0 || who.w == WAVE || who.w == RAVE) && who.y != PHONE && who.y < TOOL {
        if habit < 0.18 && who.w != WAVE {
            // Arms folded.
            it.right = vec4<f32>(0.42 + breath * 0.02, 0.10, 1.62, 0.95);
            it.left = vec4<f32>(0.34 + breath * 0.02, 0.10, 1.50, 0.95);
        } else if habit < 0.34 {
            it.left = hip;
        } else if habit < 0.60 {
            it.left = POCKET;
            it.right = select(it.right, POCKET, habit < 0.46 && who.w != WAVE);
        }
        if who.w != WAVE {
            it = busy(it, r, t, chance(r, floor(turns) + 60.0), during(turn, 0.1, 0.27, 0.05), leg);
        }
    } else if who.y == TOOL && who.w == 0.0 {
        // The hand is taken, so a foot has to do.
        let what = chance(r, floor(turns) + 60.0);
        it = busy(it, r, t, select(1.0, what, what > 0.52), during(turn, 0.1, 0.27, 0.05), leg);
    }
    return it;
}

/// Small things people do between two looks, one of them at a time. `what` says which, or none, and `does` how far they are.
fn busy(was: Pose, r: f32, t: f32, what: f32, does: f32, leg: f32) -> Pose {
    var it = was;
    if what < 0.14 {
        // What time it is.
        it.left = mix(it.left, WATCH, does);
        it.head = mix(it.head, vec4<f32>(0.10, -0.42, -0.02, it.head.w), does);
    } else if what < 0.26 {
        it.right = mix(it.right, SCRATCHES + vec4<f32>(0.0, 0.0, 0.10, 0.0) * sin(t * 12.0), does);
        it.head = mix(it.head, vec4<f32>(-0.10, -0.08, 0.0, 0.05), does);
    } else if what < 0.33 {
        it.right = mix(it.right, STRETCHES, does);
        it.left = mix(it.left, STRETCHES, does);
        it.head.y += 0.16 * does;
        it.head.z += 0.10 * does;
    } else if what < 0.52 {
        // Tells whoever stands beside them, with a hand.
        let side = select(-1.0, 1.0, chance(r, 25.0) < 0.5);
        it.right = mix(it.right, vec4<f32>(0.62 + 0.16 * sin(t * 3.1), 0.32, 1.35 + 0.28 * sin(t * 4.3 + r), 0.10), does);
        it.head.x = mix(it.head.x, 0.85 * side, does);
        it.head.y += 0.05 * sin(t * 4.3) * does;
    } else if what < 0.68 {
        // Kicks at the ground with the foot that has nothing to do.
        let kick = vec2<f32>(0.24 + 0.18 * sin(t * 5.0), 0.36) * does * smoothstep(0.8, 1.0, abs(leg));
        it.feet = select(vec4<f32>(0.0, 0.0, kick), vec4<f32>(kick, 0.0, 0.0), leg > 0.0);
        it.head.y -= 0.32 * does;
        it.head.x *= 1.0 - does;
    }
    return it;
}

/// How long somebody is glad.
fn cheers(r: f32, much: f32) -> f32 {
    return (2.0 + 4.0 * much) * (0.7 + 0.6 * chance(r, 10.0));
}

/// A quiet one only gets applause from most of them.
fn applauds(r: f32, much: f32) -> bool {
    return chance(r, 6.0) > 0.15 + much * 1.7;
}

fn cheer(r: f32, t: f32, much: f32) -> Pose {
    let beat = t * (5.6 + 1.6 * chance(r, 5.0)) + r * 6.0;
    let high = abs(sin(beat));
    let style = chance(r, 6.0);
    if applauds(r, much) {
        let h = hands(sqrt(high));
        return Pose(h, h, vec4<f32>(0.0, 0.06, 0.03, 0.0), STILL, STILL, STILL, STILL);
    }
    let hop = high * (0.05 + 0.24 * much);
    var it = Pose(
        vec4<f32>(2.85 + 0.2 * sin(beat), -0.45, 0.40 - 0.3 * high, 0.0),
        vec4<f32>(2.85 + 0.2 * sin(beat + 0.7), -0.45, 0.40 - 0.3 * high, 0.0),
        vec4<f32>(0.0, 0.22, 0.08, 0.05 * sin(beat * 0.5)),
        vec4<f32>(0.42, 0.84, 0.0, 0.0) * (1.0 - high) * (0.4 + 0.6 * much) + vec4<f32>(0.0, 0.0, hop, 0.0),
        STILL,
        STILL,
        STILL,
    );
    if fract(style * 9.0) < 0.35 {
        // One fist is enough.
        it.right = vec4<f32>(1.3 + 1.6 * high, 0.22 - 0.45 * high, 1.7 - 1.4 * high, 0.0);
        it.left = vec4<f32>(0.2, 0.3, 1.8, 0.2);
    }
    return it;
}

fn ooh(r: f32, t: f32) -> Pose {
    let arm = vec4<f32>(2.84, -0.81, 1.91, 1.51);
    let shake = 0.22 * sin(t * 6.0) * smoothstep(0.5, 0.8, t);
    return Pose(arm, arm, vec4<f32>(shake, 0.10 - 0.35 * smoothstep(0.7, 1.1, t), 0.10 - 0.2 * smoothstep(0.7, 1.1, t), 0.0), vec4<f32>(0.22, 0.44, 0.0, 0.0), STILL, STILL, STILL);
}

fn clap(r: f32, t: f32) -> Pose {
    let h = hands(sqrt(abs(sin(t * (7.0 + 2.5 * chance(r, 7.0)) + r * 6.0))));
    return Pose(h, h, vec4<f32>(0.0, 0.03, 0.02, 0.03 * sin(t * 3.0 + r * 9.0)), vec4<f32>(0.04, 0.08, 0.0, 0.0), STILL, STILL, STILL);
}

/// All together, once for each lamp and twice in between. More of them the more lamps are on, and their arms stay up until it
/// begins, wide enough for any hat between them.
fn ready(r: f32, t: f32, lamps: f32) -> Pose {
    let apart = sqrt(abs(sin(t * 6.2832)));
    let h = vec4<f32>(2.60 + 0.20 * apart, -0.30 - 0.22 * apart, 0.45 - 0.30 * apart, 0.0);
    let joins = select(select(3.0, 2.0, r < 0.75), 1.0, r < 0.45) + 0.12 * chance(r, 8.0);
    let up = smoothstep(joins, joins + 0.3, t + lamps);
    let low = hands(apart);
    let bend = 0.10 + 0.14 * (1.0 - apart);
    return Pose(mix(low, h, up), mix(low, h, up), vec4<f32>(0.0, 0.05, 0.03, 0.0), vec4<f32>(bend, 2.0 * bend, 0.0, 0.0), STILL, STILL, STILL);
}

fn beats(t: f32) -> f32 {
    return t * crowd.music.x + crowd.music.y;
}

fn dance(who: vec4<f32>, t: f32) -> Pose {
    let r = who.x;
    // Half of them go to the other side. Down on the beat, and never all at the very same moment.
    let count = beats(t) - 0.08 * chance(r, 22.0);
    let beat = (count + 0.5 + floor(r * 2.0)) * 3.1416;
    let s = sin(beat);
    let bob = abs(s);
    // Everybody has three steps, and goes from one to the next every sixteen beats. Most of them do what goes with the song.
    let round = u32(max(count, 0.0) / 16.0 + r);
    let step = select((round + u32(r * 91.0)) % 3u, u32(crowd.music.z), chance(r, f32(round % 97u) + 30.0) < 0.6);
    var it = Pose(
        vec4<f32>(0.75 + 0.5 * s, 0.35, 1.5, 0.35),
        vec4<f32>(0.75 - 0.5 * s, 0.35, 1.5, 0.35),
        vec4<f32>(0.25 * s, 0.05 - 0.08 * bob, 0.0, 0.07 * s),
        vec4<f32>(0.16 + 0.16 * bob, 0.32 + 0.32 * bob, 0.0, 0.13 * s),
        vec4<f32>(max(s, 0.0) * 0.25, max(s, 0.0) * 0.5, max(-s, 0.0) * 0.25, max(-s, 0.0) * 0.5),
        vec4<f32>(0.0, 0.2 * s, 0.0, 0.0),
        STILL,
    );
    if step == 1u {
        // Hands in the air.
        it.right = vec4<f32>(2.8, -0.28 + 0.28 * s, 0.45, 0.0);
        it.left = vec4<f32>(2.8, -0.28 - 0.28 * s, 0.45, 0.0);
        it.body.y = 0.0;
        // Off the ground between two beats.
        it.feet = STILL;
        it.legs.z = 0.07 * (1.0 - bob) * (1.0 - bob);
    } else if step == 2u {
        // Down and up again with a twist.
        let low = 0.3 + 0.2 * sin(beat * 0.25);
        it.legs = vec4<f32>(low, 2.0 * low, 0.0, 0.0);
        it.feet = STILL;
        it.body.y = 0.5 * s;
        it.right = vec4<f32>(0.6 + 0.3 * s, 0.5, 1.6, 0.6);
        it.left = vec4<f32>(0.6 - 0.3 * s, 0.5, 1.6, 0.6);
    }
    if who.y == CUP {
        it.right = vec4<f32>(0.5, 0.45, 1.1 + 0.1 * bob, 0.1);
    }
    return it;
}

/// Raises a phone, holds it still, takes one picture, lowers it and looks at it. Whoever comes by at speed is filmed, that
/// is `films`, with the body turned by `turn`. Everybody has a moment of their own for the light, so that there is never more than one of them in `APART`.
fn photo(was: Pose, guest: Guest, t: f32, films: f32, turn: f32) -> Pose {
    var it = was;
    let r = guest.who.x;
    let u = fract(t / (SHOTS * APART) + r) * SHOTS * APART;
    let aims = during(u, 2.8, 6.5, 0.4);
    let up = max(aims, films);
    let check = during(u, 6.9, 9.8, 0.4) * (1.0 - films);
    let raised = fitted(FILMS, guest);
    let checks = fitted(CHECKS, guest);
    // A third of them hold it upright, in one hand.
    let alone = u32(r * SHOTS) % 3u == 0u;
    it.right = mix(mix(LOW, checks, check), raised, up);
    it.left = select(mix(mix(it.left, checks, check), raised, up), POCKET, alone);
    it.head = mix(it.head, vec4<f32>(0.0, -0.42, -0.03, 0.04), check);
    it.head = mix(it.head, vec4<f32>(0.0, 0.0, 0.03, 0.05 * sin(t * 1.3 + r * 40.0)), aims * (1.0 - films));
    // Some go down a little for a better picture.
    let low = 0.24 * up * step(0.55, chance(r, 15.0));
    it.legs = vec4<f32>(low, 2.0 * low, 0.0, it.legs.w * (1.0 - up));
    it.body.y = turn * 0.35;
    it.does = vec4<f32>(mix(mix(-1.1, -0.75, check), 0.0, up), step(5.9, u) * step(u, 6.02), max(aims, check) * (1.0 - films), 0.0);
    return it;
}

/// Seconds from one putt to the next, and when the ball is struck.
const PUTTS: f32 = 14.0;
const STRUCK: f32 = 4.1;

/// How far the head of the club is from where it waits behind the ball, away from the hole, and how high it is lifted.
fn club(u: f32) -> vec2<f32> {
    let swing = 0.20 * smoothstep(2.9, 3.7, u) - 0.48 * smoothstep(3.86, 4.41, u) + 0.28 * smoothstep(5.0, 6.2, u);
    // Over the ball that has come back, a pull, and over it again.
    let pull = -0.305 * smoothstep(9.9, 10.5, u) + 0.16 * smoothstep(10.8, 11.6, u) + 0.145 * smoothstep(11.9, 12.4, u);
    let waits = 0.012 * sin(u * 5.0) * during(u, 1.3, 2.0, 0.2);
    return vec2<f32>(swing + pull + waits, during(u, 9.75, 10.2, 0.25) + during(u, 11.7, 12.0, 0.2));
}

/// Where the ball is: towards the hole, which is on the left, and to the side. It passes the hole, goes around it along the
/// rim behind it, passes it once more and comes back. It never went in.
fn putted(u: f32) -> vec2<f32> {
    let left = 1.0 - clamp((u - STRUCK) / 5.0, 0.0, 1.0);
    let far = 4.085 * (1.0 - left * left);
    if far < 1.75 {
        return vec2<f32>(-far, -0.15 * smoothstep(0.6, 1.7, far));
    }
    if far < 2.495 {
        let round = (far - 1.75) / 0.745 * 3.1416;
        return vec2<f32>(-1.75 - 0.30 * sin(round), -0.15 * cos(round));
    }
    return vec2<f32>(far - 4.245 + 0.16 * smoothstep(10.8, 11.6, u), 0.15 * (1.0 - smoothstep(2.6, 3.8, far)));
}

/// Both hands on a club and a stroke from the shoulders. The club hangs from the shoulders too, so they never let go of it.
fn putt(t: f32) -> Pose {
    let u = fract(t / PUTTS) * PUTTS;
    let head = club(u);
    let ball = putted(u);
    let swing = head.x / 1.07;
    // Watches it all the way there and back again, and stands up for that. Before that, two looks at the hole.
    let after = during(u, 4.35, 9.5, 0.4);
    let aims = max(during(u, 0.5, 1.2, 0.25), during(u, 2.0, 2.4, 0.2));
    let tall = max(during(u, 4.9, 8.6, 0.6), 0.45 * head.y);
    let no = 0.16 * sin(u * 8.0) * during(u, 5.7, 6.9, 0.2);
    let yaw = max(1.1 * aims, min(atan2(-ball.x, 0.52), 1.05) * after) + no;
    let far = max(aims, after * smoothstep(0.3, 1.6, -ball.x));
    return Pose(
        vec4<f32>(0.730, -0.339, 0.339, 1.872),
        vec4<f32>(0.794, 0.013, 1.015, 1.618),
        vec4<f32>(yaw, -0.42 + 0.27 * far - 0.12 * after * smoothstep(5.3, 6.0, u), -0.42 + 0.20 * tall, 0.0),
        vec4<f32>(0.20, 0.40, 0.0, 0.0) * (1.0 - 0.5 * tall),
        STILL,
        // The shoulders don't turn with the head, except a little once the ball is gone.
        vec4<f32>(0.0, 0.0, 0.0, (0.18 * after - 0.33) * yaw - 0.35 * swing),
        vec4<f32>(0.0, 0.0, 1.0, swing),
    );
}

/// Somebody on their way.
struct Trip {
    /// Where they are by now.
    guest: Guest,
    /// How many steps they have taken, two at a time, how much they walk, and which way that is from where they look.
    gait: vec3<f32>,
    /// Which way the others are that they talk to.
    buddy: f32,
    /// How much of a stop is over, or less than 0 between two of them, and a number for each stop.
    stop: vec2<f32>,
}

/// How much of the time each foot is on the ground, and how far two steps take somebody with legs that are 1 long.
const PLANTED: f32 = 0.6;
const STRIDE: f32 = 1.5;

/// The short way round.
fn turned(angle: f32) -> f32 {
    return angle - 6.28319 * round(angle / 6.28319);
}

/// Whoever walks goes to the other end, has a look, and comes back. Two go side by side, and stand like that, too.
fn under_way(was: Guest, t: f32) -> Trip {
    var it = Trip(was, STILL.xyz, 0.0, vec2<f32>(-1.0, 0.0));
    var buddy = was.talks.xy;
    let long = length(was.goes.xy);
    if long > 0.0 {
        let seed = was.talks.w;
        let pace = 0.95 + 0.25 * chance(seed, 50.0);
        // A second to get going and one to stop are part of it.
        let walks = long / pace + 1.0;
        let whole = was.goes.z + walks;
        let u = fract(t / (2.0 * whole) + seed) * 2.0 * whole;
        let back = u >= whole;
        let own = u - select(0.0, whole, back);
        let w = max(own - was.goes.z, 0.0);
        var gone = pace * (w - 0.5);
        if w < 1.0 {
            gone = 0.5 * pace * w * w;
        } else if w > walks - 1.0 {
            gone = long - 0.5 * pace * (walks - w) * (walks - w);
        }
        let along = was.goes.xy / long;
        let across = vec2<f32>(-along.y, along.x);
        let way = select(along, -along, back);
        let heading = atan2(-way.x, -way.y);
        let begins = smoothstep(0.0, 1.1, w);
        let ends = smoothstep(walks - 1.1, walks, w);
        let looks = select(was.place.w, was.goes.w, back) + turned(heading - select(was.place.w, was.goes.w, back)) * begins;
        let yaw = looks + turned(select(was.goes.w, was.place.w, back) - heading) * ends;
        let goes = begins * (1.0 - ends);
        let side = was.talks.x * (along * 0.42 * (1.0 - goes) + across * 0.37 * goes);
        buddy = -2.0 * side;
        let at = was.place.xz + select(vec2<f32>(0.0), was.goes.xy, back) + way * gone + side;
        it.guest.place = vec4<f32>(at.x, was.place.y, at.y, yaw);
        let go = smoothstep(0.0, 0.5, w) * (1.0 - smoothstep(walks - 0.5, walks, w));
        it.gait = vec3<f32>(gone / (STRIDE * (was.limbs.z + was.limbs.w)) + 0.05, go, heading - yaw);
        it.stop = vec2<f32>(select(own / was.goes.z, -1.0, w > 0.0), 2.0 * floor(t / (2.0 * whole) + seed) + select(0.0, 1.0, back));
    }
    if was.talks.z > 0.0 {
        let s = sin(it.guest.place.w);
        let c = cos(it.guest.place.w);
        it.buddy = atan2(-(buddy.x * c - buddy.y * s), -(buddy.x * s + buddy.y * c));
    }
    return it;
}

/// Where a foot is in a step: ahead of the hips or behind them, how high, and how far its toes point up. It doesn't slide:
/// while it is on the ground, it goes back as fast as the rest goes forward.
fn tread(steps: f32, side: f32) -> vec3<f32> {
    let c = fract(steps + select(0.0, 0.5, side > 0.0));
    if c < PLANTED {
        let heel = smoothstep(0.40, PLANTED, c);
        let lands = 1.0 - smoothstep(0.0, 0.10, c);
        return vec3<f32>(1.0 - 2.0 * c / PLANTED, 0.056 * heel + 0.012 * lands, 0.26 * lands - 0.52 * heel);
    }
    let u = (c - PLANTED) / (1.0 - PLANTED);
    return vec3<f32>(-1.0 + 2.0 * smoothstep(0.0, 1.0, u), mix(0.056, 0.012, u) + 0.05 * sin(u * 3.1416), mix(-0.52, 0.26, smoothstep(0.1, 0.9, u)));
}

/// The arms of somebody who walks, with whatever is in them, and what one does where one stops.
fn walks(was: Pose, trip: Trip) -> Pose {
    var it = was;
    let who = trip.guest.who;
    let go = trip.gait.y;
    let swing = 0.36 * tread(trip.gait.x, 1.0).x;
    let carries = who.y == CUP || who.y == FAN || who.y >= UMBRELLA || who.w == CALL || who.w == SERVE;
    let films = who.w == FILM || who.y == PHONE;
    let right = select(select(vec4<f32>(0.08 - swing, 0.10, 0.34 - 0.16 * swing, 0.12), LOW, films), it.right, carries);
    let left = select(vec4<f32>(0.08 + swing, 0.10, 0.34 + 0.16 * swing, 0.12), it.left, who.y == UMBRELLA || who.y == TOOLS);
    it.right = mix(it.right, right, go);
    it.left = mix(it.left, left, go);
    it.head = mix(it.head, vec4<f32>(it.head.x * 0.6, 0.0, -0.03, 0.0), go);
    it.legs *= 1.0 - go;
    it.feet *= 1.0 - go;
    it.body = mix(it.body, vec4<f32>(0.0, 0.0, 0.0, 0.25 * swing), go);
    it.does.x = select(it.does.x, mix(it.does.x, -1.1, go), films);
    it.does.y *= 1.0 - go;
    it.does.z *= 1.0 - go;
    if trip.stop.x >= 0.0 && !films {
        // A closer look, or a hand that shows what they mean.
        let what = chance(who.x, trip.stop.y % 97.0 + 210.0);
        let does = during(trip.stop.x, 0.22, 0.58, 0.06);
        if what < 0.38 {
            it.head = mix(it.head, vec4<f32>(0.15 * sin(trip.stop.x * 25.0), -0.05, -0.34, 0.0), does);
            it.legs = mix(it.legs, vec4<f32>(0.10, 0.20, 0.0, 0.0), does);
            it.left = mix(it.left, vec4<f32>(0.60, 0.10, 0.42, 0.12), does);
            if !carries {
                it.right = mix(it.right, vec4<f32>(0.60, 0.10, 0.42, 0.12), does);
            }
        } else if what < 0.72 {
            let shows = vec4<f32>(1.34 + 0.05 * sin(trip.stop.x * 40.0), 0.12, 0.10, 0.0);
            if carries {
                it.left = mix(it.left, shows, does);
            } else {
                it.right = mix(it.right, shows, does);
            }
        }
    }
    return it;
}

/// Those who talk take turns: one of them has something to say, with their hands, and the others look at them and nod. Now
/// and then it was a good one.
fn converse(was: Pose, trip: Trip, t: f32) -> Pose {
    var it = was;
    let guest = trip.guest;
    let who = guest.who;
    let seed = guest.talks.w;
    let many = floor(guest.talks.z / 4.0);
    let nth = guest.talks.z - 4.0 * many;
    let turns = t / 3.4 + seed * 31.0;
    let k = floor(turns) % 89.0 + 1.0;
    let u = turns - floor(turns);
    let before = floor(chance(seed, k + 69.0) * many);
    let now = floor(chance(seed, k + 70.0) * many);
    // From one to the next, but not from the last of a round to its first, which is one turn in 89.
    let change = smoothstep(0.0, 0.14, u);
    let says = mix(select(0.0, 1.0, before == nth), select(0.0, 1.0, now == nth), change);
    var aside = 0.0;
    if many > 2.5 {
        // Three stand in a ring and look at the middle of it, and at whoever talks.
        let other = vec2<f32>((before - nth + 3.0) % 3.0, (now - nth + 3.0) % 3.0);
        let there = select(select(vec2<f32>(0.0), vec2<f32>(0.5), other == vec2<f32>(2.0)), vec2<f32>(-0.5), other == vec2<f32>(1.0));
        aside = mix(there.x, there.y, change);
    }
    // On the way one also looks where one is going.
    let looks = mix(1.0 - 0.35 * says * during(u, 0.35, 0.6, 0.1), during(u, 0.12, 0.5 + 0.3 * chance(seed, k + 140.0), 0.1), trip.gait.y);
    it.head.x = mix(it.head.x, clamp(trip.buddy + aside, -1.15, 1.15), looks);
    it.head.y = mix(it.head.y, 0.02, looks);
    let big = mix(0.7, 1.1, chance(who.x, k + 12.0));
    let hand = vec4<f32>(0.62 + 0.20 * big * sin(t * 3.1), 0.30, 1.35 + 0.30 * big * sin(t * 4.3 + who.x * 9.0), 0.10);
    let taken = who.y != 0.0 || who.w == FILM || who.w == CALL || who.w == SERVE;
    let both = select(0.0, 1.0, taken || chance(who.x, k + 25.0) < 0.35);
    if !taken {
        it.right = mix(it.right, hand, says * during(u, 0.08, 0.80, 0.08));
    }
    if who.y != UMBRELLA && who.y != TOOLS {
        it.left = mix(it.left, hand + vec4<f32>(0.0, 0.0, 0.12, 0.0), says * both * during(u, 0.08, 0.80, 0.08));
    }
    it.head.y += 0.05 * sin(t * 4.3) * says - 0.08 * sin(t * 7.5) * (1.0 - says) * during(u, 0.30, 0.55, 0.06);
    let laughs = step(chance(seed, k + 170.0), 0.24) * during(u, 0.60, 0.88, 0.05);
    it.head.y += 0.20 * laughs;
    it.head.z += (0.07 + 0.022 * sin(t * 17.0 + who.x * 9.0)) * laughs * (1.0 - trip.gait.y);
    return it;
}

/// What somebody does with `seen` of their mind on a car, which is that far round to the left, and `passing` if it moves.
/// `films` is how sure somebody with a phone is that this has to be filmed.
fn ways(guest: Guest, t: f32, seen: f32, passing: f32, films: f32, yaw: f32, wild: f32) -> Pose {
    let who = guest.who;
    let r = who.x;
    let way = who.w;
    var it = idle(guest, t);
    // Up between two beats, and down on each.
    let nod = -cos((beats(t) - 0.08 * chance(r, 22.0)) * 6.2832);
    let turn = fract(t / (8.0 + 6.0 * chance(r, 3.0)) + r * 7.0);
    if way == WAVE && who.y == TOOLS {
        let hello = max(during(turn, 0.1, 0.28, 0.04), seen);
        it.right = mix(it.right, signals(r, t), hello);
        it.left = mix(it.left, signals(r, t), hello);
    } else if way == WAVE {
        let hello = max(during(turn, 0.1, 0.28, 0.04), seen);
        it.right = mix(it.right, waves(r, t), hello);
        // The body goes with it a little.
        it.head.w += 0.05 * hello;
        if chance(r, 11.0) < 0.3 {
            it.left = mix(it.left, waves(r, t + 0.3), passing);
            it.legs.z = passing * 0.07 * abs(sin(t * 7.0 + r * 9.0));
        }
    } else if way == DANCE {
        it = dance(who, t);
    } else if way == LIE {
        // Up on the elbows, or all the way.
        let up = max(seen, during(turn, 0.1, 0.3, 0.06));
        let foot = 0.5 + 0.5 * sin(t * 0.5 + r * 30.0);
        it.head = mix(vec4<f32>(0.0, 0.35, 1.32, 0.0), vec4<f32>(0.0, 0.0, 0.42, 0.0), up);
        it.right = mix(RESTS, PROPS, up);
        it.left = mix(select(RESTS, vec4<f32>(0.1, 0.35, 0.1, 0.0), chance(r, 12.0) < 0.4), PROPS, up);
        it.legs = vec4<f32>(1.52, 0.05, 0.0, 0.0);
        it.feet = vec4<f32>(0.75, 1.35, 0.0, 0.0) * mix(step(0.4, chance(r, 13.0)), 1.0, up) + vec4<f32>(0.0, 0.0, 0.06, 0.12) * foot;
        it.body = vec4<f32>(0.0, 0.0, 1.0, 0.0);
        let hello = seen * step(chance(r, 14.0), 0.5);
        it.right = mix(it.right, waves(r, t), hello);
    } else if way == LEAN {
        it.head.z = 0.17;
        it.head.y = -0.05 + 0.07 * nod;
        it.legs = vec4<f32>(0.17, 0.0, 0.0, 0.0);
        it.feet = vec4<f32>(0.0, 0.0, 0.62, 1.32);
        let pocket = chance(r, 4.0) < 0.5 || who.y == CUP;
        it.right = select(select(vec4<f32>(0.42, 0.10, 1.62, 0.95), POCKET, pocket), it.right, who.y == CUP);
        it.left = select(vec4<f32>(0.34, 0.10, 1.50, 0.95), POCKET, pocket);
    } else if way == NOD {
        it.head.y = 0.10 + 0.10 * nod;
        if who.y == CUP {
            it.left = POCKET;
        } else {
            it.right = vec4<f32>(0.42, 0.10, 1.62, 0.95);
            it.left = vec4<f32>(0.34, 0.10, 1.50, 0.95);
        }
        it.legs = vec4<f32>(0.07 - 0.06 * nod, 0.14 - 0.12 * nod, 0.0, it.legs.w);
    } else if way == FILM || (way == 0.0 && who.y == PHONE) {
        it = photo(it, guest, t, films, min(seen, films) * yaw);
    } else if way == SPY {
        it.right = fitted(SPIES, guest);
        it.left = it.right;
        it.head = vec4<f32>(0.10 * sin(t * 0.7 + r * 5.0), 0.0, 0.03, 0.0);
        it.body.y = mix(0.45 * sin(t * 0.33 + r * 40.0), clamp(yaw * 0.8, -0.55, 0.55), seen);
    } else if way == CALL {
        it.right = fitted(CALLS, guest);
        it.left = mix(POCKET, vec4<f32>(0.75 + 0.2 * sin(t * 3.1), 0.45, 1.3 + 0.3 * sin(t * 4.3 + r), 0.1), during(turn, 0.1, 0.6, 0.05));
        it.head.w = -0.05;
        it.body.y = 0.35 * sin(t * 0.4 + r * 30.0);
    } else if way == RAVE {
        let pump = cheer(r, t, 0.25 + 0.75 * wild);
        it = mixed(it, pump, passing);
    } else if way == SIT {
        let swing = 0.10 * sin(t * 1.7 + r * 20.0);
        it.legs = vec4<f32>(1.48, 1.40, 0.0, 0.0);
        it.feet = vec4<f32>(0.0, -swing, 0.0, swing);
        it.body.z = 1.0;
        it.head.z = 0.02;
        if who.y == 0.0 {
            it.right = mix(KNEE, waves(r, t), seen * step(chance(r, 14.0), 0.6));
        }
        it.left = KNEE;
    } else if way == LOUNGE {
        // All the way back in a deck chair, with the heels on the bar in front.
        it.legs = vec4<f32>(1.80, 0.32, 0.0, 0.0);
        it.feet = vec4<f32>(0.0, 0.0, 0.05, 0.10) * (0.5 + 0.5 * sin(t * 0.5 + r * 30.0));
        it.body.z = 1.0;
        it.head = vec4<f32>(it.head.x * 0.5, -0.44, 0.65, 0.0);
        let belly = BELLY + vec4<f32>(6.0, 0.0, -3.0, 0.0) * (guest.build.w - 0.0825);
        it.left = select(belly, RESTS, chance(r, 12.0) < 0.4);
        if who.y == 0.0 {
            it.right = mix(belly, waves(r, t), seen * step(chance(r, 14.0), 0.5));
        }
    } else if way == PLAY {
        // One pull after the other. Most of them bring nothing, and some people show it.
        let pulls = t / (6.0 + 3.0 * r) + r * 17.0;
        let k = floor(pulls);
        let u = fract(pulls);
        let press = during(u, 0.04, 0.14, 0.04);
        let after = during(u, 0.46, 0.80, 0.05);
        let luck = chance(r, k + 20.0);
        let won = after * step(0.80, luck);
        let lost = after * step(luck, 0.36);
        it.legs = vec4<f32>(1.48, 1.40, 0.0, 0.0);
        it.body.z = 1.0;
        it.head = vec4<f32>(it.head.x * 0.25, -0.10 + 0.08 * press + 0.25 * won - 0.30 * lost, -0.10 + 0.14 * won - 0.08 * lost, 0.0);
        it.right = mix(vec4<f32>(0.78, 0.12, 0.95, 0.15), vec4<f32>(1.05, 0.06, 0.42, 0.10), press);
        it.right = mix(it.right, vec4<f32>(2.7 + 0.25 * sin(t * 9.0), -0.35, 0.5, 0.0), won);
        it.left = mix(KNEE, vec4<f32>(2.7 - 0.25 * sin(t * 9.0), -0.35, 0.5, 0.0), won);
        it.right = mix(it.right, vec4<f32>(2.84, -0.81, 1.91, 1.51), lost);
        it.left = mix(it.left, vec4<f32>(2.84, -0.81, 1.91, 1.51), lost);
    } else if way == POLISH {
        let up = during(turn, 0.55, 0.78, 0.06);
        it.left = mix(vec4<f32>(0.62, 0.10, 1.55, 0.60), vec4<f32>(1.16, 0.00, 1.55, 0.10), up);
        it.right = mix(vec4<f32>(0.72 + 0.07 * sin(t * 5.0), 0.12 + 0.06 * cos(t * 5.0), 1.50, 0.72), vec4<f32>(0.45, 0.14, 1.45, 0.45), up);
        it.head = vec4<f32>(mix(it.head.x, 0.18, up), mix(-0.12, 0.22, up), it.head.z, 0.05 * up);
    } else if way == SERVE {
        it.right = vec4<f32>(0.60, 0.60, 2.38, -0.10);
        it.left = vec4<f32>(-0.40, 0.30, 1.35, 1.1);
    } else if way == PUTT {
        it = putt(t);
    }
    if who.y == UMBRELLA {
        it.left = SHELTERS;
    }
    return it;
}

fn stance(trip: Trip, t: f32) -> Pose {
    let guest = trip.guest;
    let r = guest.who.x;
    let way = guest.who.w;
    let low = way == LIE || way == SIT || way == PLAY || way == LOUNGE;
    let s = sin(guest.place.w);
    let c = cos(guest.place.w);
    // The car comes by.
    let to = crowd.car.xyz + crowd.pace.xyz * clamp(t - crowd.pace.w, 0.0, 1.0) - guest.place.xyz;
    let away = length(to.xz);
    let reach = crowd.car.w * (0.6 + 0.4 * chance(r, 16.0));
    let near = 1.0 - smoothstep(reach * 0.75, reach + 0.01, away);
    // Whoever only stands there or comes on foot gets a look now and then, a longer one from close by.
    let moves = smoothstep(0.0, 0.7, t - crowd.eyes.w - 0.4 * chance(r, 17.0));
    let passing = near * select(1.0 - moves, moves, crowd.eyes.z > 0.5);
    let glance = during(fract(t / (9.0 + 5.0 * chance(r, 17.0)) + r * 5.0), 0.06, 0.22 + 0.16 * (1.0 - smoothstep(3.0, 9.0, away)), 0.05);
    let here = guest.place.z >= crowd.here.x && guest.place.z <= crowd.here.y && (crowd.spot.w == 0.0 || distance(guest.place.xz, crowd.spot.xz) < crowd.spot.w);
    let snaps = way == FILM || guest.who.y == PHONE;
    // Whoever has a phone films what the others are glad about, from the first lamp on.
    var films = passing;
    let own = t - crowd.mood.y - 0.35 * chance(r, 9.0);
    if snaps && here && (crowd.mood.x == READY || crowd.mood.x == CHEER) {
        let ends = select(5.0, cheers(r, crowd.mood.z), crowd.mood.x == CHEER);
        films = max(films, max(smoothstep(0.0, 0.4, own), step(0.5, crowd.mood.w)) * (1.0 - smoothstep(ends, ends + 0.5, own)));
    }
    let seen = max(max(passing, near * glance), select(0.0, near * films, snaps));
    let round = clamp(atan2(-(to.x * c - to.z * s), -(to.x * s + to.z * c)), -1.35, 1.35);
    let wild = clamp(crowd.near.y * 2.0, 0.0, 1.0);
    var it = ways(guest, t, seen, passing, films, round, wild);
    if guest.goes.z > 0.0 {
        it = walks(it, trip);
    }
    if guest.talks.z > 0.0 {
        it = converse(it, trip, t);
    }
    let own_way = it;
    // What somebody is busy with goes first.
    let free = 1.0 - it.does.z;
    it.head.x = mix(it.head.x, round - it.body.y, seen * free);
    if !low {
        it.head.y = mix(it.head.y, clamp(atan2(to.y - 0.6, away + 0.5), -0.6, 0.4), seen * free);
    }
    if here {
        // Nobody turns the head at the same moment.
        let late = 0.3 * chance(r, 8.0);
        let begun = smoothstep(0.0, 0.45, t - crowd.eyes.y - late);
        let ball = crowd.ball.xyz + crowd.drift.xyz * clamp(t - crowd.drift.w, 0.0, 1.5) - guest.place.xyz;
        let gone = length(ball.xz);
        // Whoever has a car right in front of them has no eyes for a ball further away.
        let looks = free * select(1.0 - begun, begun, crowd.eyes.x > 0.5) * mix(1.0, step(gone, away), seen) * (1.0 - smoothstep(crowd.ball.w * 0.8, crowd.ball.w, gone));
        // Whoever has it behind them does not twist their neck.
        let yaw = clamp(atan2(-(ball.x * c - ball.z * s), -(ball.x * s + ball.z * c)), -1.35, 1.35);
        it.head.x = mix(it.head.x, yaw - it.body.y, looks);
        it.head.y = mix(it.head.y, clamp(atan2(ball.y - 1.5, gone + 0.5), -0.6, 0.4), looks);
        let since = t - crowd.mood.y;
        let much = crowd.mood.z;
        let before = it;
        // A phone at the ear or something in one hand leaves the other one to be glad with, but not to clap.
        let single = way == CALL || guest.who.y == TOOL;
        if crowd.mood.x == CHEER {
            // They see it before the band and their own voices are heard, and go on until those are gone.
            if crowd.mood.w > 0.0 {
                // Their arms are still up from the lamps.
                it = mixed(it, ready(r, 3.0 + since, 1.0), 1.0 - smoothstep(0.22, 0.5, own));
                if single {
                    it.left = before.left;
                }
            }
            it = mixed(it, cheer(r, t, much), during(own, 0.0, cheers(r, much), 0.22));
        } else if crowd.mood.x == OOH {
            it = mixed(it, ooh(r, own), during(own, 0.0, 1.5 + 0.8 * chance(r, 10.0), 0.16));
        } else if crowd.mood.x == CLAP {
            it = mixed(it, clap(r, t), during(own, 0.0, 2.2 + 2.0 * chance(r, 10.0), 0.25));
        } else if crowd.mood.x == READY {
            it = mixed(it, ready(r, since, much), during(own, 0.0, 3.0, 0.3));
        }
        // Some things one doesn't put down for that.
        let carries = way == SERVE || guest.who.y == TOOLS;
        if way == SPY || snaps || single || carries {
            it.right = before.right;
            it.does = before.does;
        }
        if way == SPY || snaps || carries || guest.who.y == UMBRELLA || (single && (crowd.mood.x != CHEER || applauds(r, much))) {
            it.left = before.left;
        }
        if carries {
            // They don't bend over it either.
            it.legs = before.legs;
            it.head.y = max(it.head.y, -0.08);
            it.head.z = max(it.head.z, before.head.z);
        }
        // Nobody hops with something before the eyes.
        it = mixed(it, before, select(0.0, smoothstep(-0.6, 0.0, before.does.x), way == SPY || snaps));
        if low {
            it.legs = before.legs;
            it.feet = before.feet;
            it.body = before.body;
            it.head.z = select(min(before.head.z, 0.45), before.head.z, way == LOUNGE);
            it.head.y = select(it.head.y, before.head.y, way == LOUNGE);
        }
        if way == PUTT {
            it = before;
        }
    }
    // What is before the eyes or at the ear goes where the head goes, and so do both arms.
    let held = select(smoothstep(-0.6, 0.0, it.does.x), 1.0, way == SPY || way == CALL);
    if way == SPY || way == CALL || snaps {
        // No further than shoulders turn over the hips.
        it.head.x = mix(it.head.x, clamp(it.head.x, -0.8, 0.8), held);
        it.body.w = 0.67 * it.head.x * held;
        it.head.y *= 1.0 - 0.7 * held;
    }
    if guest.who.y == CUP && it.does.z > 0.0 {
        let sip = it.does.z;
        it.head.x *= 1.0 - 0.8 * sip;
        it.head.y = mix(it.head.y, -0.06, sip);
        it.does.x = -0.5 * sip;
        it.right = mix(it.right, sips(guest, it), sip);
    }
    // Too close: a step back with the hands up, until it is gone.
    let quick = dot(crowd.pace.xz, crowd.pace.xz);
    let soon = -dot(to.xz, crowd.pace.xz) / max(quick, 1.0);
    let gap = length(to.xz + crowd.pace.xz * soon);
    let scare = (1.0 - smoothstep(crowd.near.x * 0.65, crowd.near.x + 0.01, gap)) * smoothstep(8.0, 18.0, sqrt(quick))
        * smoothstep(-1.5, -0.1, soon) * (1.0 - smoothstep(0.4, 0.9, soon));
    if scare > 0.0 && way != PUTT {
        it.right = mix(it.right, SHIELDS, scare * yields(guest.who));
        it.left = mix(it.left, SHIELDS, select(scare, 0.0, guest.who.y == UMBRELLA || guest.who.y == TOOLS));
        it.head.z += 0.22 * scare * (1.0 - it.body.z);
        if !low && way != LEAN {
            it.body.x += 0.7 * scare;
            it.feet += vec4<f32>(0.45, 0.35, -0.35, 0.2) * scare * (1.0 - scare) * 3.0;
        }
    }
    // Feet that are on their way stay on it, whatever there is to see.
    it.legs = mix(it.legs, own_way.legs, trip.gait.y);
    it.feet = mix(it.feet, own_way.feet, trip.gait.y);
    return it;
}

/// The right arm of whoever has the straw of their cup in the mouth, however long their arms are and wherever their head is.
fn sips(guest: Guest, it: Pose) -> vec4<f32> {
    // From the shoulder to the lips, as they are in `placed`.
    let twist = it.head.x * 0.33 + it.body.w;
    let lips = around_y(around_z(around_x(LIPS * guest.who.z, it.head.y), -it.head.w), it.head.x - twist) + vec3<f32>(-guest.build.z, 0.05, 0.0);
    // The end of the straw, from the elbow. How far the elbow bends says how far that is from the shoulder.
    let straw = around_x(STRAW, it.does.x) - vec3<f32>(0.0, guest.limbs.y, 0.0);
    let arm = guest.limbs.x;
    let along = (dot(straw, straw) + arm * arm - dot(lips, lips)) / (2.0 * arm);
    let bend = -acos(clamp(along / length(straw.yz), -1.0, 1.0)) - atan2(straw.z, straw.y);
    // Wide shoulders need more of a turn to get there.
    let turn = 0.85 + 4.0 * (guest.build.z - 0.235);
    let there = around_y(around_x(straw, bend), turn) - vec3<f32>(0.0, arm, 0.0);
    let up = asin(clamp(lips.z / length(there.yz), -1.0, 1.0)) - atan2(there.z, there.y);
    let out = atan2(lips.y, lips.x) - atan2(around_x(there, up).y, there.x);
    return vec4<f32>(turned(up), turned(out), turned(bend), turn);
}

/// How far the right hand goes up to protect somebody, with whatever is in it.
fn yields(who: vec4<f32>) -> f32 {
    return select(select(1.0, 0.4, who.w == FILM || who.w == SPY), 0.0, who.y >= TOOL);
}

// Turns around an axis, the same way as `Quat::from_rotation_x` and so on.
fn around_x(p: vec3<f32>, a: f32) -> vec3<f32> {
    let s = sin(a);
    let c = cos(a);
    return vec3<f32>(p.x, p.y * c - p.z * s, p.y * s + p.z * c);
}

fn around_y(p: vec3<f32>, a: f32) -> vec3<f32> {
    let s = sin(a);
    let c = cos(a);
    return vec3<f32>(p.x * c + p.z * s, p.y, p.z * c - p.x * s);
}

fn around_z(p: vec3<f32>, a: f32) -> vec3<f32> {
    let s = sin(a);
    let c = cos(a);
    return vec3<f32>(p.x * c - p.y * s, p.x * s + p.y * c, p.z);
}

/// The same with the cosine and the sine of the angle.
fn bent_x(p: vec3<f32>, a: vec2<f32>) -> vec3<f32> {
    return vec3<f32>(p.x, p.y * a.x - p.z * a.y, p.y * a.y + p.z * a.x);
}

fn bent_z(p: vec3<f32>, a: vec2<f32>) -> vec3<f32> {
    return vec3<f32>(p.x * a.x - p.y * a.y, p.x * a.y + p.y * a.x, p.z);
}

/// Where a corner of this joint is now, seen from where they stand.
fn placed(at: vec3<f32>, which: u32, trip: Trip, pose: Pose, t: f32) -> vec3<f32> {
    var joint = which;
    let guest = trip.guest;
    let limbs = guest.limbs;
    var p = at;
    if joint == 17u {
        // The ball of whoever putts, on the ground.
        let ball = putted(fract(t / PUTTS) * PUTTS);
        p += vec3<f32>(ball.x, 0.055, ball.y - 0.52);
        return around_y(p, guest.place.w);
    }
    if joint == 8u && guest.who.y == CUP {
        // The only wrist that bends, or the cup would lie on its side at the mouth.
        p = around_x(p, pose.does.x);
    }
    var held = vec3<f32>(0.0);
    if joint == 15u || joint == 16u {
        // A phone and its light, from the palm of the right hand. Only their tilt is their own: there is no wrist, and the
        // screen has to be in front of the eyes.
        if joint == 15u {
            let middle = vec3<f32>(-0.04, 0.09, -0.03);
            p = middle + (p - middle) * pose.does.y;
        }
        held = around_x(p, pose.does.x);
        p = vec3<f32>(0.0, -0.06, 0.0);
        joint = 8u;
    }
    // Thigh and knee of both legs. The hips are as high as the longer one of them makes them, or near the ground.
    let left = pose.legs.xy + pose.feet.xy;
    let right = pose.legs.xy + pose.feet.zw;
    let high = max(
        max(limbs.z * cos(left.x) + limbs.w * cos(left.x - left.y), limbs.z * cos(right.x) + limbs.w * cos(right.x - right.y)),
        0.05,
    );
    let planted = stands(guest.who.w);
    var hips = vec3<f32>(pose.legs.w, high, 0.0);
    var roll = 0.0;
    var half = vec3<f32>(guest.build.w, 0.0, 0.0);
    var feet = vec3<f32>(0.0);
    // Where each foot is in its step, the left one first: its toes last.
    var steps = array<vec4<f32>, 2>(STILL, STILL);
    if planted {
        // The hip over the leg that carries is the higher one.
        roll = clamp(pose.legs.w * 1.9, -0.13, 0.13);
        half = guest.build.w * vec3<f32>(cos(pose.body.y), roll, -sin(pose.body.y));
        feet = spots(guest.who.x);
        feet.x += guest.build.w + 0.07 * (limbs.z + limbs.w);
        let long = (limbs.z + limbs.w) * (limbs.z + limbs.w) * 0.997;
        if trip.gait.y > 0.0 {
            let go = trip.gait.y;
            feet = mix(feet, vec3<f32>(guest.build.w + 0.012, 0.0, 0.08), go);
            let far = 0.5 * PLANTED * STRIDE * (limbs.z + limbs.w);
            for (var i = 0; i < 2; i++) {
                let step = tread(trip.gait.x, f32(i) * 2.0 - 1.0) * go;
                steps[i] = vec4<f32>(-sin(trip.gait.z) * step.x * far, step.y, -cos(trip.gait.z) * step.x * far, step.z);
            }
            // Knees that never are quite straight, or they would go up and down with every step.
            hips.y = min(hips.y, mix(high, sqrt(max(long - far * far, 0.01)) + 0.035, go));
        }
        // As high as both feet let them be, which stay where they are.
        let gap = vec2<f32>(feet.x - half.x, feet.y - half.z);
        let a = vec2<f32>(-gap.x - hips.x, -gap.y) + steps[0].xz;
        let b = vec2<f32>(gap.x - hips.x, gap.y) + steps[1].xz;
        hips.y = min(hips.y, min(sqrt(max(long - dot(a, a), 0.01)) + half.y + steps[0].y, sqrt(max(long - dot(b, b), 0.01)) - half.y + steps[1].y));
    }
    let ground = guest.build.x - limbs.z - limbs.w + pose.legs.z;
    if joint >= 9u && joint < 15u && planted {
        // A leg from the hip to where the foot is. Only a foot that is lifted leaves its place.
        let right_one = (joint & 1u) == 0u;
        let side = select(-1.0, 1.0, right_one);
        let leg = select(left, right, right_one);
        let hip = hips + side * half;
        let step = steps[select(0, 1, right_one)];
        let ankle = step.xyz + vec3<f32>(
            side * feet.x,
            high - limbs.z * cos(leg.x) - limbs.w * cos(leg.x - leg.y),
            side * feet.y - limbs.z * (sin(leg.x) - sin(pose.legs.x)) - limbs.w * (sin(leg.x - leg.y) - sin(pose.legs.x - pose.legs.y)),
        );
        if joint >= 13u {
            p = around_y(around_x(p, step.w), -side * feet.z) + ankle;
        } else {
            let ahead = 0.5 * (pose.body.y - side * feet.z);
            let to = around_y(ankle - hip, -ahead);
            let down = length(to.xy);
            let far = clamp(length(to), abs(limbs.z - limbs.w) + 0.02, (limbs.z + limbs.w) * 0.9999);
            // Every bend as its cosine and its sine, so that no angle has to be found and taken apart again.
            let bent = clamp((far * far - limbs.z * limbs.z - limbs.w * limbs.w) / (2.0 * limbs.z * limbs.w), -1.0, 1.0);
            let knee = vec2<f32>(bent, sqrt(1.0 - bent * bent));
            if joint >= 11u {
                p = bent_x(p, vec2<f32>(knee.x, -knee.y)) - vec3<f32>(0.0, limbs.z, 0.0);
            }
            let lies = vec2<f32>(down, -to.z);
            let more = vec2<f32>(limbs.z + limbs.w * knee.x, limbs.w * knee.y);
            let thigh = normalize(vec2<f32>(lies.x * more.x - lies.y * more.y, lies.y * more.x + lies.x * more.y));
            let out = vec2<f32>(-to.y, to.x) / down;
            p = around_y(bent_z(bent_x(p, thigh), out), ahead) + hip;
        }
        p += vec3<f32>(0.0, ground, pose.body.x);
        return around_y(p, guest.place.w);
    }
    if joint >= 9u && joint < 15u {
        // Legs: thigh, shin and foot, left before right.
        let side = select(-1.0, 1.0, (joint & 1u) == 0u);
        let leg = select(left, right, side > 0.0);
        if joint >= 13u {
            let level = (leg.y - leg.x) * (1.0 - pose.body.z);
            p = around_x(p, level) - vec3<f32>(0.0, limbs.w, 0.0);
        }
        if joint >= 11u {
            p = around_x(p, -leg.y) - vec3<f32>(0.0, limbs.z, 0.0);
        }
        p = around_z(around_x(p, leg.x), side * 0.07) + vec3<f32>(side * guest.build.w, 0.0, 0.0);
    } else if joint >= 1u {
        // A third of a look is in the shoulders.
        let twist = pose.head.x * 0.33 + pose.body.w;
        if joint == 2u {
            p = around_y(around_z(around_x(p * guest.who.z, pose.head.y), -pose.head.w), pose.head.x - twist) + vec3<f32>(0.0, guest.build.y, 0.0);
        } else if joint >= 3u && joint < 9u {
            // Arms: upper arm, forearm and hand.
            let side = select(1.0, -1.0, (joint & 1u) == 1u);
            let arm = select(pose.left, pose.right, side > 0.0);
            if joint >= 7u {
                p.y -= limbs.y;
            }
            if joint >= 5u {
                p = around_y(around_x(p, arm.z), side * arm.w) - vec3<f32>(0.0, limbs.x, 0.0);
            }
            p = around_z(around_x(p, arm.x), side * arm.y) + vec3<f32>(side * guest.build.z, guest.build.y - 0.05, 0.0);
            p += held;
        }
        if joint >= 3u && pose.does.w != 0.0 {
            // A club and both arms swing from between the shoulders.
            let pivot = vec3<f32>(0.0, guest.build.y - 0.05, 0.0);
            p = around_z(p - pivot, pose.does.w) + pivot;
        }
        p = around_z(around_y(around_x(p, pose.head.z), twist), pose.head.w);
    } else {
        p = around_z(p, roll);
    }
    p = around_y(p, pose.body.y);
    p += hips + vec3<f32>(0.0, ground, pose.body.x);
    return around_y(p, guest.place.w);
}

@compute @workgroup_size(8)
fn work_out(@builtin(global_invocation_id) id: vec3<u32>) {
    let who = id.x;
    if who >= arrayLength(&joints) / JOINTS || crowd.guests[who].build.x == 0.0 {
        return;
    }
    let t = select(globals.time, crowd.clock.y, crowd.clock.y >= 0.0) - crowd.clock.x;
    let trip = under_way(crowd.guests[who], t);
    let pose = stance(trip, t);
    for (var k = 0u; k < JOINTS; k++) {
        // It only turns, moves and scales, so where these four end up says everything.
        let o = placed(vec3<f32>(0.0), k, trip, pose, t);
        let x = placed(vec3<f32>(1.0, 0.0, 0.0), k, trip, pose, t) - o;
        let y = placed(vec3<f32>(0.0, 1.0, 0.0), k, trip, pose, t) - o;
        let z = placed(vec3<f32>(0.0, 0.0, 1.0), k, trip, pose, t) - o;
        joints[who * JOINTS + k] = transpose(mat4x3<f32>(x, y, z, o + trip.guest.place.xyz));
    }
}

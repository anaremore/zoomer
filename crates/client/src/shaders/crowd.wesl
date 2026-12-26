// People who watch, and how they move. The mesh has every limb of everybody hanging from its own joint, and says whose
// it is and which one. Everything else is worked out here, so that a crowd costs the processor nothing.
// See `crowd.rs`, and `people/rig.rs` for the joints.

struct Guest {
    /// Where the feet are, and which way it looks.
    place: vec4<f32>,
    /// The height of the hips, then of the neck above them, half of the shoulders, and half of the hips.
    build: vec4<f32>,
    /// Upper arm, forearm, thigh, shin.
    limbs: vec4<f32>,
    /// A number of its own, what it has in its hand, the size of its head, and how it spends the time.
    who: vec4<f32>,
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
    /// Whether they look, and since when.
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

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> crowd: Crowd;

const CHEER: f32 = 1.0;
const OOH: f32 = 2.0;
const CLAP: f32 = 3.0;
const READY: f32 = 4.0;

const CUP: f32 = 1.0;
const FAN: f32 = 2.0;
const PHONE: f32 = 3.0;
const UMBRELLA: f32 = 4.0;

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

/// The arms of somebody who films, of one who looks through binoculars, and of one with a phone at the ear.
const FILMS: vec4<f32> = vec4<f32>(1.39, -0.34, 1.34, 0.82);
const SPIES: vec4<f32> = vec4<f32>(2.24, -0.51, 1.34, 1.72);
const CALLS: vec4<f32> = vec4<f32>(2.10, -0.82, 2.17, 1.10);
/// The other ones: under an umbrella, behind the head, on the knee, on the ground behind, in a pocket, and in front of the face.
const SHELTERS: vec4<f32> = vec4<f32>(0.36, 0.45, 2.08, 0.36);
const RESTS: vec4<f32> = vec4<f32>(3.25, -0.36, 1.88, 0.92);
const KNEE: vec4<f32> = vec4<f32>(0.41, 0.35, 1.29, 0.79);
const PROPS: vec4<f32> = vec4<f32>(-0.52, 0.39, 0.45, 0.9);
const POCKET: vec4<f32> = vec4<f32>(-0.42, 0.36, 1.18, 0.80);
const SHIELDS: vec4<f32> = vec4<f32>(1.17, 0.70, 1.33, -0.10);

/// How somebody stands.
struct Pose {
    /// Of each arm: how far forward, out to the side (less than 0 once it points up), the bend of the elbow, and how far the forearm turns in.
    right: vec4<f32>,
    left: vec4<f32>,
    /// Which way the head looks and how far up, how far back the body leans, and to which side.
    head: vec4<f32>,
    /// How far forward the thighs are, the bend of the knees, how high off the ground, and how far to the side.
    legs: vec4<f32>,
    /// How much more of the first two for the left leg, then for the right one.
    feet: vec4<f32>,
    /// How far back somebody has stepped, which way they turned, and whether they lie or sit there with their toes up.
    body: vec4<f32>,
}

/// A corner of the mesh, and which way it faces.
struct Corner {
    at: vec3<f32>,
    normal: vec3<f32>,
}

fn mixed(a: Pose, b: Pose, share: f32) -> Pose {
    return Pose(mix(a.right, b.right, share), mix(a.left, b.left, share), mix(a.head, b.head, share), mix(a.legs, b.legs, share), mix(a.feet, b.feet, share), mix(a.body, b.body, share));
}

fn chance(seed: f32, k: f32) -> f32 {
    return fract(sin(seed * 91.7 + k * 12.9898) * 4375.85);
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

fn idle(who: vec4<f32>, t: f32) -> Pose {
    let r = who.x;
    let breath = sin(t * (1.6 + 0.5 * r) + r * 40.0);
    let weight = sin(t * (0.45 + 0.3 * chance(r, 1.0)) + r * 50.0);
    let glance = clamp(sin(t * (0.35 + 0.3 * chance(r, 2.0)) + r * 60.0) * 2.5, -1.0, 1.0);
    let hang = vec4<f32>(0.06 + breath * 0.02, 0.16 + breath * 0.015, 0.24, 0.0);
    var it = Pose(hang, hang, vec4<f32>(glance * 0.42, breath * 0.02, breath * 0.014, weight * 0.025), vec4<f32>(0.0, 0.0, 0.0, weight * 0.035), STILL, STILL);
    // What somebody does now and then, each at a time of its own.
    let turn = fract(t / (8.0 + 6.0 * chance(r, 3.0)) + r * 7.0);
    if who.y == CUP {
        let sip = during(turn, 0.1, 0.24, 0.05);
        it.right = mix(vec4<f32>(0.25, 0.14, 1.35, 0.25), vec4<f32>(1.37, 1.09, 1.98, -0.30), sip);
        it.head.y += sip * 0.16;
        it.head.x *= 1.0 - sip;
    } else if who.y == FAN {
        let hot = during(turn, 0.1, 0.7, 0.05);
        it.right = mix(vec4<f32>(0.15, 0.14, 0.9, 0.2), vec4<f32>(0.73, 0.54, 2.10 + 0.22 * sin(t * 13.0), 0.12), hot);
        it.head.y += hot * 0.08;
    } else if who.y == PHONE {
        let shot = during(turn, 0.15, 0.55, 0.05);
        it.right = mix(vec4<f32>(0.2, 0.12, 1.5, 0.35), vec4<f32>(1.39, -0.34, 1.34, 0.82), shot);
        it.left = mix(it.left, vec4<f32>(1.39, -0.34, 1.34, 0.82), shot);
        it.head.x *= 1.0 - shot;
    } else if who.w == 0.0 {
        let habit = chance(r, 4.0);
        if habit < 0.22 {
            // Arms folded.
            it.right = vec4<f32>(0.42 + breath * 0.02, 0.10, 1.62, 0.95);
            it.left = vec4<f32>(0.34 + breath * 0.02, 0.10, 1.50, 0.95);
        } else if habit < 0.40 {
            // A hand on the hip.
            it.left = vec4<f32>(-0.35, 0.75, 1.25, 1.0);
        } else if habit < 0.60 {
            // Waves to somebody.
            let hello = during(turn, 0.1, 0.32, 0.04);
            it.right = mix(it.right, vec4<f32>(2.90, -0.45 + 0.28 * sin(t * 9.0), 0.30, 0.0), hello);
        }
    }
    return it;
}

fn cheer(r: f32, t: f32, much: f32) -> Pose {
    let beat = t * (5.6 + 1.6 * chance(r, 5.0)) + r * 6.0;
    let high = abs(sin(beat));
    let style = chance(r, 6.0);
    // A quiet one only gets applause from most of them.
    if style > 0.15 + much * 1.7 {
        let h = hands(sqrt(high));
        return Pose(h, h, vec4<f32>(0.0, 0.06, 0.03, 0.0), STILL, STILL, STILL);
    }
    let hop = high * (0.05 + 0.24 * much);
    var it = Pose(
        vec4<f32>(2.85 + 0.2 * sin(beat), -0.45, 0.40 - 0.3 * high, 0.0),
        vec4<f32>(2.85 + 0.2 * sin(beat + 0.7), -0.45, 0.40 - 0.3 * high, 0.0),
        vec4<f32>(0.0, 0.22, 0.08, 0.05 * sin(beat * 0.5)),
        vec4<f32>(0.42, 0.84, 0.0, 0.0) * (1.0 - high) * (0.4 + 0.6 * much) + vec4<f32>(0.0, 0.0, hop, 0.0),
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
    return Pose(arm, arm, vec4<f32>(shake, 0.10 - 0.35 * smoothstep(0.7, 1.1, t), 0.10 - 0.2 * smoothstep(0.7, 1.1, t), 0.0), vec4<f32>(0.22, 0.44, 0.0, 0.0), STILL, STILL);
}

fn clap(r: f32, t: f32) -> Pose {
    let h = hands(sqrt(abs(sin(t * (7.0 + 2.5 * chance(r, 7.0)) + r * 6.0))));
    return Pose(h, h, vec4<f32>(0.0, 0.03, 0.02, 0.03 * sin(t * 3.0 + r * 9.0)), vec4<f32>(0.04, 0.08, 0.0, 0.0), STILL, STILL);
}

/// All together, once for each lamp and twice in between. More of them the more lamps are on.
fn ready(r: f32, t: f32, lamps: f32) -> Pose {
    let apart = sqrt(abs(sin(t * 6.2832)));
    let h = vec4<f32>(2.75, 0.42 - 0.62 * apart, 0.12, 0.0);
    let up = step(r, 0.15 + 0.3 * lamps);
    let low = hands(apart);
    let bend = 0.10 + 0.14 * (1.0 - apart);
    return Pose(mix(low, h, up), mix(low, h, up), vec4<f32>(0.0, 0.05, 0.03, 0.0), vec4<f32>(bend, 2.0 * bend, 0.0, 0.0), STILL, STILL);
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

/// What somebody does with `seen` of their mind on a car, which is that far round to the left.
fn ways(who: vec4<f32>, t: f32, seen: f32, yaw: f32, wild: f32) -> Pose {
    let r = who.x;
    let way = who.w;
    var it = idle(who, t);
    // Up between two beats, and down on each.
    let nod = -cos((beats(t) - 0.08 * chance(r, 22.0)) * 6.2832);
    let turn = fract(t / (8.0 + 6.0 * chance(r, 3.0)) + r * 7.0);
    if way == WAVE {
        let hello = max(during(turn, 0.1, 0.28, 0.04), seen);
        let hand = vec4<f32>(2.90, -0.45 + 0.30 * sin(t * (8.0 + 2.0 * r) + r * 9.0), 0.30, 0.0);
        it.right = mix(it.right, hand, hello);
        if chance(r, 11.0) < 0.4 {
            it.left = mix(it.left, vec4<f32>(2.90, -0.45 - 0.30 * sin(t * (8.0 + 2.0 * r) + r * 9.0), 0.30, 0.0), seen);
            it.legs.z = seen * 0.07 * abs(sin(t * 7.0 + r * 9.0));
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
        it.right = mix(it.right, vec4<f32>(2.70, -0.35 + 0.30 * sin(t * 8.0 + r * 9.0), 0.40, 0.0), hello);
    } else if way == LEAN {
        it.head.z = 0.17;
        it.head.y = -0.05 + 0.07 * nod;
        it.legs = vec4<f32>(0.17, 0.0, 0.0, 0.0);
        it.feet = vec4<f32>(0.0, 0.0, 0.62, 1.32);
        it.right = select(vec4<f32>(0.42, 0.10, 1.62, 0.95), POCKET, chance(r, 4.0) < 0.5);
        it.left = select(vec4<f32>(0.34, 0.10, 1.50, 0.95), POCKET, chance(r, 4.0) < 0.5);
    } else if way == NOD {
        it.head.y = 0.10 + 0.10 * nod;
        it.right = vec4<f32>(0.42, 0.10, 1.62, 0.95);
        it.left = vec4<f32>(0.34, 0.10, 1.50, 0.95);
        it.legs = vec4<f32>(0.07 - 0.06 * nod, 0.14 - 0.12 * nod, 0.0, it.legs.w);
    } else if way == FILM {
        it.right = mix(it.right, FILMS, seen);
        it.left = mix(it.left, select(FILMS, POCKET, chance(r, 15.0) < 0.35), seen);
        it.body.y = seen * yaw * 0.7;
        // Cheers with one hand while the other keeps on filming.
        it.legs.z = seen * wild * 0.10 * abs(sin(t * 7.0 + r * 9.0));
    } else if way == SPY {
        it.right = SPIES;
        it.left = SPIES;
        it.head = vec4<f32>(0.10 * sin(t * 0.7 + r * 5.0), 0.0, 0.03, 0.0);
        it.body.y = mix(0.45 * sin(t * 0.33 + r * 40.0), yaw * 0.8, seen);
    } else if way == CALL {
        it.right = CALLS;
        it.left = mix(POCKET, vec4<f32>(0.75 + 0.2 * sin(t * 3.1), 0.45, 1.3 + 0.3 * sin(t * 4.3 + r), 0.1), during(turn, 0.1, 0.6, 0.05));
        it.head.w = -0.05;
        it.body.y = 0.35 * sin(t * 0.4 + r * 30.0);
    } else if way == RAVE {
        let pump = cheer(r, t, 0.25 + 0.75 * wild);
        it = mixed(it, pump, seen);
    } else if way == SIT {
        let swing = 0.10 * sin(t * 1.7 + r * 20.0);
        it.legs = vec4<f32>(1.48, 1.40, 0.0, 0.0);
        it.feet = vec4<f32>(0.0, -swing, 0.0, swing);
        it.body.z = 1.0;
        it.head.z = 0.02;
        if who.y == 0.0 {
            it.right = mix(KNEE, vec4<f32>(2.90, -0.45 + 0.30 * sin(t * 8.0 + r * 9.0), 0.30, 0.0), seen * step(chance(r, 14.0), 0.6));
        }
        it.left = KNEE;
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
        it.left = mix(vec4<f32>(0.62, 0.10, 1.55, 0.60), vec4<f32>(1.55, 0.05, 0.95, 0.35), up);
        it.right = mix(vec4<f32>(0.72 + 0.07 * sin(t * 5.0), 0.12 + 0.06 * cos(t * 5.0), 1.50, 0.72), vec4<f32>(0.45, 0.14, 1.45, 0.45), up);
        it.head = vec4<f32>(mix(it.head.x, 0.18, up), mix(-0.12, 0.22, up), it.head.z, 0.05 * up);
    } else if way == SERVE {
        it.right = vec4<f32>(0.60, 0.42, 2.38, -0.10);
        it.left = vec4<f32>(-0.40, 0.30, 1.35, 1.1);
    } else if way == PUTT {
        // Back, through, and a look at where it went. It never went in.
        let back = during(turn, 0.45, 0.53, 0.05);
        let through = during(turn, 0.60, 0.70, 0.02);
        let look = during(turn, 0.64, 0.95, 0.05);
        let swing = 0.20 * through - 0.14 * back + 0.02 * sin(t * 4.0) * step(turn, 0.4);
        it.right = vec4<f32>(0.68, -0.34 - swing, 0.05, 0.0);
        it.left = vec4<f32>(0.70, -0.30 + swing, 0.12, 0.0);
        it.head = vec4<f32>(0.9 * look + 0.5 * during(turn, 0.1, 0.25, 0.04), -0.35 + 0.25 * look, -0.26, 0.0);
        it.legs = vec4<f32>(0.14, 0.28, 0.0, 0.0);
    }
    if who.y == UMBRELLA {
        it.left = SHELTERS;
    }
    return it;
}

fn stance(guest: Guest, t: f32) -> Pose {
    let r = guest.who.x;
    let way = guest.who.w;
    let low = way == LIE || way == SIT || way == PLAY;
    let s = sin(guest.place.w);
    let c = cos(guest.place.w);
    // The car comes by.
    let to = crowd.car.xyz + crowd.pace.xyz * clamp(t - crowd.pace.w, 0.0, 1.0) - guest.place.xyz;
    let away = length(to.xz);
    let reach = crowd.car.w * (0.6 + 0.4 * chance(r, 16.0));
    let seen = 1.0 - smoothstep(reach * 0.75, reach + 0.01, away);
    let round = clamp(atan2(-(to.x * c - to.z * s), -(to.x * s + to.z * c)), -1.35, 1.35);
    let wild = clamp(crowd.near.y * 2.0, 0.0, 1.0);
    var it = ways(guest.who, t, seen, round, wild);
    it.head.x = mix(it.head.x, round - it.body.y, seen);
    if !low {
        it.head.y = mix(it.head.y, clamp(atan2(to.y - 0.6, away + 0.5), -0.6, 0.4), seen);
    }
    if guest.place.z >= crowd.here.x && guest.place.z <= crowd.here.y && (crowd.spot.w == 0.0 || distance(guest.place.xz, crowd.spot.xz) < crowd.spot.w) {
        // Nobody turns the head at the same moment.
        let late = 0.3 * chance(r, 8.0);
        let begun = smoothstep(0.0, 0.45, t - crowd.eyes.y - late);
        let ball = crowd.ball.xyz + crowd.drift.xyz * clamp(t - crowd.drift.w, 0.0, 1.5) - guest.place.xyz;
        let gone = length(ball.xz);
        // Whoever has a car right in front of them has no eyes for a ball further away.
        let looks = select(1.0 - begun, begun, crowd.eyes.x > 0.5) * mix(1.0, step(gone, away), seen) * (1.0 - smoothstep(crowd.ball.w * 0.8, crowd.ball.w, gone));
        // Whoever has it behind them does not twist their neck.
        let yaw = clamp(atan2(-(ball.x * c - ball.z * s), -(ball.x * s + ball.z * c)), -1.35, 1.35);
        it.head.x = mix(it.head.x, yaw - it.body.y, looks);
        it.head.y = mix(it.head.y, clamp(atan2(ball.y - 1.5, gone + 0.5), -0.6, 0.4), looks);
        let since = t - crowd.mood.y;
        let much = crowd.mood.z;
        let own = since - 0.35 * chance(r, 9.0);
        let before = it;
        if crowd.mood.x == CHEER {
            // They see it before the band and their own voices are heard, and go on until those are gone.
            let long = (2.0 + 4.0 * much) * (0.7 + 0.6 * chance(r, 10.0));
            it = mixed(it, cheer(r, t, much), during(own, 0.0, long, 0.22));
        } else if crowd.mood.x == OOH {
            it = mixed(it, ooh(r, own), during(own, 0.0, 1.5 + 0.8 * chance(r, 10.0), 0.16));
        } else if crowd.mood.x == CLAP {
            it = mixed(it, clap(r, t), during(own, 0.0, 2.2 + 2.0 * chance(r, 10.0), 0.25));
        } else if crowd.mood.x == READY {
            it = mixed(it, ready(r, since, much), during(own, 0.0, 3.0, 0.3));
        }
        // Some things one doesn't put down for that.
        if way == SPY || way == CALL || (way == FILM && crowd.mood.x != OOH) {
            it.right = before.right;
        }
        if guest.who.y == UMBRELLA {
            it.left = before.left;
        }
        if low {
            it.legs = before.legs;
            it.feet = before.feet;
            it.body = before.body;
            it.head.z = min(before.head.z, 0.45);
        }
    }
    // Too close: a step back with the hands up, until it is gone.
    let quick = dot(crowd.pace.xz, crowd.pace.xz);
    let soon = -dot(to.xz, crowd.pace.xz) / max(quick, 1.0);
    let gap = length(to.xz + crowd.pace.xz * soon);
    let scare = (1.0 - smoothstep(crowd.near.x * 0.65, crowd.near.x + 0.01, gap)) * smoothstep(8.0, 18.0, sqrt(quick))
        * smoothstep(-1.5, -0.1, soon) * (1.0 - smoothstep(0.4, 0.9, soon));
    if scare > 0.0 {
        it.right = mix(it.right, SHIELDS, scale_of(way, scare));
        it.left = mix(it.left, SHIELDS, select(scare, 0.0, guest.who.y == UMBRELLA));
        it.head.z += 0.22 * scare * (1.0 - it.body.z);
        if !low && way != LEAN {
            it.body.x += 0.7 * scare;
            it.feet += vec4<f32>(0.45, 0.35, -0.35, 0.2) * scare * (1.0 - scare) * 3.0;
        }
    }
    return it;
}

fn scale_of(way: f32, scare: f32) -> f32 {
    return select(scare, scare * 0.4, way == FILM || way == SPY);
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

/// Where a corner is now. `whose` is the number of the person and of the joint.
fn placed(at: vec3<f32>, normal: vec3<f32>, whose: vec2<f32>, time: f32) -> Corner {
    let guest = crowd.guests[u32(whose.x + 0.5)];
    var joint = u32(whose.y + 0.5);
    let t = select(time, crowd.clock.y, crowd.clock.y >= 0.0) - crowd.clock.x;
    let pose = stance(guest, t);
    let limbs = guest.limbs;
    var p = at;
    var n = normal;
    if joint == 15u {
        // The light of a phone, for a moment now and then while it is held up.
        let on = step(chance(guest.who.x, f32(u32(t * 7.0) % 211u)), 0.09) * step(1.2, pose.right.x);
        let middle = vec3<f32>(-0.04, -0.14, 0.0);
        p = middle + (p - middle) * on;
        joint = 8u;
    }
    // Thigh and knee of both legs. The hips are as high as the longer one of them makes them, or near the ground.
    let left = pose.legs.xy + pose.feet.xy;
    let right = pose.legs.xy + pose.feet.zw;
    let high = max(
        max(limbs.z * cos(left.x) + limbs.w * cos(left.x - left.y), limbs.z * cos(right.x) + limbs.w * cos(right.x - right.y)),
        0.05,
    );
    if joint >= 9u {
        // Legs: thigh, shin and foot, left before right.
        let side = select(-1.0, 1.0, (joint & 1u) == 0u);
        let leg = select(left, right, side > 0.0);
        if joint >= 13u {
            let level = (leg.y - leg.x) * (1.0 - pose.body.z);
            p = around_x(p, level) - vec3<f32>(0.0, limbs.w, 0.0);
            n = around_x(n, level);
        }
        if joint >= 11u {
            p = around_x(p, -leg.y) - vec3<f32>(0.0, limbs.z, 0.0);
            n = around_x(n, -leg.y);
        }
        p = around_z(around_x(p, leg.x), side * 0.07) + vec3<f32>(side * guest.build.w, 0.0, 0.0);
        n = around_z(around_x(n, leg.x), side * 0.07);
    } else if joint >= 1u {
        // A third of a look is in the shoulders.
        let twist = pose.head.x * 0.33;
        if joint == 2u {
            p = around_y(around_z(around_x(p * guest.who.z, pose.head.y), -pose.head.w), pose.head.x - twist) + vec3<f32>(0.0, guest.build.y, 0.0);
            n = around_y(around_z(around_x(n, pose.head.y), -pose.head.w), pose.head.x - twist);
        } else if joint >= 3u {
            // Arms: upper arm, forearm and hand.
            let side = select(1.0, -1.0, (joint & 1u) == 1u);
            let arm = select(pose.left, pose.right, side > 0.0);
            if joint >= 7u {
                p.y -= limbs.y;
            }
            if joint >= 5u {
                p = around_y(around_x(p, arm.z), side * arm.w) - vec3<f32>(0.0, limbs.x, 0.0);
                n = around_y(around_x(n, arm.z), side * arm.w);
            }
            p = around_z(around_x(p, arm.x), side * arm.y) + vec3<f32>(side * guest.build.z, guest.build.y - 0.05, 0.0);
            n = around_z(around_x(n, arm.x), side * arm.y);
        }
        p = around_z(around_y(around_x(p, pose.head.z), twist), pose.head.w);
        n = around_z(around_y(around_x(n, pose.head.z), twist), pose.head.w);
    }
    p = around_y(p, pose.body.y);
    n = around_y(n, pose.body.y);
    p += vec3<f32>(pose.legs.w, guest.build.x - limbs.z - limbs.w + high + pose.legs.z, pose.body.x);
    return Corner(around_y(p, guest.place.w) + guest.place.xyz, around_y(n, guest.place.w));
}

// People who watch, and how they move. The mesh has every limb of everybody hanging from its own joint, and says whose
// it is and which one. Everything else is worked out here, so that a crowd costs the processor nothing.
// See `palace/crowd.rs`, and `people/rig.rs` for the joints.

struct Guest {
    /// Where the feet are, and which way it looks.
    place: vec4<f32>,
    /// The height of the hips, then of the neck above them, half of the shoulders, and half of the hips.
    build: vec4<f32>,
    /// Upper arm, forearm, thigh, shin.
    limbs: vec4<f32>,
    /// A number of its own, what it has in its hand, and the size of its head.
    who: vec4<f32>,
}

struct Crowd {
    /// What to take from the time to get theirs, and when that stands still (or less than 0).
    clock: vec4<f32>,
    /// What has happened, when, and how much of it.
    mood: vec4<f32>,
    /// Between which two places along the course they have seen it.
    here: vec4<f32>,
    /// What they look at, and how fast it moves, with when it was there.
    ball: vec4<f32>,
    drift: vec4<f32>,
    /// Whether they look, and since when.
    eyes: vec4<f32>,
    guests: array<Guest, 128>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> crowd: Crowd;

const CHEER: f32 = 1.0;
const OOH: f32 = 2.0;
const CLAP: f32 = 3.0;

const CUP: f32 = 1.0;
const FAN: f32 = 2.0;
const PHONE: f32 = 3.0;

/// How somebody stands.
struct Pose {
    /// Of each arm: how far forward, out to the side (less than 0 once it points up), the bend of the elbow, and how far the forearm turns in.
    right: vec4<f32>,
    left: vec4<f32>,
    /// Which way the head looks and how far up, how far back the body leans, and to which side.
    head: vec4<f32>,
    /// The bend of the knees, how high off the ground, and how far to the side.
    legs: vec4<f32>,
}

/// A corner of the mesh, and which way it faces.
struct Corner {
    at: vec3<f32>,
    normal: vec3<f32>,
}

fn mixed(a: Pose, b: Pose, share: f32) -> Pose {
    return Pose(mix(a.right, b.right, share), mix(a.left, b.left, share), mix(a.head, b.head, share), mix(a.legs, b.legs, share));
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

fn idle(who: vec4<f32>, t: f32) -> Pose {
    let r = who.x;
    let breath = sin(t * (1.6 + 0.5 * r) + r * 40.0);
    let weight = sin(t * (0.45 + 0.3 * chance(r, 1.0)) + r * 50.0);
    let glance = clamp(sin(t * (0.35 + 0.3 * chance(r, 2.0)) + r * 60.0) * 2.5, -1.0, 1.0);
    let hang = vec4<f32>(0.06 + breath * 0.02, 0.16 + breath * 0.015, 0.24, 0.0);
    var it = Pose(hang, hang, vec4<f32>(glance * 0.42, breath * 0.02, breath * 0.014, weight * 0.025), vec4<f32>(0.0, 0.0, weight * 0.035, 0.0));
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
    } else {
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
        return Pose(h, h, vec4<f32>(0.0, 0.06, 0.03, 0.0), vec4<f32>(0.0));
    }
    let hop = high * (0.05 + 0.24 * much);
    var it = Pose(
        vec4<f32>(2.85 + 0.2 * sin(beat), -0.45, 0.40 - 0.3 * high, 0.0),
        vec4<f32>(2.85 + 0.2 * sin(beat + 0.7), -0.45, 0.40 - 0.3 * high, 0.0),
        vec4<f32>(0.0, 0.22, 0.08, 0.05 * sin(beat * 0.5)),
        vec4<f32>(0.42 * (1.0 - high) * (0.4 + 0.6 * much), hop, 0.0, 0.0),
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
    return Pose(arm, arm, vec4<f32>(shake, 0.10 - 0.35 * smoothstep(0.7, 1.1, t), 0.10 - 0.2 * smoothstep(0.7, 1.1, t), 0.0), vec4<f32>(0.22, 0.0, 0.0, 0.0));
}

fn clap(r: f32, t: f32) -> Pose {
    let h = hands(sqrt(abs(sin(t * (7.0 + 2.5 * chance(r, 7.0)) + r * 6.0))));
    return Pose(h, h, vec4<f32>(0.0, 0.03, 0.02, 0.03 * sin(t * 3.0 + r * 9.0)), vec4<f32>(0.04, 0.0, 0.0, 0.0));
}

fn stance(guest: Guest, t: f32) -> Pose {
    let r = guest.who.x;
    var it = idle(guest.who, t);
    if guest.place.z < crowd.here.x || guest.place.z > crowd.here.y {
        return it;
    }
    // Nobody turns the head at the same moment.
    let late = 0.3 * chance(r, 8.0);
    let seen = smoothstep(0.0, 0.45, t - crowd.eyes.y - late);
    let looks = select(1.0 - seen, seen, crowd.eyes.x > 0.5);
    let to = crowd.ball.xyz + crowd.drift.xyz * clamp(t - crowd.drift.w, 0.0, 1.5) - guest.place.xyz;
    let s = sin(guest.place.w);
    let c = cos(guest.place.w);
    let side = to.x * c - to.z * s;
    let ahead = -(to.x * s + to.z * c);
    let away = length(to.xz);
    // Whoever has it behind them does not twist their neck.
    let yaw = clamp(atan2(-side, ahead), -1.35, 1.35);
    it.head.x = mix(it.head.x, yaw, looks);
    it.head.y = mix(it.head.y, clamp(atan2(to.y - 1.5, away + 0.5), -0.6, 0.4), looks);
    let since = t - crowd.mood.y;
    let much = crowd.mood.z;
    let own = since - 0.35 * chance(r, 9.0);
    if crowd.mood.x == CHEER {
        // They see it before the band and their own voices are heard, and go on until those are gone.
        let long = (2.0 + 4.0 * much) * (0.7 + 0.6 * chance(r, 10.0));
        it = mixed(it, cheer(r, t, much), during(own, 0.0, long, 0.22));
    } else if crowd.mood.x == OOH {
        it = mixed(it, ooh(r, own), during(own, 0.0, 1.5 + 0.8 * chance(r, 10.0), 0.16));
    } else if crowd.mood.x == CLAP {
        it = mixed(it, clap(r, t), during(own, 0.0, 2.2 + 2.0 * chance(r, 10.0), 0.25));
    }
    return it;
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
    let joint = u32(whose.y + 0.5);
    let t = select(time, crowd.clock.y, crowd.clock.y >= 0.0) - crowd.clock.x;
    let pose = stance(guest, t);
    let limbs = guest.limbs;
    var p = at;
    var n = normal;
    let knee = pose.legs.x;
    if joint >= 9u {
        // Legs: thigh, shin and foot, left before right.
        let side = select(-1.0, 1.0, (joint & 1u) == 0u);
        if joint >= 13u {
            p = around_x(p, knee) - vec3<f32>(0.0, limbs.w, 0.0);
            n = around_x(n, knee);
        }
        if joint >= 11u {
            p = around_x(p, -2.0 * knee) - vec3<f32>(0.0, limbs.z, 0.0);
            n = around_x(n, -2.0 * knee);
        }
        p = around_z(around_x(p, knee), side * 0.07) + vec3<f32>(side * guest.build.w, 0.0, 0.0);
        n = around_z(around_x(n, knee), side * 0.07);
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
    let sink = (1.0 - cos(knee)) * (limbs.z + limbs.w);
    p += vec3<f32>(pose.legs.z, guest.build.x - sink + pose.legs.y, 0.0);
    return Corner(around_y(p, guest.place.w) + guest.place.xyz, around_y(n, guest.place.w));
}

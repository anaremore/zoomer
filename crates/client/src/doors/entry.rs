//! How people get into cars, out of them, and pull others out. Everything is a plain function of seconds, in
//! the car's own space, and fits into the times that `sim::foot` gives it: whoever gets out has control again
//! before their door is shut, and whoever gets in shuts it while they drive off.

use bevy::prelude::*;
use sim::CarKind;

use super::{Door, Way};
use crate::bikes;
use crate::people::{
    Character,
    rig::{ANKLE, Frame, Joint, LEGS, Pose, idle},
    seat, walk,
};

/// Until somebody sits, as in the rules: with nobody in the car, and with a driver to throw out first.
pub const IN: f32 = 0.7;
pub const STEAL: f32 = 1.3;
/// Until a door that somebody closes behind them is shut.
pub const OUT: f32 = 0.70;
/// The driver is let go here, on the clock of whoever steals the car.
pub const FLING: f32 = 0.64;
/// Whoever waits for the server's word does so with the door open.
pub const HOLD: f32 = 0.30;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum What {
    Out,
    In,
    Steal,
}

pub fn part(from: f32, to: f32, t: f32) -> f32 {
    ((t - from) / (to - from)).clamp(0.0, 1.0)
}

pub fn ease(from: f32, to: f32, t: f32) -> f32 {
    let t = part(from, to, t);
    t * t * (3.0 - 2.0 * t)
}

/// Out against its stop, where it gives a little.
fn swing(from: f32, to: f32, t: f32) -> f32 {
    let t = part(from, to, t);
    let back = t - 1.0;
    1.0 + 2.2 * back * back * back + 1.2 * back * back
}

/// Shut, faster and faster.
fn slam(from: f32, to: f32, t: f32) -> f32 {
    1.0 - part(from, to, t).powf(1.7)
}

/// How far the door is open.
pub fn door(what: What, t: f32) -> f32 {
    match what {
        What::Out => swing(0.0, 0.17, t) * slam(0.44, OUT, t),
        What::In => swing(0.11, 0.30, t) * slam(IN - 0.06, IN + 0.20, t),
        What::Steal => swing(0.11, 0.30, t) * slam(STEAL - 0.06, STEAL + 0.20, t),
    }
}

/// A smooth way through points in time, at rest at both ends.
pub fn along<const N: usize>(keys: [(f32, Vec3); N], t: f32) -> Vec3 {
    if t <= keys[0].0 {
        return keys[0].1;
    }
    let Some(i) = keys.windows(2).position(|w| t < w[1].0) else { return keys[N - 1].1 };
    let pace = |i: usize| {
        if i == 0 || i == N - 1 { Vec3::ZERO } else { (keys[i + 1].1 - keys[i - 1].1) / (keys[i + 1].0 - keys[i - 1].0) }
    };
    let ((from, a), (to, b)) = (keys[i], keys[i + 1]);
    let (long, t) = (to - from, (t - from) / (to - from));
    let (t2, t3) = (t * t, t * t * t);
    a * (2.0 * t3 - 3.0 * t2 + 1.0) + pace(i) * long * (t3 - 2.0 * t2 + t) + b * (3.0 * t2 - 2.0 * t3) + pace(i + 1) * long * (t3 - t2)
}

pub fn number<const N: usize>(keys: [(f32, f32); N], t: f32) -> f32 {
    along(keys.map(|(at, v)| (at, Vec3::X * v)), t).x
}

/// Where the places are that somebody goes through, on one side of a car.
#[derive(Clone, Copy)]
pub struct Path {
    side: f32,
    door: Option<Door>,
    hinge: f32,
    /// Half the width of the car.
    wide: f32,
    /// What feet have to be lifted over, and where along the car.
    sill: f32,
    through: f32,
    /// Where one stands beside the open door.
    stand: Vec3,
    /// How much lower this one is than others that drive like it.
    lower: f32,
    /// Sitting: from the character's space to the car's, the limbs, and how large people are in there.
    seat: Transform,
    sitting: Pose,
    frame: Frame,
    /// The hips and both ankles of who sits.
    hips: Vec3,
    feet: [Vec3; 2],
    pub kind: CarKind,
    /// Both grips of a bike. One steps over that, whatever happens to doors.
    grips: Option<[Vec3; 2]>,
    /// How far a bike has fallen over before somebody picks it up, in radians to the right.
    pub lies: f32,
}

/// How far a bike that lies on the road has come up by the hands of whoever gets on it, which have to be
/// there first.
pub fn picked_up(t: f32) -> f32 {
    ease(0.12, 0.34, t)
}

impl Path {
    pub fn new(kind: CarKind, who: &Character, door: Option<Door>, hinge: f32, side: f32, within: Transform) -> Self {
        let (seat, sitting, frame) = seat::seated(kind, who);
        let (seat, lower) = (within * seat, -within.translation.y);
        let places = sitting.places(&frame);
        let at = |j: Joint| seat.transform_point(places[j as usize].translation);
        let hips = at(Joint::Hips);
        let spec = kind.spec();
        let wide = if door.is_some() { hinge + 0.02 } else { spec.half_width * within.scale.x };
        let (sill, through, z) = match &door {
            Some(d) => {
                let sill = d.arch.map_or(d.y.0, |a| a.1);
                let through = (hips.z - 0.2).clamp(d.z.0 + 0.36, (d.z.1 - 0.24).max(d.z.0 + 0.36));
                let z = match d.way {
                    Way::Hinged => d.z.1 + 0.16,
                    Way::Scissor => d.z.1 - 0.05,
                    _ => through + 0.05,
                };
                (sill, through, z)
            }
            None => (seat::over_the_side(kind) * within.scale.x, hips.z - 0.05, hips.z + 0.1),
        };
        Self {
            side,
            door,
            hinge,
            wide,
            sill,
            through,
            stand: Vec3::new(side * (wide + 0.42), 0.0, z),
            lower,
            seat,
            sitting,
            frame,
            hips,
            feet: [at(Joint::FootL), at(Joint::FootR)],
            kind,
            grips: kind.is_bike().then(|| [-1.0, 1.0].map(|side| bikes::grip(kind, side))),
            lies: 0.0,
        }
    }

    /// The same for whoever only wants it on its wheels, to repair it.
    pub fn raises(&self, t: f32) -> (Pose, Transform) {
        self.picks_up(t, self.grips.unwrap_or_default())
    }

    /// Bends down to a bike on its side and pulls it up. A pose from beside it, `t` seconds into getting on.
    fn picks_up(&self, t: f32, grips: [Vec3; 2]) -> (Pose, Transform) {
        let s = self.side;
        let roll = self.lies * (1.0 - picked_up(t));
        let place = Transform::from_xyz(0.0, bikes::lifted(self.kind, roll), 0.0).with_rotation(Quat::from_rotation_z(-roll));
        // It lies at their feet, and they get hold of the handlebars, or it lies on the far side and they
        // step up to it for the saddle.
        let (stands, holds) = if self.lies * s > 0.0 {
            (self.wide + 0.95, grips)
        } else {
            let near = |z: f32| Vec3::new(s * 0.12, self.hips.y - 0.08, z);
            let (ahead, behind) = (near(self.hips.z - 0.32), near(self.hips.z + 0.06));
            (self.wide + 0.05, if s > 0.0 { [behind, ahead] } else { [ahead, behind] })
        };
        let up = picked_up(t);
        let bends = ease(0.0, 0.12, t) * (1.0 - up);
        let away = self.v(stands + (self.wide + 0.42 - stands) * up, 0.0, self.stand.z - 0.25 * (1.0 - up));
        let hips = away + Vec3::Y * (self.standing() - 0.03 - 0.36 * bends);
        let yaw = s * (0.8 + 0.6 * (1.0 - up));
        let mut feet = [away + Vec3::Y * ANKLE; 2];
        for (foot, side) in feet.iter_mut().zip([-1.0, 1.0]) {
            *foot += Quat::from_rotation_y(yaw) * Vec3::new(side * 0.13, 0.0, side * 0.08);
        }
        let mut it = self.body(hips, yaw, (0.1 + 0.85 * bends, 0.0), 1.0, feet);
        let share = ease(0.02, 0.12, t);
        for (side, hold) in [-1.0, 1.0].into_iter().zip(holds) {
            self.hand(&mut it, side, place.transform_point(hold), share);
        }
        it
    }

    /// Between the saddle, at 0, and a place beside the bike, at 1: one leg stays on the ground while the
    /// other one goes over the back. `turned` is how much further than that they look at the bike.
    fn astride(&self, out: f32, turned: f32, [left, right]: [Vec3; 2]) -> (Pose, Transform) {
        let s = self.side;
        let up = self.standing();
        let stand = self.stand + Vec3::Y * up;
        let hips = along([(0.0, self.hips), (0.25, self.hips + self.v(0.05, 0.10, 0.0)), (0.62, self.v(self.wide - 0.06, up * 0.93, self.hips.z + 0.06)), (1.0, stand)], out);
        let yaw = -s * number([(0.0, 0.0), (0.5, 0.45), (1.0, -0.1)], out) + s * turned;
        let lean = number([(0.0, 0.05), (0.35, 0.38), (0.62, 0.42), (1.0, 0.05)], out);
        let size = self.seat.scale.x + (1.0 - self.seat.scale.x) * ease(0.1, 0.8, out);
        let (outer, inner) = (self.foot(true), self.foot(false));
        let ends = self.stand + Vec3::Y * ANKLE;
        let down = self.v(self.wide - 0.02, ANKLE, self.hips.z);
        let back = |x: f32, high: f32, z: f32| self.v(x, self.sill + high, self.hips.z + z);
        let mut feet = self.feet;
        feet[outer] = along([(0.0, self.feet[outer]), (0.22, down), (0.74, down), (0.86, down.lerp(ends, 0.6) + Vec3::Y * 0.08), (1.0, ends + self.v(0.10, 0.0, 0.0))], out);
        feet[inner] = along(
            [
                (0.10, self.feet[inner]),
                (0.30, back(-0.34, -0.10, 0.42)),
                (0.46, back(-0.05, 0.30, 0.68)),
                (0.62, back(self.wide - 0.05, 0.05, 0.62)),
                (0.80, self.v(self.wide + 0.22, ANKLE, self.hips.z + 0.24)),
                (0.90, self.v(self.wide + 0.22, ANKLE, self.hips.z + 0.24)),
                (1.0, ends - self.v(0.10, 0.0, 0.0)),
            ],
            out,
        );
        let mut it = self.body(hips, yaw, (lean, 0.0), size, feet);
        it = self.seated(it, 1.0 - ease(0.0, 0.2, out));
        // Never lets go of the near grip before standing safely.
        let (near, far) = if s > 0.0 { (right, left) } else { (left, right) };
        self.hand(&mut it, s, near, 1.0 - ease(0.80, 0.97, out));
        self.hand(&mut it, -s, far, 1.0 - ease(0.25, 0.45, out));
        it
    }

    fn v(&self, out: f32, y: f32, z: f32) -> Vec3 {
        Vec3::new(self.side * out, y, z)
    }

    fn standing(&self) -> f32 {
        self.frame.thigh + self.frame.shin + ANKLE
    }

    /// Half in: just inside the door, low enough for the roof.
    fn edge(&self) -> Vec3 {
        self.v(self.wide - 0.10, (self.hips.y + 0.08).max(self.sill + 0.22), self.through)
    }

    /// The next seat, for those who come from the other side.
    fn across(&self) -> Option<Vec3> {
        (self.hips.x * self.side < -0.1).then(|| Vec3::new(-self.hips.x, self.hips.y + 0.08, self.hips.z - 0.05))
    }

    /// The foot on the side of the door, and the other one.
    fn foot(&self, outer: bool) -> usize {
        usize::from((self.side > 0.0) == outer)
    }

    /// Puts somebody together: hips, which way they face, how far they lean forward and to the side, their
    /// size, and where the feet go.
    fn body(&self, hips: Vec3, yaw: f32, lean: (f32, f32), size: f32, feet: [Vec3; 2]) -> (Pose, Transform) {
        let place = Transform::from_translation(hips)
            * Transform::from_rotation(Quat::from_rotation_y(yaw)).with_scale(Vec3::splat(size))
            * Transform::from_xyz(0.0, -self.standing(), 0.0);
        let mut pose = idle(0.0);
        pose.hips = Vec3::ZERO;
        pose.turn(Joint::Torso, Quat::from_rotation_z(lean.1) * Quat::from_rotation_x(-lean.0));
        pose.turn(Joint::Head, Quat::from_rotation_x(lean.0 * 0.5));
        let into = place.compute_affine().inverse();
        for (side, foot) in [-1.0, 1.0].into_iter().zip(feet) {
            step(&mut pose, &self.frame, side, into.transform_point3(foot));
        }
        (pose, place)
    }

    fn hand(&self, it: &mut (Pose, Transform), side: f32, to: Vec3, share: f32) {
        touch(it, &self.frame, side, to, share);
    }

    /// Between somebody on their feet and the same one in the seat, `share` of the way.
    fn seated(&self, body: (Pose, Transform), share: f32) -> (Pose, Transform) {
        let (pose, place) = body;
        let to = Transform {
            translation: place.translation.lerp(self.seat.translation, share),
            rotation: place.rotation.slerp(self.seat.rotation, share),
            scale: place.scale.lerp(self.seat.scale, share),
        };
        (pose.blend(&self.sitting, share), to)
    }

    fn handle(&self, share: f32) -> Option<Vec3> {
        Some(self.door?.handle(self.side, self.hinge, share) - Vec3::Y * self.lower)
    }

    /// Getting out, `t` seconds into it.
    fn leave(&self, t: f32) -> (Pose, Transform) {
        if let Some(grips) = self.grips {
            return self.astride(part(0.0, 0.45, t), 0.0, grips);
        }
        let s = self.side;
        let up = self.standing();
        let stand = self.stand + Vec3::Y * up;
        let from = self.across().unwrap_or(self.hips);
        let hips = along(
            [
                (0.0, self.hips),
                (0.10, from.lerp(self.edge(), 0.25)),
                (0.22, self.edge()),
                (0.33, self.v(self.wide + 0.26, up * 0.80, self.through + 0.06)),
                (0.45, stand),
            ],
            t,
        );
        let yaw = -s * number([(0.0, 0.0), (0.16, 1.15), (0.28, 0.95), (0.45, -0.25), (0.7, -0.1)], t);
        let lean = number([(0.0, -0.05), (0.14, 0.30), (0.26, 0.75), (0.45, 0.06)], t);
        let size = self.seat.scale.x + (1.0 - self.seat.scale.x) * ease(0.10, 0.38, t);
        let (outer, inner) = (self.foot(true), self.foot(false));
        let mut feet = self.feet;
        let over = self.sill + 0.24;
        let (near, far) = (self.v(self.wide + 0.30, ANKLE, self.through - 0.10), self.v(self.wide + 0.36, ANKLE, self.through + 0.22));
        let (ends, begins) = (self.stand + Vec3::Y * ANKLE, 0.34);
        feet[outer] = along([(0.02, self.feet[outer]), (0.12, self.v(self.wide, over, self.through - 0.08)), (0.21, near), (begins, near), (0.40, near.lerp(ends, 0.6) + Vec3::Y * 0.10), (0.46, ends + Vec3::X * s * 0.10)], t);
        feet[inner] = along([(0.08, self.feet[inner]), (0.20, self.v(self.wide - 0.05, over, self.through)), (0.31, far), (0.40, far), (0.46, far.lerp(ends, 0.5) + Vec3::Y * 0.07), (0.53, ends - Vec3::X * s * 0.10)], t);
        let mut it = self.body(hips, yaw, (lean, 0.0), size, feet);
        it = self.seated(it, 1.0 - ease(0.0, 0.12, t));
        // Pushes the door open, holds on to the car, and gives the door a push.
        let share = door(What::Out, t);
        if let Some(d) = &self.door {
            let inside = d.handle(s, self.hinge, share) - self.v(0.12, 0.0, 0.0);
            self.hand(&mut it, s, inside, ease(0.0, 0.05, t) * (1.0 - ease(0.13, 0.22, t)));
            let edge = d.edge(s, self.hinge, share);
            self.hand(&mut it, s, edge, ease(0.36, 0.45, t) * (1.0 - ease(OUT - 0.14, OUT + 0.02, t)));
        }
        let post = self.v(self.wide - 0.05, self.sill.max(self.hips.y) + 0.35, self.through + 0.25);
        self.hand(&mut it, -s, post, ease(0.12, 0.20, t) * (1.0 - ease(0.28, 0.38, t)));
        it
    }

    /// Getting in, `t` seconds into it. With somebody to throw out first if it `steals`.
    fn enter(&self, t: f32, steals: bool) -> (Pose, Transform) {
        let s = self.side;
        let up = self.standing();
        let late = if steals { STEAL - IN } else { 0.0 };
        let share = door(if steals { What::Steal } else { What::In }, t);
        let (outer, inner) = (self.foot(true), self.foot(false));
        let ground = self.stand + Vec3::Y * ANKLE;
        // A step back, out of the way of the door, and up to the driver.
        let near = self.v(self.wide + 0.40, 0.0, self.through + 0.30);
        if steals && t < 0.28 + late {
            let pulls = ease(0.44, FLING, t);
            let hips = along(
                [(0.0, self.stand), (0.30, self.stand), (0.42, near), (0.52, near + self.v(0.10, 0.0, 0.05)), (FLING, near + self.v(0.30, 0.0, 0.22)), (0.86, self.stand)],
                t,
            ) + Vec3::Y * (up - number([(0.0, 0.03), (0.30, 0.05), (0.42, 0.13), (0.54, 0.16), (0.70, 0.04), (0.9, 0.03)], t));
            let yaw = s * number([(0.0, 0.9), (0.30, 1.1), (0.42, 1.45), (0.52, 1.3), (FLING, 0.2), (0.88, 0.9)], t);
            let lean = number([(0.0, 0.12), (0.30, 0.15), (0.43, 0.75), (0.52, 0.35), (FLING, -0.25), (0.80, 0.05), (0.9, 0.1)], t);
            let wide = 0.10 + 0.12 * ease(0.3, 0.42, t);
            let under = Vec3::new(hips.x, ANKLE, hips.z);
            let mut feet = [under; 2];
            feet[outer] += Quat::from_rotation_y(yaw) * Vec3::new(s * wide, 0.0, 0.12 * pulls);
            feet[inner] += Quat::from_rotation_y(yaw) * Vec3::new(-s * wide, 0.0, -0.10);
            let mut it = self.body(hips, yaw, (lean, 0.0), 1.0, feet);
            self.pull_open(&mut it, share, t);
            let hold = self.driver(t).1;
            let grabs = ease(0.32, 0.42, t) * (1.0 - ease(FLING, FLING + 0.10, t));
            for side in [-1.0, 1.0] {
                self.hand(&mut it, side, hold + Vec3::new(0.0, 0.0, -s * side * 0.16), grabs);
            }
            // Good riddance.
            let mut wiped = it.0;
            let show = ease(FLING, FLING + 0.08, t) * (1.0 - ease(0.76, 0.86, t));
            wiped.arm(-1.0, 1.0, 0.9, 0.3).arm(1.0, 1.0, 0.9, 0.3);
            it.0 = it.0.blend(&wiped, show);
            return it;
        }
        let t = t - late;
        if let Some(grips) = self.grips {
            if self.lies != 0.0 && !steals {
                // Lets go of it with one leg already on the way over.
                let from = self.picks_up(t, grips);
                let to = self.astride(1.0 - part(0.28, 0.68, t), 0.8 * (1.0 - ease(0.28, 0.44, t)), grips);
                let share = ease(0.28, 0.38, t);
                let place = Transform {
                    translation: from.1.translation.lerp(to.1.translation, share),
                    rotation: from.1.rotation.slerp(to.1.rotation, share),
                    scale: from.1.scale.lerp(to.1.scale, share),
                };
                return (from.0.blend(&to.0, share), place);
            }
            return self.astride(1.0 - part(0.22, 0.68, t), 0.8 * (1.0 - ease(0.22, 0.42, t)), grips);
        }
        let over = self.sill + 0.26;
        let steps = self.v(self.wide + 0.22, up * 0.88, self.through + 0.12);
        let last = self.across().map_or(self.edge().lerp(self.hips, 0.6), |next| next);
        let hips = along(
            [
                (0.0, self.stand + Vec3::Y * (up - 0.03)),
                (0.27, self.stand + Vec3::Y * (up - 0.04)),
                (0.39, steps),
                (0.51, self.edge()),
                (0.59, last),
                (0.68, self.hips),
            ],
            t,
        );
        let yaw = s * number([(0.0, 0.9), (0.27, 0.9), (0.40, 0.55), (0.52, 0.15), (0.62, 0.0)], t);
        let lean = number([(0.0, 0.12), (0.24, 0.10), (0.38, 0.45), (0.50, 0.80), (0.60, 0.35), (0.68, -0.05)], t);
        let aside = -s * number([(0.0, 0.0), (0.30, 0.0), (0.47, 0.30), (0.60, 0.15), (0.68, 0.0)], t);
        let size = 1.0 + (self.seat.scale.x - 1.0) * ease(0.30, 0.56, t);
        let mut feet = [ground; 2];
        let there = self.v(self.wide + 0.24, ANKLE, self.through + 0.10);
        feet[inner] = along(
            [(0.0, ground - Vec3::X * s * 0.10), (0.26, ground - Vec3::X * s * 0.10), (0.38, self.v(self.wide + 0.02, over, self.through - 0.05)), (0.48, self.feet[inner] + Vec3::Y * 0.05), (0.60, self.feet[inner])],
            t,
        );
        feet[outer] = along(
            [(0.0, ground + Vec3::X * s * 0.10), (0.22, ground + Vec3::X * s * 0.10), (0.31, there), (0.44, there), (0.55, self.v(self.wide + 0.02, over, self.through - 0.08)), (0.66, self.feet[outer])],
            t,
        );
        let mut it = self.body(hips, yaw, (lean, aside), size, feet);
        if !steals {
            self.pull_open(&mut it, share, t);
        }
        // Onto the wheel with one hand, and the other brings the door along.
        let roof = self.v(self.wide - 0.12, self.sill.max(self.hips.y) + 0.45, self.through + 0.28);
        self.hand(&mut it, s, roof, ease(0.32, 0.40, t) * (1.0 - ease(0.50, 0.58, t)));
        self.seated(it, ease(0.52, 0.68, t))
    }

    fn pull_open(&self, it: &mut (Pose, Transform), share: f32, t: f32) {
        if let Some(handle) = self.handle(share) {
            self.hand(it, self.side, handle, ease(0.02, 0.10, t) * (1.0 - ease(0.18, 0.28, t)));
        }
    }

    /// The driver who is pulled out, on the clock of the thief, until they are let go. Also where their chest is.
    pub fn driver(&self, t: f32) -> ((Pose, Transform), Vec3) {
        let s = self.side;
        let up = self.standing();
        let from = self.across().unwrap_or(self.hips);
        let hips = along(
            [(0.42, self.hips), (0.49, from.lerp(self.edge(), 0.45)), (0.55, self.edge() + Vec3::Y * 0.10), (FLING, self.let_go())],
            t,
        );
        // Backwards, with the feet last.
        let yaw = s * number([(0.42, 0.0), (0.52, 0.7), (FLING, 1.3)], t);
        let lean = number([(0.42, -0.05), (0.52, -0.15), (FLING, 0.45)], t);
        let size = self.seat.scale.x + (1.0 - self.seat.scale.x) * ease(0.46, FLING, t);
        let over = self.sill + 0.28;
        let lands = self.v(self.wide + 0.30, 0.34, self.through);
        let mut feet = self.feet;
        for (which, late) in [(self.foot(true), 0.0), (self.foot(false), 0.03)] {
            feet[which] = along([(0.43 + late, self.feet[which]), (0.53 + late, self.v(self.wide - 0.05, over, self.through - 0.08)), (FLING + late, lands)], t);
        }
        let mut it = self.seated(self.body(hips, yaw, (lean, 0.0), size, feet), 1.0 - ease(0.43, 0.52, t));
        // Up with the hands as soon as the door moves.
        let shock = ease(0.13, 0.24, t);
        let shake = (t * 46.0).sin() * 0.05;
        let high = Vec3::Y * (up + self.frame.torso * 0.95 + shake) - Vec3::Z * 0.26;
        let mut hands = it.0;
        for side in [-1.0, 1.0] {
            hands.reach(&self.frame, side, high + Vec3::X * side * (self.frame.shoulders + 0.05));
        }
        hands.turn(Joint::Head, Quat::from_rotation_y(-s * 0.9) * Quat::from_rotation_x(0.1));
        it.0 = it.0.blend(&hands, shock);
        let chest = it.0.places(&self.frame)[Joint::Torso as usize].transform_point(Vec3::new(0.0, self.frame.torso * 0.72, 0.0));
        let chest = it.1.transform_point(chest);
        (it, chest)
    }

    /// Where the hips of the driver are when nobody holds them any more.
    pub fn let_go(&self) -> Vec3 {
        self.v(self.wide + 0.55, self.standing() * 0.92, self.through + 0.02)
    }

    /// What they see themselves: from where, and how much of a view from outside has given way to that.
    pub fn eyes(&self, what: What, t: f32) -> (Transform, f32) {
        let (pose, place) = self.pose(what, t);
        let head = pose.places(&self.frame)[Joint::Head as usize];
        let at = place.transform_point(head.transform_point(Vec3::new(0.0, 0.14, -0.12)));
        let share = match what {
            What::Out => 1.0 - ease(0.12, 0.44, t),
            What::In => ease(IN - 0.36, IN - 0.14, t),
            What::Steal => ease(STEAL - 0.36, STEAL - 0.14, t),
        };
        (Transform::from_translation(at).with_rotation(place.rotation), share)
    }

    pub fn pose(&self, what: What, t: f32) -> (Pose, Transform) {
        match what {
            What::Out => self.leave(t),
            What::In => self.enter(t, false),
            What::Steal => self.enter(t, true),
        }
    }
}

/// Puts a hand on a spot, `share` of the way. `to` is in the space that the person's place is in, such as the
/// car's own, and `side` is -1 for the left hand.
pub fn touch((pose, place): &mut (Pose, Transform), frame: &Frame, side: f32, to: Vec3, share: f32) {
    if share <= 0.0 {
        return;
    }
    let mut there = *pose;
    there.reach(frame, side, place.compute_affine().inverse().transform_point3(to));
    *pose = pose.blend(&there, share.min(1.0));
}

/// Bends a leg so that its ankle is at a point measured from between the feet, or as near as it goes. The
/// knee points ahead.
pub fn step(pose: &mut Pose, frame: &Frame, side: f32, to: Vec3) {
    let (thigh, shin, foot, _) = LEGS[usize::from(side > 0.0)];
    let hip = Vec3::new(side * frame.waist.0 * 0.5, frame.thigh + frame.shin + ANKLE, 0.0);
    let (a, b) = (frame.thigh, frame.shin);
    let way = to - hip;
    let far = way.length().clamp((a - b).abs() + 0.05, (a + b) * 0.998);
    let way = way.normalize_or(Vec3::NEG_Y);
    let at = (a * a - b * b + far * far) / (2.0 * far);
    let bend = (a * a - at * at).max(0.0).sqrt();
    let ahead = Vec3::new(side * 0.12, 0.25, -1.0).reject_from(way).normalize_or(Vec3::NEG_Z);
    let knee = way * at + ahead * bend;
    let first = walk::hang(knee, Vec3::NEG_Z);
    let second = first.inverse() * walk::hang(way * far - knee, Vec3::NEG_Z);
    pose.turn(thigh, first);
    pose.turn(shin, second);
    pose.turn(foot, (first * second).inverse());
}

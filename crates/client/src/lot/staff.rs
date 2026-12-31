//! Those who work and shop behind the glass of the mall: figures of the game itself, made as well as the players are, in one
//! shape with their shop, as they never move. Everybody who works in a shop wears the color of its front.

use super::*;
use crate::people::{parts, rig::{Frame, Pose}};

const RIGHT: f32 = 1.0;
const LEFT: f32 = -1.0;

/// Everybody who works here, and then those who only want something.
pub const LOOKS: [&str; 17] = [
    // Sells what is blue.
    "body=regular; skin=plain:honey; hair=short:ink; shape=round; eyes=sleepy:brown; hat=visor:sky/cream; top=polo:cream/sky; bottoms=chinos:navy/ink; shoes=trainers:sky/cream",
    // Has had a cold forehead since the second cup.
    "body=compact; skin=freckles:peach; hair=ponytail:rust; shape=heart; eyes=awake:green; top=hawaiian:amber/teal; bottoms=shorts:olive/tan; shoes=sandals:brown/cream",
    // Has to decide, with one foot out.
    "body=regular; skin=plain:umber; hair=flat_top:ink; shape=square; eyes=easy:dark; glasses=round:black; top=argyle:amber/plum; bottoms=chinos:stone/brown; shoes=trainers:sky/cream",
    // Has brought the other one, in both sizes.
    "body=tall; skin=plain:copper; hair=bald; face=moustache:brown; shape=long; eyes=smiling:hazel; top=polo:rust/cream; bottoms=chinos:tan/brown; shoes=golf:cream/brown",
    // Sells the tickets, and has seen the end.
    "body=regular; skin=plain:chestnut; hair=curls:ink; shape=heart; eyes=sleepy:brown; top=tuxedo:plum/cream; bottoms=chinos:ink/ink; shoes=boots:black/amber",
    // Knows which of the phones can be saved.
    "body=regular; skin=plain:porcelain; hair=mullet:brown; shape=jaw; eyes=squint:blue; glasses=clear:frost; top=polo:pine/cream; bottoms=chinos:charcoal/ink; shoes=trainers:cream/pine",
    // Behind the hot dogs since they were new.
    "body=round; skin=rosy:peach; hair=short:brown; face=handlebar:brown; shape=weathered; eyes=easy:hazel; hat=paper:cream/orange; top=scoop:cream/orange; bottoms=chinos:tan/brown; shoes=trainers:cream/tan",
    // Before the fridges, with a hand on the chin.
    "body=tall; skin=plain:copper; hair=curls:ink; shape=long; eyes=awake:dark; top=hi_vis:orange/navy; bottoms=chinos:navy/ink; shoes=boots:tan/ink",
    // Has heard of better records than any that one could ask for.
    "body=tall; skin=plain:peach; hair=mohawk:cherry; shape=jaw; eyes=squint:gray; top=leather:ink/cream; bottoms=torn:charcoal/cherry; shoes=tall:ink/amber",
    // Takes the wheels off.
    "body=broad; skin=plain:umber; hair=bald; face=beard:ink; shape=square; eyes=easy:dark; hat=beanie:charcoal; top=tee:charcoal; bottoms=chinos:navy/ink; shoes=boots:tan/ink; gloves=driving:brown",
    // And says what it costs.
    "body=regular; skin=freckles:honey; hair=bun:ink; shape=round; eyes=smiling:brown; top=polo:charcoal/amber; bottoms=chinos:navy/ink; shoes=boots:tan/ink",
    // Has poured coffee for everybody on this lot.
    "body=round; skin=plain:espresso; hair=waves:silver; shape=weathered; eyes=smiling:brown; hat=paper:cream/teal; top=polo:teal/cream; bottoms=chinos:ink/ink; shoes=trainers:cream/teal",
    // One of the sons.
    "body=tall; skin=rosy:porcelain; hair=side_part:rust; face=moustache:rust; shape=long; eyes=awake:blue; top=argyle:plum/cream; bottoms=chinos:charcoal/ink; shoes=golf:brown/cream",
    // Makes the popcorn, and eats it.
    "body=compact; skin=plain:honey; hair=bob:ink; shape=round; eyes=lashes:dark; hat=paper:cream/plum; top=polo:plum/cream; bottoms=chinos:ink/ink; shoes=trainers:cream/plum",
    // Keeps an eye on the fountain. Nothing gets past them but golf balls.
    "body=broad; skin=plain:copper; hair=short:ink; face=moustache:ink; shape=jaw; eyes=squint:brown; hat=peaked:sky/amber; top=uniform:sky/amber; bottoms=uniform:navy/amber; shoes=boots:black/ink",
    // Two who dig for records.
    "body=compact; skin=plain:chestnut; hair=afro:ink; shape=round; eyes=lashes:brown; glasses=aviators:ink/amber; top=hawaiian:navy/amber/sunset; bottoms=turn_ups:stone; shoes=trainers:amber/cream",
    "body=regular; skin=freckles:porcelain; hair=shaggy:blond; shape=heart; eyes=easy:blue; top=tee:frost/navy/stripes; bottoms=chinos:moss/brown; shoes=runners:frost/orange",
];

/// Somebody at `at`, turned to the left from looking into the shop. Of those behind something only what is higher than
/// `above` is drawn.
fn figure(m: &mut Shape, who: &Character, at: Vec3, turn: f32, above: f32, pose: impl FnOnce(&mut Pose, &Frame)) {
    let mut held = Pose::default();
    pose(&mut held, &parts::frame(who));
    let mut it = crate::crowd::eased(&rig::figure_near(who, &held), 0.003);
    #[cfg(test)]
    println!("somebody: {} triangles", it.triangles());
    it.take(|f| f.at.iter().all(|p| p.y < above));
    m.add(&it, Transform::from_translation(at).with_rotation(Quat::from_rotation_y(turn)));
}

fn person(m: &mut Shape, looks: usize, at: Vec3, turn: f32, above: f32, pose: impl FnOnce(&mut Pose, &Frame)) {
    figure(m, &Character::from_text(LOOKS[looks]), at, turn, above, pose);
}

/// One of those who come to every meet, in there for something.
pub fn guest(m: &mut Shape, i: usize, at: Vec3, turn: f32, pose: impl FnOnce(&mut Pose, &Frame)) {
    figure(m, &folk::folk(i), at, turn, 0.0, pose);
}

/// The same on a stool that is `seat` high, with both arms on the counter before it.
pub fn eater(m: &mut Shape, i: usize, at: Vec3, seat: f32) {
    guest(m, i, at, 0.0, |p, frame| {
        let legs = frame.thigh + frame.shin;
        p.sink = 1.0 - (seat + frame.waist.1 * 0.6 - rig::ANKLE) / legs;
        for side in [LEFT, RIGHT] {
            p.step(frame, side, v(side * 0.13, 0.42, -0.30), Quat::IDENTITY);
            p.arm(side, 0.75, 0.10, 0.75);
        }
    });
}

/// Sells what is blue, behind the counter with the machines.
pub fn blue(m: &mut Shape, at: Vec3) {
    person(m, 0, at, PI, 0.9, |p, _| {
        p.arm(LEFT, 0.7, 0.2, 0.9).arm(RIGHT, 0.7, 0.2, 0.9);
    });
}

/// Waits at the door of the same shop with one hand at the forehead.
pub fn frozen(m: &mut Shape, at: Vec3) {
    person(m, 1, at, PI - 0.5, 0.0, |p, _| {
        p.arm(RIGHT, 1.45, 0.35, 2.15);
    });
}

/// Sits on the bench with one foot out. `at` is on the floor under it, and the seat is `seat` high.
pub fn sitter(m: &mut Shape, at: Vec3, seat: f32) {
    person(m, 2, at, PI, 0.0, |p, frame| {
        let legs = frame.thigh + frame.shin;
        p.sink = 1.0 - (seat + frame.waist.1 * 0.6 - rig::ANKLE) / legs;
        for (side, out) in [(LEFT, 0.42), (RIGHT, 0.72)] {
            p.step(frame, side, v(side * 0.13, rig::ANKLE, -out), Quat::IDENTITY);
            p.arm(side, 0.75, 0.10, 0.75);
        }
    });
}

/// Stands beside the bench with a box in both hands.
pub fn shoes(m: &mut Shape, at: Vec3) {
    let turn = PI + 0.35;
    let mut hands = Vec3::ZERO;
    person(m, 3, at, turn, 0.0, |p, frame| {
        p.arm(LEFT, 0.62, 0.10, 0.95).arm(RIGHT, 0.62, 0.10, 0.95);
        let all = p.places(frame);
        hands = (all[Joint::HandL as usize].translation + all[Joint::HandR as usize].translation) / 2.0;
    });
    let mut one = Shape::new();
    wares::shoebox(&mut one, v(0.0, 0.0, 0.0), 0x4F8A86);
    // It lies on both hands, a little before the wrists.
    m.add(&one, Transform::from_translation(at + Quat::from_rotation_y(turn) * (hands + v(0.0, 0.045, -0.13))).with_rotation(Quat::from_rotation_y(turn + PI)));
}

pub fn usher(m: &mut Shape, at: Vec3) {
    person(m, 4, at, PI, 0.85, |p, _| {
        p.arm(LEFT, 0.75, 0.2, 0.8).arm(RIGHT, 0.95, 0.1, 0.5);
    });
}

pub fn phones(m: &mut Shape, at: Vec3) {
    person(m, 5, at, PI + 0.3, 0.0, |p, _| {
        p.arm(RIGHT, 0.55, 0.15, 1.35);
    });
}

pub fn cashier(m: &mut Shape, at: Vec3) {
    person(m, 6, at, PI, 0.9, |p, _| {
        p.arm(LEFT, 0.75, 0.3, 0.7).arm(RIGHT, 0.75, 0.3, 0.7);
    });
}

pub fn thirsty(m: &mut Shape, at: Vec3) {
    person(m, 7, at, 0.95, 0.0, |p, _| {
        p.arm(RIGHT, 0.70, 0.02, 2.25);
    });
}

/// Leans on the counter with the turntable.
pub fn records(m: &mut Shape, at: Vec3) {
    person(m, 8, at, PI + 0.15, 0.85, |p, _| {
        p.arm(LEFT, 0.75, 0.25, 0.75).arm(RIGHT, 0.45, 0.3, 0.5);
    });
}

/// Digs through a bin from behind it.
pub fn digger(m: &mut Shape, which: usize, at: Vec3) {
    person(m, 15 + which, at, PI - 0.1, 0.0, |p, _| {
        p.turn(Joint::Head, Quat::from_rotation_x(-0.42)).arm(LEFT, 0.95, 0.12, 0.45).arm(RIGHT, 0.85, 0.12, 0.60);
    });
}

/// Has three wheels to go.
pub fn mechanic(m: &mut Shape, at: Vec3) {
    person(m, 9, at, PI + 0.5, 0.0, |p, _| {
        p.arm(LEFT, -0.05, 0.16, 0.25).arm(RIGHT, 0.10, 0.14, 0.35);
    });
}

pub fn bill(m: &mut Shape, at: Vec3) {
    person(m, 10, at, PI - 0.2, 0.0, |p, _| {
        p.arm(RIGHT, 0.75, 0.3, 1.15);
    });
}

pub fn waiter(m: &mut Shape, at: Vec3) {
    person(m, 11, at, PI + 0.1, 0.9, |p, _| {
        p.arm(LEFT, 0.75, 0.3, 0.7).arm(RIGHT, 0.75, 0.3, 0.7);
    });
}

pub fn tailor(m: &mut Shape, at: Vec3) {
    person(m, 12, at, PI - 0.1, 0.85, |p, _| {
        p.arm(LEFT, 0.70, 0.25, 0.8).arm(RIGHT, 0.70, 0.25, 0.8);
    });
}

pub fn popcorn(m: &mut Shape, at: Vec3) {
    person(m, 13, at, PI + 0.2, 0.7, |p, _| {
        p.arm(LEFT, 0.7, 0.2, 0.9).arm(RIGHT, 0.7, 0.2, 0.9);
    });
}

/// Behind the rail of the upper floor, with an eye on everybody.
pub fn guard(m: &mut Shape, at: Vec3) {
    person(m, 14, at, PI, 0.0, |p, frame| {
        // The rail is right before them.
        p.reach(frame, LEFT, v(-0.34, 0.96, -0.34)).reach(frame, RIGHT, v(0.34, 0.96, -0.34));
    });
}

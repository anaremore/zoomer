//! Those who work and shop so close to the glass that one sees their faces: figures of the game itself, in one shape with
//! their shop, that never move. Whoever is further back in a room is `rooms::someone`.

use super::*;
use crate::people::{parts, rig::{Frame, Pose}};

const RIGHT: f32 = 1.0;
const LEFT: f32 = -1.0;

/// Somebody at `at`, turned to the left from looking into the shop. Of those behind something only what is higher than
/// `above` is drawn.
fn person(m: &mut Shape, looks: &str, at: Vec3, turn: f32, above: f32, pose: impl FnOnce(&mut Pose, &Frame)) {
    let who = Character::from_text(looks);
    let mut held = Pose::default();
    pose(&mut held, &parts::frame(&who));
    let mut it = crate::crowd::eased(&rig::figure(&who, &held), 0.012);
    it.take(|f| f.at.iter().all(|p| p.y < above));
    m.add(&it, Transform::from_translation(at).with_rotation(Quat::from_rotation_y(turn)));
}

/// Sells what is blue, behind the counter with the machines.
pub fn blue(m: &mut Shape, at: Vec3) {
    let looks = "body=regular; skin=plain:honey; hair=short:ink; hat=visor:sky/cream; top=polo:cream/sky; bottoms=chinos:navy/ink; shoes=trainers:sky/cream";
    person(m, looks, at, PI, 0.9, |p, _| {
        p.arm(LEFT, 0.7, 0.2, 0.9).arm(RIGHT, 0.7, 0.2, 0.9);
    });
}

/// Waits at the door of the same shop with a cup in one hand and a cold forehead in the other.
pub fn frozen(m: &mut Shape, at: Vec3) {
    let looks = "body=compact; skin=freckles:peach; hair=ponytail:rust; top=hawaiian:amber/teal; bottoms=shorts:olive/tan; shoes=sandals:brown/cream";
    person(m, looks, at, PI - 0.5, 0.0, |p, _| {
        p.arm(RIGHT, 1.45, 0.35, 2.15);
    });
}

/// Sits on the bench with one foot out, and has to decide. `at` is on the floor under it, and the seat is `seat` high.
pub fn sitter(m: &mut Shape, at: Vec3, seat: f32) {
    let looks = "body=regular; skin=plain:umber; hair=short:ink; glasses=round:black; top=argyle:amber/plum; bottoms=chinos:stone/brown; shoes=trainers:sky/cream";
    person(m, looks, at, PI, 0.0, |p, frame| {
        let legs = frame.thigh + frame.shin;
        p.sink = 1.0 - (seat + frame.waist.1 * 0.6 - rig::ANKLE) / legs;
        for (side, out) in [(LEFT, 0.42), (RIGHT, 0.72)] {
            p.step(frame, side, v(side * 0.13, rig::ANKLE, -out), Quat::IDENTITY);
            p.arm(side, 0.75, 0.10, 0.75);
        }
    });
}

/// Has brought the other one, in both sizes.
pub fn shoes(m: &mut Shape, at: Vec3) {
    let looks = "body=tall; skin=plain:copper; hair=bald:ink; face=moustache:brown; top=polo:plum/amber; bottoms=chinos:tan/brown; shoes=golf:cream/brown";
    person(m, looks, at, PI + 0.35, 0.0, |_, _| {});
}

/// Sells the tickets, and has seen the end.
pub fn usher(m: &mut Shape, at: Vec3) {
    let looks = "body=regular; skin=plain:chestnut; hair=curls:ink; top=tuxedo:pine/cream; bottoms=chinos:ink/ink; shoes=boots:black/amber";
    person(m, looks, at, PI, 0.85, |p, _| {
        p.arm(LEFT, 0.75, 0.2, 0.8).arm(RIGHT, 0.95, 0.1, 0.5);
    });
}

/// Knows which of the phones can be saved.
pub fn phones(m: &mut Shape, at: Vec3) {
    let looks = "body=regular; skin=plain:porcelain; hair=mullet:brown; glasses=round:black; top=polo:sky/cream; bottoms=chinos:navy/ink; shoes=trainers:cream/sky";
    person(m, looks, at, PI + 0.3, 0.0, |_, _| {});
}

/// Behind the hot dogs since they were new.
pub fn cashier(m: &mut Shape, at: Vec3) {
    let looks = "body=round; skin=rosy:peach; hair=short:brown; hat=paper:cream/orange; face=handlebar:brown; top=scoop:cream/orange; bottoms=chinos:tan/brown; shoes=trainers:cream/tan";
    person(m, looks, at, PI, 0.9, |p, _| {
        p.arm(LEFT, 0.75, 0.3, 0.7).arm(RIGHT, 0.75, 0.3, 0.7);
    });
}

/// Before the fridges, with a hand on the chin.
pub fn thirsty(m: &mut Shape, at: Vec3) {
    let looks = "body=tall; skin=plain:copper; hair=curls:ink; top=hi_vis:orange/navy; bottoms=chinos:navy/ink; shoes=boots:tan/ink";
    person(m, looks, at, 0.95, 0.0, |p, _| {
        p.arm(RIGHT, 0.70, 0.02, 2.25);
    });
}

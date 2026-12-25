use super::{doll::Place, *};
use crate::people::{Character, parts, rig::Joint, walk};
use sim::{Act, Mode};

const FRAME: f32 = 1.0 / 60.0;

struct Flat;

impl Place for Flat {
    fn floor(&self, _: Vec3) -> (f32, Vec3) {
        (0.0, Vec3::Y)
    }

    fn walls(&self, _: &mut Vec3, _: f32) -> Option<Vec3> {
        None
    }
}

fn somebody(seed: u32) -> Frame {
    parts::frame(&Character::random(seed))
}

/// Somebody at `at` who flies off at `vel`, both as a doll has them.
fn thrown(at: Vec3, vel: Vec3, seed: u32) -> Doll {
    let (frame, walker) = (somebody(seed), Walker { act: Act::Tumbling(0.0), ..Walker::at(0.0, 0.0, 0.0) });
    let (pose, place) = walk::pose(&walker, &frame, 0.0, 0.0, false);
    Doll::new(frame, &pose, Transform::from_translation(at) * place, 0.0, vel, seed, 1.0)
}

/// Where the joints are drawn.
fn joints(doll: &Doll, frame: &Frame) -> Vec<Vec3> {
    let (pose, place) = doll.pose();
    pose.places(frame).iter().map(|t| place.transform_point(t.translation)).collect()
}

/// A truck that is `block.at` at the start of the frame.
fn drive(block: &mut Block, dt: f32) {
    block.at += block.vel * dt;
    block.yaw += block.spin * dt;
}

/// However fast they and the truck are, nobody gets into it or out on the other side.
#[test]
fn nobody_flies_through_a_truck() {
    for seed in 0..60 {
        let speed = [12.0, 30.0, 58.0][seed as usize % 3];
        let truck = [0.0, 25.0, -40.0][seed as usize / 3 % 3];
        let (wide, _, long) = Kind::Truck.size();
        // It goes by along z, and they come from its right.
        let mut block = Block { vehicle: 1, at: Vec2::new(0.0, truck * -0.1), vel: Vec2::new(0.0, truck), half: Vec2::new(wide, long), top: 3.8, ..default() };
        let mut doll = thrown(Vec3::new(4.0, 0.6, 0.0), Vec3::new(-speed, 2.0, 0.0), seed);
        let frame = somebody(seed);
        for n in 0..90 {
            drive(&mut block, FRAME);
            doll.go(FRAME, &Flat, &[block], None, 9.81);
            for p in joints(&doll, &frame) {
                assert!(p.is_finite());
                assert!(!block.has(p, -0.12), "seed {seed}: in the truck after {n} frames, {p}");
                let beside = (p.z - block.at.y).abs() < long;
                assert!(!beside || p.x > 0.0 || p.y > 3.6, "seed {seed}: behind the truck after {n} frames, {p}");
            }
        }
    }
}

/// What is drawn is somebody in one piece, whatever happens to them, and in the end they lie still on the ground.
#[test]
fn they_stay_in_one_piece_and_come_to_rest() {
    for seed in 0..40 {
        let frame = somebody(seed);
        let mut doll = thrown(Vec3::new(0.0, 1.0, 0.0), Vec3::new(3.0, 5.0, -(seed as f32)), seed);
        let hood = Block { vehicle: 1, at: Vec2::new(0.5, -6.0), half: Vec2::new(0.9, 2.2), top: 0.9, ..default() };
        let mut time = 0.0;
        while !doll.asleep {
            doll.go(FRAME, &Flat, &[hood], None, 9.81);
            time += FRAME;
            assert!(time < 9.0, "seed {seed}: still rolls about, {:?}", doll.velocity());
            // The balls and the limbs that are drawn from them have to agree.
            let (drawn, balls) = (joints(&doll, &frame), doll.balls());
            for (joint, ball) in [(Joint::HandL, 5), (Joint::HandR, 6), (Joint::FootL, 11), (Joint::FootR, 12)] {
                let off = drawn[joint as usize].distance(balls[ball]);
                assert!(off < 0.25, "seed {seed}: {joint:?} is {off} m off after {time} s");
            }
        }
        let hips = doll.hips();
        assert!((0.0..0.5).contains(&hips.y), "seed {seed}: rests at {hips}");
        assert!(joints(&doll, &frame).iter().all(|p| p.y > -0.1), "seed {seed}: in the ground");
    }
}

/// On a slope too, and in front of a ledge.
#[test]
fn hills_hold_them_up() {
    for road in [Road::QuarryDrop, Road::MovieStudio] {
        let w = World::with_mode(1, 100_000.0, Mode::Race).with_road(road);
        for i in 0..40 {
            let (x, s) = (-6.0 + (i % 5) as f32 * 3.0, 300.0 + i as f32 * 61.0);
            let mut doll = thrown(Vec3::ZERO, Vec3::new(1.0, 3.0, -14.0), i);
            doll.from = s;
            doll.shift(Vec3::new(x, w.ground(x, s), 0.0));
            let course = Course { w: &w, from: s };
            for _ in 0..240 {
                doll.go(FRAME, &course, &[], None, 9.81);
                let hips = doll.hips();
                let ground = w.ground(hips.x, s - hips.z);
                assert!(hips.y > ground - 0.15, "{road:?} at {s}: {} m under the ground", ground - hips.y);
            }
        }
    }
}

/// `cargo test --release -p zoomer --bin zoomer what_it_costs -- --ignored --nocapture`
#[test]
#[ignore = "measures"]
fn what_it_costs() {
    let block = |x: f32| Block { vehicle: 1, at: Vec2::new(x, -6.0), half: Vec2::new(1.25, 7.5), top: 3.8, vel: Vec2::new(0.0, -5.0), ..default() };
    let blocks = [block(3.0), block(-3.0), block(6.2), block(-6.2)];
    let mut all = Vec::new();
    for seed in 0..200 {
        let mut doll = thrown(Vec3::Y, Vec3::new(4.0, 5.0, -15.0), seed);
        for _ in 0..90 {
            let began = std::time::Instant::now();
            doll.go(FRAME, &Flat, &blocks, None, 9.81);
            std::hint::black_box(doll.pose());
            all.push(began.elapsed().as_secs_f64() * 1e6);
        }
    }
    all.sort_by(f64::total_cmp);
    let share = |part: f64| all[(all.len() as f64 * part) as usize];
    println!("microseconds for each in a frame at 60 fps: {:.1} usually, {:.1} in one of a hundred, {:.1} in one of a thousand", share(0.5), share(0.99), share(0.999));
}

/// The rules may have stopped somebody at a car that their doll flies over. It still goes on the way it went.
#[test]
fn nobody_turns_round_in_the_air() {
    for seed in 0..40 {
        let mut doll = thrown(Vec3::Y * 6.0, Vec3::new(0.0, 4.0, -(4.0 + seed as f32)), seed);
        let stopped = Tie { at: Vec3::Y * 0.3, vel: Vec3::ZERO };
        let mut furthest = 0.0f32;
        for _ in 0..50 {
            doll.go(FRAME, &Flat, &[], Some(stopped), 9.81);
            // Tumbling swings the hips about a little.
            furthest = furthest.min(doll.hips().z);
            assert!(doll.hit == 0.0 && doll.hips().z < furthest + 0.5, "seed {seed}: back by {} m", doll.hips().z - furthest);
        }
    }
}

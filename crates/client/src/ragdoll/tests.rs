use super::{doll::Place, *};
use crate::people::{Character, parts, walk};
use sim::Act;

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

//! Small surprises at Putt Palace, at least one on every hole. They notice a ball, a car or somebody on foot who comes
//! by. None of them is ever on the felt, and none of them matters.

use bevy::light::NotShadowCaster;
use sim::{Mode, Road};

use super::{
    ground::{LAWN, face},
    props::{edges, stand, white_ball},
    shows::{NEAR, Within, by_cup, towards},
    *,
};
use crate::{
    Game,
    art::Ink,
    epic::puffs::{self, Puff, Puffs},
    people::{Character, rig},
    scene::{CHROME, DARK, Ground},
};

pub struct Quirk {
    pub home: Transform,
    pub trick: Trick,
    /// Which hole it is at, from 0.
    pub hole: usize,
    pub when: When,
    /// What flies up when it notices somebody, and from how high.
    pub burst: Option<(&'static [Rgb], f32)>,
    pub phase: f32,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Trick {
    /// Always turns towards whoever plays.
    Watch,
    Hop(f32),
    /// Out of where it hides, by this much.
    Rise(f32),
    /// Grows out of nothing.
    Show,
    /// Leans over by this angle until somebody comes.
    Salute(f32),
    /// Turns quickly, and stops with one of its four sides to the front.
    Reel,
    /// Up into the air and round and round.
    Flip,
}

#[derive(Clone, Copy)]
pub enum When {
    /// Somebody is this close to a place.
    Near(Vec3, f32),
    /// Our car flies over the pit.
    Flight,
    /// The ball is in the cup.
    Sunk,
}

/// A quirk and how it is: how far it has come out, 0..1, for how long it stays, and how far a reel has turned.
#[derive(Component)]
pub struct Alive {
    it: Quirk,
    on: f32,
    left: f32,
    turn: f32,
}

const GOLD: &[Rgb] = &[0xF2BE35, 0xFFD766, 0xFFE9A8];
const FOAM: &[Rgb] = &[WHITE, 0xCFF0F0, 0xA9E4F2];
const SPARKS: &[Rgb] = &[0xFFC94A, 0xF58B3C, 0xFFE08A];

pub fn burst(air: &mut Puffs, from: Vec3, n: usize, up: f32, wide: f32, colors: &[Rgb]) {
    for k in 0..n {
        let (way, turn, more) = (air.any_way(), air.chance() * PI, air.chance());
        air.throw(Puff {
            kind: puffs::Kind::Glint,
            at: from + way * 0.4,
            speed: v(way.x * wide, up * (0.8 + 0.3 * more), way.z * wide),
            rise: -11.0,
            drag: 0.4,
            span: 1.5 + 0.4 * more,
            size: (0.34, 0.22),
            color: colors[k % colors.len()],
            solid: 1.0,
            turn,
            ..default()
        });
    }
}

/// What is heard when it wakes up.
fn cry(it: &Quirk) -> Option<Marvel> {
    Some(match (theme(&putt::holes()[it.hole]), it.trick) {
        (Theme::Bank, _) => Marvel::Coin,
        (Theme::Mill, Trick::Rise(_)) => Marvel::Mouse,
        (Theme::Gap, Trick::Hop(_)) => Marvel::Judges,
        (Theme::Tunnel, _) => Marvel::Brows,
        (Theme::Volcano, _) => Marvel::Drums,
        (Theme::Casino, _) => Marvel::Reels,
        (Theme::Bath, Trick::Hop(_)) => Marvel::Duck,
        (Theme::Castle, Trick::Salute(angle)) if angle > 0.0 => Marvel::Lances,
        _ => return None,
    })
}

pub fn act(
    time: Res<Time>,
    game: Res<Game>,
    mut air: ResMut<Puffs>,
    mut heard: MessageWriter<Wonder>,
    mut all: Query<(&mut Alive, &InheritedVisibility, &mut Transform)>,
) {
    let w = &game.world;
    let Some(round) = w.putt.as_ref().filter(|_| w.road == Road::PuttPalace && w.mode == Mode::Golf && !game.paused) else { return };
    let (now, dt) = (time.elapsed_secs(), time.delta_secs().min(0.05));
    let ball = at(w.ball.pos.x, w.ball.pos.y, w.ball.pos.s);
    let me = w.foot.map_or(at(w.car.x, w.car.fall.y, w.car.s), |f| at(f.x, f.y, f.s));
    let flies = w.foot.is_none() && round.map().pits.iter().any(|p| p.has(w.car.x, w.car.s)) && w.car.fall.y > 0.3;
    for (mut q, _, mut t) in all.iter_mut().filter(|it| it.1.get()) {
        let here = q.it.hole == round.hole;
        let seen = here && match q.it.when {
            When::Near(place, reach) => [ball, me].iter().any(|p| (p.x - place.x).hypot(p.z - place.z) < reach),
            When::Flight => flies,
            When::Sunk => round.sunk,
        };
        q.left = if seen { if matches!(q.it.when, When::Flight) { 4.0 } else { 0.8 } } else { q.left - dt };
        let wants = f32::from(q.left > 0.0);
        if wants > 0.0 && q.on < 0.02 && let Some(cry) = cry(&q.it) {
            heard.write(cry.at(q.it.home.translation));
        }
        if wants > 0.0 && q.on < 0.02 && let Some((colors, up)) = q.it.burst {
            burst(&mut air, q.it.home.translation + Vec3::Y * up, 26, 9.0, 3.0, colors);
        }
        q.on += (wants - q.on) * (dt * 7.0).min(1.0);
        let (on, clock, home) = (q.on, now + q.it.phase, q.it.home);
        let mut to = home;
        match q.it.trick {
            Trick::Watch => {
                if here {
                    let d = me - home.translation;
                    to.rotation = Quat::from_rotation_y(d.x.atan2(d.z));
                }
                to.rotation = t.rotation.slerp(to.rotation, (dt * 2.5).min(1.0));
                to.translation.y += (clock * 1.3).sin() * 0.05;
            }
            Trick::Hop(high) => {
                to.translation.y += on * high * (clock * 6.5).sin().abs();
                to.rotate_local_y(on * (clock * 3.2).sin() * 0.25);
            }
            Trick::Rise(high) => {
                to.translation.y += high * on;
                to.rotate_local_y((clock * 3.1).sin() * 0.3 * on);
            }
            Trick::Show => to.scale = home.scale * on.max(0.001),
            Trick::Salute(angle) => to.rotate_local_x(angle * (1.0 - on)),
            Trick::Reel => {
                let speed = 9.0 + q.it.phase * 2.0;
                if wants > 0.0 {
                    q.turn += speed * dt;
                } else {
                    // On to the next side, and stop.
                    let end = (q.turn / FRAC_PI_2 - 0.02).ceil() * FRAC_PI_2;
                    q.turn = (q.turn + speed * dt).min(end);
                }
                to.rotate_local_x(q.turn);
            }
            Trick::Flip => {
                to.translation.y += on * (1.6 + (clock * 2.0).sin() * 0.5);
                to.rotate_local_y(on * clock * 5.0);
            }
        }
        *t = to;
    }
}

// ----------------------------------------------------------------------- Shapes

/// A sunflower with sunglasses. It looks towards +z.
fn sunflower(high: f32) -> Shape {
    let mut m = Shape::new();
    m.rod(Vec3::ZERO, Vec3::Y * high, 0.1, 6, 0x4C8F42);
    for side in [-1.0, 1.0] {
        m.blob(v(side * 0.5, high * 0.45, 0.0), v(0.55, 0.12, 0.25), 0.0, 1, 0x5EA34E);
    }
    for k in 0..12 {
        let (sin, cos) = (k as f32 / 12.0 * TAU).sin_cos();
        m.blob(v(cos * 0.86, high + sin * 0.86, 0.0), v(0.34 + 0.1 * cos.abs(), 0.34 + 0.1 * sin.abs(), 0.1), 0.0, 2, if k % 2 == 0 { LEMON } else { 0xF7B32B });
    }
    m.rod(v(0.0, high, -0.12), v(0.0, high, 0.2), 0.66, 14, 0x7A4E32);
    m.cube(v(0.0, high + 0.14, 0.24), v(1.1, 0.07, 0.06), DARK);
    for side in [-1.0, 1.0] {
        m.cube(v(side * 0.28, high + 0.06, 0.25), v(0.42, 0.28, 0.06), DARK);
    }
    for k in 0..5 {
        let a = PI * (1.2 + 0.15 * k as f32);
        m.sphere(v(a.cos() * 0.36, high - 0.08 + a.sin() * 0.3, 0.24), Vec3::splat(0.05), (3, 5), |_, _| CREAM);
    }
    m
}

fn mouse() -> Shape {
    let mut m = Shape::new();
    let fur = 0xB8AEC2;
    m.blob(v(0.0, 0.5, 0.0), v(0.5, 0.75, 0.45), 0.0, 1, fur);
    m.blob(v(0.0, 1.35, 0.12), v(0.45, 0.42, 0.5), 0.0, 2, fur);
    m.sphere(v(0.0, 1.3, 0.62), Vec3::splat(0.1), (4, 6), |_, _| DARK);
    for x in [-1.0, 1.0] {
        m.rod(v(x * 0.42, 1.8, -0.05), v(x * 0.42, 1.8, 0.05), 0.33, 10, fur).disc(v(x * 0.42, 1.8, 0.07), 0.22, 0xF2A58C);
        m.sphere(v(x * 0.2, 1.45, 0.52), Vec3::splat(0.07), (4, 6), |_, _| DARK);
        m.rod(v(x * 0.4, 0.9, 0.2), v(x * 0.2, 0.75, 0.6), 0.08, 5, fur);
    }
    m.blob(v(0.0, 0.8, 0.66), v(0.26, 0.2, 0.2), 0.1, 3, 0xF2BE35);
    m
}

fn cheese() -> Shape {
    let mut m = Shape::new();
    m.lathe(Vec3::ZERO, &[(2.1, 0.0), (2.1, 1.7), (0.75, 1.7), (0.75, 0.4), (0.0, 0.4)], 20, |k| if k < 2 { 0xF6BE3B } else { 0x9C6A1E });
    for k in 0..9 {
        let (sin, cos) = (k as f32 * 2.3).sin_cos();
        let place = v(sin * 2.09, 0.4 + rand(k, 501) * 0.9, cos * 2.09);
        m.blob(place, Vec3::splat(0.2 + rand(k, 502) * 0.14), 0.0, k, 0xD9982A);
    }
    m
}

/// A card with a mark, as judges hold them up. The front is +z.
fn score(text: &str) -> Shape {
    let mut m = Shape::new();
    m.rod(Vec3::ZERO, Vec3::Y * 1.1, 0.06, 5, TIMBER);
    m.cube(Vec3::Y * 1.9, v(1.9, 1.8, 0.1), WHITE);
    for (turn, z) in [(0.0, 0.06), (PI, -0.06)] {
        let mut it = Shape::new();
        words(&mut it, text, Vec3::ZERO, 1.35, 1.6, NAVY);
        m.add(&it, Transform::from_xyz(0.0, 1.9, z).with_rotation(Quat::from_rotation_y(turn)));
    }
    m
}

/// One of the reels: a ball, a flag, a lemon and a seven on four sides.
fn reel() -> Shape {
    let mut m = Shape::new();
    let r = 1.12;
    for k in 0..4 {
        let mut it = Shape::new();
        it.glowing();
        face(&mut it, [v(-1.15, -r, r), v(1.15, -r, r), v(1.15, r, r), v(-1.15, r, r)], Vec3::Z, CREAM);
        it.lit();
        match k {
            0 => white_ball(&mut it, v(0.0, 0.0, r), 0.7),
            1 => {
                it.cube(v(-0.4, 0.0, r + 0.05), v(0.12, 1.7, 0.1), NAVY);
                it.tri(v(-0.35, -0.1, r + 0.06), v(0.8, 0.35, r + 0.06), v(-0.35, 0.8, r + 0.06), TANGERINE);
            }
            2 => _ = it.blob(v(0.0, 0.0, r), v(0.85, 0.6, 0.3), 0.0, 1, LEMON),
            _ => words(&mut it, "7", v(0.0, 0.0, r + 0.04), 1.7, 1.6, TANGERINE),
        }
        m.add(&it, Transform::from_rotation(Quat::from_rotation_x(-(k as f32) * FRAC_PI_2)));
    }
    m
}

/// An empty suit of armor, as far as anybody knows.
fn knight() -> Shape {
    let mut m = Shape::new();
    let steel = 0xC9CBDC;
    m.cube(v(0.0, 0.25, 0.0), v(2.0, 0.5, 2.0), 0xE9DDF2);
    for x in [-0.36, 0.36] {
        m.column(v(x, 0.5, 0.0), 1.6, (0.28, 0.34), 8, steel).cube(v(x, 0.6, 0.2), v(0.42, 0.24, 0.8), CHROME);
        m.sphere(v(x * 2.4, 3.35, 0.0), v(0.42, 0.36, 0.42), (6, 9), |_, _| CHROME);
    }
    m.lathe(v(0.0, 2.0, 0.0), &[(0.6, 0.0), (0.58, 0.4), (0.82, 1.2), (0.6, 1.6), (0.0, 1.7)], 10, |_| steel);
    m.lathe(v(0.0, 3.65, 0.0), &[(0.42, 0.0), (0.5, 0.35), (0.46, 0.8), (0.0, 1.15)], 10, |_| steel);
    m.cube(v(0.0, 4.12, 0.42), v(0.66, 0.12, 0.2), DARK);
    m.blob(v(0.0, 5.05, -0.15), v(0.18, 0.5, 0.45), 0.15, 2, TANGERINE);
    m
}

/// His weapon, from the hand upwards.
fn lance() -> Shape {
    let mut m = Shape::new();
    m.rod(v(0.0, -1.6, 0.0), v(0.0, 4.4, 0.0), 0.08, 6, CHROME).rod(v(0.0, -1.7, 0.0), v(0.0, -0.4, 0.0), 0.13, 7, 0x6B57AC);
    m.cube(v(0.4, 4.5, 0.0), v(1.2, 0.4, 0.34), LEMON);
    m
}

pub fn liven(commands: &mut Commands, meshes: &mut Assets<Mesh>, ink: &Handle<Ink>, tag: &Ground) {
    let mut add = |shape: Shape, it: Quirk| {
        let still = matches!(it.trick, Trick::Watch | Trick::Hop(_) | Trick::Salute(_));
        // Some are as big as a house.
        let near = Within(if matches!(it.trick, Trick::Watch) { NEAR * 2.0 } else { NEAR });
        let mut e = commands.spawn((tag.clone(), Mesh3d(meshes.add(shape.build())), MeshMaterial3d(ink.clone()), it.home, Alive { it, on: 0.0, left: 0.0, turn: 0.0 }, near));
        if !still {
            e.insert(NotShadowCaster);
        }
    };
    for (i, hole) in putt::holes().iter().enumerate() {
        let cup = at(hole.cup.0, hole.floor(hole.cup.0, hole.cup.1), hole.cup.1);
        let quirk = |home: Transform, trick: Trick, when: When| Quirk { home, trick, hole: i, when, burst: None, phase: 0.0 };
        match theme(hole) {
            // Sunflowers that find the player more interesting than the sun.
            Theme::Plain => {
                for k in 0..5 {
                    let s = hole.tee.1 + 17.0 + k as f32 * 2.3;
                    let place = at(edges(hole, s).0 - 3.0 - (k % 2) as f32, LAWN, s);
                    add(sunflower(2.5 + rand(k, 503) * 1.1), Quirk { phase: k as f32, ..quirk(towards(place, cup), Trick::Watch, When::Sunk) });
                }
            }
            // The large coin on the bank turns when the corner is hit.
            Theme::Bank => {
                let (place, corner) = props::vault(hole);
                add(props::coin(), Quirk { burst: Some((GOLD, 0.0)), ..quirk(place, Trick::Flip, When::Near(corner, 9.0)) });
            }
            // Who lives in the cheese.
            Theme::Mill => {
                let home = towards(by_cup(hole, 5.0, 5.5, false), cup);
                add(cheese(), quirk(home, Trick::Salute(0.0), When::Sunk));
                let inside = home * Transform::from_xyz(0.0, -0.7, 0.0);
                add(mouse(), quirk(inside, Trick::Rise(2.2), When::Near(home.translation, 17.0)));
            }
            // Three judges, one of whom is never happy.
            Theme::Gap => {
                let Some(pit) = hole.pits.first() else { continue };
                for (k, text) in ["10", "9", "2"].into_iter().enumerate() {
                    let s = pit.s.1 + 6.5 + k as f32 * 2.4;
                    let place = at(edges(hole, s).0 - 3.2, LAWN, s);
                    let home = towards(place, at(hole.tee.0, LAWN, pit.s.0 - 14.0));
                    let mut judge = Shape::new();
                    let who = Character::random(k as u32 * 97 + 11);
                    judge.add(&rig::figure(&who, &rig::idle(k as f32)), Transform::from_rotation(Quat::from_rotation_y(PI)));
                    judge.cube(v(0.0, 0.55, 0.75), v(2.0, 1.1, 0.5), if k % 2 == 0 { LEMON } else { NAVY });
                    add(judge, quirk(home, Trick::Hop(if k < 2 { 0.25 } else { 0.0 }), When::Flight));
                    add(score(text), quirk(home * Transform::from_xyz(0.0, 1.5, 0.4), Trick::Show, When::Flight));
                }
            }
            // Eyebrows.
            Theme::Tunnel => {
                for (roof, side) in hole.roofs.iter().flat_map(|r| [(r, -1.0), (r, 1.0)]) {
                    let mut m = Shape::new();
                    m.cube(Vec3::ZERO, v(2.6, 0.4, 0.5), 0x5A3A2A);
                    let home = Transform::from_translation(props::eye(roof, side) + v(0.0, 2.15 + 0.1 * side, 0.9));
                    let mouth = at(0.0, 0.0, roof.area.s.0);
                    add(m, Quirk { phase: side * 0.1, ..quirk(home, Trick::Rise(0.7), When::Near(mouth, 16.0)) });
                }
            }
            // The two behind the volcano's cup dance when a ball comes up.
            Theme::Volcano => {
                for side in [-1.0, 1.0] {
                    let mut m = Shape::new();
                    props::tiki_head(&mut m, if side < 0.0 { TANGERINE } else { AQUA });
                    let home = stand(hole.cup.0 + side * 9.0, LAWN, hole.to + 3.0, -side * 0.25);
                    add(m, Quirk { phase: side * 0.24, burst: Some((SPARKS, 6.0)), ..quirk(home, Trick::Hop(1.5), When::Near(cup, 15.0)) });
                }
            }
            Theme::Casino => {
                for k in 0..3 {
                    let home = props::jackpot(hole) * Transform::from_xyz(k as f32 * 2.6 - 2.6, 7.6, 1.08);
                    let burst = Some((GOLD, -3.0)).filter(|_| k == 1);
                    add(reel(), Quirk { phase: k as f32, burst, ..quirk(home, Trick::Reel, When::Near(cup, 13.0)) });
                }
            }
            // It has seen you.
            Theme::Bath => {
                let mut m = Shape::new();
                props::duck(&mut m, 6.0);
                let home = stand(hole.across.0 + 1.0, LAWN + 1.6, hole.to + 9.0, 0.5);
                add(m, quirk(home, Trick::Watch, When::Sunk));
                // Its breakfast.
                let mut m = Shape::new();
                props::duck(&mut m, 0.9);
                let place = by_cup(hole, 3.0, 3.0, true) + Vec3::Y * 0.45;
                add(m, Quirk { burst: Some((FOAM, 1.0)), ..quirk(towards(place, cup), Trick::Hop(1.8), When::Near(cup, 14.0)) });
            }
            // They greet with their putters whoever comes to the gate.
            Theme::Castle => {
                let s = hole.walls[hole.outline..].iter().map(|w| w.a.1).fold(f32::MAX, f32::min) - 3.0;
                for side in [-1.0, 1.0] {
                    let (left, right) = edges(hole, s);
                    let place = at(if side < 0.0 { left - 2.2 } else { right + 2.2 }, LAWN, s);
                    let home = towards(place, at(0.0, LAWN, s - 5.0));
                    add(knight(), quirk(home, Trick::Salute(0.0), When::Sunk));
                    let hand = home * Transform::from_xyz(side * 1.0, 2.5, 0.5);
                    add(lance(), quirk(hand, Trick::Salute(1.15), When::Near(at(0.0, 0.0, s), 17.0)));
                }
            }
        }
    }
}

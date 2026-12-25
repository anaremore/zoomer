//! Top Dollah: the one machine of its kind, at the end of the island towards the door. Dollah is an armadillo with a
//! golden shell, rich, half asleep, and a perfect golf ball when he rolls up. The machine is his car, which stands in
//! here because he can. Nobody else in the room is this pale, or this slow.
//!
//! Everything is drawn from the middle of its front on the floor, which looks along +z: see `place`.

use protocol::slots::{LOT, SPOTS, STAKE, Symbol::{self, *}, THREE_THERE as THREE, TWO_THERE as TWO};
use sim::casino::DOLLAH;

use super::{glass::{DIGITS, FLOOR, NEXT, ROUND, STRIP, Size, lamp, on_drum, out}, kit::*, reels::Won, symbols::{Finish, INK, Pen}, *};
use crate::finale::thousands;

const IVORY: Rgb = 0xFBF0DC;
const IVORY_SHADE: Rgb = 0xDCC49C;
const SHINE: Rgb = 0xFFE49A;
const OLD_GOLD: Rgb = 0xB87A1E;
const WINE: Rgb = 0xA82E54;
const VELVET: Rgb = 0x2B1838;
const DARK: Rgb = 0x160C20;
const RUBBER: Rgb = 0x2A2430;
const PAPER: Rgb = 0xFFFDF2;
const CHROMES: [Rgb; 4] = [0x9FB0B8, 0xF4F1E6, 0xC9D2D6, 0x4C5663];

/// The middle of its front on the floor.
fn place() -> Transform {
    reels::place(DOLLAH)
}

/// The middle of the glass. Everything on it is half as large again as on the other machines.
pub fn glass() -> Transform {
    Transform::from_xyz(0.0, 1.52, -0.34).with_scale(Vec3::splat(1.5))
}

/// All that never moves, already lit.
pub fn draw(m: &mut Shape) {
    let (mut it, mut there) = (Shape::new(), Shape::new());
    machine(&mut it);
    there.add(&it, place());
    let glows = there.take(|f| f.colors[0][3] == 0.0);
    m.add(&spotlit(&light::fine(&there)), Transform::IDENTITY);
    glows.iter().for_each(|f| m.put(f));
}

/// As the lamps of the room show it, and one more from the side of the door, that is only for him.
fn spotlit(there: &Shape) -> Shape {
    let lamp = place() * v(-2.6, 4.9, 3.4);
    let mut out = Shape::new();
    for mut face in light::lamplight(there).faces() {
        if face.colors[0][3] != 0.0 {
            for i in 0..3 {
                let to = lamp - face.at[i];
                let far = to.length();
                let much = (0.25 + 0.75 * (to / far).dot(face.normals[i]).max(0.0)) * (1.0 - (far / 9.0).powi(2)).max(0.0).powi(2) * 1.35;
                face.colors[i][3] = (face.colors[i][3] + much).min(Surface::Lamplit.number() + 0.95);
            }
        }
        out.put(&face);
    }
    out
}

pub fn machine(m: &mut Shape) {
    body(m);
    nose(m);
    dashboard(m);
    windscreen(m);
    header(m);
    sign(m);
    let mut side = Shape::new();
    flank(&mut side);
    let mut left = Shape::new();
    left.add(&side, Transform::from_rotation(Quat::from_rotation_y(-FRAC_PI_2)));
    m.add(&left, Transform::IDENTITY);
    m.add(left.mirrored(), Transform::IDENTITY);
}

/// His lever, or his seat while nobody has it, as his lamps show them.
pub fn moving(lever: bool) -> Shape {
    let at = if lever { reels::part_at(DOLLAH, true) } else { reels::stool_at(DOLLAH, 0.0) };
    let (mut it, mut there, mut back) = (Shape::new(), Shape::new(), Shape::new());
    if lever { it = self::lever() } else { seat(&mut it) }
    there.add(&it, at);
    back.add(&spotlit(&there), Transform::from_matrix(at.to_matrix().inverse()));
    back
}

// ------------------------------------------------------------------- What moves, slower than everything else in the room

/// Something on his machine that moves, drawn in every way that it can be: like the pages of a flip book.
#[derive(Component)]
pub struct Lives {
    what: What,
    pages: Vec<Handle<Mesh>>,
}

enum What {
    Himself,
    /// Those of his portrait and of the car. They are always equally tired.
    Lids,
    /// The light that runs up to his name, and which of its three parts.
    Lamps(usize),
    /// What a win leaves in the mouth.
    Heap,
}

/// The pages of Dollah on his tee: rolled up, three on the way, and then his eyes open.
const OPENS: [(f32, f32); 7] = [(0.0, 1.2), (0.28, 1.2), (0.55, 1.2), (0.80, 1.2), (1.0, 1.2), (1.0, 0.66), (1.0, 0.42)];
/// The one on which he sleeps: his shell is never quite closed, as somebody has to see who that is.
const NAPS: usize = 2;
/// The page on which he stands.
const STANDS: usize = OPENS.len();
/// How many pages there are for the lids, from wide open to asleep.
const LIDS: usize = 9;

pub fn liven(commands: &mut Commands, meshes: &mut Assets<Mesh>, ink: &Handle<Ink>, tag: &Ground) {
    let tee = place() * on_the_tee();
    let mut add = |what: What, home: Transform, pages: Vec<Shape>| {
        let pages: Vec<_> = pages.iter().map(|page| {
            let (mut there, mut back) = (Shape::new(), Shape::new());
            there.add(page, home);
            back.add(&spotlit(&there), Transform::from_matrix(home.to_matrix().inverse()));
            meshes.add(back.build())
        }).collect();
        // As they are while nobody is near: half asleep, with one part of the lamps on and nothing won.
        let (page, shown) = match what { What::Himself => (NAPS, true), What::Lids => (LIDS / 2, true), What::Lamps(turn) => (0, turn == 0), What::Heap => (0, false) };
        let shown = if shown { Visibility::Inherited } else { Visibility::Hidden };
        commands.spawn((tag.clone(), Mesh3d(pages[page].clone()), MeshMaterial3d(ink.clone()), home, shown, Lives { what, pages }, bevy::light::NotShadowCaster));
    };
    add(What::Himself, tee, OPENS.map(|(open, lids)| curled(open, lids)).into_iter().chain([stands()]).collect());
    add(What::Lids, place(), (0..LIDS).map(|i| lids(i as f32 / (LIDS - 1) as f32)).collect());
    for turn in 0..3 {
        add(What::Lamps(turn), place(), vec![runs(turn)]);
    }
    add(What::Heap, place(), vec![heap(false), heap(true)]);
}

/// Eased at both ends.
fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How far to one side he looks: only from there one sees how long his nose is.
const ASIDE: f32 = 0.80;

/// He naps with his nose out, wakes up for six seconds, rolls up, and turns over to the other side. That takes 14 seconds.
fn on_his_tee(t: f32) -> (usize, Transform) {
    const ROUND: f32 = 14.0;
    let side = if (t / ROUND) as u32 % 2 == 0 { ASIDE } else { -ASIDE };
    let t = t % ROUND;
    let page = match t {
        ..6.2 => NAPS,
        ..6.4 => 3,
        ..6.9 => 4,
        ..7.3 => 5,
        ..9.4 => 6,
        // Both eyes shut for a moment. It is late, it always is.
        ..9.6 => 5,
        ..9.75 => 4,
        ..9.95 => 5,
        ..11.9 => 6,
        ..12.2 => 5,
        ..12.5 => 4,
        ..12.7 => 3,
        ..12.9 => 2,
        ..13.0 => 1,
        ..13.8 => 0,
        _ => 1,
    };
    // Over to the other side the long way, as a ball does.
    let turn = side + (TAU - 2.0 * side) * smooth((t - 12.9) / 1.0);
    let looks = 0.14 * ((t - 7.0) * 1.9).sin() * smooth((t - 6.9) / 0.5) * smooth((12.1 - t) / 0.5);
    let grows = 0.035 * ((t - 6.2) / 0.9).clamp(0.0, 1.0) * ((t - 6.2) * 7.0).sin() * (1.0 - (t - 6.2) / 0.9).max(0.0) + 0.010 * (t * 1.6).sin() * smooth((6.0 - t) / 0.4);
    (page, Transform::from_rotation(Quat::from_rotation_y(turn + looks)).with_scale(v(1.0 - grows, 1.0 + grows, 1.0 - grows)))
}

/// He nods off, and catches himself. The lids go from 0, wide open, to 1.
fn tired(t: f32) -> f32 {
    match t % 6.0 {
        ..2.6 => 0.5,
        t @ ..4.2 => 0.5 + 0.5 * smooth((t - 2.6) / 1.6),
        ..5.0 => 1.0,
        t @ ..5.25 => mix(1.0, 0.25, (t - 5.0) / 0.25),
        t => mix(0.25, 0.5, smooth((t - 5.4) / 0.5)),
    }
}

pub fn lives(time: Res<Time<Real>>, game: Res<Game>, won: Res<Won>, mut all: Query<(&Lives, &mut Transform, &mut Visibility, &mut Mesh3d)>) {
    if game.world.road != Road::Casino || !game.world.foot.is_some_and(|f| f.s > casino::FRONT - 12.0) {
        return;
    }
    let t = time.elapsed_secs();
    let mood = won.moods.iter().find(|m| m.machine == DOLLAH);
    let win = mood.and_then(|m| m.win);
    let large = win.filter(|w| w.0 >= Size::Good);
    let jackpot = win.filter(|w| w.0 == Size::Jackpot).map(|w| w.1);
    for (it, mut place, mut shown, mut mesh) in &mut all {
        let mut seen = true;
        let page = match it.what {
            What::Himself => {
                seen = !mood.is_some_and(|m| m.away);
                let home = self::place() * on_the_tee();
                let (page, by) = match (jackpot, large) {
                    // Up on his feet, both paws in the air, until the song is over. Then he remembers how tired he is.
                    (Some(since), _) if since < 8.4 => {
                        let page = match since { ..0.15 => 2, ..0.3 => 3, ..0.5 => 6, ..7.6 => STANDS, ..8.0 => 5, _ => 3 };
                        let up = smooth((since - 0.5) / 0.5) * smooth((7.6 - since) / 0.4);
                        let sways = (since * 2.4).sin() * 0.09 * up;
                        let hop = (((since - 0.5) / 0.45).clamp(0.0, 1.0) * PI).sin() * 0.16;
                        (page, Transform::from_xyz(0.0, hop, 0.0).with_rotation(Quat::from_rotation_z(sways) * Quat::from_rotation_y(sways * 2.5)))
                    }
                    // Or he has a look at who that was.
                    (_, Some((_, since))) if since < 4.0 => {
                        let page = match since { ..0.3 => 2, ..0.45 => 3, ..0.7 => 5, ..3.2 => 6, ..3.4 => 5, ..3.6 => 4, ..3.8 => 3, _ => 2 };
                        (page, Transform::from_rotation(Quat::from_rotation_y(ASIDE) * Quat::from_rotation_z((since * 3.0).sin() * 0.06 * smooth((3.4 - since) / 0.6))))
                    }
                    _ => on_his_tee(t),
                };
                place.set_if_neq(home * by);
                page
            }
            What::Lids => {
                let shut = match win {
                    Some((size, since)) if since < size.lasts() => 0.5 - 0.5 * smooth(since / 0.25) * smooth((size.lasts() - since) / 0.5),
                    _ => tired(t),
                };
                (shut * (LIDS - 1) as f32).round() as usize
            }
            What::Lamps(turn) => {
                seen = match large {
                    // They swell, slowly: one part more at a time, and then all of them go out.
                    Some((size, since)) if since < size.lasts() => (since * 0.75).fract() * 5.0 > turn as f32 + 1.0,
                    _ => (t / 0.8) as usize % 3 == turn,
                };
                0
            }
            What::Heap => {
                seen = large.is_some_and(|w| w.1 > 0.4);
                usize::from(jackpot.is_some_and(|since| since > 1.4))
            }
        };
        shown.set_if_neq(if seen { Visibility::Inherited } else { Visibility::Hidden });
        if mesh.0 != it.pages[page] {
            mesh.0 = it.pages[page].clone();
        }
    }
}

/// Where the lamps of the step are, and those over the header.
fn step_lamps() -> impl Iterator<Item = Vec3> {
    (0..12).map(|i| v((i as f32 - 5.5) * 0.158, 0.060, 0.156))
}

fn top_lamps() -> impl Iterator<Item = Vec3> {
    (0..9).map(|i| v((i as f32 - 4.0) * 0.170, 2.5425, -0.151))
}

/// One part of the light: it runs from the middle of the step to both sides, over the header, and from the lower
/// corner of the sign around his name.
fn runs(turn: usize) -> Shape {
    let mut m = Shape::new();
    let on = |m: &mut Shape, at: Vec3, size: f32, far: f32| {
        if (far.round() as usize) % 3 == turn {
            m.glowing();
            disk_of(m, at + Vec3::Z * 0.004, size * 1.55, 7, 0xE8862E);
            lamp(m, at + Vec3::Z * 0.008, size * 1.22, (0xFFFDF2, 0xFFEBA8));
        }
    };
    for at in step_lamps() {
        on(&mut m, at, 0.022, at.x.abs() / 0.158 - 0.5);
    }
    for at in top_lamps() {
        on(&mut m, at, 0.019, at.x.abs() / 0.170);
    }
    for side in [-1.0f32, 1.0] {
        let mut plate = Shape::new();
        for (at, far) in logos::bulbs(side < 0.0) {
            on(&mut plate, at, 0.030, far);
        }
        m.add(&plate, on_the_sign(side));
    }
    m
}

/// His lids, on the portrait and on the car. 0 is wide awake, and 1 is most of the time.
fn lids(shut: f32) -> Shape {
    let mut m = Shape::new();
    let deep = print(&mut Shape::new(), Vec3::ZERO, |m| portrait(&mut Pen { m, finish: &PIN, at: Vec3::ZERO, size: PORTRAIT.1 }));
    print(&mut m, PORTRAIT.0 + Vec3::Z * (deep + symbols::LAYER), |m| tired_eyes(&mut Pen { m, finish: &PIN, at: Vec3::ZERO, size: PORTRAIT.1 }, shut));
    m.lit();
    let (x, y, z) = LIGHTS;
    for side in [-1.0f32, 1.0] {
        // A piece of a larger ball that comes down over the lamp.
        let mut cover = Shape::new();
        let low = mix(0.80, -1.05, shut);
        let rows: Vec<Vec<Vec3>> = (0..=5).map(|i| {
            let up = mix(low, 1.45, i as f32 / 5.0);
            let r = if i == 0 { 0.152 } else { 0.176 };
            (0..=12).map(|k| k as f32 / 12.0 * PI).map(|a| v(-a.cos() * r, up.sin() * a.sin() * r, up.cos() * a.sin() * r * 0.80)).collect()
        }).collect();
        cover.skin(&rows, |i, _| Some([OLD_GOLD, 0xF1DCB6, IVORY, IVORY, IVORY][i]));
        m.add(&cover, Transform::from_xyz(side * x, y + 0.004, z - 0.014).with_rotation(Quat::from_rotation_z(-side * 0.13)));
    }
    m
}

/// More money than fits into a mouth, or nearly.
fn heap(full: bool) -> Shape {
    let mut m = Shape::new();
    let mut put = |i: i32, c: Vec3, flat: f32| {
        let r = |k: i32| rand(i + 900, k);
        coin(&mut m, c + v(r(1) - 0.5, (r(2) - 0.5) * 0.5, r(3) - 0.5) * 0.02, Quat::from_euler(EulerRot::YXZ, (r(4) - 0.5) * 1.2, flat + (r(5) - 0.5) * 0.5, (r(6) - 0.5) * 0.6), 0.046);
    };
    let rows: &[(i32, f32)] = if full { &[(10, 0.500), (9, 0.545), (8, 0.590), (6, 0.635), (4, 0.675)] } else { &[(8, 0.500), (5, 0.540), (3, 0.575)] };
    for (row, &(count, y)) in rows.iter().enumerate() {
        for k in 0..count {
            let x = (k as f32 + 0.5) / count as f32 * 2.0 - 1.0;
            put(row as i32 * 20 + k, v(x * count as f32 * 0.036, y - x * x * 0.02, 0.018 - row as f32 * 0.004), 1.0);
        }
    }
    if full {
        // Some of it has got as far as the bumper, and the step.
        for (i, (x, y, z)) in [(-0.27, 0.318, 0.075), (-0.19, 0.318, 0.070), (0.24, 0.318, 0.075), (0.02, 0.318, 0.080), (0.06, 0.333, 0.072), (-0.33, 0.128, 0.110), (0.31, 0.128, 0.115), (0.36, 0.141, 0.105), (0.52, 0.128, 0.100)].into_iter().enumerate() {
            put(200 + i as i32, v(x, y, z), 0.05);
        }
    }
    m
}

// ------------------------------------------------------------------- What all of it is bent from

/// A floor plan with round corners, once around and back to where it began: half as wide, its front and its back.
fn plan(w: f32, front: f32, back: f32, r: f32) -> Vec<Vec2> {
    const STEPS: usize = 4;
    let middles = [(w - r, back + r), (r - w, back + r), (r - w, front - r), (w - r, front - r)];
    let mut all: Vec<Vec2> = middles.into_iter().enumerate().flat_map(|(i, c)| {
        (0..=STEPS).map(move |k| {
            let a = (i as f32 + k as f32 / STEPS as f32) * FRAC_PI_2;
            Vec2::new(c.0 + a.cos() * r, c.1 - a.sin() * r)
        })
    }).collect();
    all.push(all[0]);
    all
}

/// The plan, further out.
fn wider(plan: &[Vec2], by: f32) -> Vec<Vec2> {
    let n = plan.len() - 1;
    let way = |j: usize| {
        let d = (plan[j % n + 1] - plan[j % n]).normalize_or_zero();
        Vec2::new(-d.y, d.x)
    };
    (0..=n).map(|j| {
        let (a, b) = (way(j + n - 1), way(j));
        plan[j] + (a + b) * by / (1.0 + a.dot(b)).max(0.4)
    }).collect()
}

/// Walls around a plan. The profile says how far out they are at which height, from below.
fn sweep(m: &mut Shape, plan: &[Vec2], profile: &[(f32, f32)], round: bool, color: impl Fn(usize) -> Rgb) {
    let rows: Vec<Vec<Vec3>> = profile.iter().map(|&(out, y)| wider(plan, out).into_iter().map(|p| v(p.x, y, p.y)).collect()).collect();
    if round {
        m.skin(&rows, |i, _| Some(color(i)));
    } else {
        for (i, two) in rows.windows(2).enumerate() {
            m.skin(two, |_, _| Some(color(i)));
        }
    }
}

/// The roof over a plan.
fn lid(m: &mut Shape, plan: &[Vec2], y: f32, color: Rgb) {
    let c = plan.iter().skip(1).sum::<Vec2>() / (plan.len() - 1) as f32;
    for two in plan.windows(2) {
        m.tri(v(c.x, y, c.y), v(two[0].x, y, two[0].y), v(two[1].x, y, two[1].y), color);
    }
}

/// A smooth tube through some places, as thick as each says.
fn worm(m: &mut Shape, along: &[(Vec3, f32)], sides: usize, color: impl Fn(usize) -> Rgb) {
    let last = along.len() - 1;
    let rows: Vec<Vec<Vec3>> = along.iter().enumerate().map(|(i, &(at, r))| {
        let turn = Quat::from_rotation_arc(Vec3::Y, (along[(i + 1).min(last)].0 - along[i.saturating_sub(1)].0).normalize_or(Vec3::Y));
        (0..=sides).map(|k| (k % sides) as f32 / sides as f32 * TAU).map(|a| at + turn * v(a.cos() * r, 0.0, -a.sin() * r)).collect()
    }).collect();
    m.skin(&rows, |i, _| Some(color(i)));
}

/// Round in every direction.
fn egg(m: &mut Shape, c: Vec3, r: Vec3, detail: (usize, usize), color: Rgb) {
    let from = m.count();
    m.sphere(c, r, detail, |_, _| color);
    m.bend(from, |p| (p - c) / (r * r));
}

/// Rows of points, each as far to the front as it says, for whoever looks along -z.
fn hull(m: &mut Shape, rows: &[(Vec2, Vec2, f32)], ring: impl Fn(Vec2, Vec2) -> Vec<Vec2>, color: Rgb) {
    let rows: Vec<Vec<Vec3>> = rows.iter().map(|&(c, half, z)| ring(c, half).into_iter().map(|p| p.extend(z)).collect()).collect();
    m.skin(&rows, |_, _| Some(color));
}

/// Between a circle and a square, as fenders were.
fn squircle(c: Vec2, half: Vec2) -> Vec<Vec2> {
    const SIDES: usize = 20;
    let pull = |x: f32| x.abs().powf(0.62).copysign(x);
    (0..=SIDES).map(|i| (i % SIDES) as f32 / SIDES as f32 * TAU).map(|a| c + Vec2::new(pull(a.cos()), pull(a.sin())) * half).collect()
}

/// From one outline of a board to another.
fn funnel(m: &mut Shape, a: (Corner, (f32, f32), Vec3), b: (Corner, (f32, f32), Vec3), color: impl Fn(Vec2) -> Rgb) {
    let [p, q] = [a, b].map(|(corner, size, at)| corner.outline(size).into_iter().map(|p| at + p.extend(0.0)).collect::<Vec<_>>());
    for i in 0..p.len() {
        let j = (i + 1) % p.len();
        let along = (p[j] - p[i]).truncate().normalize_or_zero();
        m.quad(p[i], p[j], q[j], q[i], color(Vec2::new(along.y, -along.x)));
    }
}

/// A flat piece between two lines, that is as thick as from `z.0` to `z.1`. Seen along -z, the first line is on the right.
fn blade(m: &mut Shape, right: &[(f32, f32)], left: &[(f32, f32)], z: (f32, f32), face: Rgb, edge: Rgb) {
    let p = |d: (f32, f32), z: f32| v(d.0, d.1, z);
    for i in 0..right.len() - 1 {
        let (a, b, c, d) = (left[i], right[i], right[i + 1], left[i + 1]);
        m.quad(p(a, z.1), p(b, z.1), p(c, z.1), p(d, z.1), face);
        m.quad(p(b, z.1), p(b, z.0), p(c, z.0), p(c, z.1), edge);
        m.quad(p(a, z.0), p(a, z.1), p(d, z.1), p(d, z.0), edge);
    }
    let n = right.len() - 1;
    m.quad(p(left[n], z.1), p(right[n], z.1), p(right[n], z.0), p(left[n], z.0), edge);
}

/// Bulbs along a line, off for now.
pub fn dim(m: &mut Shape, at: Vec3, size: f32) {
    m.glowing();
    let p = |i: usize| at + (Vec2::from_angle(i as f32 / 6.0 * TAU) * size).extend(0.0);
    for i in 0..6 {
        m.tri(p(i), p(i + 1), at + v(-0.15, 0.2, 0.6) * size, if (1..4).contains(&i) { 0xF0BE78 } else { 0xB87A3A });
    }
    m.lit();
}

// ------------------------------------------------------------------- The car

fn body(m: &mut Shape) {
    m.lit();
    // The step it stands on.
    let foot = plan(1.02, 0.17, -1.03, 0.16);
    sweep(m, &foot, &[(0.0, 0.0), (0.0, 0.025), (-0.018, 0.034), (-0.018, 0.086), (0.0, 0.095), (0.0, 0.115), (-0.02, 0.125)], false, |i| [OLD_GOLD, OLD_GOLD, VELVET, OLD_GOLD, GOLD, SHINE][i]);
    lid(m, &wider(&foot, -0.02), 0.125, GOLD);
    step_lamps().for_each(|at| dim(m, at, 0.022));
    let low = plan(0.84, -0.17, -0.98, 0.08);
    sweep(m, &low, &[(0.0, 0.125), (0.0, 0.94)], false, |_| IVORY_SHADE);
    // The cabin behind the glass, and what the roof lies on.
    let cabin = plan(0.86, -0.37, -0.98, 0.10);
    sweep(m, &cabin, &[(0.03, 0.90), (0.03, 0.955), (0.0, 0.975), (0.0, 1.925), (0.035, 1.945), (0.035, 1.985), (0.0, 2.0)], false, |i| [GOLD, SHINE, IVORY, GOLD, GOLD, SHINE][i]);
    let top = plan(0.80, -0.20, -0.96, 0.14);
    sweep(m, &top, &[(0.0, 1.985), (0.0, 2.505), (0.045, 2.52), (0.045, 2.565), (0.0, 2.58)], false, |i| [IVORY, OLD_GOLD, GOLD, SHINE][i]);
    lid(m, &top, 2.58, GOLD);
    top_lamps().for_each(|at| dim(m, at, 0.019));
    // The roof is down. It always is, there is no weather in here.
    for (i, (z, y, r)) in [(-0.30, 2.625, 0.085), (-0.46, 2.655, 0.105), (-0.65, 2.665, 0.115), (-0.84, 2.645, 0.10)].into_iter().enumerate() {
        let w = 0.74 - (i % 2) as f32 * 0.04;
        let across = [(-w - 0.06, 0.0), (-w - 0.045, 0.6), (-w, 1.0), (w, 1.0), (w + 0.045, 0.6), (w + 0.06, 0.0)].map(|(x, k)| (v(x, y, z), r * k));
        worm(m, &across, 9, |_| if i % 2 == 0 { 0xF3E2BF } else { IVORY });
        for x in [-0.46, 0.46] {
            worm(m, &[(v(x - 0.035, y, z), r + 0.004), (v(x - 0.035, y, z), r + 0.012), (v(x + 0.035, y, z), r + 0.012), (v(x + 0.035, y, z), r + 0.004)], 9, |_| WINE);
        }
    }
}

const LIGHTS: (f32, f32, f32) = (0.695, 0.655, 0.085);

/// Fenders, two lamps with heavy lids, and a mouth full of teeth and money.
fn nose(m: &mut Shape) {
    let (x, y, z) = LIGHTS;
    for side in [-1.0f32, 1.0] {
        let c = Vec2::new(side * 0.695, 0.53);
        let half = Vec2::new(0.222, 0.385);
        hull(m, &[(c, half, -0.96), (c, half, -0.08), (c, half * 0.965, -0.01), (c, half * 0.88, 0.045), (c, half * 0.74, 0.078), (c, half * 0.45, 0.092), (c, Vec2::ZERO, 0.094)], squircle, IVORY);
        // The back of it, for whoever comes along the aisle.
        let back = squircle(c, half);
        for two in back.windows(2) {
            m.tri(c.extend(-0.96), two[1].extend(-0.96), two[0].extend(-0.96), IVORY_SHADE);
        }
        let mut lamp = Shape::new();
        lamp.lathe(Vec3::ZERO, &[(0.186, -0.10), (0.186, 0.015), (0.172, 0.040), (0.150, 0.046), (0.146, 0.030)], 18, |i| [OLD_GOLD, GOLD, SHINE, OLD_GOLD][i]);
        lamp.glowing();
        lamp.lathe(Vec3::ZERO, &[(0.147, 0.028), (0.110, 0.060), (0.055, 0.078), (0.0, 0.082)], 16, |i| [0xFFD98A, 0xFFF0C0, 0xFFFBE8][i]);
        lamp.lit();
        let there = Transform::from_xyz(side * x, y, z - 0.03).with_rotation(Quat::from_rotation_x(FRAC_PI_2));
        m.add(&lamp, there);
        // It is looking at the seat, more or less.
        let mut eye = Shape::new();
        eye.glowing();
        for (r, z, color) in [(0.058, 0.0, OLD_GOLD), (0.046, 0.005, INK)] {
            disk_of(&mut eye, v(0.0, 0.0, z), r, 14, color);
        }
        disk_of(&mut eye, v(-0.016, 0.004, 0.010), 0.013, 10, PAPER);
        m.add(&eye, Transform::from_xyz(side * x - side * 0.018, y - 0.055, z + 0.053));
        // The lid moves: see `lids`.
        // Below: where he would signal, if he ever turned.
        let mut turn = Shape::new();
        turn.lathe(Vec3::ZERO, &[(0.052, -0.05), (0.052, 0.012), (0.040, 0.020)], 10, |i| [OLD_GOLD, GOLD][i]);
        turn.glowing();
        turn.lathe(Vec3::ZERO, &[(0.041, 0.018), (0.028, 0.034), (0.0, 0.040)], 10, |i| [0xFF8A3C, 0xFFB45E][i]);
        m.add(&turn, Transform::from_xyz(side * 0.725, 0.395, 0.086).with_rotation(Quat::from_rotation_x(FRAC_PI_2)));
    }
    // The mouth: gold lips around a dark hole.
    let at = v(0.0, 0.625, 0.0);
    let (wide, corner) = ((0.94, 0.50), Corner::Round(0.17));
    let less = |by: f32| (corner.inside(by), (wide.0 - by * 2.0, wide.1 - by * 2.0));
    let ring = |by: f32, z: f32| { let (corner, size) = less(by); (corner, size, at + Vec3::Z * z) };
    funnel(m, ring(0.0, -0.17), ring(0.0, 0.020), |_| OLD_GOLD);
    funnel(m, ring(0.0, 0.020), ring(0.018, 0.045), |way| if way.y > 0.3 { SHINE } else { OLD_GOLD });
    funnel(m, ring(0.018, 0.045), ring(0.040, 0.045), |_| GOLD);
    funnel(m, ring(0.040, 0.045), ring(0.055, 0.020), |way| if way.y > 0.3 { OLD_GOLD } else { SHINE });
    funnel(m, ring(0.055, 0.020), ring(0.060, -0.150), |way| if way.y < -0.5 { WINE } else { VELVET });
    m.glowing();
    let (inner, size) = less(0.060);
    signs::sheet(m, at - Vec3::Z * 0.150, size, inner, DARK);
    m.lit();
    for i in 0..9 {
        // The middle ones are the longest, as in every honest grin.
        let k = (i as f32 - 4.0) / 4.0;
        let long = mix(0.235, 0.150, k * k);
        tooth(m, v(k * 0.340, 0.812 - k * k * 0.018, -0.030), 0.033, long);
    }
    // What the last ones left in it.
    for i in 0..22 {
        let r = |k: i32| rand(i + 300, k);
        let x = (i as f32 + 0.5) / 22.0 * 2.0 - 1.0;
        let row = (i % 3) as f32;
        let c = v(x * 0.33, 0.462 + row * 0.024 * (1.0 - x * x) + r(1) * 0.010, -0.085 + (i % 2) as f32 * 0.070 + r(2) * 0.02);
        coin(m, c, Quat::from_euler(EulerRot::YXZ, (r(3) - 0.5) * 0.9, 0.35 + r(4) * 1.0, (r(5) - 0.5) * 0.7), 0.044);
    }
    bumper(m);
}

fn disk_of(m: &mut Shape, c: Vec3, r: f32, sides: usize, color: Rgb) {
    // From one corner, that is two faces less.
    let p = |i: usize| c + (Vec2::from_angle(i as f32 / sides as f32 * TAU) * r).extend(0.0);
    for i in 1..sides - 1 {
        m.tri(p(0), p(i), p(i + 1), color);
    }
}

/// Thick, round in front, and hanging from the upper lip.
fn tooth(m: &mut Shape, top: Vec3, w: f32, long: f32) {
    let shape = [(-1.0f32, -0.7f32), (-0.86, 0.25), (-0.4, 0.8), (0.4, 0.8), (0.86, 0.25), (1.0, -0.7)];
    let row = |y: f32, k: f32| -> Vec<Vec3> { shape.iter().map(|&(x, z)| top + v(x * w * k, y, z * w * mix(0.6, 1.0, k))).collect() };
    m.skin(&[row(-long, 0.35), row(-long + 0.010, 0.75), row(-long + 0.030, 1.0), row(0.0, 1.0)], |_, j| Some([0xB9C3C6, 0xE7E6DC, PAPER, 0xE7E6DC, 0xB9C3C6][j]));
    let low = row(-long, 0.35);
    for i in 1..low.len() - 1 {
        m.tri(low[0], low[i + 1], low[i], 0xB9C3C6);
    }
}

/// With a tee on it, which is the only money he knows.
fn coin(m: &mut Shape, at: Vec3, turn: Quat, r: f32) {
    let mut it = Shape::new();
    let thick = 0.013;
    it.lathe(Vec3::ZERO, &[(r, 0.0), (r, thick)], 8, |_| OLD_GOLD);
    let p = |x: f32, z: f32, y: f32| v(x * r, y, z * r);
    let edge = |i: usize| ((i as f32 / 8.0 * TAU).cos(), -(i as f32 / 8.0 * TAU).sin());
    for i in 0..8 {
        let (a, b) = (edge(i), edge(i + 1));
        it.tri(v(0.0, thick, 0.0), p(a.0, a.1, thick), p(b.0, b.1, thick), GOLD);
    }
    let up = thick + 0.0045;
    it.tri(p(-0.13, -0.30, up), p(0.0, 0.62, up), p(0.13, -0.30, up), OLD_GOLD);
    it.quad(p(-0.46, -0.30, up), p(0.46, -0.30, up), p(0.46, -0.52, up), p(-0.46, -0.52, up), OLD_GOLD);
    m.add(&it, Transform::from_translation(at).with_rotation(turn));
}

/// Chrome that goes around both corners, with two bullets, and the plate between them.
fn bumper(m: &mut Shape) {
    let around: Vec<Vec2> = [(-0.945, -0.16), (-0.945, 0.02), (-0.90, 0.085), (-0.80, 0.115), (-0.45, 0.125), (0.45, 0.125), (0.80, 0.115), (0.90, 0.085), (0.945, 0.02), (0.945, -0.16)].map(Vec2::from).to_vec();
    let row = |out: f32, y: f32| -> Vec<Vec3> {
        (0..around.len()).map(|j| {
            let way = (around[(j + 1).min(around.len() - 1)] - around[j.saturating_sub(1)]).normalize_or_zero();
            let p = around[j] + Vec2::new(-way.y, way.x) * out;
            v(p.x, y, p.y)
        }).collect()
    };
    for (i, (a, b)) in [((-0.03, 0.165), (0.012, 0.180)), ((0.012, 0.180), (0.022, 0.222)), ((0.022, 0.222), (0.022, 0.262)), ((0.022, 0.262), (0.006, 0.300)), ((0.006, 0.300), (-0.05, 0.312))].into_iter().enumerate() {
        m.skin(&[row(a.0, a.1), row(b.0, b.1)], |_, _| Some([CHROMES[3], CHROMES[0], CHROMES[2], CHROMES[1], CHROMES[1]][i]));
    }
    for side in [-1.0f32, 1.0] {
        let mut bullet = Shape::new();
        bullet.lathe(Vec3::ZERO, &[(0.082, -0.03), (0.082, 0.012), (0.070, 0.022), (0.066, 0.050), (0.048, 0.085), (0.024, 0.105), (0.0, 0.112)], 16, |i| [OLD_GOLD, SHINE, OLD_GOLD, GOLD, GOLD, SHINE][i]);
        m.add(&bullet, Transform::from_xyz(side * 0.40, 0.243, 0.135).with_rotation(Quat::from_rotation_x(FRAC_PI_2)));
    }
    // At one side, as the seat is before the middle.
    signs::board(m, v(-0.655, 0.238, 0.178), (0.335, 0.130), Corner::Round(0.022), (0.05, 0.010), OLD_GOLD, IVORY);
    write(m, Face::Road, "NO RUSH", v(-0.655, 0.238, 0.184), 0.086, 0.285, VELVET);
}

/// Rose leather with two real buttons: a putter and a driver.
fn dashboard(m: &mut Shape) {
    let profile = [(0.02, 0.930), (0.135, 0.938), (0.172, 0.958), (0.176, 0.985), (0.158, 1.012), (0.015, 1.128), (-0.015, 1.140), (-0.06, 1.142), (-0.12, 1.120)];
    let w = 0.845;
    // It ends in a round corner on both sides.
    let row = |(z, y): (f32, f32)| -> Vec<Vec3> {
        let k = |by: f32| mix(-0.10, z, by);
        vec![v(-w, y, -0.12), v(-w, y, k(0.55)), v(-w + 0.028, y, k(0.88)), v(-w + 0.075, y, z), v(w - 0.075, y, z), v(w - 0.028, y, k(0.88)), v(w, y, k(0.55)), v(w, y, -0.12)]
    };
    let rows: Vec<Vec<Vec3>> = profile.into_iter().map(row).collect();
    m.skin(&rows[..5], |i, _| Some([WINE, WINE, ROSE, ROSE][i]));
    m.skin(&rows[4..6], |_, _| Some(ROSE));
    m.skin(&rows[5..], |_, _| Some(0xFF7C98));
    // On the slope of it.
    let mut on = Shape::new();
    for (i, x) in [-0.655f32, -0.485, -0.315].into_iter().enumerate() {
        dial(&mut on, v(x, 0.0, 0.0), 0.068, i);
    }
    for (hard, (x, size, club_size, top, side)) in [false, true].map(|hard| (hard, KNOBS[usize::from(hard)])) {
        button(&mut on, v(x, 0.0, 0.0), size, top, side);
        on.glowing();
        club(&mut on, v(x, 0.0, 0.036), club_size, hard, VELVET);
        on.lit();
    }
    // The key is in it. Who would dare.
    on.lathe_z(v(0.485, 0.0, 0.0), &[(0.048, -0.01), (0.048, 0.012), (0.034, 0.018), (0.0, 0.018)], 14, |i| [OLD_GOLD, GOLD, SHINE][i]);
    on.cube(v(0.485, 0.0, 0.034), v(0.014, 0.046, 0.036), CHROMES[2]);
    egg(&mut on, v(0.485, -0.062, 0.040), Vec3::splat(0.030), (7, 12), PAPER);
    for x in [0.625, 0.735] {
        on.lathe_z(v(x, 0.0, 0.0), &[(0.044, -0.01), (0.044, 0.020), (0.036, 0.032), (0.018, 0.034), (0.0, 0.028)], 14, |i| [CHROMES[2], CHROMES[1], CHROMES[2], CHROMES[0]][i]);
    }
    m.add(&on, on_the_slope());
}

/// Where on the slope the two are, how large they and the clubs on them are, and their colors.
const KNOBS: [(f32, (f32, f32), f32, Rgb, Rgb); 2] = [(-0.085, (0.20, 0.115), 0.060, IVORY, IVORY_SHADE), (0.215, (0.32, 0.130), 0.066, GOLD, OLD_GOLD)];

/// One of them while it is the one: a larger cap over it, with a rim in the color of the places where he can end with it.
pub fn knob(m: &mut Shape, hard: bool) {
    let (_, (w, h), size, top, side) = KNOBS[usize::from(hard)];
    let rim = if hard { ROSE } else { AQUA };
    let corner = Corner::Round(0.034);
    let ring = |by: f32, z: f32| (corner.inside(by), (w - by * 2.0, h - by * 2.0), Vec3::Z * z);
    funnel(m, ring(-0.008, -0.004), ring(-0.008, 0.026), |_| side);
    funnel(m, ring(-0.008, 0.026), ring(0.008, 0.032), |_| rim);
    let (inner, less, c) = ring(0.008, 0.032);
    signs::sheet(m, c, less, inner, signs::fade(top, 0xFFFFFF, 0.45));
    club(m, Vec3::Z * 0.038, size, hard, VELVET);
}

/// Where that is, from 0, all the way down, to 1.
pub fn knob_at(hard: bool, up: f32) -> Transform {
    on_the_slope() * Transform::from_xyz(KNOBS[usize::from(hard)].0, 0.0, 0.008 + 0.026 * up)
}

/// In the middle of the slope of the dashboard.
fn on_the_slope() -> Transform {
    let (low, high) = (v(0.0, 1.012, 0.158), v(0.0, 1.128, 0.015));
    let way = (high - low).normalize();
    Transform::from_translation((low + high) / 2.0).with_rotation(Quat::from_rotation_x(way.y.asin() - FRAC_PI_2))
}

trait Turned {
    fn lathe_z(&mut self, at: Vec3, profile: &[(f32, f32)], sides: usize, color: impl Fn(usize) -> Rgb);
}

impl Turned for Shape {
    /// Like `lathe`, but towards +z.
    fn lathe_z(&mut self, at: Vec3, profile: &[(f32, f32)], sides: usize, color: impl Fn(usize) -> Rgb) {
        let mut it = Shape::new();
        if self.number() != 1.0 {
            it.numbered(self.number());
        }
        it.lathe(Vec3::ZERO, profile, sides, color);
        self.add(&it, Transform::from_translation(at).with_rotation(Quat::from_rotation_x(FRAC_PI_2)));
    }
}

/// How fast, how full, and how tired. Only the last one goes up in here.
fn dial(m: &mut Shape, at: Vec3, r: f32, which: usize) {
    m.lathe_z(at, &[(r, -0.02), (r, 0.014), (r - 0.007, 0.022), (r - 0.014, 0.014)], 18, |i| [OLD_GOLD, SHINE, OLD_GOLD][i]);
    m.glowing();
    disk_of(m, at + Vec3::Z * 0.008, r - 0.010, 18, [0xFFF1D0, 0xFFF1D0, 0xBFF3E4][which]);
    let ray = |a: f32, from: f32, to: f32, w: f32, z: f32, color: Rgb, m: &mut Shape| {
        let (way, side) = (Vec2::from_angle(a), Vec2::from_angle(a + FRAC_PI_2) * w);
        let p = |r: f32, s: f32| at + (way * r + side * s).extend(z);
        m.quad(p(from, 1.0), p(from, -1.0), p(to, -0.6), p(to, 0.6), color);
    };
    for i in 0..7 {
        ray(mix(PI * 1.10, -PI * 0.10, i as f32 / 6.0), r * 0.62, r * 0.80, 0.0028, 0.012, if i > 4 { ROSE } else { VELVET }, m);
    }
    ray([PI * 1.08, PI * 0.72, -PI * 0.06][which], 0.0, r * 0.66, 0.0045, 0.017, WINE, m);
    write(m, Face::Road, ["MPH", "GAS", "NAP"][which], at + v(0.0, -r * 0.46, 0.012), 0.027, r * 1.0, VELVET);
    m.lit();
}

fn button(m: &mut Shape, at: Vec3, (w, h): (f32, f32), top: Rgb, side: Rgb) {
    let corner = Corner::Round(0.030);
    let ring = |by: f32, z: f32| (corner.inside(by), (w - by * 2.0, h - by * 2.0), at + Vec3::Z * z);
    funnel(m, ring(-0.012, -0.03), ring(-0.012, 0.008), |_| VELVET);
    funnel(m, ring(-0.012, 0.008), ring(0.002, 0.008), |_| VELVET);
    funnel(m, ring(0.002, 0.0), ring(0.002, 0.020), |_| side);
    funnel(m, ring(0.002, 0.020), ring(0.012, 0.030), |way| if way.y > 0.3 { signs::fade(top, 0xFFFFFF, 0.6) } else { side });
    let (inner, size, c) = ring(0.012, 0.030);
    m.glowing();
    signs::sheet(m, c, size, inner, top);
    m.lit();
}

/// What it takes to get him home: flat and narrow, or with a big head.
fn club(m: &mut Shape, at: Vec3, size: f32, driver: bool, color: Rgb) {
    let p = |x: f32, y: f32| at + v(x, y, 0.0) * size;
    m.quad(p(0.62, 0.86), p(0.50, 0.78), p(-0.40, -0.52), p(-0.26, -0.56), color);
    if driver {
        let head: Vec<Vec2> = [(-1.10, -0.50), (-0.98, -0.84), (-0.55, -0.92), (-0.05, -0.76), (-0.16, -0.42), (-0.62, -0.18), (-0.98, -0.24)].map(|p| Vec2::from(p) * size).to_vec();
        let c = Vec2::new(-0.55, -0.55) * size;
        fan(m, at + c.extend(0.0), &head.iter().map(|p| *p - c).collect::<Vec<_>>(), color);
        disk_of(m, p(0.85, -0.66), size * 0.22, 12, color);
    } else {
        m.quad(p(-1.05, -0.84), p(-0.10, -0.84), p(-0.10, -0.50), p(-1.05, -0.50), color);
        disk_of(m, p(0.62, -0.66), size * 0.20, 12, color);
    }
}

// ------------------------------------------------------------------- The glass

/// How wide and high the windscreen is, and the way in to the reels.
const SCREEN: (f32, f32) = (1.79, 0.845);
const REELS: (f32, f32) = (1.135, 0.705);
const LIP: f32 = -0.085;

fn windscreen(m: &mut Shape) {
    let c = v(0.0, 1.535, 0.0);
    let corner = Corner::Round(0.17);
    let ring = |by: f32, z: f32| (corner.inside(by), (SCREEN.0 - by * 2.0, SCREEN.1 - by * 2.0), c + Vec3::Z * z);
    funnel(m, ring(0.012, -0.37), ring(0.012, -0.205), |_| IVORY_SHADE);
    funnel(m, ring(0.012, -0.205), ring(-0.006, -0.200), |_| OLD_GOLD);
    funnel(m, ring(-0.006, -0.200), ring(-0.006, -0.172), |_| GOLD);
    funnel(m, ring(-0.006, -0.172), ring(0.0, -0.166), |_| SHINE);
    funnel(m, ring(0.0, -0.166), ring(0.0, LIP - 0.030), |way| if way.y > 0.4 { PAPER } else { CHROMES[1] });
    funnel(m, ring(0.0, LIP - 0.030), ring(0.020, LIP + 0.012), |way| if way.y > 0.3 { PAPER } else { CHROMES[0] });
    funnel(m, ring(0.020, LIP + 0.012), ring(0.034, LIP + 0.012), |_| CHROMES[2]);
    funnel(m, ring(0.034, LIP + 0.012), ring(0.046, LIP - 0.004), |way| if way.y > 0.3 { CHROMES[3] } else { CHROMES[1] });
    // The metal between the glass and the lists.
    let at = glass().translation;
    let way_in = Corner::Round(0.05);
    let (inside, size) = (corner.inside(0.046), (SCREEN.0 - 0.092, SCREEN.1 - 0.092));
    funnel(m, (inside, size, c + Vec3::Z * (LIP - 0.004)), (way_in, REELS, v(0.0, at.y, LIP - 0.004)), |_| VELVET);
    m.glowing();
    let front = v(0.0, at.y, LIP - 0.004);
    funnel(m, (way_in, REELS, front), (way_in, (1.100, 0.668), at), |way| if way.y > 0.5 { DARK } else if way.y < -0.5 { WINE } else { 0x3A2050 });
    signs::rim(m, front + Vec3::Z * 0.006, (REELS.0 + 0.036, REELS.1 + 0.036), Corner::Round(0.066), 0.0, 0.016, GOLD);
    let mut inside = Shape::new();
    inside.glowing();
    drums(&mut inside, None);
    // A line on which nothing is won: a bag, a key and a ride.
    for (reel, stop) in STILL.into_iter().enumerate() {
        for by in -1..=1i32 {
            let Some(at) = on_reel(reel, by as f32) else { continue };
            let mut one = Shape::new();
            one.glowing();
            symbol(&mut one, LOT[reel][(stop + by).rem_euclid(20) as usize], Vec3::ZERO, 1.0);
            inside.add(&one, at);
        }
    }
    m.add(&inside, glass());
    // Which line counts.
    for side in [-1.0f32, 1.0] {
        let p = |x: f32, y: f32, z: f32| v(side * x, at.y + y, LIP + z);
        for (up, color) in [(1.0f32, SHINE), (-1.0, OLD_GOLD)] {
            let three = [p(0.578, 0.0, 0.020), p(0.578, up * 0.045, 0.006), p(0.535, 0.0, 0.010)];
            if side * up > 0.0 { m.tri(three[0], three[1], three[2], color) } else { m.tri(three[0], three[2], three[1], color) };
        }
    }
    for side in [false, true] {
        prices(m, side);
    }
    m.lit();
}

/// How far the drums that turn have to be before the painted ones, for all of a symbol to fit in between.
pub const BEFORE: f32 = 0.060;

/// `glass::on_drum` for his symbols. They have more layers than others, which are closer together here.
pub fn on_reel(reel: usize, above: f32) -> Option<Transform> {
    on_drum(reel, above).map(|at| at.with_scale(at.scale * v(1.0, 1.0, 0.75)))
}

/// The three drums without symbols, for the middle of his glass: the only dark ones in the room, with a line of gold.
/// A win turns them to gold like those of `glass::drums`.
pub fn drums(m: &mut Shape, win: Option<Size>) {
    const ROWS: i32 = 6;
    let last = (FLOOR.1 / 2.0 / ROUND).asin();
    let at = |i: i32| (i as f32 / ROWS as f32 * 2.0 - 1.0) * last;
    let mut row = |i: i32, (l, r): (f32, f32), up: f32, color: Rgb| {
        let p = |x: f32, i: i32| v(x, at(i).sin() * ROUND, out(at(i)) + up);
        m.quad(p(l, i), p(r, i), p(r, i + 1), p(l, i + 1), color);
    };
    for i in 0..ROWS {
        let dark = [0.55, 0.10, 0.0, 0.0, 0.25, 0.75][i as usize];
        row(i, (-FLOOR.0 / 2.0, FLOOR.0 / 2.0), -0.004, DARK);
        for reel in 0..3 {
            let x = (reel as f32 - 1.0) * NEXT;
            row(i, (x - STRIP / 2.0, x + STRIP / 2.0), 0.0, signs::fade(GOLD, DARK, 0.15 + dark * 0.6));
            let color = match win {
                Some(Size::Good | Size::Jackpot) if matches!(i, 2 | 3) => 0xFFE27C,
                Some(Size::Jackpot) => signs::fade(0xF79A2E, 0xB4501E, dark),
                _ => signs::fade(0x402452, DARK, dark),
            };
            row(i, (x - STRIP / 2.0 + 0.004, x + STRIP / 2.0 - 0.004), 0.004, color);
        }
    }
    for x in [-NEXT / 2.0, NEXT / 2.0] {
        let w = (NEXT - STRIP) / 2.0;
        m.quad(v(x - w, -0.005, 0.038), v(x + w, -0.005, 0.038), v(x + w, 0.005, 0.038), v(x - w, 0.005, 0.038), ROSE);
    }
}

/// Where his reels stand when nobody plays.
const STILL: [i32; 3] = [9, 1, 8];

/// Where the lists are, and how large.
const LISTS: (f32, Vec2) = (0.722, Vec2::new(0.232, 0.700));

/// What a line brings, always in view beside the reels.
fn prices(m: &mut Shape, right: bool) {
    let c = v(if right { LISTS.0 } else { -LISTS.0 }, glass().translation.y, LIP + 0.002);
    let size = (LISTS.1.x, LISTS.1.y);
    signs::sheet(m, c, size, Corner::Round(0.028), 0x3C2250);
    signs::rim(m, c + Vec3::Z * 0.004, size, Corner::Round(0.028), 0.0, 0.007, OLD_GOLD);
    let three = |i: usize| (THREE[i].0, 3, thousands(THREE[i].1 * STAKE));
    let two = |i: usize| (TWO[i].0, 2, if TWO[i].1 == 1 { format!("{STAKE} BACK") } else { thousands(TWO[i].1 * STAKE) });
    let rows = if right { [(Key, 3, "DRIVE".into()), three(4), two(0), two(1)] } else { [three(0), three(1), three(2), three(3)] };
    for (i, (what, times, text)) in rows.into_iter().enumerate() {
        let y = 0.2575 - i as f32 * 0.1705;
        if i > 0 {
            m.quad(c + v(-0.095, y + 0.083, 0.005), c + v(0.095, y + 0.083, 0.005), c + v(0.095, y + 0.087, 0.005), c + v(-0.095, y + 0.087, 0.005), 0x7A4A6C);
        }
        symbol(m, what, c + v(-0.037, y + 0.028, 0.005), 0.57);
        write(m, Face::Slab, &format!("x{times}"), c + v(0.069, y + 0.024, 0.005), 0.060, 0.06, LIGHT);
        let first = !right && i == 0;
        write(m, Face::Slab, &text, c + v(0.0, y - 0.053, 0.005), if first { 0.066 } else { 0.060 }, 0.200, if first || text == "DRIVE" { GOLD } else { LIGHT });
    }
}

/// Which of the lines in his lists that is, first those on the left.
pub fn line(shown: [Symbol; 3]) -> Option<usize> {
    let count = |what: Symbol| shown.iter().filter(|s| **s == what).count();
    if count(Key) == 3 {
        return Some(4);
    }
    THREE.iter().position(|(what, _)| count(*what) == 3).map(|i| [0, 1, 2, 3, 5][i]).or_else(|| Some(6 + TWO.iter().position(|(what, _)| count(*what) == 2)?))
}

/// Where that line is, for the frame around it.
pub fn won(line: usize) -> Transform {
    let c = v(if line > 3 { LISTS.0 } else { -LISTS.0 }, glass().translation.y, LIP + 0.012);
    Transform::from_translation(c + Vec3::Y * (0.2575 - (line % 4) as f32 * 0.1705))
}

/// The frame itself.
pub fn frame(m: &mut Shape) {
    signs::rim(m, Vec3::ZERO, (0.228, 0.168), Corner::Round(0.024), 0.0, 0.014, DARK);
    signs::rim(m, Vec3::Z * 0.004, (0.224, 0.164), Corner::Round(0.022), 0.0, 0.009, SHINE);
}

/// Where the number is in the header, and what covers it while there is another one to count. From the drums that turn.
const COUNTS: Vec3 = Vec3::new(0.205, 2.245, -0.110);
/// How high the number in the header is, the usual one and the one that is won, and how wide at most.
const LARGE: (f32, f32) = (0.345, 0.98);

pub fn counter(m: &mut Shape, text: &str) {
    let mut it = Shape::new();
    it.glowing();
    signs::sheet(&mut it, COUNTS - Vec3::Y * 0.008, (0.950, 0.368), Corner::Round(0.050), VELVET);
    write(&mut it, Face::Slab, text, COUNTS + v(0.0, 0.146, 0.006), 0.078, 0.80, LIGHT);
    m.add(&it, Transform::from_matrix(reels::in_front(DOLLAH).to_matrix().inverse()));
}

/// One of `glass::DIGITS` like those of the top prize. Returns how wide it is.
pub fn digit(m: &mut Shape, what: usize) -> f32 {
    signs::shaded(m, Face::Fat, &DIGITS[what..=what], Vec3::ZERO, LARGE.0, f32::MAX, (GOLD, signs::fade(GOLD, 0x1E1838, 0.78)))
}

/// `glass::counted_at` for the header, where every character is as wide as `wide` says.
pub fn counted_at(text: &str, i: usize, wide: impl Fn(usize) -> f32) -> Option<(usize, Transform)> {
    let of = |text: &str| text.chars().filter_map(|c| DIGITS.find(c)).map(&wide).sum::<f32>();
    let what = DIGITS.find(text.chars().nth(i)?)?;
    let x = of(&text[..i]) + (wide(what) - of(text)) / 2.0;
    // As narrow as the top prize has to be.
    let k = (LARGE.1 / of(&thousands(THREE[0].1 * STAKE))).min(1.0);
    let front = reels::in_front(DOLLAH);
    let at = COUNTS + v(x * k, 0.012, 0.004);
    Some((what, Transform::from_translation((at - front.translation) / front.scale).with_scale(v(k, (k / 0.86).min(1.0), 1.0) / front.scale)))
}

/// Where his portrait is, and how large. Its lids are in `lids`.
const PORTRAIT: (Vec3, f32) = (Vec3::new(-0.505, 2.245, -0.140), 2.24);

fn header(m: &mut Shape) {
    let at = v(0.0, 2.245, -0.150);
    signs::board(m, at, (1.50, 0.485), Corner::Round(0.10), (0.06, 0.030), GOLD, VELVET);
    m.glowing();
    signs::rim(m, at + Vec3::Z * 0.006, (1.44, 0.425), Corner::Round(0.075), 0.010, 0.008, ROSE);
    // Himself, painted by somebody who was paid by the hour.
    print(m, PORTRAIT.0, |m| portrait(&mut Pen { m, finish: &PIN, at: Vec3::ZERO, size: PORTRAIT.1 }));
    m.lit();
    signs::neon(m, Face::Slab, "TOP PRIZE", at + v(0.205, 0.158, 0.008), 0.078, 0.80, LIGHT);
    signs::neon(m, Face::Fat, &thousands(THREE[0].1 * STAKE), at + v(0.205, 0.012, 0.008), LARGE.0, LARGE.1, GOLD);
    m.glowing();
    write(m, Face::Road, "PLEASE DO NOT WAKE HIM", at + v(0.205, -0.153, 0.008), 0.098, 0.98, SHINE);
    m.lit();
}

// ------------------------------------------------------------------- What one sees from the door

/// One side of the car, for whoever looks along -z at it, with its nose to the right. The floor is at y 0, its front at
/// x 0 and the middle of the machine at z 0.
fn flank(m: &mut Shape) {
    let out = 0.917;
    // The wheel, in a dark arch.
    let hub = v(-0.47, 0.425, out);
    m.glowing();
    disk_of(m, hub + Vec3::Z * 0.004, 0.340, 20, DARK);
    m.lit();
    let arch: Vec<Vec<Vec3>> = [(0.330, 0.004), (0.332, 0.034), (0.356, 0.034), (0.366, 0.004)].map(|(r, z)| (0..=20).map(|i| i as f32 / 20.0 * TAU).map(|a| hub + v(a.cos() * r, a.sin() * r, z)).collect()).to_vec();
    for (i, two) in arch.windows(2).enumerate() {
        m.skin(&[two[1].clone(), two[0].clone()], |_, _| Some([OLD_GOLD, SHINE, OLD_GOLD][i]));
    }
    m.lathe_z(hub, &[(0.297, 0.0), (0.300, 0.045), (0.285, 0.068), (0.225, 0.074), (0.225, 0.080), (0.158, 0.080), (0.158, 0.060)], 20, |i| [RUBBER, RUBBER, RUBBER, RUBBER, PAPER, IVORY_SHADE][i]);
    m.lathe_z(hub, &[(0.158, 0.058), (0.140, 0.074), (0.118, 0.078), (0.072, 0.066), (0.060, 0.092), (0.030, 0.112), (0.0, 0.116)], 14, |i| [OLD_GOLD, GOLD, SHINE, ROSE, SHINE, GOLD][i]);
    for i in 0..10 {
        let turn = Quat::from_rotation_z(i as f32 / 10.0 * TAU);
        let p = |x: f32, y: f32, z: f32| hub + turn * v(x, y, z);
        m.tri(p(0.076, -0.013, 0.080), p(0.130, 0.0, 0.090), p(0.076, 0.013, 0.080), GOLD);
    }
    // A line of speed on something that has not moved since it was delivered.
    let (left, right) = ([(-0.07, 0.838), (-0.24, 0.866), (-0.62, 0.868), (-0.88, 0.872)], [(-0.07, 0.824), (-0.24, 0.806), (-0.62, 0.804), (-0.93, 0.800)]);
    blade(m, &left, &right, (out - 0.03, out + 0.016), ROSE, GOLD);
    // The fin, as high as the roof, and the lamp that everybody behind him got to know.
    let edge = [(-0.16, 0.92), (-0.42, 0.985), (-0.60, 1.13), (-0.74, 1.40), (-0.86, 1.80), (-0.97, 2.20), (-1.06, 2.43)];
    let back = [(-0.99, 0.92), (-0.99, 0.985), (-0.99, 1.13), (-0.985, 1.40), (-0.99, 1.80), (-1.04, 2.20), (-1.10, 2.42)];
    blade(m, &edge, &back, (0.80, 0.962), IVORY, GOLD);
    let inner: Vec<(f32, f32)> = [(-0.46, 1.045), (-0.60, 1.20), (-0.725, 1.48), (-0.835, 1.84), (-0.925, 2.12)].to_vec();
    let far: Vec<(f32, f32)> = [(-0.945, 1.045), (-0.945, 1.20), (-0.942, 1.48), (-0.945, 1.84), (-0.955, 2.12)].to_vec();
    blade(m, &inner, &far, (0.95, 0.974), ROSE, WINE);
    for (y, z) in [(1.24, 0.0), (1.42, 0.0), (1.60, 0.0)] {
        // Three gills, in gold.
        let x = -0.80 - (y - 1.24) * 0.22;
        m.quad(v(x - 0.075, y - 0.020, 0.980 + z), v(x + 0.095, y - 0.020, 0.980 + z), v(x + 0.075, y + 0.022, 0.980 + z), v(x - 0.075, y + 0.022, 0.980 + z), SHINE);
    }
    for (y, r) in [(1.93, 0.060), (1.76, 0.050)] {
        let at = v(-0.93, y, 0.965);
        worm(m, &[(at + Vec3::X * 0.10, 0.0), (at + Vec3::X * 0.075, r * 0.55), (at, r * 1.05), (at - Vec3::X * 0.075, r * 1.18), (at - Vec3::X * 0.085, r)], 14, |i| [SHINE, GOLD, GOLD, OLD_GOLD][i]);
        m.glowing();
        worm(m, &[(at - Vec3::X * 0.083, r * 1.02), (at - Vec3::X * 0.15, r * 0.80), (at - Vec3::X * 0.21, r * 0.36), (at - Vec3::X * 0.23, 0.0)], 14, |i| [0xFF4F78, 0xFF7C98, 0xFFC2CC][i]);
        m.lit();
    }
    pane(m, v(-0.62, 1.545, 0.862));
}

/// The window on the side: the sun goes up behind a ball with wings.
fn pane(m: &mut Shape, at: Vec3) {
    let (w, h) = (0.52, 0.60);
    let corner = Corner::Round(0.11);
    let ring = |by: f32, z: f32| (corner.inside(by), (w - by * 2.0, h - by * 2.0), at + Vec3::Z * z);
    funnel(m, ring(-0.030, -0.02), ring(-0.030, 0.030), |_| OLD_GOLD);
    funnel(m, ring(-0.030, 0.030), ring(-0.010, 0.040), |way| if way.y > 0.3 { SHINE } else { OLD_GOLD });
    funnel(m, ring(-0.010, 0.040), ring(0.0, 0.040), |_| GOLD);
    funnel(m, ring(0.0, 0.040), ring(0.004, 0.006), |way| if way.y > 0.5 { DARK } else { OLD_GOLD });
    m.glowing();
    signs::sheet(m, at + Vec3::Z * 0.006, (w - 0.008, h - 0.008), corner, 0x4A2458);
    // Rays that end in a half circle, short and long.
    let c = at + v(0.0, -0.10, 0.0);
    for i in 0..11 {
        let a = (i as f32 + 0.5) / 11.0 * PI * 1.16 - PI * 0.08;
        let (far, half) = (if i % 2 == 0 { 0.355 } else { 0.27 } * (1.0 - 0.38 * a.cos().abs()), 0.075);
        let p = |a: f32, r: f32| c + (Vec2::from_angle(a) * r).extend(0.011);
        m.tri(p(a, 0.07), p(a - half, far), p(a + half, far), if i % 2 == 0 { GOLD } else { 0xD9862E });
    }
    for side in [-1.0f32, 1.0] {
        for (k, (tip, y, color)) in [(0.225, 0.075, SHINE), (0.200, 0.018, 0xFFF3CF), (0.160, -0.034, SHINE)].into_iter().enumerate() {
            let z = 0.022 + k as f32 * 0.005;
            let p = |x: f32, y: f32| c + v(side * x, y, z);
            let q = [p(0.045, -0.050 + k as f32 * 0.004), p(tip * 0.70, y - 0.026), p(tip, y + 0.022), p(0.045, 0.045 - k as f32 * 0.022)];
            if side > 0.0 { m.quad(q[0], q[1], q[2], q[3], color) } else { m.quad(q[3], q[2], q[1], q[0], color) };
        }
    }
    disk_of(m, c + Vec3::Z * 0.038, 0.092, 24, WINE);
    disk_of(m, c + Vec3::Z * 0.043, 0.082, 24, PAPER);
    for (x, y) in [(-0.030, 0.030), (0.004, 0.042), (0.036, 0.028), (-0.044, -0.004), (-0.012, 0.006), (0.022, 0.002), (-0.026, -0.036), (0.008, -0.034)] {
        disk_of(m, c + v(x, y, 0.048), 0.0085, 8, 0xCDB48C);
    }
    m.lit();
}

/// How large each plate of the sign is, and where they meet.
const SIGN: (f32, f32) = (2.10, 1.36);
const BOW: Vec3 = Vec3::new(0.0, 3.57, 0.12);

/// The middle of one plate.
fn on_the_sign(side: f32) -> Transform {
    let turn = Quat::from_rotation_y(side * PI / 4.0);
    Transform::from_translation(BOW + turn * Vec3::X * side * (SIGN.0 / 2.0 + 0.012)).with_rotation(turn)
}

/// Two plates like the bow of a ship, so that one of them looks at the door and one along the aisle.
fn sign(m: &mut Shape) {
    let ((w, h), bow) = (SIGN, BOW);
    for side in [-1.0f32, 1.0] {
        let turn = Quat::from_rotation_y(side * PI / 4.0);
        m.add(&logos::board(side < 0.0), on_the_sign(side));
        // What holds the far end.
        let far = bow - turn * v(-side * (w - 0.42), h / 2.0 + 0.04, 0.10);
        m.rod(v(side * 0.60, 2.57, -0.70), far + Vec3::Y * 0.06, 0.030, 8, GOLD);
    }
    // A bow of gold in front, out of the roof and up to the tee.
    let bend = [(2.56, -0.36, 0.062), (2.68, -0.34, 0.056), (2.77, -0.20, 0.054), (2.83, 0.00, 0.056), (2.93, 0.105, 0.060), (3.10, 0.140, 0.066), (3.57, 0.155, 0.078), (4.05, 0.140, 0.064), (4.24, 0.085, 0.056), (4.32, 0.0, 0.050)];
    worm(m, &bend.map(|(y, z, r)| (v(0.0, y, z), r)), 8, |_| GOLD);
    for (y, z, r) in [(2.95, 0.112, 0.074), (3.57, 0.155, 0.094), (4.16, 0.112, 0.074)] {
        m.lathe(v(0.0, y - 0.035, z), &[(r - 0.02, 0.0), (r, 0.012), (r, 0.058), (r - 0.02, 0.070)], 10, |i| if i == 1 { SHINE } else { OLD_GOLD });
    }
    m.lathe(v(0.0, TEE, -0.02), &[(0.05, 0.0), (0.075, 0.05), (0.095, 0.12), (0.20, 0.20), (0.235, 0.235), (0.235, 0.265), (0.20, 0.27)], 14, |i| [OLD_GOLD, PAPER, PAPER, IVORY, ROSE, PAPER][i]);
}

/// Where the tee under him begins.
const TEE: f32 = 4.27;
/// How large he is, rolled up.
const BALL: f32 = 0.45;

/// Where he lies, over his name.
fn on_the_tee() -> Transform {
    Transform::from_xyz(0.0, TEE + 0.27 + BALL - 0.055, -0.02).with_rotation(Quat::from_rotation_y(-0.74))
}

/// Taken out of the other half of the car.
fn seat(m: &mut Shape) {
    let z = 0.0;
    m.lathe(v(0.0, 0.0, z), &[(0.24, 0.0), (0.235, 0.03), (0.10, 0.055), (0.05, 0.08), (0.05, 0.42), (0.12, 0.46)], 16, |i| [OLD_GOLD, GOLD, SHINE, CHROMES[1], OLD_GOLD][i]);
    let cushion = |w: f32, d: f32| plan(w, z + d, z - d, w * 0.55);
    sweep(m, &cushion(0.23, 0.21), &[(-0.06, 0.455), (0.0, 0.48), (0.018, 0.53), (0.0, 0.59), (-0.05, 0.615), (-0.14, 0.62)], true, |i| if i < 1 { WINE } else { ROSE });
    lid(m, &wider(&cushion(0.23, 0.21), -0.14), 0.62, 0xFF7C98);
    // The back holds whoever wins. The other ones hold on to the back.
    let around = |r: f32, a: f32, y: f32| v(a.sin() * r, y, z - 0.02 + a.cos() * r);
    let (from, to, n) = (-1.45f32, 1.45f32, 12);
    let row = |r: f32, y: fn(f32) -> f32| -> Vec<Vec3> { (0..=n).map(|i| mix(from, to, i as f32 / n as f32)).map(|a| around(r, a, y(a))).collect() };
    // Low, like a stool with a lip: whoever looks at the machine from in front wants to see its teeth.
    let high = |a: f32| 0.655 - 0.03 * (a / 1.45).powi(4);
    let outside = [row(0.255, |_| 0.52), row(0.280, |_| 0.58), row(0.285, high)];
    m.skin(&outside, |_, j| Some(if j % 3 == 1 { 0xE23A66 } else { ROSE }));
    let turned = |all: Vec<Vec3>| all.into_iter().rev().collect::<Vec<_>>();
    m.skin(&[turned(row(0.215, |_| 0.52)), turned(row(0.235, |_| 0.58)), turned(row(0.245, high))], |_, _| Some(WINE));
    let brim: Vec<(Vec3, f32)> = (0..=n).map(|i| mix(from, to, i as f32 / n as f32)).map(|a| (around(0.268, a, high(a)), 0.030)).collect();
    let mut all = vec![(brim[0].0 - Vec3::Y * 0.06, 0.024)];
    all.extend(&brim);
    all.push((brim[n].0 - Vec3::Y * 0.06, 0.024));
    worm(m, &all, 8, |_| 0xFF7C98);
    let mut badge = Shape::new();
    badge.lathe_z(Vec3::ZERO, &[(0.040, -0.01), (0.040, 0.010), (0.030, 0.018), (0.0, 0.018)], 12, |i| [OLD_GOLD, SHINE, GOLD][i]);
    m.add(&badge, Transform::from_translation(around(0.286, 0.0, 0.575)));
}

/// Where his lever begins.
pub fn lever_at() -> Transform {
    Transform::from_xyz(0.865, 1.135, -0.02)
}

/// As long as the shifters on a steering column were, from where it turns.
pub fn lever() -> Shape {
    let mut m = Shape::new();
    m.lathe(Vec3::ZERO, &[(0.062, -0.10), (0.062, 0.0), (0.050, 0.020), (0.052, 0.034), (0.034, 0.060), (0.036, 0.074), (0.020, 0.100)], 12, |i| [OLD_GOLD, GOLD, RUBBER, RUBBER, RUBBER, RUBBER][i]);
    let top = v(0.085, 0.56, 0.05);
    worm(&mut m, &[(v(0.0, 0.05, 0.0), 0.017), (v(0.018, 0.24, 0.008), 0.016), (v(0.052, 0.42, 0.028), 0.014), (top, 0.014)], 8, |_| CHROMES[1]);
    egg(&mut m, top + Vec3::Y * 0.05, Vec3::splat(0.070), (9, 16), GOLD);
    m.lathe(top - Vec3::Y * 0.024, &[(0.022, 0.0), (0.034, 0.012), (0.030, 0.022)], 10, |_| OLD_GOLD);
    m
}

// ------------------------------------------------------------------- Dollah

/// Under the edges of his shell.
const SEAM: Rgb = 0xA8661C;

/// On his back in his shell, around the middle of the ball that he is, looking along +z: how far that is open, and how far
/// his eyes are closed.
fn curled(open: f32, lids: f32) -> Shape {
    let mut m = Shape::new();
    // His shell goes around like the parts of an orange, each a step over the next. Open, the first ones stand up behind
    // his head like a collar.
    const PARTS: usize = 7;
    let from = 0.80 * open;
    let long = (TAU - from * 1.55) / PARTS as f32;
    for k in 0..PARTS {
        let begin = from + k as f32 * long;
        let up = 1.0 + open * [0.15, 0.10, 0.05].get(k).unwrap_or(&0.0);
        // Around the x axis from the front over the top, wide in the middle and nothing at its ends.
        let point = |a: f32, b: f32, r: f32| {
            let (way, side) = (v(0.0, a.sin(), a.cos()), b);
            (way * side.cos() + Vec3::X * side.sin()) * r * up * BALL
        };
        let rows: Vec<Vec<Vec3>> = [(0.0, 0.955), (0.07, 0.995), (0.5, 1.018), (0.86, 1.040), (1.0, 0.955)].map(|(t, r)| {
            (0..=8).map(|i| mix(-1.22, 1.22, i as f32 / 8.0)).map(|b| point(begin + t * long, b, r)).collect()
        }).to_vec();
        m.skin(&rows, |i, _| Some(if matches!(i, 0 | 3) { SEAM } else if k % 2 == 0 { GOLD } else { 0xF2A62C }));
    }
    // Both ends of him, where the parts meet.
    for side in [-1.0f32, 1.0] {
        let mut end = Shape::new();
        end.lathe(Vec3::ZERO, &[(0.165, 0.375), (0.160, 0.398), (0.110, 0.414), (0.0, 0.424)], 18, |i| [OLD_GOLD, SHINE, GOLD][i]);
        m.add(&end, Transform::from_rotation(Quat::from_rotation_z(-side * FRAC_PI_2)));
    }
    if open > 0.0 {
        // His belly is behind the gap, and then there is the face. It comes from further in.
        egg(&mut m, Vec3::ZERO, Vec3::splat(BALL * 0.93), (6, 11), 0xF6DDB4);
        // Nose first, and his ears stand up long before he does.
        let out = (open * 1.6).min(1.0);
        m.add(&head(lids), Transform::from_xyz(0.0, 0.11 * out, mix(0.02, 0.240, out)).with_rotation(Quat::from_rotation_x(mix(0.5, 0.06, open))).with_scale(Vec3::splat(mix(0.62, 1.14, out))));
        for side in [-1.0f32, 1.0].into_iter().filter(|_| open > 0.7) {
            // He holds on to himself.
            paw(&mut m, Transform::from_xyz(side * 0.235, -0.215, 0.340).with_rotation(Quat::from_rotation_z(side * 0.5) * Quat::from_rotation_x(0.9)));
        }
    }
    m
}

/// His head from where the neck begins, looking along +z. `lids` is how far his eyes are closed.
fn head(lids: f32) -> Shape {
    let mut m = Shape::new();
    let bones = [(0.0, 0.02, -0.13, 0.0), (0.0, 0.025, -0.11, 0.090), (0.0, 0.030, -0.03, 0.165), (0.0, 0.020, 0.06, 0.168), (0.0, -0.012, 0.15, 0.122), (0.0, -0.048, 0.24, 0.080), (0.0, -0.080, 0.33, 0.056), (0.0, -0.104, 0.42, 0.042), (0.0, -0.116, 0.490, 0.033), (0.0, -0.117, 0.512, 0.0)];
    worm(&mut m, &bones.map(|(x, y, z, r)| (v(x, y, z), r)), 14, |i| if i < 4 { GOLD } else { 0xF4C878 });
    // A plate on his forehead, in three steps.
    for (k, (z, y, r)) in [(-0.045, 0.045, 0.172), (0.020, 0.062, 0.158), (0.075, 0.062, 0.128)].into_iter().enumerate() {
        let rows: Vec<Vec<Vec3>> = [(0.35, 0.94), (0.42, 1.03), (0.75, 1.06), (1.05, 1.05), (1.40, 1.04)].map(|(up, by): (f32, f32)| {
            (0..=8).map(|i| mix(-1.25, 1.25, i as f32 / 8.0)).map(|a| v(a.sin() * up.cos(), up.sin(), a.cos() * up.cos()) * r * by + v(0.0, y - 0.03, z)).collect()
        }).to_vec();
        m.skin(&rows, |i, _| Some(if i == 0 { OLD_GOLD } else { [GOLD, SHINE, GOLD][k] }));
    }
    egg(&mut m, v(0.0, -0.106, 0.505), v(0.028, 0.024, 0.022), (6, 12), 0x8E2A4A);
    for side in [-1.0f32, 1.0] {
        // Eyes as large as his house, and lids as heavy as his wallet.
        let c = v(side * 0.090, 0.060, 0.150);
        let turn = Quat::from_rotation_y(side * 0.22);
        egg(&mut m, c, v(0.078, 0.080, 0.066), (8, 12), PAPER);
        let mut eye = Shape::new();
        eye.glowing();
        disk_of(&mut eye, v(0.0, 0.0, 0.0), 0.036, 14, INK);
        disk_of(&mut eye, v(0.010, 0.014, 0.005), 0.011, 8, PAPER);
        if lids < 0.9 {
            m.add(&eye, Transform::from_translation(c + turn * v(-side * 0.012, -0.022, 0.068)).with_rotation(turn * Quat::from_rotation_x(0.22)));
        }
        let mut cover = Shape::new();
        let low = mix(1.2, -0.75, lids);
        let rows: Vec<Vec<Vec3>> = (0..=6).map(|i| {
            let up = mix(low, FRAC_PI_2 + 0.5, i as f32 / 6.0);
            let r = if i == 0 { 0.92 } else { 1.0 };
            (0..=12).map(|k| k as f32 / 12.0 * PI).map(|a| v(-a.cos() * 0.090, up.sin() * a.sin() * 0.092, up.cos() * a.sin() * 0.080) * r).collect()
        }).collect();
        cover.skin(&rows, |i, _| Some([OLD_GOLD, 0xE79A22, GOLD, GOLD, GOLD, GOLD][i]));
        m.add(&cover, Transform::from_translation(c).with_rotation(turn * Quat::from_rotation_z(-side * 0.16)));
        // Ears that stand up, whatever the rest of him does.
        let mut ear = Shape::new();
        worm(&mut ear, &[(Vec3::ZERO, 0.030), (Vec3::Y * 0.05, 0.052), (Vec3::Y * 0.13, 0.066), (Vec3::Y * 0.20, 0.046), (Vec3::Y * 0.245, 0.0)], 12, |_| 0xE79A22);
        let mut flat = Shape::new();
        flat.add(&ear, Transform::from_scale(v(1.0, 1.0, 0.45)));
        let inside: Vec<Vec2> = [(0.0, -0.09), (0.034, -0.03), (0.042, 0.015), (0.028, 0.065), (0.0, 0.098), (-0.028, 0.065), (-0.042, 0.015), (-0.034, -0.03)].map(Vec2::from).to_vec();
        fan(&mut flat, v(0.0, 0.118, 0.0345), &inside, ROSE);
        m.add(&flat, Transform::from_xyz(side * 0.085, 0.150, -0.050).with_rotation(Quat::from_rotation_z(-side * 0.30) * Quat::from_rotation_x(-0.10)));
        // A smile that costs nothing.
        worm(&mut m, &[(v(side * 0.030, -0.132, 0.440), 0.0), (v(side * 0.047, -0.114, 0.330), 0.0080), (v(side * 0.070, -0.092, 0.245), 0.0095), (v(side * 0.104, -0.066, 0.175), 0.0085), (v(side * 0.114, -0.046, 0.158), 0.0)], 6, |_| 0x7A3A22);
    }
    m
}

fn paw(m: &mut Shape, at: Transform) {
    let mut it = Shape::new();
    egg(&mut it, Vec3::ZERO, v(0.062, 0.050, 0.055), (6, 10), 0xF4C878);
    for x in [-0.036, 0.0, 0.036] {
        worm(&mut it, &[(v(x, 0.020, 0.035), 0.017), (v(x * 1.15, 0.055, 0.050), 0.014), (v(x * 1.25, 0.085, 0.044), 0.0)], 6, |_| PAPER);
    }
    m.add(&it, at);
}

/// On his feet, with both paws up and his eyes open. It has been a while.
fn stands() -> Shape {
    let mut all = Shape::new();
    let m = &mut all;
    // From his feet, which are where the ball lies.
    let c = v(0.0, -0.05, 0.0);
    egg(m, c + v(0.0, 0.0, 0.035), v(0.215, 0.270, 0.200), (9, 16), 0xF6DDB4);
    let bands: [(f32, f32); 7] = [(-0.27, 0.150), (-0.20, 0.215), (-0.12, 0.252), (-0.03, 0.268), (0.06, 0.262), (0.15, 0.235), (0.24, 0.180)];
    for (k, two) in bands.windows(2).enumerate() {
        let ((y0, r0), (y1, r1)) = (two[0], two[1]);
        // Open in front, where the belly is.
        let row = |y: f32, r: f32| -> Vec<Vec3> { (0..=18).map(|i| mix(-0.98, PI + 0.98, i as f32 / 18.0)).map(|a| c + v(a.cos() * r, y, -a.sin() * r * 0.96)).collect() };
        m.skin(&[row(y0 - 0.012, r0 * 0.93), row(y0 - 0.012, r0 + 0.022), row(y1, r1 + 0.008)], |i, _| Some(if i == 0 { SEAM } else if k % 2 == 0 { GOLD } else { 0xF2A62C }));
    }
    scarf(m, c + v(0.0, 0.262, 0.045));
    m.add(&head(0.10), Transform::from_translation(c + v(0.0, 0.420, 0.090)).with_rotation(Quat::from_rotation_y(ASIDE) * Quat::from_rotation_x(-0.10)));
    worm(m, &[(c + v(0.0, -0.20, -0.20), 0.075), (c + v(0.04, -0.25, -0.33), 0.055), (c + v(0.14, -0.22, -0.43), 0.036), (c + v(0.22, -0.12, -0.46), 0.018), (c + v(0.24, -0.06, -0.46), 0.0)], 10, |i| if i % 2 == 0 { GOLD } else { OLD_GOLD });
    for side in [-1.0f32, 1.0] {
        worm(m, &[(c + v(side * 0.16, 0.13, 0.08), 0.060), (c + v(side * 0.27, 0.13, 0.13), 0.052), (c + v(side * 0.345, 0.22, 0.16), 0.045), (c + v(side * 0.360, 0.33, 0.17), 0.040)], 10, |_| GOLD);
        paw(m, Transform::from_translation(c + v(side * 0.362, 0.375, 0.175)).with_rotation(Quat::from_rotation_z(-side * 0.18)));
        worm(m, &[(c + v(side * 0.11, -0.18, 0.05), 0.085), (c + v(side * 0.125, -0.27, 0.07), 0.066), (c + v(side * 0.125, -0.325, 0.08), 0.058)], 10, |_| 0xE79A22);
        egg(m, c + v(side * 0.135, -0.330, 0.125), v(0.075, 0.042, 0.115), (7, 12), 0xF4C878);
        for x in [-0.04, 0.0, 0.04] {
            egg(m, c + v(side * 0.135 + x, -0.338, 0.235), v(0.017, 0.018, 0.034), (4, 8), PAPER);
        }
    }
    all
}

/// Silk, and rose, like the seats.
fn scarf(m: &mut Shape, at: Vec3) {
    let around: Vec<(Vec3, f32)> = (0..=14).map(|i| i as f32 / 14.0 * TAU).map(|a| (at + v(a.sin() * 0.155, a.cos() * -0.018, a.cos() * 0.140), 0.046)).collect();
    let rows: Vec<Vec<Vec3>> = around.iter().enumerate().map(|(i, (p, r))| {
        let out = (*p - at).with_y(0.0).normalize_or_zero();
        let r = r * if i % 2 == 0 { 1.0 } else { 0.90 };
        (0..=8).map(|k| (k % 8) as f32 / 8.0 * TAU).map(|b| *p + (out * b.cos() + Vec3::Y * b.sin()) * r).collect()
    }).collect();
    m.skin(&rows, |i, _| Some(if i % 2 == 0 { ROSE } else { 0xF03A68 }));
    egg(m, at + v(0.045, -0.035, 0.185), v(0.048, 0.042, 0.032), (6, 10), 0xFF7C98);
    for (x, y, w, z) in [(-0.015f32, -0.215f32, 0.040f32, 0.200f32), (0.120, -0.190, 0.038, 0.190)] {
        let top = at + v(0.045, -0.050, 0.190);
        let low = at + v(x, y, z + 0.035);
        let (a, b, c, d) = (top - Vec3::X * 0.020, top + Vec3::X * 0.020, low + Vec3::X * w, low - Vec3::X * w);
        m.quad(d, c, b, a, ROSE).quad(a, b, c, d, WINE);
        m.quad(d + v(0.0, 0.020, 0.005), c + v(0.0, 0.020, 0.005), c + v(-0.004, 0.034, 0.005), d + v(0.004, 0.034, 0.005), SHINE);
    }
}

// ------------------------------------------------------------------- His six symbols

/// Enamel between lines of gold, like a pin on a lapel. An ink rim would be lost on strips this dark.
pub const PIN: Finish = Finish { ink: SHINE, paint: |c| c };

type Dot = (f32, f32);

fn leaning(dots: &[Dot], c: Dot, turn: f32) -> Vec<Dot> {
    dots.iter().map(|d| (Vec2::from_angle(turn).rotate(Vec2::from(*d)) + Vec2::from(c)).into()).collect()
}

/// In the middle of a box of `symbols::BOX` times `size`, for whoever looks along -z at it.
pub fn symbol(m: &mut Shape, what: Symbol, at: Vec3, size: f32) {
    print(m, at, |m| {
        let pen = &mut Pen { m, finish: &PIN, at: Vec3::ZERO, size };
        match what {
            Dollah => face(pen, 0.52),
            Fins => fins(pen),
            Dice => dice(pen),
            Bag => bag(pen),
            Key => key(pen),
            // The others are on all other machines.
            _ => lemon(pen),
        }
    });
}

/// Flat pieces, each of them only as far to the front as it takes to lie over what is below it. So none is in the same
/// place as another, and all of them together are as thin as they can be. Returns how thick that is.
fn print(m: &mut Shape, at: Vec3, draw: impl Fn(&mut Shape)) -> f32 {
    let mut drawn = Shape::new();
    drawn.glowing();
    draw(&mut drawn);
    let mut faces: Vec<_> = drawn.faces().collect();
    let deep = |f: &crate::art::Facet| (f.at[0].z * 1e4).round() as i32;
    faces.sort_by_key(deep);
    let over = |a: &[Vec3; 3], b: &[Vec3; 3]| {
        // Whether no side of either has all of the other one beyond it.
        let beyond = |a: &[Vec3; 3], b: &[Vec3; 3]| (0..3).any(|i| {
            let (from, side) = (a[i], a[(i + 1) % 3] - a[i]);
            b.iter().all(|p| side.x * (p.y - from.y) - side.y * (p.x - from.x) <= 1e-7)
        });
        !beyond(a, b) && !beyond(b, a)
    };
    let mut layers: Vec<usize> = Vec::with_capacity(faces.len());
    let mut from = 0;
    while from < faces.len() {
        let same = |f: &crate::art::Facet| deep(f) == deep(&faces[from]) && f.colors[0] == faces[from].colors[0];
        let to = from + faces[from..].iter().take_while(|f| same(f)).count();
        let below = (0..from).filter(|i| faces[from..to].iter().any(|f| over(&f.at, &faces[*i].at)));
        let layer = below.map(|i| layers[i] + usize::from(faces[i].colors[0] != faces[from].colors[0])).max().unwrap_or(0);
        layers.resize(to, layer);
        from = to;
    }
    let deep = layers.iter().max().map_or(0.0, |all| *all as f32 * symbols::LAYER);
    for (face, layer) in faces.iter_mut().zip(layers) {
        face.at.iter_mut().for_each(|p| p.z = layer as f32 * symbols::LAYER);
        *face = crate::art::Facet { at: face.at.map(|p| p + at), ..*face };
        m.put(face);
    }
    deep
}

impl Pen<'_> {
    /// Seen from the middle of it, so it may have dents.
    fn star(&mut self, layer: usize, c: Dot, dots: &[Dot], color: Rgb) {
        let at = self.at + v(c.0 * self.size, c.1 * self.size, layer as f32 * symbols::LAYER);
        fan(self.m, at, &dots.iter().map(|d| Vec2::from(*d) * self.size).collect::<Vec<_>>(), color);
    }

    /// With the dark line around it.
    fn lined(&mut self, layer: usize, dots: &[Dot], color: Rgb) {
        self.flat(layer, &wide(dots, EDGE), LINE);
        self.flat(layer + 1, dots, color);
    }

    fn bar(&mut self, layer: usize, a: Dot, b: Dot, w: f32, color: Rgb) {
        let (a, b) = (Vec2::from(a), Vec2::from(b));
        let side = (b - a).normalize_or_zero().perp() * w / 2.0;
        self.flat(layer, &[(a - side).into(), (b - side).into(), (b + side).into(), (a + side).into()], color);
    }
}

/// Dollah on a badge, as if he had won it. He gave it to himself.
fn face(pen: &mut Pen, lids: f32) {
    portrait(pen);
    tired_eyes(pen, lids);
}

/// A little larger on every side, for the dark line around it.
fn wide(dots: &[Dot], by: f32) -> Vec<Dot> {
    let n = dots.len();
    let turns = (0..n).map(|i| Vec2::from(dots[i]).perp_dot(dots[(i + 1) % n].into())).sum::<f32>().signum();
    let out = |i: usize| -(Vec2::from(dots[(i + 1) % n]) - Vec2::from(dots[i % n])).normalize_or_zero().perp() * turns;
    (0..n).map(|i| {
        let (a, b) = (out(i + n - 1), out(i));
        let both = (a + b).normalize_or_zero();
        (Vec2::from(dots[i]) + both * by / both.dot(b).max(0.7)).into()
    }).collect()
}

/// The dark line around him and how wide it is, and where his eye is and how large.
const LINE: Rgb = 0x5E2E12;
const EDGE: f32 = 0.0034;
const EYE: (Dot, Dot) = ((0.0405, -0.0010), (0.0125, 0.0120));

/// From the side, as only there one sees all that makes an armadillo: the bowl with its bands, two ears that stand up, and
/// a small head that is nearly all nose. He is wide awake here: the lid is in `tired_eyes`.
fn portrait(pen: &mut Pen) {
    pen.round(0, (0.0, 0.0), (0.0850, 0.0850), 28, SHINE);
    pen.round(1, (0.0, 0.0), (0.0805, 0.0805), 28, 0xD9365F);
    pen.lined(2, &[(-0.054, -0.026), (-0.071, -0.040), (-0.088, -0.046), (-0.072, -0.050), (-0.050, -0.044)], 0xE0912A);
    for x in [-0.040, 0.008] {
        pen.lined(2, &[(x - 0.009, -0.034), (x + 0.010, -0.034), (x + 0.013, -0.057), (x - 0.007, -0.057)], 0xE0A050);
    }
    // The shell, cut into its bands from one end to the other.
    let (c, r) = (Vec2::new(-0.013, -0.040), Vec2::new(0.050, 0.086));
    let on = |k: f32, up: f32| -> Dot { (c + Vec2::new(k * up.cos(), up.sin()) * r).into() };
    let dome: Vec<Dot> = (0..=14).map(|i| on(1.0, i as f32 / 14.0 * PI)).collect();
    pen.lined(4, &dome, LINE);
    let edges = [-1.0f32, -0.46, -0.16, 0.14, 0.44, 1.0];
    for (i, two) in edges.windows(2).enumerate() {
        let (from, to) = (two[0] + if i > 0 { 0.030 } else { 0.0 }, two[1] - if i < 4 { 0.030 } else { 0.0 });
        for k in 0..6 {
            let (low, high) = (k as f32 / 6.0 * FRAC_PI_2, (k + 1) as f32 / 6.0 * FRAC_PI_2);
            let color = if i % 4 == 0 { 0xF0A02C } else { 0xFFC94A };
            pen.flat(6, &[on(from, low), on(to, low), on(to, high), on(from, high)], color);
        }
    }
    // Its brim, like that of a bowl put down on the table.
    pen.lined(6, &[(-0.060, -0.044), (0.034, -0.044), (0.038, -0.040), (0.036, -0.035), (-0.062, -0.035), (-0.064, -0.040)], 0xD98420);
    for (x, lean) in [(0.0390, -0.20f32), (0.0225, 0.10)] {
        let ear = |k: f32| leaning(&[(-0.0060, 0.0), (0.0060, 0.0), (0.0095, 0.018), (0.0070, 0.034), (0.0, 0.042), (-0.0070, 0.034), (-0.0095, 0.018)].map(|(x, y)| (x * k, 0.021 + (y - 0.021) * k)), (x, 0.008), lean);
        pen.lined(8, &ear(1.0), 0xFFD468);
        pen.flat(10, &ear(0.58), 0xFF6F90);
    }
    // First the nose, then the head it hangs on, in one piece.
    let skull = [(0.0940, -0.0430), (0.0935, -0.0350), (0.0640, -0.0060), (0.0560, 0.0090), (0.0420, 0.0170), (0.0260, 0.0150), (0.0170, 0.0030), (0.0180, -0.0130), (0.0300, -0.0240), (0.0480, -0.0280), (0.0880, -0.0460)];
    pen.flat(11, &wide(&skull, EDGE), LINE);
    pen.flat(12, &skull, 0xFFD468);
    pen.flat(13, &[(0.0940, -0.0430), (0.0710, -0.0300), (0.0480, -0.0215), (0.0300, -0.0240), (0.0480, -0.0280), (0.0880, -0.0460)], 0xF0B050);
    pen.round(13, (0.0925, -0.0385), (0.0078, 0.0072), 12, LINE);
    pen.round(14, (0.0925, -0.0385), (0.0056, 0.0050), 10, 0xA82E54);
    // He is amused. A little.
    pen.bar(14, (0.0560, -0.0235), (0.0740, -0.0310), 0.0026, LINE);
    let (at, (w, h)) = EYE;
    pen.round(14, at, (w + 0.0022, h + 0.0022), 14, LINE);
    pen.round(15, at, (w, h), 14, PAPER);
    pen.round(16, (at.0 + 0.0034, at.1 - 0.0038), (0.0060, 0.0066), 12, INK);
    pen.round(17, (at.0 + 0.0052, at.1 - 0.0016), (0.0019, 0.0019), 6, PAPER);
}

/// How far his eye is closed, from 0 to 1. Its lid hangs lower towards the nose.
fn tired_eyes(pen: &mut Pen, lids: f32) {
    let (c, (w, h)) = EYE;
    // The lid, with a dark edge.
    let cut = mix(1.0f32, -1.0, lids).clamp(-0.98, 0.98).asin();
    let lid = |k: f32, down: f32| -> Vec<Dot> {
        let all: Vec<Dot> = (0..=8).map(|i| mix(cut, PI - cut, i as f32 / 8.0)).map(|a| (a.cos() * w * k, a.sin() * h * k)).enumerate().map(|(i, d)| if i == 0 || i == 8 { (d.0, d.1 - down) } else { d }).collect();
        leaning(&all, c, -0.14)
    };
    pen.flat(18, &lid(1.14, 0.0030), LINE);
    pen.flat(19, &lid(1.14, 0.0), 0xF0A02C);
}

/// As long as his driveway, nearly.
fn fins(pen: &mut Pen) {
    // Himself at the wheel, or in any case behind it.
    pen.ball(0, (-0.006, 0.0215), (0.0150, 0.0150), 14, GOLD);
    for x in [-0.013, 0.001] {
        pen.piece(0, &[(x - 0.0035, 0.032), (x + 0.0035, 0.032), (x + 0.001, 0.050), (x - 0.003, 0.050)], GOLD);
    }
    pen.flat(2, &[(0.0, 0.0185), (0.009, 0.0185), (0.009, 0.0225), (0.0, 0.0225)], INK);
    pen.piece(0, &[(0.024, 0.008), (0.032, 0.008), (0.014, 0.043), (0.008, 0.043)], 0xBFF3E4);
    let (body, fin) = ([(-0.094, -0.030), (0.090, -0.030), (0.099, -0.020), (0.099, -0.002), (0.084, 0.010), (0.020, 0.014), (-0.094, 0.014)], [(-0.094, -0.010), (-0.028, 0.012), (-0.052, 0.021), (-0.101, 0.060), (-0.098, 0.034)]);
    pen.rim(1, &body);
    pen.rim(1, &fin);
    pen.flat(2, &body, ROSE);
    pen.flat(2, &fin, ROSE);
    pen.flat(3, &[(-0.094, -0.030), (0.090, -0.030), (0.097, -0.018), (-0.094, -0.018)], WINE);
    pen.flat(3, &[(-0.090, 0.004), (-0.042, 0.013), (-0.060, 0.021), (-0.093, 0.046)], 0xFF8FA6);
    pen.flat(3, &[(-0.060, -0.010), (0.096, -0.008), (0.096, -0.002), (-0.040, -0.003)], PAPER);
    pen.piece(3, &[(-0.106, 0.018), (-0.094, 0.014), (-0.094, 0.029), (-0.106, 0.026)], 0xFFD23C);
    pen.ball(2, (0.090, 0.001), (0.0075, 0.0085), 10, 0xFFF3CF);
    pen.piece(3, &[(0.074, -0.036), (0.101, -0.036), (0.104, -0.027), (0.074, -0.027)], 0xDDE6E6);
    pen.piece(3, &[(-0.104, -0.036), (-0.082, -0.036), (-0.082, -0.027), (-0.106, -0.027)], 0xDDE6E6);
    for x in [-0.056, 0.054] {
        pen.round(4, (x, -0.034), (0.0250, 0.0250), 18, SHINE);
        pen.round(5, (x, -0.034), (0.0222, 0.0222), 18, INK);
        pen.round(6, (x, -0.034), (0.0160, 0.0160), 16, PAPER);
        pen.round(7, (x, -0.034), (0.0095, 0.0095), 12, GOLD);
    }
}

/// They have never been washed.
fn dice(pen: &mut Pen) {
    pen.bow(0, (0.0, 0.072), (0.0, 360.0), (0.0050, 0.0110), 10, SHINE);
    for (c, turn, color, shade, count) in [((-0.044, -0.026), 0.20f32, 0x35C9BE, 0x1C8F92, 5usize), ((0.046, -0.010), -0.24, 0xFFF3DC, 0xD9BC94, 3)] {
        let top = leaning(&[(0.0, 0.040)], c, turn)[0];
        pen.bar(0, (0.0, 0.066), top, 0.0055, SHINE);
        // Fur all around.
        let fur = |half: f32, out: f32| -> Vec<Dot> {
            let all: Vec<Dot> = (0..32).map(|i| i as f32 / 32.0 * TAU).enumerate().map(|(i, a)| {
                let (x, y) = (a.cos(), a.sin());
                let r = half / (x.abs().powi(5) + y.abs().powi(5)).powf(0.2) + if i % 2 == 0 { out } else { 0.0 };
                (x * r, y * r)
            }).collect();
            leaning(&all, (0.0, 0.0), turn)
        };
        pen.star(1, c, &fur(0.0440, 0.0055), SHINE);
        pen.star(2, c, &fur(0.0400, 0.0050), shade);
        pen.star(3, (c.0 - 0.003, c.1 + 0.003), &fur(0.0355, 0.0040), color);
        let pips: &[Dot] = if count == 5 { &[(0.0, 0.0), (-1.0, -1.0), (1.0, 1.0), (-1.0, 1.0), (1.0, -1.0)] } else { &[(0.0, 0.0), (-1.0, 1.0), (1.0, -1.0)] };
        for at in leaning(&pips.iter().map(|p| (p.0 * 0.0190, p.1 * 0.0190)).collect::<Vec<_>>(), (c.0 - 0.003, c.1 + 0.003), turn) {
            pen.round(4, at, (0.0072, 0.0072), 10, VELVET);
        }
    }
}

/// Two clubs, and an exhaust pipe that he calls his third.
fn bag(pen: &mut Pen) {
    let on = |dots: &[Dot]| leaning(dots, (0.003, -0.006), -0.13);
    for (x, high) in [(-0.0165f32, 0.066f32), (0.0035, 0.056)] {
        let line = on(&[(x, 0.0), (x, high)]);
        pen.bar(0, line[0], line[1], 0.0125, SHINE);
        pen.bar(1, line[0], line[1], 0.0060, 0xC9D2D6);
    }
    // A wood with its big head, an iron with a flat one.
    pen.piece(2, &on(&[(-0.044, 0.066), (-0.036, 0.056), (-0.011, 0.056), (-0.010, 0.072), (-0.018, 0.083), (-0.034, 0.082)]), 0x35C9BE);
    pen.piece(2, &on(&[(-0.001, 0.048), (0.011, 0.048), (0.025, 0.058), (0.027, 0.074), (0.020, 0.077)]), 0xDDE6E6);
    let pipe = on(&[(0.0215, 0.0), (0.0215, 0.032), (0.036, 0.043)]);
    for (layer, w, color) in [(0, 0.0215, SHINE), (1, 0.0150, 0x9FB0B8)] {
        pen.bar(layer, pipe[0], pipe[1], w, color);
        pen.bar(layer, pipe[1], pipe[2], w, color);
    }
    pen.round(3, pipe[2], (0.0085, 0.0070), 12, INK);
    // The bag is narrow, and its strap goes across it.
    pen.piece(4, &on(&[(-0.0270, -0.076), (0.0270, -0.076), (0.0315, 0.018), (-0.0315, 0.018)]), 0xDD4A32);
    pen.flat(6, &on(&[(0.0120, -0.076), (0.0270, -0.076), (0.0315, 0.018), (0.0160, 0.018)]), 0x9E2B2C);
    pen.flat(7, &on(&[(-0.0308, 0.002), (-0.0300, -0.014), (0.0275, -0.066), (0.0283, -0.049)]), 0xFFD677);
    pen.piece(8, &on(&[(-0.0335, 0.012), (0.0335, 0.012), (0.0340, 0.022), (-0.0340, 0.022)]), 0x7A1E28);
    pen.piece(8, &on(&[(-0.0290, -0.082), (0.0290, -0.082), (0.0285, -0.073), (-0.0285, -0.073)]), 0x7A1E28);
}

/// Three of them, and somebody has to drive him home.
fn key(pen: &mut Pen) {
    pen.round(0, (0.0, 0.0), (0.0840, 0.0840), 20, GOLD);
    pen.round(1, (0.0, 0.0), (0.0770, 0.0770), 20, 0xFFF1D2);
    pen.bow(2, (0.0, 0.0), (0.0, 360.0), (0.0690, 0.0715), 20, 0xD9A95A);
    let (c, t) = ((-0.022, 0.024), -PI / 4.0 - 0.08);
    let on = |dots: &[Dot]| leaning(dots, c, t);
    // A bow in three rings, a shaft, and a bit that only fits one door.
    pen.round(3, c, (0.0310, 0.0310), 14, INK);
    pen.round(4, c, (0.0245, 0.0245), 14, ROSE);
    pen.round(5, c, (0.0110, 0.0110), 12, INK);
    pen.round(6, c, (0.0080, 0.0080), 12, 0xFFF1D2);
    pen.flat(3, &on(&[(0.024, -0.0085), (0.092, -0.0085), (0.097, 0.0), (0.092, 0.0085), (0.024, 0.0085)]), INK);
    for (x, long) in [(0.052, 0.024), (0.066, 0.018), (0.080, 0.026)] {
        pen.flat(3, &on(&[(x - 0.005, 0.004), (x + 0.005, 0.004), (x + 0.005, long), (x - 0.005, long)]), INK);
    }
    pen.flat(4, &on(&[(0.032, -0.0045), (0.088, -0.0045), (0.088, -0.0010), (0.032, -0.0010)]), 0x8C7F96);
    // On the ring with it: the only thing he ever hit straight.
    pen.bow(6, (-0.026, -0.002), (0.0, 360.0), (0.0100, 0.0140), 12, 0xC98420);
    pen.round(7, (-0.028, -0.036), (0.0265, 0.0265), 14, INK);
    pen.round(8, (-0.028, -0.036), (0.0215, 0.0215), 14, PAPER);
    pen.bow(9, (-0.028, -0.036), (-120.0, 10.0), (0.0150, 0.0210), 7, 0xD3C8B4);
    for (x, y) in [(-0.038, -0.030), (-0.029, -0.025), (-0.034, -0.040), (-0.024, -0.035)] {
        pen.round(9, (x, y), (0.0024, 0.0024), 6, 0xB5A890);
    }
}

/// It ran when it was parked.
fn lemon(pen: &mut Pen) {
    // A wheel, and what is left of one.
    pen.round(0, (-0.034, -0.0600), (0.0245, 0.0245), 12, SHINE);
    pen.round(1, (-0.034, -0.0600), (0.0210, 0.0210), 12, INK);
    pen.round(2, (-0.034, -0.0600), (0.0120, 0.0120), 12, PAPER);
    pen.round(3, (-0.034, -0.0600), (0.0055, 0.0055), 8, INK);
    pen.piece(0, &[(0.008, -0.078), (0.066, -0.078), (0.069, -0.071), (0.054, -0.058), (0.022, -0.058), (0.006, -0.070)], INK);
    pen.round(2, (0.038, -0.0665), (0.0110, 0.0070), 12, PAPER);
    let t = 0.13f32;
    let c = (0.0, 0.008);
    let on = |dots: &[Dot]| leaning(dots, c, t);
    let skin: Vec<Dot> = on(&(0..20).map(|i| i as f32 / 20.0 * TAU).map(|a| {
        // Pointed at both ends.
        let y = a.sin();
        (a.cos() * 0.0500 * (1.0 - 0.10 * y * y), y * 0.0600 + y.powi(9) * 0.0130)
    }).collect::<Vec<_>>());
    pen.rim(3, &skin);
    pen.flat(4, &skin, 0xE6E04A);
    let shade: Vec<Dot> = on(&[(0.010, -0.064), (0.032, -0.048), (0.0475, -0.016), (0.0475, 0.014), (0.036, 0.040), (0.038, 0.006), (0.030, -0.030)]);
    // From its lower corner, all of it can be seen in two parts.
    pen.flat(5, &[shade[0], shade[1], shade[2], shade[6]], 0xA8B02E);
    pen.flat(5, &[shade[6], shade[2], shade[3], shade[4], shade[5]], 0xA8B02E);
    pen.flat(5, &on(&[(-0.038, 0.012), (-0.030, 0.012), (-0.018, 0.044), (-0.024, 0.046), (-0.034, 0.030)]), 0xFBF8B0);
    pen.piece(3, &on(&[(0.002, 0.066), (0.026, 0.066), (0.046, 0.078), (0.024, 0.084), (0.006, 0.076)]), 0x4FAE5A);
    // Two lamps, one of them out, and no illusions.
    for (x, r, color) in [(-0.0175, 0.0135, 0xFFFBE8), (0.0165, 0.0120, 0x7C7A86)] {
        let at = on(&[(x, 0.006)])[0];
        pen.round(6, at, (r + 0.0035, r + 0.0035), 14, INK);
        pen.round(7, at, (r, r), 14, color);
        pen.round(8, (at.0, at.1 - 0.0030), (0.0042, 0.0050), 8, INK);
    }
    for line in [[(-0.034, 0.0225), (-0.006, 0.0285)], [(0.006, 0.0270), (0.030, 0.0200)]] {
        let line = on(&line);
        pen.bar(8, line[0], line[1], 0.0055, 0x7A6A12);
    }
    let mouth = on(&[(-0.018, -0.030), (-0.008, -0.0215), (0.005, -0.0215), (0.016, -0.031)]);
    for two in mouth.windows(2) {
        pen.bar(6, two[0], two[1], 0.0050, INK);
    }
}

// ------------------------------------------------------------------- The driveway

/// How wide and high the board is that covers the reels, in the space of the glass.
pub const BOARD: (f32, f32) = (0.728, 0.440);
/// How large he is on it.
pub const ROLLED: f32 = 0.0390;
/// How far in front of the board the rings are, and how far he is: everything that is painted on it lies behind them.
const RINGS: f32 = 0.076;
const ROLLS: f32 = 0.084;
/// How much further back a ring is that lies around another one.
pub const UNDER: f32 = 0.008;

/// Where a spot is on the board: the street below, then up to the right, around the bend, and back to the garage.
fn spot(i: usize) -> Vec3 {
    along(i.min(SPOTS.len() - 1) as f32)
}

/// The same for everything in between, for whoever rolls there.
pub fn along(at: f32) -> Vec3 {
    let (low, high) = (|k: f32| v(-0.268 + k * 0.128, -0.158 + k * 0.0115, 0.0), |k: f32| v(0.244 - k * 0.128, 0.022 + k * 0.0115, 0.0));
    match at {
        ..=4.0 => low(at),
        5.0.. => high(at - 5.0),
        _ => {
            let (a, b) = (low(4.0), high(0.0));
            let t = (at - 4.0) * PI - FRAC_PI_2;
            let c = (a + b) / 2.0;
            v(c.x + t.cos() * 0.066, c.y + t.sin() * (b.y - a.y) / 2.0, 0.0)
        }
    }
}

/// Where all of it is, seen from the drums that turn: before them, and flat enough to stay behind the frame.
pub fn on_the_glass() -> Transform {
    Transform::from_xyz(0.0, 0.0, 0.100 - BEFORE).with_scale(v(1.0, 1.0, 0.55))
}

/// The driveway with what each place brings, but without him.
pub fn driveway(m: &mut Shape) {
    print(m, Vec3::ZERO, land);
    m.glowing();
    for (i, times) in SPOTS.into_iter().enumerate() {
        let c = spot(i);
        let last = i == 9;
        let (up, size, most) = if last { (0.097, 0.054, 0.150) } else { (0.0600, 0.043, 0.118) };
        let text = thousands(times * STAKE);
        write(m, Face::Slab, &text, c + v(0.0022, up - 0.0024, 0.048), size, most, 0x1C1230);
        write(m, Face::Slab, &text, c + v(0.0, up, 0.052), size, most, if last { GOLD } else { PAPER });
    }
    m.lit();
}

/// All of it that is not a number.
fn land(m: &mut Shape) {
    let corner = Corner::Round(0.030);
    signs::sheet(m, Vec3::ZERO, BOARD, corner, 0x35204E);
    // Dusk over his land, which is all of it.
    let ground = |m: &mut Shape, z: f32, color: Rgb, top: &[Dot], low: f32| {
        // In the corners the frame is round.
        let low = |x: f32| if low < -0.2 { low + (x.abs() - 0.332).max(0.0) } else { low };
        for two in top.windows(2) {
            let ((a, b), (c, d)) = (two[0], two[1]);
            m.quad(v(a, low(a), z), v(c, low(c), z), v(c, d, z), v(a, b, z), color);
        }
    };
    disk_of(m, v(0.135, 0.150, 0.004), 0.054, 24, 0xFF8A5C);
    disk_of(m, v(0.135, 0.150, 0.008), 0.042, 24, 0xFFC27A);
    ground(m, 0.012, 0x6A3560, &[(-0.356, 0.150), (-0.24, 0.186), (-0.17, 0.182), (-0.08, 0.138), (0.0, 0.132), (0.07, 0.146), (0.16, 0.112), (0.25, 0.150), (0.30, 0.152), (0.356, 0.128)], 0.02);
    ground(m, 0.016, 0x2A6E54, &[(-0.356, 0.112), (-0.332, 0.111), (-0.15, 0.106), (0.08, 0.078), (0.332, 0.068), (0.356, 0.066)], -0.212);
    // Somebody mows here, every day, in stripes.
    for i in 0..5 {
        let x = -0.300 + i as f32 * 0.130;
        m.quad(v(x, -0.205, 0.020), v(x + 0.062, -0.205, 0.020), v(x + 0.120, 0.060, 0.020), v(x + 0.058, 0.060, 0.020), 0x32805F);
    }
    signs::rim(m, Vec3::Z * 0.044, BOARD, corner, 0.0, 0.009, GOLD);
    for (x, y, k) in [(-0.196, -0.066, 1.0), (-0.060, -0.052, 0.85), (-0.330, -0.030, 0.9), (0.318, -0.150, 0.9), (0.150, -0.200, 0.75), (-0.030, -0.206, 0.7), (0.335, 0.068, 0.75), (-0.077, 0.100, 0.55), (0.052, 0.086, 0.60), (0.180, 0.074, 0.50)] {
        tree(m, v(x, y, 0.024), k);
    }
    // A pond in the bend, with the one thing that everybody loses there.
    disk_flat(m, v(0.020, -0.033, 0.024), (0.047, 0.0190), 0xF0CF9C);
    disk_flat(m, v(0.020, -0.032, 0.028), (0.041, 0.0145), 0x3FB7C4);
    disk_of(m, v(0.032, -0.030, 0.032), 0.0060, 10, PAPER);
    // The road, pale with a dark edge.
    const STEPS: usize = 100;
    let edge = |i: usize, w: f32, z: f32| {
        let t = mix(-0.42, 9.0, i as f32 / STEPS as f32);
        let way = (along(t + 0.02) - along(t - 0.02)).truncate().normalize_or(Vec2::X).perp() * w;
        [along(t) - way.extend(-z), along(t) + way.extend(z)]
    };
    for (w, z, color) in [(0.0345, 0.036, 0x7A4A52), (0.0295, 0.040, 0xF3D5A4)] {
        for i in 0..STEPS {
            let ([a, b], [c, d]) = (edge(i, w, z), edge(i + 1, w, z));
            m.quad(a, c, d, b, color);
        }
    }
    garage(m, spot(9) + v(-0.002, 0.0, 0.056));
    street(m);
    for c in (0..SPOTS.len()).map(spot) {
        disk_of(m, c + Vec3::Z * 0.060, 0.0215, 16, 0xC98F56);
        disk_of(m, c + Vec3::Z * 0.064, 0.0170, 16, 0xFFF9E8);
    }
}

fn disk_flat(m: &mut Shape, at: Vec3, (w, h): (f32, f32), color: Rgb) {
    let dots: Vec<Vec2> = (0..18).map(|i| Vec2::from_angle(i as f32 / 18.0 * TAU) * Vec2::new(w, h)).collect();
    fan(m, at, &dots, color);
}

/// Cut into balls, like all of them here.
fn tree(m: &mut Shape, foot: Vec3, k: f32) {
    let p = |x: f32, y: f32, z: f32| foot + v(x * k, y * k, z);
    disk_flat(m, foot, (0.016 * k, 0.0045 * k), 0x1C4A40);
    m.quad(p(-0.0028, 0.0, 0.004), p(0.0028, 0.0, 0.004), p(0.0028, 0.018, 0.004), p(-0.0028, 0.018, 0.004), 0x5A2E2A);
    disk_of(m, p(0.0, 0.032, 0.004), 0.0185 * k, 14, 0x16403A);
    disk_of(m, p(0.0, 0.032, 0.008), 0.0165 * k, 14, 0x4FAF6A);
    disk_of(m, p(-0.004, 0.037, 0.012), 0.0085 * k, 10, 0x8FD67E);
}

/// Room for one car, and slippers.
fn garage(m: &mut Shape, at: Vec3) {
    let p = |x: f32, y: f32, z: f32| at + v(x, y, z);
    let mut quad = |x: (f32, f32), y: (f32, f32), z: f32, color: Rgb| _ = m.quad(p(x.0, y.0, z), p(x.1, y.0, z), p(x.1, y.1, z), p(x.0, y.1, z), color);
    quad((-0.063, 0.063), (-0.038, 0.062), -0.012, 0x7A3A22);
    quad((-0.059, 0.059), (-0.034, 0.060), -0.008, IVORY);
    quad((-0.044, 0.044), (-0.034, 0.044), -0.004, 0x7A3A22);
    quad((-0.040, 0.040), (-0.034, 0.040), 0.0, 0xFFD27A);
    quad((-0.069, 0.069), (0.056, 0.070), -0.004, 0x7A3A22);
    quad((-0.066, 0.066), (0.058, 0.068), 0.0, ROSE);
}

/// Where it all ends, one way or another: a mailbox, and the curb.
fn street(m: &mut Shape) {
    let c = spot(0) + v(-0.066, 0.0, 0.0);
    let p = |x: f32, y: f32, z: f32| c + v(x, y, z);
    let mut quad = |x: (f32, f32), y: (f32, f32), z: f32, color: Rgb| _ = m.quad(p(x.0, y.0, z), p(x.1, y.0, z), p(x.1, y.1, z), p(x.0, y.1, z), color);
    quad((-0.007, 0.000), (0.030, 0.056), 0.048, 0x5A2E2A);
    quad((-0.017, 0.014), (0.052, 0.080), 0.048, 0x5A1230);
    quad((-0.015, 0.012), (0.054, 0.078), 0.052, ROSE);
    quad((-0.010, 0.007), (0.067, 0.071), 0.056, 0x5A1230);
    quad((0.012, 0.016), (0.066, 0.092), 0.052, SHINE);
    quad((0.012, 0.026), (0.084, 0.092), 0.056, SHINE);
}

/// Around a spot, in this color: `AQUA` where a putt can end and `ROSE` where a drive can.
pub fn mark(m: &mut Shape, color: Rgb) {
    print(m, Vec3::Z * RINGS, |m| {
        let pen = &mut Pen { m, finish: &PIN, at: Vec3::ZERO, size: 1.0 };
        pen.bow(0, (0.0, 0.0), (0.0, 360.0), (0.0230, 0.0348), 24, DARK);
        pen.bow(1, (0.0, 0.0), (0.0, 360.0), (0.0253, 0.0325), 24, color);
    });
}

/// Where he is on the board, and how far he has turned: as he rolls, and upright where he stops.
pub fn on_his_way(now: f32, to: f32) -> Transform {
    // To the right on the lower road and to the left on the upper one.
    let turned = |at: f32| ((at - 4.5).max(0.0) - at.min(4.5)) * 0.128 / ROLLED;
    Transform::from_translation(along(now)).with_rotation(Quat::from_rotation_z(turned(now) - turned(to)))
}

/// What he was just hit with, up in the sky, for everybody who looks on.
pub fn told(m: &mut Shape, hard: bool) {
    let at = v(-0.050, 0.186, RINGS);
    signs::sheet(m, at, (0.190, 0.056), Corner::Round(0.018), DARK);
    write(m, Face::Slab, if hard { "DRIVE" } else { "PUTT" }, at + Vec3::Z * 0.006, 0.046, 0.165, if hard { ROSE } else { AQUA });
}

/// Dollah on his way, in the middle of a spot, to be turned around his own middle: the one from the portrait, rolled up.
pub fn rolled(m: &mut Shape) {
    print(m, Vec3::Z * ROLLS, ball);
}

fn ball(m: &mut Shape) {
    let pen = &mut Pen { m, finish: &PIN, at: Vec3::ZERO, size: 1.0 };
    let r = ROLLED;
    // One ear and the end of his nose never quite fit in.
    let ear = |k: f32| leaning(&[(-0.0080 * k, 0.0), (0.0080 * k, 0.0), (0.0100 * k, 0.013), (0.0, 0.029 * mix(1.0, k, 0.4)), (-0.0100 * k, 0.013)], (0.018, 0.029), -0.42);
    let nose = [(0.014, -0.030), (0.030, -0.012), (0.0585, -0.0265), (0.0600, -0.0335), (0.0540, -0.0370)];
    for (layer, by, color) in [(0, 0.0070, PAPER), (1, EDGE, LINE)] {
        pen.round(layer, (0.0, 0.0), (r + by, r + by), 24, color);
        pen.flat(layer, &wide(&ear(1.0), by), color);
        pen.flat(layer, &wide(&nose, by), color);
    }
    pen.flat(2, &ear(1.0), 0xFFD468);
    pen.flat(3, &ear(0.60), 0xFF6F90);
    // His bands, bent around him.
    pen.round(4, (0.0, 0.0), (r, r), 24, LINE);
    let on = |k: f32, up: f32| -> Dot { leaning(&[(k * up.cos() * r * 0.97, up.sin() * r * 0.97)], (0.0, 0.0), 0.30)[0] };
    let edges = [-1.0f32, -0.62, -0.20, 0.24, 0.64, 1.0];
    for (i, two) in edges.windows(2).enumerate() {
        let (from, to) = (two[0] + if i > 0 { 0.045 } else { 0.0 }, two[1] - if i < 4 { 0.045 } else { 0.0 });
        for k in 0..8 {
            let up = |k: i32| (k as f32 / 8.0 - 0.5) * PI;
            pen.flat(5, &[on(from, up(k)), on(to, up(k)), on(to, up(k + 1)), on(from, up(k + 1))], if i % 2 == 0 { 0xF0A02C } else { 0xFFC94A });
        }
    }
    pen.flat(6, &wide(&nose, EDGE), LINE);
    pen.flat(7, &nose, 0xFFD468);
    pen.round(8, (0.0575, -0.0310), (0.0064, 0.0060), 10, 0xA82E54);
}

/// The board with everything on it, as it would be with him on one of its spots: where a putt ends and where a drive does.
#[cfg(test)]
fn sample(m: &mut Shape, at: usize) {
    let mut it = Shape::new();
    driveway(&mut it);
    for (far, color) in [(1, AQUA), (2, ROSE)] {
        for to in [at.checked_sub(far), Some(at + far)].into_iter().flatten().filter(|to| *to < 10) {
            let mut ring = Shape::new();
            mark(&mut ring, color);
            it.add(&ring, Transform::from_translation(spot(to)));
        }
    }
    let mut ball = Shape::new();
    rolled(&mut ball);
    it.add(&ball, Transform::from_translation(spot(at)));
    m.add(&it, Transform::from_xyz(0.0, 0.0, BEFORE) * on_the_glass());
}

/// All there is of him, for the test that looks for flickering: the machine with him on it, or what comes up in a game.
#[cfg(test)]
pub fn all(played: bool) -> Shape {
    let mut m = Shape::new();
    if played {
        sample(&mut m, 7);
        m.add(&stands(), Transform::from_xyz(2.0, 0.0, 0.0));
        m.add(&curled(0.0, 1.0), Transform::from_xyz(4.0, 0.0, 0.0));
    } else {
        machine(&mut m);
        let mut stool = Shape::new();
        seat(&mut stool);
        m.add(&lever(), lever_at()).add(&stool, Transform::from_xyz(0.0, 0.0, 0.44));
        m.add(&curled(1.0, 0.62), on_the_tee());
        m.add(&lids(0.5), Transform::IDENTITY).add(&heap(true), Transform::IDENTITY);
        for turn in 0..3 {
            m.add(&runs(turn), Transform::IDENTITY);
        }
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `cargo test -p zoomer how_much_of_dollah -- --ignored --nocapture`
    #[test]
    #[ignore = "only counts"]
    fn how_much_of_dollah_there_is_to_draw() {
        let parts: [(&str, fn(&mut Shape)); 11] = [
            ("body", body), ("nose", nose), ("dashboard", dashboard), ("windscreen", windscreen), ("header", header), ("sign", sign), ("flank", flank), ("seat", seat), ("lever", |m| _ = m.add(&lever(), Transform::IDENTITY)), ("machine", machine), ("all, lit", draw),
        ];
        for (name, part) in parts {
            let mut m = Shape::new();
            part(&mut m);
            println!("{name}: {}", m.triangles());
        }
        for what in [Dollah, Fins, Dice, Bag, Key, Lemon] {
            let mut m = Shape::new();
            symbol(&mut m, what, Vec3::ZERO, 1.0);
            println!("{what:?}: {}", m.triangles());
        }
        let mut m = Shape::new();
        driveway(&mut m);
        println!("driveway {}, himself {:?}", m.triangles(), [curled(0.0, 1.0), curled(1.0, 0.62), stands()].map(|it| it.triangles()));
        let mut lit = Shape::new();
        draw(&mut lit);
        let moves = lids(0.5).triangles() + (0..3).map(|turn| runs(turn).triangles()).max().unwrap_or(0) + curled(1.0, 0.62).triangles() + moving(true).triangles() + moving(false).triangles();
        println!("lids {}, lamps {:?}, heap {:?}, all of it while nobody plays {}", lids(0.5).triangles(), [0, 1, 2].map(|turn| runs(turn).triangles()), [false, true].map(|full| heap(full).triangles()), lit.triangles() + moves);
        assert!(lit.triangles() + moves <= 25_000);
    }

    #[test]
    fn no_ring_is_behind_the_garage() {
        let mut board = Shape::new();
        print(&mut board, Vec3::ZERO, land);
        // The spots themselves are inside of them.
        let far = |p: &Vec3| (0..SPOTS.len()).map(|i| spot(i).truncate().distance(p.truncate())).fold(f32::MAX, f32::min);
        let deep = board.faces().filter(|f| f.at.iter().any(|p| far(p) > 0.022)).map(|f| f.at[0].z).fold(0.0, f32::max);
        assert!(deep + 0.002 < RINGS - UNDER, "{deep}");
    }

    #[test]
    fn nobody_has_won_where_nobody_sits() {
        let line: [Symbol; 3] = std::array::from_fn(|i| LOT[i][STILL[i] as usize]);
        assert!(line.iter().all(|a| line.iter().filter(|b| *b == a).count() == 1), "{line:?}");
    }
}

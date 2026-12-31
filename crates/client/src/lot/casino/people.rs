//! Who is in the casino, besides those who play: guests, staff, the two who deal, and what some of them left behind.
//! Nobody sits where a player could. Guests move in `crowd.wesl` and cost next to nothing, the dealers are put together
//! like players, as one sits right in front of them.

use sim::casino::{BAR, BENCHES, CAGE, COFFEE, CUPS, POKER, POKER_STOOLS, PRIZE, SEAT, SOFAS, STOOLS, TABLE, TAKEN};

use super::*;
use crate::{net::{Session, Status}, people::rig::{Frame, Joint, Pose}, scene::Draw};

// ------------------------------------------------------------------- Guests

/// On that spot, looking at another one.
fn towards((x, s): (f32, f32), y: f32, (tx, ts): (f32, f32)) -> Transform {
    stand(x, y, s, (x - tx).atan2(ts - s))
}

/// What everybody wears who works here.
const UNIFORM: &str = "top=tuxedo:pine/cream; bottoms=chinos:ink/ink; shoes=boots:black/amber";

/// Who is in it, and one who wears another: they look after the cage.
pub const STAFF: [&str; 6] = [
    "body=tall; skin=plain:honey; hair=curls:ink; face=handlebar:ink; shape=long; eyes=easy:brown",
    "body=regular; skin=freckles:porcelain; hair=ponytail:rust; shape=heart; eyes=lashes:green; hat=paper:cream/teal",
    "body=regular; skin=plain:espresso; hair=short:silver; shape=weathered; eyes=squint:dark; hat=visor:teal/amber; glasses=round:black",
    "body=tall; skin=plain:copper; hair=pompadour:ink; face=moustache:ink; shape=jaw; eyes=sleepy:brown",
    "body=compact; skin=plain:umber; hair=afro:ink; shape=round; eyes=smiling:dark; glasses=round:black",
    "body=broad; skin=plain:chestnut; hair=bald; face=beard:ink; shape=square; eyes=squint:brown; hat=peaked:pine/amber; top=uniform:pine/amber; bottoms=uniform:ink/amber; shoes=boots:black/ink",
];

/// What one puts on to lose money in: something with a collar, or something that looks as if it brought luck last time.
pub const EVENING: [&str; 17] = [
    "top=tuxedo:ink/cream; bottoms=chinos:ink/ink; shoes=golf:black/cream",
    "top=hawaiian:teal/amber; bottoms=chinos:cream/tan; shoes=sandals:brown/cream",
    "hat=flat_cap:brown/tan; top=argyle:rust/cream; bottoms=chinos:brown/ink; shoes=golf:cream/brown",
    "glasses=aviators:ink/amber; top=polo:amber/navy; bottoms=chinos:navy/ink; shoes=trainers:navy/cream",
    "top=tuxedo:plum/cream; bottoms=chinos:charcoal/ink; shoes=golf:plum/cream",
    "hat=bucket:cream/teal; top=hawaiian:navy/amber/sunset; bottoms=shorts:cream/tan; shoes=trainers:cream/navy",
    "top=leather:brown/cream; bottoms=chinos:navy/ink; shoes=boots:tan/ink",
    "top=polo:teal/cream; bottoms=chinos:stone/brown; shoes=trainers:teal/cream",
    "glasses=huge:amber/teal; top=argyle:pine/amber; bottoms=chinos:tan/brown; shoes=golf:brown/cream",
    "top=tuxedo:navy/cream; bottoms=chinos:navy/ink; shoes=golf:black/cream",
    "top=tee:charcoal; bottoms=chinos:tan/brown; shoes=boots:brown/ink",
    "hat=visor:amber/navy; top=polo:rust/cream; bottoms=chinos:charcoal/ink; shoes=trainers:cream/rust",
    "glasses=clear:frost; top=argyle:plum/cream/plain; bottoms=chinos:ink/ink; shoes=golf:plum/cream",
    "top=hawaiian:ink/lilac; bottoms=chinos:cream/tan; shoes=sandals:tan/navy",
    "hat=top_hat:ink/plum; top=tuxedo:charcoal/cream; bottoms=chinos:charcoal/ink; shoes=golf:black/cream",
    "top=polo:navy/cream/chest_band; bottoms=chinos:tan/brown; shoes=trainers:navy/cream",
    "top=leather:cherry/cream; bottoms=chinos:ink/ink; shoes=boots:black/ink",
];

fn uniform(which: usize) -> Character {
    Character::from_text(&format!("{UNIFORM}; {}", STAFF[which]))
}

/// Drinks on a tray, for a hand that is held up: there everything stands on its head.
fn drinks() -> Shape {
    let mut m = Shape::new();
    m.rod(v(0.0, -0.115, 0.0), v(0.0, -0.13, 0.0), 0.19, 14, BRASS);
    for (x, z, color) in [(-0.07, 0.05, 0xE88A4A), (0.08, 0.04, 0xBFE8E0), (0.0, -0.09, 0xF2B84A)] {
        m.rod(v(x, -0.13, z), v(x, -0.25, z), 0.036, 8, color);
        m.rod(v(x, -0.25, z), v(x, -0.255, z), 0.036, 8, CREAM);
    }
    m
}

pub fn guests() -> Vec<Seat> {
    let who = |i: i32| folk::clad(i as usize, &EVENING);
    let mut all = Vec::new();
    for (k, i) in TAKEN.into_iter().enumerate() {
        all.push(Seat::new(who(k as i32), reels::place(i) * Transform::from_xyz(0.0, 0.62, SEAT), Way::Play));
    }
    for (k, i) in [0, 1, 3, 4, 6, 8].into_iter().enumerate() {
        let x = BAR.x - BAR.half_width + 0.9 + i as f32 * 1.78;
        // Two of them talk to each other instead of to the bottles.
        let turn = [0.0, 0.0, -0.9, 0.9, 0.0, 0.25][k];
        all.push(Seat::new(who(k as i32 + 20), stand(x, 0.78, BAR.s - 1.05, turn), Way::Sit).with(Holds::Cup));
    }
    // Two who had enough, and some who wait for somebody else to have it.
    for (k, (n, a)) in [(0, 0.5f32), (0, 2.3), (0, 4.0), (1, 1.2), (1, 5.4)].into_iter().enumerate() {
        let it = SOFAS[n];
        let who = who(k as i32 + 40);
        // Those with short legs sit closer to its edge, or they would have them inside it.
        let out = (it.half_width + 0.22 - crate::people::parts::frame(&who).thigh).max(1.28);
        let at = stand(it.x + a.sin() * out, 0.53, it.s - a.cos() * out, a + PI);
        let seat = Seat::new(who, at, Way::Sit);
        all.push(if k % 2 == 0 { seat.with(Holds::Cup) } else { seat });
    }
    for (k, (n, along)) in [(0, -0.7f32), (0, 0.9), (1, 0.75), (1, -0.1)].into_iter().enumerate() {
        let (it, way) = (BENCHES[n], -BENCHES[n].x.signum());
        all.push(Seat::new(who(k as i32 + 50), stand(it.x + way * 0.25, 0.52, it.s + along, -way * FRAC_PI_2), Way::Sit));
    }
    let (cards, poker, cart) = ((TABLE.x, TABLE.s), (POKER.x, POKER.s), (PRIZE.x, PRIZE.s));
    let window = (CAGE.x - 2.2, CAGE.s);
    let mut on = |k: i32, at: (f32, f32), looks: (f32, f32), way: Way, holds: Holds| {
        // On top of the carpets, or their shoes would be in them.
        let seat = Seat::new(who(k), towards(at, 0.035, looks), way);
        all.push(if way == Way::Film { seat } else { seat.with(holds) });
    };
    // Nobody can bump into a guest, so they stand where one hardly walks: in corners, or close to something solid. The
    // runners and the aisle of the machines are free.
    // Around the tables, at the outer corners of the railings.
    on(33, (-6.16, -82.99), cards, Way::Nod, Holds::Nothing);
    on(34, (6.05, -83.1), cards, Way::Any, Holds::Cup);
    on(35, (6.05, -94.9), cards, Way::Nod, Holds::Nothing);
    on(36, (-9.1, -95.8), poker, Way::Any, Holds::Cup);
    on(37, (-19.9, -84.2), poker, Way::Nod, Holds::Nothing);
    // Whoever believes in the cart, and whoever only wants to have been there. The stand is round and what stops people
    // is square, so its corners are free. Nobody stands where they would hide it from the doors.
    let corner = |a: f32, b: f32| (cart.0 + a * 1.72, cart.1 + b * 1.72);
    on(38, corner(1.0, -1.0), cart, Way::Film, Holds::Phone);
    on(39, corner(-1.0, 1.0), cart, Way::Any, Holds::Nothing);
    on(41, corner(1.0, 1.0), cart, Way::Nod, Holds::Nothing);
    // At the only window that is open, and at the one that isn't.
    on(61, (window.0 + 0.1, window.1 - 1.72), window, Way::Any, Holds::Nothing);
    on(73, (window.0 - 0.95, window.1 - 1.78), window, Way::Nod, Holds::Nothing);
    on(63, (window.0 + 4.3, window.1 - 1.75), (window.0 + 4.4, window.1), Way::Call, Holds::Nothing);
    // Two in front of the sun, and the one who takes the picture beside the cage.
    on(64, (16.7, BACK - 0.75), (14.0, -74.4), Way::Any, Holds::Cup);
    on(67, (17.6, BACK - 0.70), (14.0, -74.4), Way::Wave, Holds::Nothing);
    on(65, (12.35, -73.6), (17.1, BACK - 0.7), Way::Film, Holds::Phone);
    // Against the towers of the machines, out of points.
    on(66, (15.35, -82.4), (10.0, -82.4), Way::Lean, Holds::Nothing);
    // Two who have met here behind a column, one who wants the ceiling in the picture, and one who counts the cups.
    on(68, (-9.4, -99.0), (-9.7, -98.0), Way::Any, Holds::Cup);
    on(69, (-9.6, -98.0), (-9.4, -99.0), Way::Wave, Holds::Nothing);
    on(70, (8.5, -99.75), (0.0, -89.0), Way::Film, Holds::Phone);
    on(71, (CUPS.x + 0.85, CUPS.s - 1.75), (CUPS.x, CUPS.s), Way::Nod, Holds::Nothing);
    on(72, (BAR.x + BAR.half_width + 0.62, BAR.s - 0.35), (BAR.x + 5.0, BAR.s - 1.1), Way::Any, Holds::Cup);
    // THERE IS NO GOLF IN HERE, says the sign.
    let golfer = Character::from_text("body=round; skin=rosy:peach; hair=horseshoe:brown; face=moustache:brown; shape=round; eyes=awake:blue; top=argyle:plum/amber; bottoms=checks:amber/plum; shoes=golf:cream/brown; gloves=golf:cream");
    all.push(Seat::new(golfer, stand(PUTTS.0, 0.02, PUTTS.1 - 0.52, 0.0), Way::Putt));
    staff_about(&mut all);
    // One stands right beside them: only what their shape doesn't need goes.
    all.into_iter().map(|it| it.simpler(0.002).indoors().met()).collect()
}

/// Those who work here, but don't deal.
fn staff_about(all: &mut Vec<Seat>) {
    // On a step, as the counter is high. So is the opinion of the one behind it.
    let keeper = uniform(0);
    let (mut glass, mut cloth) = (Shape::new(), Shape::new());
    glass.lathe(v(0.0, -0.20, -0.02), &[(0.030, 0.0), (0.045, 0.14), (0.0, 0.13)], 9, |_| 0xBFE8E0);
    cloth.block((-0.20, -0.06), (0.075, -0.05, 0.05), (0.04, -0.03, 0.03), CREAM);
    all.push(Seat::new(keeper, stand(BAR.x + 0.95, 0.18, BAR.s + 1.35, PI), Way::Polish).wearing(Joint::HandL, glass).wearing(Joint::HandR, cloth));
    let second = uniform(1);
    all.push(Seat::new(second, stand(BAR.x - 4.6, 0.18, BAR.s + 1.4, PI + 0.35), Way::Any).with(Holds::Cup));
    let clerk = uniform(2);
    all.push(Seat::new(clerk, stand(CAGE.x - 2.2, 0.32, CAGE.s + 0.15, PI), Way::Nod));
    // Whoever wants to know what is in the bags has to go past this one.
    all.push(Seat::new(Character::from_text(STAFF[5]), stand(CAGE.x - CAGE.half_width - 0.60, 0.035, CAGE.s - 1.05, PI - 0.35), Way::Nod));
    for (x, s, turn, which) in [
        // One beside the column at the bar, the other at the end of the bricks.
        (-7.95, -79.75, 2.3, 3),
        (-18.15, -97.3, 0.6, 4),
    ] {
        all.push(Seat::new(uniform(which), stand(x, 0.02, s, turn), Way::Serve).wearing(Joint::HandR, drinks()));
    }
}

// ------------------------------------------------------------------- What lies around

/// Where somebody practices, although the signs say what they say: where they hide nothing from whoever comes in.
const PUTTS: (f32, f32) = (11.6, -98.3);

/// Small things for whoever walks around with open eyes. All of it is flat on the floor or on something that is there.
pub fn left_behind(m: &mut Shape) {
    // A green of one's own, with a hole that is a little too far away and a rim behind it that brings the ball back. Where it
    // rolls is in `crowd.wesl`.
    let (x, z) = (PUTTS.0, -PUTTS.1);
    m.floor((x - 2.23, x + 0.6), (z - 0.36, z + 0.36), 0.030, CREAM);
    m.floor((x - 2.19, x + 0.56), (z - 0.32, z + 0.32), 0.033, 0x3F8F5C);
    let rim = |i: i32| (i as f32 / 10.0 * PI).sin_cos();
    for i in 0..10 {
        let at = |(sin, cos): (f32, f32)| v(x - 1.75 - sin * 0.37, 0.055, z - cos * 0.22);
        // A little too long, so that no gap is left between two of them.
        let (a, b) = (at(rim(i)), at(rim(i + 1)));
        let more = (b - a) * 0.09;
        m.rod(a - more, b + more, 0.025, 6, CREAM);
    }
    let hole = |m: &mut Shape, c: Vec3| {
        let p = |i: i32, r: f32, up: f32| c + v((i as f32 / 14.0 * TAU).cos() * r, up, (i as f32 / 14.0 * TAU).sin() * r);
        for i in 0..14 {
            m.tri(p(0, 0.0, 0.003), p(i + 1, 0.10, 0.003), p(i, 0.10, 0.003), 0x16202A);
            m.quad(p(i + 1, 0.10, 0.004), p(i + 1, 0.125, 0.004), p(i, 0.125, 0.004), p(i, 0.10, 0.004), BRASS);
        }
    };
    hole(m, v(x - 1.75, 0.034, z));
    let ball = |m: &mut Shape, at: Vec3| _ = m.sphere(at, Vec3::splat(0.042), (6, 9), |_, _| 0xFBF4E4);
    for (dx, dz) in [(-1.38, 0.26), (-2.13, -0.25), (-1.46, -0.27)] {
        ball(m, v(x + dx, 0.075, z + dz));
    }
    // The same in the lounge: three feet short, as always.
    let c = v(-19.6, 0.052, 104.6);
    hole(m, c);
    ball(m, c + v(0.21, 0.04, 0.05));
    // One that rolled under the bar, and a tee in the last glass on the coffee table.
    ball(m, v(BAR.x + 5.2, 0.07, -BAR.s + 0.86));
    m.rod(v(COFFEE.x + 0.49, 0.50, -COFFEE.s - 0.08), v(COFFEE.x + 0.54, 0.70, -COFFEE.s - 0.06), 0.008, 5, CLAY);
}

// ------------------------------------------------------------------- Dealers

/// Deals at one of the two tables, and what they have seen there last.
#[derive(Component)]
pub struct Dealer {
    poker: bool,
    /// How many cards lie there, and how long ago that changed.
    cards: usize,
    dealt: f32,
    /// Whether the round is over, and for how long.
    over: bool,
    since: f32,
    /// Which way they look, so that they never turn all at once.
    yaw: f32,
}

/// Where they stand: close enough to have both hands on the table.
const DEALERS: [(f32, f32); 2] = [(TABLE.x, -87.92), (POKER.x, -88.32)];

pub fn staff(commands: &mut Commands, ink: &Handle<Ink>, tag: &Ground) {
    let looks = [
        "body=tall; skin=plain:umber; hair=horseshoe:silver; face=moustache:silver; shape=weathered; eyes=easy:dark; hat=visor:teal/amber; glasses=monocle:amber; top=tuxedo:ink/teal; bottoms=chinos:ink/ink; shoes=boots:black/amber; gloves=driving:cream",
        "body=regular; skin=freckles:peach; hair=ponytail:rust; shape=heart; eyes=lashes:green; hat=visor:amber/teal; glasses=round:black; top=tuxedo:plum/cream; bottoms=chinos:ink/ink; shoes=boots:black/amber",
    ];
    for (i, look) in looks.into_iter().enumerate() {
        let (x, s) = DEALERS[i];
        let spot = commands.spawn((tag.clone(), stand(x, 0.0, s, PI), Visibility::default())).id();
        let person = rig::spawn(commands, ink, &Character::from_text(look), spot, 0, None, None, true);
        commands.entity(person).insert(Dealer { poker: i == 1, cards: 0, dealt: 60.0, over: false, since: 60.0, yaw: 0.0 });
    }
}

/// The sun doesn't get in here, so nobody would see their shadows. They are put together limb by limb, and all of it hangs from them.
fn shadeless(mut commands: Commands, new: Query<Entity, Added<Dealer>>, kids: Query<&Children>) {
    for dealer in &new {
        for part in kids.iter_descendants(dealer) {
            commands.entity(part).insert(NotShadowCaster);
        }
    }
}

/// Watches the tables, and moves the two behind them.
fn deals(time: Res<Time>, (game, session): (Res<Game>, Res<Session>), mut all: Query<(&mut Dealer, &mut Person)>) {
    if game.world.road != Road::Casino || game.paused {
        return;
    }
    let (t, dt) = (time.elapsed_secs(), time.delta_secs());
    let room = session.room.as_ref().filter(|_| session.status == Status::Playing);
    for (mut it, mut person) in &mut all {
        // How many cards there are, whether it is over, whose turn it is, and who sits there at all.
        let (cards, over, turn, there): (usize, bool, Option<usize>, [bool; 4]) = if it.poker {
            room.and_then(|r| r.poker.as_ref()).map_or((0, false, None, [false; 4]), |t| {
                let hands = (0..4).filter(|at| t.seats[*at].is_some_and(|s| s.plays)).count() * 2;
                (hands + t.board.len(), t.stage == protocol::poker::Stage::Over, t.turn(), std::array::from_fn(|i| t.seats[i].is_some()))
            })
        } else {
            room.and_then(|r| r.table.as_ref()).map_or((0, false, None, [false; 4]), |t| {
                use protocol::cards::Stage;
                let hands: usize = t.chairs.iter().flatten().flat_map(|c| &c.hands).map(|h| h.cards.len()).sum();
                let turn = if let Stage::Turn { chair, .. } = t.stage { Some(usize::from(chair)) } else { None };
                (hands + t.dealer.len(), t.stage == Stage::Paid, turn, std::array::from_fn(|i| t.chairs[i].is_some()))
            })
        };
        (it.dealt, it.since) = (it.dealt + dt, it.since + dt);
        if cards > it.cards && it.dealt > 0.5 {
            it.dealt = 0.0;
        }
        if over && !it.over {
            it.since = 0.0;
        }
        (it.cards, it.over) = (cards, over);
        let own = t + if it.poker { 5.7 } else { 0.0 };
        // At whoever has to decide something, or at one after the other.
        let next = (own / 2.6) as usize;
        let looks = turn.or_else(|| (0..4).map(|k| (next + k * 3) % 4).find(|at| there[*at]));
        let to = looks.map_or((own * 0.45).sin() * 0.6, |at| {
            let (stools, (x, s)) = if it.poker { (POKER_STOOLS, DEALERS[1]) } else { (STOOLS, DEALERS[0]) };
            (stools[at].0 - x).atan2(s - stools[at].1).clamp(-1.1, 1.1)
        });
        it.yaw += (to - it.yaw) * (1.0 - (-dt * 5.0).exp());
        person.pose = dealing(&person.frame, own, it.yaw, it.dealt, it.since);
    }
}

/// 0, up to 1 and back again between two times.
fn swell(t: f32, from: f32, to: f32) -> f32 {
    let soft = |t: f32| t.clamp(0.0, 1.0) * t.clamp(0.0, 1.0) * (3.0 - 2.0 * t.clamp(0.0, 1.0));
    soft((t - from) / 0.35) * soft((to - t) / 0.45)
}

/// Both hands on the table and an eye on everybody. Now and then there is something to put right: the moustache, or the
/// chips. A card takes one hand to the shoe and out over the cloth, and at the end both of them say that it wasn't their fault.
fn dealing(frame: &Frame, t: f32, yaw: f32, dealt: f32, over: f32) -> Pose {
    let neck = frame.thigh + frame.shin + rig::ANKLE + frame.torso;
    let mut pose = Pose::default();
    let breath = (t * 1.7).sin();
    let round = t % 15.0;
    let (face, stack) = (swell(round, 5.0, 7.4), swell(round, 10.0, 12.6));
    let shrug = swell(over, 0.5, 2.8);
    let (draw, push) = (swell(dealt, 0.0, 0.55), swell(dealt, 0.35, 1.1));
    pose.hips.x = (t * 0.5).sin() * 0.03;
    pose.turn(Joint::Torso, Quat::from_rotation_y(yaw * 0.28 + draw * 0.25) * Quat::from_rotation_x(-0.13 + breath * 0.008 + shrug * 0.12));
    let tilt = 0.16 * shrug + 0.08 * (t * 0.31).sin();
    let nod = -0.10 + 0.05 * breath * swell(t % 6.0, 1.0, 2.6) - 0.12 * stack;
    pose.turn(Joint::Head, Quat::from_rotation_y(yaw * 0.62 * (1.0 - face * 0.5) - stack * 0.2) * Quat::from_rotation_z(tilt) * Quat::from_rotation_x(nod));
    // The hands: the right one of a dealer is at the left as one sees it.
    let rest = |side: f32| v(side * 0.34 + pose.hips.x, 1.03, -0.47 + 0.01 * (t * 1.3 + side).sin());
    let twirl = v(0.035 * (t * 5.0).sin(), 0.012 * (t * 5.0).cos(), 0.0);
    let right = rest(1.0).lerp(v(0.05, neck + 0.10, -0.20) + twirl, face).lerp(v(0.56, 1.20, -0.36), shrug);
    let tap = Vec3::Y * 0.05 * (t * 7.0).sin().max(0.0);
    let left = rest(-1.0).lerp(v(-0.14, 1.07, -0.52) + tap, stack).lerp(v(-0.60, 1.10, -0.52), draw).lerp(v(-0.05, 1.05, -0.78), push * (1.0 - draw)).lerp(v(-0.56, 1.20, -0.36), shrug);
    pose.reach(frame, 1.0, right).reach(frame, -1.0, left);
    pose
}

pub fn plugin(app: &mut App) {
    app.add_systems(Update, (shadeless, deals).after(Draw));
}

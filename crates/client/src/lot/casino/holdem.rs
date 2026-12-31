//! Texas hold'em at the other table of the casino. The rules are in `protocol::poker`, and `table` has everything that
//! both tables need: the cards, the chips, the money and where one sits.

use protocol::{cards::Card, poker::{BIG, BRINGS, Choice, Did, RAISES, SEATS, Seat, Stage, Table, five, name, told, worth}};
use sim::casino::{POKER, POKER_STOOLS};

use super::{table::{Lie, Offer, What, facing_table}, *};
use crate::{finale::thousands, net::{Session, Status}, scene::{Draw, Look}};

/// Who plays for the house, in the order of the server. The last one only comes when somebody was sent away during a hand.
const BOTS: [(&str, &str); 4] = [
    ("Par Eddie", "body=round; skin=rosy:porcelain; hair=horseshoe:silver; face=moustache:silver; hat=visor:cream/teal; top=argyle:pine/amber; bottoms=chinos:tan/cream; shoes=golf:cream/brown"),
    ("Caddy Carl", "body=tall; skin=plain:honey; hair=short:brown; face=handlebar:brown; top=polo:teal/cream; bottoms=chinos:navy/ink; shoes=trainers:mint/cream"),
    ("Mulligan Mae", "body=regular; skin=freckles:peach; hair=curls:rust; glasses=aviators:ink/amber; top=tuxedo:plum/cream; bottoms=chinos:ink/amber; shoes=boots:black/amber"),
    ("Bogey Bill", "body=broad; skin=plain:umber; hair=short:black; face=beard:ink; top=vest:amber/cream; bottoms=chinos:brown/tan; shoes=golf:cream/ink"),
];
/// How high the cloth is.
pub const CLOTH: f32 = 0.944;

/// The table that is on, for whoever is in the casino.
pub fn table<'a>(game: &Game, session: &'a Session) -> Option<&'a Table> {
    let here = game.world.road == Road::Casino && session.status == Status::Playing;
    session.room.as_ref().filter(|_| here)?.poker.as_ref()
}

/// Where the pot lies: beside the cards, or it would cover one of them for whoever sits across.
pub fn pot() -> Vec3 {
    middle() + v(-0.58, 0.0, 0.0)
}

pub fn middle() -> Vec3 {
    v(POKER.x, CLOTH, -POKER.s)
}

fn called(seat: &Seat, session: &Session) -> String {
    if seat.bot {
        return BOTS[usize::from(seat.player) % BOTS.len()].0.into();
    }
    let players = session.room.iter().flat_map(|r| &r.players);
    players.into_iter().find(|p| p.id == seat.player).map_or_else(String::new, |p| p.name.clone())
}

/// What one can do now, with what it costs, and whether.
pub fn options(t: &Table, at: usize) -> Vec<Offer<Choice>> {
    let (turn, call) = (t.turn() == Some(at), t.to_call(at));
    let first = if turn && call == 0 { "Check" } else { "Call" };
    [(first, Choice::Call), ("Fold", Choice::Fold), ("Raise", Choice::Half), ("Big raise", Choice::Pot), ("All in", Choice::AllIn)].into_iter().map(|(name, what)| {
        let cost = t.costs(at, what);
        let note = match (what, cost) {
            _ if !turn => String::new(),
            (Choice::Call, _) if call == 0 => "Costs nothing".into(),
            (Choice::Fold, Some(_)) => "Give up the hand".into(),
            (Choice::Fold, None) => "Check is free".into(),
            (_, Some(points)) => thousands(points),
            (Choice::AllIn, None) if t.raises < RAISES => "Same as a call".into(),
            _ if t.raises >= RAISES => "No more raises".into(),
            _ => "Too few chips".into(),
        };
        Offer { name: name.into(), note, what, can: cost.is_some() }
    }).collect()
}

/// Everything that lies on this table.
pub fn lies(t: &Table, me: Option<usize>, hole: Option<[Card; 2]>) -> Vec<Lie> {
    let mut all = Vec::new();
    let flat = Quat::from_rotation_x(-FRAC_PI_2);
    let deck = Transform::from_translation(middle() + v(0.0, 0.06, 0.0)).with_rotation(flat);
    let over = t.stage == Stage::Over;
    // What the winner has won with comes forward.
    let best = t.seats.iter().flatten().filter(|s| over && s.paid > 0).max_by_key(|s| s.paid).and_then(|s| s.shown);
    let wins = best.map(|h| five(&[&h[..], &t.board].concat())).unwrap_or_default();
    for (at, seat) in t.seats.iter().enumerate() {
        let Some(seat) = seat else { continue };
        let (way, turn) = facing_table(POKER_STOOLS[at], middle());
        let (right, around) = (v(-way.z, 0.0, way.x), Quat::from_rotation_y(turn));
        let stool = v(POKER_STOOLS[at].0, CLOTH, -POKER_STOOLS[at].1);
        // Towards the near end of the table, as on the other side there is no cloth left.
        let end = (POKER_STOOLS[at].0 - POKER.x).signum() * (POKER.s - POKER_STOOLS[at].1).signum();
        let key = 10 + at as u8;
        if seat.plays && seat.did != Did::Fold {
            for k in 0..2 {
                let seen = if me == Some(at) { hole } else { seat.shown }.map(|c| c[k].0);
                let side = k as f32 - 0.5;
                let ahead = if over && seat.paid > 0 && seen.is_some_and(|c| wins.contains(&Card(c))) { 0.08 } else { 0.0 };
                let place = stool + way * (1.0 + ahead) + right * (side * if seen.is_some() { 0.165 } else { 0.09 }) + Vec3::Y * (k as f32 * 0.004);
                let to = Transform::from_translation(place).with_rotation(around * Quat::from_rotation_y(side * -0.12) * flat);
                // One after the other, twice around.
                let wait = (k as f32 * SEATS as f32 + ((at + SEATS - usize::from(t.button) - 1) % SEATS) as f32) * 0.12;
                all.push(Lie { key: (key, 0, k as u8), what: What::Card(seen), to, from: if seen.is_some() && me != Some(at) { to } else { deck }, wait: if seen.is_some() && me != Some(at) { 0.0 } else { wait } });
            }
        }
        let pile = |far: f32, aside: f32| Transform::from_translation(stool + way * far + right * aside).with_rotation(around);
        let stack = pile(0.90, if end > 0.0 { 0.28 } else { -0.50 });
        if seat.stack > 0 {
            all.push(Lie { key: (key, 0, 100), what: What::Chips(seat.stack / 25 * 25), to: stack, from: stack, wait: 0.0 });
        }
        if seat.bet > 0 && !over {
            all.push(Lie { key: (key, 0, 101), what: What::Chips(seat.bet / 25 * 25), to: pile(1.24, 0.0), from: stack, wait: 0.0 });
        }
        if t.button == at as u8 {
            let to = pile(1.13, -0.27 * end);
            all.push(Lie { key: (key, 0, 102), what: What::Button, to, from: to, wait: 0.0 });
        }
        if over && seat.paid > 0 {
            let to = pile(1.24, 0.10 * end);
            all.push(Lie { key: (key, 0, 103), what: What::Chips(seat.paid as u32 / 25 * 25), to, from: Transform::from_translation(pot()), wait: 0.8 });
        }
    }
    for (k, card) in t.board.iter().enumerate() {
        // For those at the front, where the game looks from most of the time, and big enough for the others.
        let ahead = if wins.contains(card) { 0.12 } else { 0.0 };
        let to = Transform::from_translation(middle() + v((k as f32 - 2.0) * 0.175, 0.0, ahead)).with_rotation(flat);
        all.push(Lie { key: (20, 0, k as u8), what: What::Card(Some(card.0)), to, from: deck, wait: if k < 3 { k as f32 * 0.15 } else { 0.0 } });
    }
    let bets: u32 = t.seats.iter().flatten().map(|s| s.bet).sum();
    let lies = t.pot() - bets;
    if lies >= 25 && !over {
        let to = Transform::from_translation(pot());
        all.push(Lie { key: (20, 0, 100), what: What::Chips(lies / 25 * 25), to, from: to, wait: 0.0 });
    }
    all
}

/// A hand in the middle of it, for pictures, or what has just come of it: 18 is its end, 19 the next one, and with 20 one
/// puts everything in while another gives up.
pub fn sample(others: u8, which: u32, then: bool) -> Table {
    let over = which == 18 && then;
    let seat = |player: u8, bot: bool, stack: u32, bet: u32, did: Did| Some(Seat { player, bot, stack, bet, put: bet + 100, plays: true, did, shown: None, paid: 0 });
    let mate = if others > 0 { seat(1, false, 725, 50, Did::Call) } else { seat(1, true, 725, 50, Did::Call) };
    let seats = [seat(0, false, 875, 50, Did::Nothing), seat(0, true, 1_150, 0, Did::Fold), mate, seat(2, true, 550, 100, Did::Raise)];
    let mut t = Table { round: 1, stage: Stage::Bets { turn: Some(0) }, board: vec![Card(8), Card(33), Card(24), Card(50)], dead: 25, button: 2, seats, ..Table::default() };
    if over {
        t.stage = Stage::Over;
        t.board.push(Card(21));
        for (seat, paid, shown) in [(0, -150, [Card(0), Card(13)]), (2, 1_250, [Card(37), Card(6)])] {
            if let Some(seat) = &mut t.seats[seat] {
                (seat.paid, seat.shown, seat.player) = (paid, Some(shown), if seat.player == 1 && others > 2 { 3 } else { seat.player });
            }
        }
    }
    if which == 19 && then {
        (t.round, t.dead) = (2, 0);
        t.board.clear();
        for (at, seat) in t.seats.iter_mut().enumerate().filter_map(|(at, s)| Some((at, s.as_mut()?))) {
            let bet = [25, 50, 0, 0][at];
            (seat.did, seat.bet, seat.put, seat.stack) = (Did::Nothing, bet, bet, 1_000 - bet);
        }
    }
    if which == 20 && then {
        if let Some(seat) = &mut t.seats[3] {
            (seat.did, seat.bet, seat.put, seat.stack) = (Did::AllIn, 650, 750, 0);
        }
        if let Some(seat) = &mut t.seats[2] {
            seat.did = Did::Fold;
        }
    }
    t
}

/// What stands over a seat, and whether it is their turn.
pub fn label(t: &Table, at: usize, session: &Session) -> Option<(String, bool)> {
    // There are more signs than seats: the last ones belong to the machines.
    let seat = t.seats.get(at)?.as_ref()?;
    let who = called(seat, session);
    let did = match (t.stage, seat.did) {
        (Stage::Over, _) if seat.paid > 0 => format!("+{}", thousands(seat.paid as u32)),
        (Stage::Over, _) if seat.shown.is_some() => name(worth(&[&seat.shown?[..], &t.board].concat())).into(),
        _ if !seat.plays && !table::closes(session) => "Next hand".into(),
        (_, Did::Nothing) => thousands(seat.stack),
        (_, Did::Check) => "Check".into(),
        (_, Did::Call) => format!("Call {}", thousands(seat.bet)),
        (_, Did::Raise) => format!("Raise to {}", thousands(seat.bet)),
        (_, Did::Fold) => "Fold".into(),
        (_, Did::AllIn) => "All in".into(),
    };
    Some((format!("{who}   {did}"), t.turn() == Some(at)))
}

/// Before the chest of whoever sits there: over their heads it would be above the screen of those across the table.
pub fn over(at: usize) -> Vec3 {
    let (x, s) = POKER_STOOLS[at];
    v(x, 1.10, -s) + facing_table((x, s), middle()).0 * 0.45
}

/// The line for whoever plays: how it stands or how it ended.
pub fn title(t: &Table, at: usize, session: &Session) -> String {
    let Some(mine) = &t.seats[at] else { return String::new() };
    match t.stage {
        Stage::Empty => String::new(),
        Stage::Over => {
            let Some(best) = t.seats.iter().flatten().max_by_key(|s| s.paid) else { return String::new() };
            let who = if !best.bot && best.player == mine.player && !mine.bot { "You win".into() } else { format!("{} wins", called(best, session)) };
            let with = best.shown.map(|h| {
                let hand = told(&[&h[..], &t.board].concat()).to_lowercase();
                let one = if ["pair", "straight", "flush", "full", "royal"].iter().any(|w| hand.starts_with(w)) { "a " } else { "" };
                format!(" with {one}{hand}")
            });
            format!("{who} {}{}", thousands(best.paid.max(0) as u32), with.unwrap_or_default())
        }
        Stage::Bets { .. } if !mine.plays && table::closes(session) => String::new(),
        Stage::Bets { .. } if !mine.plays => "You're in on the next hand".into(),
        Stage::Bets { .. } if mine.did == Did::Fold => "You folded".into(),
        Stage::Bets { turn } if turn == Some(at as u8) => "Your turn".into(),
        Stage::Bets { turn } => match turn.and_then(|i| t.seats[usize::from(i)].as_ref()) {
            Some(who) => format!("{}'s turn", called(who, session)),
            None => "Cards are coming".into(),
        },
    }
}

/// How many seconds the server gives for a decision.
pub const THINK: u32 = 15;

/// The least to sit down with.
pub const TAKES: u32 = 2 * BIG;

/// With how much somebody sits down who can lose so much today.
pub fn brings(most: u32) -> Option<u32> {
    let all = most.min(BRINGS) / 25 * 25;
    (all >= TAKES).then_some(all)
}

/// Why nobody can have that seat yet, if a computer player still has cards there.
pub fn busy(t: &Table, at: usize, session: &Session) -> Option<String> {
    let seat = t.seats.get(at)?.as_ref().filter(|s| s.bot && !t.is_free(at))?;
    Some(format!("{} is still in this hand. You can have the seat after it", called(seat, session)))
}

/// Whether getting up means folding a hand about which there is still something to say.
pub fn folds(t: &Table, at: usize) -> bool {
    matches!(t.stage, Stage::Bets { .. }) && t.is_in(at) && t.seats[at].is_some_and(|s| s.stack > 0)
}

/// A computer player on a stool.
#[derive(Component)]
pub struct Regular {
    seat: usize,
    who: u8,
}

/// Seats and moves those who play for the house.
fn regulars(
    mut commands: Commands,
    time: Res<Time>,
    (game, session, look, moods): (Res<Game>, Res<Session>, Option<Res<Look>>, Res<moods::Moods>),
    all: Query<(Entity, &Regular)>,
    mut people: Query<&mut rig::Person>,
    mut there: Local<Vec<(usize, u8, Entity)>>,
) {
    let Some(look) = look else { return };
    let t = table(&game, &session);
    let bot = |at: usize| t.and_then(|t| t.seats[at]).filter(|s| s.bot).map(|s| s.player);
    for (entity, it) in &all {
        if bot(it.seat) != Some(it.who) {
            commands.entity(entity).despawn();
        }
    }
    there.retain(|(seat, who, _)| bot(*seat) == Some(*who));
    for seat in 0..SEATS {
        let Some(who) = bot(seat).filter(|who| !there.iter().any(|(s, w, _)| (s, w) == (&seat, who))) else { continue };
        let (x, s) = POKER_STOOLS[seat];
        let place = Transform::from_xyz(x, 0.0, -s).with_rotation(Quat::from_rotation_y(facing_table((x, s), middle()).1));
        let spot = commands.spawn((Regular { seat, who }, place, Visibility::default())).id();
        let looks = Character::from_text(BOTS[usize::from(who) % BOTS.len()].1);
        let person = rig::spawn(&mut commands, &look.ink, &looks, spot, 0, None, None, true);
        there.push((seat, who, person));
    }
    for (seat, _, person) in &*there {
        if let Ok(mut person) = people.get_mut(*person) {
            let t = time.elapsed_secs() + *seat as f32 * 7.3;
            let chair = protocol::cards::CHAIRS + *seat;
            person.pose = moods::moved(&person.frame, t, 0.66, chair, moods.of(chair));
        }
    }
}

pub fn plugin(app: &mut App) {
    app.add_systems(Update, regulars.after(Draw));
}

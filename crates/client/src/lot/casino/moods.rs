//! What those who play cards do about it: they peek at what they were dealt, push their chips forward, lean back once they
//! are out of it, and are glad when they win. Nobody sends any of that. Each game sees it from what changes on the table.

use protocol::{cards::{self, CHAIRS, total}, poker::{self, Did, SEATS}};

use super::{table::{self, sitting}, *};
use crate::{net::Session, people::{gestures::{self, Gesture}, rig::{self, Frame, Joint, Pose}}, scene::Draw};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mood {
    /// Lifts the edge of their two cards.
    Peek,
    /// Chips go forward: some of them with one hand, or everything with both.
    Bet,
    AllIn,
    /// Out of this hand, until the next one.
    Out,
    Glad,
}
use Mood::*;

/// What there is to see of somebody at a table.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
struct Saw {
    /// Who sits there, and whether the computer plays them.
    who: (bool, u8),
    round: u32,
    /// At poker, where cards lie face down.
    hides: bool,
    plays: bool,
    put: u32,
    all: bool,
    out: bool,
    won: bool,
}

impl Saw {
    fn at_cards(t: &cards::Table, chair: usize) -> Option<Self> {
        let it = t.chairs[chair].as_ref()?;
        let out = !it.hands.is_empty() && it.hands.iter().all(|h| total(&h.cards).0 > 21);
        let put = if it.hands.is_empty() { it.bet } else { it.stake() };
        Some(Self { who: (false, it.player), round: t.round, put: put.into(), out, won: t.stage == cards::Stage::Paid && it.paid > 0, ..default() })
    }

    fn at_poker(t: &poker::Table, seat: usize) -> Option<Self> {
        let it = t.seats[seat].as_ref()?;
        let won = t.stage == poker::Stage::Over && it.paid > 0;
        Some(Self { who: (it.bot, it.player), round: t.round, hides: true, plays: it.plays, put: it.put, all: it.did == Did::AllIn, out: it.did == Did::Fold, won })
    }

    /// What they do about what has just changed.
    fn news(&self, was: &Self) -> Option<Mood> {
        let fresh = self.round != was.round;
        let before = if fresh { Self::default() } else { *was };
        match () {
            _ if self.won && !before.won => Some(Glad),
            _ if self.out && !before.out => Some(Out),
            _ if fresh && self.hides => self.plays.then_some(Peek),
            _ if self.put > before.put => Some(if self.all { AllIn } else { Bet }),
            _ => None,
        }
    }
}

/// The same for all stools of both tables, those of poker after the others: what was seen last, what they do, and for how
/// many seconds.
#[derive(Resource, Default)]
pub struct Moods([(Option<Saw>, Option<(Mood, f32)>); CHAIRS + SEATS]);

/// The cards have to get there first, and nobody looks at exactly the same time.
const DEALT: f32 = 1.1;
const LOOKS: f32 = 2.2;

impl Moods {
    pub fn of(&self, chair: usize) -> Option<(Mood, f32)> {
        self.0.get(chair)?.1
    }

    /// How far the cards on a seat at poker are lifted, 0..1.
    pub fn lifts(&self, seat: usize) -> f32 {
        self.of(CHAIRS + seat).filter(|m| m.0 == Peek).map_or(0.0, |(_, t)| over(t, 0.35, LOOKS - 0.35, 0.25))
    }

    fn sees(&mut self, chair: usize, now: Option<Saw>, dt: f32) {
        let (saw, mood) = &mut self.0[chair];
        let same = saw.zip(now).filter(|(a, b)| a.who == b.who);
        // Whoever has just come in or sat down has missed what was before.
        let news = same.and_then(|(was, now)| now.news(&was));
        let ends = same.is_none() || same.is_some_and(|(was, now)| was.round != now.round);
        if let Some(it) = news {
            *mood = Some((it, if it == Peek { -DEALT - (chair % 4) as f32 * 0.17 } else { 0.0 }));
        } else if ends {
            *mood = now.filter(|n| n.out).map(|_| (Out, 9.0));
        } else if let Some((it, t)) = mood {
            *t += dt;
            let length = match it { Peek => LOOKS, Bet => 1.0, AllIn => 1.6, Out => f32::MAX, Glad => 3.6 };
            if *t > length {
                *mood = None;
            }
        }
        *saw = now;
    }
}

/// From 0 to 1 within `takes` seconds from `from` on, and back to 0 after `to`.
fn over(t: f32, from: f32, to: f32, takes: f32) -> f32 {
    let s = ((t - from) / takes).min(1.0 - (t - to) / takes).clamp(0.0, 1.0);
    s * s * (3.0 - 2.0 * s)
}

/// On a stool with that on their mind.
pub fn moved(frame: &Frame, clock: f32, stool: f32, chair: usize, mood: Option<(Mood, f32)>) -> Pose {
    let base = sitting(frame, clock, stool);
    let Some((mood, t)) = mood else { return base };
    let mut pose = base;
    let x = Quat::from_rotation_x;
    // A little over the cloth.
    let on = holdem::CLOTH + 0.055;
    let share = match mood {
        Peek => {
            pose.turn(Joint::Torso, x(-0.46)).turn(Joint::Head, x(-0.30));
            for side in [-1.0, 1.0] {
                pose.reach(frame, side, v(side * 0.10, on + 0.02, -0.88));
                gestures::aim(&mut pose, frame, side, v(-side * 0.35, -0.10, -1.0), v(-side * 0.6, 0.8, 0.0));
            }
            over(t, 0.0, LOOKS - 0.4, 0.4)
        }
        Bet | AllIn => {
            let (goes, both) = (over(t, 0.10, 9.0, 0.35), mood == AllIn);
            pose.turn(Joint::Torso, x(-0.16 - if both { 0.30 } else { 0.12 } * goes)).turn(Joint::Head, x(-0.10));
            // With the hand on whose side the chips are.
            for side in [-1.0f32, 1.0].into_iter().filter(|side| both || *side == if chair % 2 == 0 { 1.0 } else { -1.0 }) {
                pose.reach(frame, side, v(side * mix(0.24, 0.13, goes), on, mix(-0.55, -1.05, goes)));
                gestures::aim(&mut pose, frame, side, v(-side * 0.25, 0.25, -1.0), v(-side, 0.3, 0.0));
            }
            over(t, 0.0, if both { 1.15 } else { 0.62 }, if both { 0.35 } else { 0.25 })
        }
        Out => {
            // Back from the table, with the hands on their knees.
            pose.turn(Joint::Torso, x(0.17 + (clock * 1.5).sin() * 0.008));
            pose.turn(Joint::Head, x(-0.10) * Quat::from_rotation_y((clock * 0.28 + chair as f32).sin() * 0.38));
            for side in [-1.0, 1.0] {
                pose.reach(frame, side, v(side * 0.17, stool + 0.23, -0.27));
            }
            over(t, 0.1, f32::MAX, 0.7)
        }
        Glad => {
            // Everybody in their own way, once they have seen it.
            let t = t - 0.5;
            let show = match chair % 3 {
                0 => {
                    let beat = (t * 7.5).sin();
                    let mut up = Pose::default();
                    let shoulders = frame.thigh + frame.shin + rig::ANKLE + frame.torso;
                    up.turn(Joint::Torso, x(0.08 + beat * 0.03)).turn(Joint::Head, x(0.16));
                    for side in [-1.0, 1.0] {
                        up.reach(frame, side, v(side * (0.52 + beat * 0.05), shoulders + 0.42 + beat * 0.07, -0.14));
                    }
                    up
                }
                1 => gestures::stand(Gesture::Clap, frame, t.max(0.0)),
                _ => rig::fist_pump(t.max(0.0)),
            };
            pose = gestures::above(&base, &show);
            over(t, 0.0, 2.7, 0.3)
        }
    };
    base.blend(&pose, share)
}

fn watch(time: Res<Time>, (game, session): (Res<Game>, Res<Session>), mut moods: ResMut<Moods>) {
    let (t, p, dt) = (table::table(&game, &session), holdem::table(&game, &session), time.delta_secs());
    for chair in 0..CHAIRS + SEATS {
        let now = if chair < CHAIRS { t.and_then(|t| Saw::at_cards(t, chair)) } else { p.and_then(|p| Saw::at_poker(p, chair - CHAIRS)) };
        moods.sees(chair, now, dt);
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Moods>().add_systems(Update, watch.before(Draw));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everybody_does_something_about_what_changes_once() {
        let mut t = holdem::sample(0, 9, false);
        let mut moods = Moods::default();
        let mut sees = |t: &poker::Table| {
            (0..SEATS).for_each(|at| moods.sees(CHAIRS + at, Saw::at_poker(t, at), 0.1));
            std::array::from_fn::<_, SEATS, _>(|at| moods.of(CHAIRS + at).map(|m| m.0))
        };
        // Whoever comes in sees who is out of it, and nobody who pushes chips that have long been there.
        assert_eq!(sees(&t), [None, Some(Out), None, None]);
        let seat = t.seats[3].as_mut().unwrap();
        (seat.put, seat.bet, seat.stack, seat.did) = (650, 650, 0, Did::AllIn);
        assert_eq!(sees(&t), [None, Some(Out), None, Some(AllIn)]);
        // The chips go into the pot, which is no bet.
        t.seats[3].as_mut().unwrap().bet = 0;
        (0..20).for_each(|_| _ = sees(&t));
        assert_eq!(sees(&t), [None, Some(Out), None, None]);
        t.stage = poker::Stage::Over;
        t.seats[3].as_mut().unwrap().paid = 500;
        assert_eq!(sees(&t), [None, Some(Out), None, Some(Glad)]);
        // Then the next hand, for everybody but the one who has just sat down.
        t = poker::Table { round: 2, ..holdem::sample(0, 19, true) };
        t.seats[2].as_mut().unwrap().player = 3;
        assert_eq!(sees(&t), [Some(Peek), Some(Peek), None, Some(Peek)]);
    }
}

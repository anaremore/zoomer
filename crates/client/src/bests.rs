//! The player's own best rounds, for good: they are in the settings file.
//!
//! One for each course, golf and race apart, and each amount of traffic. Other rules make other
//! results, so a best is only ever compared with rounds of its own version of them. Only what
//! is played alone counts, from the start to the end, and by the player: see `advance`.

use sim::{BIKE_RULES, Mode, STROKE_SECONDS, TICK_RATE, World};

/// What rounds have to have in common to be compared.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Kind {
    rules: u16,
    road: u8,
    race: bool,
    density: u8,
}

impl Kind {
    pub fn of(w: &World, density: usize) -> Self {
        // Motorcycles have rules of their own, and so bests of their own.
        Self { rules: sim::rules_of(w.own_kind()), road: w.road.index(), race: w.mode == Mode::Race, density: density as u8 }
    }
}

/// The result as the leaderboards count it: in steps, with the strokes in golf. Lower is better.
pub fn ticks(w: &World) -> u32 {
    w.played.saturating_add(w.net_strokes().saturating_mul(STROKE_SECONDS as u32 * TICK_RATE))
}

pub fn seconds(ticks: u32) -> f32 {
    ticks as f32 / TICK_RATE as f32
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bests(Vec<(Kind, u32)>);

impl Bests {
    /// More than there are, also with those of older rules.
    const MOST: usize = 500;

    pub fn get(&self, kind: Kind) -> Option<u32> {
        self.0.iter().find(|b| b.0 == kind).map(|b| b.1)
    }

    /// The best by the rules before these, if there was one.
    pub fn older(&self, kind: Kind) -> Option<u32> {
        // Until version 15 nobody wrote down whether it was with a motorcycle.
        let bike = |k: Kind| k.rules == BIKE_RULES;
        let then = self.0.iter().filter(|b| b.0.rules < kind.rules && !bike(kind) && !bike(b.0) && Kind { rules: kind.rules, ..b.0 } == kind);
        then.max_by_key(|b| b.0.rules).map(|b| b.1)
    }

    /// Keeps the better one.
    pub fn note(&mut self, kind: Kind, ticks: u32) {
        match self.0.iter_mut().find(|b| b.0 == kind) {
            Some(old) => old.1 = old.1.min(ticks),
            None => self.0.push((kind, ticks)),
        }
    }

    /// For the settings file: "rules-course-mode-traffic=steps".
    pub fn to_text(&self) -> String {
        let one = |(k, ticks): &(Kind, u32)| {
            format!("{}-{}-{}-{}={ticks}", k.rules, k.road, if k.race { "race" } else { "golf" }, k.density)
        };
        self.0.iter().map(one).collect::<Vec<_>>().join(" ")
    }

    /// Whatever is damaged only loses itself.
    pub fn from_text(text: &str) -> Self {
        let read = |one: &str| {
            let (kind, ticks) = one.split_once('=')?;
            let mut parts = kind.split('-');
            let kind = Kind {
                rules: parts.next()?.parse().ok()?,
                road: parts.next()?.parse().ok()?,
                race: match parts.next()? {
                    "race" => true,
                    "golf" => false,
                    _ => return None,
                },
                density: parts.next()?.parse().ok()?,
            };
            let ticks = ticks.parse().ok().filter(|t| *t > 0)?;
            parts.next().is_none().then_some((kind, ticks))
        };
        let mut it = Self::default();
        text.split_whitespace().take(Self::MOST).filter_map(read).for_each(|(kind, ticks)| it.note(kind, ticks));
        it
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::{RULES, Road};

    #[test]
    fn bests_never_mix_and_are_never_lost() {
        let kinds: Vec<Kind> = Road::ALL
            .into_iter()
            .flat_map(|road| [Mode::Golf, Mode::Race].map(|mode| World::with_mode(1, 50.0, mode).with_road(road)))
            .flat_map(|w| [0, 1, 2, 3].map(|density| Kind::of(&w, density)))
            .collect();
        let mut bests = Bests::default();
        for (i, kind) in kinds.iter().enumerate() {
            assert_eq!(bests.get(*kind), None, "{kind:?} is another one's");
            bests.note(*kind, 20_000 + i as u32);
            bests.note(*kind, 90_000);
        }
        let read = Bests::from_text(&bests.to_text());
        assert_eq!(read, bests);
        for (i, kind) in kinds.iter().enumerate() {
            assert_eq!(read.get(*kind), Some(20_000 + i as u32));
            let next = Kind { rules: RULES + 2, ..*kind };
            assert_eq!((read.get(next), read.older(next), read.older(*kind)), (None, Some(20_000 + i as u32), None), "other rules");
        }
        // Damage only loses itself.
        let odd = Bests::from_text("1-2-race-3=500 1-2-race=4 x 1-2-walk-3=9 1-2-golf-3=-4 1-2-golf-3=0 1-2-golf-3-4=7 =");
        assert_eq!(odd.to_text(), "1-2-race-3=500");
    }
}

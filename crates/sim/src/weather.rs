//! The weather of a round: the same for everyone, and the same from start to end.
//!
//! Another kind goes at the end of both lists here, and gets its numbers in `grip`. How it
//! looks and sounds is up to the game: see `courses::CourseLook::under` there.

use crate::CarSpec;

/// What it is like out there.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Weather {
    #[default]
    Clear,
    Rain,
    /// Only as a silly rule of Party Night, so it is in none of the lists.
    Ice,
}

/// What was asked for in the menus.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Forecast {
    #[default]
    Clear,
    Rain,
    /// Decided by the seed of the round.
    Surprise,
}

impl Weather {
    pub const ALL: [Self; 2] = [Self::Clear, Self::Rain];

    pub fn index(self) -> u8 {
        self as u8
    }

    /// Share of the grip of a dry road.
    pub fn grip(self) -> f32 {
        [1.0, 0.87, 0.62][self as usize]
    }

    /// How a car is in this weather. The steering help and the bot go by it too.
    pub(crate) fn on(self, spec: CarSpec) -> CarSpec {
        CarSpec { grip: spec.grip * self.grip(), ..spec }
    }
}

impl Forecast {
    pub const ALL: [Self; 3] = [Self::Clear, Self::Rain, Self::Surprise];

    pub fn index(self) -> u8 {
        self as u8
    }

    /// The usual for anything unknown.
    pub fn from_index(index: u8) -> Self {
        Self::ALL.get(index as usize).copied().unwrap_or_default()
    }

    pub fn name(self) -> &'static str {
        ["Clear", "Rain", "Surprise me"][self as usize]
    }

    /// What a round with this seed gets. All kinds are as likely.
    pub fn decide(self, seed: u64) -> Weather {
        match self {
            Self::Clear => Weather::Clear,
            Self::Rain => Weather::Rain,
            Self::Surprise => {
                // Seeds are small numbers, often one after the other, so stir them well.
                let z = (seed ^ (seed >> 30)).wrapping_add(0x9e37_79b9_7f4a_7c15).wrapping_mul(0xbf58_476d_1ce4_e5b9);
                let z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
                Weather::ALL[((z >> 40) % Weather::ALL.len() as u64) as usize]
            }
        }
    }
}

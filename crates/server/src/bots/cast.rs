//! Who the bots are. Each has a name, a car and clothes of its own, and habits.

use protocol::{Dyes, Look, Tune};
use sim::CarKind;

pub struct Actor {
    pub name: &'static str,
    pub car: CarKind,
    /// The game's own bytes for a driver and a license plate. The server doesn't
    /// understand them, it only passes them on.
    look: [u8; 49],
    /// From the shop: what goes off at the hole, who is on the roof, and on the dashboard.
    /// Counted from 1 in the game's order. They are the last bytes of its `Wear`.
    wear: [u8; 3],
    /// How often it says something and honks, 0..1.
    pub chatty: f32,
    pub noisy: f32,
}

impl Actor {
    pub fn look(&self) -> Look {
        Look([&self.look[..], &[0; 9], &self.wear].concat(), Dyes::default(), Tune::default())
    }
}

pub const CAST: [Actor; 9] = [
    // Plate: OTTO 1
    Actor {
        name: "Otto Pilot",
        car: CarKind::Coupe,
        look: [
            2, 4, 1, 0, 0, 0, 1, 0, 0, 18, 0, 1, 18, 0, 0, 0, 0, 2, 15, 2,
            6, 0, 5, 4, 5, 0, 3, 15, 16, 2, 11, 0, 1, 0, 0, 1, 0, 0, 1, 4, 0,
            79, 84, 84, 79, 32, 49, 0, 0,
        ],
        wear: [0, 0, 0],
        chatty: 0.6,
        noisy: 0.5,
    },
    // Plate: DTOUR
    Actor {
        name: "Dee Tour",
        car: CarKind::Muscle,
        look: [
            2, 3, 0, 0, 0, 1, 2, 0, 4, 4, 0, 0, 0, 0, 0, 0, 0, 5, 3, 6,
            1, 6, 9, 2, 11, 0, 2, 9, 0, 0, 0, 0, 0, 0, 0, 3, 0, 0, 5, 3, 0,
            68, 84, 79, 85, 82, 0, 0, 0,
        ],
        wear: [0, 0, 0],
        chatty: 0.9,
        noisy: 0.8,
    },
    // Plate: NO WAY
    Actor {
        name: "Barry Cade",
        car: CarKind::Pickup,
        look: [
            2, 2, 2, 0, 0, 0, 3, 0, 1, 15, 0, 3, 12, 0, 9, 3, 0, 0, 0, 0,
            4, 3, 5, 0, 18, 15, 3, 11, 15, 3, 2, 0, 2, 0, 0, 4, 0, 0, 0, 1, 0,
            78, 79, 32, 87, 65, 89, 0, 0,
        ],
        wear: [0, 2, 0],
        chatty: 0.4,
        noisy: 0.9,
    },
    // Plate: LUCKY 7
    Actor {
        name: "Miss Fortune",
        car: CarKind::Coupe,
        look: [
            2, 3, 1, 0, 0, 0, 5, 0, 3, 15, 0, 0, 0, 0, 7, 15, 13, 3, 20, 0,
            2, 13, 0, 3, 13, 14, 0, 0, 13, 0, 0, 0, 3, 0, 0, 6, 0, 0, 5, 2, 0,
            76, 85, 67, 75, 89, 32, 55, 0,
        ],
        wear: [1, 0, 1],
        chatty: 0.8,
        noisy: 0.3,
    },
    // Plate: CRUNCH
    Actor {
        name: "Cole Slaw",
        car: CarKind::IceCream,
        look: [
            2, 1, 3, 0, 0, 2, 0, 0, 5, 19, 0, 2, 19, 0, 5, 0, 9, 0, 0, 0,
            5, 0, 9, 0, 0, 8, 5, 0, 14, 0, 0, 0, 4, 0, 0, 2, 0, 0, 4, 1, 0,
            67, 82, 85, 78, 67, 72, 0, 0,
        ],
        wear: [0, 1, 0],
        chatty: 0.5,
        noisy: 0.6,
    },
    // Plate: CREAK
    Actor {
        name: "Rusty Gates",
        car: CarKind::Pickup,
        look: [
            2, 0, 4, 0, 0, 3, 4, 0, 2, 17, 0, 4, 17, 0, 6, 10, 12, 0, 0, 0,
            3, 4, 2, 1, 11, 0, 0, 12, 0, 1, 0, 0, 3, 0, 0, 5, 0, 0, 2, 5, 0,
            67, 82, 69, 65, 75, 0, 0, 0,
        ],
        wear: [0, 0, 0],
        chatty: 0.3,
        noisy: 0.4,
    },
    // Plate: PASTA
    Actor {
        name: "Al Dente",
        car: CarKind::Muscle,
        look: [
            2, 4, 0, 0, 0, 0, 2, 0, 0, 20, 0, 2, 20, 0, 2, 2, 4, 0, 0, 0,
            0, 8, 0, 0, 0, 4, 1, 12, 0, 0, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0,
            80, 65, 83, 84, 65, 0, 0, 0,
        ],
        wear: [0, 0, 0],
        chatty: 0.7,
        noisy: 1.0,
    },
    // Plate: PAR TEE
    Actor {
        name: "Polly Putter",
        car: CarKind::GolfCart,
        look: [
            2, 5, 4, 0, 0, 1, 6, 0, 3, 12, 0, 0, 0, 0, 8, 1, 2, 1, 3, 1,
            7, 14, 0, 3, 2, 1, 4, 2, 15, 0, 0, 0, 4, 0, 0, 6, 0, 0, 1, 4, 0,
            80, 65, 82, 32, 84, 69, 69, 0,
        ],
        wear: [2, 0, 4],
        chatty: 0.8,
        noisy: 0.2,
    },
    // Plate: MO PED
    Actor {
        name: "Mo Ped",
        car: CarKind::Scooter,
        look: [
            2, 2, 1, 0, 0, 0, 4, 0, 3, 8, 0, 1, 8, 0, 1, 7, 6, 2, 9, 3,
            2, 9, 4, 1, 8, 6, 2, 10, 3, 1, 4, 0, 1, 0, 0, 1, 0, 0, 3, 3, 0,
            77, 79, 32, 80, 69, 68, 0, 0,
        ],
        wear: [0, 3, 2],
        chatty: 0.7,
        noisy: 0.9,
    },
];

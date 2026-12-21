//! Player settings and match options. Shared by the menus, audio, input and
//! networking, so change the shape of these types with care.

use bevy::prelude::*;

use crate::Effects;

/// Which screen is up. The world keeps rendering behind the menus.
#[derive(States, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Screen {
    MainMenu,
    /// Options for a solo round.
    Setup,
    /// Multiplayer: create or join a room, then wait for players.
    Lobby,
    Settings,
    #[default]
    Playing,
}

/// How speeds and distances are written. The game itself always works in meters.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Units {
    /// Miles per hour and yards.
    #[default]
    Standard,
    Metric,
}

impl Units {
    /// From meters per second.
    pub fn speed(self, speed: f32) -> String {
        match self {
            Units::Standard => format!("{:.0} mph", speed * 2.236_94),
            Units::Metric => format!("{:.0} km/h", speed * 3.6),
        }
    }

    /// From meters.
    pub fn distance(self, meters: f32) -> String {
        match self {
            Units::Standard => format!("{:.0} yd", meters * 1.093_61),
            Units::Metric => format!("{meters:.0} m"),
        }
    }
}

#[derive(Resource, Clone, PartialEq)]
pub struct Settings {
    pub player_name: String,
    pub car: sim::CarKind,
    /// 0..1 each. `master` multiplies the others.
    pub master: f32,
    pub music: f32,
    pub engine: f32,
    pub sfx: f32,
    pub effects: Effects,
    /// Added to the camera's field of view, in degrees.
    pub fov_offset: f32,
    pub units: Units,
    pub fullscreen: bool,
    pub vsync: bool,
    /// Fraction of full motor strength. The wheel crate still enforces its limit.
    pub wheel_strength: f32,
    /// How far the real wheel turns for full steering, in degrees.
    pub wheel_range: f32,
    pub swap_pedals: bool,
    /// Address of the multiplayer server, e.g. `ws://127.0.0.1:8080/play`.
    pub server: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            player_name: "Player".into(),
            car: sim::CarKind::Coupe,
            master: 0.8,
            music: 0.6,
            engine: 0.7,
            sfx: 0.9,
            effects: Effects::Full,
            fov_offset: 0.0,
            units: Units::Standard,
            fullscreen: false,
            vsync: true,
            wheel_strength: 0.25,
            wheel_range: 110.0,
            swap_pedals: false,
            server: "ws://127.0.0.1:8080/play".into(),
        }
    }
}

/// Everything needed to build the same course on every machine.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MatchSetup {
    pub mode: sim::Mode,
    pub seed: u64,
    /// Index into `SPACINGS`.
    pub density: usize,
}

impl Default for MatchSetup {
    fn default() -> Self {
        Self { mode: sim::Mode::Golf, seed: 1, density: 1 }
    }
}

#[cfg(test)]
mod unit_tests {
    use super::*;

    #[test]
    fn speeds_and_distances_convert() {
        assert_eq!(Settings::default().units, Units::Standard);
        assert_eq!(Units::Standard.speed(44.704), "100 mph");
        assert_eq!(Units::Metric.speed(50.0), "180 km/h");
        assert_eq!(Units::Standard.distance(91.44), "100 yd");
        assert_eq!(Units::Metric.distance(100.0), "100 m");
    }
}

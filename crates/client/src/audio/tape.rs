//! What the game sounded like, written down for clips and mixed again from that. Nothing is
//! recorded: what people say comes to the speakers another way and can't get in here.

use bevy::prelude::*;

use super::{
    mixer::{Command, Mixer, State, Volumes},
    shots::Shot,
};
use crate::settings::Settings;

pub const RATE: u32 = 48_000;

/// Since somebody last took it out.
#[derive(Resource, Default)]
pub struct Tape {
    state: Option<State>,
    shots: Vec<Shot>,
}

#[derive(Clone, Copy)]
pub struct Note(Command);

impl Tape {
    /// The world alone, as loud as it usually is, whatever this player has turned down.
    pub(super) fn hear(&mut self, state: &State) {
        let usual = Settings::default();
        let volumes = Volumes { master: usual.master, music: 0.0, engine: usual.engine, sfx: usual.sfx, voice: 0.0 };
        self.state = Some(State { speakers: default(), volumes, world: true, sea: true, tried: 0, muffled: false, ..*state });
    }

    pub(super) fn strike(&mut self, shot: Shot) {
        // Nobody takes it out while there is nothing to film.
        if !shot.ui && self.shots.len() < 64 {
            self.shots.push(shot);
        }
    }

    pub fn take(&mut self) -> impl Iterator<Item = Note> {
        let state = self.state.take().map(Command::State);
        state.into_iter().chain(self.shots.drain(..).map(Command::Shot)).map(Note)
    }
}

/// Plays a tape faster than anybody could listen.
pub struct Desk(Mixer);

impl Desk {
    pub fn new() -> Self {
        Self(Mixer::new(RATE as f32))
    }

    pub fn play(&mut self, note: &Note) {
        self.0.apply(&note.0);
    }

    pub fn tick(&mut self) -> [f32; 2] {
        self.0.tick(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::voices::Speaker;

    #[test]
    fn nobody_can_be_heard_talking_in_a_clip() {
        let mut state = State { volumes: Volumes { voice: 1.0, music: 1.0, ..default() }, ..default() };
        state.speakers[0] = Some(Speaker { id: 1, gain: 1.0, place: None });
        let mut tape = Tape::default();
        tape.hear(&state);
        let notes: Vec<Note> = tape.take().collect();
        let [Note(Command::State(kept))] = notes[..] else { panic!("{}", notes.len()) };
        assert!(kept.speakers.iter().all(Option::is_none));
        assert_eq!((kept.volumes.voice, kept.volumes.music), (0.0, 0.0));
    }
}

//! Golf balls from the roof: everybody is told of the last one of each player. See `protocol::tees`.

use protocol::tees::{Drive, MATS, REST, Shot};

use super::*;

#[derive(Default)]
pub(super) struct Range {
    pub shots: Vec<Shot>,
    /// When each of them may hit the next one.
    ready: Vec<(u8, u32)>,
}

impl Range {
    fn hit(&mut self, player: u8, drive: Drive, now: u32) -> bool {
        if drive.mat >= MATS || self.ready.iter().any(|r| r.0 == player && r.1 > now) {
            return false;
        }
        self.ready.retain(|r| r.0 != player);
        self.ready.push((player, now + REST));
        match self.shots.iter_mut().find(|s| s.player == player) {
            Some(shot) => (shot.count, shot.drive) = (shot.count.wrapping_add(1), drive),
            None => self.shots.push(Shot { player, count: 1, drive }),
        }
        true
    }
}

impl Party {
    pub(super) fn tee_off(&mut self, player: u8, drive: Drive) -> Option<Notice> {
        let (Some(now), true) = (self.step_now(), self.setup.road == sim::Road::Rooftop.index()) else { return Some(Notice::NotNow) };
        let plays = self.seats.iter().any(|s| s.id == player && s.playing && !s.gone);
        (!plays || !self.range.hit(player, drive, now)).then_some(Notice::NotNow)
    }

    /// Forgets those who have left, and everybody once it is over.
    pub(super) fn keep_range(&mut self) {
        if self.step_now().is_none() {
            self.range = Range::default();
        }
        let seats = &self.seats;
        let here = |id: u8| seats.iter().any(|s| s.id == id && s.playing && !s.gone);
        self.range.shots.retain(|s| here(s.player));
        self.range.ready.retain(|r| here(r.0));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ball_a_second_and_only_from_a_mat() {
        let mut range = Range::default();
        let drive = Drive { mat: 1, aim: -20, power: 200 };
        assert!(range.hit(3, drive, 10) && !range.hit(3, drive, 11) && range.hit(4, drive, 11));
        assert!(range.hit(3, Drive { aim: 5, ..drive }, 10 + REST) && !range.hit(5, Drive { mat: MATS, ..drive }, 10));
        assert_eq!(range.shots, [Shot { player: 3, count: 2, drive: Drive { aim: 5, ..drive } }, Shot { player: 4, count: 1, drive }]);
    }
}

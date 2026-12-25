//! Tug of War. The ball rolls in the world of `Traffic`; this is about who may push it, and who hears of it.

use super::*;

impl Party {
    /// A player says how hard they push, at the step of what they just said about their car.
    pub(super) fn heave(&mut self, id: u8, effort: &Effort) {
        let road = sim::Road::from_index(self.setup.road);
        let Some(seat) = self.seats.iter().find(|s| s.id == id && s.playing && !s.gone) else { return };
        let at = seat.last.tick;
        let flags = if let Body::Driving(car) = seat.last.body { car.flags } else { CRASHED };
        let drives = flags & CRASHED == 0 && seat.result.is_none();
        let car = seat.body(road, at).filter(|_| drives).map(|body| (seat.driving, body, flags & BOOSTING != 0));
        if let Some(traffic) = &mut self.traffic {
            traffic.heave(seat.slot, effort.at(at), car);
        }
    }

    /// Tells everybody where that got it.
    pub(super) fn tell_tug(&self) {
        if let Some(tug) = self.tug_so_far() {
            self.audience().for_each(|s| s.outbox.tug(tug));
        }
    }

    pub(super) fn tug_so_far(&self) -> Option<protocol::Tug> {
        self.traffic.as_ref()?.tug()
    }
}

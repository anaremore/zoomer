//! What a car holds on to the road with. Everybody picks for themselves, for each of their cars.
//!
//! The usual ones change nothing at all, not even in the last digit: all rounds from before there were any others were
//! driven on them, and only those count for the leaderboards. Another kind goes at the end of `ALL`, and gets its
//! numbers in `rubber`. Bikes always have the usual ones.
//!
//! How each kind drives, in numbers: `cargo run --release -p sim --example handling -- tires`.

use crate::{CarSpec, Ground, Weather};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Tires {
    /// Good everywhere, best nowhere.
    #[default]
    Street,
    /// The most grip there is, on dry asphalt and nowhere else.
    Slick,
    /// The back lets go early and gently, and keeps most of its grip in a slide.
    Drift,
    /// Hardly mind what they roll on.
    OffRoad,
}

/// What sets a kind apart from the usual one.
struct Rubber {
    /// Share of the car's grip in each weather, in the order of `Weather`.
    grip: [f32; 3],
    /// Share of that on each kind of ground, in the order of `Ground`.
    loose: [f32; 7],
    /// Grip of the back tires, compared to what the car has there otherwise.
    back: f32,
    /// How much of what the back tires lose in a slide they keep instead. Below 0 they lose more.
    keeps: f32,
    /// See `car::LETS_GO`.
    lets_go: f32,
    /// How much more the swing of a slide is slowed down: see `Help::calm`.
    calm: f32,
    /// How much loose ground slows them down, as a share of what it does to the usual ones.
    sinks: f32,
    /// What they take to roll on something hard, m/s^2.
    hums: f32,
}

impl Tires {
    pub const ALL: [Self; 4] = [Self::Street, Self::Slick, Self::Drift, Self::OffRoad];

    pub fn index(self) -> u8 {
        self as u8
    }

    /// The usual ones for anything unknown.
    pub fn from_index(index: u8) -> Self {
        Self::ALL.get(usize::from(index)).copied().unwrap_or_default()
    }

    pub fn name(self) -> &'static str {
        ["Street", "Slick", "Drift", "Off-road"][self as usize]
    }

    /// Nothing for the usual ones, so that nobody works anything out for them.
    fn rubber(self) -> Option<Rubber> {
        Some(match self {
            Self::Street => return None,
            Self::Slick => Rubber { grip: [1.12, 0.66, 0.50], loose: [1.0, 0.82, 0.62, 0.56, 0.42, 0.62, 0.49], back: 1.0, keeps: -0.15, lets_go: 1.5, calm: 1.0, sinks: 1.25, hums: 0.0 },
            Self::Drift => Rubber { grip: [0.95, 0.76, 0.56], loose: [1.0, 0.90, 0.76, 0.72, 0.60, 0.76, 0.65], back: 0.86, keeps: 0.45, lets_go: 3.5, calm: 1.6, sinks: 1.1, hums: 0.0 },
            Self::OffRoad => Rubber { grip: [0.91, 0.91, 0.72], loose: [1.0, 0.98, 0.97, 0.97, 0.92, 1.0, 0.95], back: 1.0, keeps: 0.2, lets_go: 2.5, calm: 1.0, sinks: 0.45, hums: 0.12 },
        })
    }

    /// How a car is on these in this weather, on asphalt. `Weather::on` for the usual ones.
    pub fn on(self, weather: Weather, spec: CarSpec) -> CarSpec {
        let Some(r) = self.rubber() else { return weather.on(spec) };
        CarSpec {
            grip: spec.grip * r.grip[weather as usize],
            balance: spec.balance * r.back,
            hold: spec.hold + (1.0 - spec.hold) * r.keeps,
            ..spec
        }
    }

    /// `Ground::grip` with these.
    pub fn grip_on(self, ground: Ground) -> f32 {
        self.rubber().map_or(ground.grip(), |r| r.loose[ground as usize])
    }

    /// `Ground::drag` with these.
    pub fn drag_on(self, ground: Ground, speed: f32) -> f32 {
        let drag = ground.drag(speed);
        self.rubber().map_or(drag, |r| drag * r.sinks + if ground == Ground::Road { r.hums } else { 0.0 })
    }

    pub(crate) fn lets_go(self, usual: f32) -> f32 {
        self.rubber().map_or(usual, |r| r.lets_go)
    }

    pub(crate) fn calm(self, usual: f32) -> f32 {
        self.rubber().map_or(usual, |r| usual * r.calm)
    }

    /// More than anybody has with the usual ones: a share of 1 or above.
    pub(crate) fn most_grip(self) -> f32 {
        self.rubber().map_or(1.0, |r| r.grip.into_iter().fold(1.0, f32::max))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{record::tests::{Dice, setup}, *};

    /// What the page about tuning promises, in what a car can do.
    #[test]
    fn each_kind_is_best_at_what_it_is_for() {
        let grip = |weather, ground| Tires::ALL.map(|t| t.on(weather, CarKind::Coupe.spec()).grip * t.grip_on(ground));
        let [street, slick, drift, rough] = grip(Weather::Clear, Ground::Road);
        assert!(slick > street && street > drift && drift > rough);
        let [street, slick, drift, rough] = grip(Weather::Rain, Ground::Road);
        assert!(rough > street && street > drift && drift > slick);
        for ground in [Ground::Gravel, Ground::Sand] {
            let [street, slick, drift, rough] = grip(Weather::Clear, ground);
            assert!(rough > street && street > drift && drift > slick, "{ground:?}");
            let slows = Tires::ALL.map(|t| t.drag_on(ground, 30.0));
            assert!(slows[3] < slows[0] && slows[0] < slows[2] && slows[2] < slows[1], "{ground:?}");
        }
        for (i, tires) in Tires::ALL.into_iter().enumerate() {
            assert_eq!((usize::from(tires.index()), Tires::from_index(i as u8)), (i, tires));
        }
        assert_eq!(Tires::from_index(200), Tires::Street);
    }

    /// Nobody is stuck at the foot of a hill, whatever they picked and however wet it is.
    #[test]
    fn every_car_gets_up_every_hill_on_wet_slicks() {
        for road in Road::ALL {
            let steepest = (0..COURSE_LENGTH as i32 - 400).map(|s| s as f32).max_by(|a, b| road.climb(*a).total_cmp(&road.climb(*b))).unwrap();
            for car in CarKind::GARAGE.into_iter().filter(|c| !c.is_bike()) {
                for weather in [Weather::Rain, Weather::Ice] {
                    let mut w = World::with_mode(1, 100_000.0, Mode::Race).with_road(road).with_weather(weather).with_car(car).with_tires(Tires::Slick);
                    w.phase = Phase::Playing;
                    (w.car.s, w.car.x) = (steepest, 0.0);
                    for _ in 0..4 * TICK_RATE {
                        w.step(Input { throttle: 1.0, ..Input::default() }, &mut Vec::new());
                    }
                    assert!(w.car.speed > 6.0, "{road:?} {car:?} {weather:?} {}", w.car.speed);
                }
            }
        }
    }

    /// Anything at all with the pedals and the wheel, everywhere, and every number stays one.
    #[test]
    fn wild_driving_on_any_tires_breaks_nothing() {
        let roads = Road::ALL.into_iter().chain([Road::PuttPalace, Road::CutUp, Road::Downhill]);
        let all: Vec<_> = roads.flat_map(|r| Tires::ALL.into_iter().skip(1).map(move |t| (r, t))).collect();
        bot::in_parallel(&all, |&(road, tires)| {
            let car = CarKind::GARAGE[(road.index() * 3 + tires.index()) as usize % 7];
            let mut w = Setup { harm: Harm::Brutal, weather: Weather::Rain, tires, ..setup(road, Mode::Golf, 1, car, 9) }.world();
            let (mut dice, mut input) = (Dice(u64::from(road.index()) * 8 + u64::from(tires.index())), Input::default());
            while w.tick < GO_TICK + 40 * TICK_RATE && w.phase != Phase::Done {
                if w.tick % 60 == 0 {
                    input = Input { steer: dice.spread(), throttle: dice.spread().abs() * 1.5, brake: (dice.spread() - 0.6).max(0.0), handbrake: dice.spread() > 0.7, boost: dice.spread() > 0.3, ..Input::default() };
                }
                w.step(input, &mut Vec::new());
                let c = &w.car;
                assert!([c.x, c.s, c.speed, c.yaw, c.drift, c.spin, c.spun, c.align, c.pull.0, c.pull.1].iter().all(|v| v.is_finite()), "{road:?} {tires:?} {c:?}");
                assert_eq!(c.tires, tires);
            }
        });
    }

    /// Whoever takes a car from the road gets it as it is, and their own is as they left it.
    #[test]
    fn a_car_from_the_road_has_the_usual_ones() {
        let mut w = World::with_mode(1, 60.0, Mode::Race).with_car(CarKind::Coupe).with_tires(Tires::Slick);
        w.phase = Phase::Playing;
        let sits_in = |w: &mut World, vehicle: u32| {
            w.ride = vehicle;
            w.step(Input::default(), &mut Vec::new());
            w.car.tires
        };
        let own = w.own(0);
        assert_eq!(sits_in(&mut w, own), Tires::Slick);
        assert_eq!(sits_in(&mut w, 0), Tires::Street);
        assert_eq!(sits_in(&mut w, own + 1), Tires::Street, "a friend's");
        assert_eq!(sits_in(&mut w, own), Tires::Slick);
        w.car = Car::new(CarKind::Scooter);
        assert_eq!(sits_in(&mut w, own), Tires::Street, "nor does any bike");
    }
}

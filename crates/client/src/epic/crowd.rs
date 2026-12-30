//! Everybody whose car or ball can be seen, the player first, as what they wear needs it.
//! It is put together once in every frame, after all of them are where they belong.

use bevy::prelude::*;
use sim::{CarKind, Mode, Phase};

use crate::{
    Game,
    art::Rgb,
    garage,
    net::{Session, Status, view},
    rides,
    scene::{BallMesh, Look, PlayerCar},
    settings::Settings,
    shop::Wear,
    trim,
    tuning::Lows,
};

#[derive(Clone, Copy, Debug)]
pub struct One {
    /// The place in `Session::remotes`, or none for the player.
    pub other: Option<usize>,
    /// The place of their ball in `World::guests`.
    pub guest: Option<usize>,
    pub kind: CarKind,
    pub wear: Wear,
    /// Of their ball.
    pub color: Rgb,
    /// Of their car, or the plain color closest to it.
    pub paint: Rgb,
    pub car: Transform,
    /// Not on foot, and not away while it blinks.
    pub seen: bool,
    pub x: f32,
    pub s: f32,
    /// The vehicle they drive, and how much lower it is than others: see `tuning::Lows`.
    pub ride: u32,
    pub low: f32,
    pub speed: f32,
    pub drift: f32,
    pub wheelspin: f32,
    pub slides: bool,
    pub ball: Option<Vec3>,
    pub ball_speed: f32,
}

impl One {
    /// Where that is on the road under the car.
    pub fn on_road(&self, x: f32, z: f32) -> Vec3 {
        self.car * Vec3::new(x, self.low, z)
    }

    /// Which way its car moves, in m/s.
    pub fn moving(&self) -> Vec3 {
        // The nose is turned away from it in a slide.
        self.car.rotation * Quat::from_rotation_y(self.drift) * Vec3::NEG_Z * self.speed
    }

    /// Whose number this is among everybody: 0 is the player.
    pub fn number(&self) -> usize {
        self.other.map_or(0, |i| i + 1)
    }
}

#[derive(Resource, Default)]
pub struct Crowd(pub Vec<One>);

pub fn gather(
    game: Res<Game>,
    settings: Res<Settings>,
    session: Res<Session>,
    (look, lows): (Res<Look>, Res<Lows>),
    mut crowd: ResMut<Crowd>,
    car: Single<(&Transform, &Visibility), With<PlayerCar>>,
    ball: Single<&Transform, (With<BallMesh>, Without<PlayerCar>)>,
    cars: Query<(&view::Car, &Transform, &Visibility), (Without<PlayerCar>, Without<BallMesh>)>,
    balls: Query<(&view::Ball, &Transform, &Visibility), (Without<PlayerCar>, Without<BallMesh>, Without<view::Car>)>,
) {
    let w = &game.world;
    let all = &mut crowd.0;
    all.clear();
    let wear = settings.worn(w.own_kind()).wear;
    let golf = w.mode == Mode::Golf;
    all.push(One {
        other: None,
        guest: None,
        kind: w.car.kind,
        wear,
        color: look.ball,
        paint: trim::paint(wear, look.paint.unwrap_or(garage::paint(w.car.kind))),
        car: *car.0,
        seen: *car.1 != Visibility::Hidden,
        x: w.car.x,
        s: w.car.s,
        ride: w.ride,
        low: lows.of(w, w.ride),
        speed: w.car.speed,
        drift: w.car.drift,
        wheelspin: w.car.wheelspin,
        slides: w.car.is_drifting() && w.phase != Phase::Done && w.foot.is_none(),
        ball: (golf && ball.scale.x > 0.0).then_some(ball.translation),
        ball_speed: w.ball.vel.s.hypot(w.ball.vel.x),
    });
    if session.status != Status::Playing {
        return;
    }
    for (car, place, shown) in &cars {
        let Some(r) = session.remotes.get(car.0) else { continue };
        let Some(player) = session.room.iter().flat_map(|r| &r.players).find(|p| p.id == r.id) else { continue };
        let color = view::COLORS[(player.color as usize).min(view::COLORS.len() - 1)];
        let guest = w.guests.iter().position(|g| g.id == r.id);
        let ball = guest.and_then(|i| balls.iter().find(|b| b.0.0 == i)).filter(|b| golf && *b.2 != Visibility::Hidden);
        all.push(One {
            other: Some(car.0),
            guest,
            kind: r.kind,
            wear: player.wear,
            color,
            paint: trim::paint(player.wear, rides::paint_of(w, r.ride, r.kind).unwrap_or(color)),
            car: *place,
            seen: r.foot.is_none() && *shown != Visibility::Hidden,
            x: r.car.x,
            s: r.car.s,
            ride: r.ride,
            low: lows.of(w, r.ride),
            speed: r.car_speed,
            drift: r.drift,
            wheelspin: 0.0,
            // As `sim::Car::is_drifting`.
            slides: r.foot.is_none() && !r.crashed && r.car_speed > 8.0 && r.drift.abs() > 0.14,
            ball: ball.map(|b| b.1.translation),
            ball_speed: r.ball_speed,
        });
    }
}

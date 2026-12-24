//! Brake lights. Whoever is behind sees them, and so does the player on their own car. Only a look: whether they
//! are on goes to `ink.wesl` as a bit in the tag of the mesh, and every tail lamp on it gets brighter there.

use bevy::{mesh::MeshTag, prelude::*};

use crate::{
    Game,
    clips::Cast,
    net::{Session, view},
    scene::{Draw, PlayerCar},
};

/// The bit in the tag. Those below it are gold, see `epic::midas`.
pub const BIT: u32 = 128;
/// How hard a car has to slow down, m/s^2. The air and the engine alone do not get there.
const HARD: f32 = 5.0;
/// Seconds that they stay on at least, or they would flicker with every bump.
const STAYS: f32 = 0.14;

pub fn plugin(app: &mut App) {
    app.add_systems(Update, light.after(Draw).after(view::Remotes).in_set(Cast));
}

/// What is known of one of the others: their speed a moment ago, how fast that changes, and for how long the
/// lamps are still on.
#[derive(Default, Clone, Copy)]
struct Seen {
    speed: f32,
    slows: f32,
    left: f32,
}

type Bodies<'w, 's, 'a> = Query<'w, 's, (Entity, Option<&'a view::Car>, Option<&'a mut MeshTag>), Or<(With<PlayerCar>, With<view::Car>)>>;

fn light(mut commands: Commands, (time, game, session): (Res<Time<Virtual>>, Res<Game>, Res<Session>), mut bodies: Bodies, mut seen: Local<Vec<Seen>>) {
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    for (entity, other, tag) in &mut bodies {
        let i = other.map_or(0, |car| car.0 + 1);
        if seen.len() <= i {
            seen.resize(i + 1, Seen::default());
        }
        let it = &mut seen[i];
        let speed = match other {
            Some(car) => session.remotes.get(car.0).map_or(0.0, |r| r.car_speed),
            None => game.world.car.speed,
        };
        // Their speed comes in steps over the network.
        it.slows += ((it.speed - speed) / dt - it.slows) * (dt * 14.0).min(1.0);
        it.speed = speed;
        let slows = if other.is_none() { -game.world.car.pull.0 } else { it.slows };
        it.left = if slows > HARD && speed > 1.5 { STAYS } else { (it.left - dt).max(0.0) };
        let bit = if it.left > 0.0 { BIT } else { 0 };
        match tag {
            Some(mut tag) => {
                let new = MeshTag::new(tag.value & !BIT | bit);
                tag.set_if_neq(new);
            }
            None if bit > 0 => _ = commands.entity(entity).insert(MeshTag::new(bit)),
            None => {}
        }
    }
}

//! What tires leave behind: rubber on asphalt, ruts in gravel, tracks in snow and scratches on ice.
//!
//! Every wheel draws a ribbon, whose pieces share their corners, so there are no gaps and no dark spots
//! where two of them meet. All ribbons live in a few meshes that are filled in a circle, the oldest pieces
//! first, and thin out before their turn comes. The shader only makes the ground under them darker or
//! brighter, so they are in the same light and shadow as it: see `skids.wesl`.

use std::sync::OnceLock;

use bevy::{
    asset::{RenderAssetUsages, embedded_asset},
    camera::visibility::NoFrustumCulling,
    light::NotShadowCaster,
    mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology},
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::render_resource::{
        AsBindGroup, BlendComponent, BlendFactor, BlendOperation, BlendState, RenderPipelineDescriptor, SpecializedMeshPipelineError,
    },
    shader::ShaderRef,
};
use sim::{CarKind, Ground, Road, Weather, World, studio};

use crate::{
    film::Aside,
    Game, clips,
    epic::crowd::{self, Crowd, One},
    foot::{Figures, Step, Steps},
    garage,
    net::MAX_PLAYERS,
    palace,
    people::parts::SOLES,
    rain,
    scene::{self, Draw, OnRoad},
    track::{at, on_road},
};

/// Pieces in each mesh, and how many meshes there are. Only those with new pieces are sent to the graphics card.
const SHEET: usize = 384;
const SHEETS: usize = 8;
const PIECES: usize = SHEET * SHEETS;
/// Seconds after which a mark in the wet is gone, and the share of all pieces that never thins out: see `skids.wesl`.
const DRY: f32 = 3.3;
/// The same for prints of wet shoes on dry ground.
const DRY_PRINT: f32 = 14.0;
const FULL: f32 = 0.75;
/// Meters from one corner to the next. Closer where the ground is uneven.
const STEP: f32 = 0.7;
const FINE: f32 = 0.45;
/// Meters over which a mark comes and goes. Front tires that only scrub for a moment leave none.
const FADE: f32 = 2.2;
const SCRUB: f32 = 7.0;
/// How high marks lie over the ground: above all that is painted on it.
const OVER: f32 = scene::MARK;
/// The same on hills, whose ramps are drawn a little higher than they are.
const OVER_RAMP: f32 = 0.05;
/// Nobody slides further than this between two pictures.
const JUMP: f32 = 8.0;
/// How much bigger the piece for a footprint is than the shoe.
const PRINT: f32 = 1.35;
/// Others further off than this leave none.
const SIGHT: f32 = 220.0;

/// What a mark looks like. The numbers are those in `skids.wesl`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Skin {
    Rubber,
    /// The tire wipes the water away, for a moment.
    Wet,
    Ice,
    Gravel,
    Dirt,
    Sand,
    Snow,
    Grass,
    Felt,
    Boards,
    /// Dark varnish, where only pale scuffs show.
    Varnish,
    /// Dry ground that somebody with wet shoes stepped on.
    Damp,
}

impl Skin {
    /// How deep a tire sinks in that only rolls, 0..1.
    fn gives(self) -> f32 {
        match self {
            Skin::Sand | Skin::Snow => 0.45,
            Skin::Grass => 0.32,
            Skin::Dirt | Skin::Gravel => 0.28,
            _ => 0.0,
        }
    }

    /// Ruts push up edges, which need room beside the tire.
    fn is_loose(self) -> bool {
        matches!(self, Skin::Gravel | Skin::Dirt | Skin::Sand | Skin::Snow | Skin::Grass)
    }
}

/// What tires leave at a place on the course, if any, and whether it is hard enough that rolling tires leave none.
pub fn skin(w: &World, x: f32, s: f32) -> Option<(Skin, bool)> {
    let road = w.road;
    let ground = road.ground(x, s);
    let loose = |skin| Some((skin, false));
    match road {
        Road::PuttPalace => return palace::is_dry(w, x, s).then_some((Skin::Felt, true)),
        Road::QuarryDrop if sim::quarry::is_wet(x, s) => return None,
        Road::MovieStudio if studio::is_wet(x, s) => return None,
        _ => {}
    }
    let hard = match w.weather {
        Weather::Ice => Skin::Ice,
        Weather::Rain if !rain::is_covered(road, s) => Skin::Wet,
        _ => Skin::Rubber,
    };
    // Boards and stages get wet and icy too.
    let or = |dry: Skin| Some((if hard == Skin::Rubber { dry } else { hard }, true));
    match (road, ground) {
        (_, Ground::Sand) if road == Road::QuarryDrop => loose(Skin::Gravel),
        (_, Ground::Sand) => loose(Skin::Sand),
        (_, Ground::Snow) => loose(Skin::Snow),
        (_, Ground::Planks) => or(Skin::Boards),
        (Road::MovieStudio, _) => match studio::film(s) {
            1 => loose(Skin::Dirt),
            // Dust on the moon keeps every track.
            2 => loose(Skin::Sand),
            4 => loose(Skin::Snow),
            5 => or(Skin::Boards),
            6 if x.abs() > studio::FILM_LANE => or(Skin::Varnish),
            6 => or(Skin::Boards),
            _ => or(Skin::Rubber),
        },
        // The ramps are painted, and all else is stone that trucks have packed hard.
        (Road::QuarryDrop, Ground::Road) if sim::quarry::jump_at(s).is_some_and(|j| s > j.lip - j.ramp) => or(Skin::Rubber),
        (Road::QuarryDrop, Ground::Road) => Some((if hard == Skin::Rubber { Skin::Dirt } else { hard }, true)),
        (Road::Downhill, Ground::Gravel) => loose(Skin::Grass),
        (Road::Downhill, _) if road.floor(x, s) > 0.02 => or(Skin::Boards),
        // Their sides slow cars down like gravel, but they are paved.
        (Road::RoughSide | Road::MidnightSpiral | Road::CutUp | Road::CarMeet | Road::Casino | Road::DriveIn | Road::Rooftop, Ground::Gravel) => or(Skin::Rubber),
        // Concrete, and suitcases that are flat already.
        (Road::FinalApproach, Ground::Gravel) => or(Skin::Rubber),
        (_, Ground::Gravel) => loose(Skin::Gravel),
        _ => or(Skin::Rubber),
    }
}

/// Whether shoes get wet there. Snow melts on them.
pub fn wets(w: &World, x: f32, s: f32) -> bool {
    match w.road {
        Road::PuttPalace => return palace::in_water(w, x, s),
        Road::QuarryDrop if sim::quarry::is_wet(x, s) => return true,
        Road::MovieStudio if studio::is_wet(x, s) => return true,
        _ => {}
    }
    matches!(skin(w, x, s), Some((Skin::Wet | Skin::Snow, _))) || w.weather == Weather::Rain && !rain::is_covered(w.road, s)
}

/// How high the ground is drawn at a place in the world, and where along the road that is.
pub fn ground(road: Road, place: Vec3, s: f32) -> (f32, f32, f32) {
    if road == Road::PuttPalace {
        return (palace::drawn(place.x, -place.z), place.x, -place.z);
    }
    let (x, s) = on_road(road, place, s);
    let floor = road.floor(x, s);
    (at(road, x, floor, s).y, x, s)
}

fn is_uneven(road: Road) -> bool {
    road.hilly() || road == Road::PuttPalace
}

// -------------------------------------------------------------------- Ribbons

/// One place on a ribbon.
#[derive(Clone, Copy, Debug)]
struct Knot {
    /// In the world, on the ground.
    at: Vec3,
    s: f32,
    /// To the right of the way it goes.
    across: Vec3,
    half: f32,
    /// How much there is of it, 0..1, and how far sideways the tire slides.
    much: f32,
    askew: f32,
    /// Meters from where it began.
    along: f32,
    skin: Option<Skin>,
}

#[derive(Clone, Copy, Default)]
struct Wheel {
    last: Option<Knot>,
    /// The piece that still grows with the wheel.
    grows: Option<usize>,
}

#[derive(Clone, Copy, Default)]
struct Corner {
    place: [f32; 3],
    /// How much, how askew, and half the width.
    shape: [f32; 3],
    /// Across the mark, -1 to 1, and along it.
    on: [f32; 2],
    /// Which skin, and when it was made.
    kind: [f32; 2],
    /// Which way is across, the number of the piece, and which shoe it is of, if any.
    way: [f32; 4],
}

#[derive(Resource)]
struct Skids {
    corners: Vec<Corner>,
    /// How many pieces there ever were. The next one takes the place of the oldest.
    count: usize,
    changed: [bool; SHEETS],
    wheels: [[Wheel; 4]; MAX_PLAYERS],
    time: f32,
    /// When the last mark that dries is gone. The others don't age.
    dry: f32,
    /// What the shader was told last.
    told: Vec4,
    road: Road,
}

impl Default for Skids {
    fn default() -> Self {
        Self {
            corners: vec![Corner::default(); PIECES * 4],
            count: 0,
            changed: [false; SHEETS],
            wheels: default(),
            time: 0.0,
            dry: 0.0,
            told: default(),
            road: default(),
        }
    }
}

impl Skids {
    fn wipe(&mut self) {
        if self.count > 0 {
            self.corners.fill(Corner::default());
            // Those that have anything in them.
            self.changed = std::array::from_fn(|i| i * SHEET < self.count);
        }
        self.count = 0;
        self.dry = 0.0;
        self.wheels = default();
    }

    fn new_piece(&mut self) -> usize {
        self.count += 1;
        self.count - 1
    }

    /// Puts a piece between two knots. `back` is where the road was when the meshes were made: see `OnRoad`.
    fn put(&mut self, number: usize, w: &World, [a, b]: [Knot; 2], back: Vec3) {
        // Its place is long somebody else's.
        if number + PIECES < self.count {
            return;
        }
        let Some(skin) = a.skin else { return };
        if skin == Skin::Wet {
            self.dry = self.dry.max(w.time + DRY);
        }
        let uneven = is_uneven(w.road);
        let over = if w.road.hilly() { OVER_RAMP } else { OVER };
        let first = number % PIECES * 4;
        for (i, (knot, side)) in [(a, -1.0), (a, 1.0), (b, 1.0), (b, -1.0)].into_iter().enumerate() {
            let half = knot.half * if skin.is_loose() { 1.55 } else { 1.0 };
            let mut place = knot.at + knot.across * side * half;
            if uneven {
                place.y = ground(w.road, place, knot.s).0;
            }
            place.y += over;
            self.corners[first + i] = Corner {
                place: (place - back).to_array(),
                shape: [knot.much, knot.askew, half],
                on: [side, knot.along],
                kind: [skin as u8 as f32, w.time],
                way: [knot.across.x, knot.across.z, number as f32, 0.0],
            };
        }
        self.changed[number % PIECES / SHEET] = true;
    }

    /// Follows a wheel to where it is now.
    fn follow(&mut self, (who, which): (usize, usize), w: &World, now: Option<Knot>, (target, rise): (f32, f32), back: Vec3) {
        let mut wheel = self.wheels[who][which];
        let (Some(mut now), Some(last)) = (now, wheel.last) else {
            // Up in the air, or on the ground again.
            self.wheels[who][which] = Wheel { last: now.filter(|n| target > 0.02 && n.skin.is_some()).map(|n| Knot { much: 0.0, ..n }), grows: None };
            return;
        };
        let way = now.at - last.at;
        let far = way.length();
        if far > JUMP {
            self.wheels[who][which] = default();
            return;
        }
        if far < 0.05 {
            return;
        }
        now.across = way.cross(Vec3::Y).normalize_or(last.across);
        if last.along == 0.0 {
            // It had no direction yet.
            wheel.last = Some(Knot { across: now.across, ..last });
        }
        let last = wheel.last.unwrap_or(last);
        now.along = last.along + far;
        now.much = last.much + (target - last.much).clamp(-far / FADE, far / rise);
        let step = if is_uneven(w.road) { FINE } else { STEP };
        let changes = last.skin != now.skin;
        if far < step && !changes {
            // It only gets longer.
            if last.skin.is_some() {
                let number = *wheel.grows.get_or_insert_with(|| self.new_piece());
                self.put(number, w, [last, now], back);
            }
            self.wheels[who][which] = wheel;
            return;
        }
        let between = |t: f32| {
            let place = last.at.lerp(now.at, t);
            let (y, x, s) = ground(w.road, place, last.s + (now.s - last.s) * t);
            let mix = |a: f32, b: f32| a + (b - a) * t;
            Knot {
                at: if is_uneven(w.road) { place.with_y(y) } else { place },
                s,
                across: last.across.lerp(now.across, t).normalize_or(now.across),
                half: mix(last.half, now.half),
                much: mix(last.much, now.much),
                askew: mix(last.askew, now.askew),
                along: mix(last.along, now.along),
                skin: skin(w, x, s).map(|s| s.0),
            }
        };
        let parts = if changes || is_uneven(w.road) { (far / FINE).ceil().max(1.0) as usize } else { 1 };
        let mut from = last;
        for k in 1..=parts {
            let to = if k == parts { now } else { between(k as f32 / parts as f32) };
            let number = wheel.grows.take();
            if from.skin == to.skin {
                if from.skin.is_some() {
                    let number = number.unwrap_or_else(|| self.new_piece());
                    self.put(number, w, [from, to], back);
                }
            } else {
                // Right up to the edge between the two.
                let (mut a, mut b) = ((k - 1) as f32 / parts as f32, k as f32 / parts as f32);
                for _ in 0..6 {
                    let middle = (a + b) / 2.0;
                    if between(middle).skin == from.skin { a = middle } else { b = middle }
                }
                let edge = between((a + b) / 2.0);
                for (ends, number) in [([from, edge], number), ([Knot { skin: to.skin, ..edge }, to], None)] {
                    if ends[0].skin.is_some() {
                        let number = number.unwrap_or_else(|| self.new_piece());
                        self.put(number, w, ends, back);
                    }
                }
            }
            from = to;
        }
        // It ran out.
        let over = now.much < 0.02 && target < 0.02;
        self.wheels[who][which] = Wheel { last: (!over).then_some(now), grows: None };
    }

    /// The print of a shoe, if the ground there takes any.
    fn print(&mut self, w: &World, step: &Step, back: Vec3) {
        let (height, x, s) = ground(w.road, step.at, step.s);
        let (skin, much) = match skin(w, x, s) {
            Some((skin @ (Skin::Sand | Skin::Snow | Skin::Dirt | Skin::Gravel | Skin::Grass), false)) => (skin, 1.0),
            Some((Skin::Wet, _)) => (Skin::Wet, 1.0),
            Some((Skin::Rubber | Skin::Boards | Skin::Varnish | Skin::Felt | Skin::Dirt, _)) if step.wet > 0.0 => (Skin::Damp, step.wet),
            _ => return,
        };
        if skin == Skin::Wet || skin == Skin::Damp {
            self.dry = self.dry.max(w.time + if skin == Skin::Wet { DRY } else { DRY_PRINT });
        }
        let sole = &SOLES[step.shoe];
        let ahead = step.way.with_y(0.0).normalize_or(Vec3::NEG_Z);
        let across = ahead.cross(Vec3::Y);
        // With room for what is pushed up around it.
        let (half, long) = (sole.half * PRINT, (sole.heel - sole.toe) * PRINT);
        let number = self.new_piece();
        let first = number % PIECES * 4;
        let over = if w.road.hilly() { OVER_RAMP } else { OVER };
        for (i, (side, end)) in [(-1.0, 0.0), (1.0, 0.0), (1.0, 1.0), (-1.0, 1.0)].into_iter().enumerate() {
            let mut place = step.at.with_y(height) + across * side * half + ahead * (end - 0.5) * long;
            if is_uneven(w.road) {
                place.y = ground(w.road, place, s).0;
            }
            place.y += over;
            self.corners[first + i] = Corner {
                place: (place - back).to_array(),
                shape: [much, long, half],
                on: [side, end],
                kind: [skin as u8 as f32, w.time],
                // Left shoes are right ones in a mirror.
                way: [across.x, across.z, number as f32, (step.shoe as f32 + 1.0) * if step.right { 1.0 } else { -1.0 }],
            };
        }
        self.changed[number % PIECES / SHEET] = true;
    }

    fn sheet(&self, which: usize) -> Mesh {
        let corners = &self.corners[which * SHEET * 4..][..SHEET * 4];
        let indices = (0..SHEET as u32).flat_map(|i| [0, 1, 2, 0, 2, 3].map(|k| i * 4 + k)).collect();
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, corners.iter().map(|c| c.place).collect::<Vec<_>>())
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, corners.iter().map(|c| c.shape).collect::<Vec<_>>())
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, corners.iter().map(|c| c.on).collect::<Vec<_>>())
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, corners.iter().map(|c| c.kind).collect::<Vec<_>>())
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, corners.iter().map(|c| c.way).collect::<Vec<_>>())
            .with_inserted_indices(Indices::U32(indices))
    }
}

// -------------------------------------------------------------------- Tires

/// Where the tires of a car touch the ground, and half as wide as they are. Asked for in every frame.
fn tires(kind: CarKind) -> &'static [Vec3] {
    static ALL: [OnceLock<Vec<Vec3>>; 32] = [const { OnceLock::new() }; 32];
    ALL[kind as usize % ALL.len()].get_or_init(|| garage::treads(kind))
}

fn smooth(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How much the front and the back tires slide, 0..1.
fn slides(w: &World, one: &One) -> [f32; 2] {
    if one.speed.abs() < 0.6 {
        return [0.0; 2];
    }
    if one.other.is_some() {
        // Nobody tells how their tires are, but a car that goes sideways slides on all of them.
        let back = if one.slides { smooth(0.10, 0.26, one.drift.abs()) } else { 0.0 };
        return [0.0, back];
    }
    // At their limit the front tires only scrub a little.
    let scrubs = if one.speed.abs() > 7.0 { smooth(0.97, 1.0, w.car.grip_used) * 0.5 } else { 0.0 };
    [scrubs, smooth(0.2, 0.55, one.wheelspin)]
}

fn slide(
    game: Res<Game>,
    (crowd, steps): (Res<Crowd>, Res<Steps>),
    warming: Res<crate::warm::Warming>,
    (mut skids, mut aside): (ResMut<Skids>, Local<Aside<Skids>>),
    mut meshes: ResMut<Assets<Mesh>>,
    mut inks: ResMut<Assets<Streaks>>,
    mut sheets: Query<(&Sheet, &Mesh3d, &MeshMaterial3d<Streaks>, &Transform, &mut Visibility)>,
) {
    if aside.turn(game.film.clip(), &mut skids) {
        // What the engine has is from the other world.
        skids.changed = std::array::from_fn(|i| i * SHEET < skids.count);
        skids.told = Vec4::NAN;
    }
    if game.film.is_replay() {
        return;
    }
    let w = &game.world;
    if w.time < skids.time || w.road != skids.road {
        skids.wipe();
    }
    (skids.time, skids.road) = (w.time, w.road);
    // The endless road takes them along when it starts over.
    let back = sheets.iter().next().map_or(Vec3::ZERO, |s| s.3.translation);
    let mut here = [false; MAX_PLAYERS];
    for one in &crowd.0 {
        let who = one.number();
        if who >= MAX_PLAYERS || !one.seen || (one.s - w.car.s).abs() > SIGHT {
            continue;
        }
        here[who] = true;
        let slides = slides(w, one);
        let treads = tires(one.kind);
        let askew = one.drift.sin().abs();
        // The body is stiff and the ground is not flat, so one wheel or another is always a little off it.
        let down = is_uneven(w.road) && {
            let middle = one.car.translation;
            (middle.y - ground(w.road, middle, one.s).0).abs() < 0.12
        };
        let close = if one.kind.is_bike() { 0.10 } else if down { 0.5 } else { 0.2 };
        for (i, tread) in treads.iter().enumerate() {
            let front = i < treads.len() / 2;
            let wheel = one.car * Vec3::new(tread.x, 0.0, tread.z);
            let (y, x, s) = ground(w.road, wheel, one.s);
            // Also in the hole, and with the front wheel up.
            // On its side or roof a car slides on its paint.
            let touches = one.car.up().y > 0.5 && (wheel.y - y).abs() < close;
            let skin = skin(w, x, s);
            let rolls = skin.filter(|s| !s.1).map_or(0.0, |s| s.0.gives());
            // Rolling back tires go where the front ones went.
            let rolls = if front && one.drift.abs() < 0.10 { 0.0 } else { rolls };
            let much = slides[usize::from(!front)].max(rolls * f32::from(one.speed.abs() > 0.6));
            let now = touches.then(|| Knot {
                at: wheel.with_y(y),
                s,
                across: Vec3::X,
                // Askew, a tire is as wide as the patch that touches the ground is long.
                half: tread.y * (1.0 + 0.7 * askew),
                much,
                askew,
                along: 0.0,
                skin: skin.map(|s| s.0),
            });
            let rise = if front && much > rolls { SCRUB } else { FADE };
            skids.follow((who, i), w, now, (much, rise), back);
        }
    }
    for step in &steps.0 {
        if (step.s - w.car.s).abs() < SIGHT {
            skids.print(w, step, back);
        }
    }
    for (wheels, _) in skids.wheels.iter_mut().zip(here).filter(|(_, here)| !here) {
        *wheels = default();
    }
    // A changed material is dear for the engine. So its clock stops once the last wet mark is gone, and it only
    // counts, a few at a time, when the oldest pieces begin to thin out.
    let count = if (skids.count as f32) < PIECES as f32 * FULL { 0 } else { skids.count.next_multiple_of(8) };
    let now = Vec4::new(count as f32, PIECES as f32, w.time.min(skids.dry), 0.0);
    if let Some((.., ink, _, _)) = sheets.iter().next()
        && skids.count > 0
        && skids.told != now
        && let Some(mut ink) = inks.get_mut(&ink.0)
    {
        ink.now = now;
        skids.told = now;
    }
    for (sheet, mesh, _, _, mut shown) in &mut sheets {
        if std::mem::take(&mut skids.changed[sheet.0]) {
            let _ = meshes.insert(&mesh.0, skids.sheet(sheet.0));
        }
        let used = skids.count > sheet.0 * SHEET || warming.is_on();
        shown.set_if_neq(if used { Visibility::Inherited } else { Visibility::Hidden });
    }
}

// -------------------------------------------------------------------- Drawing

/// Which part of the pieces it holds.
#[derive(Component)]
struct Sheet(usize);

#[derive(Asset, TypePath, AsBindGroup, Clone, Default)]
struct Streaks {
    /// How many pieces there ever were, how many there can be at once, and the time in the world.
    #[uniform(0)]
    now: Vec4,
}

impl Material for Streaks {
    fn vertex_shader() -> ShaderRef {
        "embedded://zoomer/shaders/skids.wesl".into()
    }

    fn fragment_shader() -> ShaderRef {
        "embedded://zoomer/shaders/skids.wesl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }

    /// Before anything else that can be seen through, as it belongs to the ground.
    fn depth_bias(&self) -> f32 {
        -1e6
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }

    fn specialize(
        _: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        layout: &MeshVertexBufferLayoutRef,
        _: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.vertex.buffers = vec![layout.0.get_layout(&[
            Mesh::ATTRIBUTE_POSITION.at_shader_location(0),
            Mesh::ATTRIBUTE_NORMAL.at_shader_location(1),
            Mesh::ATTRIBUTE_UV_0.at_shader_location(2),
            Mesh::ATTRIBUTE_UV_1.at_shader_location(3),
            Mesh::ATTRIBUTE_COLOR.at_shader_location(4),
        ])?];
        descriptor.primitive.cull_mode = None;
        // Twice what is there times what is drawn: one half leaves the ground as it is.
        let color = BlendComponent { src_factor: BlendFactor::Dst, dst_factor: BlendFactor::Src, operation: BlendOperation::Add };
        let alpha = BlendComponent { src_factor: BlendFactor::Zero, dst_factor: BlendFactor::One, operation: BlendOperation::Add };
        for target in descriptor.fragment.iter_mut().flat_map(|f| &mut f.targets).flatten() {
            target.blend = Some(BlendState { color, alpha });
        }
        Ok(())
    }
}

fn setup(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut inks: ResMut<Assets<Streaks>>, skids: Res<Skids>) {
    let ink = inks.add(Streaks::default());
    for i in 0..SHEETS {
        commands.spawn((
            Sheet(i),
            Mesh3d(meshes.add(skids.sheet(i))),
            MeshMaterial3d(ink.clone()),
            Transform::default(),
            NotShadowCaster,
            NoFrustumCulling,
            OnRoad,
        ));
    }
}

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "shaders/skids.wesl");
    app.add_plugins(MaterialPlugin::<Streaks>::default())
        .init_resource::<Skids>()
        .add_systems(Startup, setup)
        .add_systems(Update, slide.after(Draw).after(crowd::gather).after(Figures).in_set(clips::Cast));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Slides one wheel along a line across the road, a picture's worth at a time.
    fn drive(w: &World, line: impl Fn(f32) -> (f32, f32), meters: f32, each: f32) -> Skids {
        let mut skids = Skids::default();
        for i in 0..(meters / each) as usize {
            let (x, s) = line(i as f32 * each);
            let place = at(w.road, x, w.road.floor(x, s), s);
            let skin = skin(w, x, s).map(|s| s.0);
            let knot = Knot { at: place, s, across: Vec3::X, half: 0.12, much: 1.0, askew: 0.3, along: 0.0, skin };
            skids.follow((0, 0), w, Some(knot), (1.0, FADE), Vec3::ZERO);
        }
        skids
    }

    fn pieces(skids: &Skids) -> impl Iterator<Item = &[Corner]> {
        skids.corners.chunks(4).take(skids.count.min(PIECES))
    }

    fn world(road: Road) -> World {
        let mut w = World::new(1, 60.0);
        w.road = road;
        w
    }

    #[test]
    fn a_mark_has_no_gaps_and_no_overlaps_in_a_bend() {
        let w = world(Road::CoastBends);
        let skids = drive(&w, |t| (3.0 * (t * 0.1).sin(), 300.0 + t), 100.0, 0.31);
        let all: Vec<_> = pieces(&skids).collect();
        assert!(all.len() > 90);
        for two in all.windows(2) {
            assert_eq!([two[0][3].place, two[0][2].place], [two[1][0].place, two[1][1].place]);
        }
        // It comes slowly, and is all there after a while.
        assert!(all[0][0].shape[0] < 0.05 && all[20][0].shape[0] == 1.0);
    }

    #[test]
    fn a_mark_changes_right_where_the_ground_does_and_never_goes_into_water() {
        let w = world(Road::LongDrive);
        let skids = drive(&w, |t| (sim::ROUGH - 4.0 + t * 0.2, 500.0 + t), 40.0, 0.9);
        for piece in pieces(&skids) {
            let middle = (Vec3::from(piece[0].place) + Vec3::from(piece[2].place)) / 2.0;
            let (x, _) = on_road(w.road, middle, 520.0);
            let skin = if x < sim::ROUGH { Skin::Rubber } else { Skin::Gravel };
            assert_eq!(piece[0].kind[0], skin as u8 as f32, "at {x}");
        }
        let w = world(Road::MovieStudio);
        let skids = drive(&w, |t| (1.0, studio::POOL.0 - 10.0 + t), 70.0, 0.9);
        let along = |c: &Corner| on_road(w.road, c.place.into(), studio::POOL.0).1;
        assert!(pieces(&skids).flatten().all(|c| along(c) < studio::POOL.0 + 0.1 || along(c) > studio::POOL.1 - 0.1));
        assert!(pieces(&skids).flatten().any(|c| along(c) > studio::POOL.1 + 5.0));
    }

    #[test]
    fn the_oldest_pieces_make_room_for_new_ones() {
        let w = world(Road::LongDrive);
        let skids = drive(&w, |t| (2.0, 100.0 + t), (PIECES + 200) as f32 * 0.75, 0.75);
        assert!(skids.count > PIECES + 100);
        let numbers: Vec<f32> = pieces(&skids).map(|p| p[0].way[2]).collect();
        assert!(numbers.iter().all(|n| *n as usize + PIECES >= skids.count));
    }

    #[test]
    fn nothing_is_left_in_the_air() {
        let w = world(Road::LongDrive);
        let mut skids = drive(&w, |t| (2.0, 100.0 + t), 20.0, 0.5);
        let count = skids.count;
        skids.follow((0, 0), &w, None, (1.0, FADE), Vec3::ZERO);
        let place = at(w.road, 2.0, 0.0, 124.0);
        let knot = Knot { at: place, s: 124.0, across: Vec3::X, half: 0.12, much: 1.0, askew: 0.0, along: 0.0, skin: Some(Skin::Rubber) };
        skids.follow((0, 0), &w, Some(knot), (1.0, FADE), Vec3::ZERO);
        assert_eq!(skids.count, count);
    }

    #[test]
    fn every_car_has_tires() {
        for kind in CarKind::GARAGE.into_iter().chain([CarKind::Taxi, CarKind::Truck]) {
            let treads = tires(kind);
            assert_eq!(treads.len(), if kind.is_bike() { 2 } else { 4 }, "{kind:?}");
            assert!(treads.iter().all(|t| (0.03..0.3).contains(&t.y)), "{kind:?} {treads:?}");
            assert!(treads[0].z < 0.0 && treads[treads.len() - 1].z > 0.0, "{kind:?}");
        }
    }
}

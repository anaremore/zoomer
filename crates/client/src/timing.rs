//! What `--time` measures: the spread of frame times, the work of each half of the
//! engine and every pass on the graphics card.
//!
//! The screen or its driver may hold frames back, which hides what they cost. So once the
//! pictures are saved the game is drawn into a picture of the same size instead of the
//! window, as fast as it will go.
//!
//! `--along` does the same over a whole drive, and says how long frames take on each part of
//! the road. With `--intro` it begins with the introduction. On the endless road and in Getaway it goes by
//! seconds instead, `--until` too, and says what there is in the world, which must not grow.

use std::{
    collections::BTreeMap,
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use bevy::{
    app::{AppExit, MainScheduleOrder},
    camera::RenderTarget,
    diagnostic::DiagnosticsStore,
    ecs::schedule::{InternedScheduleLabel, ScheduleLabel},
    prelude::*,
    render::{
        Render, RenderApp, RenderSystems,
        diagnostic::RenderDiagnosticsPlugin,
        mesh::{RenderMesh, allocator::MeshAllocator},
        render_asset::RenderAssets,
        render_resource::TextureFormat,
    },
    time::TimeUpdateStrategy,
    window::PrimaryWindow,
};

use sim::Phase;

use crate::{Game, offscreen::KeepUp};

/// Every frame moves the world by this much with `--steady`, however long it took, so
/// two builds draw exactly the same frames.
const STEADY: Duration = Duration::from_micros(8_333);

static FREE: AtomicBool = AtomicBool::new(false);

static WORK: Mutex<BTreeMap<String, Vec<f64>>> = Mutex::new(BTreeMap::new());

/// What was slow in the last frames, to say where a hitch came from.
static SLOW: Mutex<Vec<(Instant, String, f64)>> = Mutex::new(Vec::new());

fn note(name: &str, ms: f64) {
    if ms > 15.0 && !name.contains('/') {
        SLOW.lock().unwrap().push((Instant::now(), name.into(), ms));
    }
    let mut work = WORK.lock().unwrap();
    match work.get_mut(name) {
        Some(all) => all.push(ms),
        None => {
            work.insert(name.into(), vec![ms]);
        }
    }
}

fn ms(since: Instant) -> f64 {
    since.elapsed().as_secs_f64() * 1000.0
}

#[derive(Resource)]
struct Began(Instant);

/// When the stage of the render world before this one was over.
#[derive(Resource)]
struct Stage(Instant);

#[derive(Resource)]
struct Launched(Instant);

/// Runs after a part of the main world, to note how long that took.
#[derive(ScheduleLabel, Clone, Debug, PartialEq, Eq, Hash)]
struct Over(&'static str);

pub fn plugin(app: &mut App) {
    let flag = |name: &str| std::env::args().any(|a| a == name);
    if flag("--steady") {
        app.insert_resource(TimeUpdateStrategy::ManualDuration(STEADY));
    }
    if !flag("--time") && !flag("--along") {
        return;
    }
    if flag("--along") {
        let args: Vec<String> = std::env::args().collect();
        let until = args.iter().position(|a| a == "--until").and_then(|i| args.get(i + 1)?.parse().ok());
        app.insert_resource(Drive { until: until.unwrap_or(f32::MAX), early: flag("--intro"), ..default() }).add_systems(First, along.after(begin));
    }
    if !app.is_plugin_added::<KeepUp>() {
        app.add_plugins(KeepUp);
    }
    app.add_plugins(RenderDiagnosticsPlugin)
        .insert_resource(Launched(Instant::now()))
        .insert_resource(Began(Instant::now()))
        .insert_resource(Stage(Instant::now()))
        .add_systems(First, (begin, leave_window))
        .add_systems(Last, end);
    let parts: [(InternedScheduleLabel, _); 5] = [
        (First.intern(), "a first"),
        (PreUpdate.intern(), "b before"),
        (RunFixedMainLoop.intern(), "c fixed"),
        (Update.intern(), "d update"),
        (PostUpdate.intern(), "e after"),
    ];
    for (part, name) in parts {
        let order = &mut app.world_mut().resource_mut::<MainScheduleOrder>().labels;
        let at = order.iter().position(|label| *label == part).expect("one of Bevy's own");
        order.insert(at + 1, Over(name).intern());
        app.add_systems(Over(name), move |mut stage: ResMut<Stage>| {
            note(&format!("main {name}"), ms(stage.0));
            stage.0 = Instant::now();
        });
    }
    if let Some(render) = app.get_sub_app_mut(RenderApp) {
        use RenderSystems::{
            Cleanup, CreateViews, ExtractCommands, PhaseSort, PostCleanup, Prepare, PrepareAssets,
            PrepareMeshes, PrepareViews, Queue, Specialize,
        };
        render
            .insert_resource(Began(Instant::now()))
            .insert_resource(Stage(Instant::now()))
            .add_systems(Render, begin_render.before(ExtractCommands));
        let stages = [
            (ExtractCommands, "a extract commands"),
            (PrepareAssets, "b prepare assets"),
            (PrepareMeshes, "c prepare meshes"),
            (CreateViews, "d create views"),
            (Specialize, "e specialize"),
            (PrepareViews, "f prepare views"),
            (Queue, "g queue"),
            (PhaseSort, "h sort"),
            (Prepare, "i prepare"),
            (RenderSystems::Render, "j passes"),
            (Cleanup, "k cleanup"),
        ];
        // One marker after each stage; what runs beside a stage counts towards it.
        for i in 0..stages.len() {
            let (set, name) = stages[i].clone();
            let mark = move |mut stage: ResMut<Stage>| {
                note(&format!("stage {name}"), ms(stage.0));
                stage.0 = Instant::now();
            };
            match stages.get(i + 1) {
                Some((next, _)) => render.add_systems(Render, mark.after(set).before(next.clone())),
                None => render.add_systems(Render, mark.after(set).before(PostCleanup)),
            };
        }
        render.add_systems(Render, (end_render, growth).after(PostCleanup));
    }
}

fn begin(
    mut began: ResMut<Began>,
    mut stage: ResMut<Stage>,
    launched: Res<Launched>,
    store: Res<DiagnosticsStore>,
    mut frames: Local<u32>,
) {
    *frames += 1;
    let frame = ms(began.0);
    if *frames == 2 {
        println!("first frame after {:.0} ms", ms(launched.0));
    }
    // The first frames load everything, which is worth knowing on its own.
    if *frames > 2 && frame > 40.0 {
        println!("hitch: frame {} took {frame:.0} ms", *frames - 1);
        let slow = SLOW.lock().unwrap().iter().map(|(at, name, long)| format!("{name} {long:.0} ms, over {:.0} ms ago", ms(*at))).collect::<Vec<_>>();
        println!("  slow in it: {}", if slow.is_empty() { "nothing of ours".into() } else { slow.join("; ") });
    }
    // The render world is up to a frame behind.
    SLOW.lock().unwrap().retain(|(at, ..)| ms(*at) < 100.0);
    began.0 = Instant::now();
    stage.0 = began.0;
    note("frame", frame);
    for d in store.iter() {
        let path = d.path().as_str();
        let wanted = path.ends_with("elapsed_gpu")
            || path.ends_with("fragment_shader_invocations")
            || path.ends_with("clipper_invocations");
        if let (true, Some(last)) = (wanted, d.measurement()) {
            // Passes that run more than once in a frame, like shadows, count together.
            let all = d.measurements().filter(|m| m.time == last.time);
            note(path, all.map(|m| m.value).sum());
        }
    }
}

fn end(began: Res<Began>) {
    note("main world", ms(began.0));
}

fn begin_render(mut began: ResMut<Began>, mut stage: ResMut<Stage>) {
    began.0 = Instant::now();
    stage.0 = began.0;
}

fn end_render(began: Res<Began>) {
    note("render world", ms(began.0));
}

/// Says when a buffer with the corners of our shapes got too small. All of it is copied into a larger one then, and
/// the picture waits for that.
fn growth(memory: Res<MeshAllocator>, shapes: Res<RenderAssets<RenderMesh>>, mut before: Local<(u64, BTreeMap<String, u64>)>, mut frame: Local<u32>) {
    *frame += 1;
    if memory.slabs_size() == before.0 {
        return;
    }
    before.0 = memory.slabs_size();
    for (id, _) in shapes.iter() {
        for buffer in [memory.mesh_vertex_slice(&id), memory.mesh_index_slice(&id)].into_iter().flatten().map(|part| part.buffer) {
            let name = format!("{:?}", buffer.id());
            let was = before.1.insert(name.clone(), buffer.size());
            if was != Some(buffer.size()) {
                println!("frame {}: buffer {name} for shapes has {:.1} MB, all together {:.1}", *frame, buffer.size() as f64 / 1e6, before.0 as f64 / 1e6);
            }
        }
    }
}

/// What `--along` has seen: how far along the road each frame was, and how long it took.
#[derive(Resource, Default)]
struct Drive {
    frames: u32,
    /// Stops there, for a look at one place.
    until: f32,
    /// From the introduction on.
    early: bool,
    seen: Vec<(f32, f64)>,
    counted: u32,
}

/// Meters of road in one line of the report.
const PART: f32 = 100.0;

fn along(
    mut drive: ResMut<Drive>,
    game: Res<Game>,
    (things, meshes, inks): (Query<()>, Res<Assets<Mesh>>, Res<Assets<crate::art::Ink>>),
    mut last: Local<Option<Instant>>,
    mut exit: MessageWriter<AppExit>,
) {
    let endless = game.world.is_cut_up();
    let chase = game.world.chase;
    let place = if endless || chase.is_some() { game.world.time } else { game.world.car.s };
    if endless && place >= drive.counted as f32 * 60.0 {
        drive.counted += 1;
        let km = game.world.driven_so_far() / 1000.0;
        println!("at {place:.0} s and {km:.1} km: {} entities, {} meshes, {} inks", things.iter().len(), meshes.len(), inks.len());
    }
    let frame = last.replace(Instant::now()).map_or(0.0, ms);
    drive.frames += 1;
    // Before the warm-up is over: the picture has other colors than the window, so everything is made
    // ready once more, and what is not on the road yet would otherwise only be so in the middle of the drive.
    if drive.frames == 8 {
        run_free();
    }
    let over = game.world.phase == Phase::Done || chase.is_some_and(|c| c.ending.is_some()) || place > drive.until;
    if over || drive.frames < 90 || !(game.world.phase == Phase::Playing || drive.early && game.intro().is_some()) {
        if over && !drive.seen.is_empty() {
            report_drive(&mut drive.seen, if endless { (30.0, "s") } else if chase.is_some() { (10.0, "s") } else { (PART, "m") });
            report();
            drive.seen.clear();
            exit.write(AppExit::Success);
        }
        return;
    }
    if drive.seen.is_empty() {
        restart();
    }
    drive.seen.push((place, frame));
}

fn report_drive(seen: &mut [(f32, f64)], (long, unit): (f32, &str)) {
    let line = |name: &str, all: &mut Vec<f64>| {
        all.sort_by(f64::total_cmp);
        let at = |share: f64| all[((all.len() - 1) as f64 * share) as usize];
        println!(
            "{name:<16} median {:>7.2}  p95 {:>7.2}  p99 {:>7.2}  worst {:>7.2}  n {}",
            at(0.5), at(0.95), at(0.99), at(1.0), all.len()
        );
    };
    let mut parts: BTreeMap<i32, Vec<f64>> = BTreeMap::new();
    for (s, frame) in seen.iter() {
        parts.entry((s / long).floor() as i32).or_default().push(*frame);
    }
    for (part, mut all) in parts {
        line(&format!("from {:>5.0} {unit}", part as f32 * long), &mut all);
    }
    line("the whole drive", &mut seen.iter().map(|f| f.1).collect());
}

/// Stop drawing in the window from the next frame on.
pub fn run_free() {
    FREE.store(true, Ordering::Relaxed);
}

fn leave_window(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    window: Single<&Window, With<PrimaryWindow>>,
    cameras: Query<(Entity, &RenderTarget), With<Camera3d>>,
) {
    if !FREE.swap(false, Ordering::Relaxed) {
        return;
    }
    let size = window.physical_size();
    for (camera, target) in &cameras {
        if matches!(target, RenderTarget::Window(_)) {
            let image = Image::new_target_texture(size.x, size.y, TextureFormat::Bgra8UnormSrgb, None);
            commands.entity(camera).insert((RenderTarget::Image(images.add(image).into()), IsDefaultUiCamera));
        }
    }
}

/// Forgets what was measured so far.
pub fn restart() {
    WORK.lock().unwrap().clear();
}

pub fn report() {
    for (name, all) in WORK.lock().unwrap().iter_mut() {
        all.sort_by(f64::total_cmp);
        let at = |share: f64| all[((all.len() - 1) as f64 * share) as usize];
        println!(
            "{name:<70} median {:>9.3}  p95 {:>9.3}  p99 {:>9.3}  worst {:>9.3}  n {}",
            at(0.5),
            at(0.95),
            at(0.99),
            at(1.0),
            all.len()
        );
    }
}

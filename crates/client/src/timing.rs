//! What `--time` measures: the spread of frame times, the work of each half of the
//! engine and every pass on the graphics card.
//!
//! The screen or its driver may hold frames back, which hides what they cost. So once the
//! pictures are saved the game is drawn into a picture of the same size instead of the
//! window, as fast as it will go.

use std::{
    collections::BTreeMap,
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use bevy::{
    camera::RenderTarget,
    diagnostic::DiagnosticsStore,
    prelude::*,
    render::{
        Render, RenderApp, RenderSystems, diagnostic::RenderDiagnosticsPlugin,
        render_resource::TextureFormat,
    },
    time::TimeUpdateStrategy,
    window::PrimaryWindow,
};

/// Every frame moves the world by this much with `--steady`, however long it took, so
/// two builds draw exactly the same frames.
const STEADY: Duration = Duration::from_micros(8_333);

static FREE: AtomicBool = AtomicBool::new(false);

static WORK: Mutex<BTreeMap<String, Vec<f64>>> = Mutex::new(BTreeMap::new());

fn note(name: &str, ms: f64) {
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

pub fn plugin(app: &mut App) {
    let flag = |name: &str| std::env::args().any(|a| a == name);
    if flag("--steady") {
        app.insert_resource(TimeUpdateStrategy::ManualDuration(STEADY));
    }
    if !flag("--time") {
        return;
    }
    app.add_plugins(RenderDiagnosticsPlugin)
        .insert_resource(Launched(Instant::now()))
        .insert_resource(Began(Instant::now()))
        .add_systems(First, (begin, leave_window))
        .add_systems(Last, end);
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
        render.add_systems(Render, end_render.after(PostCleanup));
    }
}

fn begin(
    mut began: ResMut<Began>,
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
    }
    began.0 = Instant::now();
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
            "{name:<70} median {:>9.3}  p95 {:>9.3}  p99 {:>9.3}  n {}",
            at(0.5),
            at(0.95),
            at(0.99),
            all.len()
        );
    }
}

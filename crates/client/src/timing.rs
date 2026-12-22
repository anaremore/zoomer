//! What `--time` measures: the spread of frame times, the work of each half of the
//! engine and every pass on the graphics card.

use std::{
    collections::BTreeMap,
    sync::Mutex,
    time::{Duration, Instant},
};

use bevy::{
    diagnostic::DiagnosticsStore,
    prelude::*,
    render::{Render, RenderApp, RenderSystems, diagnostic::RenderDiagnosticsPlugin},
    time::TimeUpdateStrategy,
};

/// Every frame moves the world by this much with `--steady`, however long it took, so
/// two builds draw exactly the same frames.
const STEADY: Duration = Duration::from_micros(8_333);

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

#[derive(Resource)]
struct Launched(Instant);

pub fn steady(app: &mut App) {
    app.insert_resource(TimeUpdateStrategy::ManualDuration(STEADY));
}

pub fn plugin(app: &mut App) {
    app.add_plugins(RenderDiagnosticsPlugin)
        .insert_resource(Launched(Instant::now()))
        .insert_resource(Began(Instant::now()))
        .add_systems(First, begin)
        .add_systems(Last, end);
    if let Some(render) = app.get_sub_app_mut(RenderApp) {
        render
            .insert_resource(Began(Instant::now()))
            .add_systems(Render, begin_render.before(RenderSystems::ExtractCommands))
            .add_systems(Render, before_passes.after(RenderSystems::Prepare).before(RenderSystems::Render))
            .add_systems(Render, end_render.after(RenderSystems::PostCleanup));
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
        if let (true, Some(value)) = (wanted, d.value()) {
            note(path, value);
        }
    }
}

fn end(began: Res<Began>) {
    note("main world", ms(began.0));
}

fn begin_render(mut began: ResMut<Began>) {
    began.0 = Instant::now();
}

fn before_passes(began: Res<Began>) {
    note("render world, before passes", ms(began.0));
}

fn end_render(began: Res<Began>) {
    note("render world", ms(began.0));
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

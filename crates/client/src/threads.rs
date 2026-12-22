//! How the engine's work is spread over threads.
//!
//! The game and the renderer each have a thread of their own. Inside both, Bevy would hand
//! every system to a pool of threads. Ours are so many and so short that this takes longer
//! than running them one after the other, and keeps more of a laptop awake. The few big
//! jobs, like finding out what is in view, still split themselves over the pool.

use bevy::{
    core_pipeline::Core3d,
    ecs::schedule::{ScheduleLabel, SingleThreadedExecutor},
    prelude::*,
    render::{ExtractSchedule, Render, RenderApp, renderer::RenderGraph},
};

fn in_order(app: &mut SubApp, schedule: impl ScheduleLabel) {
    app.edit_schedule(schedule, |s| {
        s.set_executor(SingleThreadedExecutor::new());
    });
}

/// Goes after the engine's own plugins, which make these schedules.
pub fn plugin(app: &mut App) {
    let main = app.main_mut();
    in_order(main, First);
    in_order(main, PreUpdate);
    in_order(main, Update);
    in_order(main, SpawnScene);
    in_order(main, PostUpdate);
    in_order(main, Last);
    let Some(render) = app.get_sub_app_mut(RenderApp) else { return };
    in_order(render, ExtractSchedule);
    in_order(render, RenderGraph);
    in_order(render, Core3d);
    // Windows can only be drawn to from the main thread there, and the pool sees to that.
    if !cfg!(any(target_os = "macos", target_os = "ios")) {
        in_order(render, Render);
    }
}

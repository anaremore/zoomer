//! `--offscreen` draws the game into a picture instead of its window. A window behind
//! others, or on a screen that is asleep or locked, is not drawn at all on macOS, and its
//! screenshots come out black. Only for unattended runs: the window itself stays empty.

use std::{
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
    },
    time::Duration,
};

use bevy::{
    camera::RenderTarget, prelude::*,
    render::{
        Render, RenderApp, RenderSystems,
        render_resource::{PollType, TextureFormat},
        renderer::{RenderDevice, RenderQueue},
        view::screenshot::Screenshot,
    },
};

use crate::scene::Eye;

/// Where the game is drawn, if that is not its window.
#[derive(Resource)]
pub struct Canvas(Option<Handle<Image>>, UVec2);

impl Canvas {
    /// Of that picture. Zero for the window.
    pub fn size(&self) -> UVec2 {
        self.1
    }

    /// A picture of the whole game.
    pub fn shot(&self) -> Screenshot {
        self.0.clone().map_or_else(Screenshot::primary_window, Screenshot::image)
    }
}

/// Without a size the game is drawn in its window as usual.
pub fn plugin(app: &mut App, size: Option<(u32, u32)>) {
    if size.is_some() && !app.is_plugin_added::<KeepUp>() {
        app.add_plugins(KeepUp);
    }
    let image = size.map(|(w, h)| {
        let image = Image::new_target_texture(w, h, TextureFormat::Rgba8UnormSrgb, None);
        app.world_mut().resource_mut::<Assets<Image>>().add(image)
    });
    app.insert_resource(Canvas(image, size.unwrap_or_default().into())).add_systems(PostStartup, aim);
}

/// Points the game's camera, and the menus drawn over it, at the picture.
fn aim(mut commands: Commands, canvas: Res<Canvas>, eye: Single<Entity, With<Eye>>) {
    if let Some(image) = &canvas.0 {
        commands.entity(*eye).insert((RenderTarget::Image(image.clone().into()), IsDefaultUiCamera));
    }
}

/// For a game that isn't drawn in a window. See `keep_up`.
pub struct KeepUp;

impl Plugin for KeepUp {
    fn build(&self, app: &mut App) {
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render.add_systems(Render, keep_up.after(RenderSystems::PostCleanup));
        }
    }
}

/// Lets the graphics card fall behind by one frame at most, as a window would. Without one
/// nothing holds the game back: frames pile up in memory by the gigabyte, and what they cost
/// doesn't show.
fn keep_up(device: Res<RenderDevice>, queue: Res<RenderQueue>, behind: Local<Arc<AtomicU32>>) {
    behind.fetch_add(1, Ordering::Relaxed);
    let done = behind.clone();
    queue.on_submitted_work_done(move || {
        done.fetch_sub(1, Ordering::Relaxed);
    });
    while behind.load(Ordering::Relaxed) > 1 {
        if device.poll(PollType::Poll).is_err() {
            return;
        }
        std::thread::sleep(Duration::from_micros(50));
    }
}

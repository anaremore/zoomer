//! The icon on the window and in the taskbar. The picture is drawn by `icon/icon.py`, and
//! `build.rs` puts it in the program file, which is where this gets it from.

use bevy::{
    ecs::system::NonSendMarker,
    prelude::*,
    window::PrimaryWindow,
    winit::WINIT_WINDOWS,
};
use winit::{
    dpi::PhysicalSize,
    platform::windows::{IconExtWindows, WindowExtWindows},
    window::Icon,
};

pub fn plugin(app: &mut App) {
    app.add_systems(Update, put_on);
}

fn put_on(window: Single<Entity, With<PrimaryWindow>>, mut done: Local<bool>, _main: NonSendMarker) {
    if *done {
        return;
    }
    WINIT_WINDOWS.with_borrow(|windows| {
        let Some(window) = windows.get_window(*window) else { return };
        // `winresource` numbers it 1.
        let icon = |size: u32| Icon::from_resource(1, Some(PhysicalSize::new(size, size))).ok();
        window.set_window_icon(icon((16.0 * window.scale_factor()) as u32));
        window.set_taskbar_icon(icon(256));
        *done = true;
    });
}

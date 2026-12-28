//! The icon on the window and in the taskbar, or in the Dock. The picture is drawn by
//! `icon/icon.py`.

pub use system::plugin;

/// `build.rs` puts the picture in the program file, which is where this gets it from.
#[cfg(windows)]
mod system {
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

    #[link(name = "shell32")]
    unsafe extern "system" {
        fn SetCurrentProcessExplicitAppUserModelID(name: *const u16) -> i32;
    }

    pub fn plugin(app: &mut App) {
        // The taskbar takes the picture of a program without a name from its file, and shows a blank one if it could
        // not read that at once: with a big file that has only just been unpacked. With a name it takes the window's.
        let name: Vec<u16> = "Zoomer.Game\0".encode_utf16().collect();
        // SAFETY: It only reads the name, which ends with a zero.
        unsafe { SetCurrentProcessExplicitAppUserModelID(name.as_ptr()) };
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
}

/// Only for the plain program, as `cargo run` starts it. `Zoomer.app` has the icon in its
/// folder, where the Dock and the Finder find it by themselves.
#[cfg(target_os = "macos")]
mod system {
    use bevy::{ecs::system::NonSendMarker, prelude::*};
    use objc2::{AnyThread, MainThreadMarker};
    use objc2_app_kit::{NSApplication, NSImage};
    use objc2_foundation::{NSBundle, NSData};

    pub fn plugin(app: &mut App) {
        if NSBundle::mainBundle().bundleIdentifier().is_none() {
            app.add_systems(Startup, put_on);
        }
    }

    fn put_on(_main: NonSendMarker) {
        let Some(main) = MainThreadMarker::new() else { return };
        let data = NSData::with_bytes(include_bytes!("../icon/icon.icns"));
        if let Some(icon) = NSImage::initWithData(NSImage::alloc(), &data) {
            // SAFETY: Only called on the main thread, with a picture that exists.
            unsafe { NSApplication::sharedApplication(main).setApplicationIconImage(Some(&icon)) };
        }
    }
}

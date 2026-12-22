//! Cmd+Q, Quit in the Dock, and whoever else asks macOS to end the game. It would do so on the
//! spot, in the middle of everything: the last settings weren't saved, the others in a room waited
//! for us, and a new version that was closed in its first seconds counted as one that doesn't run.
//! So we say no, and leave by the same way as with Quit in the menu.

use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

use bevy::{app::AppExit, ecs::system::NonSendMarker, prelude::*};
use objc2::{
    MainThreadMarker, class, ffi, msg_send,
    rc::Retained,
    runtime::{AnyObject, Imp, Sel},
    sel,
};
use objc2_app_kit::{NSApplication, NSApplicationTerminateReply};

static ASKED: AtomicBool = AtomicBool::new(false);

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, listen).add_systems(Update, leave);
}

fn leave(mut exit: MessageWriter<AppExit>, mut left: Local<bool>) {
    if ASKED.load(Relaxed) && !*left {
        *left = true;
        exit.write(AppExit::Success);
    }
}

/// winit has the object that macOS asks, but no answer to this question.
fn listen(_main: NonSendMarker) {
    let Some(main) = MainThreadMarker::new() else { return };
    let app = NSApplication::sharedApplication(main);
    // SAFETY: the method takes an object and gives an unsigned number back, as `Q@:@` says. If there
    // is one already, nothing is changed.
    unsafe {
        let delegate: Option<Retained<AnyObject>> = msg_send![&app, delegate];
        let Some(delegate) = delegate else { return };
        let answer: extern "C-unwind" fn(&AnyObject, Sel, &AnyObject) -> NSApplicationTerminateReply = answer;
        let answer = std::mem::transmute::<extern "C-unwind" fn(&AnyObject, Sel, &AnyObject) -> NSApplicationTerminateReply, Imp>(answer);
        ffi::class_addMethod(std::ptr::from_ref(delegate.class()).cast_mut(), sel!(applicationShouldTerminate:), answer, c"Q@:@".as_ptr());
    }
}

extern "C-unwind" fn answer(_: &AnyObject, _: Sel, _: &AnyObject) -> NSApplicationTerminateReply {
    // `why?` is there if the whole Mac shuts down or somebody logs out, which a no would stop.
    // SAFETY: all of them take and give what macOS says, and any of them may be missing.
    let all_ends = unsafe {
        let events: Option<Retained<AnyObject>> = msg_send![class!(NSAppleEventManager), sharedAppleEventManager];
        let event: Option<Retained<AnyObject>> = events.and_then(|e| msg_send![&e, currentAppleEvent]);
        let why: Option<Retained<AnyObject>> = event.and_then(|e| msg_send![&e, attributeDescriptorForKeyword: u32::from_be_bytes(*b"why?")]);
        why.is_some()
    };
    // The second time somebody means it.
    if all_ends || ASKED.swap(true, Relaxed) { NSApplicationTerminateReply::TerminateNow } else { NSApplicationTerminateReply::TerminateCancel }
}

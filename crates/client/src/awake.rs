//! macOS slows down a program that nobody sees or hears after half a minute ("App Nap"): frames
//! take twice as long, and whatever waits for a time wakes up to 200 ms late. Hidden runs are
//! just that, so they have to ask for full speed. A game in a visible window never needs it.

use objc2_foundation::{NSActivityOptions, NSProcessInfo, NSString};

pub fn stay() {
    let why = NSString::from_str("An automated run");
    let wish = NSActivityOptions::UserInitiatedAllowingIdleSystemSleep;
    // It holds until this is dropped, and it is for as long as the program runs.
    std::mem::forget(NSProcessInfo::processInfo().beginActivityWithOptions_reason(wish, &why));
}

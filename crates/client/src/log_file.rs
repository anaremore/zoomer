//! What the game would write into a console goes into `zoomer.log` next to the settings,
//! because the copies that players download have no console. Everything is caught there,
//! also what a crash has to say.
//!
//! Automated runs write to where they were started from, as always.

use std::{fs, fs::File, path::Path};

/// Call this before anything has been written. `folder` is missing in automated runs.
pub fn start(folder: Option<&Path>) {
    if system::has_output() {
        return;
    }
    let Some(folder) = folder else { return system::use_console() };
    let _ = fs::create_dir_all(folder);
    let now = folder.join("zoomer.log");
    // The one before is often the one that matters, after a crash.
    let _ = fs::rename(&now, folder.join("zoomer-before.log"));
    let Ok(file) = File::create(&now) else { return };
    system::send_to(file);
    println!("{}", ::update::about("Zoomer"));
}

/// Another copy started in here has none of our output, or it would take that for a place to
/// write to and make no log of its own.
pub fn apart<T>(what: impl FnOnce() -> T) -> T {
    system::apart(what)
}

#[cfg(windows)]
mod system {
    use std::{
        ffi::c_void,
        fs::File,
        os::windows::io::IntoRawHandle,
        ptr::null_mut,
        sync::atomic::{AtomicBool, Ordering::Relaxed},
    };

    /// They go into our file.
    static OURS: AtomicBool = AtomicBool::new(false);

    type Handle = *mut c_void;
    const OUT: u32 = -11_i32 as u32;
    const ERR: u32 = -12_i32 as u32;
    const PARENT: u32 = u32::MAX;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetStdHandle(which: u32) -> Handle;
        fn SetStdHandle(which: u32, handle: Handle) -> i32;
        fn GetFileType(handle: Handle) -> u32;
        fn AttachConsole(process: u32) -> i32;
    }

    /// Somebody wants to read it: it goes into a file or to another program.
    pub fn has_output() -> bool {
        // SAFETY: only questions. A handle that leads nowhere has no type.
        unsafe { [OUT, ERR].into_iter().any(|which| GetFileType(GetStdHandle(which)) != 0) }
    }

    /// Of the terminal that the game was started from, if there is one.
    pub fn use_console() {
        // SAFETY: fails without harm if there is none, or if we have one already.
        unsafe { AttachConsole(PARENT) };
    }

    pub fn apart<T>(what: impl FnOnce() -> T) -> T {
        if !OURS.load(Relaxed) {
            return what();
        }
        // SAFETY: only which handles count as ours, and the same ones again after it.
        unsafe {
            let (out, err) = (GetStdHandle(OUT), GetStdHandle(ERR));
            SetStdHandle(OUT, null_mut());
            SetStdHandle(ERR, null_mut());
            let result = what();
            SetStdHandle(OUT, out);
            SetStdHandle(ERR, err);
            result
        }
    }

    pub fn send_to(file: File) {
        OURS.store(true, Relaxed);
        // Never closed, as it is in use until the end.
        let handle = file.into_raw_handle();
        // SAFETY: an open file, ours alone. Rust asks for these handles at every write.
        unsafe {
            SetStdHandle(OUT, handle);
            SetStdHandle(ERR, handle);
        }
    }
}

#[cfg(unix)]
mod system {
    use std::{fs::File, io::IsTerminal, os::fd::{AsRawFd, IntoRawFd}};

    unsafe extern "C" {
        fn dup2(from: i32, to: i32) -> i32;
    }

    /// Started from a terminal. From the Finder everything written is lost.
    pub fn has_output() -> bool {
        std::io::stderr().is_terminal()
    }

    pub fn use_console() {}

    /// Only a terminal counts here, and a file is none.
    pub fn apart<T>(what: impl FnOnce() -> T) -> T {
        what()
    }

    pub fn send_to(file: File) {
        let from = file.into_raw_fd();
        for to in [std::io::stdout().as_raw_fd(), std::io::stderr().as_raw_fd()] {
            // SAFETY: both are open, and nobody else has either of them.
            unsafe { dup2(from, to) };
        }
    }
}

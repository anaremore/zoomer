//! What a player has earned, sealed in the settings file, so that points and cars can't just be typed in. If they were,
//! or if the file was damaged, they go back to how the game last saved them, which is in a file of its own.
//!
//! This stops an editor and nobody who can program, as everything it takes is in here. It must never cost anybody what
//! they did earn. So a file goes through as it is if there is nothing to go back to, or if an older version of the game,
//! which knows of no seal, has written it since.

use std::path::Path;

use crate::settings::{read_patiently, write_file};

/// Next to the settings.
pub const FILE: &str = "earned.txt";
/// These stay as they are for good: a later version that has more to keep needs another seal for it.
const NAMES: [&str; 11] = ["unlocked", "style_points", "casino_evening", "odd_job", "bought", "earning", "bests", "daily", "beaten", "holes_in_one", "cut_up_best"];
pub const SEAL: &str = "seal";
/// Older versions write lines that they don't know after this one, their last. The seal is above it otherwise.
const LAST: &str = "keys_wheel";

fn lines(text: &str) -> impl Iterator<Item = (&str, &str)> {
    text.trim_start_matches('\u{feff}').lines().filter_map(|l| l.split_once('=')).map(|(name, value)| (name.trim(), value.trim()))
}

fn earned(text: &str) -> String {
    lines(text).filter(|l| NAMES.contains(&l.0)).map(|(name, value)| format!("{name} = {value}\n")).collect()
}

/// The line with the seal for what is in this text.
pub fn seal(text: &str) -> String {
    let mark = identity::digest_of(&[b"zoomer earned 1\0", earned(text).as_bytes()]);
    let hex: String = mark[..16].iter().map(|b| format!("{b:02x}")).collect();
    format!("{SEAL} = \"{hex}\"\n")
}

pub fn is_sealed(text: &str) -> bool {
    let seal = seal(text);
    lines(text).filter(|l| l.0 == SEAL).map(|l| format!("{SEAL} = {}\n", l.1)).eq([seal])
}

fn is_from_before(text: &str) -> bool {
    lines(text).map(|l| l.0).skip_while(|name| *name != LAST).any(|name| name == SEAL)
}

/// The same settings with what the game last saved as earned, if somebody has changed that.
pub fn restored(text: &str, settings: &Path) -> Option<String> {
    if is_sealed(text) || is_from_before(text) {
        return None;
    }
    let kept = read_patiently(&settings.with_file_name(FILE)).ok()??;
    let kept = String::from_utf8(kept).ok().filter(|k| is_sealed(k))?;
    let good = earned(&kept);
    let rest = lines(text).filter(|l| l.0 != SEAL && !NAMES.contains(&l.0)).map(|(name, value)| format!("{name} = {value}\n"));
    (good != earned(text)).then(|| good.clone() + &rest.collect::<String>())
}

/// Whether there is something to go back to, as good as these settings.
pub fn is_kept(text: &str, settings: &Path) -> bool {
    std::fs::read_to_string(settings.with_file_name(FILE)).is_ok_and(|kept| is_sealed(&kept) && earned(&kept) == earned(text))
}

/// Once these settings are written.
pub fn keep(text: &str, settings: &Path) {
    if is_kept(text, settings) {
        return;
    }
    let all = format!("# What you have earned. It comes back from here if settings.toml is damaged.\n{}{}", seal(text), earned(text));
    if let Err(e) = write_file(&settings.with_file_name(FILE), &all) {
        eprintln!("Could not keep a copy of what was earned: {e}");
    }
}

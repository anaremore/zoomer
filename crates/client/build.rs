//! Puts the icon and the name in the Windows program, and the songs into the copies for players.

use std::{fmt::Write, fs, path::Path};

fn main() {
    println!("cargo:rerun-if-changed=icon/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "windows") {
        let mut it = winresource::WindowsResource::new();
        it.set_icon("icon/icon.ico").set("ProductName", "Zoomer").set("FileDescription", "Zoomer");
        if let Err(e) = it.compile() {
            // The game runs just as well without one.
            println!("cargo:warning=no icon: {e}");
        }
    }
    songs();
}

/// Inside the program, as an update of the game replaces nothing else. While working on it, the game
/// reads them from the folder `music`, which builds faster.
fn songs() {
    let music = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../music");
    let mut list = String::new();
    if std::env::var_os("CARGO_FEATURE_PLAYER").is_some() {
        println!("cargo:rerun-if-changed={}", music.display());
        let within = |folder: &Path| {
            let mut found: Vec<_> = fs::read_dir(folder).unwrap().map(|e| e.unwrap().path()).collect();
            found.sort();
            found
        };
        for folder in within(&music).into_iter().filter(|p| p.is_dir()) {
            for song in within(&folder).into_iter().filter(|p| p.extension().is_some_and(|e| e == "ogg")) {
                let name = |p: &Path| p.file_name().unwrap().to_str().unwrap().to_owned();
                writeln!(list, "    (\"{}/{}\", include_bytes!({song:?})),", name(&folder), name(&song)).unwrap();
            }
        }
        // Or nobody would notice before the players do.
        assert!(!list.is_empty(), "there are no songs in the folder music");
    }
    let out = Path::new(&std::env::var_os("OUT_DIR").unwrap()).join("songs.rs");
    fs::write(out, format!("static SONGS: &[Song] = &[\n{list}];\n")).unwrap();
}

//! Puts a new version where the old one is, and back again if it doesn't work.
//!
//! Next to the program there is a folder for it, such as `zoomer-server-update`:
//!
//! - `new` holds what was unpacked, until it is moved to its place.
//! - `old-v0.1.0` holds what was there before, until the new version has started well.
//! - `state` says which is which from just before the swap until then. Whoever starts next reads it.
//! - `lock` is held by the one copy that is busy with all this.
//!
//! The program is swapped in one step where the disk can do that, so that a power cut leaves
//! either the old or the new one. Everything else can be done again by the next start. Newer
//! versions have to understand the `state` of older ones, so only ever add lines to it.

use std::{
    ffi::OsStr,
    fs, io,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};

use crate::{Kind, Version, about};

/// Starts without a good end, after which a new version has had its chance.
const MOST_STARTS: u32 = 2;
/// For a new program to say its version. The first time somebody's virus scanner reads it all.
const SAY_TIME: Duration = Duration::from_secs(60);
/// What lies next to the program. Replaced only where all of it still is, so that nothing is
/// put onto the desktop of somebody who only keeps the program there.
const PAPERS: [&str; 3] = ["Read me first.txt", "LICENSE.txt", "Licences of libraries.txt"];

/// Where this copy is.
#[derive(Clone, Debug)]
pub struct Place {
    kind: Kind,
    /// The file that runs.
    program: PathBuf,
    /// What is replaced as a whole: the same, or for the Mac the app around it.
    thing: PathBuf,
    work: PathBuf,
}

/// Nobody else changes anything while this exists.
#[derive(Debug)]
pub struct Lock(#[allow(dead_code)] fs::File);

/// The new version has the place, but hasn't shown yet that it runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct State {
    pub from: Version,
    pub to: Version,
    starts: u32,
    /// The folder with the old version.
    old: String,
}

/// Unpacked, tried, and ready to take the place.
#[derive(Debug)]
pub struct Staged {
    pub version: Version,
    /// The folder with everything from the download.
    folder: PathBuf,
}

/// What a start finds.
#[derive(Debug, PartialEq, Eq)]
pub enum Start {
    Usual,
    /// The new version is new here. Call `Place::confirm` once all is well.
    Fresh(State),
    /// It had its chance. Call `Place::back` and start again.
    Hopeless(State),
}

fn broken(why: impl std::fmt::Display) -> io::Error {
    io::Error::other(why.to_string())
}

/// Where the power goes out, in tests.
fn step() -> io::Result<()> {
    #[cfg(test)]
    tests::STEPS.with(|left| match left.get() {
        0 => Err(broken("no power")),
        n => {
            left.set(n - 1);
            Ok(())
        }
    })?;
    Ok(())
}

fn strayed(program: &Path) -> bool {
    program.components().any(|c| c.as_os_str() == "AppTranslocation")
}

impl Place {
    /// Ask before anything is moved, as some systems name the program by where it is now.
    /// None if it can't be replaced from inside.
    pub fn of_this(kind: Kind) -> Option<Self> {
        let program = std::env::current_exe().ok()?;
        // Windows would give it back in a form that some programs don't understand.
        let program = if cfg!(unix) { program.canonicalize().ok()? } else { program };
        Self::at(kind, program)
    }

    fn at(kind: Kind, program: PathBuf) -> Option<Self> {
        let thing = if cfg!(target_os = "macos") && kind == Kind::Game {
            let app = program.ancestors().nth(3)?;
            if strayed(&program) || app.extension() != Some(OsStr::new("app")) {
                return None;
            }
            app.to_owned()
        } else {
            program.clone()
        };
        let work = thing.with_file_name(format!("{}-update", thing.file_stem()?.to_str()?));
        Some(Self { kind, program, thing, work })
    }

    /// Whether macOS runs this from a copy that nobody can write to, as it does with apps that were never moved.
    pub fn is_strayed() -> bool {
        cfg!(target_os = "macos") && std::env::current_exe().is_ok_and(|p| strayed(&p))
    }

    /// Whoever finds no program after a power cut on an old kind of disk, may start the one in
    /// the folder with the old version. That one goes back to its place then, which is this.
    pub fn rescue(kind: Kind) -> Option<Self> {
        let here = Self::of_this(kind)?;
        let old = here.thing.parent()?;
        let work = old.parent()?;
        let name = here.thing.file_name()?;
        let home = work.parent()?.join(name);
        let ours = old.file_name()?.to_str()?.starts_with("old-") && work.join("state").is_file();
        if !ours || home.exists() || cfg!(target_os = "macos") {
            return None;
        }
        let there = Self::at(kind, home)?;
        (there.work == work).then_some(())?;
        fs::copy(&here.thing, &there.thing).ok()?;
        Some(there)
    }

    pub fn work(&self) -> &Path {
        &self.work
    }

    /// Whether anything here can be replaced at all. Leaves nothing behind.
    pub fn is_open(&self) -> bool {
        let made = fs::create_dir(&self.work).is_ok();
        let probe = self.work.join(format!("try-{}", std::process::id()));
        let open = fs::write(&probe, b"x").is_ok() && fs::remove_file(&probe).is_ok();
        if made {
            let _ = fs::remove_dir(&self.work);
        }
        open
    }

    /// None if another copy is at it.
    pub fn lock(&self) -> Option<Lock> {
        fs::create_dir_all(&self.work).ok()?;
        let path = self.work.join("lock");
        let file = fs::File::options().create(true).truncate(false).write(true).open(&path).ok()?;
        // Let go by the system when we end, however that happens.
        file.try_lock().ok()?;
        // Or it was swept away while we waited.
        path.exists().then_some(Lock(file))
    }

    /// What is on the disk now, which another copy may have replaced since we started.
    pub fn on_disk(&self) -> Option<Version> {
        released(&say(&self.program).ok()?)
    }

    /// Unpacks a download that has the right sum, and sees whether it runs on this computer.
    pub fn stage(&self, _: &Lock, version: Version, name: &str, bytes: &[u8]) -> io::Result<Staged> {
        let new = self.work.join("new");
        remove(&new)?;
        crate::unpack(name, bytes, self.kind.folder(), &new)?;
        let folder = new.join(self.kind.folder());
        let program = self.kind.program(&folder);
        #[cfg(unix)]
        fs::set_permissions(&program, std::os::unix::fs::PermissionsExt::from_mode(0o755))?;
        #[cfg(target_os = "macos")]
        if !Command::new("/usr/bin/codesign").args(["--verify", "--strict"]).arg(folder.join(self.kind.thing())).status()?.success() {
            return Err(broken("macOS doesn't accept the new version"));
        }
        let said = say(&program)?;
        if released(&said) != Some(version) {
            return Err(broken(format!("it says it is {:?}", said.trim())));
        }
        Ok(Staged { version, folder })
    }

    /// Lets the new version take the place. If that fails, all is as it was.
    pub fn swap(&self, _: &Lock, new: &Staged, from: Version) -> io::Result<State> {
        let free = |i: &u32| !self.work.join(old_name(from, *i)).exists();
        let old = old_name(from, (0..100).find(free).ok_or_else(|| broken("too many old versions lie around"))?);
        let state = State { from, to: new.version, starts: 0, old };
        self.swap_in(new, &state).inspect_err(|_| {
            self.put_back(&state);
            let _ = fs::remove_file(self.work.join("state"));
        })?;
        self.papers(&state);
        Ok(state)
    }

    fn swap_in(&self, new: &Staged, state: &State) -> io::Result<()> {
        let old = self.work.join(&state.old);
        fs::create_dir(&old)?;
        step()?;
        self.write_state(state)?;
        step()?;
        put(&new.folder.join(self.kind.thing()), &self.thing, &self.aside(state)?)
    }

    fn aside(&self, state: &State) -> io::Result<PathBuf> {
        Ok(self.work.join(&state.old).join(self.thing.file_name().ok_or_else(|| broken("no name"))?))
    }

    /// If the power went out right after the two apps changed places, the old one is still where the
    /// new one was, and `back` wouldn't find it.
    #[cfg(target_os = "macos")]
    fn finish_swap(&self, state: &State) {
        let left = self.work.join("new").join(self.kind.folder()).join(self.kind.thing());
        if let Ok(aside) = self.aside(state)
            && !aside.exists()
            && left.exists()
        {
            let _ = fs::rename(left, aside);
        }
    }

    /// Replaces the texts next to the program. The program matters more, so nothing here fails.
    fn papers(&self, state: &State) {
        let (home, old) = (self.thing.with_file_name(""), self.work.join(&state.old));
        let new = self.work.join("new").join(self.kind.folder());
        if !PAPERS.iter().all(|p| home.join(p).is_file()) {
            return;
        }
        for paper in PAPERS {
            // Done before, if this is the second time.
            let kept = old.join(paper).exists() || fs::copy(home.join(paper), old.join(paper)).is_ok();
            if kept && new.join(paper).is_file() && step().is_ok() {
                let _ = fs::rename(new.join(paper), home.join(paper));
            }
        }
    }

    fn write_state(&self, state: &State) -> io::Result<()> {
        let State { from, to, starts, old } = state;
        write(&self.work.join("state"), &format!("from {}\nto {}\nstarts {starts}\nold {old}\n", from.tag(), to.tag()))
    }

    /// There is one from the swap until the new version is found to be fine.
    pub fn state(&self) -> Option<State> {
        let text = fs::read_to_string(self.work.join("state")).ok()?;
        let value = |name: &str| text.lines().find_map(|l| l.strip_prefix(name)?.strip_prefix(' '));
        let old = value("old")?.to_owned();
        let fine = old.starts_with("old-") && !old.contains(['/', '\\', ':']) && !old.contains("..");
        Some(State {
            from: Version::from_tag(value("from")?)?,
            to: Version::from_tag(value("to")?)?,
            starts: value("starts")?.parse().ok()?,
            old: fine.then_some(old)?,
        })
    }

    /// Once at every start, before anything else. `me` is the version that runs.
    pub fn begin(&self, me: Version) -> Start {
        let Some(mut state) = self.state() else {
            if self.work.exists() && let Some(lock) = self.lock() {
                self.clean(&lock);
            }
            return Start::Usual;
        };
        if state.to == me {
            #[cfg(target_os = "macos")]
            self.finish_swap(&state);
            state.starts += 1;
            if state.starts > MOST_STARTS {
                return Start::Hopeless(state);
            }
            if let Err(e) = self.write_state(&state) {
                eprintln!("Could not write down that {me} is starting: {e}");
            }
            self.papers(&state);
            return Start::Fresh(state);
        }
        // Another copy may be in the middle of it right now. If not, then somebody pulled the plug
        // before the swap, or after going back.
        if let Some(lock) = self.lock() {
            self.papers_back(&state);
            let _ = fs::remove_file(self.work.join("state"));
            self.clean(&lock);
        }
        Start::Usual
    }

    /// The new version is fine. The old one isn't needed any more.
    pub fn confirm(&self) {
        let _ = fs::remove_file(self.work.join("state"));
        if let Some(lock) = self.lock() {
            self.clean(&lock);
        }
    }

    /// Puts the old version back, for good: `memory` won't have the other one again.
    pub fn back(&self, state: &State, memory: &Memory) -> io::Result<()> {
        // First, or it could go round in circles.
        memory.refuse(state.to);
        step()?;
        let failed = self.work.join("failed");
        let _ = remove(&failed);
        let _ = fs::create_dir(&failed);
        let to = (0..100).map(|i| failed.join(i.to_string())).find(|p| !p.exists()).ok_or_else(|| broken("too much lies around"))?;
        put(&self.aside(state)?, &self.thing, &to)?;
        step()?;
        self.papers_back(state);
        step()?;
        fs::remove_file(self.work.join("state"))
    }

    /// After a swap that was cut short in between.
    fn put_back(&self, state: &State) {
        if let Ok(aside) = self.aside(state)
            && !self.thing.exists()
        {
            let _ = fs::rename(aside, &self.thing);
        }
    }

    fn papers_back(&self, state: &State) {
        let (home, old) = (self.thing.with_file_name(""), self.work.join(&state.old));
        for paper in PAPERS {
            if old.join(paper).is_file() {
                let _ = fs::copy(old.join(paper), home.join(paper));
            }
        }
    }

    /// Removes what we left lying around, as far as it isn't in use. Only what is ours by name.
    pub fn clean(&self, _: &Lock) {
        for entry in fs::read_dir(&self.work).into_iter().flatten().flatten() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if name == "new" || name == "failed" || name.starts_with("old-") || name.starts_with("try-") || name.ends_with(".tmp") {
                let _ = remove(&entry.path());
            }
        }
        // The server keeps notes there. The game has a place of its own for those.
        let only_lock = fs::read_dir(&self.work).is_ok_and(|all| all.flatten().all(|e| e.file_name() == "lock"));
        if only_lock {
            let _ = fs::remove_file(self.work.join("lock"));
            let _ = fs::remove_dir(&self.work);
        }
    }

    /// Starts whatever has the place now, the way this copy was started.
    pub fn command(&self) -> Command {
        let mut command = if cfg!(target_os = "macos") && self.kind == Kind::Game {
            // The way the Finder does it, or macOS would ask this copy instead of that one about
            // the microphone. It lasts as long as the game does.
            let mut open = Command::new("/usr/bin/open");
            open.args(["-n", "-W"]);
            // Not in front of whoever works on this Mac, if it is only being tried in a hidden window.
            #[cfg(feature = "trial")]
            if std::env::args().any(|a| a == "--trial-update") && !std::env::args().any(|a| a == "--show") {
                open.arg("-g");
            }
            open.arg(&self.thing).arg("--args");
            open
        } else {
            Command::new(&self.program)
        };
        command.args(std::env::args_os().skip(1));
        command
    }
}

fn old_name(from: Version, number: u32) -> String {
    if number == 0 { format!("old-{}", from.tag()) } else { format!("old-{}-{number}", from.tag()) }
}

fn remove(path: &Path) -> io::Result<()> {
    let result = if path.is_dir() { fs::remove_dir_all(path) } else { fs::remove_file(path) };
    result.or_else(|e| if e.kind() == io::ErrorKind::NotFound { Ok(()) } else { Err(e) })
}

/// Completely, or not at all.
fn write(path: &Path, text: &str) -> io::Result<()> {
    let fresh = path.with_extension(format!("{}.tmp", std::process::id()));
    let mut file = fs::File::create(&fresh)?;
    io::Write::write_all(&mut file, text.as_bytes())?;
    file.sync_all()?;
    drop(file);
    fs::rename(&fresh, path)?;
    settled(path);
    Ok(())
}

/// The new name of something is on the disk too.
fn settled(path: &Path) {
    #[cfg(unix)]
    if let Some(folder) = path.parent().and_then(|p| fs::File::open(p).ok()) {
        let _ = folder.sync_all();
    }
    let _ = path;
}

/// Virus scanners hold on to new files for a moment.
fn patiently(mut what: impl FnMut() -> io::Result<()>) -> io::Result<()> {
    let mut tries = 0;
    loop {
        match what() {
            Err(e) if cfg!(windows) && e.kind() == io::ErrorKind::PermissionDenied && tries < 15 => {
                tries += 1;
                std::thread::sleep(Duration::from_millis(200));
            }
            result => return result,
        }
    }
}

/// `new` takes the place, and what was there goes to `aside`.
fn put(new: &Path, place: &Path, aside: &Path) -> io::Result<()> {
    #[cfg(target_os = "macos")]
    if place.is_dir() && trade(new, place).is_ok() {
        settled(place);
        step()?;
        // It is where the new one was.
        return fs::rename(new, aside).inspect_err(|_| {
            let _ = trade(new, place);
        });
    }
    // A second name for the old one, and then the new one takes the first in a single step.
    // Windows refuses that for a running program, unless it has another name to live on under.
    if place.is_file() && fs::hard_link(place, aside).is_ok() {
        step()?;
        if patiently(|| fs::rename(new, place)).is_ok() {
            settled(place);
            return Ok(());
        }
        let _ = fs::remove_file(aside);
    }
    put_in_two(new, place, aside)
}

/// For disks that know no links, such as on a USB stick. For a moment there is nothing in place.
fn put_in_two(new: &Path, place: &Path, aside: &Path) -> io::Result<()> {
    if place.exists() {
        patiently(|| fs::rename(place, aside))?;
    }
    step()?;
    patiently(|| fs::rename(new, place)).inspect_err(|_| {
        let _ = fs::rename(aside, place);
    })?;
    settled(place);
    Ok(())
}

/// Two folders change places, in one step.
#[cfg(target_os = "macos")]
fn trade(a: &Path, b: &Path) -> io::Result<()> {
    use std::{ffi::{CString, c_char}, os::unix::ffi::OsStrExt};
    unsafe extern "C" {
        fn renamex_np(from: *const c_char, to: *const c_char, flags: u32) -> i32;
    }
    const RENAME_SWAP: u32 = 2;
    let name = |path: &Path| CString::new(path.as_os_str().as_bytes()).map_err(broken);
    let (a, b) = (name(a)?, name(b)?);
    // SAFETY: both end in a zero, and live until it is done.
    if unsafe { renamex_np(a.as_ptr(), b.as_ptr(), RENAME_SWAP) } == 0 { Ok(()) } else { Err(io::Error::last_os_error()) }
}

/// What a program says to `--version`.
fn say(program: &Path) -> io::Result<String> {
    let mut command = Command::new(program);
    command.arg("--version").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0800_0000); // no window
    let mut child = command.spawn()?;
    let end = Instant::now() + SAY_TIME;
    while child.try_wait()?.is_none() {
        if Instant::now() > end {
            let _ = child.kill();
            let _ = child.wait();
            return Err(broken("it doesn't say its version"));
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    // One line, which fits into the pipe.
    let out = child.wait_with_output()?;
    if !out.status.success() {
        return Err(broken(format!("it doesn't run here ({})", out.status)));
    }
    String::from_utf8(out.stdout).map_err(broken)
}

/// Which release somebody is, from what they say. A trial copy only counts for another.
fn released(said: &str) -> Option<Version> {
    let end = about("");
    let end = end.rsplit_once(", release ")?.1.split_once(',').map_or(String::new(), |e| format!(",{}", e.1));
    let (_, tag) = said.trim().rsplit_once(", release ")?;
    Version::from_tag(tag.strip_suffix(&*end)?)
}

/// What to remember from one time to the next: in the player's folder, or for the server next to it.
#[derive(Clone, Debug)]
pub struct Memory(pub PathBuf);

impl Memory {
    fn get(&self, name: &str) -> Option<Version> {
        let text = fs::read_to_string(&self.0).ok()?;
        text.lines().find_map(|l| Version::from_tag(l.strip_prefix(name)?.strip_prefix(' ')?))
    }

    fn set(&self, name: &str, version: Version) {
        let text = fs::read_to_string(&self.0).unwrap_or_default();
        let others = text.lines().filter(|l| l.split(' ').next() != Some(name)).map(|l| format!("{l}\n")).collect::<String>();
        let _ = self.0.parent().map(fs::create_dir_all);
        if let Err(e) = write(&self.0, &format!("{others}{name} {}\n", version.tag())) {
            eprintln!("Could not write {}: {e}", self.0.display());
        }
    }

    /// Whether to look at a signed release at all: never at an older one than was seen before,
    /// so that nobody can show us an old one as the newest.
    pub fn accepts(&self, version: Version) -> bool {
        let seen = self.get("seen");
        if seen.is_none_or(|s| s < version) {
            self.set("seen", version);
        }
        seen.is_none_or(|s| s <= version)
    }

    /// It didn't run here, so never again.
    pub fn refuse(&self, version: Version) {
        self.set("bad", version);
    }

    pub fn is_bad(&self, version: Version) -> bool {
        self.get("bad") == Some(version)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    thread_local!(pub static STEPS: Cell<u32> = const { Cell::new(u32::MAX) });

    struct Home {
        place: Place,
        memory: Memory,
        folder: PathBuf,
        old: Version,
        new: Version,
    }

    impl Home {
        fn new(name: &str) -> Self {
            let folder = std::env::temp_dir().join(format!("zoomer-place-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&folder);
            fs::create_dir_all(&folder).unwrap();
            let place = Place::at(Kind::Server, folder.join("my server.exe")).unwrap();
            fs::write(&place.thing, "old").unwrap();
            fs::write(folder.join("records.db"), "mine").unwrap();
            for paper in PAPERS {
                fs::write(folder.join(paper), "old").unwrap();
            }
            let v = |t| Version::read(t).unwrap();
            Self { memory: Memory(place.work.join("known")), place, folder, old: v("0.1.0"), new: v("0.2.0") }
        }

        fn staged(&self) -> Staged {
            let folder = self.place.work.join("new").join(self.place.kind.folder());
            fs::create_dir_all(&folder).unwrap();
            fs::write(folder.join(self.place.kind.thing()), "new").unwrap();
            for paper in PAPERS {
                fs::write(folder.join(paper), "new").unwrap();
            }
            Staged { version: self.new, folder }
        }

        fn running(&self) -> Version {
            match &*fs::read_to_string(&self.place.thing).expect("there is a program") {
                "old" => self.old,
                "new" => self.new,
                other => panic!("neither: {other}"),
            }
        }

        fn papers(&self) -> Vec<String> {
            PAPERS.map(|p| fs::read_to_string(self.folder.join(p)).unwrap()).to_vec()
        }

        /// Nothing of the player's was touched, and nothing of ours is left.
        fn is_tidy(&self) {
            let mut names: Vec<_> = fs::read_dir(&self.folder).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
            names.retain(|n| n != "my server-update");
            assert_eq!(names.len(), 5, "{names:?}");
            assert_eq!(fs::read_to_string(self.folder.join("records.db")).unwrap(), "mine");
            for entry in fs::read_dir(&self.place.work).into_iter().flatten().flatten() {
                assert!(["known", "lock"].contains(&&*entry.file_name().to_string_lossy()), "{entry:?}");
            }
        }
    }

    /// Runs it with the power going out after this many steps. False once it gets to the end.
    fn cut(after: u32, what: impl FnOnce()) -> bool {
        STEPS.set(after);
        what();
        let out = STEPS.get() == 0;
        STEPS.set(u32::MAX);
        out
    }

    #[test]
    fn a_power_cut_never_leaves_less_than_one_version() {
        for steps in 0.. {
            let home = Home::new("cut");
            let new = home.staged();
            let more = cut(steps, || {
                let lock = home.place.lock().unwrap();
                let state = State { from: home.old, to: home.new, starts: 0, old: "old-v0.1.0".into() };
                // As in `swap`, but nobody is there to clean up after it.
                if home.place.swap_in(&new, &state).is_ok() {
                    home.place.papers(&state);
                }
                drop(lock);
            });
            let runs = home.running();
            match home.place.begin(runs) {
                Start::Usual => {
                    assert_eq!(runs, home.old, "{steps}");
                    assert_eq!(home.papers(), ["old"; 3], "{steps}");
                }
                Start::Fresh(_) => {
                    assert_eq!(runs, home.new, "{steps}");
                    home.place.confirm();
                    assert_eq!(home.papers(), ["new"; 3], "{steps}");
                }
                other => panic!("{other:?}"),
            }
            home.is_tidy();
            fs::remove_dir_all(&home.folder).unwrap();
            if !more {
                assert!(steps > 5);
                return;
            }
        }
    }

    #[test]
    fn a_version_that_never_gets_anywhere_makes_way_for_the_old_one() {
        for steps in 0.. {
            let home = Home::new("back");
            let lock = home.place.lock().unwrap();
            home.place.swap(&lock, &home.staged(), home.old).unwrap();
            drop(lock);
            assert_eq!((home.running(), home.papers()), (home.new, vec!["new".into(); 3]));
            for _ in 0..MOST_STARTS {
                assert!(matches!(home.place.begin(home.new), Start::Fresh(_)));
            }
            let Start::Hopeless(state) = home.place.begin(home.new) else { panic!() };
            let more = cut(steps, || drop(home.place.back(&state, &home.memory)));
            // Whoever comes next goes on where that ended.
            if home.running() == home.new {
                let Start::Hopeless(state) = home.place.begin(home.new) else { panic!() };
                home.place.back(&state, &home.memory).unwrap();
            }
            assert_eq!(home.place.begin(home.running()), Start::Usual);
            assert_eq!((home.running(), home.papers()), (home.old, vec!["old".into(); 3]));
            assert!(home.memory.is_bad(home.new));
            home.is_tidy();
            fs::remove_dir_all(&home.folder).unwrap();
            if !more {
                assert!(steps > 3);
                return;
            }
        }
    }

    /// The app of the Mac is a folder, which changes places with the new one.
    #[cfg(target_os = "macos")]
    #[test]
    fn an_app_finds_its_way_back_after_any_power_cut() {
        for steps in 0.. {
            let folder = std::env::temp_dir().join(format!("zoomer-place-app-{}", std::process::id()));
            let _ = fs::remove_dir_all(&folder);
            let make = |app: &Path, what: &str| {
                fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
                fs::write(app.join("Contents/MacOS/Zoomer"), what).unwrap();
            };
            let place = Place::at(Kind::Game, folder.join("My game.app/Contents/MacOS/Zoomer")).unwrap();
            let new = Staged { version: Version::read("0.2.0").unwrap(), folder: place.work.join("new/Zoomer") };
            make(&place.thing, "old");
            make(&new.folder.join("Zoomer.app"), "new");
            let state = State { from: Version::read("0.1.0").unwrap(), to: new.version, starts: 0, old: "old-v0.1.0".into() };
            let more = cut(steps, || drop(place.swap_in(&new, &state)));
            if fs::read(&place.program).unwrap() == b"new" {
                // It runs, but not well.
                for _ in 0..MOST_STARTS {
                    assert!(matches!(place.begin(state.to), Start::Fresh(_)), "{steps}");
                }
                let Start::Hopeless(state) = place.begin(state.to) else { panic!() };
                place.back(&state, &Memory(folder.join("known"))).unwrap();
            }
            assert_eq!(fs::read(&place.program).unwrap(), b"old", "{steps}");
            assert_eq!(place.begin(state.from), Start::Usual);
            assert!(!place.work.exists(), "{steps}");
            fs::remove_dir_all(&folder).unwrap();
            if !more {
                assert!(steps > 2);
                return;
            }
        }
    }

    #[test]
    fn works_without_links_too() {
        let home = Home::new("two");
        let aside = home.folder.join("aside");
        let new = home.staged().folder.join(home.place.kind.thing());
        assert!(cut(0, || assert!(put_in_two(&new, &home.place.thing, &aside).is_err())));
        // The one bad moment: the old one waits in the folder, to be started by hand.
        assert!(!home.place.thing.exists() && fs::read(&aside).unwrap() == b"old");
        put_in_two(&new, &home.place.thing, &aside).unwrap();
        assert_eq!(home.running(), home.new);
        // Gone, so it can't be put there, and the old one comes back.
        assert!(put_in_two(&new, &home.place.thing, &home.folder.join("aside 2")).is_err());
        assert_eq!(home.running(), home.new);
        fs::remove_dir_all(&home.folder).unwrap();
    }

    #[test]
    fn a_failed_swap_changes_nothing_and_two_copies_take_turns() {
        let home = Home::new("turns");
        let lock = home.place.lock().unwrap();
        assert!(home.place.lock().is_none());
        // A second copy that starts meanwhile leaves everything alone.
        let new = home.staged();
        assert_eq!(home.place.begin(home.old), Start::Usual);
        assert!(new.folder.exists());
        fs::remove_file(new.folder.join(home.place.kind.thing())).unwrap();
        assert!(home.place.swap(&lock, &new, home.old).is_err());
        assert_eq!((home.running(), home.place.state()), (home.old, None));
        drop(lock);
        assert_eq!(home.place.begin(home.old), Start::Usual);
        home.is_tidy();
        fs::remove_dir_all(&home.folder).unwrap();
    }

    #[test]
    fn an_older_release_is_never_the_newest_again() {
        let home = Home::new("seen");
        let v = |t| Version::read(t).unwrap();
        assert!(home.memory.accepts(v("0.2.0")) && home.memory.accepts(v("0.3.0")) && home.memory.accepts(v("0.3.0")));
        assert!(!home.memory.accepts(v("0.2.0")));
        home.memory.refuse(v("0.3.0"));
        assert!(!home.memory.accepts(v("0.2.9")) && home.memory.is_bad(v("0.3.0")) && !home.memory.is_bad(v("0.4.0")));
        fs::remove_dir_all(&home.folder).unwrap();
    }

    #[test]
    fn only_a_release_counts_as_one() {
        let says = |release: &str| released(&format!("Zoomer 0.2.0, protocol 18, rules 7, commit abc, release {release}\n"));
        let own = if crate::TRIAL { ", TRIAL" } else { "" };
        assert_eq!(says(&format!("v0.2.0{own}")), Version::read("0.2.0"));
        assert_eq!(says(&format!("none{own}")), None);
        if !crate::TRIAL {
            assert_eq!(says("v0.2.0, TRIAL"), None);
        }
    }
}

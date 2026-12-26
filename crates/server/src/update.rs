//! The server renews itself while nobody is there. `crates/update` has what the game shares.
//!
//! 1. A thread looks for a newer release now and then, gets it, unpacks it next to the program
//!    and asks it for its version.
//! 2. Once nobody has been here for a minute, the server stops and swaps the program.
//! 3. The new one is tried on a door that only this computer can reach, with the same settings
//!    and leaderboards. If it isn't well, everything goes back, and that version never gets
//!    another chance.
//! 4. If it is, it takes over. On Unix it becomes this very process, so whoever started or
//!    watches it notices nothing. Windows can't do that, so there the old one stays, does
//!    nothing but wait for the new one, and ends with it.

use std::{
    fs,
    path::PathBuf,
    process::{ExitCode, Stdio},
    sync::{Arc, Mutex},
    thread::sleep,
    time::{Duration, Instant},
};

use server::Door;
use update::{Kind, Lock, Memory, Place, Staged, Start, Version, fetch::Trouble};

/// From one look for a newer version to the next, and at most as much again by chance, so
/// that not all servers ask at once.
const LOOK_EVERY: u64 = 6 * 60 * 60;
const LOOK_FIRST: u64 = 60;
const LOOK_FIRST_SPREAD: u64 = 15 * 60;
/// With large leaderboards the first start of a new version may have a lot to do.
const TRY_TIME: Duration = Duration::from_secs(5 * 60);
/// It has to stay well for this long.
const TRY_WELL: Duration = Duration::from_secs(if update::TRIAL { 2 } else { 5 });
/// After this long the new version is here to stay.
const PROVEN: Duration = Duration::from_secs(if update::TRIAL { 5 } else { 60 });

/// Before the next try, if a new version could not even be put in place.
const PUT_OFF: Duration = Duration::from_secs(24 * 60 * 60);

/// Marks a server that is only being tried, and one that another waits for.
const TRY: &str = "ZOOMER_UPDATE_TRY";
#[cfg(windows)]
const CHILD: &str = "ZOOMER_UPDATE_CHILD";
/// "Start whatever is in my place now", to the one that waits.
#[cfg(windows)]
const AGAIN: u8 = 90;

pub enum Begin {
    Go(Updater),
    /// Another version has taken over, or it is all over.
    Leave(ExitCode),
}

pub struct Updater {
    /// Missing if this copy can't be replaced.
    place: Option<Place>,
    me: Option<Version>,
    boards: Option<PathBuf>,
    /// We are only being tried, by the version before us.
    trying: bool,
    fresh: bool,
    staged: Arc<Mutex<Option<(Staged, Lock)>>>,
}

impl Updater {
    pub fn begin(boards: Option<PathBuf>) -> Begin {
        update::trial_break();
        let trying = std::env::var_os(TRY).is_some();
        let me = update::own();
        let mut all = Self { place: None, me, boards, trying, fresh: false, staged: Arc::default() };
        let (Some(me), false) = (me, trying || in_container()) else { return Begin::Go(all) };
        if let Some(home) = Place::rescue(Kind::Server) {
            println!("the program was missing after a power cut, and is back in its place");
            all.place = Some(home);
            return Begin::Leave(all.launch());
        }
        all.place = Place::of_this(Kind::Server);
        // Even if updates are off by now, what was begun has to come to an end.
        match all.place.as_ref().map(|p| p.begin(me)) {
            Some(Start::Fresh(state)) => {
                println!("this is {me}, which was {} before", state.from);
                all.fresh = true;
            }
            Some(Start::Hopeless(_)) => return Begin::Leave(all.go_back(false)),
            _ => all.drop_backup(),
        }
        Begin::Go(all)
    }

    pub fn is_try(&self) -> bool {
        self.trying
    }

    /// The one that tries us holds the other end. If it is gone, so are we.
    pub async fn end_of_try(&self) {
        let (tell, told) = tokio::sync::oneshot::channel();
        // Not a task of the runtime, which would wait for it at the end.
        std::thread::spawn(move || {
            let _ = std::io::copy(&mut std::io::stdin(), &mut std::io::sink());
            let _ = tell.send(());
        });
        let _ = told.await;
    }

    /// The server runs. From now on we look for newer versions.
    pub fn start(&self, door: &Arc<Door>) {
        if self.trying {
            return;
        }
        let place = self.place.clone();
        if self.fresh && let Some(place) = place.clone() {
            let (backup, boards) = (self.backup(), self.boards.clone());
            std::thread::spawn(move || {
                sleep(PROVEN);
                place.confirm();
                drop_copy(backup, boards.as_ref());
                println!("the new version is here to stay");
            });
        }
        let off = std::env::var("ZOOMER_UPDATE").is_ok_and(|v| matches!(&*v.to_ascii_lowercase(), "off" | "0" | "no" | "false"));
        if off || !update::is_on() {
            println!("updates off{}", if off { "" } else { ": this build knows nobody who may sign them" });
            return;
        }
        let why_not = match &place {
            _ if self.me.is_none() => Some("it was built from the source"),
            None => Some("it can't be replaced from inside"),
            Some(p) if !p.is_open() => Some("its folder can't be written to"),
            Some(_) => None,
        };
        match why_not {
            None => println!("updates on: newer versions are put in place while nobody is here"),
            Some(why) => println!("updates only reported: {why}"),
        }
        let look = Look { place: place.filter(|_| why_not.is_none()), staged: self.staged.clone(), door: door.clone(), told: None };
        if let Err(e) = std::thread::Builder::new().name("updates".into()).spawn(move || look.go_on()) {
            eprintln!("no updates: {e}");
        }
    }

    /// Nobody is here and the server has stopped. Returns only if it is all over.
    pub fn install(&self, had_boards: bool) -> ExitCode {
        let (Some(place), Some(me)) = (&self.place, self.me) else { return ExitCode::FAILURE };
        let Some((staged, lock)) = self.staged.lock().unwrap_or_else(|p| p.into_inner()).take() else {
            // Another server in this folder has replaced it already.
            return self.launch();
        };
        let to = staged.version;
        println!("updating from {me} to {to}");
        if let Err(e) = self.back_up() {
            eprintln!("no update without a copy of the leaderboards: {e}");
            self.drop_backup();
            put_off(place);
            return self.launch();
        }
        if let Err(e) = place.swap(&lock, &staged, me) {
            eprintln!("could not put {to} in place, so {me} stays: {e}");
            self.drop_backup();
            put_off(place);
            return self.launch();
        }
        match self.try_out(place, had_boards) {
            Ok(()) => println!("{to} is well and takes over"),
            Err(why) => {
                eprintln!("{to} doesn't work here, so {me} comes back: {why}");
                return self.go_back(true);
            }
        }
        drop(lock);
        self.launch()
    }

    /// The server couldn't start. If it is a new one, the old one gets its place back.
    pub fn gave_up(&self) -> ExitCode {
        if self.fresh { self.go_back(false) } else { ExitCode::FAILURE }
    }

    /// `tried`: only behind a closed door, so nobody can have put anything on the leaderboards.
    fn go_back(&self, tried: bool) -> ExitCode {
        let Some((place, state)) = self.place.as_ref().and_then(|p| Some((p, p.state()?))) else { return ExitCode::FAILURE };
        if let Err(e) = place.back(&state, &memory(place)) {
            eprintln!("could not go back to {}: {e}", state.from);
            return ExitCode::FAILURE;
        }
        if let Err(e) = self.restore(tried) {
            eprintln!("the leaderboards from before the update are in {:?}, and could not be put back: {e}", self.backup());
        }
        eprintln!("back to {}. {} won't be tried again", state.from, state.to);
        self.launch()
    }

    fn try_out(&self, place: &Place, had_boards: bool) -> Result<(), String> {
        // One that is free right now.
        let port = std::net::TcpListener::bind(("127.0.0.1", 0)).and_then(|l| l.local_addr()).map_err(|e| e.to_string())?.port();
        let mut command = place.command();
        command.env(TRY, "1").env("HOST", "127.0.0.1").env("PORT", port.to_string()).stdin(Stdio::piped());
        let mut child = command.spawn().map_err(|e| e.to_string())?;
        let end = Instant::now() + TRY_TIME;
        let mut well: Option<Instant> = None;
        let result = loop {
            if let Ok(Some(status)) = child.try_wait() {
                break Err(format!("it stopped ({status})"));
            }
            let fine = super::health(port).is_some_and(|said| !had_boards || said.contains("\nboards on\n"));
            well = if fine { well.or_else(|| Some(Instant::now())) } else { None };
            if well.is_some_and(|since| since.elapsed() >= TRY_WELL) {
                break Ok(());
            }
            if Instant::now() > end {
                break Err("it isn't healthy".into());
            }
            sleep(Duration::from_millis(250));
        };
        // Tells it to stop.
        drop(child.stdin.take());
        let end = Instant::now() + Duration::from_secs(15);
        while matches!(child.try_wait(), Ok(None)) && Instant::now() < end {
            sleep(Duration::from_millis(50));
        }
        let _ = child.kill();
        let _ = child.wait();
        result
    }

    /// Lets whatever is in our place take over. Returns when that has ended too.
    fn launch(&self) -> ExitCode {
        let Some(place) = &self.place else { return ExitCode::FAILURE };
        let mut command = place.command();
        command.env_remove(TRY);
        #[cfg(unix)]
        {
            let error = std::os::unix::process::CommandExt::exec(&mut command);
            eprintln!("could not start again: {error}");
            ExitCode::FAILURE
        }
        #[cfg(windows)]
        if std::env::var_os(CHILD).is_some() {
            // Somebody waits for us already.
            ExitCode::from(AGAIN)
        } else {
            command.env(CHILD, "1");
            wait::for_child(command, || place.state().is_some())
        }
    }

    // ------------------------------------------------------ Leaderboards

    /// A newer server may change the file in a way that this one can't read.
    fn backup(&self) -> Option<PathBuf> {
        Some(self.boards.as_ref()?.with_file_name("zoomer-server-update-backup"))
    }

    fn back_up(&self) -> Result<(), String> {
        let (Some(file), Some(to)) = (self.boards.as_ref().filter(|b| b.is_file()), self.backup()) else { return Ok(()) };
        self.drop_backup();
        server::tend(&[file.display().to_string(), "backup".into(), to.display().to_string()]).map(drop)
    }

    fn restore(&self, tried: bool) -> std::io::Result<()> {
        let (Some(file), Some(from)) = (&self.boards, self.backup()) else { return Ok(()) };
        let Some(copy) = file.file_name().map(|n| from.join(n)).filter(|c| c.is_file()) else { return Ok(()) };
        // If the old server can read what is there now, then nothing since is lost.
        if tried || layout(file)? != layout(&copy)? {
            let fresh = file.with_extension("back.tmp");
            fs::copy(&copy, &fresh)?;
            fs::File::options().write(true).open(&fresh)?.sync_all()?;
            // This would belong to the other one.
            let mut journal = file.clone().into_os_string();
            journal.push("-journal");
            let _ = fs::remove_file(journal);
            fs::rename(&fresh, file)?;
        }
        self.drop_backup();
        Ok(())
    }

    fn drop_backup(&self) {
        drop_copy(self.backup(), self.boards.as_ref());
    }
}

/// Nothing but the two files that a backup has, and the folder only if it is empty then.
fn drop_copy(folder: Option<PathBuf>, boards: Option<&PathBuf>) {
    let (Some(folder), Some(name)) = (folder, boards.and_then(|b| b.file_name())) else { return };
    let _ = fs::remove_file(folder.join(name));
    let _ = fs::remove_file(folder.join(identity::FILE));
    let _ = fs::remove_dir(folder);
}

/// The number that SQLite keeps for us at a fixed place of the file.
fn layout(file: &PathBuf) -> std::io::Result<[u8; 4]> {
    use std::io::{Read, Seek, SeekFrom};
    let (mut file, mut number) = (fs::File::open(file)?, [0; 4]);
    file.seek(SeekFrom::Start(60))?;
    file.read_exact(&mut number)?;
    Ok(number)
}

fn memory(place: &Place) -> Memory {
    Memory(place.work().join("known"))
}

/// Something here is in the way, such as a full disk. Without this the server would stop for the same again and again.
fn put_off(place: &Place) {
    // Windows may leave an empty file as old as it was when it is emptied again.
    if let Err(e) = fs::write(place.work().join("put-off"), "later") {
        eprintln!("could not write down that the update has to wait: {e}");
    }
}

fn is_put_off(place: &Place) -> bool {
    let since = fs::metadata(place.work().join("put-off")).and_then(|m| m.modified()).ok();
    since.is_some_and(|at| at.elapsed().is_ok_and(|age| age < PUT_OFF))
}

/// There the image is what gets replaced, from outside.
fn in_container() -> bool {
    let marks = ["/.dockerenv", "/run/.containerenv"];
    let told = ["KUBERNETES_SERVICE_HOST", "container"];
    cfg!(unix) && (std::process::id() == 1 || marks.iter().any(|m| fs::exists(m).unwrap_or(false)) || told.iter().any(|v| std::env::var_os(v).is_some()))
}

fn chance(most: u64) -> u64 {
    let mut bytes = [0; 8];
    // Without it all is as before, only less spread out.
    let _ = getrandom::fill(&mut bytes);
    u64::from_le_bytes(bytes) % most.max(1)
}

/// The thread that looks for newer versions.
struct Look {
    /// Missing if they are only reported.
    place: Option<Place>,
    staged: Arc<Mutex<Option<(Staged, Lock)>>>,
    door: Arc<Door>,
    told: Option<Version>,
}

impl Look {
    fn go_on(mut self) {
        let mut wait = LOOK_FIRST + chance(LOOK_FIRST_SPREAD);
        let mut failures = 0;
        loop {
            sleep(if update::TRIAL { Duration::from_secs(2) } else { Duration::from_secs(wait) });
            wait = LOOK_EVERY + chance(LOOK_EVERY);
            match self.look() {
                Ok(()) => failures = 0,
                Err(Trouble::Missing) => {}
                Err(Trouble::Later(least)) => wait = wait.max(least.as_secs() + chance(LOOK_FIRST_SPREAD)),
                Err(trouble) => {
                    // Sooner than usual at first, as the line may only have been down.
                    failures += 1;
                    eprintln!("updates: {}", trouble.text());
                    wait = wait.min((10 * 60 << failures.min(6)) + chance(LOOK_FIRST_SPREAD));
                }
            }
        }
    }

    fn look(&mut self) -> Result<(), Trouble> {
        let new = update::look()?;
        let (version, now) = (new.version, update::own().unwrap_or(update::built()));
        let Some(place) = &self.place else {
            if version > now && self.told != Some(version) {
                println!("updates: {version} is out, and this is {now}. See {}", update::PAGE);
                self.told = Some(version);
            }
            return Ok(());
        };
        let memory = memory(place);
        if !memory.accepts(version) || version <= now || memory.is_bad(version) || is_put_off(place) {
            return Ok(());
        }
        // Never held for as long as a download takes: once nobody is here the server stops and waits for it.
        let staged = || self.staged.lock().unwrap_or_else(|p| p.into_inner());
        let earlier = staged().as_ref().map(|s| s.0.version);
        if earlier.is_some_and(|v| v >= version) {
            return Ok(());
        }
        // Another server may have it.
        let mut lock = if earlier.is_none() { place.lock() } else { None };
        if earlier.is_none() && lock.is_none() {
            return Ok(());
        }
        if place.state().is_some() {
            // Another server in this folder is just finding out whether it works.
            return Ok(());
        }
        let failed = |e: std::io::Error| Trouble::Failed(format!("{version} can't be used here: {e}"));
        if place.on_disk() == Some(version) {
            // Then an earlier find has nothing to do any more.
            drop(staged().take());
            println!("updates: {version} is in place already, and starts once nobody is here");
        } else {
            let Some(file) = new.file(Kind::Server) else { return Ok(()) };
            println!("updates: getting {version}, {} KB", file.size / 1024);
            let bytes = update::fetch::file(version, file, &mut |_| true)?;
            let mut staged = staged();
            // If an earlier find is gone by now, the server is just stopping to put it in place.
            let Some(lock) = lock.take().or_else(|| staged.take().map(|s| s.1)) else { return Ok(()) };
            *staged = Some((place.stage(&lock, version, &file.name, &bytes).map_err(failed)?, lock));
            println!("updates: {version} is ready, and starts once nobody is here");
        }
        self.door.close_when_empty();
        Ok(())
    }
}

/// The old server on Windows, after a new one has taken over.
#[cfg(windows)]
mod wait {
    use super::*;
    use std::{
        ffi::c_void,
        os::windows::io::AsRawHandle,
        sync::atomic::{AtomicBool, Ordering::Relaxed},
    };

    type Handle = *mut c_void;

    #[repr(C)]
    #[derive(Default)]
    struct Limits {
        times: [i64; 2],
        flags: u32,
        sizes: [usize; 2],
        processes: u32,
        affinity: usize,
        classes: [u32; 2],
        io: [u64; 6],
        memory: [usize; 4],
    }
    const END_WITH_US: u32 = 0x2000;
    const EXTENDED_LIMITS: i32 = 9;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn SetConsoleCtrlHandler(handler: Option<unsafe extern "system" fn(u32) -> i32>, add: i32) -> i32;
        fn CreateJobObjectW(security: *const c_void, name: *const u16) -> Handle;
        fn SetInformationJobObject(job: Handle, class: i32, limits: *const c_void, size: u32) -> i32;
        fn AssignProcessToJobObject(job: Handle, process: Handle) -> i32;
    }

    static TOLD: AtomicBool = AtomicBool::new(false);

    /// The new server hears it too, and we end when it does.
    unsafe extern "system" fn told(what: u32) -> i32 {
        TOLD.store(true, Relaxed);
        // Ctrl+C and Ctrl+Break. If the window closes, there is no time for more.
        i32::from(what < 2)
    }

    /// If somebody kills us, the new one goes as well.
    fn tie(child: &std::process::Child) {
        let limits = Limits { flags: END_WITH_US, ..Default::default() };
        // SAFETY: the shape of JOBOBJECT_EXTENDED_LIMIT_INFORMATION, and a process of ours. The job
        // is never closed by us: it is Windows that does so when we end.
        unsafe {
            let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            if !job.is_null() {
                SetInformationJobObject(job, EXTENDED_LIMITS, (&raw const limits).cast(), size_of::<Limits>() as u32);
                AssignProcessToJobObject(job, child.as_raw_handle());
            }
        }
    }

    /// `unproven`: the new version hasn't run for long yet. It gets another start then, at which
    /// it counts its own tries and makes way for the old one.
    pub fn for_child(mut command: std::process::Command, unproven: impl Fn() -> bool) -> ExitCode {
        // SAFETY: a function that lives as long as we do.
        unsafe { SetConsoleCtrlHandler(Some(told), 1) };
        let mut crashes = 0;
        loop {
            let status = command.spawn().and_then(|mut child| {
                tie(&child);
                child.wait()
            });
            let code = match status {
                Ok(status) => status.code().unwrap_or(1),
                Err(e) => {
                    eprintln!("could not start again: {e}");
                    return ExitCode::FAILURE;
                }
            };
            if TOLD.load(Relaxed) {
                return ExitCode::SUCCESS;
            }
            if code == i32::from(AGAIN) {
                crashes = 0;
                continue;
            }
            if code != 0 && unproven() && crashes < 3 {
                crashes += 1;
                eprintln!("the new version ended with {code}. Once more");
                continue;
            }
            return ExitCode::from(u8::try_from(code).unwrap_or(1));
        }
    }
}

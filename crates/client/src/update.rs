//! A newer version of the game: finding it, asking the player, getting it, and starting again as
//! that one. `crates/update` has what the server shares, and the pages are in `menu`.
//!
//! Looking and getting happen in a thread of their own, and nothing is replaced before the
//! window has closed. Then this copy stays for a moment, to see whether the new one starts. If
//! not, the old one comes back.

use std::{
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU8, Ordering::Relaxed},
        mpsc::{Receiver, Sender, channel},
    },
    time::{Duration, Instant},
};

use bevy::{app::AppExit, prelude::*};
use update::{Kind, Lock, Manifest, Memory, Place, Staged, Start, Version, fetch::Trouble};

use crate::{menu::Menu, net::{Session, Status}, settings::{Screen, Settings}};

/// Soon, as some only open the game for a moment. It happens beside everything else.
const LOOK_AFTER: f32 = 1.0;
const LOOK_AGAIN: f32 = 6.0 * 60.0 * 60.0;
/// After each try in a row that didn't get through. Computers often start faster than their network.
const RETRY: [f32; 4] = [15.0, 60.0, 5.0 * 60.0, 30.0 * 60.0];
/// A new version that has come this far works.
const PROVEN: f32 = 5.0;
/// To see that before the window closes.
const READY_FOR: f32 = 1.5;
/// The first start of a new version makes all its shaders anew.
const START_TIME: Duration = Duration::from_secs(3 * 60);

const TO_MOVE: &str = "macOS runs Zoomer from a copy that can't be changed until you move it. Close the game, drag Zoomer into Applications in the Finder, and open it there. Then it updates by itself.";

#[derive(Clone, Debug, PartialEq)]
pub struct Offer {
    pub version: Version,
    /// Cleaned up, a few lines at most.
    pub news: String,
    /// In bytes.
    pub size: u64,
    /// Why this copy can't be replaced from inside.
    pub by_hand: Option<&'static str>,
}

impl Offer {
    /// It only has to be moved. Another download would be no better off.
    pub fn is_to_move(&self) -> bool {
        self.by_hand == Some(TO_MOVE)
    }

    /// What "not now" was said to. Whoever moves the game after that is asked again.
    pub fn name(&self) -> String {
        format!("{}{}", self.version, if self.is_to_move() { " once moved" } else { "" })
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Step {
    /// As far as we know there is nothing newer.
    #[default]
    Nothing,
    Looking,
    Out(Offer),
    /// How much of it is here, in percent.
    Getting(Version, u8),
    Ready(Version),
    Failed(String),
}

impl Step {
    /// Whether to look by itself. After trouble too, or one bad moment would keep the next version away until the game
    /// is started again.
    fn looks(&self) -> bool {
        matches!(self, Step::Nothing | Step::Failed(_))
    }

    /// What there is to say when something didn't work.
    fn after(&self, trouble: &Trouble) -> Self {
        match (self, trouble) {
            // That was on its way, and somebody is waiting for it.
            (Step::Getting(..), Trouble::Missing) => Step::Failed("That version can't be downloaded any more. Try again later.".into()),
            // Without the line to GitHub one can still play.
            (Step::Nothing, _) | (_, Trouble::Missing) => Step::Nothing,
            _ => Step::Failed(trouble.text()),
        }
    }
}

enum News {
    Found(Option<(Manifest, Offer)>),
    Ready(Version),
    Trouble(Trouble),
}

#[derive(Resource)]
pub struct Updates {
    pub step: Step,
    /// In automated runs nothing is looked for.
    on: bool,
    place: Option<Place>,
    memory: Option<Memory>,
    /// What was found last.
    found: Option<(Manifest, Offer)>,
    news: Mutex<Option<Receiver<News>>>,
    percent: Arc<AtomicU8>,
    stop: Arc<AtomicBool>,
    after: Arc<After>,
    /// Somebody waits for what comes of looking. Otherwise trouble is nobody's business.
    waited: bool,
    next_look: f32,
    /// How often in a row looking didn't work.
    missed: usize,
    ready_for: f32,
    ran: f32,
}

/// What is left to do once the window has closed.
#[derive(Default)]
pub struct After {
    place: Option<Place>,
    memory: Option<Memory>,
    ready: Mutex<Option<(Staged, Lock)>>,
    restart: AtomicBool,
    /// This version is new here, and hasn't shown yet that it runs.
    fresh: AtomicBool,
}

impl Updates {
    /// Before anything is opened. None if another version has taken over.
    pub fn begin(folder: Option<PathBuf>, on: bool) -> Option<Self> {
        let me = update::own();
        let memory = folder.map(|f| Memory(f.join("updates.txt")));
        let (mut place, mut fresh) = (None, false);
        if let (true, Some(me), Some(memory)) = (on, me, &memory) {
            update::trial_break();
            if let Some(home) = Place::rescue(Kind::Game) {
                println!("The game was missing after a power cut, and is back in its place");
                return start(&home).is_none().then(|| Self::with(Some(home), Some(memory.clone()), false, on));
            }
            place = Place::of_this(Kind::Game);
            match place.as_ref().map(|p| p.begin(me)) {
                Some(Start::Fresh(state)) => {
                    println!("This is {me}, which was {} before", state.from);
                    fresh = true;
                }
                Some(Start::Hopeless(state)) => {
                    eprintln!("{me} didn't get anywhere, so {} comes back", state.from);
                    let home = place.as_ref().expect("it has a state");
                    match home.back(&state, memory) {
                        Ok(()) if start(home).is_some() => return None,
                        Ok(()) => {}
                        Err(e) => eprintln!("It could not: {e}"),
                    }
                }
                _ => {}
            }
        }
        Some(Self::with(place, memory, fresh, on))
    }

    fn with(place: Option<Place>, memory: Option<Memory>, fresh: bool, on: bool) -> Self {
        let after = After { place: place.clone(), memory: memory.clone(), fresh: fresh.into(), ..default() };
        Self {
            step: default(),
            on: on && update::is_on(),
            place,
            memory,
            found: None,
            news: default(),
            percent: default(),
            stop: default(),
            after: after.into(),
            waited: false,
            next_look: LOOK_AFTER,
            missed: 0,
            ready_for: 0.0,
            ran: 0.0,
        }
    }

    pub fn after(&self) -> Arc<After> {
        self.after.clone()
    }

    pub fn is_on(&self) -> bool {
        self.on
    }

    /// The version that runs.
    pub fn now(&self) -> Version {
        update::own().unwrap_or(update::built())
    }

    /// For the main menu, if there is something to say.
    pub fn short(&self) -> Option<String> {
        match &self.step {
            Step::Out(offer) => Some(format!("Update to {}", offer.version)),
            Step::Getting(version, percent) => Some(format!("Getting {version}: {percent}%")),
            Step::Ready(version) => Some(format!("Start {version}")),
            Step::Failed(_) => Some("Update".into()),
            Step::Nothing | Step::Looking => None,
        }
    }

    /// Whether to bring it up. Only once for each version.
    pub fn asks(&self, settings: &Settings) -> bool {
        matches!(&self.step, Step::Out(offer) if settings.updates && settings.not_now != offer.name())
    }

    /// The player wants to know.
    pub fn ask(&mut self) {
        if matches!(self.step, Step::Nothing | Step::Failed(_)) {
            self.look(true);
        }
    }

    fn look(&mut self, waited: bool) {
        if !self.on {
            return;
        }
        self.waited = waited;
        if waited {
            self.step = Step::Looking;
        }
        let (place, memory, now) = (self.place.clone(), self.memory.clone(), self.now());
        self.work(move |tell| {
            let found = update::look().map(|new| find(new, now, place, memory));
            let _ = tell.send(found.map_or_else(News::Trouble, News::Found));
        });
    }

    /// Gets it, or starts it if it is here already.
    pub fn take(&mut self) {
        if let Step::Ready(_) = self.step {
            self.ready_for = READY_FOR;
            return;
        }
        let (Step::Out(offer), Some((new, _)), Some(place)) = (&self.step, self.found.clone(), self.place.clone()) else { return };
        if offer.by_hand.is_some() {
            return;
        }
        self.percent.store(0, Relaxed);
        // One of its own, so that an earlier try stays stopped.
        self.stop = default();
        self.step = Step::Getting(new.version, 0);
        self.ready_for = 0.0;
        let (percent, stop, after) = (self.percent.clone(), self.stop.clone(), self.after.clone());
        self.work(move |tell| {
            let version = new.version;
            let _ = tell.send(match get(&place, &new, &percent, &stop) {
                Ok(ready) => {
                    *after.ready.lock().unwrap() = ready;
                    News::Ready(version)
                }
                Err(trouble) => News::Trouble(trouble),
            });
        });
    }

    pub fn stop(&mut self) {
        self.stop.store(true, Relaxed);
    }

    fn work(&mut self, what: impl FnOnce(Sender<News>) + Send + 'static) {
        let (tell, news) = channel();
        *self.news.get_mut().unwrap() = Some(news);
        if let Err(e) = std::thread::Builder::new().name("updates".into()).spawn(move || what(tell)) {
            eprintln!("No updates: {e}");
        }
    }

    /// For automated runs.
    pub fn pretend(&mut self, step: Step) {
        if let Step::Getting(_, percent) = step {
            self.percent.store(percent, Relaxed);
        }
        (self.step, self.on) = (step, true);
        self.next_look = f32::MAX;
    }
}

/// Whether this release is something for us.
fn find(new: Manifest, now: Version, place: Option<Place>, memory: Option<Memory>) -> Option<(Manifest, Offer)> {
    let version = new.version;
    if memory.as_ref().is_some_and(|m| !m.accepts(version)) || version <= now {
        return None;
    }
    let file = new.file(Kind::Game);
    let by_hand = if update::own().is_none() {
        Some("This copy was built from the source, so it doesn't replace itself.")
    } else if memory.is_none_or(|m| m.is_bad(version)) {
        Some("It didn't start on this computer, so you have the version from before again. You can still try it by hand.")
    } else if file.is_none() {
        Some("There is no download of it for this kind of computer.")
    } else if place.is_none() && Place::is_strayed() {
        Some(TO_MOVE)
    } else if place.is_none_or(|p| !p.is_open()) {
        Some("The game can't change anything in the folder it is in, so please put the new one there by hand.")
    } else {
        None
    };
    let offer = Offer { version, news: new.news.clone(), size: file.map_or(0, |f| f.size), by_hand };
    Some((new, offer))
}

/// None if another copy has put it in place already.
fn get(place: &Place, new: &Manifest, percent: &AtomicU8, stop: &AtomicBool) -> Result<Option<(Staged, Lock)>, Trouble> {
    let busy = || Trouble::Failed("Another copy of the game is updating it right now.".into());
    let failed = |e: std::io::Error| Trouble::Failed(format!("The new version can't be used here: {e}."));
    let lock = place.lock().ok_or_else(busy)?;
    if place.state().is_some() {
        return Err(busy());
    }
    if place.on_disk() == Some(new.version) {
        return Ok(None);
    }
    let file = new.file(Kind::Game).ok_or(Trouble::Missing)?;
    let bytes = update::fetch::file(new.version, file, &mut |so_far| {
        percent.store((so_far * 100 / file.size.max(1)) as u8, Relaxed);
        !stop.load(Relaxed)
    })?;
    let staged = place.stage(&lock, new.version, &file.name, &bytes).map_err(failed)?;
    if stop.load(Relaxed) {
        return Err(Trouble::Stopped);
    }
    Ok(Some((staged, lock)))
}

pub fn plugin(app: &mut App) {
    app.add_systems(Update, run.before(crate::menu::drive));
}

fn run(
    mut updates: ResMut<Updates>,
    settings: Res<Settings>,
    menu: Res<Menu>,
    screen: Res<State<Screen>>,
    session: Res<Session>,
    time: Res<Time<Real>>,
    mut exit: MessageWriter<AppExit>,
) {
    let dt = time.delta_secs();
    // The page is only drawn again if something on it is new.
    let u = updates.bypass_change_detection();
    if u.after.fresh.load(Relaxed) {
        u.ran += dt.min(0.5);
        if u.ran > PROVEN {
            let after = u.after();
            after.fresh.store(false, Relaxed);
            std::thread::spawn(move || after.confirm());
        }
    }
    // Never during a round. It can wait for the menu.
    let at_rest = *screen.get() != Screen::Playing && session.status == Status::Offline;
    u.next_look -= dt;
    if u.on && settings.updates && at_rest && u.next_look <= 0.0 && u.step.looks() {
        u.next_look = LOOK_AGAIN;
        u.look(false);
    }
    let news = u.news.get_mut().unwrap().as_ref().and_then(|n| n.try_recv().ok());
    match news {
        Some(News::Found(found)) => {
            u.missed = 0;
            if let Some((_, offer)) = &found {
                println!("Updates: {} is out. {}", offer.version, offer.by_hand.unwrap_or_default());
            }
            u.step = found.as_ref().map_or(Step::Nothing, |f| Step::Out(f.1.clone()));
            u.found = found;
        }
        Some(News::Ready(version)) => (u.step, u.ready_for) = (Step::Ready(version), 0.0),
        Some(News::Trouble(Trouble::Stopped)) => {
            u.step = u.found.as_ref().map_or(Step::Nothing, |f| Step::Out(f.1.clone()));
        }
        Some(News::Trouble(trouble)) => {
            let step = u.step.after(&trouble);
            if trouble != Trouble::Missing || step != Step::Nothing {
                eprintln!("Updates: {}", trouble.text());
            }
            let soon = RETRY[u.missed.min(RETRY.len() - 1)];
            (u.missed, u.next_look) = match &trouble {
                // We got through, and there is nothing for us.
                Trouble::Missing => (0, LOOK_AGAIN),
                Trouble::Later(wait) => (u.missed + 1, wait.as_secs_f32().max(soon)),
                _ => (u.missed + 1, soon),
            };
            u.step = step;
        }
        None => {}
    }
    if let Step::Getting(_, percent) = &mut u.step {
        *percent = u.percent.load(Relaxed);
    }
    // By itself only if the player is watching it.
    if let Step::Ready(_) = u.step
        && at_rest
        && menu.shows_update()
        && !menu.automated
    {
        u.ready_for += dt;
        if u.ready_for > READY_FOR {
            u.after.restart.store(true, Relaxed);
            u.ready_for = f32::MIN;
            exit.write(AppExit::Success);
        }
    }
    #[cfg(feature = "trial")]
    trial(u, &mut exit);
}

/// Says yes to everything.
#[cfg(feature = "trial")]
fn trial(u: &mut Updates, exit: &mut MessageWriter<AppExit>) {
    if !std::env::args().any(|a| a == "--trial-update") {
        return;
    }
    match &u.step {
        Step::Out(offer) if offer.by_hand.is_none() => u.take(),
        Step::Out(offer) => {
            println!("Trial: by hand, as {:?}", offer.by_hand);
            exit.write(AppExit::Success);
        }
        Step::Ready(version) => {
            println!("Trial: starting {version}");
            u.after.restart.store(true, Relaxed);
            exit.write(AppExit::Success);
        }
        Step::Failed(why) => {
            println!("Trial: failed, {why}");
            exit.write(AppExit::error());
        }
        // Long enough to look, and to find out that this is a good version. Not while it tries again.
        Step::Nothing if u.ran > PROVEN + 1.0 || u.missed == 0 && u.next_look < LOOK_AGAIN - 8.0 && u.next_look > 10.0 => {
            println!("Trial: all is well with {}", u.now());
            exit.write(AppExit::Success);
        }
        _ => {}
    }
}

/// None if nothing can be started.
fn start(place: &Place) -> Option<std::process::Child> {
    let spawn = || place.command().spawn();
    #[cfg(feature = "player")]
    let child = crate::log_file::apart(spawn);
    #[cfg(not(feature = "player"))]
    let child = spawn();
    child.inspect_err(|e| eprintln!("Could not start the game again: {e}")).ok()
}

impl After {
    fn confirm(&self) {
        if let Some(place) = &self.place {
            place.confirm();
            println!("The new version works");
        }
    }

    /// The window is gone. `well`: because somebody wanted that.
    pub fn act(&self, well: bool) {
        if well && self.fresh.load(Relaxed) {
            self.confirm();
        }
        let restart = self.restart.load(Relaxed);
        let ready = self.ready.lock().unwrap_or_else(|p| p.into_inner()).take();
        let (Some(place), Some(memory), Some(me), true) = (&self.place, &self.memory, update::own(), well) else { return };
        let Some((staged, lock)) = ready else {
            // Another copy was quicker, so there is nothing to put in place.
            if restart {
                start(place);
            }
            return;
        };
        // Also if the player has quit: they said yes, and find the new one next time.
        println!("Updating from {me} to {}", staged.version);
        let state = match place.swap(&lock, &staged, me) {
            Ok(state) => state,
            Err(e) => {
                eprintln!("The new version could not be put in place: {e}");
                if restart {
                    start(place);
                }
                return;
            }
        };
        if !restart {
            return;
        }
        let end = Instant::now() + START_TIME;
        if let Some(mut child) = start(place) {
            loop {
                let over = !matches!(child.try_wait(), Ok(None));
                // The new one takes this away once it runs.
                if place.state().is_none() || !over && Instant::now() > end {
                    return;
                }
                if over {
                    break;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        }
        eprintln!("{} didn't start, so {me} comes back", staged.version);
        match place.back(&state, memory) {
            Ok(()) => drop(lock),
            Err(e) => return eprintln!("It could not: {e}"),
        }
        start(place);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_download_that_is_gone_says_so_and_no_trouble_lasts_for_good() {
        let getting = Step::Getting(update::built(), 40);
        for trouble in [Trouble::Missing, Trouble::Later(default()), Trouble::Failed("No line.".into())] {
            let step = getting.after(&trouble);
            assert!(matches!(step, Step::Failed(_)) && step.looks(), "{trouble:?}");
            // Nobody has asked.
            assert_eq!(Step::Nothing.after(&trouble), Step::Nothing);
        }
        assert!(!getting.looks());
    }
}

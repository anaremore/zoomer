//! What the leaderboards keep on disk: one SQLite file, which survives a crash or a power
//! cut in the middle of writing. Everything in it has a limit, so it never outgrows its disk.
//!
//! Nothing here knows an address of anybody.

use std::{cell::RefCell, collections::HashMap, path::Path, sync::Arc};

use identity::{
    Id,
    boards::{Card, Shown, Week},
};
use protocol::{Board, Class, Listing, MAX_ROWS, Mode, Place, Query, Row, When, Who};
use rusqlite::{Connection, ErrorCode, OpenFlags, OptionalExtension, Transaction, params};
use sim::{CarKind, Outcome};

use crate::friends::{Change, KEPT_FOR, Kept, MOST};

/// How the tables look. Raise it with a step in `open` that changes older files.
const LAYOUT: i64 = 2;
/// Rounds are taken for this many weeks after their own, and so long its board stays.
pub const WEEKS: u32 = 8;
/// Results kept of one board for a week, and of all older ones together. As many of cars as of
/// motorcycles, or the faster ones would push the others off.
const KEEP: u32 = 300;
const KEEP_OLD: u32 = 1000;
/// The same for boards of older rules, which nothing is added to any more.
const KEEP_PAST: u32 = 100;
/// The best of this week, the last one and of all time can be watched.
const WATCHED: usize = 10;
/// Traces kept of one board for a week, which is far more than can be watched.
const TRACES: u32 = 100;
/// Bytes of rounds for watching, all together.
const REPLAYS: i64 = 256 << 20;
/// Hard limit for the file, in pages of 4 kB: 768 MB. Then nothing new is taken.
pub const PAGES: u32 = 768 << 8;
/// Whoever leaves the boards can change their mind for this long, in seconds.
const REGRET: u64 = 7 * 24 * 60 * 60;
const YEAR: u64 = 365 * 24 * 60 * 60;

const TABLES: &str = "
CREATE TABLE players(
    id BLOB PRIMARY KEY, name TEXT NOT NULL, shown INTEGER NOT NULL, at INTEGER NOT NULL,
    struck INTEGER NOT NULL DEFAULT 0
) WITHOUT ROWID;
CREATE TABLE runs(
    number INTEGER PRIMARY KEY AUTOINCREMENT, board INTEGER NOT NULL, week INTEGER NOT NULL,
    car INTEGER NOT NULL, player BLOB NOT NULL REFERENCES players(id), score INTEGER NOT NULL,
    ticks INTEGER NOT NULL, strokes INTEGER NOT NULL, style INTEGER NOT NULL, at INTEGER NOT NULL,
    digest BLOB UNIQUE
);
CREATE INDEX by_board ON runs(board, week, score);
CREATE INDEX by_player ON runs(player, board, car);
CREATE TABLE replays(
    run INTEGER PRIMARY KEY REFERENCES runs(number) ON DELETE CASCADE, signed BLOB NOT NULL
);
CREATE TABLE traces(
    board INTEGER NOT NULL, week INTEGER NOT NULL, player BLOB NOT NULL, trace BLOB NOT NULL
);
CREATE INDEX by_week ON traces(board, week);
CREATE TABLE weeks(number INTEGER PRIMARY KEY, root BLOB NOT NULL);
CREATE TABLE struck(digest BLOB PRIMARY KEY, at INTEGER NOT NULL) WITHOUT ROWID;
";

/// New in layout 2: what players write to friends who aren't here. See `friends::letters`,
/// which decides what is kept.
const LETTERS: &str = "
CREATE TABLE letters(
    writer BLOB NOT NULL, reader BLOB NOT NULL, number BLOB NOT NULL, signed BLOB NOT NULL,
    at INTEGER NOT NULL, PRIMARY KEY(writer, reader)
);
";

#[derive(Debug)]
pub enum Trouble {
    /// A full disk, or somebody else is writing. May pass.
    Later(rusqlite::Error),
    /// The file is damaged, or none of ours. Needs a person.
    Broken(String),
}

impl From<rusqlite::Error> for Trouble {
    fn from(e: rusqlite::Error) -> Self {
        match e.sqlite_error_code() {
            Some(ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase) => Trouble::Broken(e.to_string()),
            _ => Trouble::Later(e),
        }
    }
}

impl std::fmt::Display for Trouble {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Trouble::Later(e) => write!(f, "{e}"),
            Trouble::Broken(what) => write!(f, "{what}"),
        }
    }
}

type Result<T> = std::result::Result<T, Trouble>;

/// A result to be kept.
pub struct Run {
    pub board: Board,
    pub week: u32,
    pub car: u8,
    pub claim: Outcome,
    pub player: Id,
    pub card: Card,
    pub at: u64,
    /// Of rounds that were played alone.
    pub proof: Option<Proof>,
}

pub struct Proof {
    /// Of the round without its signature. The same round never counts twice.
    pub digest: [u8; 32],
    pub signed: Vec<u8>,
    /// Where the car was, four times a second. See `is_copy`.
    pub trace: Vec<u8>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Added {
    /// Whether it is the player's best with this car this week.
    Counts { best: bool, week: Place, always: Place },
    Copy,
    Struck,
}

pub struct Store {
    db: Connection,
    /// Boards that were looked at since anything last changed, and what the file was then.
    seen: RefCell<(State, HashMap<Asked, Ranked>)>,
    /// The replays take up no more bytes than this. Adding them all up goes through the
    /// whole table, so that only happens when this says there may be too many.
    replays: i64,
}

type Asked = (i64, When, Class);
type Ranked = Arc<Vec<(Id, Row)>>;
/// Counts what we changed, and what another program did.
type State = (u64, i64);

/// Boards kept at once.
const SEEN: usize = 16;

/// All that makes a board, in one number. Newer rules sort after older ones.
fn pack(b: &Board) -> i64 {
    let race = i64::from(b.mode == Mode::Race);
    let small = [i64::from(b.solo), b.road.into(), race, b.density.into(), b.damage.into(), b.weather.into()];
    small.iter().fold(i64::from(b.rules), |all, n| all << 4 | n)
}

fn unpack(n: i64) -> Board {
    let at = |place: u32| (n >> (4 * place) & 15) as u8;
    Board {
        solo: at(5) == 1,
        rules: rules(n),
        road: at(4),
        mode: if at(3) == 1 { Mode::Race } else { Mode::Golf },
        density: at(2),
        damage: at(1),
        weather: at(0),
    }
}

fn rules(board: i64) -> u16 {
    (board >> 24) as u16
}

/// The condition for results of this class. The file only knows the number of the vehicle, so what
/// was saved before there were classes is in the right one too.
fn among(class: Class) -> String {
    if let Class::One(car) = class {
        return format!("car = {car}");
    }
    let bikes: Vec<_> = CarKind::EVERY.iter().filter(|c| c.is_bike()).map(|c| c.index().to_string()).collect();
    format!("car {}IN ({})", if class == Class::Bikes { "" } else { "NOT " }, bikes.join(", "))
}

/// The first board of the rules of today, for cars and for motorcycles.
const THIS_RULES: [i64; 2] = [(sim::RULES as i64) << 24, (sim::BIKE_RULES as i64) << 24];

/// So many steps of a trace there are in each second. Between fewer the way from one to the next is not straight enough.
pub const MARKS: u32 = 4;
const EACH: usize = MARKS as usize;
/// `is_copy` looks between two steps at so many places.
const PARTS: i32 = 10;
/// How much sooner or later than somebody else the same round may have been driven, in such places: 5 seconds.
const LAGS: i32 = 5 * MARKS as i32 * PARTS;
/// Whoever steers less than this many seconds shows no hand of their own. Flat out in a lane is the same for everyone.
const STEERED: usize = 10;
/// Moving this many cm to a side within a second is steering.
const STEERS: i32 = 50;

/// One step of a trace: across the road in cm, and along it in 10 cm.
pub fn mark(car: &sim::Car) -> [u8; 4] {
    let x = (car.x * 100.0) as i16;
    let s = ((car.s + 400.0) * 10.0) as u16;
    let (x, s) = (x.to_le_bytes(), s.to_le_bytes());
    [x[0], x[1], s[0], s[1]]
}

type Trace = Vec<(i32, i32)>;

fn read(trace: &[u8]) -> Trace {
    trace.chunks_exact(4).map(|m| (i16::from_le_bytes([m[0], m[1]]).into(), u16::from_le_bytes([m[2], m[3]]).into())).collect()
}

/// At which steps of a trace somebody steered.
fn steered(trace: &Trace) -> Vec<bool> {
    (0..trace.len()).map(|i| i >= EACH && (trace[i].0 - trace[i - EACH].0).abs() > STEERS).collect()
}

/// How close to each other two rounds are the same, across the road in cm.
/// Nobody drives through traffic like somebody else to within a hand's breadth for a whole round. On an
/// empty road the best line is much the same for everyone, so it takes half of that there.
fn hand(density: u8) -> i32 {
    if density == sim::NO_TRAFFIC { 15 } else { 30 }
}

/// And how close if only half of a round is the same. Hardly any two drivers come that near for so long.
const SAME: i32 = 5;

/// Whether two rounds are really the same one, perhaps begun a little later. Everybody can get the round
/// behind a top record, change a little of it, and sign it as their own.
/// `steers` belongs to `new`.
fn is_copy(old: &Trace, new: &Trace, steers: &[bool], hand: i32) -> bool {
    let (turns, rest): (Vec<usize>, Vec<usize>) = (0..new.len()).partition(|i| steers[*i]);
    if turns.len() < STEERED * EACH {
        return false;
    }
    let all: Vec<_> = (0..new.len()).collect();
    // One in ten may differ, of the whole round and of its turns.
    let (most, most_turns) = (old.len().max(new.len()) / 10, turns.len() / 10);
    (-LAGS..=LAGS).any(|lag| {
        let differs = |i: usize, hand: i32| {
            let place = i as i32 * PARTS + lag;
            // Before the beginning there is nothing.
            let step = |place: i32| usize::try_from(place.div_euclid(PARTS)).ok().and_then(|step| old.get(step));
            let part = place.rem_euclid(PARTS);
            !step(place).zip(step(place + PARTS - 1)).is_some_and(|(a, b)| {
                let between = |a: i32, b: i32| (a * (PARTS - part) + b * part) / PARTS;
                (between(a.0, b.0) - new[i].0).abs() <= hand && (between(a.1, b.1) - new[i].1).abs() <= 15
            })
        };
        // The turns first: they tell two rounds apart soonest, however long both stand still somewhere.
        // And from the end, as all beginnings are alike.
        let few = |marks: &[usize], most: usize| {
            let missed = marks.iter().rev().filter(|i| differs(**i, hand)).take(most + 1).count();
            (missed <= most).then_some(missed)
        };
        let whole = || few(&turns, most_turns).is_some_and(|missed| missed <= most && few(&rest, most - missed).is_some());
        // Or only half of it, with nothing different in between. That half has the middle in it.
        let half = |marks: &[usize]| {
            let (before, after) = marks.split_at(marks.partition_point(|i| *i < new.len() / 2));
            let from = before.iter().rev().find(|i| differs(**i, SAME)).map_or(0, |i| i + 1);
            let to = after.iter().find(|i| differs(**i, SAME)).map_or(new.len(), |i| *i);
            (to - from) * 2 >= new.len() && turns.iter().filter(|i| (from..to).contains(i)).count() >= STEERED * EACH
        };
        whole() || half(&turns) && half(&all)
    })
}

#[cfg(test)]
pub fn is_same(old: &[u8], new: &[u8], density: u8) -> bool {
    let new = read(new);
    is_copy(&read(old), &new, &steered(&new), hand(density))
}

#[cfg(test)]
pub fn is_known_again(trace: &[u8]) -> bool {
    is_same(trace, trace, 0)
}

impl Store {
    /// Opens the file or makes a new one. One that is damaged is left as it is, since it may
    /// be the only copy.
    pub fn open(path: &Path, pages: u32) -> Result<Self> {
        let flags = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_CREATE | OpenFlags::SQLITE_OPEN_NO_MUTEX;
        let mut db = Connection::open_with_flags(path, flags)?;
        db.busy_timeout(std::time::Duration::from_secs(3))?;
        // One file, also on disks that can't share memory, and safely written before
        // anybody hears that it counts.
        db.pragma_update(None, "journal_mode", "TRUNCATE")?;
        db.pragma_update(None, "synchronous", "FULL")?;
        db.pragma_update(None, "foreign_keys", true)?;
        db.pragma_update(None, "trusted_schema", false)?;
        db.pragma_update(None, "cell_size_check", true)?;
        db.pragma_update(None, "max_page_count", pages)?;
        let health: String = db.query_row("PRAGMA quick_check(1)", [], |r| r.get(0))?;
        if health != "ok" {
            return Err(Trouble::Broken(health));
        }
        let layout: i64 = db.pragma_query_value(None, "user_version", |r| r.get(0))?;
        let tables: i64 = db.query_row("SELECT count(*) FROM sqlite_schema", [], |r| r.get(0))?;
        match layout {
            LAYOUT => {}
            0 if tables == 0 => {
                let new = db.transaction()?;
                new.execute_batch(TABLES)?;
                new.execute_batch(LETTERS)?;
                new.pragma_update(None, "user_version", LAYOUT)?;
                new.commit()?;
            }
            1 => {
                let more = db.transaction()?;
                more.execute_batch(LETTERS)?;
                more.pragma_update(None, "user_version", LAYOUT)?;
                more.commit()?;
            }
            0 => return Err(Trouble::Broken("this file belongs to another program".into())),
            _ => return Err(Trouble::Broken("this file was made by a newer server".into())),
        }
        // Not known yet, so the first round adds them up.
        Ok(Self { db, seen: RefCell::default(), replays: i64::MAX })
    }

    /// Without waiting for the disk each time, for tests that keep hundreds of rounds.
    #[cfg(test)]
    pub fn in_a_hurry(self) -> Self {
        self.db.pragma_update(None, "synchronous", "OFF").unwrap();
        self
    }

    /// The layout of this week, made up now if it has just begun.
    pub fn week(&mut self, number: u32, fresh: [u8; 16]) -> Result<Week> {
        self.db.execute("INSERT OR IGNORE INTO weeks(number, root) VALUES(?1, ?2)", params![number, fresh])?;
        let root = self.db.query_row("SELECT root FROM weeks WHERE number = ?1", [number], |r| r.get(0))?;
        Ok(Week { number, root })
    }

    /// Those that rounds are still taken for, the newest first.
    pub fn open_weeks(&self, now: u32) -> Result<Vec<Week>> {
        let mut find = self.db.prepare_cached("SELECT number, root FROM weeks WHERE number BETWEEN ?1 AND ?2 ORDER BY number DESC")?;
        let weeks = find.query_map([now.saturating_sub(WEEKS), now], |r| Ok(Week { number: r.get(0)?, root: r.get(1)? }))?;
        Ok(weeks.collect::<rusqlite::Result<_>>()?)
    }

    /// Everyone on a board, the best first. Only the best of each player.
    fn ranking(db: &Connection, board: i64, when: When, class: Class) -> Result<Vec<(Id, Row)>> {
        let mut find = db.prepare_cached(&format!(
            "SELECT r.number, r.player, r.car, min(r.score) AS best, r.ticks, r.strokes, r.style, p.name, p.shown,
                    EXISTS(SELECT 1 FROM replays WHERE run = r.number)
             FROM runs r JOIN players p ON p.id = r.player
             WHERE r.board = ?1 AND r.week BETWEEN ?2 AND ?3 AND r.{} AND p.shown < 2 AND p.struck = 0
             GROUP BY r.player ORDER BY best, r.number",
            among(class),
        ))?;
        let (from, to) = match when {
            When::Always => (0, u32::MAX),
            When::Week(week) => (week, week),
        };
        let mut rank = 0;
        let rows = find.query_map(params![board, from, to], |r| {
            rank += 1;
            let id = Id(r.get(1)?);
            let named = r.get::<_, u8>(8)? == Shown::Name as u8;
            let row = Row {
                rank,
                number: r.get::<_, i64>(0)? as u64,
                name: if named { r.get(7)? } else { String::new() },
                tag: if named { id.tag() } else { [0; 4] },
                car: r.get(2)?,
                ticks: r.get(4)?,
                strokes: r.get(5)?,
                style_strokes: r.get(6)?,
                replay: r.get(9)?,
                you: false,
            };
            Ok((id, row))
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn place(db: &Connection, board: i64, when: When, class: Class, player: Id) -> Result<Place> {
        let all = Self::ranking(db, board, when, class)?;
        Ok(all.iter().find(|r| r.0 == player).map(|r| (r.1.rank, all.len() as u32)))
    }

    fn places(db: &Connection, board: i64, week: u32, car: u8, player: Id, best: bool) -> Result<Added> {
        let place = |when| Self::place(db, board, when, Class::of(car), player);
        Ok(Added::Counts { best, week: place(When::Week(week))?, always: place(When::Always)? })
    }

    /// The same board is asked for again and again, and hardly ever changes in between.
    fn ranked(&self, board: i64, when: When, class: Class) -> Result<Ranked> {
        let now = (self.db.total_changes(), self.db.pragma_query_value(None, "data_version", |r| r.get(0))?);
        let (state, seen) = &mut *self.seen.borrow_mut();
        if *state != now || seen.len() >= SEEN {
            (*state, *seen) = (now, HashMap::new());
        }
        if let Some(all) = seen.get(&(board, when, class)) {
            return Ok(all.clone());
        }
        let all = Arc::new(Self::ranking(&self.db, board, when, class)?);
        seen.insert((board, when, class), all.clone());
        Ok(all)
    }

    /// With `query.friends`, only of those and of whoever asks. Which row is that of a
    /// friend who hides their name is not for us to say, so that one isn't there.
    pub fn listing(&self, query: &Query, friends: &[Who]) -> Result<Listing> {
        let mut all = self.ranked(pack(&query.board), query.when, query.class)?.to_vec();
        if query.friends {
            all.retain(|(id, row)| Some(id.0) == query.me || (!row.name.is_empty() && friends.contains(&id.code().0)));
            for (rank, (_, row)) in (1..).zip(&mut all) {
                row.rank = rank;
            }
        }
        let me = all.iter_mut().find(|r| Some(r.0.0) == query.me);
        let you = me.map(|(_, row)| {
            row.you = true;
            row.clone()
        });
        let total = all.len() as u32;
        // From one set of rules to the next older one, without a look at everything in between.
        let mut find = self.db.prepare_cached("SELECT max(board) FROM runs WHERE board < ?1")?;
        let (mut rules, mut below) = (Vec::new(), i64::MAX);
        while rules.len() < 20
            && let Some(newest) = find.query_row([below], |r| r.get::<_, Option<i64>>(0))?
        {
            rules.push(self::rules(newest));
            below = i64::from(self::rules(newest)) << 24;
        }
        // The ID itself stays here.
        let rows = all.into_iter().take(MAX_ROWS).map(|r| r.1).collect();
        Ok(Listing { query: Query { me: None, ..*query }, rows, you, total, rules })
    }

    /// The signed round behind a record that anybody may see.
    pub fn replay(&self, number: u64) -> Result<Option<Vec<u8>>> {
        let mut find = self.db.prepare_cached(
            "SELECT signed FROM replays JOIN runs ON number = run JOIN players ON id = player
             WHERE run = ?1 AND shown < 2 AND struck = 0",
        )?;
        Ok(find.query_row([number as i64], |r| r.get(0)).optional()?)
    }

    /// Whether playing this round again could change anything. If not, how the player stands.
    pub fn is_worth_it(&self, board: &Board, week: u32, car: u8, player: Id, score: u32, digest: &[u8; 32]) -> Result<Option<Added>> {
        let board = pack(board);
        let one = |sql: &str, values: &[&dyn rusqlite::ToSql]| self.db.prepare_cached(sql)?.query_row(values, |r| r.get::<_, i64>(0)).optional();
        if one("SELECT 1 FROM struck WHERE digest = ?1", &[digest])?.is_some()
            || one("SELECT 1 FROM players WHERE id = ?1 AND struck = 1", &[&player.0])?.is_some()
        {
            return Ok(Some(Added::Struck));
        }
        let own = one(
            "SELECT min(score) FROM runs WHERE player = ?1 AND board = ?2 AND car = ?3 AND week = ?4 HAVING count(*) > 0",
            &[&player.0, &board, &car, &week],
        )?;
        let last = one(
            &format!("SELECT score FROM runs WHERE board = ?1 AND week = ?2 AND {} ORDER BY score LIMIT 1 OFFSET ?3", among(Class::of(car))),
            &[&board, &week, &(KEEP - 1)],
        )?;
        if own.is_some_and(|own| own <= score.into()) {
            return Self::places(&self.db, board, week, car, player, false).map(Some);
        }
        Ok(last.is_some_and(|last| last <= score.into()).then_some(Added::Counts { best: true, week: None, always: None }))
    }

    /// Keeps a result, all of it or nothing. Whatever it pushes off the board is deleted.
    pub fn add(&mut self, run: &Run) -> Result<Added> {
        let score = run.board.score(&run.claim);
        let digest = run.proof.as_ref().map_or([0; 32], |p| p.digest);
        if let Some(known) = self.is_worth_it(&run.board, run.week, run.car, run.player, score, &digest)? {
            // How the player wants to be shown counts all the same.
            self.card(run.player, &run.card)?;
            return Ok(known);
        }
        let board = pack(&run.board);
        let new = self.db.transaction()?;
        if let Some(proof) = &run.proof {
            // Without a hit a round goes the same with every setting for damage, and on an empty road in every week.
            let [a, b, c] = sim::Harm::ALL.map(|harm| pack(&Board { damage: harm.index(), ..run.board }));
            let (from, to) = if run.board.density == sim::NO_TRAFFIC { (0, u32::MAX) } else { (run.week, run.week) };
            let trace = read(&proof.trace);
            let (steers, hand) = (steered(&trace), hand(run.board.density));
            let mut find = new.prepare_cached("SELECT trace FROM traces WHERE board IN (?1, ?2, ?3) AND week BETWEEN ?4 AND ?5 AND player != ?6")?;
            let mut others = find.query(params![a, b, c, from, to, run.player.0])?;
            while let Some(other) = others.next()? {
                if is_copy(&read(other.get_ref(0)?.as_blob().unwrap_or_default()), &trace, &steers, hand) {
                    return Ok(Added::Copy);
                }
            }
        }
        introduce(&new, run.player, &run.card)?;
        new.execute(
            "DELETE FROM runs WHERE player = ?1 AND board = ?2 AND car = ?3 AND week = ?4",
            params![run.player.0, board, run.car, run.week],
        )?;
        let Outcome { ticks, strokes, style_strokes } = run.claim;
        new.execute(
            "INSERT INTO runs(board, week, car, player, score, ticks, strokes, style, at, digest) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![board, run.week, run.car, run.player.0, score, ticks, strokes, style_strokes, run.at as i64, run.proof.as_ref().map(|p| p.digest)],
        )?;
        let number = new.last_insert_rowid();
        let mut replays = self.replays;
        new.execute(
            &format!(
                "DELETE FROM runs WHERE number IN (SELECT number FROM runs WHERE board = ?1 AND week = ?2 AND {} ORDER BY score, number LIMIT -1 OFFSET ?3)",
                among(Class::of(run.car)),
            ),
            params![board, run.week, KEEP],
        )?;
        if let Some(proof) = &run.proof {
            let watched = watched(&new, board, &[When::Week(run.week), When::Always])?;
            if watched.contains(&number) {
                new.execute("INSERT INTO replays(run, signed) VALUES(?1, ?2)", params![number, proof.signed])?;
                replays = replays.saturating_add(proof.signed.len() as i64);
                // It stays longer than the round, which others may have by then.
                new.execute(
                    "INSERT INTO traces(board, week, player, trace) VALUES(?1, ?2, ?3, ?4)",
                    params![board, run.week, run.player.0, proof.trace],
                )?;
                // Whoever has most of them loses their oldest, so nobody pushes off those of others.
                new.execute(
                    "DELETE FROM traces WHERE (SELECT count(*) FROM traces WHERE board = ?1 AND week = ?2) > ?3 AND rowid = (
                         SELECT min(rowid) FROM traces WHERE board = ?1 AND week = ?2 GROUP BY player ORDER BY count(*) DESC, 1 LIMIT 1)",
                    params![board, run.week, TRACES],
                )?;
            }
            forget_others(&new, board, Some(run.week), &watched)?;
            // The oldest go first.
            while replays > REPLAYS {
                replays = new.query_row("SELECT coalesce(sum(length(signed)), 0) FROM replays", [], |r| r.get(0))?;
                if replays <= REPLAYS {
                    break;
                }
                new.execute("DELETE FROM replays WHERE run IN (SELECT run FROM replays ORDER BY run LIMIT 50)", [])?;
            }
        }
        let place = Self::places(&new, board, run.week, run.car, run.player, true)?;
        new.commit()?;
        self.replays = replays;
        Ok(place)
    }

    /// How a player wants to be shown from now on, and whether they are. Those we don't know stay unknown.
    pub fn card(&mut self, player: Id, card: &Card) -> Result<bool> {
        self.db.execute(
            "UPDATE players SET name = ?2, shown = ?3, at = ?4 WHERE id = ?1 AND at < ?4",
            params![player.0, card.name, card.shown as u8, card.at as i64],
        )?;
        let shown = "SELECT EXISTS (SELECT 1 FROM players WHERE id = ?1 AND name = ?2 AND shown = ?3)";
        Ok(self.db.query_row(shown, params![player.0, card.name, card.shown as u8], |r| r.get(0))?)
    }

    /// Throws out what is over: old weeks, the rounds behind them, and those who left.
    pub fn clean(&mut self, now: u64) -> Result<()> {
        let week = identity::boards::week_of(now);
        let old = self.db.transaction()?;
        old.execute(
            "DELETE FROM runs WHERE player IN (SELECT id FROM players WHERE shown = 2 AND at < ?1)",
            [now.saturating_sub(REGRET) as i64],
        )?;
        old.execute(
            "DELETE FROM traces WHERE player IN (SELECT id FROM players WHERE shown = 2 AND at < ?1)",
            [now.saturating_sub(REGRET) as i64],
        )?;
        // Of weeks that are over, only what is somebody's best of all time.
        let (cars, bikes) = (among(Class::Cars), among(Class::Bikes));
        old.execute(
            &format!("DELETE FROM runs WHERE (week < ?1 OR board < ?2 AND {cars} OR board < ?3 AND {bikes}) AND EXISTS (
                 SELECT 1 FROM runs b WHERE b.player = runs.player AND b.board = runs.board AND b.car = runs.car
                     AND (b.score, b.number) < (runs.score, runs.number))"),
            params![week.saturating_sub(WEEKS), THIS_RULES[0], THIS_RULES[1]],
        )?;
        let boards: Vec<i64> = old.prepare("SELECT DISTINCT board FROM runs")?.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        for board in boards {
            for class in Class::BOTH {
                let (before, most) = if rules(board) < class.rules() { (u32::MAX, KEEP_PAST) } else { (week.saturating_sub(WEEKS), KEEP_OLD) };
                old.execute(
                    &format!(
                        "DELETE FROM runs WHERE number IN (SELECT number FROM runs WHERE board = ?1 AND week < ?2 AND {} ORDER BY score, number LIMIT -1 OFFSET ?3)",
                        among(class),
                    ),
                    params![board, before, most],
                )?;
            }
            let last = week.saturating_sub(1);
            let watched = watched(&old, board, &[When::Week(week), When::Week(last), When::Always])?;
            forget_others(&old, board, None, &watched)?;
        }
        // On an empty road a round goes the same in every week, so it is known again as long as it can be watched.
        old.execute(
            "DELETE FROM traces WHERE week < ?1 AND NOT EXISTS (
                 SELECT 1 FROM runs JOIN replays ON run = number
                 WHERE runs.board = traces.board AND runs.week = traces.week AND runs.player = traces.player)",
            [week.saturating_sub(WEEKS)],
        )?;
        // Whoever has nothing here is forgotten, but not that somebody left or was struck.
        old.execute(
            "DELETE FROM players WHERE struck = 0 AND (shown < 2 OR at < ?1) AND NOT EXISTS (SELECT 1 FROM runs WHERE player = id)",
            [now.saturating_sub(YEAR) as i64],
        )?;
        old.execute("DELETE FROM letters WHERE at < ?1", [now.saturating_sub(KEPT_FOR) as i64])?;
        old.commit()?;
        Ok(())
    }

    /// Everything that still waits for somebody.
    pub fn letters(&self, now: u64) -> Result<Vec<Kept>> {
        let mut find = self.db.prepare("SELECT writer, reader, number, signed, at FROM letters WHERE at >= ?1 ORDER BY at LIMIT ?2")?;
        let kept = find.query_map(params![now.saturating_sub(KEPT_FOR) as i64, MOST as i64], |r| {
            Ok(Kept { writer: r.get(0)?, reader: r.get(1)?, number: r.get(2)?, signed: r.get(3)?, at: r.get::<_, i64>(4)? as u64 })
        })?;
        Ok(kept.collect::<rusqlite::Result<_>>()?)
    }

    pub fn change_letters(&mut self, changes: &[Change]) -> Result<()> {
        let new = self.db.transaction()?;
        for change in changes {
            match change {
                Change::Keep(k) => new.execute(
                    "INSERT OR REPLACE INTO letters(writer, reader, number, signed, at) VALUES(?1, ?2, ?3, ?4, ?5)",
                    params![k.writer, k.reader, k.number, k.signed, k.at as i64],
                )?,
                Change::Drop { writer, reader } => {
                    new.execute("DELETE FROM letters WHERE writer = ?1 AND reader = ?2", params![writer, reader])?
                }
            };
        }
        new.commit()?;
        Ok(())
    }

    /// The owner takes down one record. The same round is never taken again.
    pub fn strike(&mut self, number: u64, now: u64) -> Result<bool> {
        let gone = self.db.transaction()?;
        gone.execute(
            "INSERT OR IGNORE INTO struck(digest, at) SELECT digest, ?2 FROM runs WHERE number = ?1 AND digest IS NOT NULL",
            params![number as i64, now as i64],
        )?;
        let found = gone.execute("DELETE FROM runs WHERE number = ?1", [number as i64])?;
        gone.commit()?;
        Ok(found > 0)
    }

    /// And this everything of the player behind a record, now and later.
    pub fn strike_player(&mut self, number: u64) -> Result<bool> {
        let gone = self.db.transaction()?;
        let found = gone.execute("UPDATE players SET struck = 1 WHERE id = (SELECT player FROM runs WHERE number = ?1)", [number as i64])?;
        gone.execute("DELETE FROM runs WHERE player IN (SELECT id FROM players WHERE struck = 1)", [])?;
        gone.commit()?;
        Ok(found > 0)
    }

    /// A copy of everything, also while the server is running.
    pub fn back_up(&self, to: &Path) -> Result<()> {
        let to = to.to_str().ok_or_else(|| Trouble::Broken("a strange name for a file".into()))?;
        self.db.execute("VACUUM INTO ?1", [to])?;
        Ok(())
    }

    /// The best of every board, for the owner to look through.
    pub fn overview(&self, each: usize) -> Result<Vec<(Board, Class, Vec<Row>)>> {
        let boards: Vec<i64> =
            self.db.prepare("SELECT DISTINCT board FROM runs ORDER BY board DESC")?.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        let mut all = Vec::new();
        for (b, class) in boards.into_iter().flat_map(|b| Class::BOTH.map(|class| (b, class))) {
            let rows: Vec<_> = Self::ranking(&self.db, b, When::Always, class)?.into_iter().take(each).map(|r| r.1).collect();
            if !rows.is_empty() {
                all.push((unpack(b), class, rows));
            }
        }
        Ok(all)
    }
}

/// A record of one player, and where it stands on its board of all time.
#[derive(Clone, Debug, PartialEq)]
pub struct Held {
    pub board: Board,
    pub class: Class,
    pub row: Row,
}

/// So many boards of one player are looked through for the owner.
const HELD: usize = 20;

impl Store {
    /// What whoever has this friend code holds, the newest rules first. Only what anybody can see on the boards.
    pub fn held(&self, who: Who) -> Result<Vec<Held>> {
        let mut find = self.db.prepare_cached("SELECT id FROM players WHERE substr(id, 1, 16) = ?1 AND shown < 2 AND struck = 0")?;
        let Some(id) = find.query_row([who], |r| r.get(0)).optional()?.map(Id) else { return Ok(Vec::new()) };
        let mut find = self.db.prepare_cached("SELECT DISTINCT board, car FROM runs WHERE player = ?1 ORDER BY board DESC")?;
        let ran: Vec<(i64, u8)> = find.query_map([id.0], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
        let mut boards: Vec<(i64, Class)> = ran.into_iter().map(|(board, car)| (board, Class::of(car))).collect();
        boards.dedup();
        let mut held = Vec::new();
        for (board, class) in boards.into_iter().take(HELD) {
            let all = self.ranked(board, When::Always, class)?;
            held.extend(all.iter().find(|r| r.0 == id).map(|r| Held { board: unpack(board), class, row: r.1.clone() }));
        }
        Ok(held)
    }
}

/// Remembers a player, or what they said about themselves last.
fn introduce(db: &Transaction, player: Id, card: &Card) -> Result<()> {
    db.execute(
        "INSERT INTO players(id, name, shown, at) VALUES(?1, ?2, ?3, ?4)
         ON CONFLICT(id) DO UPDATE SET name = excluded.name, shown = excluded.shown, at = excluded.at WHERE excluded.at > at",
        params![player.0, card.name, card.shown as u8, card.at as i64],
    )?;
    Ok(())
}

/// The records whose rounds are kept.
fn watched(db: &Transaction, board: i64, when: &[When]) -> Result<Vec<i64>> {
    let mut numbers = Vec::new();
    for (when, class) in when.iter().flat_map(|when| Class::BOTH.map(|class| (*when, class))) {
        let best = Store::ranking(db, board, when, class)?;
        numbers.extend(best.iter().take(WATCHED).map(|r| r.1.number as i64));
    }
    Ok(numbers)
}

/// Drops the rounds of one board, or one week of it, that nobody can watch any more.
fn forget_others(db: &Transaction, board: i64, week: Option<u32>, keep: &[i64]) -> Result<()> {
    let mut find = db.prepare_cached("SELECT run FROM replays JOIN runs ON number = run WHERE board = ?1 AND (?2 IS NULL OR week = ?2)")?;
    let all: Vec<i64> = find.query_map(params![board, week], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
    for run in all.iter().filter(|r| !keep.contains(r)) {
        db.execute("DELETE FROM replays WHERE run = ?1", [run])?;
    }
    Ok(())
}

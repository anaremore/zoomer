//! The pages for whoever runs the server, at `/admin`: plain HTML with one style sheet in it and no script, so that
//! nothing on them runs in the owner's browser. Everything that a player wrote goes through `safe`, and every button
//! sends the key of `Reports` along. What the buttons do is in `http/admin.rs`.

use std::{collections::HashMap, sync::OnceLock};

use identity::{boards::week_of, friends::Code};
use protocol::{Board, Class, Listing, MAX_SAY, Mode, Query, Row, When, Who, Why};
use sim::{CarKind, Harm, Outcome, Road, TICK_RATE, Weather};

use crate::{
    boards::Held,
    reports::{Ban, Book, DAY, DAYS, MODES, Report, Reports, calendar, date, now},
};

/// People with open reports that are written out, and older reports of one of them.
const PEOPLE: usize = 20;
const OLDER: usize = 5;
/// Lobbies of one mode.
const LOBBIES: usize = 30;
/// What was done, before "Show all".
const LATELY: usize = 5;

/// A lobby that somebody is in.
pub struct Lobby {
    pub code: String,
    pub name: String,
    /// Its place in `MODES`.
    pub kind: usize,
    /// `sim::Road::index`.
    pub road: u8,
    pub players: usize,
    pub seats: usize,
    pub locked: bool,
    /// One of the owner's own, which can't be closed.
    pub fixed: bool,
}

/// What is going on right now.
pub struct Here {
    pub players: usize,
    pub most: usize,
    pub lobbies: Vec<Lobby>,
    /// Whether anybody can read a message.
    pub chat: bool,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Files {
    Off,
    Working,
    Broken,
    Full,
}

/// How the server itself is.
pub struct State {
    /// Minutes of today in which a step of the game was late.
    pub slow: u32,
    /// Bytes in use, and how many there may be.
    pub memory: Option<(u64, Option<u64>)>,
    pub boards: Files,
}

/// Whatever a player wrote, so that it is only ever text on a page.
pub fn safe(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out += "&amp;",
            '<' => out += "&lt;",
            '>' => out += "&gt;",
            '"' => out += "&quot;",
            '\'' => out += "&#39;",
            c => out.push(c),
        }
    }
    out
}

/// The letters of the headings, as in the game, cut down to what a page needs. It is in the page itself, so the browser
/// asks nobody else for anything.
const FONT: &[u8] = include_bytes!("kanit.woff2");

pub(crate) fn base64(bytes: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for three in bytes.chunks(3) {
        let all = three.iter().fold(0u32, |all, b| all << 8 | u32::from(*b)) << (8 * (3 - three.len()));
        for place in 0..4 {
            out.push(if place <= three.len() { LETTERS[(all >> (18 - 6 * place) & 63) as usize] as char } else { '=' });
        }
    }
    out
}

const STYLE: &str = "*{box-sizing:border-box}\
body{background:#1c152e;color:#faebcf;font:16px/1.5 system-ui,sans-serif;margin:0 auto;padding:20px 24px 48px;max-width:1128px;overflow-wrap:anywhere;font-variant-numeric:tabular-nums}\
h1,h2,nav{font-family:Kanit,system-ui,sans-serif;font-style:italic;font-weight:700}\
h1{font-size:44px;line-height:1.1;margin:0}h2{font-size:22px;line-height:1.2;margin:0 0 12px}\
p{margin:0}a{color:inherit}.dim{color:#b9acd0}.hot{color:#f5b82e}.bad{color:#ff7db8}\
nav{display:flex;gap:24px;font-size:18px;margin-bottom:28px;align-items:baseline}nav a{color:#b9acd0;text-decoration:none;padding:6px 0}\
nav a[aria-current]{color:#faebcf;border-bottom:3px solid #f5b82e}nav span{margin-left:auto;font:14px system-ui,sans-serif;color:#b9acd0}nav span span{margin:0}nav span a{color:#faebcf;text-decoration:underline;margin-left:8px}\
.fill{height:14px;margin:14px 8px 14px 4px;background:#3a2f58;transform:skewX(-20deg)}.fill i{display:block;height:100%;background:#f5b82e}\
.cols{display:grid;grid-template-columns:minmax(0,1fr) 320px;gap:20px;margin-top:28px;align-items:start}\
section{background:#291f42;padding:20px;margin-bottom:20px}.needs{border-left:4px solid #f5b82e}.top-gap{margin-top:20px}\
.report{border-top:1px solid #45386a;padding:16px 0}.report:first-of-type{border:0;padding-top:0}.report:last-child{padding-bottom:0}\
.top{display:flex;gap:4px 12px;flex-wrap:wrap;align-items:baseline}.top b{font-size:18px}\
.chat{margin:10px 0;padding:0;list-style:none}.chat li{padding:1px 0 1px 12px;border-left:3px solid #45386a}.chat .t{border-color:#f5b82e}.chat b{margin-right:6px}\
form{display:flex;flex-wrap:wrap;gap:10px;align-items:center;margin:0}\
button,select,input,summary.b,a.b{font:inherit;min-height:44px;padding:8px 16px;border:1px solid #6b5c93;border-radius:0;background:#291f42;color:#faebcf;cursor:pointer}\
select{appearance:none;padding-right:44px;background:linear-gradient(45deg,transparent 50%,#faebcf 50%) right 22px center/6px 6px no-repeat,linear-gradient(-45deg,transparent 50%,#faebcf 50%) right 16px center/6px 6px no-repeat,#291f42}\
button.go{background:#faebcf;border-color:#faebcf;color:#241b3a;font-weight:600}button.end{background:#ff7db8;border-color:#ff7db8;color:#241b3a;font-weight:600}button:disabled,input:disabled{color:#8f82ab;border-color:#45386a;cursor:default}\
:focus-visible{outline:3px solid #faebcf;outline-offset:2px}\
button,nav a,a.b{white-space:nowrap;flex-shrink:0}.ban form{flex-shrink:0}input{width:100%;cursor:text}input[type=hidden]{display:none}input::placeholder{color:#8f82ab}\
summary{cursor:pointer;list-style:none}summary::-webkit-details-marker{display:none}\
summary.b,a.b{display:inline-flex;align-items:center;text-decoration:none}\
.more>summary{color:#b9acd0;text-decoration:underline;padding:8px 0}\
.mode{border-top:1px solid #45386a}.mode>summary,.row{display:grid;grid-template-columns:120px 1fr 130px;gap:12px;align-items:center;min-height:44px}\
.mode>summary .n,.row .n{text-align:right}.mode>summary .n .dim{text-decoration:underline}\
.mode:last-child{margin-bottom:-10px}.bar{height:10px;background:#8c7bb5;display:block}.played .row{grid-template-columns:120px 1fr 56px;min-height:32px}\
.lobby{display:grid;grid-template-columns:1fr auto auto;gap:4px 14px;align-items:center;padding:6px 0 6px 16px;border-top:1px solid #37295a;min-height:57px}\
.lobby small{display:block;font-size:14px;color:#b9acd0}\
.ask .k,.ask[open] .c{display:none}.ask[open] .k{display:inline}\
.ask[open]{grid-column:1/-1;justify-self:end;display:flex;gap:10px;align-items:center;flex-direction:row-reverse;flex-wrap:wrap}\
.days{display:flex;align-items:flex-end;gap:4px;height:170px;margin:44px 0 0;padding:0;list-style:none;border-bottom:1px solid #6b5c93}\
.days li{flex:1;height:100%;display:flex;flex-direction:column;justify-content:flex-end;position:relative}\
.days i{display:block;background:#8c7bb5;min-height:2px;position:relative;font-style:normal}.days .now i{background:#f5b82e}.days b{position:absolute;left:50%;transform:translate(-50%,-30px);font-size:14px;font-weight:600;white-space:nowrap}.days .now b{left:auto;right:0;transform:translateY(-30px)}.days .full i{border-top:6px solid #ff7db8}\
.dates{display:flex;justify-content:space-between;font-size:14px;color:#b9acd0;margin:4px 0 10px}\
td small{display:none;color:#b9acd0;font-size:14px}table{border-spacing:0;width:100%}td,th{text-align:left;padding:7px 12px 7px 0;border-top:1px solid #37295a;font-weight:400}th{color:#b9acd0;font-size:14px;border:0}.r{text-align:right}td.r:last-child,th.r:last-child{padding-right:0}\
dl{display:grid;grid-template-columns:auto 1fr;gap:6px 16px;margin:0}dt{color:#b9acd0}dd{margin:0;text-align:right}.pair{display:grid;grid-template-columns:1fr 1fr;gap:20px;align-items:start}.wide{margin-top:28px}.wide dl{grid-template-columns:repeat(4,auto 1fr)}.wide dd{text-align:left;margin-right:12px}\
.ban{border-top:1px solid #45386a;padding:10px 0;display:flex;gap:12px;align-items:center;justify-content:space-between;flex-wrap:wrap}.ban:last-child{padding-bottom:0}.ban>div{flex:1 1 150px}.ban small,.small{font-size:14px;color:#b9acd0;display:block}\
.ban .ask[open]{flex:1 1 100%;justify-content:flex-start}\
.pick{display:grid;grid-template-columns:repeat(4,1fr);gap:12px;align-items:end}.pick label{font-size:14px;color:#b9acd0}.pick select{width:100%;display:block;margin-top:2px;font-size:16px}.pick button{align-self:end}\
.find{flex-wrap:nowrap}.narrow{max-width:760px}.say{font-size:20px;margin-bottom:16px}.tag{font-size:22px}\
@media(max-width:800px){body{padding:12px 16px 40px}h1{font-size:34px}section{padding:16px;margin-bottom:16px}nav{margin-bottom:20px;gap:18px}nav .at{display:none}\
.mode>summary,.row{grid-template-columns:100px 1fr 112px;gap:8px}.days{gap:2px}.pick{grid-template-columns:1fr 1fr}.car{display:none}td small{display:block}.pair{display:block}.wide dl{grid-template-columns:auto 1fr}.wide dd{text-align:right;margin:0}\
.cols>div{display:contents}.cols{display:flex;flex-direction:column;align-items:stretch;gap:0;margin-top:20px}.cols section{order:2}.cols .srv{order:1}.cols .needs{order:0}.report form{flex-wrap:nowrap;gap:6px}.report form button,.report form select{padding-left:10px;padding-right:10px}.top-gap form select{flex:1 1 40%;min-width:0}.report form select{padding-right:32px;background-position:right 16px center,right 10px center,0 0}}";

/// The beginning of every page, up to its title.
fn head() -> &'static str {
    static HEAD: OnceLock<String> = OnceLock::new();
    HEAD.get_or_init(|| {
        format!(
            "<!doctype html><html lang=en><meta charset=utf-8><meta name=viewport content=\"width=device-width\"><style>\
             @font-face{{font-family:Kanit;font-style:italic;font-weight:700;src:url(data:font/woff2;base64,{})}}{STYLE}</style>",
            base64(FONT)
        )
    })
}

/// When things were, as the owner's clock shows them.
struct Clock {
    now: u64,
    offset: i64,
}

impl Clock {
    fn of(reports: &Reports) -> Self {
        Self { now: now(), offset: reports.offset }
    }

    /// 21:14
    fn hour(&self, at: u64) -> String {
        let (.., hour, minute) = calendar(at, self.offset);
        format!("{hour:02}:{minute:02}")
    }

    fn day(&self, at: u64) -> u64 {
        ((at as i64).saturating_add(self.offset).max(0) as u64) / DAY
    }

    /// "Today 20:52", or "Dec 26" for what is older.
    fn when(&self, at: u64) -> String {
        if self.day(at) == self.day(self.now) { format!("Today {}", self.hour(at)) } else { date(at, self.offset) }
    }
}

const TABS: [(&str, &str); 3] = [("Server", "/admin"), ("Records", "/admin/records"), ("Players", "/admin/players")];

/// A whole page. `title` and `body` are safe already, and `at` is where "Refresh" leads.
fn page(reports: &Reports, title: &str, tab: usize, at: &str, body: &str) -> String {
    let tabs: String = TABS.iter().enumerate().map(|(i, (name, to))| format!("<a href=\"{to}\"{}>{name}</a>", if i == tab { " aria-current=page" } else { "" })).collect();
    let clock = Clock::of(reports);
    format!(
        "{}<title>{title}</title>\n<nav>{tabs}<span><span class=at>As of {}</span> <a href=\"{}\">Refresh</a></span></nav>\n{body}",
        head(),
        clock.hour(clock.now),
        safe(at)
    )
}

fn hidden(name: &str, value: &str) -> String {
    format!("<input type=hidden name={name} value=\"{}\">", safe(value))
}

/// The start of a form that changes something.
fn post(reports: &Reports, fields: &[(&str, &str)]) -> String {
    let fields: String = fields.iter().map(|(name, value)| hidden(name, value)).collect();
    format!("<form method=post action=\"/admin\">{}{fields}", hidden("key", &reports.key))
}

fn many(count: usize, one: &str, more: &str) -> String {
    if count == 1 { format!("1 {one}") } else { format!("{count} {more}") }
}

fn thousands(n: u32) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// "#d20b", as beside a name on the leaderboards.
fn tag(tag: [u8; 4]) -> String {
    format!("#{:02x}{:02x}", tag[0], tag[1])
}

fn tag_of(code: &str) -> String {
    Code::read(code).map(|c| tag(c.tag())).unwrap_or_default()
}

const SPANS: &str = "<select name=days aria-label=\"For how long\"><option value=1>1 day<option value=7 selected>1 week<option value=30>30 days<option value=0>For good</select>";

/// "Banned for hate, until Jan 26"
fn sentence(ban: &Ban, mute: bool, offset: i64) -> String {
    let what = if mute { "Muted" } else { "Banned" };
    let why = if ban.why.is_empty() { String::new() } else { format!(" for {}", safe(&ban.why.to_lowercase())) };
    let until = ban.until.map_or("for good".into(), |at| format!("until {}", date(at, offset)));
    format!("{what}{why}, {until}")
}

fn chat(report: &Report) -> String {
    let lines: String = report.chat.iter().map(|l| format!("<li class={}><b>{}</b>{}", if l.theirs { "t" } else { "o" }, safe(&l.name), safe(&l.text))).collect();
    format!("<ul class=chat>{}</ul>", if lines.is_empty() { "<li>Nobody had written anything.".into() } else { lines })
}

/// "Today 20:52 in Friday golf, by Pip"
fn where_from(report: &Report, clock: &Clock) -> String {
    format!("{} in {}, by {}", clock.when(report.at), safe(&report.lobby), safe(&report.by.name))
}

/// The way from a report to the board it may be about, and what the link says.
fn records_of(report: &Report) -> Option<(String, String)> {
    let road = Road::from_index(report.road?);
    let choice = match MODES.get(usize::from(report.kind?))? {
        &"Cut Up" => Choice { road: Road::CutUp, ..Choice::default() },
        &"Mini Golf" => Choice { road: Road::PuttPalace, ..Choice::default() },
        mode @ (&"Race" | &"Golf") if Road::ALL.contains(&road) => Choice { road, race: *mode == "Race", solo: false, ..Choice::default() },
        _ => return None,
    };
    Some((format!("/admin/records?{}", choice.plain().link()), format!("Records of {}", choice.plain().title())))
}

/// Open reports, those about the same player together, the newest first.
fn reported(book: &Book) -> Vec<Vec<&Report>> {
    let mut groups: Vec<Vec<&Report>> = Vec::new();
    let mut known = HashMap::<&str, usize>::new();
    for report in book.reports.iter().rev().filter(|r| !r.dealt) {
        match report.about.code.as_deref().map(|code| *known.entry(code).or_insert(groups.len())) {
            Some(at) if at < groups.len() => groups[at].push(report),
            _ => groups.push(vec![report]),
        }
    }
    groups
}

fn report_card(reports: &Reports, group: &[&Report], clock: &Clock, records: bool) -> String {
    let newest = group[0];
    let name = safe(&newest.about.name);
    let mut card = String::from("<div class=report><div class=top>");
    card += &match &newest.about.code {
        Some(code) => format!("<b><a href=\"/admin/players?code={}\">{name}</a></b><span class=dim>{}</span>", safe(code), tag_of(code)),
        None => format!("<b>{name}</b>"),
    };
    card += &format!("<span>{}</span>", safe(&newest.why));
    if group.len() > 1 {
        card += &format!("<span class=hot>{} reports</span>", group.len());
    }
    card += &format!("</div><p class=small>{}</p>{}", where_from(newest, clock), chat(newest));
    if group.len() > 1 {
        let older = group.len() - 1;
        card += &format!("<details class=more><summary>{}</summary>", many(older, "more report", "more reports"));
        for report in group.iter().skip(1).take(OLDER) {
            card += &format!("<p class=small>{}. {}</p>{}", where_from(report, clock), safe(&report.why), chat(report));
        }
        if older > OLDER {
            card += &format!("<p class=small>And {} more. All are on the page of {name}.</p>", older - OLDER);
        }
        card += "</details>";
    }
    if let Some((to, says)) = records_of(newest).filter(|_| records && newest.why == Why::Cheating.name()) {
        card += &format!("<p style=\"margin-bottom:12px\"><a href=\"{}\">{says}</a></p>", safe(&to));
    }
    card += &match &newest.about.code {
        Some(code) => format!("{}{SPANS}<button name=do value=mute>Mute</button><button class=go name=do value=ban>Ban</button>", post(reports, &[("code", code)])),
        None => format!(
            "<p class=small style=\"margin-bottom:10px\">No friend code, so a ban or mute is not possible</p>{}",
            post(reports, &[("report", &newest.number.to_string())])
        ),
    };
    card + "<button name=do value=dismiss>Dismiss</button></form></div>"
}

fn playing(reports: &Reports, here: &Here) -> String {
    let mut modes: Vec<(usize, usize, Vec<&Lobby>)> = Vec::new();
    for (kind, _) in MODES.iter().enumerate() {
        let mut lobbies: Vec<&Lobby> = here.lobbies.iter().filter(|l| l.kind == kind).collect();
        lobbies.sort_by(|a, b| b.players.cmp(&a.players).then_with(|| a.name.cmp(&b.name)));
        if !lobbies.is_empty() {
            modes.push((kind, lobbies.iter().map(|l| l.players).sum(), lobbies));
        }
    }
    modes.sort_by(|a, b| b.1.cmp(&a.1));
    let top = modes.first().map_or(1, |m| m.1.max(1));
    let mut out = String::from("<section><h2>Playing now</h2>");
    for (kind, players, lobbies) in modes {
        let bar = if players > 1 { format!("<i class=bar style=\"width:{}%\"></i>", players * 100 / top) } else { String::new() };
        out += &format!(
            "<details class=mode><summary><span>{}</span><span>{bar}</span><span class=n>{players} <span class=dim>in {}</span></span></summary>",
            MODES[kind],
            many(lobbies.len(), "lobby", "lobbies")
        );
        for lobby in lobbies.iter().take(LOBBIES) {
            let road = Road::from_index(lobby.road);
            // The highway, the hill and an evening have no course to choose.
            let course = if matches!(MODES[kind], "Cut Up" | "Downhill" | "Party Night" | "Mini Golf") { "" } else { road.name() };
            let small = match (course, lobby.locked) {
                ("", true) => "With a password".into(),
                (course, true) => format!("{course}, with a password"),
                (course, false) => course.into(),
            };
            let action = if lobby.fixed {
                "<span class=small>Fixed lobby</span>".into()
            } else {
                format!(
                    "<details class=ask><summary class=b><span class=c>Close</span><span class=k>Keep it</span></summary>{}<button class=end name=do value=close>Really close?</button></form></details>",
                    post(reports, &[("lobby", &lobby.code)])
                )
            };
            out += &format!("<div class=lobby><div>{}<small>{small}</small></div><span class=dim>{} of {}</span>{action}</div>", safe(&lobby.name), lobby.players, lobby.seats);
        }
        if lobbies.len() > LOBBIES {
            out += &format!("<div class=lobby><span class=dim>And {} more</span></div>", lobbies.len() - LOBBIES);
        }
        out += "</details>";
    }
    out + "</section>"
}

fn megabytes(bytes: u64) -> u64 {
    bytes.div_ceil(1 << 20)
}

fn lasted(seconds: u64) -> String {
    match seconds {
        0..120 => "a minute".into(),
        120..7200 => format!("{} minutes", seconds / 60),
        7200..172_800 => format!("{} hours", seconds / 3600),
        _ => format!("{} days", seconds / DAY),
    }
}

fn server(reports: &Reports, state: &State, wide: bool) -> String {
    let clock = match state.slow {
        0 => "On time".into(),
        n => format!("<span class=bad>{} today</span>", many(n as usize, "slow minute", "slow minutes")),
    };
    let memory = state.memory.map_or(String::new(), |(used, most)| {
        let of = most.map_or(String::new(), |most| format!(" of {}", megabytes(most)));
        format!("<dt>Memory<dd>{}{of} MB", megabytes(used))
    });
    let boards = match state.boards {
        Files::Off => "Off",
        Files::Working => "Working",
        Files::Broken => "<span class=bad>Broken</span>",
        Files::Full => "<span class=bad>Can't be written</span>",
    };
    format!(
        "<section class=\"srv{}\"><h2>Server</h2><dl><dt>Game clock<dd>{clock}{memory}<dt>Leaderboards<dd>{boards}<dt>Version<dd>{}, up {}</dl></section>",
        if wide { " wide" } else { "" },
        env!("CARGO_PKG_VERSION"),
        lasted(now().saturating_sub(reports.since))
    )
}

/// What is in the box for a message, and what is said below it.
#[derive(Default)]
pub struct Message {
    pub text: String,
    /// Safe already.
    pub note: String,
}

fn message(reports: &Reports, here: &Here, said: &Message) -> String {
    let off = if here.chat { "" } else { " disabled" };
    let why = match (here.chat, here.players) {
        (false, _) => "Chat is off on this server, so nobody would read it".into(),
        (true, 1) => "Shows in the chat of 1 player".into(),
        (true, n) => format!("Shows in the chat of all {n} players"),
    };
    let note = if said.note.is_empty() { String::new() } else { format!("<p style=\"margin-top:8px\">{}</p>", said.note) };
    format!(
        "<section id=message><h2>Message to everybody</h2>{}<input name=text maxlength={MAX_SAY} aria-label=Message placeholder=\"Update in 10 minutes\" value=\"{}\" required{off}>\
         <button name=do value=ask{off}>Send to everybody</button></form>{note}<p class=small style=\"margin-top:8px\">{why}</p></section>",
        post(reports, &[]),
        safe(&said.text)
    )
}

fn kept_out(reports: &Reports, book: &Book) -> String {
    let both = book.bans.iter().map(|b| (b, false)).chain(book.mutes.iter().map(|b| (b, true)));
    let mut all: Vec<(&Ban, bool)> = both.collect();
    all.sort_by_key(|(b, _)| std::cmp::Reverse(b.at));
    let title = if book.mutes.is_empty() { "Banned" } else if book.bans.is_empty() { "Muted" } else { "Banned and muted" };
    let mut out = format!("<section><h2>{title}</h2>");
    for (ban, mute) in all {
        out += &format!(
            "<div class=ban><div><b><a href=\"/admin/players?code={}\">{}</a></b><small>{}</small></div>{}<button name=do value={}>Undo</button></form></div>",
            safe(&ban.code),
            safe(&ban.name),
            sentence(ban, mute, reports.offset),
            post(reports, &[("code", &ban.code)]),
            if mute { "unmute" } else { "unban" }
        );
    }
    out + "</section>"
}

fn done(book: &Book, clock: &Clock) -> String {
    let row = |d: &crate::reports::Done| format!("<div class=ban><div>{}<small>{}</small></div></div>", safe(&d.what), clock.when(d.at));
    let mut all = book.done.iter().rev();
    let mut out = String::from("<section><h2>What was done</h2>");
    out.extend(all.by_ref().take(LATELY).map(row));
    let rest: String = all.map(row).collect();
    if !rest.is_empty() {
        out += &format!("<details class=more><summary>Show all</summary>{rest}</details>");
    }
    out + "</section>"
}

/// The days there are to show, the oldest first: its date, how many came, the most at once and how often it was full.
fn days(book: &Book, today: u64) -> Vec<(u64, u32, usize, u32)> {
    let first = book.days.iter().map(|d| d.day).filter(|d| d + DAYS as u64 > today && *d <= today).min().unwrap_or(today);
    (first..=today).map(|day| book.days.iter().find(|d| d.day == day).map_or((day, 0, 0, 0), |d| (day, d.came, d.most, d.full))).collect()
}

fn joins(book: &Book, today: u64) -> String {
    let all = days(book, today);
    let name = |day: u64| date(day * DAY, 0);
    let last = all.last().copied().unwrap_or_default();
    if all.len() < 2 {
        return format!(
            "<section><h2>Joins each day</h2><p class=dim>{} today, and {} at most at once. The chart starts tomorrow.</p></section>",
            last.1,
            many(last.2, "player", "players")
        );
    }
    let top = all.iter().map(|d| d.1).max().unwrap_or(0).max(10);
    let peak = all.iter().rev().max_by_key(|d| d.1).copied().unwrap_or_default();
    let mut bars = String::new();
    for d in &all {
        let label = if d.0 == peak.0 && d.1 > 0 { format!("<b>{}</b>", d.1) } else { String::new() };
        let class = [if d.0 == today { "now" } else { "" }, if d.3 > 0 { "full" } else { "" }].join(" ");
        bars += &format!("<li class=\"{}\"><i style=\"height:{}%\">{label}</i>", class.trim(), d.1 * 100 / top);
    }
    let rows: String = all.iter().rev().map(|d| format!("<tr><td>{}<td class=r>{}<td class=r>{}<td class=r>{}", name(d.0), d.1, d.2, d.3)).collect();
    let full = if all.iter().any(|d| d.3 > 0) { " <span class=bad>Pink on top:</span> somebody found the server full." } else { "" };
    let busiest = match peak.1 {
        0 => "Nobody has come yet.".into(),
        _ => format!("Busiest was {}, with {} and {} at once.", name(peak.0), many(peak.1 as usize, "join", "joins"), many(peak.2, "player", "players")),
    };
    format!(
        "<section><h2>Joins each day</h2><p class=dim>{busiest}{full}</p><ul class=days>{bars}</ul><div class=dates><span>{}</span><span>Today so far: {}</span></div>\
         <details class=more><summary>Show as a table</summary><table><tr><th>Day<th class=r>Joins<th class=r>Most at once<th class=r>Found it full{rows}</table></details></section>",
        name(all[0].0),
        last.1
    )
}

/// Matches by mode, of the days that are kept.
fn matches(book: &Book, today: u64) -> Vec<(&'static str, u32)> {
    let kept = book.days.iter().filter(|d| d.day + DAYS as u64 > today);
    let mut all: Vec<_> = MODES.iter().enumerate().map(|(i, mode)| (*mode, kept.clone().map(|d| d.played.get(i).copied().unwrap_or(0)).sum())).collect();
    all.sort_by_key(|m| std::cmp::Reverse(m.1));
    all
}

fn played(all: &[(&str, u32)]) -> String {
    let top = all.iter().map(|m| m.1).max().unwrap_or(0).max(1);
    let rows: String = all.iter().map(|(mode, count)| {
        format!("<div class=row><span>{mode}</span><span><i class=bar style=\"width:{}%\"></i></span><span class=n>{}</span></div>", count * 100 / top, thousands(*count))
    }).collect();
    format!("<section class=played><h2>What gets played</h2><p class=dim style=\"margin-bottom:8px\">Matches in the last {DAYS} days. Solo rounds aren't counted.</p>{rows}</section>")
}

/// The first page: who is here, what needs the owner, and how the server is.
pub fn front(reports: &Reports, book: &Book, here: &Here, state: &State, said: &Message) -> String {
    let clock = Clock::of(reports);
    let today = reports.today();
    let groups = reported(book);
    let records = state.boards != Files::Off;
    // What is wrong comes first, in pink.
    let mut wrong = Vec::new();
    if here.players >= here.most {
        wrong.push("the server is full".to_string());
    }
    if state.slow > 0 {
        wrong.push(format!("{} slow today", if state.slow == 1 { "1 minute was".into() } else { format!("{} minutes were", state.slow) }));
    }
    match state.boards {
        Files::Broken => wrong.push("the leaderboards are broken".into()),
        Files::Full => wrong.push("the leaderboards can't be written".into()),
        Files::Off | Files::Working => {}
    }
    let lobbies = here.lobbies.len();
    let mut line = match (wrong.is_empty(), here.players) {
        (false, _) => {
            let all = wrong.join(", and ");
            format!("<span class=bad>{}{}.</span>", all[..1].to_uppercase(), &all[1..])
        }
        (true, 0) => "Nobody is playing.".into(),
        (true, n) => format!("{} in {}.", many(n, "player", "players"), many(lobbies, "lobby", "lobbies")),
    };
    line += &match groups.len() {
        0 if wrong.is_empty() => " Nothing needs you.".into(),
        0 => String::new(),
        1 => " <a href=\"#reports\">1 player was reported.</a>".into(),
        n => format!(" <a href=\"#reports\">{n} players were reported.</a>"),
    };
    let filled = (here.players * 100 / here.most.max(1)).min(100);
    let mut body = format!("<header><h1>{} of {} players</h1><div class=fill><i style=\"width:{filled}%\"></i></div><p>{line}</p></header>", here.players, here.most);

    let mut left = String::new();
    if !groups.is_empty() {
        left += "<section class=needs id=reports><h2>Reported players</h2>";
        left.extend(groups.iter().take(PEOPLE).map(|group| report_card(reports, group, &clock, records)));
        if groups.len() > PEOPLE {
            left += &format!("<p class=small style=\"margin-top:12px\">And {} more. They show once these are dealt with.</p>", groups.len() - PEOPLE);
        }
        left += "</section>";
    }
    if here.players > 0 {
        left += &playing(reports, here);
    }
    let all = matches(book, today);
    let chart = days(book, today).len() >= 2;
    if !chart && !book.days.is_empty() {
        left += &joins(book, today);
        if all.iter().any(|m| m.1 > 0) {
            left += &played(&all);
        }
    }
    let mut right = String::new();
    if here.players > 0 || !said.note.is_empty() {
        right += &message(reports, here, said);
    }
    if !book.bans.is_empty() || !book.mutes.is_empty() {
        right += &kept_out(reports, book);
    }
    if !book.done.is_empty() {
        right += &done(book, &clock);
    }
    body += &match (left.is_empty(), right.is_empty()) {
        // A quiet day: the server alone, across the page.
        (true, true) => server(reports, state, true),
        (true, false) => format!("{}<div class=pair>{right}</div>", server(reports, state, true)),
        (false, _) => format!("<div class=cols><div>{left}</div><div>{}{right}</div></div>", server(reports, state, false)),
    };
    if chart {
        body += &format!("<div class=pair>{}{}</div>", joins(book, today), played(&all));
    }
    let title = if groups.is_empty() { "Zoomer server".into() } else { format!("{} to look at", groups.len()) };
    page(reports, &title, 0, "/admin", &body)
}

/// Asked once more before a message goes to everybody. `note` says why it didn't, if it was tried.
pub fn sure(reports: &Reports, players: usize, text: &str, note: &str) -> String {
    let note = if note.is_empty() { String::new() } else { format!("<p class=bad style=\"margin-top:12px\">{note}</p>") };
    let body = format!(
        "<header><h1>Send to {}?</h1></header><section class=\"top-gap narrow\"><p class=say>{}</p>{}\
         <button class=go name=do value=send>Send to everybody</button><button name=do value=change>Change it</button></form>{note}\
         <p class=small style=\"margin-top:12px\">It shows in the chat of every lobby, and can't be taken back.</p></section>",
        many(players, "player", "players"),
        safe(text),
        post(reports, &[("text", text)])
    );
    page(reports, "Send a message?", 0, "/admin", &body)
}

/// A board of the leaderboards, as the owner chose it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Choice {
    pub road: Road,
    pub race: bool,
    pub solo: bool,
    pub week: bool,
    pub density: u8,
    pub harm: Harm,
    pub weather: Weather,
    pub bikes: bool,
}

impl Default for Choice {
    fn default() -> Self {
        Self { road: Road::default(), race: true, solo: true, week: false, density: 1, harm: Harm::Normal, weather: Weather::Clear, bikes: false }
    }
}

const TRAFFIC: [&str; 4] = ["Light", "Medium", "Heavy", "None"];

impl Choice {
    /// The courses that have boards, and what they are called here.
    fn courses() -> impl Iterator<Item = (Road, &'static str)> {
        Road::ALL.into_iter().map(|r| (r, r.name())).chain([(Road::PuttPalace, "Mini Golf"), (Road::CutUp, "Cut Up"), (Road::Downhill, "Downhill")])
    }

    /// Out of what comes after the `?`. Whatever makes no sense is the usual.
    pub fn read(asked: &[(String, String)]) -> Self {
        let field = |name: &str| asked.iter().find(|f| f.0 == name).map_or("", |f| f.1.as_str());
        let number = |name: &str, usual: u8| field(name).parse::<u8>().unwrap_or(usual);
        let usual = Self::default();
        let road = Self::courses().map(|c| c.0).find(|r| r.index() == number("course", u8::MAX)).unwrap_or(usual.road);
        Self {
            road,
            race: field("mode") != "golf",
            solo: field("rounds") != "matches",
            week: field("when") == "week",
            density: Some(number("traffic", usual.density)).filter(|d| usize::from(*d) < TRAFFIC.len()).unwrap_or(usual.density),
            harm: Harm::ALL.get(usize::from(number("damage", 1))).copied().unwrap_or(usual.harm),
            weather: if field("weather") == "1" { Weather::Rain } else { Weather::Clear },
            bikes: field("vehicles") == "bikes",
        }
        .plain()
    }

    /// Without what makes no sense on this course: see `Board::is_valid`.
    fn plain(self) -> Self {
        let mode = if self.race { sim::Mode::Race } else { sim::Mode::Golf };
        let s = sim::Setup { road: self.road, mode, density: self.density, car: CarKind::default(), harm: self.harm, weather: self.weather, tires: Default::default(), seed: 0 }.plain();
        let special = matches!(self.road, Road::PuttPalace | Road::CutUp | Road::Downhill);
        Self {
            race: s.mode == sim::Mode::Race,
            solo: self.solo || special,
            density: s.density,
            harm: s.harm,
            weather: s.weather,
            bikes: self.bikes && self.road != Road::PuttPalace,
            ..self
        }
    }

    fn class(&self) -> Class {
        if self.bikes { Class::Bikes } else { Class::Cars }
    }

    pub fn board(&self) -> Board {
        Board {
            solo: self.solo,
            rules: self.class().rules(),
            road: self.road.index(),
            mode: if self.race { Mode::Race } else { Mode::Golf },
            density: self.density,
            damage: self.harm.index(),
            weather: self.weather.index(),
        }
    }

    pub fn query(&self) -> Query {
        let when = if self.week { When::Week(week_of(now())) } else { When::Always };
        Query { board: self.board(), when, class: self.class(), me: None, friends: false }
    }

    /// What comes after the `?` for this board. Only ever small letters, digits, `=` and `&`.
    pub fn link(&self) -> String {
        format!(
            "course={}&mode={}&rounds={}&when={}&traffic={}&damage={}&weather={}&vehicles={}",
            self.road.index(),
            if self.race { "race" } else { "golf" },
            if self.solo { "solo" } else { "matches" },
            if self.week { "week" } else { "all" },
            self.density,
            self.harm.index(),
            self.weather.index(),
            if self.bikes { "bikes" } else { "cars" }
        )
    }

    fn title(&self) -> String {
        match self.road {
            Road::PuttPalace => "Mini Golf".into(),
            Road::CutUp => "Cut Up".into(),
            road => format!("{}, {}", road.name(), if self.race { "Race" } else { "Golf" }),
        }
    }

    fn detail(&self) -> String {
        let when = if self.week { "this week" } else { "all time" };
        let rounds = if self.solo { "Solo" } else { "Matches" };
        let vehicles = if self.bikes { "motorcycles" } else { "cars" };
        match self.road {
            Road::CutUp => format!("{rounds}, {when}, {vehicles}"),
            Road::PuttPalace => format!("{rounds}, {when}, {} damage, {}", self.harm.name().to_lowercase(), weather(self.weather)),
            _ => format!(
                "{rounds}, {when}, {} traffic, {} damage, {}, {vehicles}",
                TRAFFIC[usize::from(self.density).min(3)].to_lowercase(),
                self.harm.name().to_lowercase(),
                weather(self.weather)
            ),
        }
    }

    fn is_usual(&self) -> bool {
        let usual = Self::default();
        (self.density, self.harm, self.weather, self.bikes) == (usual.density, usual.harm, usual.weather, usual.bikes)
    }
}

fn weather(weather: Weather) -> &'static str {
    if weather == Weather::Rain { "rain" } else { "clear" }
}

/// What a record is worth, as its board counts: a time, points or strokes.
fn score(board: &Board, row: &Row) -> String {
    let end = Outcome { ticks: row.ticks, strokes: row.strokes, style_strokes: row.style_strokes };
    let hundredths = u64::from(board.score(&end)) * 100 / u64::from(TICK_RATE);
    match Road::from_index(board.road) {
        Road::CutUp => format!("{} points", thousands(end.points())),
        Road::PuttPalace => many(end.strokes.into(), "stroke", "strokes"),
        _ if board.mode == Mode::Race => format!("{}:{:02}.{:02}", hundredths / 6000, hundredths / 100 % 60, hundredths % 100),
        _ => format!("{}.{:02}", hundredths / 100, hundredths % 100),
    }
}

fn car(index: u8) -> &'static str {
    CarKind::from_index(index).spec().name
}

fn select(label: &str, name: &str, options: &[(String, &str)], chosen: &str) -> String {
    let options: String = options.iter().map(|(value, says)| format!("<option value={value}{}>{says}", if value == chosen { " selected" } else { "" })).collect();
    format!("<label>{label}<select name={name}>{options}</select></label>")
}

/// One board, with a button to take a record down. `listing` is None if the leaderboards didn't answer.
pub fn records(reports: &Reports, choice: &Choice, listing: Option<&Listing>, sure: Option<u64>) -> String {
    let words = |all: &[(&str, &'static str)]| all.iter().map(|(value, says)| (value.to_string(), *says)).collect::<Vec<_>>();
    let numbered = |all: &[&'static str]| all.iter().enumerate().map(|(i, says)| (i.to_string(), *says)).collect::<Vec<_>>();
    let courses: Vec<_> = Choice::courses().map(|(road, name)| (road.index().to_string(), name)).collect();
    let link = choice.link();
    let mut body = format!(
        "<header><h1>Records</h1></header><section class=top-gap><form class=pick method=get action=\"/admin/records\">{}{}{}{}<details class=more style=\"grid-column:1/-1\"{}><summary>More choices</summary><div class=pick>{}{}{}{}</div></details><button>Show</button></form></section>",
        select("Course", "course", &courses, &choice.road.index().to_string()),
        select("Mode", "mode", &words(&[("race", "Race"), ("golf", "Golf")]), if choice.race { "race" } else { "golf" }),
        select("Rounds", "rounds", &words(&[("solo", "Solo"), ("matches", "Matches")]), if choice.solo { "solo" } else { "matches" }),
        select("When", "when", &words(&[("all", "All time"), ("week", "This week")]), if choice.week { "week" } else { "all" }),
        if choice.is_usual() { "" } else { " open" },
        select("Traffic", "traffic", &numbered(&TRAFFIC), &choice.density.to_string()),
        select("Damage", "damage", &numbered(&Harm::ALL.map(Harm::name)), &choice.harm.index().to_string()),
        select("Weather", "weather", &numbered(&["Clear", "Rain"]), &choice.weather.index().to_string()),
        select("Vehicles", "vehicles", &words(&[("cars", "Cars"), ("bikes", "Motorcycles")]), if choice.bikes { "bikes" } else { "cars" }),
    );
    body += &format!("<section><h2>{}</h2><p class=dim>{}</p>", choice.title(), choice.detail());
    let board = choice.board();
    match listing {
        None => body += "<p style=\"margin-top:12px\">The leaderboards don't answer right now. Try again in a moment.</p>",
        Some(listing) if listing.rows.is_empty() => body += "<p style=\"margin-top:12px\">Nobody is on this board.</p>",
        Some(listing) => {
            let what = match choice.road {
                Road::CutUp => "Points",
                Road::PuttPalace => "Strokes",
                _ if choice.race => "Time",
                _ => "Score",
            };
            body += &format!("<table><tr><th><th>Player<th class=car>Car<th class=r>{what}<th>");
            for row in &listing.rows {
                let (n, car, score) = (row.number, car(row.car), score(&board, row));
                let who = match row.name.as_str() {
                    "" => "<span class=dim>No name</span>".into(),
                    name => format!("<b>{}</b> <span class=dim>{}</span>", safe(name), tag(row.tag)),
                };
                body += &format!("<tr id=r{n}><td>{}<td>{who}<small>{car}</small><td class=\"car dim\">{car}<td class=r>{score}", row.rank);
                if sure == Some(n) {
                    let name = if row.name.is_empty() { "No name" } else { &row.name };
                    body += &format!(
                        "<td><tr><td style=\"border:0\"><td colspan=4 style=\"border:0;padding-top:0\">{}<button class=end name=do value=strike>Really take it down?</button>\
                         <a class=b href=\"/admin/records?{link}#r{n}\">Keep it</a></form><p class=small style=\"margin:8px 0 6px\">It is deleted for good{}</p>",
                        post(reports, &[("record", &n.to_string()), ("name", name), ("back", &format!("records?{link}"))]),
                        if choice.solo { ", and that round can't be handed in again." } else { "." }
                    );
                } else {
                    body += &format!("<td class=r><a class=b href=\"/admin/records?{link}&sure={n}#r{n}\">Take down</a>");
                }
            }
            body += "</table>";
            if listing.total as usize > listing.rows.len() {
                body += &format!("<p class=small style=\"margin-top:12px\">The best {} of {}.</p>", listing.rows.len(), listing.total);
            }
        }
    }
    page(reports, "Records", 1, &format!("/admin/records?{link}"), &(body + "</section>"))
}

/// Where to type a friend code. `wrong`: what was typed is none.
pub fn players(reports: &Reports, wrong: bool) -> String {
    let note = if wrong { "<p class=bad style=\"margin-top:8px\">That is not a friend code. It has 28 letters and digits.</p>" } else { "" };
    let body = format!(
        "<header><h1>Players</h1></header><section class=\"top-gap narrow\"><form class=find method=get action=\"/admin/players\">\
         <input name=code aria-label=\"Friend code\" placeholder=\"Friend code\" autocomplete=off required><button>Show</button></form>{note}\
         <p class=small style=\"margin-top:8px\">Or choose a name in a report. Players have their friend code under Friends.</p></section>"
    );
    page(reports, "Players", 2, "/admin/players", &body)
}

/// All there is about one player: what was reported, bans and mutes, and their records. `held` is None without
/// leaderboards, or if they didn't answer.
pub fn player(reports: &Reports, book: &Book, who: Who, held: Option<&[Held]>) -> String {
    let clock = Clock::of(reports);
    let code = Code(who).to_string();
    let about: Vec<&Report> = book.reports.iter().rev().filter(|r| r.about.code.as_deref() == Some(&code)).collect();
    let (ban, mute) = (book.bans.iter().find(|b| b.code == code), book.mutes.iter().find(|b| b.code == code));
    let past: Vec<_> = book.past.iter().rev().filter(|p| p.code == code).collect();
    let on_board = held.and_then(|h| h.iter().map(|h| h.row.name.as_str()).find(|n| !n.is_empty()));
    let known = about.first().map(|r| r.about.name.as_str()).or(ban.or(mute).map(|b| b.name.as_str())).or(past.first().map(|p| p.name.as_str())).or(on_board);
    let name = safe(known.unwrap_or("Player"));
    let back = format!("players?code={code}");

    let open = about.iter().filter(|r| !r.dealt).count();
    let mut line = Vec::new();
    if open > 0 {
        line.push(format!("<span class=hot>{}.</span>", many(open, "open report", "open reports")));
    }
    line.extend([(ban, false), (mute, true)].iter().filter_map(|(b, mute)| b.map(|b| format!("{}.", sentence(b, *mute, reports.offset)))));
    for (mute, what) in [(true, "Muted"), (false, "Banned")] {
        match past.iter().filter(|p| p.mute == mute).count() {
            0 => {}
            1 => line.push(format!("{what} once before.")),
            n => line.push(format!("{what} {n} times before.")),
        }
    }
    if line.is_empty() && known.is_none() {
        line.push("Nothing is known about this player.".into());
    }
    let mut body = format!("<header><h1>{name} <span class=\"dim tag\">{}</span></h1><p style=\"margin-top:8px\">{}</p></header>", tag(Code(who).tag()), line.join(" "));

    let usual = about.first().and_then(|r| Why::ALL.iter().position(|w| w.name() == r.why)).unwrap_or(Why::Insults as usize);
    let reasons: String = Why::ALL.iter().enumerate().map(|(i, why)| format!("<option value={i}{}>{}", if i == usual { " selected" } else { "" }, why.name())).collect();
    body += &format!(
        "<section class=top-gap><h2>Mute or ban</h2>{}{SPANS}<select name=why aria-label=Reason>{reasons}</select><button name=do value=mute>Mute</button><button class=go name=do value=ban>Ban</button></form>\
         <p class=small style=\"margin-top:10px\">{name} reads why and until when. A mute stops chat and voice for 30 days at most, and {name} can go on playing.</p></section>",
        post(reports, &[("code", &code), ("back", &back)])
    );

    let mut left = String::from("<section><h2>Reports in the last 90 days</h2>");
    if about.is_empty() {
        left += "<p class=dim>None</p>";
    }
    for report in &about {
        left += &format!("<div class=ban><div>{}<small>{}{}</small></div></div>", safe(&report.why), where_from(report, &clock), if report.dealt { ". Dealt with" } else { "" });
    }
    left += "</section>";
    if ban.is_some() || mute.is_some() || !past.is_empty() {
        left += "<section><h2>Mutes and bans</h2>";
        for (b, mute) in [(ban, false), (mute, true)].iter().filter_map(|(b, mute)| b.map(|b| (b, *mute))) {
            let since = if b.at > 0 { format!("Since {}", date(b.at, reports.offset)) } else { "Now".into() };
            left += &format!(
                "<div class=ban><div>{}<small>{since}</small></div>{}<button name=do value={}>Undo</button></form></div>",
                sentence(b, mute, reports.offset),
                post(reports, &[("code", &code), ("back", &back)]),
                if mute { "unmute" } else { "unban" }
            );
        }
        for p in &past {
            let why = if p.why.is_empty() { String::new() } else { format!(" for {}", safe(&p.why.to_lowercase())) };
            let from = if p.from > 0 { format!("{} to ", date(p.from, reports.offset)) } else { "Until ".into() };
            left += &format!("<div class=ban><div>{}{why}<small>{from}{}</small></div></div>", if p.mute { "Muted" } else { "Banned" }, date(p.ended, reports.offset));
        }
        left += "</section>";
    }
    let mut right = String::new();
    if let Some(held) = held {
        right += "<section><h2>Records</h2>";
        if held.is_empty() {
            right += "<p class=dim>None</p>";
        }
        for h in held {
            let road = Road::from_index(h.board.road);
            let choice = Choice { road, race: h.board.mode == Mode::Race, ..Choice::default() };
            let old = if h.board.rules == h.class.rules() { "" } else { ", older rules" };
            let class = if h.class == Class::Bikes && road != Road::PuttPalace { ", motorcycles" } else { "" };
            right += &format!(
                "<div class=ban><div>{}{}{class}{old}<small>#{} of all time, {}, {}</small></div><details class=ask><summary class=b><span class=c>Take down</span><span class=k>Keep it</span></summary>\
                 {}<button class=end name=do value=strike>Really take it down?</button></form></details></div>",
                choice.title(),
                if h.board.solo { "" } else { ", matches" },
                h.row.rank,
                car(h.row.car),
                score(&h.board, &h.row),
                post(reports, &[("record", &h.row.number.to_string()), ("name", known.unwrap_or("Player")), ("back", &back)])
            );
        }
        right += "</section>";
    }
    body += &format!("<div class=pair><div>{left}</div><div>{right}</div></div>");
    page(reports, &name, 2, &format!("/admin/players?code={code}"), &body)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reports::{Order, tests::{open, report, tidy}};
    use std::net::IpAddr;

    const STATE: State = State { slow: 0, memory: None, boards: Files::Working };

    fn here(lobbies: Vec<Lobby>) -> Here {
        Here { players: lobbies.iter().map(|l| l.players).sum(), most: 100, lobbies, chat: true }
    }

    /// No script, nothing from elsewhere, and no way out of a tag for anything a player wrote.
    fn is_tame(page: &str) {
        let lower = page.to_lowercase();
        for bad in ["<script", "<img", "<iframe", "<link", "<a href=\"j", "http://", "https://", "<b>bad", "\"'><"] {
            assert!(!lower.contains(bad), "{bad} in {page}");
        }
    }

    #[test]
    fn whatever_players_write_is_only_ever_text() {
        let (folder, reports) = open("pages");
        let evil = "<script>alert(1)</script>\"'><img src=x onerror=alert(2)>&";
        let who = [7; 16];
        let mut told = report(now(), evil, Some(who));
        (told.lobby, told.by.name, told.why) = (evil.into(), evil.into(), evil.into());
        told.chat[0].text = evil.into();
        told.chat[0].name = evil.into();
        reports.add(IpAddr::from([10, 0, 0, 1]), told.clone());
        reports.add(IpAddr::from([10, 0, 0, 2]), told);
        reports.wrote(format!("Closed the lobby \"{evil}\""));
        let lobby = |name: &str, fixed| Lobby { code: "ABCDE".into(), name: name.into(), kind: 1, road: 1, players: 3, seats: 6, locked: true, fixed };
        let here = here(vec![lobby(evil, false), lobby("Coast sprint", true)]);
        let said = Message { text: evil.into(), note: String::new() };
        let page = front(&reports, &reports.book(), &here, &STATE, &said);
        is_tame(&page);
        assert_eq!(page.matches("&lt;script&gt;alert(1)&lt;/script&gt;&quot;&#39;&gt;&lt;img src=x onerror=alert(2)&gt;&amp;").count(), 14, "{page}");
        assert!(page.contains("<title>1 to look at</title>") && page.contains("<span class=hot>2 reports</span>") && page.contains("1 more report"));
        assert!(page.contains("Coast Bends, with a password") && page.contains("Fixed lobby") && page.matches("Really close?").count() == 1);
        // The same on every other page that shows it.
        is_tame(&sure(&reports, 6, evil, ""));
        reports.follow(&Order::Mute { who, days: 7, why: None });
        let book = reports.book();
        let held = [Held { board: Choice::default().board(), class: Class::Cars, row: Row { rank: 3, number: 9, name: evil.into(), tag: [1; 4], car: 0, ticks: 30_000, strokes: 0, style_strokes: 0, replay: false, you: false } }];
        for page in [player(&reports, &book, who, Some(&held)), front(&reports, &book, &here, &STATE, &Message::default())] {
            is_tame(&page);
            assert!(page.contains("Muted for &lt;script&gt;alert(1)&lt;/script&gt;"), "{page}");
        }
        let listing = Listing { query: Choice::default().query(), rows: vec![held[0].row.clone()], you: None, total: 1, rules: vec![] };
        let page = records(&reports, &Choice::default(), Some(&listing), Some(9));
        is_tame(&page);
        assert!(page.contains("2:05.00") && page.contains("Really take it down?") && page.contains("name=back value=\"records?course=0&amp;mode=race"));
        tidy(&folder);
    }

    #[test]
    fn a_quiet_day_shows_little_and_a_busy_one_what_needs_the_owner() {
        let (folder, reports) = open("quiet");
        let quiet = front(&reports, &reports.book(), &here(vec![]), &STATE, &Message::default());
        assert!(quiet.contains("<h1>0 of 100 players</h1>") && quiet.contains("Nobody is playing. Nothing needs you.") && quiet.contains("srv wide"));
        for hidden in ["Reported players", "Playing now", "Message to everybody", "Banned", "What was done", "Joins each day", "Memory"] {
            assert!(!quiet.contains(hidden), "{hidden}");
        }
        // Every button sends the key, and every form that changes something is a POST to this server.
        reports.add(IpAddr::from([10, 0, 0, 1]), report(now(), "Vex", Some([7; 16])));
        reports.add(IpAddr::from([10, 0, 0, 1]), report(now(), "Bolt77", None));
        (reports.counts(100, false), reports.counts(100, true), reports.played(1));
        let lobby = Lobby { code: "ABCDE".into(), name: "Juno's lobby".into(), kind: 1, road: 1, players: 100, seats: 6, locked: false, fixed: false };
        let state = State { slow: 12, memory: Some((188 << 20, Some(512 << 20))), boards: Files::Full };
        let busy = front(&reports, &reports.book(), &here(vec![lobby]), &state, &Message::default());
        assert!(busy.contains("<span class=bad>The server is full, and 12 minutes were slow today, and the leaderboards can&#39;t be written.</span>".replace("&#39;", "'").as_str()), "{busy}");
        assert!(busy.contains("2 players were reported.") && busy.contains("188 of 512 MB") && busy.contains("No friend code, so a ban or mute is not possible"));
        assert!(busy.contains("1 today, and 100 players at most at once. The chart starts tomorrow.") && busy.contains("What gets played"));
        let forms = busy.matches("<form").count();
        assert!(forms >= 4 && busy.matches("<form method=post action=\"/admin\"><input type=hidden name=key value=\"").count() == forms);
        assert_eq!(busy.matches(&format!("name=key value=\"{}\"", reports.key)).count(), forms);
        tidy(&folder);
    }

    #[test]
    fn a_board_is_what_was_chosen_and_never_one_that_is_not_there() {
        let read = |query: &str| Choice::read(&crate::reports::asked(query));
        assert_eq!(read(""), Choice::default());
        assert_eq!(read("course=1&mode=golf&rounds=matches&when=week&traffic=3&damage=2&weather=1&vehicles=bikes").link(), "course=1&mode=golf&rounds=matches&when=week&traffic=3&damage=2&weather=1&vehicles=bikes");
        // Whatever is asked for, it is a board that the leaderboards know.
        for course in 0..=255u8 {
            for rest in ["", "&mode=golf&rounds=matches&traffic=9&damage=9&weather=9&vehicles=bikes", "&mode=x&traffic=-1"] {
                let choice = read(&format!("course={course}{rest}"));
                assert!(choice.board().is_valid(), "{course}{rest}: {choice:?}");
                assert!(choice.link().bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'=' || b == b'&'));
            }
        }
        let highway = read(&format!("course={}&mode=golf&rounds=matches&damage=2", Road::CutUp.index()));
        assert!(highway.solo && highway.race && highway.title() == "Cut Up" && highway.detail() == "Solo, all time, cars");
        let putt = read(&format!("course={}&vehicles=bikes", Road::PuttPalace.index()));
        assert!(putt.solo && !putt.race && !putt.bikes && putt.density == sim::NO_TRAFFIC && putt.title() == "Mini Golf");
        // And how a record reads on each kind of them.
        let row = |ticks, strokes| Row { rank: 1, number: 1, name: String::new(), tag: [0; 4], car: 0, ticks, strokes, style_strokes: 0, replay: false, you: false };
        assert_eq!(score(&read("").board(), &row(14_924, 0)), "1:02.18");
        assert_eq!(score(&putt.board(), &row(9000, 31)), "31 strokes");
        assert_eq!(base64(b"any carnal pleas"), "YW55IGNhcm5hbCBwbGVhcw==");
        assert_eq!((thousands(31_870), thousands(999), thousands(1_000_000)), ("31,870".into(), "999".into(), "1,000,000".into()));
    }
}

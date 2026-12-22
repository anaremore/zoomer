//! How the game and the server get a newer version of themselves.
//!
//! Every release has one more file, `zoomer-update.signed`: a short list of what belongs to it,
//! signed on the owner's own computer (`crates/release`). Nothing else that GitHub says is
//! believed, so whoever takes over the account there can't send players anything.
//!
//! - `fetch` gets files from GitHub, `unpack` takes them apart, `place` puts them where the old
//!   version is, and back again if need be.
//! - A release without such a file, or with one that somebody else signed, doesn't exist for us.
//! - What doesn't come from a release (`protocol::RELEASE` is None) never replaces itself.

pub mod fetch;
mod place;
mod unpack;

pub use place::{Lock, Memory, Place, Staged, Start, State};
pub use unpack::unpack;

use identity::{Identity, Purpose};
use std::fmt;

/// Whose signatures count: what `cargo run --release -p release -- key` printed. Without any,
/// there are no updates at all. Only ever put a key here whose secret half is with the owner.
///
/// To change to another key, have both here for one release, signed with the old one.
pub const KEYS: &[&str] = &["628018412ce3af249c81ab3b5661c13a338361fc1705057d9a45aa713e4543ee"];

/// Where people get it by hand.
pub const PAGE: &str = "https://github.com/anaremore/zoomer/releases/latest";
/// The signed list, in every release.
pub const LIST: &str = "zoomer-update.signed";
/// It is about 6 KB, most of it the signature.
pub const MOST_LIST: usize = 64 * 1024;

/// Built for trying it out, with keys and addresses from the environment.
pub const TRIAL: bool = cfg!(feature = "trial");
#[cfg(feature = "trial")]
const _: () = assert!(option_env!("GITHUB_ACTIONS").is_none(), "a trial copy must never become a release");

/// For `--version`, so that nobody takes one for the real thing.
pub fn about(program: &str) -> String {
    protocol::about(program) + if TRIAL { ", TRIAL" } else { "" }
}

fn keys() -> Vec<String> {
    #[cfg(feature = "trial")]
    if let Ok(key) = std::env::var("ZOOMER_TRIAL_KEY") {
        return vec![key];
    }
    KEYS.iter().map(|k| k.to_string()).collect()
}

/// Whether there is anybody whose updates we would take.
pub fn is_on() -> bool {
    !keys().is_empty()
}

pub fn trusts(who: identity::Id) -> bool {
    keys().contains(&who.to_string())
}

/// Pretends that this version doesn't run on this computer.
pub fn trial_break() {
    #[cfg(feature = "trial")]
    if std::env::var("ZOOMER_TRIAL_BROKEN").ok().as_deref() == protocol::RELEASE {
        eprintln!("this one is broken, as asked for");
        std::process::exit(3);
    }
}

/// The version of this copy, if it is from a release and may be replaced.
pub fn own() -> Option<Version> {
    Version::from_tag(protocol::RELEASE?)
}

/// The number this copy was built with, released or not.
pub fn built() -> Version {
    Version::read(env!("CARGO_PKG_VERSION")).expect("Cargo.toml has a proper version")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version([u16; 3]);

impl Version {
    /// Only plain ones such as 1.2.3, in the one way to write them.
    pub fn read(text: &str) -> Option<Self> {
        let mut parts = text.split('.');
        let mut next = || {
            let part = parts.next()?;
            let number: u16 = part.parse().ok()?;
            (number.to_string() == part).then_some(number)
        };
        let version = Self([next()?, next()?, next()?]);
        parts.next().is_none().then_some(version)
    }

    /// From the name of a release, such as v1.2.3.
    pub fn from_tag(tag: &str) -> Option<Self> {
        Self::read(tag.strip_prefix('v')?)
    }

    pub fn tag(self) -> String {
        format!("v{self}")
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let [a, b, c] = self.0;
        write!(f, "{a}.{b}.{c}")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Game,
    Server,
}

impl Kind {
    /// The one folder in its downloads.
    pub fn folder(self) -> &'static str {
        match self {
            Kind::Game => "Zoomer",
            Kind::Server => "Zoomer-server",
        }
    }

    /// What is replaced as a whole, in that folder.
    pub fn thing(self) -> &'static str {
        match self {
            Kind::Game if cfg!(windows) => "Zoomer.exe",
            Kind::Game if cfg!(target_os = "macos") => "Zoomer.app",
            Kind::Game => "zoomer",
            Kind::Server if cfg!(windows) => "zoomer-server.exe",
            Kind::Server => "zoomer-server",
        }
    }

    /// And the file in it that runs.
    pub fn program(self, folder: &std::path::Path) -> std::path::PathBuf {
        let thing = folder.join(self.thing());
        if self == Kind::Game && cfg!(target_os = "macos") { thing.join("Contents/MacOS/Zoomer") } else { thing }
    }

    /// The download for the kind of computer this is, if there is one.
    pub fn download(self) -> Option<String> {
        let system = if cfg!(all(windows, target_arch = "x86_64")) {
            "windows-x64.zip"
        } else if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
            "mac-apple-silicon.zip"
        } else if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
            "linux-x64.tar.gz"
        } else {
            return None;
        };
        Some(format!("{}-{system}", self.folder()))
    }
}

/// All that belong to a release.
pub const DOWNLOADS: [&str; 6] = [
    "Zoomer-linux-x64.tar.gz",
    "Zoomer-mac-apple-silicon.zip",
    "Zoomer-server-linux-x64.tar.gz",
    "Zoomer-server-mac-apple-silicon.zip",
    "Zoomer-server-windows-x64.zip",
    "Zoomer-windows-x64.zip",
];
/// None gets anywhere near this.
pub const MOST_BYTES: u64 = 400 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct File {
    pub name: String,
    pub size: u64,
    pub sha256: [u8; 32],
}

impl File {
    pub fn of(name: &str, bytes: &[u8]) -> Self {
        Self { name: name.into(), size: bytes.len() as u64, sha256: identity::digest_of(&[bytes]) }
    }

    pub fn is(&self, bytes: &[u8]) -> bool {
        bytes.len() as u64 == self.size && identity::digest_of(&[bytes]) == self.sha256
    }
}

/// What a release is, as its owner signed it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Manifest {
    /// The tag is the same with a v in front.
    pub version: Version,
    pub protocol: u16,
    pub files: Vec<File>,
    /// What is new, for the player.
    pub news: String,
}

const FIRST_LINE: &str = "zoomer update 1";

impl Manifest {
    fn to_text(&self) -> String {
        let mut text = format!("{FIRST_LINE}\nrelease {}\nversion {}\nprotocol {}\n", self.version.tag(), self.version, self.protocol);
        for file in &self.files {
            text += &format!("file {} {} {}\n", file.name, file.size, hex(&file.sha256));
        }
        text + "news\n" + &clean(&self.news)
    }

    /// Takes nothing that `to_text` wouldn't write.
    fn from_text(text: &str) -> Option<Self> {
        let (head, news) = text.split_once("\nnews\n")?;
        let mut lines = head.split('\n');
        (lines.next()? == FIRST_LINE).then_some(())?;
        let tag = lines.next()?.strip_prefix("release ")?;
        let version = Version::read(lines.next()?.strip_prefix("version ")?)?;
        (Version::from_tag(tag)? == version).then_some(())?;
        let protocol = lines.next()?.strip_prefix("protocol ")?.parse().ok()?;
        let mut files = Vec::new();
        for line in lines {
            let mut words = line.strip_prefix("file ")?.split(' ');
            let (name, size, sum) = (words.next()?, words.next()?, words.next()?);
            let known = DOWNLOADS.contains(&name) && files.iter().all(|f: &File| f.name != name);
            let size = size.parse().ok().filter(|s| (1..=MOST_BYTES).contains(s))?;
            (known && words.next().is_none()).then_some(())?;
            files.push(File { name: name.into(), size, sha256: unhex(sum)? });
        }
        let read = Self { version, protocol, files, news: clean(news) };
        (read.to_text() == text).then_some(read)
    }

    /// Signed, as it lies next to the downloads.
    pub fn seal(&self, owner: &Identity) -> std::io::Result<Vec<u8>> {
        owner.sign_whole(Purpose::Release, self.to_text().as_bytes())
    }

    /// Nothing in it is looked at before the signature is found to be the owner's.
    pub fn open(sealed: &[u8]) -> Result<Self, String> {
        if sealed.len() > MOST_LIST {
            return Err("the signed list is too long".into());
        }
        let (who, text) = identity::open(Purpose::Release, sealed).map_err(|_| "the signature is wrong")?;
        if !trusts(who) {
            return Err("somebody else signed it".into());
        }
        let text = std::str::from_utf8(text).ok().and_then(Self::from_text);
        text.ok_or_else(|| "the signed list can't be read".into())
    }

    /// The download for this computer.
    pub fn file(&self, kind: Kind) -> Option<&File> {
        let name = kind.download()?;
        self.files.iter().find(|f| f.name == name)
    }
}

pub const NEWS_LINES: usize = 6;
const NEWS_WIDTH: usize = 90;

/// Text for the player: plain, and no more than fits on the page. Even a signed one, as it
/// comes from a page that others may write to.
pub fn clean(news: &str) -> String {
    let odd = |c: char| c.is_control() || matches!(c, '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}');
    let lines = news.lines().map(|line| {
        let line: String = line.chars().filter(|c| !odd(*c)).collect();
        line.trim().chars().take(NEWS_WIDTH).collect::<String>().trim_end().to_owned()
    });
    lines.filter(|l| !l.is_empty()).take(NEWS_LINES).collect::<Vec<_>>().join("\n")
}

/// The newest release, if its owner signed it.
pub fn look() -> Result<Manifest, fetch::Trouble> {
    let sealed = fetch::list()?;
    Manifest::open(&sealed).map_err(|why| fetch::Trouble::Failed(format!("The newest release doesn't count: {why}.")))
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(text: &str) -> Option<[u8; 32]> {
    let mut out = [0; 32];
    if text.len() != 64 || !text.is_ascii() {
        return None;
    }
    for (i, byte) in out.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&text[2 * i..2 * i + 2], 16).ok()?;
    }
    Some(out)
}

/// Opens the page with the downloads in the browser.
pub fn open_page() {
    let (program, first) = if cfg!(windows) {
        ("rundll32.exe", Some("url.dll,FileProtocolHandler"))
    } else if cfg!(target_os = "macos") {
        ("/usr/bin/open", None)
    } else {
        ("xdg-open", None)
    };
    if let Err(e) = std::process::Command::new(program).args(first).arg(PAGE).spawn() {
        eprintln!("No browser for {PAGE}: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest() -> Manifest {
        let files = DOWNLOADS.map(|name| File::of(name, name.as_bytes())).to_vec();
        Manifest { version: Version([0, 2, 0]), protocol: 19, files, news: "Faster boats\nFewer whales".into() }
    }

    fn read(owner: &Identity, purpose: Purpose, text: &str) -> Option<Manifest> {
        let sealed = owner.sign_whole(purpose, text.as_bytes()).unwrap();
        let (_, text) = identity::open(Purpose::Release, &sealed).ok()?;
        Manifest::from_text(std::str::from_utf8(text).ok()?)
    }

    #[test]
    fn nobody_can_make_or_change_a_list_but_its_owner() {
        let owner = Identity::new().unwrap();
        let text = manifest().to_text();
        assert_eq!(read(&owner, Purpose::Release, &text), Some(manifest()));
        // Made for something else, by the same key.
        assert_eq!(read(&owner, Purpose::Card, &text), None);
        assert_eq!(read(&owner, Purpose::Recording, &text), None);
        // Properly signed, but nobody asked this one.
        let sealed = manifest().seal(&owner).unwrap();
        assert!(Manifest::open(&sealed).unwrap_err().contains("somebody else"));
        for at in [0, 1, 2000, identity::PROOF, sealed.len() - 1] {
            let mut bad = sealed.clone();
            bad[at] ^= 1;
            assert!(Manifest::open(&bad).unwrap_err().contains("signature"), "{at}");
        }
        assert!(Manifest::open(&sealed[..100]).is_err());
    }

    #[test]
    fn odd_lists_are_refused() {
        let text = manifest().to_text();
        for (was, becomes) in [
            ("zoomer update 1", "zoomer update 2"),
            ("release v0.2.0", "release v0.3.0"),
            ("version 0.2.0", "version 0.02.0"),
            ("file Zoomer-windows-x64.zip", "file ../Zoomer-windows-x64.zip"),
            ("file Zoomer-windows-x64.zip", "file Zoomer-linux-x64.tar.gz"),
            ("news\n", "extra 1\nnews\n"),
            ("Faster", "Fas\x1b[2Jter"),
        ] {
            assert!(text.contains(was));
            assert_eq!(Manifest::from_text(&text.replacen(was, becomes, 1)), None, "{becomes}");
        }
    }

    #[test]
    fn versions_compare_as_numbers() {
        let v = |t| Version::from_tag(t).unwrap();
        assert!(v("v0.10.0") > v("v0.9.9") && v("v1.0.0") > v("v0.99.99"));
        for odd in ["0.1.0", "v1.0", "v1.0.0-beta", "v01.0.0", "v1.0.0.0", "v+1.0.0", "v70000.0.0"] {
            assert_eq!(Version::from_tag(odd), None, "{odd}");
        }
    }
}

//! For the owner of Zoomer only: signs a release, without which no game and no server takes it.
//!
//!     zoomer-release key                     # once: makes the key
//!     zoomer-release sign v0.2.0             # gets the draft from GitHub and signs it
//!     zoomer-release sign v0.2.0 --folder D  # the same with files that are here already
//!
//! `--key FILE` is where the key is, if not in its usual place. `--news FILE` holds what is new, if
//! that isn't in the text of the draft. It never publishes anything. docs/BUILDING.md has the rest.

mod gh;
mod key;

use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    process::{Command, ExitCode},
};

use update::{DOWNLOADS, File, KEYS, Kind, LIST, Manifest, Version, clean, hex};

type Result<T> = std::result::Result<T, String>;

const USAGE: &str = "zoomer-release key [--key FILE]\nzoomer-release sign v1.2.3 [--folder FOLDER] [--news FILE] [--key FILE]";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("{why}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: &[String]) -> Result<()> {
    let mut words = Vec::new();
    let (mut folder, mut news, mut key) = (None, None, None);
    let mut all = args.iter();
    while let Some(arg) = all.next() {
        let place = match arg.as_str() {
            "--folder" => &mut folder,
            "--news" => &mut news,
            "--key" => &mut key,
            other if other.starts_with('-') => return Err(USAGE.into()),
            _ => {
                words.push(arg.as_str());
                continue;
            }
        };
        *place = Some(PathBuf::from(all.next().ok_or(USAGE)?));
    }
    let key = match key {
        Some(key) => key,
        None => key::usual_place()?,
    };
    match words[..] {
        ["key"] => make_key(&key),
        ["sign", tag] => sign(tag, folder, news, &key),
        _ => Err(USAGE.into()),
    }
}

fn make_key(path: &Path) -> Result<()> {
    let id = key::make(path)?;
    println!("\nThe key is in {}.", path.display());
    println!("Keep a copy of that file somewhere else, such as on a USB stick in a drawer, and the passphrase");
    println!("where you find it again. Without both, no game or server out there takes an update from you ever again.");
    println!("Neither belongs on GitHub or into this folder.\n");
    println!("Now put its public half into crates/update/src/lib.rs, commit it, and make a release:\n");
    println!("pub const KEYS: &[&str] = &[\"{id}\"];");
    Ok(())
}

fn sign(tag: &str, folder: Option<PathBuf>, news: Option<PathBuf>, key: &Path) -> Result<()> {
    let version = Version::from_tag(tag).ok_or("The release is called something like v1.2.3.")?;
    if version != update::built() {
        return Err(format!("This is the source of {}, not of {version}. Check out the commit of the release first: git checkout {tag}", update::built()));
    }
    let trusted = |id: identity::Id| {
        if update::trusts(id) {
            Ok(())
        } else if KEYS.is_empty() {
            Err("There is no public key in crates/update/src/lib.rs yet, so nobody would take this. Run `key` first.".to_owned())
        } else {
            Err("The public key in crates/update/src/lib.rs belongs to another key, so nobody would take this.".to_owned())
        }
    };
    // Before anything is downloaded.
    trusted(key::public(key)?)?;
    let here = gh::commit()?;

    let draft = if folder.is_none() { Some(gh::draft(tag)?) } else { None };
    if let Some(draft) = draft.as_ref().filter(|draft| draft.commit != here) {
        return Err(format!("The draft was made from commit {}, but here it is {here}. Check out that one first.", draft.commit));
    }
    let (folder, body) = match (&folder, &draft) {
        (Some(folder), _) => (folder.clone(), None),
        (None, Some(draft)) => (gh::download(tag)?, Some(draft.body.clone())),
        _ => unreachable!("one of them is there"),
    };
    let news = match news {
        Some(file) => fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?,
        None => body.map_or(String::new(), |b| what_is_new(&b)),
    };
    if news.contains("(Write it here") {
        return Err("The draft doesn't say yet what is new. Write it there first, below \"What is new\".".into());
    }
    let manifest = Manifest { version, protocol: protocol::VERSION, files: files(&folder)?, news: clean(&news) };

    println!("\nRelease   {tag}\nProtocol  {}", manifest.protocol);
    for file in &manifest.files {
        println!("{}  {:>11}  {}", hex(&file.sha256), file.size, file.name);
    }
    if manifest.news.is_empty() {
        println!("\nNothing about what is new. Put it below \"What is new\" in the draft, or use --news.");
    } else {
        println!("\nWhat is new, as players see it:\n{}", manifest.news);
    }
    println!("\nAsking GitHub where they were made...");
    came_from(&folder, &manifest, &here)?;
    // Whoever got hold of the account may have changed the draft, so nothing of it runs here before
    // Windows has said that it carries the owner's signature.
    try_them(&folder, &manifest)?;
    println!("\nAll that can be checked here is fine. If you want to try them first, now is the time: they are in {}.", folder.display());
    println!("With your signature, every game and server that looks for updates takes these files.");
    if !yes("Sign them?")? {
        return Err("Nothing was signed.".into());
    }
    let owner = key::open(key)?;
    trusted(owner.id())?;
    let sealed = manifest.seal(&owner).map_err(|e| e.to_string())?;
    // By the same way as everybody who gets it.
    if Manifest::open(&sealed)? != manifest {
        return Err("The signed list doesn't say what it should. That is a bug, so nothing was written.".into());
    }
    let list = folder.join(LIST);
    fs::write(&list, sealed).map_err(|e| format!("{}: {e}", list.display()))?;
    println!("Signed: {}", list.display());
    if draft.is_some() && yes("Put it into the draft on GitHub?")? {
        gh::upload(tag, &list)?;
        println!("It is in the draft. Look at it once more and publish it on the releases page.");
    } else {
        println!("To put it into the draft: gh release upload {tag} \"{}\"", list.display());
    }
    Ok(())
}

/// Where downloads are taken apart. Nothing is there yet.
fn empty_place() -> PathBuf {
    let work = std::env::temp_dir().join(format!("zoomer-release-{}", std::process::id()));
    let _ = fs::remove_dir_all(&work);
    work
}

/// The six that belong to a release, and no other downloads. None has anything in it that we don't know.
fn files(folder: &Path) -> Result<Vec<File>> {
    let mut names: Vec<String> = Vec::new();
    for entry in fs::read_dir(folder).map_err(|e| format!("{}: {e}", folder.display()))? {
        names.push(entry.map_err(|e| e.to_string())?.file_name().to_string_lossy().into_owned());
    }
    // An earlier list is made anew.
    names.retain(|n| n != LIST && n != "SHA256SUMS.txt");
    names.sort();
    if names != DOWNLOADS {
        return Err(format!("There should be these six downloads:\n  {}\nbut there are:\n  {}", DOWNLOADS.join("\n  "), names.join("\n  ")));
    }
    let sums = fs::read_to_string(folder.join("SHA256SUMS.txt")).ok();
    let mut all = Vec::new();
    for name in names {
        let bytes = fs::read(folder.join(&name)).map_err(|e| format!("{name}: {e}"))?;
        let file = File::of(&name, &bytes);
        if file.size == 0 || file.size > update::MOST_BYTES {
            return Err(format!("{name} has {} bytes, which can't be right.", file.size));
        }
        // As text of its own line: a hash, a space, a space or a star, the name.
        let line = |mark| format!("{} {mark}{name}", hex(&file.sha256));
        if sums.as_ref().is_some_and(|s| !s.lines().any(|l| l == line(' ') || l == line('*'))) {
            return Err(format!("{name} isn't the file that SHA256SUMS.txt is about."));
        }
        let work = empty_place();
        let inside = update::unpack(&name, &bytes, &work);
        let _ = fs::remove_dir_all(&work);
        inside.map_err(|e| format!("{name}: {e}"))?;
        all.push(file);
    }
    Ok(all)
}

/// All six were made by GitHub from the commit that is checked out here.
fn came_from(folder: &Path, manifest: &Manifest, commit: &str) -> Result<()> {
    if cfg!(feature = "trial") {
        println!("Not asked, as these are for trying it out.");
        return Ok(());
    }
    for file in &manifest.files {
        gh::verify(&folder.join(&file.name), commit).map_err(|e| format!("{} doesn't seem to be made by GitHub from {commit}: {e}", file.name))?;
        println!("{} was made by GitHub from {commit}.", file.name);
    }
    Ok(())
}

/// The hash of the name on the certificate that Windows downloads are signed with. The name stays
/// the same when the certificate is made anew, which happens every few days.
const SIGNER: &str = "d4abc0b223df86fd36dfa2094909cc1e6247eee3a381d3c6e8cfc6b33d3faee4";

/// Whether Windows takes the signature on this program, and whether it is the owner's.
#[cfg(windows)]
fn signed(program: &Path) -> Result<()> {
    // The path goes by the environment, so nothing in it is ever a command.
    let ask = "$ErrorActionPreference = 'Stop'; $s = Get-AuthenticodeSignature -LiteralPath $env:ZOOMER_PROGRAM; \
        [Console]::OutputEncoding = [Text.UTF8Encoding]::new($false); \"$($s.Status)|$($s.SignerCertificate.Subject)\"";
    let root = std::env::var("SystemRoot").map_err(|e| e.to_string())?;
    let shell = Path::new(&root).join("System32/WindowsPowerShell/v1.0/powershell.exe");
    let out = Command::new(shell)
        .args(["-NoProfile", "-NonInteractive", "-Command", ask])
        .env("ZOOMER_PROGRAM", program)
        // Another edition's modules would not load in this one.
        .env_remove("PSModulePath")
        .output()
        .map_err(|e| format!("PowerShell doesn't run: {e}"))?;
    let said = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    let (status, name) = said.split_once('|').ok_or_else(|| format!("Windows didn't say who signed it: {}", String::from_utf8_lossy(&out.stderr).trim()))?;
    match status {
        "Valid" if hex(&File::of("", name.as_bytes()).sha256) == SIGNER => Ok(()),
        "Valid" => Err(format!("It is signed by somebody else: {name}")),
        _ => Err(format!("Its Windows signature is not valid: {status}")),
    }
}

/// Unpacks the two for this computer the way the updaters do, and asks them who they are.
/// Only on Windows, as nothing else shows who made a program before it runs.
fn try_them(folder: &Path, manifest: &Manifest) -> Result<()> {
    if !cfg!(any(windows, feature = "trial")) {
        println!("The programs are not tried here, as only Windows can tell who signed them.");
        return Ok(());
    }
    let wanted = format!("{}, protocol {}, ", manifest.version, manifest.protocol);
    let release = update::about("").rsplit_once(", release ").and_then(|(_, r)| r.split_once(',')).map_or(String::new(), |(_, trial)| format!(",{trial}"));
    let release = format!(", release {}{release}", manifest.version.tag());
    for kind in [Kind::Game, Kind::Server] {
        let Some(name) = kind.download() else { continue };
        let bytes = fs::read(folder.join(&name)).map_err(|e| format!("{name}: {e}"))?;
        if !manifest.files.contains(&File::of(&name, &bytes)) {
            return Err(format!("{name} has changed since it was looked at."));
        }
        let work = empty_place();
        let result = update::unpack(&name, &bytes, &work).map_err(|e| format!("{name}: {e}")).and_then(|()| {
            let program = kind.program(&work.join(kind.folder()));
            #[cfg(unix)]
            fs::set_permissions(&program, std::os::unix::fs::PermissionsExt::from_mode(0o755)).map_err(|e| e.to_string())?;
            // By itself in a folder, as Windows looks there first for what a program needs.
            #[cfg(windows)]
            let program = {
                let alone = work.join("alone");
                fs::create_dir(&alone).map_err(|e| e.to_string())?;
                let copy = alone.join(kind.thing());
                fs::copy(&program, &copy).map_err(|e| e.to_string())?;
                copy
            };
            #[cfg(all(windows, not(feature = "trial")))]
            signed(&program).map_err(|e| format!("{name}: {e}. It was not started."))?;
            let out = Command::new(&program).arg("--version").output().map_err(|e| format!("{name} doesn't run: {e}"))?;
            Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
        });
        let _ = fs::remove_dir_all(&work);
        let said = result?;
        println!("{name} says: {said}");
        let right = said.split_once(' ').is_some_and(|(_, rest)| rest.starts_with(&wanted)) && said.ends_with(&release);
        if !right {
            return Err(format!("It should be {wanted}...{release}"));
        }
    }
    Ok(())
}

/// The lines below the heading "What is new" in the text of a release, without their dashes.
fn what_is_new(body: &str) -> String {
    let is_heading = |l: &&str| l.starts_with('#');
    let after = body.lines().skip_while(|l| !(is_heading(l) && l.to_ascii_lowercase().contains("what is new"))).skip(1);
    let lines = after.take_while(|l| !is_heading(l)).map(|l| l.trim().trim_start_matches(['-', '*', ' ']).replace(['*', '`'], ""));
    lines.collect::<Vec<_>>().join("\n")
}

fn yes(question: &str) -> Result<bool> {
    print!("{question} Type yes: ");
    let _ = io::stdout().flush();
    let mut answer = String::new();
    io::stdin().read_line(&mut answer).map_err(|e| e.to_string())?;
    Ok(answer.trim() == "yes")
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    /// With somebody else's valid signature, and with none.
    #[test]
    fn only_what_the_owner_signed_is_run() {
        let shell = Path::new(&std::env::var("SystemRoot").unwrap()).join("System32/WindowsPowerShell/v1.0/powershell.exe");
        assert!(signed(&shell).unwrap_err().contains("somebody else"));
        assert!(signed(&std::env::current_exe().unwrap()).unwrap_err().contains("not valid"));
        // One that is there, when somebody wants to know: a program out of a release.
        if let Ok(program) = std::env::var("ZOOMER_SIGNED") {
            signed(Path::new(&program)).unwrap();
        }
    }
}

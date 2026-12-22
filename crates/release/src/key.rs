//! The owner's key: a file that is worth nothing without its passphrase.
//!
//! The secret is locked with AES-256-GCM, by a key that takes about a second to work out from the
//! passphrase, so that nobody who finds the file can try many. The public half is in there in the
//! open, and is part of what the lock protects.

use std::{
    fs,
    io::{Read, Write},
    num::NonZeroU32,
    path::{Path, PathBuf},
};

use aws_lc_rs::{
    aead::{AES_256_GCM, Aad, LessSafeKey, Nonce, UnboundKey},
    pbkdf2, rand,
};
use identity::{Id, Identity};

use crate::Result;

const MAGIC: &[u8] = b"ZOOMER RELEASE KEY 1\n";
const ROUNDS: NonZeroU32 = NonZeroU32::new(3_000_000).unwrap();
const ID: usize = 32;
const SALT: usize = 16;
const SEED: usize = 32;
const TAG: usize = 16;
const SIZE: usize = MAGIC.len() + ID + SALT + SEED + TAG;
const LEAST_LETTERS: usize = 12;

/// In the owner's own folder, away from the repository.
pub fn usual_place() -> Result<PathBuf> {
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).filter(|h| !h.is_empty());
    Ok(PathBuf::from(home.ok_or("Where is your home folder? Use --key.")?).join(".zoomer-release").join("release.key"))
}

pub fn make(path: &Path) -> Result<Id> {
    let folder = path.parent().ok_or("That is no place for a file.")?;
    fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    if path.exists() {
        return Err(format!("There is a key in {} already. It is never replaced: move it away yourself if you must.", path.display()));
    }
    // A key in the repository is one wrong `git add` away from everybody.
    let real = folder.canonicalize().map_err(|e| e.to_string())?;
    if real.ancestors().any(|f| f.join(".git").exists()) {
        return Err(format!("{} is in a git repository. The key must not be.", folder.display()));
    }
    let passphrase = ask("Passphrase for the new key, 12 letters or more: ")?;
    if passphrase.chars().count() < LEAST_LETTERS {
        return Err("That is too short. A few words that don't belong together are good.".into());
    }
    if ask("The same again: ")? != passphrase {
        return Err("Those were two different ones.".into());
    }
    let owner = Identity::new().map_err(|e| e.to_string())?;
    let locked = lock(&owner, passphrase.as_bytes(), ROUNDS)?;
    let mut options = fs::OpenOptions::new();
    // Never over another one.
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options.open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    file.write_all(&locked).and_then(|()| file.sync_all()).map_err(|e| e.to_string())?;
    // Before anybody relies on it.
    if unlock(&read(path)?, passphrase.as_bytes(), ROUNDS)?.id() != owner.id() {
        return Err("The key can't be read again, so don't use it.".into());
    }
    Ok(owner.id())
}

/// Whose key it is, without its passphrase. `open` finds out whether that is true.
pub fn public(path: &Path) -> Result<Id> {
    let all = read(path)?;
    Ok(Id(all[MAGIC.len()..][..ID].try_into().expect("that long")))
}

pub fn open(path: &Path) -> Result<Identity> {
    let all = read(path)?;
    unlock(&all, ask("Passphrase: ")?.as_bytes(), ROUNDS)
}

fn read(path: &Path) -> Result<Vec<u8>> {
    let mut all = Vec::new();
    let file = fs::File::open(path).map_err(|e| format!("There is no key in {}: {e}", path.display()))?;
    file.take(SIZE as u64 + 1).read_to_end(&mut all).map_err(|e| e.to_string())?;
    if all.len() != SIZE || !all.starts_with(MAGIC) {
        return Err(format!("{} is no key for releases.", path.display()));
    }
    Ok(all)
}

/// Everything in front of the secret goes into the lock too. No nonce is ever used twice, as every
/// file has a salt and so a key of its own.
fn cipher(passphrase: &[u8], salt: &[u8], rounds: NonZeroU32) -> Result<(LessSafeKey, Nonce)> {
    let mut key = [0; 32];
    pbkdf2::derive(pbkdf2::PBKDF2_HMAC_SHA512, rounds, salt, passphrase, &mut key);
    let key = UnboundKey::new(&AES_256_GCM, &key).map_err(|_| "no cipher")?;
    Ok((LessSafeKey::new(key), Nonce::assume_unique_for_key([0; 12])))
}

fn lock(owner: &Identity, passphrase: &[u8], rounds: NonZeroU32) -> Result<Vec<u8>> {
    let mut salt = [0; SALT];
    rand::fill(&mut salt).map_err(|_| "This computer has no good random numbers.")?;
    let head = [MAGIC, &owner.id().0, &salt].concat();
    let mut secret = owner.seed().map_err(|e| e.to_string())?.to_vec();
    let (key, nonce) = cipher(passphrase, &salt, rounds)?;
    key.seal_in_place_append_tag(nonce, Aad::from(&head), &mut secret).map_err(|_| "could not lock the key")?;
    Ok([head, secret].concat())
}

fn unlock(all: &[u8], passphrase: &[u8], rounds: NonZeroU32) -> Result<Identity> {
    let (head, secret) = all.split_at(SIZE - SEED - TAG);
    let (key, nonce) = cipher(passphrase, &head[MAGIC.len() + ID..], rounds)?;
    let mut secret = secret.to_vec();
    let seed = key.open_in_place(nonce, Aad::from(head), &mut secret).map_err(|_| "That is not the passphrase, or the key is damaged.")?;
    let seed: &[u8; SEED] = (&*seed).try_into().map_err(|_| "The key is damaged.")?;
    Identity::from_seed(seed).map_err(|e| e.to_string())
}

/// Without showing it.
fn ask(question: &str) -> Result<String> {
    #[cfg(feature = "trial")]
    if let Ok(passphrase) = std::env::var("ZOOMER_TRIAL_PASSPHRASE") {
        return Ok(passphrase);
    }
    eprint!("{question}");
    let _quiet = quiet::Quiet::new().ok_or("\nOnly from a terminal, so that nobody sees it. On Windows use PowerShell, not Git Bash.")?;
    let mut line = String::new();
    let result = std::io::stdin().read_line(&mut line);
    eprintln!();
    result.map_err(|e| e.to_string())?;
    Ok(line.trim_end_matches(['\r', '\n']).into())
}

/// The terminal shows nothing of what is typed until this is dropped.
#[cfg(windows)]
mod quiet {
    use std::ffi::c_void;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetStdHandle(which: u32) -> *mut c_void;
        fn GetConsoleMode(handle: *mut c_void, mode: *mut u32) -> i32;
        fn SetConsoleMode(handle: *mut c_void, mode: u32) -> i32;
    }
    const IN: u32 = -10_i32 as u32;
    const ECHO: u32 = 4;

    pub struct Quiet(*mut c_void, u32);

    impl Quiet {
        pub fn new() -> Option<Self> {
            let mut mode = 0;
            // SAFETY: fails without harm if it isn't a console.
            unsafe {
                let handle = GetStdHandle(IN);
                (GetConsoleMode(handle, &mut mode) != 0 && SetConsoleMode(handle, mode & !ECHO) != 0).then_some(Self(handle, mode))
            }
        }
    }

    impl Drop for Quiet {
        fn drop(&mut self) {
            // SAFETY: the same console as before.
            unsafe { SetConsoleMode(self.0, self.1) };
        }
    }
}

#[cfg(unix)]
mod quiet {
    use rustix::termios::{LocalModes, OptionalActions, Termios, tcgetattr, tcsetattr};

    pub struct Quiet(Termios);

    impl Quiet {
        pub fn new() -> Option<Self> {
            let before = tcgetattr(std::io::stdin()).ok()?;
            let mut mode = before.clone();
            mode.local_modes -= LocalModes::ECHO;
            tcsetattr(std::io::stdin(), OptionalActions::Flush, &mode).ok()?;
            Some(Self(before))
        }
    }

    impl Drop for Quiet {
        fn drop(&mut self) {
            let _ = tcsetattr(std::io::stdin(), OptionalActions::Now, &self.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_key_opens_only_with_its_passphrase() {
        let few = NonZeroU32::new(10).unwrap();
        let owner = Identity::new().unwrap();
        let locked = lock(&owner, b"seven quiet boats", few).unwrap();
        assert_eq!(locked.len(), SIZE);
        assert!(!locked.windows(SEED).any(|w| w == owner.seed().unwrap()));
        assert_eq!(unlock(&locked, b"seven quiet boats", few).unwrap().id(), owner.id());
        assert!(unlock(&locked, b"seven quiet goats", few).is_err());
        // Also not if somebody puts another public half in front.
        for at in [MAGIC.len(), MAGIC.len() + ID, SIZE - 1] {
            let mut bad = locked.clone();
            bad[at] ^= 1;
            assert!(unlock(&bad, b"seven quiet boats", few).is_err());
        }
    }
}

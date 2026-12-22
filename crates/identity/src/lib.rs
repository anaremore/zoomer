//! Who a player is, without accounts: a key pair made on first start. The secret half
//! never leaves the player's PC, and a signature by it proves who sent something.
//!
//! Signatures are ML-DSA-65 (FIPS 204), which is made to resist quantum computers. The
//! code is AWS-LC's, through the maintained crate `aws-lc-rs`. The key file and every
//! signature start with the number of the algorithm, so another can take over later.
//!
//! What gets signed always starts with what it is for, so that a signature for one
//! purpose is worthless for any other.

pub mod boards;
pub mod friends;

use aws_lc_rs::{
    digest,
    signature::{KeyPair, ML_DSA_65, ML_DSA_65_SIGNING, PqdsaKeyPair, UnparsedPublicKey},
};
use sim::Recording;
use std::{
    fmt, fs,
    io::{self, Read, Write},
    path::Path,
    sync::atomic::{AtomicU32, Ordering},
};

/// Number of ML-DSA-65 in everything that is stored or sent.
const ML_DSA: u8 = 1;
const PUBLIC: usize = 1952;
const SIGNATURE: usize = 3309;

/// The key is kept next to the settings, in a file of its own.
pub const FILE: &str = "identity.key";
const KEY_MAGIC: [u8; 4] = *b"ZKEY";
const SEED: usize = 32;
const KEY_FILE: usize = KEY_MAGIC.len() + 1 + SEED;

/// What a signature is for. Every use gets its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Purpose {
    /// "I played this round."
    Recording,
    /// "This is the traffic of the week", by a server.
    Week,
    /// "This is how I want to be on the leaderboards."
    Card,
    /// "This is me, in this seat of this server."
    Enter,
    /// "I want to be friends with you", or "yes".
    Friend,
    /// "This is me, and I want to hear from my friends."
    Meet,
    /// "This is a release of Zoomer", by its owner. See `crates/update`.
    Release,
}

impl Purpose {
    /// What is really signed: neither label can be the start of the other, as both end
    /// in a zero.
    fn message(self, body: &[u8]) -> Vec<u8> {
        let label: &[u8] = match self {
            Purpose::Recording => b"zoomer recording 1\0",
            Purpose::Week => b"zoomer week 1\0",
            Purpose::Card => b"zoomer card 1\0",
            Purpose::Enter => b"zoomer enter 1\0",
            Purpose::Friend => b"zoomer friend 1\0",
            Purpose::Meet => b"zoomer meet 1\0",
            Purpose::Release => b"zoomer release 1\0",
        };
        [label, body].concat()
    }
}

/// A player, wherever they show up: a hash of their public key.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Id(pub [u8; 32]);

impl Id {
    fn of(algorithm: u8, public: &[u8]) -> Self {
        Self(digest_of(&[b"zoomer player\0", &[algorithm], public]))
    }

    /// Enough of it to tell people with the same name apart.
    pub fn tag(&self) -> [u8; 4] {
        [self.0[0], self.0[1], self.0[2], self.0[3]]
    }
}

/// SHA-256 of all parts, one after the other.
pub fn digest_of(parts: &[&[u8]]) -> [u8; 32] {
    let mut hash = digest::Context::new(&digest::SHA256);
    parts.iter().for_each(|p| hash.update(p));
    let mut out = [0; 32];
    out.copy_from_slice(hash.finish().as_ref());
    out
}

impl fmt::Display for Id {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        self.0.iter().try_for_each(|b| write!(f, "{b:02x}"))
    }
}

impl fmt::Debug for Id {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "Id({self})")
    }
}

/// The player at this PC. Printing it never shows the secret.
pub struct Identity {
    keys: PqdsaKeyPair,
}

impl fmt::Debug for Identity {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "Identity({})", self.id())
    }
}

fn broken(what: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, what)
}

impl Identity {
    pub fn new() -> io::Result<Self> {
        let keys = PqdsaKeyPair::generate(&ML_DSA_65_SIGNING).map_err(|_| io::Error::other("could not make a key"))?;
        Ok(Self { keys })
    }

    /// The secret itself, for whoever keeps it in another way: the owner's key for releases is
    /// locked with a passphrase. The game never needs this.
    pub fn seed(&self) -> io::Result<[u8; SEED]> {
        let seed = self.keys.seed().map_err(|_| broken("a key without a seed"))?;
        seed.as_ref().try_into().map_err(|_| broken("a key with an odd seed"))
    }

    pub fn from_seed(seed: &[u8; SEED]) -> io::Result<Self> {
        let keys = PqdsaKeyPair::from_seed(&ML_DSA_65_SIGNING, seed).map_err(|_| broken("an odd seed"))?;
        Ok(Self { keys })
    }

    /// Reads the key from a folder, or makes one the first time. A file that can't be
    /// read is left alone: it may be the only copy of who somebody is.
    pub fn open(folder: &Path) -> io::Result<Self> {
        let path = folder.join(FILE);
        match Self::load(&path) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            result => return result,
        }
        fs::create_dir_all(folder)?;
        let new = Self::new()?;
        // Complete before it gets its name, so a power cut never leaves half a key.
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let count = COUNT.fetch_add(1, Ordering::Relaxed);
        let fresh = folder.join(format!("{FILE}.{}.{count}.tmp", std::process::id()));
        let result = new.write(&fresh).and_then(|()| match fs::hard_link(&fresh, &path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists || path.exists() => Err(io::ErrorKind::AlreadyExists.into()),
            // Some disks know no links.
            Err(_) => fs::rename(&fresh, &path),
        });
        let _ = fs::remove_file(&fresh);
        match result {
            Ok(()) => Ok(new),
            // Another copy of the game was quicker.
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => Self::load(&path),
            Err(e) => Err(e),
        }
    }

    fn load(path: &Path) -> io::Result<Self> {
        let file = fs::File::open(path)?;
        only_for_owner(&file)?;
        // One byte more than there should be, to notice files that are too long.
        let mut data = Vec::with_capacity(KEY_FILE + 1);
        file.take(KEY_FILE as u64 + 1).read_to_end(&mut data)?;
        let seed = data.strip_prefix(&KEY_MAGIC).ok_or_else(|| broken("not a key file"))?;
        let seed = seed.strip_prefix(&[ML_DSA]).ok_or_else(|| broken("a key for a newer version of the game"))?;
        let keys = PqdsaKeyPair::from_seed(&ML_DSA_65_SIGNING, seed).map_err(|_| broken("a damaged key file"))?;
        Ok(Self { keys })
    }

    fn write(&self, path: &Path) -> io::Result<()> {
        let mut options = fs::OpenOptions::new();
        options.write(true).create_new(true);
        // On Windows the folder belongs to the player's profile, which other users
        // can't read, and new files take that over.
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let seed = self.seed()?;
        let mut file = options.open(path)?;
        file.write_all(&KEY_MAGIC)?;
        file.write_all(&[ML_DSA])?;
        file.write_all(&seed)?;
        file.sync_all()
    }

    fn public(&self) -> &[u8] {
        self.keys.public_key().as_ref()
    }

    pub fn id(&self) -> Id {
        Id::of(ML_DSA, self.public())
    }

    /// Algorithm, public key and signature, for `check`.
    pub fn sign(&self, purpose: Purpose, body: &[u8]) -> io::Result<Vec<u8>> {
        let mut out = Vec::with_capacity(PROOF + body.len());
        out.push(ML_DSA);
        out.extend(self.public());
        let at = out.len();
        out.resize(at + SIGNATURE, 0);
        let size = self.keys.sign(&purpose.message(body), &mut out[at..]);
        if size != Ok(SIGNATURE) || out.len() != PROOF {
            return Err(io::Error::other("could not sign"));
        }
        Ok(out)
    }

    /// The round with our signature in front, ready to be stored or sent.
    pub fn sign_recording(&self, recording: &Recording) -> io::Result<Vec<u8>> {
        self.sign_whole(Purpose::Recording, &recording.encode())
    }

    /// The signature with what it is about behind it, for `open`.
    pub fn sign_whole(&self, purpose: Purpose, body: &[u8]) -> io::Result<Vec<u8>> {
        let mut out = self.sign(purpose, body)?;
        out.extend(body);
        Ok(out)
    }
}

/// Makes sure that nobody but the owner can read it, even if it was copied here.
fn only_for_owner(file: &fs::File) -> io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if file.metadata()?.permissions().mode() & 0o077 != 0 {
            file.set_permissions(fs::Permissions::from_mode(0o600))?;
        }
    }
    let _ = file;
    Ok(())
}

/// Bytes in front of whatever is signed.
pub const PROOF: usize = 1 + PUBLIC + SIGNATURE;

/// Why something signed is refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// Too short, too long, or from an algorithm that we don't know.
    Garbage,
    /// Somebody else signed it, or something else, or for another purpose.
    Signature,
    Recording(sim::Refused),
}

/// Who signed `body` for this purpose, if anybody did.
pub fn check(purpose: Purpose, proof: &[u8], body: &[u8]) -> Result<Id, Refused> {
    if proof.len() != PROOF || proof[0] != ML_DSA {
        return Err(Refused::Garbage);
    }
    let (public, signature) = proof[1..].split_at(PUBLIC);
    UnparsedPublicKey::new(&ML_DSA_65, public)
        .verify(&purpose.message(body), signature)
        .map_err(|_| Refused::Signature)?;
    Ok(Id::of(ML_DSA, public))
}

/// Takes in what `Identity::sign_whole` gave: who signed it, and what.
pub fn open(purpose: Purpose, data: &[u8]) -> Result<(Id, &[u8]), Refused> {
    let (proof, body) = data.split_at_checked(PROOF).ok_or(Refused::Garbage)?;
    Ok((check(purpose, proof, body)?, body))
}

/// Takes in what `Identity::sign_recording` gave: who played, and the round. Says nothing
/// yet about whether it is true: see `Recording::check` and `Recording::replay`.
///
/// Signing the same round twice gives different bytes. To find duplicates, compare what
/// comes after the first `PROOF` bytes.
pub fn open_recording(data: &[u8]) -> Result<(Id, Recording), Refused> {
    if data.len() > PROOF + sim::MOST_BYTES {
        return Err(Refused::Garbage);
    }
    let (id, body) = open(Purpose::Recording, data)?;
    Ok((id, Recording::decode(body).map_err(Refused::Recording)?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::{CarKind, Mode, Phase, Recorder, Road, Setup, bot};

    fn round() -> Recording {
        let setup = Setup { road: Road::LongDrive, mode: Mode::Race, density: 0, car: CarKind::Police, harm: Default::default(), weather: Default::default(), seed: 4 };
        let (mut world, mut recorder, mut wanted) = (setup.world(), Recorder::new(setup), Default::default());
        while world.phase != Phase::Done {
            if world.tick % 8 == 0 {
                wanted = bot::drive(&world);
            }
            world.step(recorder.take(wanted), &mut Vec::new());
        }
        recorder.finish(&world).unwrap()
    }

    fn folder(name: &str) -> std::path::PathBuf {
        let folder = std::env::temp_dir().join(format!("zoomer-identity-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        folder
    }

    #[test]
    fn a_signed_round_says_who_played_it() {
        let (me, other) = (Identity::new().unwrap(), Identity::new().unwrap());
        assert_ne!(me.id(), other.id());
        let round = round();
        let signed = me.sign_recording(&round).unwrap();
        let start = std::time::Instant::now();
        assert_eq!(open_recording(&signed), Ok((me.id(), round.clone())));
        println!("{} bytes, {PROOF} of them to prove who, opened in {:?}", signed.len(), start.elapsed());
        assert_eq!(round.check(), Ok(()));
        assert_eq!(round.replay(), Ok(round.claim));

        // Putting another name on it, or changing anything, is noticed.
        let theirs = other.sign_recording(&round).unwrap();
        let swapped = [&theirs[..1 + PUBLIC], &signed[1 + PUBLIC..]].concat();
        assert_eq!(open_recording(&swapped), Err(Refused::Signature));
        for at in [1, 1 + PUBLIC, PROOF - 1, PROOF, PROOF + 20, signed.len() - 1] {
            let mut bad = signed.clone();
            bad[at] ^= 1;
            assert_eq!(open_recording(&bad), Err(Refused::Signature), "{at}");
        }
        let mut newer = signed.clone();
        newer[0] = 2;
        assert_eq!(open_recording(&newer), Err(Refused::Garbage));
        for length in [0, 1, PROOF - 1, PROOF, signed.len() - 1] {
            assert!(open_recording(&signed[..length]).is_err());
        }
        assert_eq!(open_recording(&vec![1; PROOF + sim::MOST_BYTES + 1]), Err(Refused::Garbage));
        // Properly signed nonsense is still nonsense.
        let mut nonsense = me.sign(Purpose::Recording, b"hello").unwrap();
        nonsense.extend(b"hello");
        assert_eq!(open_recording(&nonsense), Err(Refused::Recording(sim::Refused::Garbage)));
    }

    #[test]
    fn signatures_only_count_for_their_purpose() {
        let me = Identity::new().unwrap();
        let proof = me.sign(Purpose::Recording, b"body").unwrap();
        assert_eq!(check(Purpose::Recording, &proof, b"body"), Ok(me.id()));
        // What a careless server might get us to sign without a purpose.
        let mut bare = proof.clone();
        me.keys.sign(b"body", &mut bare[1 + PUBLIC..]).unwrap();
        assert_eq!(check(Purpose::Recording, &bare, b"body"), Err(Refused::Signature));
    }

    #[test]
    fn the_key_is_made_once_and_kept() {
        let folder = folder("kept");
        let me = Identity::open(&folder).unwrap();
        assert_eq!(Identity::open(&folder).unwrap().id(), me.id());
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 1, "nothing else is left behind");
        // Nothing that gets printed gives it away.
        let secret = fs::read(folder.join(FILE)).unwrap();
        let secret: String = secret[KEY_FILE - SEED..].iter().map(|b| format!("{b:02x}")).collect();
        let shown = format!("{me:?} {}", me.id());
        assert!(!shown.contains(&secret) && !shown.contains(&secret[..16]));
        fs::remove_dir_all(folder).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn only_the_owner_can_read_it() {
        use std::os::unix::fs::PermissionsExt;
        let folder = folder("mode");
        Identity::open(&folder).unwrap();
        let path = folder.join(FILE);
        let mode = || fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(), 0o600);
        // A copy from somewhere else is closed off again.
        fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
        Identity::open(&folder).unwrap();
        assert_eq!(mode(), 0o600);
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_damaged_key_is_never_replaced() {
        let folder = folder("damaged");
        fs::create_dir_all(&folder).unwrap();
        for bad in [&b""[..], b"ZKEY", b"ZKEY\x02somebody else's idea of a key file", &[7; 100]] {
            fs::write(folder.join(FILE), bad).unwrap();
            assert!(Identity::open(&folder).is_err());
            assert_eq!(fs::read(folder.join(FILE)).unwrap(), bad);
        }
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn copies_of_the_game_starting_together_agree() {
        let folder = folder("race");
        let ids: Vec<Id> = std::thread::scope(|s| {
            let all: Vec<_> = (0..8).map(|_| s.spawn(|| Identity::open(&folder).unwrap().id())).collect();
            all.into_iter().map(|t| t.join().unwrap()).collect()
        });
        let kept = Identity::open(&folder).unwrap().id();
        assert!(ids.iter().all(|id| *id == kept));
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 1);
        fs::remove_dir_all(folder).unwrap();
    }
}

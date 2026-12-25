//! Takes the downloads apart, zip and tar.gz. Only the simplest kind of either, which is what
//! `scripts/download.sh` makes. Everything else is refused: links, folders outside, odd names.
//!
//! What games and servers bring here was signed, so for them this only matters if that ever fails.
//! The owner's tool looks into the downloads with it before they are signed.

use std::{
    collections::HashSet,
    fs, io,
    io::{Read, Write},
    path::Path,
};

use flate2::read::{DeflateDecoder, GzDecoder};

use crate::{Kind, place::PAPERS};

const MOST_FILES: usize = 100;
const MOST_BYTES: u64 = 1024 * 1024 * 1024;
const MOST_NAME: usize = 100;

/// All that is in each download besides `PAPERS`. Windows and others look for libraries next to a program
/// first, so nothing else may lie there when it starts.
///
/// Whoever has this version only takes downloads with exactly these. Once a name here is added, changed or
/// removed, they can't update by themselves any more.
const CONTENTS: [(&str, Kind, &[&str]); 6] = [
    ("Zoomer-linux-x64.tar.gz", Kind::Game, &["zoomer", "zoomer.png"]),
    (
        "Zoomer-mac-apple-silicon.zip",
        Kind::Game,
        &[
            "Zoomer.app/Contents/Info.plist",
            "Zoomer.app/Contents/MacOS/Zoomer",
            "Zoomer.app/Contents/Resources/LICENSE.txt",
            "Zoomer.app/Contents/Resources/Licences of libraries.txt",
            "Zoomer.app/Contents/Resources/Zoomer.icns",
            "Zoomer.app/Contents/_CodeSignature/CodeResources",
        ],
    ),
    ("Zoomer-server-linux-x64.tar.gz", Kind::Server, &["zoomer-server"]),
    ("Zoomer-server-mac-apple-silicon.zip", Kind::Server, &["zoomer-server"]),
    ("Zoomer-server-windows-x64.zip", Kind::Server, &["zoomer-server.exe"]),
    ("Zoomer-windows-x64.zip", Kind::Game, &["Zoomer.exe"]),
];

fn bad(why: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, format!("the download can't be unpacked: {why}"))
}

/// Unpacks one of `DOWNLOADS` into a new folder, if all that belongs to it is there and nothing else.
pub fn unpack(download: &str, bytes: &[u8], into: &Path) -> io::Result<()> {
    let (_, kind, files) = CONTENTS.into_iter().find(|c| c.0 == download).ok_or_else(|| bad("it is none of ours"))?;
    let known: Vec<String> = files.iter().chain(&PAPERS).map(|file| format!("{}/{file}", kind.folder())).collect();
    // No name can be there twice.
    if take_apart(download, bytes, kind.folder(), Some(&known), into)? != known.len() {
        return Err(bad("something is missing in it"));
    }
    Ok(())
}

/// All of it is in the folder `top`, or nothing is right. Says how many files there were.
fn take_apart(name: &str, bytes: &[u8], top: &str, known: Option<&[String]>, into: &Path) -> io::Result<usize> {
    fs::create_dir(into)?;
    let mut out = Out { into, top, known, names: HashSet::new(), files: 0, left: MOST_BYTES };
    if name.ends_with(".zip") { zip(bytes, &mut out) } else { tar(GzDecoder::new(bytes), &mut out) }?;
    Ok(out.files)
}

struct Out<'a> {
    into: &'a Path,
    top: &'a str,
    /// The only files there may be, if that is known.
    known: Option<&'a [String]>,
    names: HashSet<String>,
    files: usize,
    left: u64,
}

impl Out<'_> {
    /// The parts of a name, if it is a harmless one on every system.
    fn check<'n>(&mut self, name: &'n str) -> io::Result<Vec<&'n str>> {
        let parts: Vec<&str> = name.trim_end_matches('/').split('/').collect();
        let fine = |part: &&str| {
            let stem = part.split('.').next().unwrap_or("").trim_end().to_ascii_uppercase();
            let device = ["CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$"].contains(&&*stem)
                || stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT"));
            let letters = part.bytes().all(|b| b.is_ascii_alphanumeric() || b" ._-,()+".contains(&b));
            !part.is_empty() && letters && !device && !part.ends_with(['.', ' ']) && !part.starts_with(' ')
        };
        if name.len() > MOST_NAME || parts[0] != self.top || !parts.iter().all(fine) {
            return Err(bad(&format!("odd name {name:?}")));
        }
        if self.names.len() >= MOST_FILES || !self.names.insert(parts.join("/").to_ascii_lowercase()) {
            return Err(bad("too many files, or one of them twice"));
        }
        Ok(parts)
    }

    fn folder(&mut self, name: &str) -> io::Result<()> {
        let path = self.check(name)?.join("/");
        let holds = |file: &String| file.strip_prefix(&*path).is_some_and(|rest| rest.starts_with('/'));
        if self.known.is_some_and(|known| !known.iter().any(holds)) {
            return Err(bad(&format!("{name:?} doesn't belong in it")));
        }
        fs::create_dir_all(self.into.join(path))
    }

    fn file(&mut self, name: &str, size: u64, from: &mut dyn Read) -> io::Result<()> {
        let path = self.check(name)?.join("/");
        if self.known.is_some_and(|known| !known.contains(&path)) {
            return Err(bad(&format!("{name:?} doesn't belong in it")));
        }
        self.files += 1;
        let path = self.into.join(path);
        self.left = self.left.checked_sub(size).ok_or_else(|| bad("too large"))?;
        fs::create_dir_all(path.parent().expect("it is in a folder"))?;
        let mut file = fs::File::create_new(path)?;
        if io::copy(&mut from.take(size), &mut file)? != size {
            return Err(bad("a file is cut off"));
        }
        file.flush()?;
        // On the disk before anything is replaced with it.
        file.sync_all()
    }
}

fn tar(mut from: impl Read, out: &mut Out) -> io::Result<()> {
    let mut head = [0; 512];
    loop {
        from.read_exact(&mut head)?;
        if head.iter().all(|b| *b == 0) {
            return Ok(());
        }
        let text = |from: usize, to: usize| {
            let field = head[from..to].split(|b| *b == 0).next().unwrap_or(&[]);
            std::str::from_utf8(field).map_err(|_| bad("odd letters"))
        };
        let number = |from, to| u64::from_str_radix(text(from, to)?.trim(), 8).map_err(|_| bad("odd numbers"));
        let sum: u64 = head.iter().enumerate().map(|(i, b)| if (148..156).contains(&i) { 32 } else { u64::from(*b) }).sum();
        if number(148, 156)? != sum || !text(345, 500)?.is_empty() {
            return Err(bad("a damaged entry"));
        }
        let (name, size) = (text(0, 100)?.to_owned(), number(124, 136)?);
        match head[156] {
            b'0' | 0 => {
                out.file(&name, size, &mut from)?;
                let rest = (512 - size % 512) % 512;
                from.read_exact(&mut [0; 512][..rest as usize])?;
            }
            b'5' if size == 0 => out.folder(&name)?,
            _ => return Err(bad("it has more than files and folders")),
        }
    }
}

fn zip(all: &[u8], out: &mut Out) -> io::Result<()> {
    let cut = || bad("it is cut off");
    let part = |at: usize, count: usize| at.checked_add(count).and_then(|end| all.get(at..end)).ok_or_else(cut);
    let two = |at: usize| part(at, 2).map(|b| u16::from_le_bytes([b[0], b[1]]) as usize);
    let four = |at: usize| part(at, 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize);
    // The end says where the list of files is. Behind it there may only be its comment.
    let last = all.len().checked_sub(22).ok_or_else(cut)?;
    let end = (last.saturating_sub(0xffff)..=last)
        .rev()
        .find(|at| all[*at..].starts_with(b"PK\x05\x06") && two(at + 20).is_ok_and(|n| at + 22 + n == all.len()))
        .ok_or_else(|| bad("it is no zip"))?;
    let (count, mut at) = (two(end + 10)?, four(end + 16)?);
    for _ in 0..count {
        if part(at, 4)? != b"PK\x01\x02" {
            return Err(bad("a damaged list"));
        }
        let (made_by, flags, method) = (two(at + 4)? >> 8, two(at + 8)?, two(at + 10)?);
        let (packed, size, start) = (four(at + 20)?, four(at + 24)?, four(at + 42)?);
        let (name, more) = (two(at + 28)?, two(at + 30)? + two(at + 32)?);
        let kind = (four(at + 38)? >> 16) & 0o170000;
        let raw = part(at + 46, name)?;
        at += 46 + name + more;
        if flags & 1 != 0 || packed == u32::MAX as usize || size == u32::MAX as usize {
            return Err(bad("a kind of zip that we don't know"));
        }
        // Made by Unix or macOS, where it can be a link or worse.
        if matches!(made_by, 3 | 19) && !matches!(kind, 0 | 0o100000 | 0o040000) {
            return Err(bad("it has more than files and folders"));
        }
        let name = std::str::from_utf8(raw).map_err(|_| bad("odd letters"))?;
        if name.ends_with('/') {
            out.folder(name)?;
            continue;
        }
        let head = part(start, 30)?;
        let (own, extra) = (two(start + 26)?, two(start + 28)?);
        if !head.starts_with(b"PK\x03\x04") || part(start + 30, own)? != raw {
            return Err(bad("a damaged entry"));
        }
        let mut data = part(start + 30 + own + extra, packed)?;
        match method {
            0 if packed == size => out.file(name, size as u64, &mut data)?,
            8 => out.file(name, size as u64, &mut DeflateDecoder::new(data))?,
            _ => return Err(bad("a kind of zip that we don't know")),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::{Compression, write::{DeflateEncoder, GzEncoder}};

    fn tar_of(entries: &[(&str, u8, &[u8])]) -> Vec<u8> {
        let mut gz = GzEncoder::new(Vec::new(), Compression::fast());
        for (name, kind, data) in entries {
            let mut h = [0u8; 512];
            h[..name.len()].copy_from_slice(name.as_bytes());
            h[124..135].copy_from_slice(format!("{:011o}", data.len()).as_bytes());
            h[156] = *kind;
            h[148..156].fill(b' ');
            let sum: u32 = h.iter().map(|b| u32::from(*b)).sum();
            h[148..155].copy_from_slice(format!("{sum:06o}\0").as_bytes());
            gz.write_all(&h).unwrap();
            gz.write_all(data).unwrap();
            gz.write_all(&vec![0; (512 - data.len() % 512) % 512]).unwrap();
        }
        gz.write_all(&[0; 1024]).unwrap();
        gz.finish().unwrap()
    }

    /// Name, mode, what is in it, and how large it claims to be.
    fn zip_of(entries: &[(&str, u32, &[u8], usize)]) -> Vec<u8> {
        let (mut all, mut list) = (Vec::new(), Vec::new());
        for (name, mode, data, size) in entries {
            let mut packed = DeflateEncoder::new(Vec::new(), Compression::fast());
            packed.write_all(data).unwrap();
            let packed = packed.finish().unwrap();
            let sizes = [[0; 4], (packed.len() as u32).to_le_bytes(), (*size as u32).to_le_bytes(), [name.len() as u8, 0, 0, 0]].concat();
            let start = all.len() as u32;
            all.extend([&b"PK\x03\x04\x14\0\0\0\x08\0\0\0\0\0"[..], &sizes, name.as_bytes(), &packed].concat());
            list.extend([&b"PK\x01\x02\x14\x03\x14\0\0\0\x08\0\0\0\0\0"[..], &sizes, &[0; 6], &(mode << 16).to_le_bytes(), &start.to_le_bytes(), name.as_bytes()].concat());
        }
        let (at, size, n) = (all.len() as u32, list.len() as u32, entries.len() as u8);
        [all, list, vec![b'P', b'K', 5, 6, 0, 0, 0, 0, n, 0, n, 0], size.to_le_bytes().into(), at.to_le_bytes().into(), vec![0, 0]].concat()
    }

    #[test]
    fn nothing_hostile_is_unpacked() {
        let base = std::env::temp_dir().join(format!("zoomer-unpack-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).unwrap();
        let mut count = 0;
        let mut try_it = |name: &str, bytes: &[u8]| {
            count += 1;
            let into = base.join(count.to_string());
            take_apart(name, bytes, "Zoomer", None, &into).map(|_| into)
        };
        let good = try_it("a.zip", &zip_of(&[("Zoomer/", 0o40755, b"", 0), ("Zoomer/a b.txt", 0o100644, b"hello", 5)])).unwrap();
        assert_eq!(fs::read(good.join("Zoomer/a b.txt")).unwrap(), b"hello");
        let good = try_it("a.tar.gz", &tar_of(&[("Zoomer/", b'5', b""), ("Zoomer/x", b'0', &[7; 700]), ("Zoomer/y", b'0', b"z")])).unwrap();
        assert_eq!(fs::read(good.join("Zoomer/x")).unwrap(), [7; 700]);
        assert_eq!(fs::read(good.join("Zoomer/y")).unwrap(), b"z");

        for name in [
            "../evil", "Zoomer/../../evil", "/evil", "C:/evil", "Zoomer/C:evil", "Zoomer\\..\\evil", "Zoomer/a:b", "evil", "Zoomer//x",
            "Zoomer/./x", "Zoomer/nul.txt", "Zoomer/com1", "Zoomer/x.", "Zoomer/x ", "Zoomer/\u{202e}x", "Other/x",
        ] {
            assert!(try_it("a.zip", &zip_of(&[(name, 0o100644, b"x", 1)])).is_err(), "{name:?}");
            assert!(try_it("a.tar.gz", &tar_of(&[(name, b'0', b"x")])).is_err(), "{name:?}");
        }
        for kind in *b"123467xgLK" {
            assert!(try_it("a.tar.gz", &tar_of(&[("Zoomer/x", kind, b"")])).is_err(), "{kind}");
        }
        assert!(try_it("a.zip", &zip_of(&[("Zoomer/x", 0o120777, b"/etc", 4)])).is_err(), "a link");
        assert!(try_it("a.zip", &zip_of(&[("Zoomer/x", 0o100644, b"x", 1), ("zoomer/X", 0o100644, b"x", 1)])).is_err());
        assert!(try_it("a.zip", &zip_of(&[("Zoomer/x", 0o100644, b"x", 1), ("Zoomer/X", 0o100644, b"x", 1)])).is_err(), "twice");
        assert!(try_it("a.zip", &zip_of(&[("Zoomer/x", 0o100644, b"x", 2)])).is_err(), "shorter than it says");
        let huge = zip_of(&[("Zoomer/x", 0o100644, b"x", 0x7000_0000)]);
        assert!(try_it("a.zip", &huge).is_err(), "too large");
        let names: Vec<String> = (0..=MOST_FILES).map(|i| format!("Zoomer/{i}")).collect();
        let many: Vec<_> = names.iter().map(|n| (&**n, 0o100644, &b"x"[..], 1)).collect();
        assert!(try_it("a.zip", &zip_of(&many)).is_err(), "too many");
        // Damaged anywhere, it never panics.
        let whole = zip_of(&[("Zoomer/x", 0o100644, b"hello", 5)]);
        for at in 0..whole.len() {
            let _ = try_it("a.zip", &whole[..at]);
            let mut odd = whole.clone();
            odd[at] ^= 0xff;
            let _ = try_it("a.zip", &odd);
        }
        assert!(!base.parent().unwrap().join("evil").exists() && !base.join("evil").exists());
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn a_download_has_all_that_belongs_to_it_and_nothing_else() {
        let into = std::env::temp_dir().join(format!("zoomer-contents-{}", std::process::id()));
        for download in crate::DOWNLOADS {
            let try_it = |names: &[String]| {
                let _ = fs::remove_dir_all(&into);
                let bytes = if download.ends_with(".zip") {
                    zip_of(&names.iter().map(|n| (&**n, 0o100644, &b"x"[..], 1)).collect::<Vec<_>>())
                } else {
                    tar_of(&names.iter().map(|n| (&**n, b'0', &b"x"[..])).collect::<Vec<_>>())
                };
                unpack(download, &bytes, &into)
            };
            let (_, kind, files) = CONTENTS.into_iter().find(|c| c.0 == download).unwrap();
            let right: Vec<String> = files.iter().chain(&PAPERS).map(|f| format!("{}/{f}", kind.folder())).collect();
            try_it(&right).unwrap();
            for more in ["version.dll", "more/x", "Zoomer.app/Contents/MacOS/x.dylib"] {
                let more = format!("{}/{more}", kind.folder());
                assert!(try_it(&[&right[..], &[more.clone()]].concat()).is_err(), "{download}: {more}");
                assert!(!into.join(more).exists());
            }
            assert!(try_it(&right[1..]).is_err(), "{download}");
        }
        fs::remove_dir_all(into).unwrap();
    }
}

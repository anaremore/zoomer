//! Puts a finished MP4 in order: the index comes first, so that a browser can start before it has all
//! of it, and what the encoder wrote about the system and the time is taken out. Windows
//! has a switch for the first, and the files it makes with that are broken.

use std::ops::Range;

/// Where each box begins and ends, and where its content does.
struct Found {
    name: [u8; 4],
    whole: Range<usize>,
    head: usize,
}

fn boxes(data: &[u8], within: Range<usize>) -> Option<Vec<Found>> {
    let mut all = vec![];
    let mut at = within.start;
    while at < within.end {
        let mut length = number(data, at, 4)?;
        let mut head = 8;
        if length == 1 {
            (length, head) = (number(data, at + 8, 8)?, 16);
        } else if length == 0 {
            length = within.end - at;
        }
        let end = at.checked_add(length).filter(|end| length >= head && *end <= within.end)?;
        all.push(Found { name: data[at + 4..at + 8].try_into().ok()?, whole: at..end, head: at + head });
        at = end;
    }
    Some(all)
}

fn number(data: &[u8], at: usize, bytes: usize) -> Option<usize> {
    Some(data.get(at..at + bytes)?.iter().fold(0, |n, b| n << 8 | usize::from(*b)))
}

/// None if it is not built as expected, and then it is better left alone.
pub fn tidy(data: &[u8]) -> Option<Vec<u8>> {
    let top = boxes(data, 0..data.len())?;
    let one = |name: &[u8; 4]| top.iter().find(|b| b.name == *name);
    let (kind, index) = (one(b"ftyp")?, one(b"moov")?);
    let mut out = data[kind.whole.clone()].to_vec();
    let from = out.len();
    out.extend_from_slice(&data[index.whole.clone()]);
    let to = out.len();
    let mut moved = vec![];
    for b in top.iter().filter(|b| b.name == *b"mdat") {
        moved.push((b.whole.clone(), out.len()));
        out.extend_from_slice(&data[b.whole.clone()]);
    }
    let head = from + (index.head - index.whole.start);
    mend(&mut out, head..to, &moved)?;
    Some(out)
}

fn mend(out: &mut [u8], within: Range<usize>, moved: &[(Range<usize>, usize)]) -> Option<()> {
    for b in boxes(out, within)? {
        match &b.name {
            b"trak" | b"mdia" | b"minf" | b"stbl" => mend(out, b.head..b.whole.end, moved)?,
            // When it was made. Twice as long in the newer version of it.
            b"mvhd" | b"tkhd" | b"mdhd" => {
                let bytes = if number(out, b.head, 1)? == 1 { 16 } else { 8 };
                out.get_mut(b.head + 4..b.head + 4 + bytes)?.fill(0);
            }
            b"udta" | b"meta" | b"uuid" => {
                out[b.whole.start + 4..b.whole.start + 8].copy_from_slice(b"free");
                out[b.head..b.whole.end].fill(0);
            }
            b"stco" | b"co64" => {
                let bytes = if b.name == *b"stco" { 4 } else { 8 };
                for i in 0..number(out, b.head + 4, 4)? {
                    let at = b.head + 8 + i * bytes;
                    let place = number(out, at, bytes)?;
                    let (old, new) = moved.iter().find(|(old, _)| old.contains(&place))?;
                    let place = (place - old.start + new) as u64;
                    out[at..at + bytes].copy_from_slice(&place.to_be_bytes()[8 - bytes..]);
                }
            }
            _ => {}
        }
    }
    Some(())
}

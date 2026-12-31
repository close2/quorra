//! One list of unsaved changes as a file: what it is about, the list, and the sum that says it is
//! whole (ADR 11291).

use std::io;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use sha2::Digest as _;
use viewer_core::Prefix;

/// What such a file begins with.
const MAGIC: &[u8; 16] = b"quorra-unsaved\r\n";

/// The number of this arrangement of bytes, the commands' own encoding included: a test holds that
/// encoding, and whoever changes it gives this another number.
pub const FORMAT: u32 = 2;

/// The program that wrote it. An annotation is named by the number the program that placed it would give it,
/// so another version's list is another list.
const PROGRAM: &str = env!("CARGO_PKG_VERSION");

/// The most bytes such a list has: a day's typing, and a picture or two attached. Past it none is
/// kept, and that is said.
pub(super) const MOST: usize = 16 * 1024 * 1024;

/// The most that stands around the list: the names, the times and the sums.
const AROUND: usize = 512;

/// The most of a file that is read.
pub(super) const MOST_READ: usize = MOST + AROUND;

/// What the changes were made to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct About {
    /// The document as it was opened.
    pub(super) opened: Prefix,
    /// The update this program had saved into the same file since, where it had.
    pub(super) saved: Option<Prefix>,
    /// When the last of them was made.
    pub(super) at: SystemTime,
}

/// Why a file is not read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unreadable {
    /// It is not whole, or no such list at all.
    Damaged,
    /// Another version of this program wrote it.
    OfAnotherVersion,
}

/// The bytes of a file about `about` that holds `list`.
pub(super) fn written(about: &About, list: &[u8]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(list.len().saturating_add(AROUND));
    bytes.extend(MAGIC);
    bytes.extend(FORMAT.to_le_bytes());
    let mut program = [0_u8; 16];
    for (place, letter) in program.iter_mut().zip(PROGRAM.bytes()) {
        *place = letter;
    }
    bytes.extend(program);
    // not a repair: a clock before 1970 says nothing about when, and the changes are kept all the same.
    let since = about.at.duration_since(UNIX_EPOCH).unwrap_or_default();
    bytes.extend(since.as_secs().to_le_bytes());
    prefix(&mut bytes, about.opened);
    bytes.push(u8::from(about.saved.is_some()));
    if let Some(saved) = about.saved {
        prefix(&mut bytes, saved);
    }
    bytes.extend(list);
    let sum = sha2::Sha256::digest(&bytes);
    bytes.extend(sum);
    bytes
}

/// How long a part of a document is, and its sum.
fn prefix(bytes: &mut Vec<u8>, part: Prefix) {
    // A length of this process is 64 bits at the most.
    bytes.extend(u64::try_from(part.length).unwrap_or(u64::MAX).to_le_bytes());
    bytes.extend(part.digest);
}

/// What `bytes` are about, and the list in them. **The sum is asked first**, so nothing of a damaged
/// file is believed, its version included.
pub(super) fn read(bytes: &[u8]) -> Result<(About, &[u8]), Unreadable> {
    let damaged = Unreadable::Damaged;
    let (body, sum) = bytes.split_last_chunk::<32>().ok_or(damaged)?;
    if <[u8; 32]>::from(sha2::Sha256::digest(body)) != *sum {
        return Err(damaged);
    }
    let (magic, body) = body.split_first_chunk::<16>().ok_or(damaged)?;
    if magic != MAGIC {
        return Err(damaged);
    }
    let (format, body) = body.split_first_chunk::<4>().ok_or(damaged)?;
    let (program, body) = body.split_first_chunk::<16>().ok_or(damaged)?;
    let version = PROGRAM.bytes().chain(std::iter::repeat(0));
    if u32::from_le_bytes(*format) != FORMAT || !program.iter().copied().eq(version.take(16)) {
        return Err(Unreadable::OfAnotherVersion);
    }
    let (seconds, body) = body.split_first_chunk::<8>().ok_or(damaged)?;
    let at = UNIX_EPOCH
        .checked_add(Duration::from_secs(u64::from_le_bytes(*seconds)))
        .ok_or(damaged)?;
    let (opened, body) = part(body).ok_or(damaged)?;
    let (saved, body) = match body.split_first().ok_or(damaged)? {
        (0, body) => (None, body),
        (1, body) => {
            let (saved, body) = part(body).ok_or(damaged)?;
            (Some(saved), body)
        }
        _ => return Err(damaged),
    };
    Ok((About { opened, saved, at }, body))
}

/// The part of a document [`prefix`] wrote, and what is behind it.
fn part(bytes: &[u8]) -> Option<(Prefix, &[u8])> {
    let (length, bytes) = bytes.split_first_chunk::<8>()?;
    let (digest, bytes) = bytes.split_first_chunk::<32>()?;
    let length = usize::try_from(u64::from_le_bytes(*length)).ok()?;
    let digest = *digest;
    Some((Prefix { length, digest }, bytes))
}

/// `bytes` under the name `path`, whole or not at all, readable by their owner alone.
pub(crate) fn put(path: &std::path::Path, bytes: &[u8]) -> io::Result<()> {
    use std::io::Write as _;
    let beside = path.with_extension("new");
    // One left by a window that was killed between the two steps; under the lock it is nobody's.
    match std::fs::remove_file(&beside) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    let mut file =
        super::slot::for_its_owner(std::fs::OpenOptions::new().create_new(true).write(true))
            .open(&beside)?;
    file.write_all(bytes)
        .and_then(|()| file.sync_all())
        .and_then(|()| std::fs::rename(&beside, path))
        .inspect_err(|_| {
            let _ = std::fs::remove_file(&beside);
        })
}

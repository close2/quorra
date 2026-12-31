//! What issuers answered when they were asked whether a certificate was withdrawn, kept while it is in force
//! (ADRs 10912, 11523).
//!
//! One file for each place that was asked, in a directory beside the list of the files. What is in it is
//! the issuer's answer as it came, a CRL or an OCSP response, and nothing else: an answer that was cut short
//! or put there by somebody is found out as it is over the network, by the issuer's own signature, each
//! time it is used. Its name is the second its time ends, and a sum over the address it came from.
//!
//! **Its own end is its end.** An answer that states none is not kept, one past it is taken away, and one
//! whose time has not begun, which is a clock that was set back, is not used.

use std::fs::File;
use std::io::{self, Read as _};
use std::path::{Path, PathBuf};

use pdf_signature::revocation::{InForce, in_force};
use sha2::Digest as _;

use super::store::hold;
use crate::left_unsaved::{put, slot};

/// The longest answer that is kept: some issuers' lists have hundreds of megabytes, and ADR 10912 asks for
/// a list up to this size.
pub(crate) const LONGEST: usize = 5 * 1024 * 1024;

/// What all of them may take together. Those that end first go for a new one.
const TOGETHER: u64 = 20 * 1024 * 1024;

/// How an answer's file ends.
const ENDING: &str = "answer";

/// A file of the directory, by its name.
struct Kept {
    path: PathBuf,
    until: i64,
    sum: String,
}

/// The sum over `url` that names its file.
fn sum(url: &str) -> String {
    use std::fmt::Write as _;
    sha2::Sha256::digest(url.as_bytes())
        .iter()
        .fold(String::new(), |mut digits, byte| {
            // Writing to a `String` does not fail.
            let _ = write!(digits, "{byte:02x}");
            digits
        })
}

/// The answers in `directory`; none where there is no such directory. What has another name is no answer and
/// is left alone.
fn all(directory: &Path) -> Vec<Kept> {
    let Ok(entries) = std::fs::read_dir(directory) else {
        return Vec::new();
    };
    entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let path = entry.path();
            if path.extension()? != ENDING {
                return None;
            }
            let (until, sum) = path.file_stem()?.to_str()?.split_once('-')?;
            let (until, sum) = (until.parse().ok()?, sum.to_owned());
            Some(Kept { path, until, sum })
        })
        .collect()
}

/// `octets`, read as an answer that is in force at `now`, with its end.
fn stands(octets: &[u8], now: i64) -> Option<i64> {
    let InForce { from, until } = in_force(octets)?;
    let until = until?.unix_seconds();
    (from.unix_seconds() <= now && now <= until).then_some(until)
}

/// The answer kept in `directory` of what was asked at `url`, where it is in force at `now`.
pub(super) fn find(directory: &Path, url: &str, now: i64) -> Option<Vec<u8>> {
    let sum = sum(url);
    let kept = all(directory).into_iter().find(|kept| kept.sum == sum)?;
    // Asked of the name before the file is opened: opening a pipe would wait for its other end.
    if !kept.path.symlink_metadata().ok()?.is_file() {
        return None;
    }
    let mut octets = Vec::new();
    let most = u64::try_from(LONGEST).ok()?.saturating_add(1);
    File::open(&kept.path)
        .ok()?
        .take(most)
        .read_to_end(&mut octets)
        .ok()?;
    (octets.len() <= LONGEST && stands(&octets, now).is_some()).then_some(octets)
}

/// Keeps `octets`, which came from `url`, in `directory`, in place of what was kept from there, and takes away
/// what has ended. Whether it is kept: not an answer that states no end, or is longer than [`LONGEST`].
///
/// # Errors
///
/// What the disk said.
pub(super) fn keep(directory: &Path, url: &str, octets: &[u8], now: i64) -> io::Result<bool> {
    let Some(until) = stands(octets, now).filter(|_| octets.len() <= LONGEST) else {
        return Ok(false);
    };
    slot::make(directory)?;
    let _held = hold(directory)?;
    let sum = sum(url);
    let (gone, mut others): (Vec<Kept>, Vec<Kept>) = all(directory)
        .into_iter()
        .partition(|kept| kept.sum == sum || kept.until < now);
    others.sort_by_key(|kept| std::cmp::Reverse(kept.until));
    let length = |kept: &Kept| kept.path.symlink_metadata().map_or(0, |found| found.len());
    let mut room = TOGETHER.saturating_sub(u64::try_from(octets.len()).unwrap_or(u64::MAX));
    let mut is_over = false;
    let over = others.into_iter().filter(|kept| {
        match room.checked_sub(length(kept)) {
            Some(left) if !is_over => room = left,
            _ => is_over = true,
        }
        is_over
    });
    for kept in gone.into_iter().chain(over) {
        std::fs::remove_file(&kept.path)?;
    }
    put(&directory.join(format!("{until}-{sum}.{ENDING}")), octets)?;
    Ok(true)
}

/// Takes every answer away, and the directory. None there is none to take.
///
/// # Errors
///
/// What the disk said.
pub(super) fn forget(directory: &Path) -> io::Result<()> {
    if directory.symlink_metadata().is_err() {
        return Ok(());
    }
    let _held = hold(directory)?;
    match std::fs::remove_dir_all(directory) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests;

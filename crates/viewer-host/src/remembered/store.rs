//! The file the last documents are written in: what a line says, how it is read, and how it is changed.
//!
//! ```text
//! quorra-files 1
//! 214 1798626600 9f2c…e1 1798620000-4711 /home/ada/Reports/The%20Year.pdf
//! ```
//!
//! One document a line, the last one opened first: the page a person stopped at, counted from one; when
//! it was opened, in seconds; the sum of its identifiers; the window it is or was last open in; and where
//! it lies, every byte that is no plain letter written as `%` and two digits, so that no name breaks a
//! line. A `-` stands for what is not known.
//!
//! **It is this program's own and is worth little**, unlike the settings a person may write by hand: a
//! file that is no such list, or a line that is no document, is passed over, said once, and gone with
//! the next writing.

use std::fs::{File, OpenOptions, TryLockError};
use std::io::{self, Read as _};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use super::pictures;
use crate::left_unsaved::{put, slot};

/// The most documents that are remembered. The oldest goes for a new one.
pub const MOST: usize = 50;

/// The most that is read of the file, in bytes: what [`MOST`] documents take whose names are long.
const BOUND: usize = 256 * 1024;

/// The longest place that is remembered, in bytes; no system opens a longer one by its whole name.
const LONGEST: usize = 4096;

/// The first line, by which the file is known.
const HEAD: &str = "quorra-files 1";

/// How long a writing waits for another window's.
const PATIENCE: Duration = Duration::from_secs(2);

/// How often a held lock is asked for again.
const ASKED_EVERY: Duration = Duration::from_millis(5);

/// A sum over the two strings of a document's file identifier (ISO 32000-2 §14.4).
pub type Sum = [u8; 16];

/// One document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Entry {
    /// Where it lies.
    pub(super) path: PathBuf,
    /// Its identifiers' sum, where it states them.
    pub(super) sum: Option<Sum>,
    /// The page the person stopped at, from zero.
    pub(super) page: usize,
    /// When it was opened last, in seconds since 1970.
    pub(super) at: u64,
    /// The window it is open in, or was as that window went.
    pub(super) window: Option<WindowName>,
}

/// A window's name, which no other has: when it was begun, in seconds since 1970, and its process.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct WindowName {
    /// When.
    pub(super) begun: u64,
    /// The process.
    pub(super) process: u32,
}

/// What happened to a document, for the file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Change {
    /// It was opened in `window`.
    Opened {
        /// Where it lies.
        path: PathBuf,
        /// Its identifiers' sum.
        sum: Option<Sum>,
        /// When.
        at: u64,
        /// In which window.
        window: WindowName,
    },
    /// The person is at `page` of it, or was as they left.
    At {
        /// Where it lies.
        path: PathBuf,
        /// The page.
        page: usize,
    },
    /// Its tab closed and its window did not.
    Closed {
        /// Where it lies.
        path: PathBuf,
    },
    /// The person wants it forgotten.
    Forgotten {
        /// Where it lies.
        path: PathBuf,
    },
}

/// The documents, the last one opened first.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct List(pub(super) Vec<Entry>);

impl List {
    /// The document at `path`, or the one it is under another name: its identifiers are the same and
    /// nothing lies any more where it was.
    pub(super) fn find(&self, path: &Path, sum: Option<Sum>) -> Option<usize> {
        self.0
            .iter()
            .position(|entry| entry.path == path)
            .or_else(|| {
                let sum = sum?;
                self.0.iter().position(|entry| {
                    entry.sum == Some(sum) && entry.path.symlink_metadata().is_err()
                })
            })
    }

    fn at(&mut self, path: &Path) -> Option<&mut Entry> {
        self.0.iter_mut().find(|entry| entry.path == path)
    }

    /// What `change` makes of it.
    pub(super) fn takes(&mut self, change: Change) {
        match change {
            Change::Opened {
                path,
                sum,
                at,
                window,
            } => {
                let page = self
                    .find(&path, sum)
                    .map_or(0, |known| self.0.remove(known).page);
                self.0.insert(
                    0,
                    Entry {
                        path,
                        sum,
                        page,
                        at,
                        window: Some(window),
                    },
                );
                self.0.truncate(MOST);
            }
            // One that was forgotten meanwhile, in this window or in another, stays forgotten.
            Change::At { path, page } => {
                if let Some(entry) = self.at(&path) {
                    entry.page = page;
                }
            }
            Change::Closed { path } => {
                if let Some(entry) = self.at(&path) {
                    entry.window = None;
                }
            }
            Change::Forgotten { path } => self.0.retain(|entry| entry.path != path),
        }
    }

    /// The documents of the window that was begun last, `but` not that one, in the order they were opened.
    pub(super) fn last_time(&self, but: WindowName) -> Vec<&Entry> {
        let others = |entry: &&Entry| entry.window.is_some_and(|window| window != but);
        let last = self
            .0
            .iter()
            .filter(others)
            .filter_map(|entry| entry.window)
            .max();
        let mut then: Vec<&Entry> = self
            .0
            .iter()
            .filter(|entry| last.is_some() && entry.window == last)
            .collect();
        then.reverse();
        then
    }

    /// The file that says so.
    fn written(&self) -> Vec<u8> {
        use std::fmt::Write as _;
        let mut text = format!("{HEAD}\n");
        for entry in &self.0 {
            let sum = entry.sum.map_or_else(
                || "-".to_owned(),
                |sum| {
                    sum.iter().fold(String::new(), |mut hex, byte| {
                        // A `String` takes every write.
                        let _ = write!(hex, "{byte:02x}");
                        hex
                    })
                },
            );
            let window = entry.window.map_or_else(
                || "-".to_owned(),
                |window| format!("{}-{}", window.begun, window.process),
            );
            // A `String` takes every write.
            let _ = writeln!(
                text,
                "{} {} {sum} {window} {}",
                entry.page.saturating_add(1),
                entry.at,
                plain(&entry.path)
            );
        }
        text.into_bytes()
    }

    /// The list `bytes` hold, and how many of its lines are no document; `None` for no such file.
    fn of(bytes: &[u8]) -> Option<(Self, usize)> {
        let text = std::str::from_utf8(bytes).ok()?;
        let mut lines = text.lines();
        if lines.next()? != HEAD {
            return None;
        }
        let mut wrong = 0_usize;
        let mut entries: Vec<Entry> = Vec::new();
        for line in lines {
            match entry(line) {
                Some(entry) if entries.len() < MOST => entries.push(entry),
                Some(_) => {}
                None => wrong = wrong.saturating_add(1),
            }
        }
        Some((Self(entries), wrong))
    }
}

/// The document a line is about.
fn entry(line: &str) -> Option<Entry> {
    let mut parts = line.split(' ');
    let page = parts.next()?.parse::<usize>().ok()?.checked_sub(1)?;
    let at = parts.next()?.parse().ok()?;
    let sum = match parts.next()? {
        "-" => None,
        digits => Some(sum_of(digits)?),
    };
    let window = match parts.next()? {
        "-" => None,
        named => {
            let (begun, process) = named.split_once('-')?;
            Some(WindowName {
                begun: begun.parse().ok()?,
                process: process.parse().ok()?,
            })
        }
    };
    let path = path_of(parts.next()?)?;
    if parts.next().is_some() || !path.is_absolute() {
        return None;
    }
    Some(Entry {
        path,
        sum,
        page,
        at,
        window,
    })
}

/// Thirty-two digits as the sum they are.
fn sum_of(digits: &str) -> Option<Sum> {
    let mut sum = Sum::default();
    if digits.len() != sum.len().checked_mul(2)? {
        return None;
    }
    for (byte, digits) in sum.iter_mut().zip(digits.as_bytes().chunks(2)) {
        *byte = u8::from_str_radix(std::str::from_utf8(digits).ok()?, 16).ok()?;
    }
    Some(sum)
}

/// Whether `path` can be written down: as a whole one, not too long, and with a name this system's bytes
/// can be made of again ([`path_of`]).
pub(super) fn can_be_written(path: &Path) -> bool {
    path.is_absolute()
        && path.as_os_str().len() <= LONGEST
        && path_of(&plain(path)).as_deref() == Some(path)
}

/// `path` in letters that no line and no part of one ends at.
fn plain(path: &Path) -> String {
    use std::fmt::Write as _;
    let mut text = String::new();
    for byte in path.as_os_str().as_encoded_bytes() {
        if byte.is_ascii_graphic() && *byte != b'%' {
            text.push(char::from(*byte));
        } else {
            // A `String` takes every write.
            let _ = write!(text, "%{byte:02x}");
        }
    }
    text
}

/// The path [`plain`] wrote.
fn path_of(text: &str) -> Option<PathBuf> {
    let mut bytes = Vec::with_capacity(text.len());
    let mut rest = text.bytes();
    while let Some(byte) = rest.next() {
        if byte == b'%' {
            let digits = [rest.next()?, rest.next()?];
            bytes.push(u8::from_str_radix(std::str::from_utf8(&digits).ok()?, 16).ok()?);
        } else {
            bytes.push(byte);
        }
    }
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStringExt as _;
        Some(PathBuf::from(std::ffi::OsString::from_vec(bytes)))
    }
    // Windows' names are sixteen-bit units, of which a few make no text. Those are not remembered.
    #[cfg(not(unix))]
    String::from_utf8(bytes).ok().map(PathBuf::from)
}

/// The list in the file at `path`, and a sentence where something is wrong with it. No file is an empty
/// list, and so is one that is no such list.
pub(super) fn read(path: &Path) -> (List, Option<String>) {
    let empty = |why: String| {
        (
            List::default(),
            Some(format!(
                "the list of the files you opened, {}, was not read, and is begun anew: {why}",
                path.display()
            )),
        )
    };
    // Asked of the name before the file is opened: opening a pipe would wait for its other end.
    match path.symlink_metadata() {
        Ok(found) if found.is_file() => {}
        Ok(_) => return empty("it is not a file".to_owned()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => return (List::default(), None),
        Err(error) => return empty(error.to_string()),
    }
    let mut bytes = Vec::new();
    let most = u64::try_from(BOUND).unwrap_or(u64::MAX).saturating_add(1);
    if let Err(error) = File::open(path).and_then(|file| file.take(most).read_to_end(&mut bytes)) {
        return empty(error.to_string());
    }
    if bytes.len() > BOUND {
        return empty("it is far too large".to_owned());
    }
    match List::of(&bytes) {
        None => empty("it is damaged".to_owned()),
        Some((list, 0)) => (list, None),
        Some((list, wrong)) => (
            list,
            Some(format!(
                "in the list of the files you opened, {}, {wrong} could not be read and were left out",
                path.display()
            )),
        ),
    }
}

/// Makes `changes` in the file at `path`, with every other window kept out: what stands there *now* is
/// read, changed, and put in its place whole. A file that is not there is begun by a document opened and
/// by nothing else, so that one which was forgotten altogether does not come back with a page.
pub(super) fn change(path: &Path, changes: Vec<Change>) -> io::Result<()> {
    let begins = |change: &Change| matches!(change, Change::Opened { .. });
    if !changes.iter().any(begins) && path.symlink_metadata().is_err() {
        return Ok(());
    }
    if let Some(directory) = path.parent() {
        slot::make(directory)?;
    }
    let _held = hold(path)?;
    // What stands in its place and is no file is somebody else's, and is not written over.
    if path.symlink_metadata().is_ok_and(|found| !found.is_file()) {
        return Err(io::Error::other(format!(
            "{} is not a file",
            path.display()
        )));
    }
    let (mut list, _) = read(path);
    let before = list.clone();
    let takes_away = changes
        .iter()
        .any(|change| matches!(change, Change::Opened { .. } | Change::Forgotten { .. }));
    for change in changes {
        list.takes(change);
    }
    // Before the list says so: a picture goes no later than its document. An opening finds one that was left.
    if takes_away || list.0.len() < before.0.len() {
        pictures::keep_only(path, &list)?;
    }
    if list == before {
        return Ok(());
    }
    // Whatever names the oldest have, what is written is read again.
    while list.written().len() > BOUND {
        list.0.pop();
    }
    put(path, &list.written())
}

/// Takes the file away, whole, and the pictures before it.
pub(super) fn remove(path: &Path) -> io::Result<()> {
    if path.symlink_metadata().is_err() && !pictures::any(path) {
        return Ok(());
    }
    let _held = hold(path)?;
    pictures::forget_all(path)?;
    match std::fs::remove_file(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// Takes the pictures away and leaves the list.
pub(super) fn no_pictures(path: &Path) -> io::Result<()> {
    if !pictures::any(path) {
        return Ok(());
    }
    let _held = hold(path)?;
    pictures::forget_all(path)
}

/// The lock beside the file. It stays when the file goes: it says nothing, and one taken away while
/// another window waits for it would let two write at once.
pub(super) fn hold(path: &Path) -> io::Result<File> {
    let lock = slot::for_its_owner(OpenOptions::new().create(true).truncate(false).write(true))
        .open(path.with_extension("lock"))?;
    let began = Instant::now();
    loop {
        match lock.try_lock() {
            Ok(()) => return Ok(lock),
            Err(TryLockError::WouldBlock) if began.elapsed() < PATIENCE => {
                std::thread::sleep(ASKED_EVERY);
            }
            Err(TryLockError::WouldBlock) => {
                return Err(io::Error::new(
                    io::ErrorKind::WouldBlock,
                    "another window has been writing it for too long",
                ));
            }
            Err(TryLockError::Error(error)) => return Err(error),
        }
    }
}

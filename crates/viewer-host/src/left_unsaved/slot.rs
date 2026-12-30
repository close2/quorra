//! Where lists of unsaved changes lie, and which window one belongs to (ADR 11291).
//!
//! A document has a few places of its own, named by the sum of its path, so that the directory says
//! of no document what it is called. **A place is held by a lock for as long as its window lives**, and
//! the system lets the lock go when the window dies, however it dies: a list nobody holds is one
//! that was left behind.

use std::fs::{File, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};

use sha2::Digest as _;

/// How many windows may hold changes to one document at a time, lists left behind included.
const PLACES: usize = 4;

/// One place, held.
#[derive(Debug)]
pub(super) struct Slot {
    /// The list.
    pub(super) list: PathBuf,
    /// The file that is locked: the list is another file after every writing.
    lock: PathBuf,
    /// The lock.
    _held: File,
}

/// The names of the places for the document at `path`.
fn places(directory: &Path, path: &Path) -> impl Iterator<Item = PathBuf> {
    let sum = sha2::Sha256::digest(path.as_os_str().as_encoded_bytes());
    let mut name = String::new();
    for byte in sum.iter().take(16) {
        use std::fmt::Write as _;
        // Writing to a `String` cannot fail.
        let _ = write!(name, "{byte:02x}");
    }
    let directory = directory.to_owned();
    (0..PLACES).map(move |place| directory.join(format!("{name}-{place}.list")))
}

/// Whether anything lies there for the document at `path`: what a window asks once its first page is
/// up, a question of a few names.
pub(super) fn any(directory: &Path, path: &Path) -> bool {
    places(directory, path).any(|place| place.symlink_metadata().is_ok())
}

/// A place for the changes made here to the document at `path`: one that is free and holds no list
/// of another sitting. `None` where there is none left.
pub(super) fn free(directory: &Path, path: &Path) -> io::Result<Option<Slot>> {
    make(directory)?;
    let _door = door(directory)?;
    for list in places(directory, path) {
        if list.symlink_metadata().is_err()
            && let Some(slot) = Slot::hold(list)?
        {
            return Ok(Some(slot));
        }
    }
    Ok(None)
}

/// Makes `directory`, for its owner alone, where it is not there.
pub(crate) fn make(directory: &Path) -> io::Result<()> {
    let mut maker = std::fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt as _;
        maker.mode(0o700);
    }
    maker.recursive(true).create(directory)
}

/// The lists for the document at `path` that no window holds.
pub(super) fn left(directory: &Path, path: &Path) -> io::Result<Vec<Slot>> {
    let _door = door(directory)?;
    let mut left = Vec::new();
    for list in places(directory, path) {
        if list.symlink_metadata().is_ok_and(|found| found.is_file()) {
            left.extend(Slot::hold(list)?);
        }
    }
    Ok(left)
}

/// The lock on the directory, under which a place is taken or given up, so that no window locks a
/// file another is taking away.
fn door(directory: &Path) -> io::Result<File> {
    let door = for_its_owner(OpenOptions::new().create(true).truncate(false).write(true))
        .open(directory.join("lock"))?;
    door.lock()?;
    Ok(door)
}

/// `options`, for a file its owner alone may read.
pub(crate) fn for_its_owner(options: &mut OpenOptions) -> &mut OpenOptions {
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        options.mode(0o600);
    }
    options
}

impl Slot {
    /// `list`'s place, where no window holds it.
    fn hold(list: PathBuf) -> io::Result<Option<Self>> {
        let lock = list.with_extension("held");
        let held = for_its_owner(OpenOptions::new().create(true).truncate(false).write(true))
            .open(&lock)?;
        match held.try_lock() {
            Ok(()) => Ok(Some(Self {
                list,
                lock,
                _held: held,
            })),
            Err(std::fs::TryLockError::WouldBlock) => Ok(None),
            Err(std::fs::TryLockError::Error(error)) => Err(error),
        }
    }

    /// Takes the list away, and gives the place up.
    pub(super) fn empty(self) -> io::Result<()> {
        let _door = self.list.parent().map(door).transpose()?;
        let gone = |path: &Path| match std::fs::remove_file(path) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        };
        gone(&self.list)?;
        gone(&self.lock)
    }
}

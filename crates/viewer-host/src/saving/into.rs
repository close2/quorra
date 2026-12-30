//! A save into the file that is open (ADRs 10842, 11289).
//!
//! # How the file is written
//!
//! The producer's bytes and §7.5.6's update behind them go into a new file in the same directory,
//! the disk is asked to hold it, and only then does it take the document's name. A power cut or a
//! kill before that moment leaves the document as it was; after it, the name leads to the whole new
//! file. Nothing is ever written *into* the file that is there.
//!
//! # Why the document goes on being the one open
//!
//! The viewer reads the document through the file it opened, and that file stays readable while it
//! is held although the name leads to another one now. So a save changes nothing the viewer reads:
//! the place, the zoom and the list of changes stand, and nothing is read a second time. **A second
//! save writes one update again and not a second one behind the first**: it is computed over the
//! same producer's bytes and holds everything done since the opening, so an undo past the first save
//! is saved as what it is.
//!
//! # When the file is left alone
//!
//! The save then goes beside it, as [`super::appended`] writes it, and the window says why
//! ([`Whither::Beside`]):
//!
//! - **somebody else has written to it, or put another in its place**, since it was opened or last
//!   saved here;
//! - it has **another name** on this disk, which would go on naming the file as it was;
//! - it may not be written, or a new file could not be given its owner or what is attached to it.
//!
//! A symbolic link is followed: the file it leads to is written, and the link stays a link.
//!
//! # On Windows
//!
//! The same, by the same steps (ADR 11320). The standard library opens a file so that others may rename
//! over it, and its `rename` falls back to the one Windows allows over a file that is open: "\[e\]xisting
//! handles to the replaced file continue to be valid for operations such as read and write"
//! (`FILE_RENAME_POSIX_SEMANTICS`,
//! <https://learn.microsoft.com/windows-hardware/drivers/ddi/ntifs/ns-ntifs-_file_rename_information>).
//! A program that holds the document without allowing that, or a file system that cannot do it, refuses
//! the rename with everything as it was, and the save goes beside.

use std::fs::{File, Metadata};
use std::path::{Path, PathBuf};

use pdf_syntax::file::FileBytes;
use sha2::Digest as _;
use viewer_core::{Appended, Prefix};

use crate::stamp::Stamp;

/// Where *Save* puts what a person changed: `--save=` on the command line, and one line of the
/// file of settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SaveTo {
    /// Nobody has said, so the first save asks.
    #[default]
    Ask,
    /// Into the file that is open.
    IntoTheFile,
    /// Into another file beside it.
    Beside,
}

/// Where a save went.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Whither {
    /// Into the file that is open.
    Into,
    /// Beside it: because the person has it so, or for this reason.
    Beside(Option<String>),
}

/// A save that is on the disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Landed {
    /// The file written.
    pub path: PathBuf,
    /// How long it is.
    pub length: usize,
    /// Which file that is.
    pub whither: Whither,
    /// What the document's own file is now, where it was written.
    pub stands: Option<AsSaved>,
}

impl Landed {
    /// The sentence for the terminal and *Notices*.
    #[must_use]
    pub fn sentence(&self) -> String {
        let (length, path) = (self.length, crate::place::shown(&self.path));
        match &self.whither {
            Whither::Into => format!("saved into {path}, {length} bytes"),
            Whither::Beside(None) => format!("saved {length} bytes to {path}"),
            Whither::Beside(Some(why)) => format!(
                "saved {length} bytes to {path}, and not into the file itself, because {why}"
            ),
        }
    }
}

/// The document's own file as this program last wrote it, so that a change by somebody else is
/// told from it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AsSaved {
    /// What the file system said of it then.
    stamp: Stamp,
    /// The producer's bytes it begins with, and the update behind them.
    parts: [Prefix; 2],
}

impl AsSaved {
    /// What the producer's bytes are and what the update behind them is: how long each is, and its
    /// SHA-256.
    #[must_use]
    pub const fn parts(&self) -> [Prefix; 2] {
        self.parts
    }

    /// `file` as one that holds these `parts`, or `None` where it does not: every byte is read.
    #[must_use]
    pub fn of(file: &FileBytes, parts: [Prefix; 2]) -> Option<Self> {
        let stamp = Stamp::of(file)?;
        if file.len() != parts[0].length.checked_add(parts[1].length)? {
            return None;
        }
        let mut digests = [sha2::Sha256::new(), sha2::Sha256::new()];
        let mut left = parts[0].length;
        let read = file
            .in_windows(|window| {
                let (first, second) = window.split_at(left.min(window.len()));
                digests[0].update(first);
                digests[1].update(second);
                left = left.saturating_sub(first.len());
                Ok::<_, std::convert::Infallible>(())
            })
            .unwrap_or_else(|never| match never {});
        let same = digests
            .into_iter()
            .zip(parts)
            .all(|(digest, part)| <[u8; 32]>::from(digest.finalize()) == part.digest);
        (read == file.len() && same).then_some(Self { stamp, parts })
    }

    /// Whether the file at `path` is still this one.
    #[must_use]
    pub fn stands_at(&self, path: &Path) -> bool {
        path.canonicalize()
            .and_then(|path| Ok((path.symlink_metadata()?, path)))
            .is_ok_and(|(found, path)| self.still_stands(&path, &found))
    }

    /// Whether the file at `path`, whose record is `found`, is still this one. Where only its record
    /// has moved, as when somebody tags it, its bytes are read and decide.
    fn still_stands(&self, path: &Path, found: &Metadata) -> bool {
        Stamp::of_metadata(found).as_ref() == Some(&self.stamp)
            || FileBytes::on_disk(path).is_ok_and(|file| Self::of(&file, self.parts).is_some())
    }
}

/// `bytes`, as [`AsSaved`] tells one part of a file from another.
fn part(bytes: &[u8]) -> Prefix {
    Prefix {
        length: bytes.len(),
        digest: sha2::Sha256::digest(bytes).into(),
    }
}

/// Writes `update` after `original` into the document's own file, or beside it where `to` says so
/// or the file has to be left alone.
///
/// `original` is the file the document was opened from, held since, and `stands` what this program
/// last wrote under the name, where it wrote it.
///
/// # Errors
///
/// The sentence to say, where nothing was written.
pub fn save_update(
    document: &Path,
    original: &FileBytes,
    update: &Appended,
    to: SaveTo,
    stands: Option<&AsSaved>,
) -> Result<Landed, String> {
    let why = match to {
        SaveTo::IntoTheFile => match into_the_file(document, original, update, stands, |_| {}) {
            Ok(landed) => return Ok(landed),
            Err(LeftAlone::Refused(why)) => return Err(why),
            Err(LeftAlone::Because(why)) => Some(why),
        },
        SaveTo::Ask | SaveTo::Beside => None,
    };
    let (length, put) = super::joined(original, update)?;
    let path = super::create_after(document, ".edited.pdf", put).map_err(|refusal| {
        why.as_ref().map_or_else(
            || refusal.clone(),
            |why| format!("{refusal}; and it was not saved into the file itself, because {why}"),
        )
    })?;
    Ok(Landed {
        path,
        length,
        whither: Whither::Beside(why),
        stands: None,
    })
}

/// Why the document's file was not written.
enum LeftAlone {
    /// It is to stay as it is, and the save goes beside it.
    Because(String),
    /// The update cannot be written anywhere.
    Refused(String),
}

/// How the side file is called: the document's name and this. One that a killed program left is
/// this program's own by its name, and the next save takes its place.
const SIDE: &str = ".quorra-save";

/// The save itself; `before_the_swap` is called when the side file is whole and the document not
/// touched yet, which is where a test stops it.
fn into_the_file(
    document: &Path,
    original: &FileBytes,
    update: &Appended,
    stands: Option<&AsSaved>,
    before_the_swap: impl FnOnce(&Path),
) -> Result<Landed, LeftAlone> {
    let because = |why: &str| LeftAlone::Because(why.to_owned());
    let failed =
        |what: &str, error: &std::io::Error| LeftAlone::Because(format!("{what}: {error}"));
    if !cfg!(any(unix, windows)) {
        return Err(because(
            "this system's way of putting a file in place is not built yet",
        ));
    }
    let (length, put) = super::joined(original, update).map_err(LeftAlone::Refused)?;
    let target = document
        .canonicalize()
        .map_err(|error| failed("it is not there any more", &error))?;
    let found = checked(&target, original, stands)?;
    // The permissions a program asks for before it writes, asked of the file itself: a read-only
    // file in a directory one may write to could be replaced, and its owner did not mean that.
    std::fs::OpenOptions::new()
        .write(true)
        .open(&target)
        .map_err(|error| held_elsewhere(&error, "it may not be written to"))?;
    let mut side = Side::beside(&target, &found)?;
    put(&mut side.file)
        .map_err(|error| LeftAlone::Refused(format!("{error}; nothing was written")))?;
    side.like(&target, &found)?;
    side.file
        .sync_all()
        .map_err(|error| failed("the new file could not be written", &error))?;
    before_the_swap(&side.path);
    // Asked again now: the copy may have taken a while.
    checked(&target, original, stands)?;
    side.take_the_name(&target)?;
    let stamp = side
        .file
        .metadata()
        .ok()
        .and_then(|metadata| Stamp::of_metadata(&metadata));
    // The name leads to the new file whatever the directory's own record says; what a power cut in
    // the next moments could bring back is the document as it was, which is no loss of that file.
    if let Some(directory) = target.parent() {
        let _ = File::open(directory).and_then(|opened| opened.sync_all());
    }
    Ok(Landed {
        path: document.to_owned(),
        length,
        whither: Whither::Into,
        stands: stamp.map(|stamp| AsSaved {
            stamp,
            parts: [update.prefix, part(&update.section)],
        }),
    })
}

/// The record of the file at `target`, where that is still the file the document is and may be
/// written over.
fn checked(
    target: &Path,
    original: &FileBytes,
    stands: Option<&AsSaved>,
) -> Result<Metadata, LeftAlone> {
    let because = |why: &str| LeftAlone::Because(why.to_owned());
    let found = target
        .symlink_metadata()
        .map_err(|error| LeftAlone::Because(format!("it is not there any more: {error}")))?;
    let ours = match stands {
        Some(saved) => saved.still_stands(target, &found),
        // What was written into the file itself since is told by the copy of its bytes, which is
        // held against the digest of those the update was written over.
        None => original
            .metadata()
            .ok()
            .flatten()
            .is_some_and(|opened| same_file(&opened, &found)),
    };
    if !ours {
        return Err(because(
            "another program has changed that file since it was opened here",
        ));
    }
    if names(target, &found).map_err(|error| held_elsewhere(&error, "it cannot be looked at"))? > 1
    {
        return Err(because(
            "that file has another name on this disk, which would go on leading to it as it was",
        ));
    }
    Ok(found)
}

/// Why the document's file is left alone where the system refused something about it: `what`, unless it
/// is that another program holds the file.
fn held_elsewhere(error: &std::io::Error, what: &str) -> LeftAlone {
    LeftAlone::Because(if is_held_by_another(error) {
        "another program has it open and does not let it be replaced".to_owned()
    } else {
        format!("{what}: {error}")
    })
}

/// Whether `error` is `winerror.h`'s `ERROR_SHARING_VIOLATION` or `ERROR_LOCK_VIOLATION`. A file is held
/// against others on Windows alone.
fn is_held_by_another(error: &std::io::Error) -> bool {
    cfg!(windows) && matches!(error.raw_os_error(), Some(32 | 33))
}

/// Whether two records are of one file.
#[cfg(unix)]
fn same_file(one: &Metadata, other: &Metadata) -> bool {
    use std::os::unix::fs::MetadataExt as _;
    (one.dev(), one.ino()) == (other.dev(), other.ino())
}

/// Whether two records are of one file, on a system whose standard library gives a file no number.
#[cfg(not(unix))]
fn same_file(one: &Metadata, other: &Metadata) -> bool {
    Stamp::of_metadata(one) == Stamp::of_metadata(other)
}

/// How many names the file at `path`, whose record is `found`, has on its disk.
#[cfg(unix)]
#[expect(
    clippy::unnecessary_wraps,
    reason = "Windows opens the file to ask, which can fail"
)]
fn names(_path: &Path, found: &Metadata) -> std::io::Result<u64> {
    Ok(std::os::unix::fs::MetadataExt::nlink(found))
}

/// How many names the file at `path` has on its disk, which Windows says of an open file.
#[cfg(windows)]
fn names(path: &Path, _found: &Metadata) -> std::io::Result<u64> {
    let identity =
        windows_sandbox::file_identity(&File::open(path)?).map_err(std::io::Error::other)?;
    Ok(identity.names.into())
}

/// How many names a file has on its disk, where nothing here asks.
#[cfg(not(any(unix, windows)))]
#[expect(
    clippy::unnecessary_wraps,
    reason = "Windows opens the file to ask, which can fail"
)]
fn names(_path: &Path, _found: &Metadata) -> std::io::Result<u64> {
    Ok(1)
}

/// Whether the open `file` is the one `path` leads to: no link, one name, and not a file that has since
/// been given another.
#[cfg(not(windows))]
fn is_at(file: &File, path: &Path) -> std::io::Result<bool> {
    let (opened, there) = (file.metadata()?, path.symlink_metadata()?);
    Ok(there.is_file() && same_file(&opened, &there) && names(path, &there)? == 1)
}

/// Whether the open `file` is the one `path` leads to: no link, one name, and not a file that has since
/// been given another.
#[cfg(windows)]
fn is_at(file: &File, path: &Path) -> std::io::Result<bool> {
    let of = |file: &File| windows_sandbox::file_identity(file).map_err(std::io::Error::other);
    let (opened, there) = (of(file)?, of(&File::open(path)?)?);
    Ok(path.symlink_metadata()?.is_file() && opened == there && there.names == 1)
}

/// The new file beside the document, which is gone again unless it took the document's name.
struct Side {
    /// Where it is.
    path: PathBuf,
    /// The file, locked for as long as it is written, so that a second save finds it in use and one
    /// a killed program left finds nobody.
    file: File,
    /// Whether it took the name.
    done: bool,
}

impl Side {
    /// A new file for `target`, whose record is `like`: readable by its owner alone until it is given
    /// the document's own permissions, or on Windows by whom the document is, from before its first byte.
    fn beside(target: &Path, like: &Metadata) -> Result<Self, LeftAlone> {
        let mut name = target.as_os_str().to_owned();
        name.push(SIDE);
        let path = PathBuf::from(name);
        let failed = |error: std::io::Error| {
            LeftAlone::Because(format!("no file can be made beside it: {error}"))
        };
        let another =
            || LeftAlone::Because("another window is saving it at this moment".to_owned());
        let file = match made(&path, like) {
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                let left = std::fs::OpenOptions::new()
                    .write(true)
                    .open(&path)
                    .map_err(failed)?;
                left.try_lock().map_err(|_| another())?;
                // What was opened is what the name leads to, and not one that another save has since
                // given the document's name.
                if !is_at(&left, &path).map_err(failed)? {
                    return Err(another());
                }
                // Nobody's, for this window holds its lock; what it was given is not looked at.
                std::fs::remove_file(&path).map_err(failed)?;
                drop(left);
                made(&path, like).map_err(|_| another())?
            }
            other => other.map_err(failed)?,
        };
        file.try_lock().map_err(|_| another())?;
        if !is_at(&file, &path).map_err(failed)? {
            return Err(another());
        }
        let side = Self {
            path,
            file,
            done: false,
        };
        #[cfg(windows)]
        File::open(target)
            .map_err(|error| cannot_be_like(&error))
            .and_then(|original| {
                windows_sandbox::carry_guards(&original, &side.file)
                    .map_err(|refused| cannot_be_like(&refused))
            })?;
        Ok(side)
    }

    /// Gives the file the owner, the permissions and the attributes of `target`, whose record is
    /// `found`.
    fn like(&self, target: &Path, found: &Metadata) -> Result<(), LeftAlone> {
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt as _;
            let ours = self
                .file
                .metadata()
                .map_err(|error| cannot_be_like(&error))?;
            if (ours.uid(), ours.gid()) != (found.uid(), found.gid()) {
                std::os::unix::fs::fchown(&self.file, Some(found.uid()), Some(found.gid()))
                    .map_err(|error| cannot_be_like(&error))?;
            }
            attributes(target, &self.file).map_err(|error| cannot_be_like(&error))?;
        }
        #[cfg(windows)]
        windows_sandbox::carry_streams(target, &self.path)
            .map_err(|refused| cannot_be_like(&refused))?;
        #[cfg(not(any(unix, windows)))]
        let _ = target;
        self.file
            .set_permissions(found.permissions())
            .map_err(|error| cannot_be_like(&error))
    }

    /// The file is `target` from here on.
    fn take_the_name(&mut self, target: &Path) -> Result<(), LeftAlone> {
        std::fs::rename(&self.path, target).map_err(|error| {
            // The document could be written to a moment ago, so what Windows denies now is the name,
            // which another program holds.
            if cfg!(windows) && error.kind() == std::io::ErrorKind::PermissionDenied {
                held_elsewhere(&std::io::Error::from_raw_os_error(32), "")
            } else {
                held_elsewhere(&error, "the new file could not take its place")
            }
        })?;
        self.done = true;
        Ok(())
    }
}

impl Drop for Side {
    fn drop(&mut self) {
        if !self.done {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

/// Makes the side file at `path`, which must not be there, for a document whose record is `like`.
#[cfg(windows)]
fn made(path: &Path, like: &Metadata) -> std::io::Result<File> {
    windows_sandbox::create_like(path, like)
}

/// Makes the side file at `path`, which must not be there.
#[cfg(not(windows))]
fn made(path: &Path, _like: &Metadata) -> std::io::Result<File> {
    let mut options = std::fs::OpenOptions::new();
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.write(true).create_new(true).open(path)
}

/// Why a file is not replaced by one that would lack something of it.
fn cannot_be_like(error: &impl std::fmt::Display) -> LeftAlone {
    LeftAlone::Because(format!(
        "a new file could not be given its owner or what is attached to it: {error}"
    ))
}

/// Copies what is attached to `from` beside its bytes — tags, comments, who else may read it — to
/// `to`. What the system itself attaches to every file, and keeps to itself, is the system's.
#[cfg(unix)]
fn attributes(from: &Path, to: &File) -> std::io::Result<()> {
    use rustix::fs::{XattrFlags, fgetxattr, flistxattr, fsetxattr};
    use rustix::io::Errno;
    let from = File::open(from)?;
    let mut names = vec![0_u8; 64 * 1024];
    let length = match flistxattr(&from, &mut names[..]) {
        Ok(length) => length,
        // A file system that keeps none.
        Err(Errno::NOTSUP) => return Ok(()),
        Err(error) => return Err(error.into()),
    };
    let mut value = vec![0_u8; 64 * 1024];
    for name in names[..length]
        .split(|byte| *byte == 0)
        .filter(|name| !name.is_empty())
    {
        if name.starts_with(b"security.") || name.starts_with(b"trusted.") {
            continue;
        }
        let length = fgetxattr(&from, name, &mut value[..])?;
        fsetxattr(to, name, &value[..length], XattrFlags::empty())?;
    }
    Ok(())
}

#[cfg(all(test, any(unix, windows)))]
mod tests;

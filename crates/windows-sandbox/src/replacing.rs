//! A new file on Windows that is to take the place of another: made with the attributes that can be
//! given at no later moment, and given the access list, the integrity label and the named streams of
//! the one it replaces (ADRs 10486, 11320).
//!
//! Every call here is the standard library's or a safe function of `windows`. What is done where
//! something cannot be carried is the caller's decision, so [`NotCarried`] names it.

use std::ffi::OsStr;
use std::fs::{File, Metadata, OpenOptions};
use std::io;
use std::os::windows::fs::{MetadataExt as _, OpenOptionsExt as _};
use std::path::{Path, PathBuf};

use crate::windows::{Guard, Guarded, stream_names};

/// `winnt.h`'s `GENERIC_READ`.
const GENERIC_READ: u32 = 0x8000_0000;

/// `winnt.h`'s `GENERIC_WRITE`.
const GENERIC_WRITE: u32 = 0x4000_0000;

/// `winnt.h`'s `WRITE_DAC`: the access list may be set.
const WRITE_DAC: u32 = 0x0004_0000;

/// `winnt.h`'s `WRITE_OWNER`, which setting an integrity label takes.
const WRITE_OWNER: u32 = 0x0008_0000;

/// `winnt.h`'s `FILE_ATTRIBUTE_ENCRYPTED`.
const ENCRYPTED: u32 = 0x4000;

/// The attributes the new file is made with where the old one has them: hidden (0x2), system (0x4),
/// archive (0x20), not indexed (0x2000) and encrypted, the last of which can be given at no later
/// moment. Read-only is not among them, since the file is still to be written.
const CREATED_WITH: u32 = 0x2 | 0x4 | 0x20 | 0x2000 | ENCRYPTED;

/// What a new file could not be given of the old one's.
#[derive(Debug, thiserror::Error)]
#[error("{what}: {error}")]
pub struct NotCarried {
    /// Which part, in words: "the access list", "the named stream `:comment:$DATA`".
    pub what: String,
    /// What the system said.
    pub error: io::Error,
}

impl NotCarried {
    fn of(what: &str) -> impl FnOnce(io::Error) -> Self {
        move |error| Self {
            what: what.to_owned(),
            error,
        }
    }
}

/// Makes the file at `path`, which must not be there, with the attributes of the one it is to replace,
/// whose record is `like`.
///
/// The handle may set the access list and the label, which only what makes a file is sure to be let:
/// so they are given through it whatever the list then says about opening another.
///
/// # Errors
///
/// The file system's, [`io::ErrorKind::AlreadyExists`] where something has the name.
pub fn create_like(path: &Path, like: &Metadata) -> io::Result<File> {
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .access_mode(GENERIC_READ | GENERIC_WRITE | WRITE_DAC | WRITE_OWNER)
        .attributes(like.file_attributes() & CREATED_WITH)
        .open(path)
}

/// Gives `file`, of [`create_like`], the access list and the integrity label of `original`, each read
/// back, and holds it to the encryption of `original`, which it was made with or never will have.
///
/// Before a byte is written, so that the bytes are never open to somebody the old file was closed to.
///
/// # Errors
///
/// What could not be given.
pub fn carry_guards(original: &File, file: &File) -> Result<(), NotCarried> {
    const ENCRYPTION: &str = "the encryption";
    let encrypted = |file: &File| {
        file.metadata()
            .map(|found| found.file_attributes() & ENCRYPTED != 0)
            .map_err(NotCarried::of(ENCRYPTION))
    };
    if encrypted(original)? && !encrypted(file)? {
        return Err(NotCarried::of(ENCRYPTION)(io::Error::other(
            "the file system made the new file without it",
        )));
    }
    for (guard, what) in [
        (Guard::AccessList, "the access list"),
        (Guard::IntegrityLabel, "the integrity label"),
    ] {
        let given = Guarded::of(original, guard)
            .and_then(|guarded| guarded.give(file))
            .map_err(io::Error::other)
            .map_err(NotCarried::of(what))?;
        if !given {
            return Err(NotCarried::of(what)(io::Error::other(
                "the file system answered another one when it was read back",
            )));
        }
    }
    Ok(())
}

/// Copies every named stream of the file at `from` onto the one at `to`, once that has the access list
/// of the first. The stream that says a file came from the Internet is one of them.
///
/// # Errors
///
/// Which stream could not be copied.
pub fn carry_streams(from: &Path, to: &Path) -> Result<(), NotCarried> {
    /// The stream `name` of the file at `path`, as a path spells it.
    fn stream(path: &Path, name: &OsStr) -> PathBuf {
        let mut spelled = path.as_os_str().to_owned();
        spelled.push(name);
        PathBuf::from(spelled)
    }

    let names = stream_names(from)
        .map_err(io::Error::other)
        .map_err(NotCarried::of("the named streams"))?;
    for name in names {
        File::open(stream(from, &name))
            .and_then(|mut held| {
                let mut copy = File::create(stream(to, &name))?;
                io::copy(&mut held, &mut copy)?;
                copy.sync_all()
            })
            .map_err(|error| NotCarried {
                what: format!("the named stream `{}`", name.to_string_lossy()),
                error,
            })?;
    }
    Ok(())
}

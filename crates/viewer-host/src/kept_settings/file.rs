//! The file itself: where it lies, how it is read, and how one line of it is changed.

use std::borrow::Cow;
use std::fs::{File, OpenOptions};
use std::io::{self, Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use super::{Name, NotKept, Value};

/// The most that is read of the file, in bytes: five times what every setting there is takes when
/// each is written down, so that a person has room for remarks.
pub const BOUND: u64 = 4096;

/// How long a change waits for another window that is writing. A write is a few milliseconds, so
/// past this the other one has stopped, and a window that waited on would have stopped with it.
const PATIENCE: Duration = Duration::from_millis(500);

/// How often a held lock is asked for again.
const ASKED_EVERY: Duration = Duration::from_millis(5);

/// What stands at the head of a file this program begins.
const HEAD: &str = "# Quorra's settings: what you changed, and nothing about any document.\n\
                    # One \"name = value\" a line; \"quorra --settings\" prints them all.\n";

/// Why the file was not read. The window opens as delivered, and leaves the file as it is.
#[derive(Debug, thiserror::Error)]
pub enum Unread {
    /// The system says nowhere that a person's settings lie.
    #[error("this system names no place for a person's settings ({0} is not set)")]
    NoPlace(&'static str),
    /// A link stands in its place. Following one would let whoever may write the link choose which
    /// file is read and written over.
    #[error("{} is a link, and the settings are read from a file only", .path.display())]
    Link {
        /// The file.
        path: PathBuf,
    },
    /// A directory stands in its place.
    #[error("{} is a directory, not a file", .path.display())]
    Directory {
        /// The file.
        path: PathBuf,
    },
    /// Something else that is no regular file: a pipe, a device.
    #[error("{} is not a regular file", .path.display())]
    NotAFile {
        /// The file.
        path: PathBuf,
    },
    /// Others than the machine's administrator may write an organisation's file or its folder, so what
    /// stands there is not known to be the administrator's word ([`super::company`]).
    #[error("others than this machine's administrator may write {}", .path.display())]
    NotTheAdministrators {
        /// The file or the folder.
        path: PathBuf,
    },
    /// It is larger than [`BOUND`].
    #[error("{} is larger than the {BOUND} bytes settings may take", .path.display())]
    TooLarge {
        /// The file.
        path: PathBuf,
    },
    /// The file system would not give it.
    #[error("cannot read {}: {source}", .path.display())]
    Unreadable {
        /// The file.
        path: PathBuf,
        /// The file system's error.
        source: io::Error,
    },
}

/// What is wrong with one line, as what is said of it: which line it is stands before that.
/// The line is left as it stands and the others count.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Trouble {
    /// The line is not UTF-8.
    #[error("is not text")]
    NotText {
        /// Its number, from one.
        line: usize,
    },
    /// The line has no `=`.
    #[error("has no \"=\"")]
    NoValue {
        /// Its number, from one.
        line: usize,
    },
    /// The name is none of this program's.
    #[error("names {name}, which is no setting of this program")]
    NoSuchName {
        /// Its number, from one.
        line: usize,
        /// The name, quoted.
        name: String,
    },
    /// The value is none the setting takes.
    #[error("gives {name} the value {value}; it takes {}", .name.takes())]
    NoSuchValue {
        /// Its number, from one.
        line: usize,
        /// The setting.
        name: Name,
        /// The value, quoted.
        value: String,
    },
    /// An organisation fixes a setting at what is no value of it, so it is fixed at its strictest.
    #[error("fixes {name} at what is no value of it, so it is fixed at {strictest}; it takes {}", .name.takes())]
    FixedAtStrictest {
        /// Its number, from one.
        line: usize,
        /// The setting.
        name: Name,
        /// What it is fixed at.
        strictest: String,
    },
    /// An organisation fixes what is the person's to choose.
    #[error("fixes {name}, which is the person's to choose; its value is a default")]
    NotToBeFixed {
        /// Its number, from one.
        line: usize,
        /// The setting.
        name: Name,
    },
    /// A reason that is no text, or one for a setting no line fixes.
    #[error("gives a reason for a setting that is not fixed")]
    NoReason {
        /// Its number, from one.
        line: usize,
    },
    /// The setting has been given on an earlier line, and the later one counts.
    #[error("gives {name} a second time, and the later line counts")]
    Again {
        /// Its number, from one.
        line: usize,
        /// The setting.
        name: Name,
    },
}

impl Trouble {
    /// The number of the line it is about; of the value, in an organisation's policy ([`super::company`]).
    pub(super) const fn line(&self) -> usize {
        match self {
            Self::NotText { line }
            | Self::NoValue { line }
            | Self::NoSuchName { line, .. }
            | Self::NoSuchValue { line, .. }
            | Self::Again { line, .. }
            | Self::FixedAtStrictest { line, .. }
            | Self::NotToBeFixed { line, .. }
            | Self::NoReason { line } => *line,
        }
    }
}

/// Where a person's settings lie on this system.
///
/// - Linux and the other systems of its kind: `$XDG_CONFIG_HOME`, else `$HOME/.config`. The XDG base
///   directory specification has a relative path there ignored, and so does this.
/// - Windows: `%LOCALAPPDATA%`, the part of a profile that stays on the machine, since a window's
///   size belongs to the machine's screen.
/// - macOS: `~/Library/Application Support`. `~/Library/Preferences` is for the property lists the
///   system's own preferences service writes, and this is a text a person may open.
///
/// # Errors
///
/// [`Unread::NoPlace`], naming the variable that was looked for last.
pub fn place() -> Result<PathBuf, Unread> {
    place_in(|variable| std::env::var_os(variable).map(PathBuf::from))
}

/// [`place`] in the environment `variable` answers for.
pub(super) fn place_in(
    variable: impl Fn(&'static str) -> Option<PathBuf>,
) -> Result<PathBuf, Unread> {
    let named = |name: &'static str| variable(name).filter(|path| path.is_absolute());
    let from = |name: &'static str, below: &str| {
        named(name)
            .map(|path| path.join(below))
            .ok_or(Unread::NoPlace(name))
    };
    let directory = if cfg!(windows) {
        from("LOCALAPPDATA", "")?
    } else if cfg!(target_os = "macos") {
        from("HOME", "Library/Application Support")?
    } else {
        named("XDG_CONFIG_HOME").map_or_else(|| from("HOME", ".config"), Ok)?
    };
    Ok(directory.join("quorra").join("settings.txt"))
}

/// The bytes of the file at `path`, or `None` where there is none.
pub(super) fn read(path: &Path) -> Result<Option<Vec<u8>>, Unread> {
    let named = || path.to_path_buf();
    let unreadable = |source| Unread::Unreadable {
        path: named(),
        source,
    };
    // Asked of the name before the file is opened: opening a pipe would wait for its other end.
    let kind = match std::fs::symlink_metadata(path) {
        Ok(kind) => kind,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(source) => return Err(unreadable(source)),
    };
    if kind.is_symlink() {
        return Err(Unread::Link { path: named() });
    }
    if kind.is_dir() {
        return Err(Unread::Directory { path: named() });
    }
    if !kind.is_file() {
        return Err(Unread::NotAFile { path: named() });
    }
    contents(path).map(Some)
}

/// The bytes of the regular file at `path`, at most [`BOUND`] of them.
pub(super) fn contents(path: &Path) -> Result<Vec<u8>, Unread> {
    // The bound is held on what is read, not on the length stated: the file may have grown since.
    // Room for any file that is taken, so that it is asked for once and not as the file grows in it.
    let mut bytes =
        Vec::with_capacity(usize::try_from(BOUND).map_or(0, |bound| bound.saturating_add(1)));
    File::open(path)
        .and_then(|file| file.take(BOUND.saturating_add(1)).read_to_end(&mut bytes))
        .map_err(|source| Unread::Unreadable {
            path: path.to_path_buf(),
            source,
        })?;
    if bytes.len() as u64 > BOUND {
        return Err(Unread::TooLarge {
            path: path.to_path_buf(),
        });
    }
    Ok(bytes)
}

/// A line cut into what it says and its remark, which begins with a `#` outside quotation marks.
fn remark(line: &str) -> (&str, Option<&str>) {
    let (mut within, mut stroke) = (false, false);
    let begins = line.char_indices().find(|(_, sign)| {
        let plain = !std::mem::take(&mut stroke);
        match sign {
            '\\' if within && plain => stroke = true,
            '"' if plain => within = !within,
            '#' if !within => return true,
            _ => {}
        }
        false
    });
    begins.map_or((line, None), |(at, _)| {
        (&line[..at], Some(line[at..].trim_end()))
    })
}

/// The name before a line's `=`, as this program writes names, and what stands after it. `said` has no
/// blanks at its ends.
fn halves(said: &str) -> Option<(Cow<'_, str>, &str)> {
    let (name, value) = said.split_once('=')?;
    Some((as_named(name.trim_end()), value.trim_start()))
}

/// `name` as this program writes names. It has no blanks at its ends.
pub(super) fn as_named(name: &str) -> Cow<'_, str> {
    // Every byte is asked, with no way out at the first that is not plain, so that the compiler asks
    // sixteen at once: 1,800 instructions fewer of a file in which every setting is changed.
    let plain = |word: &str| {
        word.bytes().fold(true, |plain, byte| {
            plain & byte.is_ascii_graphic() & !byte.is_ascii_uppercase()
        })
    };
    // Nearly every name is one word as it is to be, so that is asked first; an organisation's is two.
    let as_written = plain(name) || name.split(' ').all(|word| !word.is_empty() && plain(word));
    if as_written {
        name.into()
    } else {
        let words = name.split_whitespace().collect::<Vec<_>>().join(" ");
        words.to_ascii_lowercase().into()
    }
}

/// What stands between the quotation marks `value` begins and ends with, or `value` as it is where it
/// has none; `None` where they do not close.
pub(super) fn unquoted(value: &str) -> Option<Cow<'_, str>> {
    let Some(rest) = value.strip_prefix('"') else {
        return Some(value.into());
    };
    let mut text = String::new();
    let mut signs = rest.chars();
    loop {
        match signs.next()? {
            '"' => return signs.next().is_none().then(|| text.into()),
            '\\' => text.push(signs.next()?),
            sign => text.push(sign),
        }
    }
}

/// `written` as a value of `name`: its words in any letters, its texts as they stand.
pub(super) fn value_of(name: Name, written: &str) -> Option<Value> {
    worth(name, &unquoted(written)?)
}

/// [`value_of`], of a text that stands without quotation marks.
pub(super) fn worth(name: Name, written: &str) -> Option<Value> {
    if name.is_a_text() || !written.bytes().any(|byte| byte.is_ascii_uppercase()) {
        name.value(written)
    } else {
        name.value(&written.to_ascii_lowercase())
    }
}

/// The mark some editors put before a text's first line, which is no part of the line.
const MARK: &[u8] = b"\xef\xbb\xbf";

/// One line of a file that states something: its number from one, the name before the `=`, and
/// what stands after it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Line<'a> {
    pub(super) number: usize,
    pub(super) name: Cow<'a, str>,
    pub(super) value: &'a str,
}

/// The lines of a file that state something, and what is wrong with those that try to.
pub(super) fn lines(bytes: &[u8]) -> (Vec<Line<'_>>, Vec<Trouble>) {
    // Room for lines shorter than nearly all are, so that the list is not moved as it grows.
    let mut lines = Vec::with_capacity(bytes.len() / 16);
    let mut troubles = Vec::new();
    let bytes = bytes.strip_prefix(MARK).unwrap_or(bytes); // not a repair: most files have none.
    // Asked of the whole file once: most have none, and to find one each letter is looked at.
    let remarks = bytes.contains(&b'#');
    let mut take = |index: usize, text| {
        let number = index.saturating_add(1);
        let said = match text {
            Ok(text) if remarks => remark(text).0.trim(),
            Ok(text) => str::trim(text),
            Err(_) => return troubles.push(Trouble::NotText { line: number }),
        };
        if said.is_empty() {
            return;
        }
        match halves(said) {
            Some((name, value)) => lines.push(Line {
                number,
                name,
                value,
            }),
            None => troubles.push(Trouble::NoValue { line: number }),
        }
    };
    // The whole is asked once whether it is text, which is cheaper than each line for itself; only in a
    // file that is not is each line asked, so that the others count (ADR 11348).
    if let Ok(text) = std::str::from_utf8(bytes) {
        for (index, line) in text.split('\n').enumerate() {
            take(index, Ok(line));
        }
    } else {
        for (index, line) in bytes.split(|byte| *byte == b'\n').enumerate() {
            take(index, std::str::from_utf8(line));
        }
    }
    (lines, troubles)
}

/// What the lines of a file say whose settings `named` knows, the later of two for
/// one setting alone, and what is wrong with the rest.
pub(super) fn values(
    bytes: &[u8],
    named: impl Fn(&str) -> Option<Name>,
) -> (Vec<Value>, Vec<Trouble>) {
    let (lines, mut troubles) = lines(bytes);
    let mut values: Vec<Value> = Vec::with_capacity(lines.len());
    // The names of `values`, each at its value's place: every line's is looked for among those before it.
    let mut seen: Vec<Name> = Vec::with_capacity(lines.len());
    for said in lines {
        let line = said.number;
        let Some(setting) = named(&said.name) else {
            troubles.push(Trouble::NoSuchName {
                line,
                name: crate::policy::quoted(&said.name),
            });
            continue;
        };
        let Some(read) = value_of(setting, said.value) else {
            troubles.push(Trouble::NoSuchValue {
                line,
                name: setting,
                value: crate::policy::quoted(said.value),
            });
            continue;
        };
        if let Some(earlier) = seen.iter().position(|name| *name == setting) {
            values.remove(earlier);
            seen.remove(earlier);
            troubles.push(Trouble::Again {
                line,
                name: setting,
            });
        }
        values.push(read);
        seen.push(setting);
    }
    troubles.sort_by_key(Trouble::line);
    (values, troubles)
}

/// The file with `name`'s line saying `value`, or with none for it, and every other byte as it was.
///
/// The first line for the setting is the one that stays, with its remark; a second one goes,
/// because it would count against the new value.
pub(super) fn with(bytes: &[u8], name: Name, value: Option<&Value>) -> Vec<u8> {
    let mut written = Vec::with_capacity(bytes.len().saturating_add(64));
    let mut owed = value.map(|value| format!("{name} = {value}"));
    let (mark, lines) = bytes
        .strip_prefix(MARK)
        .map_or((&[][..], bytes), |rest| (MARK, rest));
    written.extend_from_slice(mark);
    for line in lines.split_inclusive(|byte| *byte == b'\n') {
        let text = std::str::from_utf8(line).ok();
        let of_this = text.and_then(|text| {
            let (said, remark) = remark(text);
            let (named, _) = halves(said.trim())?;
            (Name::read_any(&named) == Some(name)).then_some((text, remark))
        });
        let Some((text, remark)) = of_this else {
            written.extend_from_slice(line);
            continue;
        };
        let Some(new) = owed.take() else {
            continue;
        };
        written.extend_from_slice(new.as_bytes());
        if let Some(remark) = remark {
            written.push(b' ');
            written.extend_from_slice(remark.as_bytes());
        }
        written.extend_from_slice(&text.as_bytes()[text.trim_end_matches(['\r', '\n']).len()..]);
    }
    if let Some(new) = owed {
        if written.len() > mark.len() && !written.ends_with(b"\n") {
            written.push(b'\n');
        }
        written.extend_from_slice(new.as_bytes());
        written.push(b'\n');
    }
    written
}

/// Puts `value` for `name` into the file at `path`, or takes the setting out of it: the file as it
/// stands now, read, changed and put in its place whole, with every other window kept out.
pub(super) fn change(path: &Path, name: Name, value: Option<&Value>) -> Result<(), NotKept> {
    // A setting back at what was delivered, in a file nobody has begun: no file, no directory.
    if value.is_none() && read(path)?.is_none() {
        return Ok(());
    }
    // `place` joins two names to a directory, so there is a directory; a bare name is in this one.
    let directory = path
        .parent()
        .map_or_else(|| Path::new("."), |parent| parent);
    let unwritten = |path: &Path| {
        let path = path.to_path_buf();
        move |source| NotKept::Unwritten { path, source }
    };
    std::fs::create_dir_all(directory).map_err(unwritten(directory))?;
    let lock = path.with_extension("lock");
    // Released where it is dropped, at the end, and by the system where this process is killed.
    let _held = hold(&lock, path)?;
    let standing = read(path)?;
    let begun = standing.is_some();
    let old = standing.unwrap_or_else(|| HEAD.as_bytes().to_vec());
    let new = with(&old, name, value);
    if begun && new == old {
        return Ok(());
    }
    if new.len() as u64 > BOUND {
        return Err(NotKept::TooLarge {
            path: path.to_path_buf(),
        });
    }
    let beside = path.with_extension("new");
    put_beside(&beside, &new, begun.then_some(path)).map_err(unwritten(&beside))?;
    std::fs::rename(&beside, path).map_err(unwritten(path))?;
    // The name is on the disk only once the directory is. Windows gives no directory to be synced,
    // and its file system writes the change of a name down before it answers.
    #[cfg(unix)]
    File::open(directory)
        .and_then(|directory| directory.sync_all())
        .map_err(unwritten(directory))?;
    Ok(())
}

/// The lock beside the file, taken, or [`NotKept::Held`] after [`PATIENCE`].
///
/// A file of its own, because the settings' file is another one after every change and a lock on it
/// would be a lock on the one before.
fn hold(lock: &Path, path: &Path) -> Result<File, NotKept> {
    let unwritten = |source| NotKept::Unwritten {
        path: lock.to_path_buf(),
        source,
    };
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(lock)
        .map_err(unwritten)?;
    let began = Instant::now();
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(file),
            Err(std::fs::TryLockError::WouldBlock) if began.elapsed() < PATIENCE => {
                std::thread::sleep(ASKED_EVERY);
            }
            Err(std::fs::TryLockError::WouldBlock) => {
                return Err(NotKept::Held {
                    path: path.to_path_buf(),
                });
            }
            Err(std::fs::TryLockError::Error(source)) => return Err(unwritten(source)),
        }
    }
}

/// `bytes` on the disk under the name `beside`, with the permissions of `like` where there is one.
fn put_beside(beside: &Path, bytes: &[u8], like: Option<&Path>) -> io::Result<()> {
    // One left by a window that was killed between the two steps; under the lock it is nobody's.
    match std::fs::remove_file(beside) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    let mut file = OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(beside)?;
    if let Some(like) = like {
        file.set_permissions(std::fs::metadata(like)?.permissions())?;
    }
    file.write_all(bytes)?;
    file.sync_all()
}

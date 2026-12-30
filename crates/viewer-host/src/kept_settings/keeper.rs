//! What the settings are in one window, and where what the person changes goes.

use std::path::{Path, PathBuf};

use super::company::{Company, Fixed};
use super::file::{self, BOUND, Unread};
use super::launch::{Delivered, told};
use super::{Name, SIDES, Value, later};

/// Why a change was not kept. The window has it all the same, until it closes.
#[derive(Debug, thiserror::Error)]
pub enum NotKept {
    /// The organisation has fixed the setting.
    #[error("{0}")]
    Fixed(String),
    /// The file is one this program does not read, so it is not written over.
    #[error("{0}")]
    NotRead(#[from] Unread),
    /// The file would grow past [`BOUND`].
    #[error("{} would be larger than the {BOUND} bytes that are read of it", .path.display())]
    TooLarge {
        /// The file.
        path: PathBuf,
    },
    /// Another window held the file for longer than a change is waited for.
    #[error("another window has been writing {} for too long", .path.display())]
    Held {
        /// The file.
        path: PathBuf,
    },
    /// The file system would not take it.
    #[error("cannot write {}: {source}", .path.display())]
    Unwritten {
        /// The file or the directory it was to stand in.
        path: PathBuf,
        /// The file system's error.
        source: std::io::Error,
    },
}

/// What each setting is in one window, where a change of one goes, and what is read late.
///
/// The value of a setting is the first of these that states one: what the organisation fixed, what
/// this start or this window was told and no file has, the person's files, the organisation's
/// default, and the program as delivered.
///
/// The default keeps nothing and has everything as delivered, which is what a window that nobody
/// started with [`super::at_launch`] has: a test's, a program's that holds a window through the C
/// interface.
#[derive(Debug, Clone, Default)]
pub struct Keeper {
    /// The person's first file, or none for a start that reads and writes none
    /// ([`super::AS_DELIVERED`]).
    pub(super) path: Option<PathBuf>,
    /// What this program was delivered with.
    pub(super) delivered: Delivered,
    /// The size the window had when this program last sized it, in points.
    pub(super) sized: Option<(u32, u32)>,
    /// What reading the files left to tell the person.
    pub(super) owed: Vec<String>,
    /// Whether the second file waits to be read.
    pub(super) rest: bool,
    /// What a word of this start said, or a change no file took: this window's alone.
    pub(super) here: Vec<Value>,
    /// What the person's files say, as far as they are read.
    pub(super) files: Vec<Value>,
    /// What the organisation says.
    pub(super) company: Company,
    /// Whether the window was started with [`super::PRIVATE`].
    pub(super) private: bool,
}

/// Puts `value` among `values` in the place of the one for its setting.
pub(super) fn set(values: &mut Vec<Value>, value: Value) {
    unset(values, value.name());
    values.push(value);
}

/// Takes the value of `name` out of `values`: whether there was one.
fn unset(values: &mut Vec<Value>, name: Name) -> bool {
    let before = values.len();
    values.retain(|value| value.name() != name);
    values.len() != before
}

/// The value of `name` among `values`.
pub(super) fn of(values: &[Value], name: Name) -> Option<&Value> {
    values.iter().rev().find(|value| value.name() == name)
}

impl Keeper {
    /// Where this person's unsaved changes are written down, in `codec`'s encoding; `None` for a window
    /// as delivered, which keeps nothing of the person's (ADR 11291).
    #[must_use]
    pub fn shelf(&self, codec: crate::left_unsaved::Codec) -> Option<crate::left_unsaved::Shelf> {
        self.path.as_ref()?;
        crate::left_unsaved::Shelf::of_this_person(codec)
    }

    /// What this window remembers of the files opened in it: nothing on the disk for a window as
    /// delivered, which keeps nothing of the person's, and for a private one (ADR 11403).
    #[must_use]
    pub fn files(&self) -> crate::remembered::Files {
        let here = !self.private && self.path.is_some();
        crate::remembered::Files::kept_at(
            here.then(crate::remembered::place).flatten(),
            self.private,
        )
    }

    /// What `name` is in this window.
    #[must_use]
    pub fn value(&self, name: Name) -> Value {
        self.fixed(name)
            .map(|fixed| fixed.value.clone())
            .or_else(|| of(&self.here, name).cloned())
            .or_else(|| of(&self.files, name).cloned())
            .unwrap_or_else(|| self.given(name))
    }

    /// What `name` is where the person never said: the organisation's default, or as delivered.
    #[must_use]
    pub fn given(&self, name: Name) -> Value {
        of(&self.company.defaults, name)
            .cloned()
            .unwrap_or_else(|| self.delivered.value(name))
    }

    /// Why `name` cannot be changed here, where the organisation fixed it.
    #[must_use]
    pub fn fixed(&self, name: Name) -> Option<&Fixed> {
        self.company.fixed(name)
    }

    /// Whether this window has tools whose form a person can choose.
    #[must_use]
    pub const fn has_tools(&self) -> bool {
        self.delivered.tools.is_some()
    }

    /// Keeps `value`, or takes the setting's line out where `value` is what this person was given:
    /// the file holds what the person changed and nothing else. The window has it whether or not a
    /// file takes it, unless the organisation fixed the setting.
    ///
    /// # Errors
    ///
    /// [`NotKept`], and the file is as it was.
    pub fn keep(&mut self, value: Value) -> Result<(), NotKept> {
        let name = value.name();
        if let Some(fixed) = self.fixed(name) {
            return Err(NotKept::Fixed(fixed.sentence()));
        }
        set(&mut self.here, value.clone());
        let Some(path) = &self.path else {
            return Ok(());
        };
        let line = (value != self.given(name)).then_some(value);
        if name.waits_for_page_one() {
            file::change(&later(path), name, line.as_ref())?;
        } else {
            file::change(path, name, line.as_ref())?;
        }
        unset(&mut self.here, name);
        unset(&mut self.files, name);
        self.files.extend(line);
        Ok(())
    }

    /// [`Self::keep`], with the sentence a window says where it was not kept.
    #[must_use]
    pub fn keep_or_say(&mut self, value: Value) -> Option<String> {
        let (name, written) = (value.name(), value.to_string());
        match self.keep(value) {
            Ok(()) => None,
            Err(NotKept::Fixed(why)) => Some(format!("{name}: {why}")),
            Err(why) => Some(format!(
                "{name} is {written} in this window and is forgotten when it closes: {why}"
            )),
        }
    }

    /// Reads what page one did not need, the first time it is asked: once page one is up, and before a
    /// save or the dialogue of settings, which may come sooner. Answers what is not as delivered, for the
    /// window to take in, and what it says of the file.
    #[must_use]
    pub fn the_rest(&mut self) -> (Vec<Value>, Vec<String>) {
        if !std::mem::take(&mut self.rest) {
            return (Vec::new(), Vec::new());
        }
        let (values, said) = self.rest_of_the_values();
        self.files.extend(values);
        let news = Name::all()
            .filter(|name| name.waits_for_page_one())
            // A word typed at this start has been in force since then.
            .filter(|name| self.fixed(*name).is_some() || of(&self.here, *name).is_none())
            .map(|name| self.value(name))
            .filter(|value| *value != self.delivered.value(value.name()))
            .collect();
        (news, said)
    }

    /// What the second file says, and what is wrong with it.
    pub(super) fn rest_of_the_values(&self) -> (Vec<Value>, Vec<String>) {
        let Some(path) = self.path.as_deref().map(later) else {
            return (Vec::new(), Vec::new());
        };
        match file::read(&path) {
            Ok(None) => (Vec::new(), Vec::new()),
            Ok(Some(bytes)) => {
                let (values, troubles) = file::values(&bytes, Name::read_later);
                (values, told(&path, &troubles).into_iter().collect())
            }
            Err(unread) => (
                Vec::new(),
                vec![format!(
                    "a part of your settings was not read, and is as delivered: {unread}"
                )],
            ),
        }
    }

    /// The files read again, because another window wrote one of them: what is different in this window now.
    ///
    /// A line that is the same as before says nothing, so what this window alone was told stays; one
    /// that is another is the person's latest word and stands before it. A file that cannot be read now
    /// changes nothing.
    #[must_use]
    pub fn read_again(&mut self) -> Vec<Value> {
        let Some(path) = self.path.clone() else {
            return Vec::new();
        };
        let read = |path: &Path, named: fn(&str) -> Option<Name>| {
            file::read(path)
                .ok()
                .map(|bytes| bytes.map_or_default(|bytes| file::values(&bytes, named).0))
        };
        let Some(mut files) = read(&path, Name::read) else {
            return Vec::new();
        };
        if !self.rest {
            let Some(rest) = read(&later(&path), Name::read_later) else {
                return Vec::new();
            };
            files.extend(rest);
        }
        let before = std::mem::replace(&mut self.files, files);
        let mut news = Vec::new();
        for name in Name::all().filter(|name| *name != Name::WindowSize) {
            let (was, is) = (of(&before, name), of(&self.files, name));
            if was == is {
                continue;
            }
            let was = was.cloned().unwrap_or_else(|| self.given(name));
            let was = of(&self.here, name).cloned().unwrap_or(was);
            unset(&mut self.here, name);
            let is = self.value(name);
            if self.fixed(name).is_none() && was != is {
                news.push(is);
            }
        }
        news
    }

    /// The folder this person's files lie in, for [`super::watch`].
    #[must_use]
    pub fn folder(&self) -> Option<&Path> {
        self.path.as_deref()?.parent()
    }

    /// The window has `size`, in points, and the person had no part in it: it has just come up, or
    /// a document asked for its own size (Table 147's `/FitWindow`).
    pub const fn sized(&mut self, size: (u32, u32)) {
        self.sized = Some(size);
    }

    /// The window closes at `size`, in points: kept where the person made it so.
    ///
    /// A window that was never shown has no size to keep, and one still at the size this program
    /// gave it has none of the person's.
    #[must_use]
    pub fn closes_at(&mut self, size: (u32, u32)) -> Option<String> {
        let (width, height) = size;
        let given = self.sized?;
        // A point either way is a toolkit's rounding between its points and the screen's.
        let moved = given.0.abs_diff(width) > 1 || given.1.abs_diff(height) > 1;
        (moved && SIDES.contains(&width) && SIDES.contains(&height))
            .then(|| self.keep_or_say(Value::WindowSize(width, height)))
            .flatten()
    }

    /// What reading the file left to say, once: the window says it when page one is up.
    pub fn owed(&mut self) -> Vec<String> {
        std::mem::take(&mut self.owed)
    }
}

//! What a window starts with: the file under the command line, and the words that ask about it.

use std::ffi::{OsStr, OsString};
use std::fmt::Write as _;
use std::path::Path;

use super::{
    AS_DELIVERED, Keeper, LOOKS, Name, PRIVATE, RESTS, Rest, SETTINGS, TOOLS, Unread, Value, file,
    word_of,
};
use crate::policy::{RESTRICTIONS, SettingError, Taken, Words};
use crate::remembered::Remember;
use crate::restriction::Act;
use crate::saving::SaveTo;
use crate::tools::Form;
use pdf_model::viewer_preferences::PageLayout;
use viewer_core::{RestrictionLevel, RestrictionPolicy};

/// How many of a file's wrong lines are told one by one; the rest are counted.
const TOLD: usize = 4;

/// What one window has where nobody changed anything.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Delivered {
    /// The window's inside, in points.
    pub window_size: (u32, u32),
    /// The form of the tools, or `None` for a window that has none.
    pub tools: Option<Form>,
}

impl Delivered {
    /// The value `name` has.
    pub(super) fn value(self, name: Name) -> Value {
        match name {
            Name::WindowSize => Value::WindowSize(self.window_size.0, self.window_size.1),
            // A window without tools changes no form, and says so in the list ([`AtLaunch::list`]).
            Name::Tools => Value::Tools(self.tools.unwrap_or_default()),
            Name::PageLayout => Value::PageLayout(PageLayout::SinglePage),
            Name::Save => Value::Save(SaveTo::Ask),
            Name::EarlierText => Value::EarlierText(true),
            Name::RememberFiles => Value::RememberFiles(Remember::Ask),
            Name::Restriction(_) | Name::Act(_) => in_force(&Words::default(), name, self),
        }
    }
}

/// The value `words` give `name`, in a window delivered as `delivered`.
fn in_force(words: &Words, name: Name, delivered: Delivered) -> Value {
    let (settings, look) = (words.settings(), words.reader().look);
    let said = match name {
        Name::WindowSize => look
            .window_size
            .map(|(width, height)| Value::WindowSize(width, height)),
        Name::Tools => look.tools.map(Value::Tools),
        Name::PageLayout => look.layout.map(Value::PageLayout),
        Name::Save => Some(Value::Save(look.save)),
        Name::EarlierText => Some(Value::EarlierText(!look.earlier_text_known)),
        Name::RememberFiles => Some(Value::RememberFiles(look.remember)),
        Name::Restriction(operation) => Some(Value::Restriction(
            operation,
            settings.restrictions.level(operation),
        )),
        Name::Act(act) => Some(Value::Act(
            crate::native_window::standing(settings).level_of(act),
        )),
    };
    said.unwrap_or_else(|| delivered.value(name))
}

/// What stands before a window's command line is read ([`at_launch`]).
#[derive(Debug, Default)]
pub struct AtLaunch {
    /// What the file says, for [`Self::words`] and the list.
    values: Vec<Value>,
    /// Where the window's changes go, with what reading the file left to say.
    keeper: Keeper,
}

/// Reads the file of settings for a window delivered as `delivered`, unless [`AS_DELIVERED`] is
/// among the words `typed`.
///
/// The one read of settings on the launch path. It fails nothing: a file that cannot be read is a
/// window as delivered, with a sentence that says so ([`Keeper::owed`]).
#[must_use]
pub fn at_launch(typed: &[OsString], delivered: Delivered) -> AtLaunch {
    let mut start = if typed.iter().any(|word| word == AS_DELIVERED) {
        AtLaunch {
            values: Vec::new(),
            keeper: Keeper {
                delivered,
                ..Keeper::default()
            },
        }
    } else {
        AtLaunch::from(file::place(), delivered)
    };
    start.keeper.private = typed.iter().any(|word| word == PRIVATE);
    if let Some(rest) = &mut start.keeper.rest {
        rest.typed = RESTS
            .into_iter()
            .filter(|(constant, _)| {
                let begins = |word: &OsString| word.to_string_lossy().starts_with(constant);
                typed.iter().any(begins)
            })
            .map(|(_, name)| name)
            .collect();
    }
    // The file's line is another window's to obey; a word typed at this one is answered.
    if delivered.tools.is_none()
        && typed
            .iter()
            .any(|word| word.to_string_lossy().starts_with(TOOLS))
    {
        start
            .keeper
            .owed
            .push(format!("{TOOLS}: this window has no tools of its own"));
    }
    start
}

impl AtLaunch {
    /// [`at_launch`] with no word typed and the file at `path`: for a host whose place for it is
    /// its own, and for what measures or tests a start.
    #[must_use]
    pub fn of(path: std::path::PathBuf, delivered: Delivered) -> Self {
        Self::from(Ok(path), delivered)
    }

    /// [`at_launch`] of the file at `place`.
    pub(super) fn from(place: Result<std::path::PathBuf, Unread>, delivered: Delivered) -> Self {
        let mut keeper = Keeper {
            delivered,
            rest: Some(Rest::default()),
            ..Keeper::default()
        };
        let read = place.and_then(|path| {
            let read = file::read(&path);
            // Kept where it could not be read too, so that a change says why it is not kept.
            keeper.path = Some(path);
            read
        });
        let mut values = Vec::new();
        match read {
            Ok(None) => {}
            Ok(Some(bytes)) => {
                let (said, troubles) = file::values(&bytes, Name::read);
                values = said;
                let said = keeper
                    .path
                    .as_deref()
                    .and_then(|path| told(path, &troubles));
                keeper.owed.extend(said);
            }
            Err(unread) => keeper.owed.push(format!(
                "your settings were not read, and the window is as delivered: {unread}"
            )),
        }
        Self { values, keeper }
    }

    /// The words a command line is read onto: the file's settings, each of which a word typed for
    /// the same thing replaces.
    #[must_use]
    pub fn words(&self) -> Words {
        let mut words = Words::default();
        for value in &self.values {
            words.stands(*value);
        }
        words
    }

    /// Where the window's changes go.
    #[must_use]
    pub fn keeper(&self) -> Keeper {
        self.keeper.clone()
    }

    /// Each setting, its value and where that is from, where [`SETTINGS`] is among the words
    /// `typed`; `None` where a window was asked for.
    ///
    /// # Errors
    ///
    /// The [`crate::WordError`] of a typed word that sets nothing.
    pub fn list(&self, typed: &[OsString]) -> Result<Option<String>, crate::WordError> {
        if !typed.iter().any(|word| word == SETTINGS) {
            return Ok(None);
        }
        // Nothing waits for this list, so it has what page one does not need too.
        let (rest, troubles) = self.keeper.rest_of_the_values();
        let whole = Self {
            values: self.values.iter().copied().chain(rest).collect(),
            keeper: self.keeper(),
        };
        let (words, stated) = whole.stated(typed)?;
        let mut list = match &self.keeper.path {
            Some(path) => format!(
                "The file of settings is {}\nWhat is about saving and about your files is in {}\n",
                path.display(),
                super::later(path).display()
            ),
            None => "No file of settings is read or written.\n".to_owned(),
        };
        for owed in self.keeper.owed.iter().chain(&troubles) {
            let _ = writeln!(list, "note: {owed}"); // Writing into a string does not fail.
        }
        list.push('\n');
        for name in Name::all() {
            let from = if stated.contains(&name) {
                "the command line"
            } else if whole.values.iter().any(|value| value.name() == name) {
                "the file"
            } else {
                "as delivered"
            };
            let value = if name == Name::Tools && self.keeper.delivered.tools.is_none() {
                "(none here)".to_owned()
            } else {
                in_force(&words, name, self.keeper.delivered).to_string()
            };
            let _ = writeln!(list, "{:<38} {value:<20} {from}", name.to_string());
        }
        Ok(Some(list))
    }

    /// The words of `typed` that are settings, read as a window reads them, and which settings they
    /// name. Every other word is a window's own and is passed over.
    fn stated(&self, typed: &[OsString]) -> Result<(Words, Vec<Name>), crate::WordError> {
        let mut words = self.words();
        let mut stated = Vec::new();
        let mut rest = typed.iter();
        while let Some(word) = rest.next() {
            let Some(taken) = words.take(word, &mut rest)? else {
                continue;
            };
            match taken {
                Taken::Setting(constant) => stated.extend(names_of(constant, word)?),
                Taken::Reader if word == crate::policy::SCRIPTS => {
                    stated.push(Name::Act(Act::RunningScripts));
                }
                Taken::Reader => {}
            }
        }
        Ok((words, stated))
    }
}

/// The settings the word `typed`, which is `constant`'s, gives a value.
fn names_of(constant: &'static str, typed: &OsStr) -> Result<Vec<Name>, SettingError> {
    let one = LOOKS
        .into_iter()
        .chain(RESTS)
        .chain(Act::ALL.map(|act| (word_of(act), Name::Act(act))))
        .find(|(word, _)| *word == constant);
    if let Some((_, name)) = one {
        return Ok(vec![name]);
    }
    if constant == crate::policy::IGNORE_RESTRICTIONS {
        return Ok(RestrictionPolicy::OPERATIONS
            .map(Name::Restriction)
            .to_vec());
    }
    let typed = typed.to_string_lossy();
    let Some(list) = typed.strip_prefix(RESTRICTIONS) else {
        return Ok(Vec::new());
    };
    // The list read onto two policies that agree nowhere: where the two agree now, the list spoke.
    let onto = |level| crate::policy::restrictions(list, RestrictionPolicy::uniform(level));
    let (off, on) = (onto(RestrictionLevel::Off)?, onto(RestrictionLevel::On)?);
    Ok(RestrictionPolicy::OPERATIONS
        .into_iter()
        .filter(|operation| off.level(*operation) == on.level(*operation))
        .map(Name::Restriction)
        .collect())
}

/// One sentence for everything that is wrong with the file's lines, or none.
pub(super) fn told(path: &Path, troubles: &[super::Trouble]) -> Option<String> {
    if troubles.is_empty() {
        return None;
    }
    let mut said = troubles
        .iter()
        .take(TOLD)
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join("; ");
    if let Some(more) = troubles.len().checked_sub(TOLD).filter(|more| *more > 0) {
        let _ = write!(said, "; and {more} more"); // Writing into a string does not fail.
    }
    Some(format!(
        "in your settings, {}, {said}. What is not understood is left as it stands, and the rest \
         counts",
        path.display()
    ))
}

/// Reads `word` where it is one of the command-line words that are no level, with the constant
/// it begins with.
pub(crate) fn look(word: &str) -> Option<(&'static str, Result<Value, SettingError>)> {
    LOOKS.into_iter().chain(RESTS).find_map(|(constant, name)| {
        let value = word.strip_prefix(constant)?;
        let read = name.value(value).ok_or_else(|| SettingError::NotALook {
            word: constant,
            value: value.to_owned(),
            takes: name.takes(),
        });
        Some((constant, read))
    })
}

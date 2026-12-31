//! What a window starts with: the file under the command line, and the words that ask about it.

use std::ffi::{OsStr, OsString};
use std::fmt::Write as _;
use std::path::Path;

use super::company::{self, Company};
use super::{
    AS_DELIVERED, Keeper, LOOKS, Name, PRIVATE, READERS, RESTS, SETTINGS, TOOLS, Unread, Value,
    file, word_of,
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
            Name::FontSubstitute => Value::FontSubstitute(false),
            Name::Author => Value::Author(None),
            Name::Typing => Value::Typing(crate::typing::Typing::Unasked),
            Name::Anchors => Value::Anchors(None),
            Name::Lists => Value::Lists(None),
            Name::UnknownRevocation => Value::UnknownRevocation(false),
            Name::Language => Value::Language(None),
            Name::Memory => Value::Memory(pdf_model::content::MEMO_BUDGET >> 20),
            Name::Restriction(_) | Name::Act(_) => in_force(&Words::default(), name, self),
        }
    }
}

/// The value `words` give `name`, in a window delivered as `delivered`.
fn in_force(words: &Words, name: Name, delivered: Delivered) -> Value {
    let (settings, reader) = (words.settings(), words.reader());
    let look = reader.look;
    let said = match name {
        Name::WindowSize => look
            .window_size
            .map(|(width, height)| Value::WindowSize(width, height)),
        Name::Tools => look.tools.map(Value::Tools),
        Name::PageLayout => look.layout.map(Value::PageLayout),
        Name::Save => Some(Value::Save(look.save)),
        Name::EarlierText => Some(Value::EarlierText(!look.earlier_text_known)),
        Name::RememberFiles => Some(Value::RememberFiles(look.remember)),
        Name::FontSubstitute => Some(Value::FontSubstitute(look.font_substitute)),
        Name::Author => Some(Value::Author(reader.annotation_author.clone())),
        Name::Typing => Some(Value::Typing(reader.typing_language.clone())),
        Name::Anchors => Some(Value::Anchors(reader.trust_anchors.clone())),
        Name::Lists => Some(Value::Lists(reader.trusted_lists.clone())),
        Name::UnknownRevocation => Some(Value::UnknownRevocation(reader.accept_unknown_revocation)),
        Name::Language => Some(Value::Language(reader.language.clone())),
        Name::Memory => reader.document_memo.map(|bytes| Value::Memory(bytes >> 20)),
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

/// Whether `words` say of `name` anything but what is delivered.
pub(crate) fn is_stated(words: &Words, name: Name) -> bool {
    let delivered = Delivered::default();
    in_force(words, name, delivered) != delivered.value(name)
}

/// What stands before a window's command line is read ([`at_launch`]).
#[derive(Debug, Default)]
pub struct AtLaunch {
    /// What the files say, and where the window's changes go.
    keeper: Keeper,
}

/// Reads the files of settings for a window delivered as `delivered`: the organisation's, and the
/// person's unless [`AS_DELIVERED`] is among the words `typed`.
///
/// The one read of settings on the launch path. It fails nothing: a file that cannot be read is a
/// window as delivered, with a sentence that says so ([`Keeper::owed`]).
#[must_use]
pub fn at_launch(typed: &[OsString], delivered: Delivered) -> AtLaunch {
    let place = (!typed.iter().any(|word| word == AS_DELIVERED)).then(file::place);
    let mut start = AtLaunch::from(place, Company::of_this_machine(), delivered);
    start.hears(typed);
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
    /// [`at_launch`] with no word typed and the person's file at `path`, on a machine of no
    /// organisation: for a host whose place for it is its own, and for what measures or tests a start.
    #[must_use]
    pub fn of(path: std::path::PathBuf, delivered: Delivered) -> Self {
        Self::from(Some(Ok(path)), (Company::default(), None), delivered)
    }

    /// [`Self::of`] on a machine whose organisation keeps its settings at `company`.
    #[must_use]
    pub fn of_a_company(
        path: std::path::PathBuf,
        company: &company::Place,
        delivered: Delivered,
    ) -> Self {
        Self::from(Some(Ok(path)), Company::read(Some(company)), delivered)
    }

    /// [`at_launch`] of the person's file at `place`, where one is read, and what the organisation says
    /// with what is told of that.
    pub(super) fn from(
        place: Option<Result<std::path::PathBuf, Unread>>,
        (company, said): (Company, Option<String>),
        delivered: Delivered,
    ) -> Self {
        let mut keeper = Keeper {
            delivered,
            company,
            owed: said.into_iter().collect(),
            rest: true,
            ..Keeper::default()
        };
        let read = place.map_or(Ok(None), |place| {
            let path = place?;
            let read = file::read(&path);
            // Kept where it could not be read too, so that a change says why it is not kept.
            keeper.path = Some(path);
            read
        });
        match read {
            Ok(None) => {}
            Ok(Some(bytes)) => {
                let (said, troubles) = file::values(&bytes, Name::read);
                keeper.files = said;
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
        Self { keeper }
    }

    /// Takes the words `typed` at this start: whether its windows are private, and the settings among
    /// them. [`at_launch`] does so by itself; a caller that reads its command line a word at a time says
    /// each word here with the value after it.
    pub fn hears(&mut self, typed: &[OsString]) {
        self.keeper.private |= typed.iter().any(|word| word == PRIVATE);
        self.hear(typed);
    }

    /// Takes the settings among the words `typed` as this window's, for what its dialogue of settings
    /// shows, and says which of them the organisation fixed otherwise. A word that sets nothing is the
    /// window's own to refuse ([`Words::take`]).
    pub(super) fn hear(&mut self, typed: &[OsString]) {
        if !typed
            .iter()
            .any(|word| word.as_encoded_bytes().starts_with(b"--"))
        {
            return;
        }
        let Ok((words, stated)) = self.stated(typed) else {
            return;
        };
        for name in stated {
            let value = in_force(&words, name, self.keeper.delivered);
            if let Some(fixed) = self.keeper.fixed(name) {
                self.keeper.owed.push(format!(
                    "{name} is {} here, whatever was typed. {}",
                    fixed.value,
                    fixed.sentence()
                ));
            } else {
                super::keeper::set(&mut self.keeper.here, value);
            }
        }
    }

    /// The words a command line is read onto: the settings page one needs, each of which a word typed
    /// for the same thing replaces unless the organisation fixed it.
    #[must_use]
    pub fn words(&self) -> Words {
        let mut words = Words::default();
        let early = |value: &&Value| !value.name().waits_for_page_one();
        let keeper = &self.keeper;
        for value in keeper
            .company
            .defaults
            .iter()
            .chain(&keeper.files)
            .filter(early)
        {
            words.stands(value);
        }
        words.held_to(
            keeper
                .company
                .fixed
                .iter()
                .map(|fixed| fixed.value.clone())
                .collect(),
        );
        words
    }

    /// What the settings are in the window, and where its changes go.
    #[must_use]
    pub fn keeper(&self) -> Keeper {
        self.keeper.clone()
    }

    /// The same to be changed, for a caller whose settings can be changed before it has a window.
    pub const fn keeper_mut(&mut self) -> &mut Keeper {
        &mut self.keeper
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
        let (words, stated) = self.stated(typed)?;
        // Nothing waits for this list, so it has what page one does not need too.
        let mut keeper = self.keeper();
        let (_, troubles) = keeper.the_rest();
        let mut list = match &keeper.path {
            Some(path) => format!(
                "The file of settings is {}\nWhat page one does not need is in the second one, {}\n",
                path.display(),
                super::later(path).display()
            ),
            None => "No file of settings of yours is read or written.\n".to_owned(),
        };
        if let Some(path) = &keeper.company.path {
            let what = if keeper.company.is_policy {
                "Your organisation's settings are in"
            } else {
                "Your organisation's file is"
            };
            let _ = writeln!(list, "{what} {}", path.display());
        }
        for owed in keeper.owed.iter().chain(&troubles) {
            let _ = writeln!(list, "note: {owed}"); // Writing into a string does not fail.
        }
        list.push('\n');
        for name in Name::all() {
            let given = |values: &[Value]| super::keeper::of(values, name).is_some();
            let from = if keeper.fixed(name).is_some() {
                "your organisation, fixed"
            } else if stated.contains(&name) {
                "the command line"
            } else if given(&keeper.files) && name.waits_for_page_one() {
                "the second file"
            } else if given(&keeper.files) {
                "the file"
            } else if given(&keeper.company.defaults) {
                "your organisation"
            } else {
                "as delivered"
            };
            let value = if name == Name::Tools && !keeper.has_tools() {
                "(none here)".to_owned()
            } else if stated.contains(&name) {
                in_force(&words, name, keeper.delivered).to_string()
            } else {
                keeper.value(name).to_string()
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
                Taken::Reader => stated.extend(
                    READERS
                        .into_iter()
                        .find(|(known, _)| word == known)
                        .map(|(_, name)| name),
                ),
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
    let said = listed(troubles, |line| format!("line {line}"))?;
    Some(format!(
        "in your settings, {}, {said}. What is not understood is left as it stands, and the rest \
         counts",
        path.display()
    ))
}

/// What is wrong with a file's lines, one after another, or none. `named` is what the line of a number is
/// called.
pub(super) fn listed(
    troubles: &[super::Trouble],
    named: impl Fn(usize) -> String,
) -> Option<String> {
    if troubles.is_empty() {
        return None;
    }
    let mut said = troubles
        .iter()
        .take(TOLD)
        .map(|trouble| format!("{} {trouble}", named(trouble.line())))
        .collect::<Vec<_>>()
        .join("; ");
    if let Some(more) = troubles.len().checked_sub(TOLD).filter(|more| *more > 0) {
        let _ = write!(said, "; and {more} more"); // Writing into a string does not fail.
    }
    Some(said)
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

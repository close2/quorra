//! The one small file of settings: what a person changed, kept from one start to the next (ADRs
//! 10754, 10988, 11240).
//!
//! It holds what `CLAUDE.md` principle 2 names: the window's size, the form of the tools, the
//! arrangement of the pages, and the levels a person changed for what a document restricts and for
//! what it may ask this machine to do. (The colours of the page are a line here when a window can
//! show a page in other colours.) What page one does not need, the two answers a person gives about
//! saving and the one about remembering their files, lies in a second file of the same form beside
//! it, `settings-saving.txt`, which is read once page one is up ([`Keeper::the_rest`], ADR 11288).
//! **Nothing about a document is in either**: [`Value`] has no variant that holds a text, so there is
//! none to write a name or a place into.
//!
//! # The file
//!
//! One `name = value` a line, `#` before a remark. The names are the command line's own words
//! without their dashes, so that what a person learned at one place is right at the other:
//!
//! ```text
//! window-size = 1200x900
//! tools = ribbon
//! page-layout = continuous
//! links = open
//! restrictions.copy = ask
//! ```
//!
//! A line that says nothing this program understands is left as it stands and told once
//! ([`Trouble`]); the others count all the same. A file this program does not read at all
//! ([`Unread`]) leaves the window as delivered, and is not written either.
//!
//! # Read once, written whole
//!
//! [`at_launch`] reads it in one call before page one, and nothing reads it again until something
//! is changed. A change ([`Keeper::keep`]) is one line: under a lock beside the file, the file as
//! it stands *now* is read, that line is put in its place, and the whole is written under another
//! name and moved over the old one. So a power cut leaves the old file or the new one, and two
//! windows that changed two things keep both.

mod file;
mod launch;
#[cfg(test)]
mod tests;

pub use file::{BOUND, Trouble, Unread, place};
pub(crate) use launch::look;
pub use launch::{AtLaunch, Delivered, at_launch};

use std::fmt;
use std::path::{Path, PathBuf};

use pdf_model::restriction::{Level, Operation};
use pdf_model::viewer_preferences::PageLayout;
use viewer_core::{RestrictionLevel, RestrictionPolicy};

use crate::policy::{
    EMBEDDED_DOCUMENTS, FULL_SCREEN, IMPORT_DATA, LAUNCHED_DOCUMENTS, LINKS, MEDIA_FILES,
    REMOTE_DOCUMENTS, SCRIPTS, SUBMISSIONS,
};
use crate::printing::PRINT_LOSSES;
use crate::remembered::Remember;
use crate::restriction::{Act, ActLevel};
use crate::saving::SaveTo;
use crate::tools::Form;

/// The word that starts a window as this program was delivered: the file of settings is neither
/// read nor written.
pub const AS_DELIVERED: &str = "--as-delivered";

/// The word that prints each setting, its value and where the value is from, and opens no window.
pub const SETTINGS: &str = "--settings";

/// The word for the size of the window, `<width>x<height>` in the desktop's own points.
pub const WINDOW_SIZE: &str = "--window-size=";

/// The word for the form of the tools, `ribbon` or `row` (ADR 11127).
pub const TOOLS: &str = "--tools=";

/// The word for the arrangement of a document that asks for none (Table 29's `/PageLayout`).
pub const PAGE_LAYOUT: &str = "--page-layout=";

/// The word for where *Save* puts what a person changed, `ask`, `into-the-file` or `beside` (ADR
/// 11288).
pub const SAVE: &str = "--save=";

/// The word for whether a save says that the earlier text is still in the file, `on` or `off` (ADR
/// 10842 point 4).
pub const EARLIER_TEXT: &str = "--earlier-text-note=";

/// The word for whether the files a person opens are remembered, `ask`, `on` or `off` (ADR 11402).
pub const REMEMBER_FILES: &str = "--remember-files=";

/// The word that starts a private window: nothing of what is opened in it is remembered, whatever
/// [`REMEMBER_FILES`] says. The settings are read and kept as ever (ADR 11403).
pub const PRIVATE: &str = "--private";

/// The three words page one needs that are no level, with what each sets.
const LOOKS: [(&str, Name); 3] = [
    (WINDOW_SIZE, Name::WindowSize),
    (TOOLS, Name::Tools),
    (PAGE_LAYOUT, Name::PageLayout),
];

/// The three words page one does not need.
const RESTS: [(&str, Name); 3] = [
    (SAVE, Name::Save),
    (EARLIER_TEXT, Name::EarlierText),
    (REMEMBER_FILES, Name::RememberFiles),
];

/// The second file, beside the one at `path` and named after it.
fn later(path: &Path) -> PathBuf {
    let mut name = path.file_stem().unwrap_or_default().to_owned(); // not a repair: a file has a name.
    name.push("-saving.txt");
    path.with_file_name(name)
}

/// The smallest and the largest side a window's size is taken at, in points. Under the first there
/// is no page to see and no edge to take hold of; past the second no screen is.
const SIDES: std::ops::RangeInclusive<u32> = 200..=16_384;

/// How a window looks before its document is known, where the person said.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Look {
    /// The window's inside, in points: `None` for the toolkit's own first size.
    pub window_size: Option<(u32, u32)>,
    /// The form of the tools: `None` for the one a person meets first ([`Form::first`]).
    pub tools: Option<Form>,
    /// The arrangement of a document that states none: `None` for Table 29's default.
    pub layout: Option<PageLayout>,
    /// Where *Save* writes.
    pub save: SaveTo,
    /// Whether the person wants no more word that the earlier text is still in a file they saved.
    pub earlier_text_known: bool,
    /// Whether the files the person opens are remembered: where the switch *Remember Files* stands.
    pub remember: Remember,
}

/// What a setting is the setting of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Name {
    /// [`WINDOW_SIZE`].
    WindowSize,
    /// [`TOOLS`].
    Tools,
    /// [`PAGE_LAYOUT`].
    PageLayout,
    /// [`SAVE`].
    Save,
    /// [`EARLIER_TEXT`].
    EarlierText,
    /// [`REMEMBER_FILES`].
    RememberFiles,
    /// The window's level for one thing a document may restrict.
    Restriction(Operation),
    /// The level of one thing a document may ask this machine to do.
    Act(Act),
}

/// A setting with its value: one line of the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Value {
    /// The window's inside, in points.
    WindowSize(u32, u32),
    /// The form of the tools.
    Tools(Form),
    /// The arrangement of a document that states none.
    PageLayout(PageLayout),
    /// Where *Save* writes.
    Save(SaveTo),
    /// Whether a save says that the earlier text is still in the file.
    EarlierText(bool),
    /// Whether files are remembered.
    RememberFiles(Remember),
    /// A level over what a document restricts.
    Restriction(Operation, RestrictionLevel),
    /// A level of what a document may ask this machine to do.
    Act(ActLevel),
}

/// The name an operation's line begins with, before its own word.
const RESTRICTION: &str = "restrictions.";

/// A command-line word as the file writes it: no dashes, and no sign after it.
fn bare(word: &'static str) -> &'static str {
    word.trim_start_matches('-').trim_end_matches('=')
}

/// The command-line word whose level is `act`'s.
const fn word_of(act: Act) -> &'static str {
    match act {
        Act::Submitting => SUBMISSIONS,
        Act::OpeningEmbedded => EMBEDDED_DOCUMENTS,
        Act::RunningScripts => SCRIPTS,
        Act::LaunchedDocuments => LAUNCHED_DOCUMENTS,
        Act::HandingMedia => MEDIA_FILES,
        Act::ImportingData => IMPORT_DATA,
        Act::EnteringFullScreen => FULL_SCREEN,
        Act::PrintingWithLosses => PRINT_LOSSES,
        Act::OpeningLinks => LINKS,
        Act::OpeningRemote => REMOTE_DOCUMENTS,
    }
}

/// The six arrangements, in Table 29's order.
const LAYOUTS: [PageLayout; 6] = [
    PageLayout::SinglePage,
    PageLayout::OneColumn,
    PageLayout::TwoColumnLeft,
    PageLayout::TwoColumnRight,
    PageLayout::TwoPageLeft,
    PageLayout::TwoPageRight,
];

/// An arrangement as a person writes it: [`crate::layout_name`]'s words.
const fn layout_word(layout: PageLayout) -> &'static str {
    match layout {
        PageLayout::SinglePage => "single-page",
        PageLayout::OneColumn => "continuous",
        PageLayout::TwoPageLeft => "two-pages",
        PageLayout::TwoColumnLeft => "two-pages-continuous",
        PageLayout::TwoPageRight => "two-pages-cover-alone",
        PageLayout::TwoColumnRight => "two-pages-cover-alone-continuous",
    }
}

/// The levels a window has where nobody changed one, whose entries are every level there is.
fn delivered_levels() -> crate::Restrictions {
    crate::native_window::standing(crate::Settings::default())
}

/// The two forms of the tools.
const FORMS: [Form; 2] = [Form::Large, Form::Small];

/// A form of the tools as a person writes it.
const fn form_word(form: Form) -> &'static str {
    match form {
        Form::Large => "ribbon",
        Form::Small => "row",
    }
}

/// The three places of a save.
const SAVES: [SaveTo; 3] = [SaveTo::Ask, SaveTo::IntoTheFile, SaveTo::Beside];

/// Where a save goes, as a person writes it.
const fn save_word(to: SaveTo) -> &'static str {
    match to {
        SaveTo::Ask => "ask",
        SaveTo::IntoTheFile => "into-the-file",
        SaveTo::Beside => "beside",
    }
}

/// The three answers about remembering.
const REMEMBERS: [Remember; 3] = [Remember::Ask, Remember::On, Remember::Off];

/// Whether files are remembered, as a person writes it.
const fn remember_word(remember: Remember) -> &'static str {
    match remember {
        Remember::Ask => "ask",
        Remember::On => "on",
        Remember::Off => "off",
    }
}

/// A thing said or not, as a person writes it.
const fn switch_word(on: bool) -> &'static str {
    if on { "on" } else { "off" }
}

/// `pdf_model`'s level as the window's.
const fn window_level(level: Level) -> RestrictionLevel {
    match level {
        Level::Off => RestrictionLevel::Off,
        Level::On => RestrictionLevel::On,
        Level::Ask => RestrictionLevel::Ask,
        Level::Warn => RestrictionLevel::Warn,
    }
}

impl Name {
    /// Every setting, in the order they are printed.
    pub fn all() -> impl Iterator<Item = Self> {
        LOOKS
            .into_iter()
            .chain(RESTS)
            .map(|(_, name)| name)
            .chain(Act::ALL.into_iter().map(Self::Act))
            .chain(
                RestrictionPolicy::OPERATIONS
                    .into_iter()
                    .map(Self::Restriction),
            )
    }

    /// Whether page one does without it, so that it lies in the second file.
    #[must_use]
    pub const fn waits_for_page_one(self) -> bool {
        matches!(self, Self::Save | Self::EarlierText | Self::RememberFiles)
    }

    /// The setting of the second file `word` names.
    fn read_later(word: &str) -> Option<Self> {
        RESTS
            .into_iter()
            .find(|(known, _)| bare(known) == word)
            .map(|(_, name)| name)
    }

    /// The setting `word` names, as the first file writes it.
    fn read(word: &str) -> Option<Self> {
        if let Some(operation) = word.strip_prefix(RESTRICTION) {
            return RestrictionPolicy::operation_named(operation).map(Self::Restriction);
        }
        LOOKS
            .into_iter()
            .chain(Act::ALL.map(|act| (word_of(act), Self::Act(act))))
            .find(|(known, _)| bare(known) == word)
            .map(|(_, name)| name)
    }

    /// What a value of this setting is, for the sentence about one that is not.
    #[must_use]
    pub fn takes(self) -> String {
        match self {
            Self::WindowSize => format!(
                "<width>x<height>, each {} to {}",
                SIDES.start(),
                SIDES.end()
            ),
            Self::Tools => FORMS.map(form_word).join(", "),
            Self::PageLayout => LAYOUTS.map(layout_word).join(", "),
            Self::Save => SAVES.map(save_word).join(", "),
            Self::EarlierText => [true, false].map(switch_word).join(", "),
            Self::RememberFiles => REMEMBERS.map(remember_word).join(", "),
            Self::Restriction(_) => [Level::Off, Level::On, Level::Ask, Level::Warn]
                .map(Level::as_str)
                .join(", "),
            Self::Act(act) => delivered_levels()
                .act_entries(act)
                .iter()
                .map(|entry| entry.label)
                .collect::<Vec<_>>()
                .join(", "),
        }
    }

    /// `text` as a value of this setting.
    #[must_use]
    pub fn value(self, text: &str) -> Option<Value> {
        match self {
            Self::WindowSize => {
                let (width, height) = text.split_once('x')?;
                let side = |text: &str| {
                    let side = text.trim().parse::<u32>().ok()?;
                    SIDES.contains(&side).then_some(side)
                };
                Some(Value::WindowSize(side(width)?, side(height)?))
            }
            Self::Tools => FORMS
                .into_iter()
                .find(|form| form_word(*form) == text)
                .map(Value::Tools),
            Self::PageLayout => LAYOUTS
                .into_iter()
                .find(|layout| layout_word(*layout) == text)
                .map(Value::PageLayout),
            Self::Save => SAVES
                .into_iter()
                .find(|to| save_word(*to) == text)
                .map(Value::Save),
            Self::EarlierText => [true, false]
                .into_iter()
                .find(|on| switch_word(*on) == text)
                .map(Value::EarlierText),
            Self::RememberFiles => REMEMBERS
                .into_iter()
                .find(|remember| remember_word(*remember) == text)
                .map(Value::RememberFiles),
            Self::Restriction(operation) => {
                Level::parse(text).map(|level| Value::Restriction(operation, window_level(level)))
            }
            Self::Act(act) => delivered_levels()
                .act_entries(act)
                .iter()
                .find(|entry| entry.label == text)
                .map(|entry| Value::Act(entry.level)),
        }
    }
}

impl fmt::Display for Name {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::WindowSize => formatter.write_str(bare(WINDOW_SIZE)),
            Self::Tools => formatter.write_str(bare(TOOLS)),
            Self::PageLayout => formatter.write_str(bare(PAGE_LAYOUT)),
            Self::Save => formatter.write_str(bare(SAVE)),
            Self::EarlierText => formatter.write_str(bare(EARLIER_TEXT)),
            Self::RememberFiles => formatter.write_str(bare(REMEMBER_FILES)),
            Self::Restriction(operation) => {
                write!(formatter, "{RESTRICTION}{}", operation.word())
            }
            Self::Act(act) => formatter.write_str(bare(word_of(*act))),
        }
    }
}

impl Value {
    /// What a level picked in the restrictions menu keeps, or `None` for one picked for the
    /// document in front alone, which this file says nothing about.
    #[must_use]
    pub fn of_a_choice(chose: crate::Chose) -> Option<Self> {
        (chose.scope == crate::Scope::Window)
            .then_some(chose.level)
            .flatten()
            .map(|level| Self::Restriction(chose.operation, level))
    }

    /// The setting it is a value of.
    #[must_use]
    pub const fn name(self) -> Name {
        match self {
            Self::WindowSize(..) => Name::WindowSize,
            Self::Tools(_) => Name::Tools,
            Self::PageLayout(_) => Name::PageLayout,
            Self::Save(_) => Name::Save,
            Self::EarlierText(_) => Name::EarlierText,
            Self::RememberFiles(_) => Name::RememberFiles,
            Self::Restriction(operation, _) => Name::Restriction(operation),
            Self::Act(level) => Name::Act(level.act()),
        }
    }

    /// Puts it into `look`, where it is a value of that and no level.
    const fn put_look(self, look: &mut Look) {
        match self {
            Self::WindowSize(width, height) => look.window_size = Some((width, height)),
            Self::Tools(form) => look.tools = Some(form),
            Self::PageLayout(layout) => look.layout = Some(layout),
            Self::Save(to) => look.save = to,
            Self::EarlierText(on) => look.earlier_text_known = !on,
            Self::RememberFiles(remember) => look.remember = remember,
            Self::Restriction(..) | Self::Act(_) => {}
        }
    }

    /// Puts it into what a window starts with.
    pub(crate) fn put(self, settings: &mut crate::Settings, look: &mut Look) {
        match self {
            Self::WindowSize(..)
            | Self::Tools(_)
            | Self::PageLayout(_)
            | Self::Save(_)
            | Self::EarlierText(_)
            | Self::RememberFiles(_) => self.put_look(look),
            Self::Restriction(operation, level) => {
                settings.restrictions = settings.restrictions.with(operation, level);
            }
            Self::Act(level) => match level {
                ActLevel::Submissions(level) => settings.submissions = level,
                ActLevel::EmbeddedDocuments(level) => settings.embedded_documents = level,
                ActLevel::Scripts(level) => settings.scripts = level,
                ActLevel::LaunchedDocuments(level) => settings.launched_documents = level,
                ActLevel::MediaFiles(level) => settings.media_files = level,
                ActLevel::ImportedData(level) => settings.import_data = level,
                ActLevel::FullScreen(level) => settings.full_screen = level,
                ActLevel::PrintLosses(level) => settings.print_losses = level,
                ActLevel::Links(level) => settings.links = level,
                ActLevel::RemoteDocuments(level) => settings.remote_documents = level,
            },
        }
    }
}

impl fmt::Display for Value {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::WindowSize(width, height) => write!(formatter, "{width}x{height}"),
            Self::Tools(form) => formatter.write_str(form_word(*form)),
            Self::PageLayout(layout) => formatter.write_str(layout_word(*layout)),
            Self::Save(to) => formatter.write_str(save_word(*to)),
            Self::EarlierText(on) => formatter.write_str(switch_word(*on)),
            Self::RememberFiles(remember) => formatter.write_str(remember_word(*remember)),
            Self::Restriction(_, level) => formatter.write_str(level.level().as_str()),
            Self::Act(level) => formatter.write_str(level.as_str()),
        }
    }
}

/// Why a change was not kept. The window has it all the same, until it closes.
#[derive(Debug, thiserror::Error)]
pub enum NotKept {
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

/// Where a window's changes go: the file, or nowhere.
///
/// The default is nowhere, which is what a window that nobody started with [`at_launch`] has — a
/// test's, a program's that holds a window through the C interface — and what [`AS_DELIVERED`]
/// asks for.
#[derive(Debug, Clone, Default)]
pub struct Keeper {
    /// The file.
    path: Option<PathBuf>,
    /// What a line is taken out for rather than written.
    delivered: Delivered,
    /// The size the window had when this program last sized it, in points.
    sized: Option<(u32, u32)>,
    /// What reading the file left to tell the person.
    owed: Vec<String>,
    /// The second file while it is unread.
    rest: Option<Rest>,
    /// Whether the window was started with [`PRIVATE`].
    private: bool,
}

/// The second file, not read yet, and what a person typed at this start that stands before it.
#[derive(Debug, Clone, Default)]
struct Rest {
    /// The settings that were typed.
    typed: Vec<Name>,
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

    /// Keeps `value`, or takes the setting's line out where `value` is what this program was
    /// delivered with: the file holds what the person changed and nothing else.
    ///
    /// # Errors
    ///
    /// [`NotKept`], and the file is as it was.
    pub fn keep(&self, value: Value) -> Result<(), NotKept> {
        let Some(path) = &self.path else {
            return Ok(());
        };
        let name = value.name();
        let line = (value != self.delivered.value(name)).then_some(value);
        if name.waits_for_page_one() {
            file::change(&later(path), name, line)
        } else {
            file::change(path, name, line)
        }
    }

    /// Reads what page one did not need into `look`, the first time it is asked: once page one is up,
    /// and before a save, which may come sooner. Answers what the window says of it.
    #[must_use]
    pub fn the_rest(&mut self, look: &mut Look) -> Vec<String> {
        let Some(rest) = self.rest.take() else {
            return Vec::new();
        };
        let (values, said) = self.rest_of_the_values();
        for value in values {
            if !rest.typed.contains(&value.name()) {
                value.put_look(look);
            }
        }
        said
    }

    /// What the second file says, and what is wrong with it.
    fn rest_of_the_values(&self) -> (Vec<Value>, Vec<String>) {
        let Some(path) = self.path.as_deref().map(later) else {
            return (Vec::new(), Vec::new());
        };
        match file::read(&path) {
            Ok(None) => (Vec::new(), Vec::new()),
            Ok(Some(bytes)) => {
                let (values, troubles) = file::values(&bytes, Name::read_later);
                (values, launch::told(&path, &troubles).into_iter().collect())
            }
            Err(unread) => (
                Vec::new(),
                vec![format!(
                    "your settings about saving and about remembering files were not read, and both are as delivered: {unread}"
                )],
            ),
        }
    }

    /// [`Self::keep`], with the sentence a window says where it was not kept.
    #[must_use]
    pub fn keep_or_say(&self, value: Value) -> Option<String> {
        self.keep(value).err().map(|why| {
            format!(
                "{} is {value} in this window and is forgotten when it closes: {why}",
                value.name()
            )
        })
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
    pub fn closes_at(&self, size: (u32, u32)) -> Option<String> {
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

//! The one small file of settings: what a person changed, kept from one start to the next (ADRs
//! 10754, 10988, 11240).
//!
//! It holds what `CLAUDE.md` principle 2 names: the window's size, the form of the tools, the
//! arrangement of the pages, and the levels a person changed for what a document restricts and for
//! what it may ask this machine to do. (The colours of the page are a line here when a window can
//! show a page in other colours.) What page one does not need lies in a second file of the same form
//! beside it, `settings-more.txt`, which is read once page one is up ([`Keeper::the_rest`], ADRs
//! 11288, 11347). **Nothing about a document is in either**: the only texts are those a person typed into
//! the dialogue of settings ([`crate::settings_dialogue`]): a name, two languages and two folders.
//!
//! An organisation has a file of its own in the same form, where the machine's administrator keeps
//! settings: [`company`].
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
//! annotation-author = "Ada Example"
//! ```
//!
//! A text stands in quotation marks, so that it may hold a `#`; `\"` and `\\` are the two signs that
//! need a stroke before them there.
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

pub mod company;
#[cfg(test)]
mod company_tests;
mod file;
mod keeper;
mod launch;
#[cfg(test)]
mod tests;
pub mod watch;

pub use file::{BOUND, Trouble, Unread, place};
pub use keeper::{Keeper, NotKept};
pub use launch::{AtLaunch, Delivered, at_launch};
pub(crate) use launch::{is_stated, look};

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
/// The word for whether text whose font the document names nowhere is drawn in a substitute, `on` or
/// `off` (ADR 4141).
pub const FONT_SUBSTITUTE: &str = "--font-substitute=";

/// The three words page one needs that are no level, with what each sets.
const LOOKS: [(&str, Name); 3] = [
    (WINDOW_SIZE, Name::WindowSize),
    (TOOLS, Name::Tools),
    (PAGE_LAYOUT, Name::PageLayout),
];

/// The words page one does not need and that carry their value after a `=`.
const RESTS: [(&str, Name); 4] = [
    (SAVE, Name::Save),
    (EARLIER_TEXT, Name::EarlierText),
    (FONT_SUBSTITUTE, Name::FontSubstitute),
    (REMEMBER_FILES, Name::RememberFiles),
];

/// The reader's words that are settings, none of which page one needs ([`crate::ReaderWords`]).
const READERS: [(&str, Name); 7] = [
    (crate::reader::ANNOTATION_AUTHOR, Name::Author),
    (crate::typing::TYPING_LANGUAGE, Name::Typing),
    (crate::policy::TRUST_ANCHORS, Name::Anchors),
    (crate::policy::TRUSTED_LISTS, Name::Lists),
    (
        crate::policy::ACCEPT_UNKNOWN_REVOCATION,
        Name::UnknownRevocation,
    ),
    (crate::policy::INTERFACE_LANGUAGE, Name::Language),
    (crate::policy::DOCUMENT_MEMO, Name::Memory),
];

/// The second file, beside the one at `path` and named after it.
fn later(path: &Path) -> PathBuf {
    let mut name = path.file_stem().unwrap_or_default().to_owned(); // not a repair: a file has a name.
    name.push("-more.txt");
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
    /// Whether text whose font the document names nowhere is drawn in a substitute.
    pub font_substitute: bool,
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
    /// [`FONT_SUBSTITUTE`].
    FontSubstitute,
    /// [`crate::reader::ANNOTATION_AUTHOR`].
    Author,
    /// [`crate::typing::TYPING_LANGUAGE`].
    Typing,
    /// [`crate::policy::TRUST_ANCHORS`].
    Anchors,
    /// [`crate::policy::TRUSTED_LISTS`].
    Lists,
    /// [`crate::policy::ACCEPT_UNKNOWN_REVOCATION`].
    UnknownRevocation,
    /// [`crate::policy::INTERFACE_LANGUAGE`].
    Language,
    /// [`crate::policy::DOCUMENT_MEMO`].
    Memory,
    /// The window's level for one thing a document may restrict.
    Restriction(Operation),
    /// The level of one thing a document may ask this machine to do.
    Act(Act),
}

/// A setting with its value: one line of the file.
#[derive(Debug, Clone, PartialEq, Eq)]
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
    /// Whether text whose font the document names nowhere is drawn in a substitute.
    FontSubstitute(bool),
    /// The name on the comments this person adds, or none.
    Author(Option<String>),
    /// What a save states as the language this person types in, or that it asks the first time.
    Typing(crate::typing::Typing),
    /// The folder of certificates this person believes, or none.
    Anchors(Option<PathBuf>),
    /// The folder of trusted lists, or none.
    Lists(Option<PathBuf>),
    /// Whether a signature is believed whose issuer could not say if its certificate was withdrawn.
    UnknownRevocation(bool),
    /// The language this person reads, or none stated.
    Language(Option<String>),
    /// What each open document may keep of the pictures it decoded, in whole mebibytes.
    Memory(usize),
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

/// Whether `name` is the command-line word `known` without its dashes and its `=`, asked for every
/// setting there is of every line, so without making the bare word (ADR 11348).
fn is(known: &str, name: &str) -> bool {
    known
        .strip_prefix("--")
        .and_then(|known| known.strip_prefix(name))
        .is_some_and(|rest| rest.is_empty() || rest == "=")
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

/// What a file writes for a language that has not been asked about yet.
const ASK: &str = "ask";

/// `text` as a text a setting may hold: one line and nothing that is no sign.
fn line(text: &str) -> Option<&str> {
    let text = text.trim();
    (!text
        .chars()
        .any(|sign| sign.is_control() || matches!(sign, '\u{2028}' | '\u{2029}')))
    .then_some(text)
}

/// `text` between quotation marks, as the file writes a text ([`mod@file`]'s module reads it back).
fn quoted(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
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

/// `text` as something said or not.
fn switch_of(text: &str) -> Option<bool> {
    [true, false]
        .into_iter()
        .find(|on| switch_word(*on) == text)
}

/// `text`, or none where it is empty.
fn stated(text: &str) -> Option<String> {
    (!text.is_empty()).then(|| text.to_owned())
}

/// The setting `of` the folder `text` names, or of none where it is empty. A place that begins nowhere
/// would be another one in each window, so only a whole path is a value.
fn folder(text: &str, of: fn(Option<PathBuf>) -> Value) -> Option<Value> {
    let text = line(text)?;
    let path = (!text.is_empty()).then(|| PathBuf::from(text));
    path.as_deref()
        .is_none_or(Path::is_absolute)
        .then(|| of(path))
}

impl Name {
    /// Every setting, in the order they are printed.
    pub fn all() -> impl Iterator<Item = Self> {
        LOOKS
            .into_iter()
            .chain(RESTS)
            .chain(READERS)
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
        !matches!(
            self,
            Self::WindowSize | Self::Tools | Self::PageLayout | Self::Restriction(_) | Self::Act(_)
        )
    }

    /// Whether its value is a text a person wrote, whose capitals count.
    const fn is_a_text(self) -> bool {
        matches!(
            self,
            Self::Author | Self::Typing | Self::Anchors | Self::Lists | Self::Language
        )
    }

    /// Its value where nothing lets anything through, or `None` where no value is stricter than
    /// another. **Exactly these an organisation can fix** ([`company`]): what a document may ask this
    /// machine to do, and whom to believe. A document's own restrictions are the reader's to switch
    /// off (`CLAUDE.md` principle 3), and the rest is taste.
    #[must_use]
    pub fn strictest(self) -> Option<Value> {
        match self {
            Self::Act(act) => crate::restriction::levels_of(act)
                .first()
                .copied()
                .map(Value::Act),
            Self::Anchors => Some(Value::Anchors(None)),
            Self::Lists => Some(Value::Lists(None)),
            Self::UnknownRevocation => Some(Value::UnknownRevocation(false)),
            _ => None,
        }
    }

    /// The setting of the second file `word` names.
    fn read_later(word: &str) -> Option<Self> {
        RESTS
            .into_iter()
            .chain(READERS)
            .find(|(known, _)| is(known, word))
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
            .find(|(known, _)| is(known, word))
            .map(|(_, name)| name)
    }

    /// The setting `word` names in either file, as an organisation's one file writes both.
    fn read_any(word: &str) -> Option<Self> {
        Self::read(word).or_else(|| Self::read_later(word))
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
            Self::RememberFiles => REMEMBERS.map(remember_word).join(", "),
            Self::EarlierText | Self::FontSubstitute | Self::UnknownRevocation => {
                [true, false].map(switch_word).join(", ")
            }
            Self::Author => "a name in quotation marks".to_owned(),
            Self::Typing => {
                format!("{ASK}, or a language tag such as \"en-GB\", or \"\" for none")
            }
            Self::Language => "a language tag such as \"en-GB\"".to_owned(),
            Self::Anchors | Self::Lists => "a folder in quotation marks".to_owned(),
            Self::Memory => "a whole number of mebibytes".to_owned(),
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
            Self::RememberFiles => REMEMBERS
                .into_iter()
                .find(|remember| remember_word(*remember) == text)
                .map(Value::RememberFiles),
            Self::EarlierText => switch_of(text).map(Value::EarlierText),
            Self::FontSubstitute => switch_of(text).map(Value::FontSubstitute),
            Self::UnknownRevocation => switch_of(text).map(Value::UnknownRevocation),
            Self::Author => line(text).map(|name| Value::Author(stated(name))),
            Self::Typing if text == ASK => Some(Value::Typing(crate::typing::Typing::Unasked)),
            Self::Typing => crate::typing::Typing::word(line(text)?)
                .ok()
                .map(Value::Typing),
            Self::Language => {
                let tag = line(text)?;
                pdf_model::view::LanguageTag::stated(tag)
                    .ok()
                    .map(|_| Value::Language(stated(tag)))
            }
            Self::Anchors => folder(text, Value::Anchors),
            Self::Lists => folder(text, Value::Lists),
            Self::Memory => crate::policy::document_memo(text)
                .ok()
                .map(|bytes| Value::Memory(bytes >> 20)),
            Self::Restriction(operation) => {
                Level::parse(text).map(|level| Value::Restriction(operation, window_level(level)))
            }
            Self::Act(act) => crate::restriction::levels_of(act)
                .into_iter()
                .find(|level| level.as_str() == text)
                .map(Value::Act),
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
            Self::FontSubstitute => formatter.write_str(bare(FONT_SUBSTITUTE)),
            Self::Author
            | Self::Typing
            | Self::Anchors
            | Self::Lists
            | Self::UnknownRevocation
            | Self::Language
            | Self::Memory => READERS
                .into_iter()
                .find(|(_, name)| name == self)
                .map_or(Ok(()), |(word, _)| formatter.write_str(bare(word))),
            Self::Restriction(operation) => {
                write!(formatter, "{RESTRICTION}{}", operation.word())
            }
            Self::Act(act) => formatter.write_str(bare(word_of(*act))),
        }
    }
}

impl Value {
    /// What a level picked for every document keeps, or `None` for one picked for the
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
    pub const fn name(&self) -> Name {
        match self {
            Self::WindowSize(..) => Name::WindowSize,
            Self::Tools(_) => Name::Tools,
            Self::PageLayout(_) => Name::PageLayout,
            Self::Save(_) => Name::Save,
            Self::EarlierText(_) => Name::EarlierText,
            Self::RememberFiles(_) => Name::RememberFiles,
            Self::FontSubstitute(_) => Name::FontSubstitute,
            Self::Author(_) => Name::Author,
            Self::Typing(_) => Name::Typing,
            Self::Anchors(_) => Name::Anchors,
            Self::Lists(_) => Name::Lists,
            Self::UnknownRevocation(_) => Name::UnknownRevocation,
            Self::Language(_) => Name::Language,
            Self::Memory(_) => Name::Memory,
            Self::Restriction(operation, _) => Name::Restriction(*operation),
            Self::Act(level) => Name::Act(level.act()),
        }
    }

    /// What a viewer that is running is told where this is a setting now, in a window whose words are
    /// `reader`'s with it among them ([`Self::put`]), and a sentence for each file of whom to believe
    /// that did not take. Nothing for what the window does itself.
    ///
    /// Reads the folders of whom to believe, where it is about them.
    #[must_use]
    pub fn commands(
        &self,
        reader: &crate::ReaderWords,
    ) -> (Vec<viewer_core::Command>, Vec<String>) {
        use viewer_core::Command;
        let command = match self {
            Self::Anchors(_) | Self::Lists(_) | Self::UnknownRevocation(_) => {
                let (trust, refused) = reader.trusting().policy();
                return (vec![Command::Trust(trust)], refused);
            }
            Self::PageLayout(layout) => Command::LayoutWhereUnstated(*layout),
            Self::FontSubstitute(on) => Command::NullFontSubstitute(*on),
            Self::Author(name) => Command::Author(name.clone()),
            Self::Memory(mebibytes) => Command::MemoBudget(mebibytes << 20),
            Self::Language(tag) => Command::Audience(crate::policy::audience(
                &reader.names,
                &reader.titles,
                &reader.organisations,
                tag.as_deref(),
            )),
            Self::Act(level) => return (crate::told(*level).into_iter().collect(), Vec::new()),
            // The levels of a document's own are the window's to put beside it.
            Self::Restriction(..)
            | Self::WindowSize(..)
            | Self::Tools(_)
            | Self::Save(_)
            | Self::EarlierText(_)
            | Self::RememberFiles(_)
            | Self::Typing(_) => return (Vec::new(), Vec::new()),
        };
        (vec![command], Vec::new())
    }

    /// Puts it into what a window starts with.
    pub fn put(&self, settings: &mut crate::Settings, reader: &mut crate::ReaderWords) {
        let look = &mut reader.look;
        match self {
            Self::WindowSize(width, height) => look.window_size = Some((*width, *height)),
            Self::Tools(form) => look.tools = Some(*form),
            Self::PageLayout(layout) => look.layout = Some(*layout),
            Self::Save(to) => look.save = *to,
            Self::EarlierText(on) => look.earlier_text_known = !on,
            Self::RememberFiles(remember) => look.remember = *remember,
            Self::FontSubstitute(on) => look.font_substitute = *on,
            Self::Author(name) => reader.annotation_author.clone_from(name),
            Self::Typing(typing) => reader.typing_language.clone_from(typing),
            Self::Anchors(folder) => reader.trust_anchors.clone_from(folder),
            Self::Lists(folder) => reader.trusted_lists.clone_from(folder),
            Self::UnknownRevocation(accepted) => reader.accept_unknown_revocation = *accepted,
            Self::Language(tag) => reader.language.clone_from(tag),
            Self::Memory(mebibytes) => reader.document_memo = Some(mebibytes << 20),
            Self::Restriction(operation, level) => {
                settings.restrictions = settings.restrictions.with(*operation, *level);
            }
            Self::Act(level) => match *level {
                ActLevel::Submissions(level) => settings.submissions = level,
                ActLevel::EmbeddedDocuments(level) => settings.embedded_documents = level,
                ActLevel::Scripts(level) => {
                    settings.scripts = level;
                    reader.scripts = level;
                }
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
            Self::RememberFiles(remember) => formatter.write_str(remember_word(*remember)),
            Self::EarlierText(on) | Self::FontSubstitute(on) | Self::UnknownRevocation(on) => {
                formatter.write_str(switch_word(*on))
            }
            Self::Author(text) | Self::Language(text) => {
                formatter.write_str(&quoted(text.as_deref().unwrap_or_default()))
            }
            Self::Typing(crate::typing::Typing::Stated(tag)) => {
                formatter.write_str(&quoted(tag.as_ref().map_or("", |tag| tag.as_str())))
            }
            Self::Typing(_) => formatter.write_str(ASK),
            Self::Anchors(folder) | Self::Lists(folder) => formatter.write_str(&quoted(
                &folder.as_deref().map_or_default(Path::to_string_lossy),
            )),
            Self::Memory(mebibytes) => write!(formatter, "{mebibytes}"),
            Self::Restriction(_, level) => formatter.write_str(level.level().as_str()),
            Self::Act(level) => formatter.write_str(level.as_str()),
        }
    }
}

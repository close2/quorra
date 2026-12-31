//! The dialogue of settings: its pages, its rows, what each row holds and what is said beside it (ADRs
//! 10754, 11346).
//!
//! One table for every window. A window asks for [`pages`], draws them with its toolkit's own controls,
//! and hands back what a person did in a row ([`answered`]); it adds no row and no word. **A row stands
//! here only if changing it changes something**: what the maps of the menus list beyond these waits for
//! what is beneath it, and a page without a row is no page.
//!
//! A value is read from the window's [`Keeper`], which has it from wherever it was last stated, so what
//! the dialogue shows, what `--settings` prints and what the window does are one thing.

use pdf_model::restriction::Operation;
use viewer_core::RestrictionPolicy;

use crate::kept_settings::{Keeper, Name, Value};
use crate::remembered::Remember;
use crate::restriction::{Act, Chose, INHERIT, Restrictions, Scope, in_words};
use crate::saving::SaveTo;
use crate::tools::Form;

/// Which of the two dialogues with this table's rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Which {
    /// The settings: for every document, and kept.
    #[default]
    Settings,
    /// What the document in front may do, until it closes: where a level of its own stands, it is nearer
    /// than the setting (ADR 1145).
    ThisDocument,
}

impl Which {
    /// What the dialogue is called.
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            Self::Settings => "Settings",
            Self::ThisDocument => "What This Document May Do",
        }
    }

    /// The button that gives a page back what it had when nobody had changed it, with its tip.
    #[must_use]
    pub const fn back(self) -> (&'static str, &'static str) {
        match self {
            Self::Settings => (
                "As Delivered",
                "Puts every setting of this page back to what it was at first.",
            ),
            Self::ThisDocument => (
                "All As in Settings",
                "Lets this document do what every other one may.",
            ),
        }
    }

    /// The button that leads from here to the settings, and the page it leads to.
    #[must_use]
    pub const fn leads(self) -> Option<(&'static str, usize)> {
        match self {
            Self::Settings => None,
            Self::ThisDocument => Some(("For Every Document…", MAY_DO)),
        }
    }
}

/// The button beside a [`Holds::Text`] of [`TextKind::Folder`].
pub const CHOOSE: &str = "Choose…";

/// What [`CHOOSE`]'s chooser is called.
pub const CHOOSE_TITLE: &str = "Choose a Folder";

/// The place of *What a Document May Do* among [`pages`].
pub const MAY_DO: usize = 2;

/// One page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    /// Its name.
    pub title: &'static str,
    /// Its rows.
    pub rows: Vec<Row>,
}

/// One setting.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// The setting.
    pub name: Name,
    /// The heading that stands over this row and those after it, with its sentence, where one begins.
    pub under: Option<(&'static str, &'static str)>,
    /// Its name for a person.
    pub title: &'static str,
    /// The sentence under it.
    pub sentence: &'static str,
    /// What it holds.
    pub holds: Holds,
    /// Why it cannot be changed here: the organisation fixed it, or this window cannot do it.
    pub fixed: Option<String>,
}

impl Row {
    /// What the row holds, in words, for a screen reader and for a window that draws its own controls.
    #[must_use]
    pub fn value(&self) -> &str {
        match &self.holds {
            Holds::Choice { words, chosen } => words.get(*chosen).map_or("", String::as_str),
            Holds::Switch(true) => "On",
            Holds::Switch(false) => "Off",
            Holds::Text { text, empty, .. } if text.is_empty() => empty,
            Holds::Text { text, .. } => text,
        }
    }

    /// The row's sentence, and why it cannot be changed where it cannot: what a screen reader says after
    /// its name and its value.
    #[must_use]
    pub fn description(&self) -> String {
        match &self.fixed {
            Some(why) => format!("{why} {}", self.sentence),
            None => self.sentence.to_owned(),
        }
    }
}

/// What a row holds, and so which control it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Holds {
    /// One of some words.
    Choice {
        /// The words, in their order.
        words: Vec<String>,
        /// Which of them stands.
        chosen: usize,
    },
    /// On or off.
    Switch(bool),
    /// A text a person writes.
    Text {
        /// The text.
        text: String,
        /// What may be written.
        kind: TextKind,
        /// What an empty text means.
        empty: &'static str,
    },
}

/// What a text of a row is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextKind {
    /// Words.
    Words,
    /// A whole number.
    Number,
    /// A folder of this machine, which a chooser finds ([`CHOOSE`]).
    Folder,
}

/// What a person did in a row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Given<'a> {
    /// Chose the word at this place.
    Word(usize),
    /// Turned it on or off.
    Switch(bool),
    /// Wrote this and left the row, or pressed Enter in it.
    Text(&'a str),
}

/// The heading over a document's own restrictions.
const FORBIDS: (&str, &str) = (
    "What a document forbids",
    "This is what happens when a document forbids a thing and you ask for it. For one document alone, \
     choose What This Document May Do.",
);

/// The heading over the levels of the document in front.
const OF_THIS_ONE: (&str, &str) = (
    "Until this document is closed",
    "This is what happens when this document forbids a thing and you ask for it.",
);

/// The heading over what a document asks of the machine.
const ASKS: (&str, &str) = (
    "What a document asks of this machine",
    "Refuse never does it. Ask puts a question each time. Warn does it and says so.",
);

/// The pages, as `keeper`'s window has them now. `cannot` says why this window cannot change a
/// setting, where it cannot.
#[must_use]
pub fn pages(keeper: &Keeper, cannot: impl Fn(Name) -> Option<&'static str>) -> Vec<Page> {
    let row = |name: Name| {
        let (title, sentence) = words(name);
        Row {
            name,
            under: match name {
                Name::Restriction(first) if first == RestrictionPolicy::OPERATIONS[0] => {
                    Some(FORBIDS)
                }
                Name::Act(first) if first == Act::ALL[0] => Some(ASKS),
                _ => None,
            },
            title,
            sentence,
            holds: holds(keeper, name),
            fixed: keeper
                .fixed(name)
                .map(crate::kept_settings::company::Fixed::sentence)
                .or_else(|| cannot(name).map(str::to_owned)),
        }
    };
    let page = |title, names: Vec<Name>| Page {
        title,
        rows: names.into_iter().map(row).collect(),
    };
    let mut view = vec![Name::PageLayout, Name::FontSubstitute];
    if keeper.has_tools() {
        view.insert(1, Name::Tools);
    }
    let may_do = RestrictionPolicy::OPERATIONS
        .into_iter()
        .map(Name::Restriction)
        .chain(Act::ALL.into_iter().map(Name::Act))
        .collect();
    vec![
        page("Opening and View", view),
        page("Comments and Forms", vec![Name::Author, Name::Typing]),
        page("What a Document May Do", may_do),
        page(
            "Signatures",
            vec![Name::Anchors, Name::Lists, Name::UnknownRevocation],
        ),
        page(
            "Saving, Language, Memory",
            vec![
                Name::Save,
                Name::EarlierText,
                Name::RememberFiles,
                Name::Language,
                Name::Memory,
            ],
        ),
    ]
}

/// The one page of [`Which::ThisDocument`], for a document of which `restrictions` are the levels.
#[must_use]
pub fn of_the_document(restrictions: Restrictions) -> Vec<Page> {
    let row = |operation: Operation| {
        let (title, sentence) = restriction(operation);
        let entries = restrictions.entries(Scope::Document, operation);
        let general = in_words(restrictions.window().level(operation));
        let words = std::iter::once(format!("{INHERIT} ({general})"))
            .chain(levels(&entries).map(|entry| entry.label.to_owned()))
            .collect();
        Row {
            name: Name::Restriction(operation),
            under: (operation == RestrictionPolicy::OPERATIONS[0]).then_some(OF_THIS_ONE),
            title,
            sentence,
            holds: Holds::Choice {
                words,
                chosen: levels(&entries)
                    .position(|entry| entry.chosen)
                    .map_or(0, |at| at.saturating_add(1)),
            },
            fixed: None,
        }
    };
    vec![Page {
        title: Which::ThisDocument.title(),
        rows: RestrictionPolicy::OPERATIONS.into_iter().map(row).collect(),
    }]
}

/// Those of a document's `entries` that are levels, and not the way back to the setting.
fn levels(entries: &[crate::Entry]) -> impl Iterator<Item = &crate::Entry> {
    entries.iter().filter(|entry| entry.chose.level.is_some())
}

/// What a person did in a row of [`of_the_document`], as the level the document in front has from now
/// on; `None` for a row or a word that is none of them.
#[must_use]
pub fn chosen_for_the_document(
    restrictions: Restrictions,
    name: Name,
    given: Given<'_>,
) -> Option<Chose> {
    let (Name::Restriction(operation), Given::Word(at)) = (name, given) else {
        return None;
    };
    let entries = restrictions.entries(Scope::Document, operation);
    match at.checked_sub(1) {
        None => Some(Chose {
            scope: Scope::Document,
            operation,
            level: None,
        }),
        Some(at) => levels(&entries).nth(at).map(|entry| entry.chose),
    }
}

/// What `name`'s row holds in `keeper`'s window.
fn holds(keeper: &Keeper, name: Name) -> Holds {
    let value = keeper.value(name);
    let folder = |folder: &Option<std::path::PathBuf>, empty| Holds::Text {
        text: folder
            .as_deref()
            .map_or_default(|folder| folder.to_string_lossy().into_owned()),
        kind: TextKind::Folder,
        empty,
    };
    let written = |text: Option<&str>, kind, empty| Holds::Text {
        text: text.unwrap_or_default().to_owned(),
        kind,
        empty,
    };
    match &value {
        Value::FontSubstitute(on) | Value::EarlierText(on) | Value::UnknownRevocation(on) => {
            Holds::Switch(*on)
        }
        Value::Author(name) => written(name.as_deref(), TextKind::Words, "No name"),
        Value::Language(tag) => written(tag.as_deref(), TextKind::Words, "None chosen"),
        Value::Typing(crate::typing::Typing::Stated(tag)) => written(
            tag.as_ref().map(pdf_model::view::LanguageTag::as_str),
            TextKind::Words,
            "None said",
        ),
        Value::Typing(_) => written(None, TextKind::Words, "Asked when it is first needed"),
        Value::Memory(mebibytes) => written(Some(&mebibytes.to_string()), TextKind::Number, "None"),
        Value::Anchors(place) => folder(place, "Nobody is believed yet"),
        Value::Lists(place) => folder(place, "No lists"),
        Value::WindowSize(..) => written(Some(&value.to_string()), TextKind::Words, ""),
        Value::Tools(_)
        | Value::PageLayout(_)
        | Value::Save(_)
        | Value::RememberFiles(_)
        | Value::Restriction(..)
        | Value::Act(_) => {
            let choices = choices(name);
            Holds::Choice {
                chosen: choices
                    .iter()
                    .position(|(_, choice)| *choice == value)
                    .unwrap_or_default(), // not a repair: `choices` has every value there is.
                words: choices.into_iter().map(|(word, _)| word).collect(),
            }
        }
    }
}

/// The words of a setting one of some words is chosen for, with the value each is.
fn choices(name: Name) -> Vec<(String, Value)> {
    let of = |word: &'static str, value| (word.to_owned(), value);
    match name {
        Name::Tools => vec![
            of("Large with Words", Value::Tools(Form::Large)),
            of("Small in One Row", Value::Tools(Form::Small)),
        ],
        Name::Save => vec![
            of("Ask the First Time", Value::Save(SaveTo::Ask)),
            of("Into the File You Opened", Value::Save(SaveTo::IntoTheFile)),
            of("Into Another File Beside It", Value::Save(SaveTo::Beside)),
        ],
        Name::RememberFiles => vec![
            of("Ask the First Time", Value::RememberFiles(Remember::Ask)),
            of("On", Value::RememberFiles(Remember::On)),
            of("Off", Value::RememberFiles(Remember::Off)),
        ],
        Name::PageLayout => name
            .takes()
            .split(", ")
            .filter_map(|word| match name.value(word)? {
                Value::PageLayout(layout) => {
                    Some(of(crate::layout_name(layout), Value::PageLayout(layout)))
                }
                _ => None,
            })
            .collect(),
        Name::Restriction(_) | Name::Act(_) => name
            .takes()
            .split(", ")
            .filter_map(|word| {
                let value = name.value(word)?;
                let reads = match &value {
                    Value::Restriction(_, level) => in_words(*level).to_owned(),
                    _ => capital(word),
                };
                Some((reads, value))
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// `word` with a capital.
pub(crate) fn capital(word: &str) -> String {
    let mut signs = word.chars();
    signs
        .next()
        .map_or_default(|first| first.to_uppercase().chain(signs).collect())
}

/// What a person did in `name`'s row, as a value of it.
///
/// # Errors
///
/// The sentence that stands beside the row: what was written is no value of it. Nothing changes.
pub fn answered(name: Name, given: Given<'_>) -> Result<Value, String> {
    let value = match given {
        Given::Word(at) => choices(name).into_iter().nth(at).map(|(_, value)| value),
        Given::Switch(on) => match name {
            Name::FontSubstitute => Some(Value::FontSubstitute(on)),
            Name::EarlierText => Some(Value::EarlierText(on)),
            Name::UnknownRevocation => Some(Value::UnknownRevocation(on)),
            _ => None,
        },
        Given::Text(text) => name.value(text.trim()),
    };
    match value {
        Some(Value::Anchors(Some(folder)) | Value::Lists(Some(folder))) if !folder.is_dir() => {
            Err(format!(
                "There is no folder {}.",
                crate::policy::named_in_a_question(&folder.to_string_lossy())
            ))
        }
        Some(value) => Ok(value),
        None => Err(match name {
            Name::Memory => "Write a whole number, or 0 for none.",
            Name::Typing | Name::Language => {
                "Write the short sign of a language, such as en-GB or de, or nothing."
            }
            Name::Anchors | Name::Lists => {
                "Write the whole place of a folder, beginning at the top, or nothing."
            }
            Name::Author => "Write the name on one line.",
            _ => "This setting has no such value.",
        }
        .to_owned()),
    }
}

/// The name of `name`'s row.
pub(crate) const fn called(name: Name) -> &'static str {
    words(name).0
}

/// The name and the sentence of `name`'s row.
const fn words(name: Name) -> (&'static str, &'static str) {
    match name {
        Name::WindowSize => (
            "Size of the window",
            "The window opens as large as you left it.",
        ),
        Name::Tools => (
            "Tools",
            "Large pictures with their words, or small pictures in one row that leave the page more room.",
        ),
        Name::PageLayout => (
            "How pages are laid out",
            "For documents that ask for none. One that asks for its own opens in that.",
        ),
        Name::FontSubstitute => (
            "Show words that have no typeface",
            "Some damaged files name no typeface for their words. This shows them in another one; \
             otherwise they are left out.",
        ),
        Name::Author => (
            "Name on your comments",
            "Stands over every comment you add and is saved in the file. Leave it empty for no name.",
        ),
        Name::Typing => (
            "Language you type in",
            "Saved with what you type, so that it is read aloud rightly. A short sign, such as en-GB or \
             de.",
        ),
        Name::Save => (
            "Where Save writes",
            "Into the file you opened, behind all that was in it, or into another one next to it.",
        ),
        Name::EarlierText => (
            "Say that earlier text is still in the file",
            "After a save. Do Not Say This Again turns it off; here it is turned on again.",
        ),
        Name::RememberFiles => (
            "Remember the files you open",
            "Where each lies and the page you stopped at, on this computer only. Forget All Files, in \
             the File menu, takes away what is remembered.",
        ),
        Name::Anchors => (
            "Certificates you trust",
            "A folder with the certificates of those whose signatures you believe, and of those who \
             vouch for others.",
        ),
        Name::Lists => (
            "Trusted lists",
            "A folder with the lists in which states name the services they vouch for.",
        ),
        Name::UnknownRevocation => (
            "Believe a signature whose issuer does not answer",
            "Otherwise it stays open until its issuer has said that the certificate was not withdrawn. \
             Whether issuers may be asked on the internet is under What a Document May Do, Sending and \
             fetching.",
        ),
        Name::Language => (
            "Language you read",
            "A document that says the same in several languages shows the part in yours. A short sign, \
             such as en-GB or de.",
        ),
        Name::Memory => (
            "Memory for pictures",
            "How many MiB each open document may keep of the pictures it has already read. More makes \
             going back faster.",
        ),
        Name::Restriction(operation) => restriction(operation),
        Name::Act(act) => (asked_of_the_machine(act), act.note()),
    }
}

/// The name and the sentence of the row for what a document forbids.
const fn restriction(operation: Operation) -> (&'static str, &'static str) {
    match operation {
        Operation::FillInForm => (
            "Filling in its form",
            "Writing into the fields of a form, and signing.",
        ),
        Operation::Annotate => (
            "Adding comments",
            "Comments, highlights and drawings, and changing them.",
        ),
        Operation::Print => ("Printing", "Sending its pages to a printer."),
        Operation::PrintFaithfully => (
            "Printing at full quality",
            "On paper, or into a new file, as sharp as the document is.",
        ),
        Operation::Extract => (
            "Copying from it",
            "Words, pictures and the files it carries.",
        ),
        Operation::Modify => (
            "Changing it",
            "Anything beyond comments, forms and the order of its pages.",
        ),
        Operation::Assemble => (
            "Taking pages in and out",
            "Putting pages in, taking them out, turning them, and building a file of them.",
        ),
        Operation::Process => (
            "Going on although something is missing",
            "A document may say that it must not be shown by a program that lacks something it needs.",
        ),
        Operation::HandOverMedia => (
            "Playing its sound and film",
            "A document may say that its clips must not leave it, not even to a player.",
        ),
        Operation::Save => (
            "Saving it",
            "A document may say that nothing is to be saved.",
        ),
        Operation::OverridePreference => (
            "Printing otherwise than it says",
            "A document may fix how it is printed, such as its size on the paper.",
        ),
        Operation::ChangeReadOnly => (
            "Changing what is marked as fixed",
            "Comments and fields its author has marked as not to be changed.",
        ),
        Operation::SwitchLockedLayer => (
            "Showing or hiding locked layers",
            "Layers its author has locked as they are.",
        ),
        Operation::BreakCertification => (
            "Changing what a certificate protects",
            "A change that whoever certified it does not allow, and that ends their signature.",
        ),
    }
}

/// The name of the row for whether anything is sent to a server.
pub(crate) const SENDING_AND_FETCHING: &str = "Sending and fetching";

/// The name of the row for what a document asks of the machine.
const fn asked_of_the_machine(act: Act) -> &'static str {
    match act {
        Act::Submitting => SENDING_AND_FETCHING,
        Act::OpeningEmbedded => "Opening a file it carries",
        Act::RunningScripts => "Running its scripts",
        Act::LaunchedDocuments => "Opening a file in another program",
        Act::HandingMedia => "Playing sound and film in another program",
        Act::ImportingData => "Reading a file into its form",
        Act::EnteringFullScreen => "Taking the whole screen",
        Act::PrintingWithLosses => "Printing although something is lost",
        Act::OpeningLinks => "Following links to the web",
        Act::OpeningRemote => "Opening another document",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kept_settings::{AtLaunch, Delivered};

    fn keeper(tools: Option<Form>) -> Keeper {
        AtLaunch::of(
            "/nowhere/settings.txt".into(),
            Delivered {
                window_size: (800, 600),
                tools,
            },
        )
        .keeper()
    }

    /// Every setting but the size of the window, which a hand on its edge sets, has one row on one page;
    /// a window without tools has none for them, and no page is empty.
    #[test]
    fn every_setting_has_its_row() {
        for tools in [Some(Form::Large), None] {
            let pages = pages(&keeper(tools), |_| None);
            assert!(pages.iter().all(|page| !page.rows.is_empty()));
            let rows: Vec<Name> = pages
                .iter()
                .flat_map(|page| page.rows.iter().map(|row| row.name))
                .collect();
            for name in Name::all() {
                let stands = rows.iter().filter(|row| **row == name).count();
                let expected = name != Name::WindowSize && (name != Name::Tools || tools.is_some());
                assert_eq!(stands, usize::from(expected), "{name}");
            }
            assert_eq!(pages[MAY_DO].title, "What a Document May Do");
        }
    }

    /// What a row holds is given back as the value it was made of, each of its words is another value,
    /// and each has its own name and a sentence.
    #[test]
    fn a_row_gives_back_what_it_holds() {
        let keeper = keeper(Some(Form::Small));
        let mut titles = Vec::new();
        for row in pages(&keeper, |_| None)
            .into_iter()
            .flat_map(|page| page.rows)
        {
            assert!(row.sentence.ends_with('.') || matches!(row.name, Name::Act(_)));
            assert!(!titles.contains(&row.title), "{}", row.title);
            titles.push(row.title);
            let value = keeper.value(row.name);
            match &row.holds {
                Holds::Choice { words, chosen } => {
                    assert!(words.len() > 1, "{}", row.title);
                    assert_eq!(answered(row.name, Given::Word(*chosen)), Ok(value));
                    let mut values: Vec<_> = (0..words.len())
                        .map(|at| {
                            answered(row.name, Given::Word(at))
                                .expect("a value")
                                .to_string()
                        })
                        .collect();
                    values.sort();
                    values.dedup();
                    assert_eq!(values.len(), words.len());
                }
                Holds::Switch(on) => assert_eq!(answered(row.name, Given::Switch(*on)), Ok(value)),
                Holds::Text { text, .. } if row.name != Name::Typing => {
                    assert_eq!(answered(row.name, Given::Text(text)), Ok(value));
                }
                Holds::Text { .. } => {}
            }
        }
    }

    /// A document's page has its level first where it has one, and the setting's where it has none; each
    /// word is given back as the level it says.
    #[test]
    fn a_document_s_level_is_nearer_than_the_setting() {
        use viewer_core::RestrictionLevel;
        let mut restrictions = Restrictions::new(RestrictionPolicy::uniform(RestrictionLevel::Ask));
        let printing = Name::Restriction(Operation::Print);
        let held = |restrictions| {
            let page = of_the_document(restrictions).remove(0);
            let row = page.rows.into_iter().find(|row| row.name == printing);
            row.expect("a row").value().to_owned()
        };
        assert_eq!(held(restrictions), "As in Settings (Ask Me)");
        let off = chosen_for_the_document(restrictions, printing, Given::Word(1)).expect("a level");
        assert_eq!(off.level, Some(RestrictionLevel::Off));
        let _ = restrictions.chose(off);
        assert_eq!(held(restrictions), "Allow Anyway");
        let back = chosen_for_the_document(restrictions, printing, Given::Word(0)).expect("back");
        let _ = restrictions.chose(back);
        assert_eq!(held(restrictions), "As in Settings (Ask Me)");
    }

    /// What is no value is said in words, and names what may be written.
    #[test]
    fn what_is_no_value_is_said() {
        for (name, written) in [
            (Name::Memory, "lots"),
            (Name::Typing, "English please"),
            (Name::Language, "e"),
            (Name::Anchors, "certificates"),
            (Name::Anchors, "/there/is/no/such/folder"),
            (Name::Author, "Ada\nReader"),
        ] {
            let said = answered(name, Given::Text(written)).expect_err("no value");
            assert!(said.ends_with('.'), "{said}");
        }
    }
}

//! The window's commands, in one table for every window: name, place, keys and what each is for.
//!
//! # Why one table
//!
//! [`crate::keys`] says what a key means; a person who does not know the key cannot find the
//! command, since nothing on the screen names it, and a keyboard whose layout writes another
//! script may not have the key at all (review 2392-Q10). So every command also has a name and a
//! place, and it has them **here**, once: the menus of each window are built from this table, and
//! so are the row of buttons, the ribbon and the search for a command (ADRs 10750, 10751, 11148). A window holds what the table says and adds nothing, which is what makes a command
//! have one name and one place everywhere.
//!
//! # What a row holds
//!
//! [`Entry`] has the columns, and each is asked for by one place a command is shown in:
//!
//! - the [`Heading`], the [`Submenu`] and the line above it make a menu;
//! - the [`Task`], the group and the [`Weight`] say where a ribbon has it and how large, and
//!   [`Entry::row`] whether the plain row of buttons shows it;
//! - the [`Picture`] is what a button shows, by its name in the family of ADR 11128's choice;
//! - [`Entry::also`] holds the words other programs and people use for the same thing, which the
//!   search looks through;
//! - the tip is one sentence saying what will happen, and [`Entry::dimmed`] another, saying why a
//!   command cannot be used now.
//!
//! **Only what does something today is here.** An entry that said "not there yet" would be an
//! advertisement, and a heading with nothing under it a riddle: [`Heading::shown`] leaves out one
//! that has no command yet.
//!
//! # Why most entries are chords and not commands
//!
//! **An entry with a key is the key table's own row, named by its chord**, and choosing it asks
//! [`crate::meaning`] what that chord means, exactly as a press does. So a menu and the keys
//! cannot disagree: a row moved to another key moves its entry's shortcut with it, and a command
//! the table gains without an entry here fails
//! `tests::every_command_the_key_table_states_has_an_entry`, which walks every key under every
//! modifier on every [`System`] and asks that each meaning has an entry (ADR 4140). The entries no
//! key states say so by another [`Does`].
//!
//! # What is not here
//!
//! **A presentation's rows.** Table 29's `FullScreen` shows "no menu bar, window controls, or any
//! other window visible", so no menu is on the screen while one runs. The arrows' presentation
//! meaning and Escape's leaving full screen stay with the keys.
//!
//! **Scrolling by the arrow keys.** A menu that has to be opened again for each finger's breadth is
//! no way to move a page; the wheel, the scroll bar and the page commands are.
//!
//! **The restriction levels themselves**, which are built from a policy rather than from this table
//! ([`crate::Restrictions`]); the entry *What This Document May Do* opens them.

mod beyond;
mod table;

use pdf_model::view::CommentState;
use pdf_model::viewer_preferences::PageLayout;
use viewer_core::{Answer, Command, Edit, Holding, PageWork, Query, RotateView, WhichPages};

use crate::Tab;
use crate::attaching::Files;
use crate::keys::{
    Decided, Hold, Key, Meaning, Mode, Modifiers, System, Waiting, WindowAct, meaning,
};
use crate::native_window::WindowState;
use crate::page_choice::WhichOnes;
use crate::remembered::Wants;
use crate::saving::SaveTo;
use crate::tools::Form;

pub use beyond::NO_DOCUMENT;
pub use table::ENTRIES;

/// A heading of the menus, in the order they are shown.
///
/// Nouns, because a noun says what one works on, and a person who knows neither the program nor
/// its words can guess it; the first four and the last stand where every system's own programs
/// have them (ADR 10750).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Heading {
    /// Opening, saving, printing and closing a document, and what it is.
    File,
    /// Changing, copying and finding.
    Edit,
    /// How the page is shown.
    View,
    /// Moving between pages, places and fields.
    Go,
    /// What a person writes on a page for others to read.
    Comment,
    /// The pages themselves: taking them in, out and round.
    Pages,
    /// Filling a form and building one.
    Form,
    /// Signing, and believing a signature.
    Sign,
    /// Work on the whole of the document.
    Document,
    /// Help, and what the program is made of.
    Help,
}

impl Heading {
    /// Every heading, in their order, whether or not a command stands under it yet.
    pub const ALL: [Self; 10] = [
        Self::File,
        Self::Edit,
        Self::View,
        Self::Go,
        Self::Comment,
        Self::Pages,
        Self::Form,
        Self::Sign,
        Self::Document,
        Self::Help,
    ];

    /// The headings a window shows: those with a command under them.
    pub fn shown() -> impl Iterator<Item = Self> {
        Self::ALL
            .into_iter()
            .filter(|heading| ENTRIES.iter().any(|entry| entry.heading == *heading))
    }

    /// What the menu is called.
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            Self::File => "File",
            Self::Edit => "Edit",
            Self::View => "View",
            Self::Go => "Go",
            Self::Comment => "Comment",
            Self::Pages => "Pages",
            Self::Form => "Form",
            Self::Sign => "Sign",
            Self::Document => "Document",
            Self::Help => "Help",
        }
    }

    /// The letter of the title that opens the menu with Alt, the same in a menu bar and in a
    /// ribbon. *Form* has its M, since *File* has the F everywhere.
    #[must_use]
    pub const fn letter(self) -> char {
        match self {
            Self::File => 'F',
            Self::Edit => 'E',
            Self::View => 'V',
            Self::Go => 'G',
            Self::Comment => 'C',
            Self::Pages => 'P',
            Self::Form => 'm',
            Self::Sign => 'S',
            Self::Document => 'D',
            Self::Help => 'H',
        }
    }

    /// The entries under this heading, in the table's order, each with its place in [`ENTRIES`].
    pub fn entries(self) -> impl Iterator<Item = (usize, &'static Entry)> {
        ENTRIES
            .iter()
            .enumerate()
            .filter(move |(_, entry)| entry.heading == self)
    }
}

/// What a person is busy with, which is a tab of the ribbon and a choice beside the plain row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Task {
    /// The *File* menu, which stands before the tabs and is no task: what one does with a file is
    /// wanted in every one of them.
    File,
    /// Reading: moving about, sizes, finding.
    Read,
    /// Writing on the page for others.
    Comment,
    /// Changing what is there.
    Edit,
    /// The pages themselves.
    Pages,
    /// Filling a form and building one.
    Form,
    /// Signing, and believing a signature.
    Sign,
    /// Work on the whole of the document.
    Document,
}

impl Task {
    /// The seven tasks, in their order: every variant but [`Self::File`].
    pub const ALL: [Self; 7] = [
        Self::Read,
        Self::Comment,
        Self::Edit,
        Self::Pages,
        Self::Form,
        Self::Sign,
        Self::Document,
    ];

    /// What the tab says.
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            Self::File => "File",
            Self::Read => "Read",
            Self::Comment => "Comment",
            Self::Edit => "Edit",
            Self::Pages => "Pages",
            Self::Form => "Form",
            Self::Sign => "Sign",
            Self::Document => "Document",
        }
    }

    /// The letter that opens the tab, or the *File* menu, with Alt. It is the one of the menu of the
    /// same name ([`Heading::letter`]), so that a person who changes the form of the tools learns
    /// nothing new.
    #[must_use]
    pub const fn letter(self) -> char {
        match self {
            Self::File => 'F',
            Self::Read => 'R',
            Self::Comment => 'C',
            Self::Edit => 'E',
            Self::Pages => 'P',
            Self::Form => 'M',
            Self::Sign => 'S',
            Self::Document => 'D',
        }
    }
}

/// How much room a command gets in its group of the ribbon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Weight {
    /// In sight whichever tab is open, beside the tabs: Save, Undo and Redo.
    Always,
    /// A large picture with its words beneath: what most people came for.
    Large,
    /// A small picture with its words beside it.
    Small,
    /// Behind the group's own small arrow: what is seldom wanted.
    Behind,
    /// In a menu alone: everything of [`Task::File`] that is not always in sight.
    Menu,
}

/// What a button shows for a command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Picture {
    /// A picture of Fluent UI System Icons, by the name that family gives it.
    Family(&'static str),
    /// One this project draws itself, because the family has none that means it.
    Own(&'static str),
    /// None: the command stands with its words, which is better than a picture that means
    /// something else.
    Words,
}

/// A chord: a key and what is held with it.
pub type Chord = (Key, Modifiers);

/// The chord each system's menus show for a command.
///
/// Where the key table gives a command two, this is the one a person already knows from that
/// system's other programs: Control with a letter before the letter alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Chords {
    /// On Windows, and in the windows that draw their own controls.
    windows: Option<Chord>,
    /// On GNOME.
    gnome: Option<Chord>,
    /// On KDE.
    kde: Option<Chord>,
}

impl Chords {
    /// The chord `system` shows.
    #[must_use]
    pub const fn on(self, system: System) -> Option<Chord> {
        match system {
            System::Windows | System::Plain => self.windows,
            System::Gnome => self.gnome,
            System::Kde => self.kde,
        }
    }
}

/// A menu inside a menu, which a row of buttons and a ribbon show as one button that opens it.
#[derive(Debug, PartialEq, Eq)]
pub struct Submenu {
    /// What it is called.
    pub label: &'static str,
    /// What is inside, in one sentence.
    pub tip: &'static str,
    /// What its button shows.
    pub picture: Picture,
    /// The words other programs and people use for it.
    pub also: &'static [&'static str],
}

/// What choosing an entry does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Does {
    /// What the key table says the entry's chord means while the window is in `waiting`.
    Chord {
        /// The condition the chord is read under: [`Waiting::Nothing`] except for *Stop Drawing*,
        /// whose Escape means the stop only while the window has warned about a draw. The entry
        /// names that condition rather than meaning whatever Escape means at the moment.
        waiting: Waiting,
    },
    /// One of §7.11.4's file commands, whose dialogue the window puts up ([`Chosen::files`]).
    Files(Files),
    /// Table 29's arrangement of pages, chosen by name.
    Layout(PageLayout),
    /// The view turned, and never the file (ADR 11248).
    RotateView(RotateView),
    /// Something done to the page in front (ADR 11675), or to those chosen (ADR 11705).
    Pages(PageWork),
    /// Some of the pages chosen in their list.
    ChoosePages(WhichOnes),
    /// The list of pages as a grid in the document's place, or the page again.
    AllPages,
    /// The side panel shown, turned to this tab.
    Panel(Tab),
    /// The side panel shown at the list of what was changed, which no key states (ADR 11280).
    WhatIChanged,
    /// The lines above the page that were hidden in this document, shown again (ADR 11528).
    HiddenNotices,
    /// The next comment, or the one before where not `onward`, in the list of comments, which is shown.
    StepComment {
        /// Whether it goes towards the end of the document.
        onward: bool,
    },
    /// Something about the places to be blacked out, which no key states (ADR 11410).
    BlackOut(crate::blackout::Act),
    /// The dialogue of *Save a Clean Copy…*, which no key states (ADR 11330).
    CleanCopy,
    /// The dialogue of *Make Smaller…*, which no key states (ADR 11586).
    MakeSmaller,
    /// The dialogue of *Save a Copy with a Password…*, which no key states (ADR 11375).
    LockedCopy,
    /// The one of *Save a Copy for Certain People…*, which no key states (ADR 11547).
    CopyForPeople,
    /// The one of *Save a Copy without a Password…*, which no key states (ADR 11375).
    UnlockedCopy,
    /// The list of the states the file was saved in, which no key states (ADR 11332).
    EarlierStates,
    /// The strip beside the page that says who signed, off or on; no key states it (ADR 11427).
    SignatureLayer,
    /// The document as it was signed, in its place; the key V does so while it is held (ADR 11509).
    AsSigned,
    /// The card that says whether the document is signed, which no key states (ADR 11428).
    IsThisSigned,
    /// One of the commands about the files that are remembered (ADR 11402).
    Remembered(Wants),
    /// A button of the open note's box ([`crate::noting::Button`]), which no key states: in the box it
    /// is a press on it.
    InTheBox(crate::noting::Button),
    /// §12.5.6.3's state set on the comment whose box is open, which no key states.
    State(CommentState),
    /// §12.5.6.5's link the keyboard is on followed, which no key states.
    FollowLink,
    /// Everything the program has said, with its time ([`crate::message_line::kept`]), which no key
    /// states.
    Notices,
    /// The row of buttons and the bar beneath it shown, or hidden, which no key states (ADR 10757).
    ToolBar,
    /// The tools in this form (ADR 11127), which no key states.
    Tools(Form),
    /// Where *Save* writes, from now on (ADR 11288), which no key states.
    SavesTo(SaveTo),
    /// The body of the ribbon folded away to its line of tabs, or brought back. Its key, Ctrl+F1, is
    /// the ribbon's own and not the key table's, since no other form of the tools has a use for it.
    FoldTools,
    /// A738's reader setting: text under a null `/Font` entry drawn in the substitute, or not. No
    /// key states it: a setting a reader turns on once does not need one (ADR 4141).
    NullFontSubstitute,
}

/// What has to be there before a command can do anything.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Needs {
    /// Nothing beyond a document.
    Nothing,
    /// Words marked on the page.
    MarkedWords,
    /// The box of a comment, open and not written in.
    OpenBox,
    /// A comment held on the page.
    HeldThing,
    /// A second document open.
    AnotherDocument,
    /// A page the window has said takes long to draw.
    LongDraw,
    /// An archive copy being made.
    Conversion,
    /// The tools in the form with words, in sight.
    LargeTools,
    /// Something changed, and not taken back.
    ToUndo,
    /// Something taken back, with nothing new done since.
    ToRedo,
    /// A list of what was changed, with what was taken back in it.
    Changes,
    /// A word marked on the page, or one that was looked for.
    AWord,
    /// Places this person marked to be blacked out.
    Marks,
    /// Places marked to be blacked out, by this person or by whoever made the file.
    AnyMark,
    /// A file that was saved more than once, and still holds what it was before.
    EarlierStates,
    /// A document that opened with a password.
    Password,
    /// A tab closed in this window.
    ClosedTab,
    /// A list of files this window keeps.
    ListOfFiles,
    /// That list, and a person who wants it.
    RememberedFiles,
}

impl Needs {
    /// The sentence a person reads where it is missing.
    #[must_use]
    pub const fn reason(self) -> Option<&'static str> {
        match self {
            Self::Nothing => None,
            Self::MarkedWords => Some(crate::keys::SELECT_FIRST),
            Self::OpenBox => Some(crate::noting::NO_BOX),
            Self::HeldThing => Some("Click a comment on the page first, with Move or Resize."),
            Self::AnotherDocument => Some("Only one document is open."),
            Self::LongDraw => Some("No page is taking long to draw."),
            Self::Conversion => Some("No archive copy is being made."),
            Self::LargeTools => Some("Only the large tools with words can be folded away."),
            Self::ToUndo => Some("There is no change to take back."),
            Self::ToRedo => Some("There is nothing taken back that could be done again."),
            Self::Changes => Some("You have changed nothing in this document."),
            Self::AWord => Some(crate::blackout::NO_WORD),
            Self::Marks => Some(crate::blackout::NO_MARKS),
            Self::AnyMark => Some(crate::blackout::NOTHING_MARKED),
            Self::EarlierStates => Some(crate::earlier_states::ONLY_ONE),
            Self::Password => Some(crate::locked::NO_PASSWORD),
            Self::ClosedTab => Some(crate::remembered::NO_CLOSED_TAB),
            Self::ListOfFiles | Self::RememberedFiles => Some(crate::remembered::NOT_REMEMBERED),
        }
    }

    /// Whether words are marked in the document `viewer` shows.
    pub(crate) fn words_are_marked(viewer: &dyn crate::answering::Answering) -> bool {
        matches!(
            viewer.query(Query::Selection),
            Answer::Selected(selected) if !selected.quads.is_empty()
        )
    }

    /// Whether it is there in `window` now.
    fn met(self, window: &WindowState) -> bool {
        match self {
            Self::Nothing => true,
            Self::MarkedWords => Self::words_are_marked(&window.viewer),
            Self::AWord => crate::blackout::the_word(&window.viewer, &window.needle).is_some(),
            Self::Marks => window.showing.black_out.marks().mine > 0,
            Self::AnyMark => window.showing.black_out.marks().any(),
            Self::OpenBox => window.showing.noting.is_on_a_comment(),
            Self::HeldThing => window.showing.annotating.held().is_some(),
            Self::AnotherDocument => window.documents.len() > 1,
            Self::LongDraw => window.warned.is_some(),
            Self::Conversion => window.converter.is_running(),
            Self::LargeTools => window.tools.form == Form::Large && !window.tools.hidden,
            Self::Changes => window.viewer.past_count(window.documents.focused()) > 0,
            Self::ClosedTab => window.files.can_reopen(),
            Self::ListOfFiles => window.files.has_a_list(),
            Self::RememberedFiles => window.files.writes(window.look.remember),
            Self::Password => window.kept.holds(window.documents.focused()),
            Self::EarlierStates => window.viewer.states_of(window.documents.focused()) > 1,
            Self::ToUndo | Self::ToRedo => {
                let document = window.documents.focused();
                let (undo, redo) = window.viewer.undo_and_redo(document);
                let there = if self == Self::ToUndo { undo } else { redo };
                // A change the viewer has not been given yet is one to take back, or takes away
                // what could be done again; which of them is known once it is carried out.
                there.is_some()
                    || crate::loading::documents_with_an_edit(
                        &window.behind_the_turn,
                        &window.viewer,
                    )
                    .contains(&document)
            }
        }
    }
}

/// What *Show Hidden Notices* says where there is none.
pub const NOTHING_HIDDEN: &str = "No notice of this document is hidden.";

/// One command: a row of the table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entry {
    /// The heading it is under.
    pub heading: Heading,
    /// The menu inside that heading's it stands in, if it stands in one.
    pub within: Option<&'static Submenu>,
    /// Whether a line is drawn above it: it begins another kind of thing. On the first entry of a
    /// [`Submenu`] the line is above the submenu itself, which stands where that entry does.
    pub line: bool,
    /// Its name. A verb with its object, and "…" where something is still asked (ADR 10753).
    pub label: &'static str,
    /// What will happen, in one sentence.
    pub tip: &'static str,
    /// What choosing it does.
    pub does: Does,
    /// The chords the systems' menus show.
    pub chords: Chords,
    /// The task it belongs to.
    pub task: Task,
    /// The group it stands in there; for an entry of a [`Submenu`], the group the submenu does.
    pub group: &'static str,
    /// How much room it gets there; for an entry of a [`Submenu`], how much the submenu does.
    pub weight: Weight,
    /// Its place in the plain row of buttons, counted from the left, or nothing where it has none.
    pub row: Option<u8>,
    /// What its button shows.
    pub picture: Picture,
    /// The words other programs and people use for it, in lower case.
    pub also: &'static [&'static str],
    /// What has to be there first.
    pub needs: Needs,
}

impl Entry {
    /// The chord a menu of `system` shows beside the label, or nothing for an entry no key states.
    #[must_use]
    pub const fn chord(&self, system: System) -> Option<Chord> {
        self.chords.on(system)
    }

    /// What the entry's chord means on `system`, for an entry that is one.
    #[must_use]
    pub fn means(&self, system: System) -> Option<Meaning> {
        let Does::Chord { waiting } = self.does else {
            return None;
        };
        let (key, held) = self.chord(system)?;
        meaning(system, key, held, Mode::Reading, waiting)
    }

    /// What the entry asks of the window itself on `system`, where it is a chord that does.
    #[must_use]
    pub fn acts(&self, system: System) -> Option<WindowAct> {
        match self.means(system)? {
            Meaning::Window(act) => Some(act),
            Meaning::Send(_) => None,
        }
    }

    /// Whether the entry is one that is on or off, which a menu shows with a tick.
    #[must_use]
    pub fn is_switch(&self, system: System) -> bool {
        match self.does {
            Does::Layout(_)
            | Does::ToolBar
            | Does::Tools(_)
            | Does::SavesTo(_)
            | Does::FoldTools
            | Does::BlackOut(crate::blackout::Act::Fill(_))
            | Does::SignatureLayer
            | Does::AsSigned
            | Does::Remembered(Wants::Remember)
            | Does::NullFontSubstitute => true,
            Does::Files(_)
            | Does::BlackOut(_)
            | Does::RotateView(_)
            | Does::Pages(_)
            | Does::ChoosePages(_)
            | Does::AllPages
            | Does::Panel(_)
            | Does::WhatIChanged
            | Does::StepComment { .. }
            | Does::HiddenNotices
            | Does::CleanCopy
            | Does::MakeSmaller
            | Does::LockedCopy
            | Does::CopyForPeople
            | Does::UnlockedCopy
            | Does::EarlierStates
            | Does::IsThisSigned
            | Does::Remembered(_)
            | Does::InTheBox(_)
            | Does::State(_)
            | Does::FollowLink
            | Does::Notices => false,
            Does::Chord { .. } => matches!(
                self.means(system),
                Some(Meaning::Window(
                    WindowAct::Separations
                        | WindowAct::Guidelines
                        | WindowAct::Measure
                        | WindowAct::Arrange
                ))
            ),
        }
    }

    /// Whether a menu shows the entry ticked now: `Some` for a switch ([`Self::is_switch`]).
    #[must_use]
    pub fn checked(&self, system: System, window: &WindowState) -> Option<bool> {
        match self.does {
            Does::Layout(layout) => Some(window.showing.layout == layout),
            Does::ToolBar => Some(!window.tools.hidden),
            Does::Tools(form) => Some(window.tools.form == form),
            Does::SavesTo(to) => Some(window.look.save == to),
            Does::Remembered(Wants::Remember) => Some(window.files.writes(window.look.remember)),
            Does::FoldTools => Some(window.tools.body != crate::tools::Body::Open),
            Does::SignatureLayer => Some(window.strip.is_on()),
            Does::AsSigned => Some(window.viewer.looks_as_signed()),
            Does::NullFontSubstitute => Some(window.null_font_substitute),
            Does::BlackOut(crate::blackout::Act::Fill(fill)) => {
                Some(window.showing.annotating.fill() == fill)
            }
            Does::Files(_)
            | Does::BlackOut(_)
            | Does::RotateView(_)
            | Does::Pages(_)
            | Does::ChoosePages(_)
            | Does::AllPages
            | Does::Panel(_)
            | Does::WhatIChanged
            | Does::StepComment { .. }
            | Does::HiddenNotices
            | Does::CleanCopy
            | Does::MakeSmaller
            | Does::LockedCopy
            | Does::CopyForPeople
            | Does::UnlockedCopy
            | Does::EarlierStates
            | Does::IsThisSigned
            | Does::Remembered(_)
            | Does::InTheBox(_)
            | Does::State(_)
            | Does::FollowLink
            | Does::Notices => None,
            Does::Chord { .. } => match self.means(system)? {
                Meaning::Window(WindowAct::Separations) => Some(window.separations),
                Meaning::Window(WindowAct::Guidelines) => Some(window.guidelines),
                Meaning::Window(WindowAct::Measure) => Some(window.showing.measuring.is_on()),
                Meaning::Window(WindowAct::Arrange) => {
                    Some(window.showing.annotating.is_arranging())
                }
                _ => None,
            },
        }
    }

    /// Why the entry can do nothing in `window` now, or nothing where it can.
    ///
    /// A menu shows such an entry dimmed with this sentence as its tip, and one that cannot — a
    /// GTK menu has no tips — leaves it as it is, and choosing it says the sentence ([`chosen`]).
    #[must_use]
    pub fn dimmed(&self, window: &WindowState) -> Option<&'static str> {
        self.missing(self.needs.met(window))
    }

    /// [`Self::dimmed`] for a window that keeps no [`WindowState`] and has answered itself whether
    /// what the entry needs is there.
    #[must_use]
    pub const fn missing(&self, met: bool) -> Option<&'static str> {
        if met { None } else { self.needs.reason() }
    }

    /// Whether the entry is about the program rather than about a document, which is what GNOME's
    /// second menu holds. *Find a Command…* is about neither and has a place of its own.
    #[must_use]
    pub fn is_of_the_program(&self) -> bool {
        match self.acts(System::Gnome) {
            Some(WindowAct::Preferences) => true,
            Some(WindowAct::FindCommand) => false,
            _ => matches!(self.heading, Heading::Help),
        }
    }
}

/// The entries the plain row of buttons shows, from left to right.
#[must_use]
pub fn plain_row() -> Vec<&'static Entry> {
    let mut row: Vec<_> = ENTRIES.iter().filter(|entry| entry.row.is_some()).collect();
    row.sort_by_key(|entry| entry.row);
    row
}

/// What choosing an entry decided, and the sentence a toggle says about itself.
#[derive(Debug)]
pub struct Chosen {
    /// What the window does: the same answer a key press gets from [`crate::decide`].
    pub decided: Decided,
    /// The sentence the window says, for an entry whose state changed and no message reports.
    pub said: Option<String>,
    /// The file dialogue the window puts up, for a [`Does::Files`] entry.
    pub files: Option<Files>,
    /// Whether the window puts up the list of what was said, for [`Does::Notices`].
    pub notices: bool,
}

impl From<Decided> for Chosen {
    fn from(decided: Decided) -> Self {
        Self {
            decided,
            said: None,
            files: None,
            notices: false,
        }
    }
}

/// The window, on `system`, chose `entry` from its menus.
///
/// A command whose need is not met is answered with the reason rather than with silence. A
/// chord's entry is the chord's meaning in this window's mode, with the one check
/// [`crate::decide`] makes before sending a markup. A §12.5.1 push-button with the keyboard does
/// not take it, as it takes Space and Enter from a press: a menu entry is addressed to the window,
/// not to the focused field. A switch is moved here, in `window`, which is the record of what was
/// last sent (ADR 4141).
pub fn chosen(system: System, window: &mut WindowState, entry: &Entry) -> Chosen {
    if let Some(reason) = entry.dimmed(window) {
        return Decided::Say(reason.to_owned()).into();
    }
    let front = window.documents.focused();
    window.pump.the_person_acted(front);
    // What the open tab was brought over the page for is done.
    crate::ribbon::put_away(window);
    let mode = Mode::of(&window.presenting);
    match entry.does {
        Does::Files(files) => Chosen {
            files: Some(files),
            ..Decided::Nothing.into()
        },
        Does::Notices => Chosen {
            notices: true,
            ..Decided::Nothing.into()
        },
        Does::HiddenNotices => {
            let document = window.documents.focused();
            Chosen {
                said: (!window.messages.bring_back(document)).then(|| NOTHING_HIDDEN.to_owned()),
                ..Decided::Nothing.into()
            }
        }
        Does::StepComment { onward } => {
            window.showing.comments.step(onward);
            decided(system, &window.viewer, mode, entry).into()
        }
        Does::Chord { .. }
        | Does::Layout(_)
        | Does::RotateView(_)
        | Does::Pages(_)
        | Does::ChoosePages(_)
        | Does::AllPages
        | Does::Panel(_)
        | Does::WhatIChanged
        | Does::BlackOut(_)
        | Does::CleanCopy
        | Does::MakeSmaller
        | Does::LockedCopy
        | Does::CopyForPeople
        | Does::UnlockedCopy
        | Does::EarlierStates
        | Does::SignatureLayer
        | Does::AsSigned
        | Does::IsThisSigned
        | Does::Remembered(_)
        | Does::InTheBox(_)
        | Does::State(_)
        | Does::FollowLink => decided(system, &window.viewer, mode, entry).into(),
        Does::ToolBar => Chosen {
            said: crate::tools::show_or_hide(&mut window.tools).map(str::to_owned),
            ..Decided::Nothing.into()
        },
        Does::Tools(form) => {
            crate::ribbon::change_form(&mut window.tools, form);
            Chosen {
                said: window
                    .keeper
                    .keep_or_say(crate::kept_settings::Value::Tools(form)),
                ..Decided::Nothing.into()
            }
        }
        Does::SavesTo(to) => {
            window.look.save = to;
            Chosen {
                said: window
                    .keeper
                    .keep_or_say(crate::kept_settings::Value::Save(to)),
                ..Decided::Nothing.into()
            }
        }
        Does::FoldTools => {
            crate::ribbon::fold(&mut window.tools);
            Decided::Nothing.into()
        }
        Does::NullFontSubstitute => {
            let on = !window.null_font_substitute;
            window.null_font_substitute = on;
            let kept = crate::kept_settings::Value::FontSubstitute(on);
            Chosen {
                said: window
                    .keeper
                    .keep_or_say(kept)
                    .or_else(|| Some(null_font_note(on))),
                ..Decided::Send(Command::NullFontSubstitute(window.null_font_substitute)).into()
            }
        }
    }
}

/// The sentence where the keyboard is on no link.
const NO_LINK: &str = "Press Tab until a link has the frame around it.";

/// The link §12.5.1's focus is on, followed.
fn follow_the_link(viewer: &dyn crate::answering::Answering) -> Decided {
    let link = match viewer.query(Query::Focus) {
        Answer::Focus { object, .. } => viewer.link(Holding::Object(object)),
        _ => None,
    };
    link.map_or_else(
        || Decided::Say(NO_LINK.to_owned()),
        |link| Decided::Send(Command::Activate(link)),
    )
}

/// What choosing `entry` means in a window in `mode` showing `viewer`: the half of [`chosen`] that
/// changes nothing, for a window that keeps no [`WindowState`]. Nothing for the
/// table's switches that are a window's own state, and of [`Does::StepComment`] only that the list is
/// shown: [`Does::ToolBar`], [`Does::Tools`],
/// [`Does::SavesTo`], [`Does::FoldTools`] and [`Does::NullFontSubstitute`].
pub fn decided(
    system: System,
    viewer: &dyn crate::answering::Answering,
    mode: Mode,
    entry: &Entry,
) -> Decided {
    match entry.does {
        Does::Chord { waiting } => {
            let meant = entry
                .chord(system)
                .and_then(|(key, held)| meaning(system, key, held, mode, waiting));
            match meant {
                None => Decided::Nothing,
                Some(Meaning::Window(act)) => Decided::Window(act),
                Some(Meaning::Send(markup @ Command::Edit(Edit::Markup { .. }))) => {
                    crate::answering::mark_up(viewer, markup)
                }
                Some(Meaning::Send(command)) => Decided::Send(command),
            }
        }
        Does::Files(files) => Decided::Window(WindowAct::Files(files)),
        Does::Layout(layout) => Decided::Window(WindowAct::Layout(layout)),
        Does::RotateView(asked) => Decided::Send(Command::RotateView(asked)),
        Does::Pages(work) => Decided::Send(Command::Edit(Edit::Pages {
            which: WhichPages::InFront,
            work,
        })),
        Does::ChoosePages(which) => Decided::Window(WindowAct::ChoosePages(which)),
        Does::AllPages => Decided::Window(WindowAct::AllPages),
        Does::Panel(tab) => Decided::Window(WindowAct::ShowPanel(tab)),
        Does::StepComment { .. } => Decided::Window(WindowAct::ShowPanel(Tab::Comments)),
        Does::WhatIChanged => Decided::Window(WindowAct::ShowChanges),
        Does::BlackOut(act) => Decided::Window(WindowAct::BlackOut(act)),
        Does::CleanCopy => Decided::Window(WindowAct::CleanCopy),
        Does::MakeSmaller => Decided::Window(WindowAct::MakeSmaller),
        Does::LockedCopy => Decided::Window(WindowAct::LockedCopy),
        Does::CopyForPeople => Decided::Window(WindowAct::CopyForPeople),
        Does::UnlockedCopy => Decided::Window(WindowAct::UnlockedCopy),
        Does::EarlierStates => Decided::Window(WindowAct::EarlierStates),
        Does::SignatureLayer => Decided::Window(WindowAct::SignatureLayer),
        Does::AsSigned => Decided::Window(WindowAct::AsSigned(Hold::Turned)),
        Does::IsThisSigned => Decided::Window(WindowAct::IsThisSigned),
        Does::Remembered(wants) => Decided::Window(WindowAct::Remembered(wants)),
        Does::InTheBox(button) => Decided::Window(WindowAct::InTheBox(button)),
        Does::State(state) => Decided::Window(WindowAct::Decide(state)),
        Does::FollowLink => follow_the_link(viewer),
        Does::Notices => Decided::Say(NO_LIST_HERE.to_owned()),
        Does::ToolBar
        | Does::Tools(_)
        | Does::SavesTo(_)
        | Does::FoldTools
        | Does::HiddenNotices
        | Does::NullFontSubstitute => Decided::Nothing,
    }
}

/// The sentence of a window that has no list of what was said yet.
pub const NO_LIST_HERE: &str =
    "This window has no list of its notices yet. They are on the terminal.";

/// What the window says when the reader turns A738's setting on or off.
#[must_use]
pub fn null_font_note(substitute: bool) -> String {
    if substitute {
        "Words whose font the file does not name are shown in another font (ISO 32000-2 §9.3.1)"
            .to_owned()
    } else {
        "Words whose font the file does not name are not shown (ISO 32000-2 §7.3.9)".to_owned()
    }
}

#[cfg(test)]
mod tests;

//! The window's commands crossed to C: the menus' rows, what each shows now, and the picture of
//! each (ADR 11172).
//!
//! **The rows are `viewer_host::menu`'s and none is written here.** A C caller builds its menus and
//! its buttons from them, as the Qt and the GTK window do, so a command has one name, one place and
//! one chord in every window (ADR 11148). They are fixed while the library is loaded: a caller
//! reads the words once, and afterwards only [`states`].
//!
//! A row is known by its place in the list, [`rows`]: heading by heading, in the order the menus
//! show them. The list grows with the library, so a caller keeps no number of a row beyond the
//! library it read it from.

use pdf_render::{Path, PathCommand};
use viewer_host::command_search::chord_words;
use viewer_host::menu::{self, Does, Entry, Submenu};
use viewer_host::picture::{PictureSize, picture};
use viewer_host::ribbon::in_two_lines;
use viewer_host::tools;
use viewer_host::{Key, Modifiers, Tab, WindowAct};

use crate::keyboard::{ActKind, KeyKind, SYSTEM};
use crate::{Status, Window};

/// The bits of a row's shape and of its state, `quorra_menu_entry`'s and
/// `quorra_window_menu_states`'.
#[derive(Debug, Clone, Copy)]
pub struct MenuFlags;

impl MenuFlags {
    /// Shape: a line stands above it, and above its submenu where it begins one.
    pub const LINE: u32 = 1;
    /// Shape: it is on or off, so that a menu keeps room for a tick.
    pub const SWITCH: u32 = 2;
    /// Shape: a button for it shows its words, since no picture says them.
    pub const WORDS: u32 = 4;
    /// Shape: it takes up a tool, which a double click on its button keeps in the hand.
    pub const TOOL: u32 = 8;
    /// Shape: a button for it can stand as on, [`Self::LIT`].
    pub const HOLDS: u32 = 16;
    /// Shape: its name in a menu and its tip say what it would do now, `quorra_window_menu_text`.
    pub const STEPS: u32 = 32;
    /// State: it can do nothing now, and `quorra_window_menu_reason` says why.
    pub const DIMMED: u8 = 1;
    /// State: what it switches is on, which a menu shows with a tick.
    pub const TICKED: u8 = 2;
    /// State: a button for it is shown as on: ticked, its tool in the hand, or its panel shown.
    pub const LIT: u8 = 4;
}

/// The rows of the menus, heading by heading, in the order the menus show them.
pub(crate) const fn rows() -> &'static [Entry] {
    menu::ENTRIES
}

/// What is read of a row: `QUORRA_MENU_*`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum MenuTextKind {
    /// The heading it stands under.
    Heading = 0,
    /// Its name.
    Label = 1,
    /// What will happen, in one sentence.
    Tip = 2,
    /// The menu inside the heading's that it stands in, or nothing.
    Submenu = 3,
    /// What is inside that menu, in one sentence.
    SubmenuTip = 4,
    /// The chord that does the same, as a person reads it, or nothing.
    Chord = 5,
    /// The picture for a button, as path data in a square of 20, or nothing.
    Picture = 6,
    /// The same above its words in the ribbon, in a square of 32, or nothing.
    LargePicture = 7,
    /// The name on the one or two lines it has beneath that picture.
    Lines = 8,
    /// The submenu's picture for a button, in a square of 20, or nothing.
    SubmenuPicture = 9,
    /// The same in a square of 32.
    SubmenuLargePicture = 10,
    /// The submenu's name on one or two lines, or nothing.
    SubmenuLines = 11,
}

impl MenuTextKind {
    /// The kind for a number, or `None` for one this build does not define.
    #[must_use]
    pub const fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::Heading,
            1 => Self::Label,
            2 => Self::Tip,
            3 => Self::Submenu,
            4 => Self::SubmenuTip,
            5 => Self::Chord,
            6 => Self::Picture,
            7 => Self::LargePicture,
            8 => Self::Lines,
            9 => Self::SubmenuPicture,
            10 => Self::SubmenuLargePicture,
            11 => Self::SubmenuLines,
            _ => return None,
        })
    }

    /// What the row says of it.
    pub(crate) fn of(self, entry: &Entry) -> String {
        let within = |said: fn(&Submenu) -> &'static str| entry.within.map_or("", said).to_owned();
        match self {
            Self::Heading => entry.heading.title().to_owned(),
            Self::Label => entry.label.to_owned(),
            Self::Tip => entry.tip.to_owned(),
            Self::Submenu => within(|submenu| submenu.label),
            Self::SubmenuTip => within(|submenu| submenu.tip),
            // A key the header does not number is one the caller cannot send, so no row names it.
            Self::Chord => entry
                .chord(SYSTEM)
                .filter(|(key, _)| KeyKind::of(*key).is_some())
                .map_or_default(chord_words),
            Self::Picture => drawn(entry.label, PictureSize::Row),
            Self::LargePicture => drawn(entry.label, PictureSize::Ribbon),
            Self::Lines => in_two_lines(entry.label),
            Self::SubmenuPicture => drawn(&within(|submenu| submenu.label), PictureSize::Row),
            Self::SubmenuLargePicture => {
                drawn(&within(|submenu| submenu.label), PictureSize::Ribbon)
            }
            Self::SubmenuLines => in_two_lines(&within(|submenu| submenu.label)),
        }
    }
}

/// The picture for `command` at `size` as path data, or nothing where it has none.
pub(crate) fn drawn(command: &str, size: PictureSize) -> String {
    picture(command).map_or_default(|picture| path_data(&picture.shapes(size, false).ink))
}

/// The letter that opens the row's heading with Alt, and its [`MenuFlags::LINE`], and the rest of its shape in [`MenuFlags`].
pub(crate) fn shape(entry: &Entry) -> (u32, u32) {
    let flag = |set: bool, bit: u32| if set { bit } else { 0 };
    let flags = flag(entry.line, MenuFlags::LINE)
        | flag(entry.is_switch(SYSTEM), MenuFlags::SWITCH)
        | flag(!tools::stands_without_words(entry), MenuFlags::WORDS)
        | flag(tools::is_a_tool(entry), MenuFlags::TOOL)
        | flag(tools::can_stand_as_on(entry, SYSTEM), MenuFlags::HOLDS)
        | flag(
            matches!(entry.needs, menu::Needs::ToUndo | menu::Needs::ToRedo),
            MenuFlags::STEPS,
        );
    (u32::from(entry.heading.letter()), flags)
}

/// What each row shows now, in the order of [`rows`]: [`MenuFlags::DIMMED`], [`MenuFlags::TICKED`] and [`MenuFlags::LIT`]. A window
/// that is not there yet has no document, and its rows say so.
pub(crate) fn states(window: Option<&Window>) -> Vec<u8> {
    rows()
        .iter()
        .map(|entry| {
            let dimmed = reason(window, entry).map_or(0, |_| MenuFlags::DIMMED);
            let Some(window) = window else {
                return dimmed;
            };
            let ticked = entry.checked(SYSTEM, &window.state) == Some(true);
            let lit = window.look.as_ref().is_some_and(|look| {
                look.lit
                    .iter()
                    .any(|lit| lit.on && menu::ENTRIES[lit.entry].label == entry.label)
            });
            dimmed
                | if ticked {
                    MenuFlags::TICKED | MenuFlags::LIT
                } else {
                    0
                }
                | if lit { MenuFlags::LIT } else { 0 }
        })
        .collect()
}

/// Whether the row is *Open Recent…*, a list a person chooses from: no call gives a caller that list
/// (ADR 11402).
pub(crate) fn wants_the_last_files(entry: &Entry) -> bool {
    entry.does == Does::Remembered(viewer_host::remembered::Wants::List)
}

/// Why a note's box is not in a window of this library: the header states no function for it.
pub(crate) const NO_BOX: &str = "This window does not write or answer notes. A note's own words are \
     changed in its window on the page.";

/// Whether the row is about the box of a note, which a window of this library does not have.
pub(crate) fn wants_the_box(entry: &Entry) -> bool {
    matches!(entry.does, Does::InTheBox(_) | Does::State(_))
        || entry.acts(SYSTEM) == Some(WindowAct::Note)
}

/// Whether the row is *Save a Copy with a Password…*, which has lines to type in: no call takes what is
/// typed (ADR 11375).
const fn wants_a_password(entry: &Entry) -> bool {
    matches!(entry.does, Does::LockedCopy)
}

/// Whether the row is about the strip beside the page or its cards, which a window of this library does
/// not have (ADR 11427).
const fn wants_the_strip(entry: &Entry) -> bool {
    matches!(entry.does, Does::SignatureLayer | Does::IsThisSigned)
}

/// Why the strip is not in a window of this library: the header states no function for it.
pub(crate) const NO_STRIP: &str = "This window does not show the signatures beside the page yet. The line \
     above the page tells what matters of them.";

/// What [`wants_the_last_files`] says.
const NO_LIST_OF_FILES: &str = "This window cannot list the files you opened before yet.";

/// What [`wants_a_password`] says.
const NO_LINE_FOR_A_PASSWORD: &str = "This window cannot ask for a new password yet.";

/// Why the row can do nothing now, or nothing where it can.
pub(crate) fn reason(window: Option<&Window>, entry: &Entry) -> Option<&'static str> {
    if wants_the_box(entry) {
        return Some(NO_BOX);
    }
    if wants_the_strip(entry) {
        return Some(NO_STRIP);
    }
    if wants_a_password(entry) {
        return Some(NO_LINE_FOR_A_PASSWORD);
    }
    if wants_the_last_files(entry) {
        return Some(NO_LIST_OF_FILES);
    }
    if matches!(entry.does, Does::Panel(Tab::Comments)) {
        return Some(crate::tabs::NO_LIST);
    }
    match window {
        Some(window) => entry.dimmed(&window.state),
        None => entry.without_a_document(SYSTEM).err(),
    }
}

/// What the row at `index` does in a window that has no document.
///
/// # Errors
///
/// [`Status::OutOfRange`] past the rows, and [`Status::NoAnswer`] where it needs a document.
pub(crate) fn chosen_without_a_document(index: usize) -> Result<ActKind, Status> {
    let entry = rows().get(index).ok_or(Status::OutOfRange)?;
    let act = entry
        .without_a_document(SYSTEM)
        .map_err(|_| Status::NoAnswer)?;
    Ok(ActKind::of(act).0)
}

/// The same for a key pressed there: nothing where it is no chord of such a row.
pub(crate) fn pressed_without_a_document(key: Key, held: Modifiers) -> Option<ActKind> {
    let chord = Some((key, held));
    let index = rows()
        .iter()
        .position(|entry| entry.chord(SYSTEM) == chord)?;
    chosen_without_a_document(index).ok()
}

/// `path` as the path data SVG and XAML both read, filled by the nonzero rule: `F1` states that
/// rule to XAML, whose own default is the other one, and an SVG reader drops it.
fn path_data(path: &Path) -> String {
    use std::fmt::Write as _;
    let mut data = String::from("F1");
    for command in path.commands() {
        // A `String` takes every write.
        let _ = match *command {
            PathCommand::MoveTo(to) => write!(data, " M{:.3},{:.3}", to.x, to.y),
            PathCommand::LineTo(to) => write!(data, " L{:.3},{:.3}", to.x, to.y),
            PathCommand::CurveTo(a, b, to) => write!(
                data,
                " C{:.3},{:.3} {:.3},{:.3} {:.3},{:.3}",
                a.x, a.y, b.x, b.y, to.x, to.y
            ),
            PathCommand::Close => write!(data, " Z"),
        };
    }
    data
}

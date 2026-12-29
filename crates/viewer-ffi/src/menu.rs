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

use std::sync::LazyLock;

use pdf_render::{Path, PathCommand};
use viewer_host::menu::{self, Chord, Entry, Submenu};
use viewer_host::picture::{PictureSize, picture};
use viewer_host::tools;
use viewer_host::{Key, Modifiers};

use crate::keyboard::{ActKind, SYSTEM};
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
    /// State: it can do nothing now, and `quorra_window_menu_reason` says why.
    pub const DIMMED: u8 = 1;
    /// State: what it switches is on, which a menu shows with a tick.
    pub const TICKED: u8 = 2;
    /// State: a button for it is shown as on: ticked, its tool in the hand, or its panel shown.
    pub const LIT: u8 = 4;
}

/// The rows, in the order the menus show them.
static ROWS: LazyLock<Vec<&'static Entry>> = LazyLock::new(|| menu::with_a_copy().collect());

/// The rows of the menus, heading by heading.
pub(crate) fn rows() -> &'static [&'static Entry] {
    &ROWS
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
            Self::Chord => entry.chord(SYSTEM).map_or_default(chord_words),
            Self::Picture => picture(entry.label)
                .map_or_default(|picture| path_data(&picture.shapes(PictureSize::Row, false).ink)),
        }
    }
}

/// The letter that opens the row's heading with Alt, and its [`MenuFlags::LINE`], and the rest of its shape in [`MenuFlags`].
pub(crate) fn shape(entry: &Entry) -> (u32, u32) {
    let flag = |set: bool, bit: u32| if set { bit } else { 0 };
    let flags = flag(entry.line, MenuFlags::LINE)
        | flag(entry.is_switch(SYSTEM), MenuFlags::SWITCH)
        | flag(!tools::stands_without_words(entry), MenuFlags::WORDS)
        | flag(tools::is_a_tool(entry), MenuFlags::TOOL)
        | flag(tools::can_stand_as_on(entry, SYSTEM), MenuFlags::HOLDS);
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

/// Why the row can do nothing now, or nothing where it can.
pub(crate) fn reason(window: Option<&Window>, entry: &Entry) -> Option<&'static str> {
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

/// A chord as a person reads it on the keys and in a menu: *Ctrl+Shift+S*.
fn chord_words((key, held): Chord) -> String {
    let mut words = String::new();
    for (down, name) in [
        (held.ctrl, "Ctrl+"),
        (held.alt, "Alt+"),
        (held.shift, "Shift+"),
    ] {
        if down {
            words.push_str(name);
        }
    }
    words.push_str(match key {
        Key::Zero => "0",
        Key::One => "1",
        Key::Two => "2",
        Key::Nine => "9",
        Key::Plus => "+",
        Key::Minus => "-",
        Key::Equals => "=",
        Key::Comma => ",",
        Key::Slash => "/",
        Key::Question => "?",
        Key::Escape => "Esc",
        Key::Delete => "Del",
        Key::PageUp => "Page Up",
        Key::PageDown => "Page Down",
        // A letter, a function key or an arrow, whose name here is the one on the key.
        other => return format!("{words}{other:?}"),
    });
    words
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

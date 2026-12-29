//! The row of buttons, the bar of the task beneath it and the two fields a person types into,
//! crossed to C (ADR 11173).
//!
//! `viewer_host::tools` decides all of it, as it does for the Qt and the GTK window (ADR 11164):
//! what stands where, what goes behind *more* in a narrow window, what the fields show and what a
//! person typed into one means. A caller builds its widgets once from [`places`], and afterwards
//! asks whether anything it shows has changed.
//!
//! A command in a list is named by its row in the menus ([`crate::menu::rows`]), so that its words,
//! its picture and its state are read the one way.

use viewer_host::menu::{ENTRIES, Task, row_of};
use viewer_host::tools::{self, Aim, Place, TASKS};

use crate::keyboard::SYSTEM;

/// Which list of places: `QUORRA_TOOLS_*`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum ToolsKind {
    /// The row above the page, the same under every task.
    Row = 0,
    /// The bar of a task, beneath the row.
    Bar = 1,
    /// What stands behind that bar's *more*.
    Behind = 2,
    /// The few buttons at the window's foot, the same under every task.
    Foot = 3,
}

impl ToolsKind {
    /// The kind for a number, or `None` for one this build does not define.
    #[must_use]
    pub const fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::Row,
            1 => Self::Bar,
            2 => Self::Behind,
            3 => Self::Foot,
            _ => return None,
        })
    }
}

/// What a place holds: `QUORRA_PLACE_*`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum PlaceKind {
    /// A button for a command.
    Command = 0,
    /// A button that opens the submenu its row stands in.
    Menu = 1,
    /// The field with the page's number.
    Page = 2,
    /// The field with the size.
    Size = 3,
    /// The choice of the task.
    Task = 4,
    /// The tool in the hand, where no button in sight is its own.
    Hand = 5,
    /// A line between groups.
    Line = 6,
    /// Room that pushes what follows to the far end.
    Space = 7,
    /// The button that opens the ribbon's *File* menu.
    File = 8,
    /// The ribbon's tabs.
    Tabs = 9,
    /// The field in which a command is looked for.
    Search = 10,
}

/// What is read of the tools beside their state: `QUORRA_TOOLS_TEXT_*`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum ToolsTextKind {
    /// What the page's field tells a person who rests on it.
    PageTip = 0,
    /// What the size's field tells.
    SizeTip = 1,
    /// What the choice of the task tells.
    TaskTip = 2,
    /// The name of a task, by its place in the choice.
    TaskName = 3,
    /// What choosing it does.
    TaskMeans = 4,
    /// A size the field's list offers, by its place there.
    SizeName = 5,
}

impl ToolsTextKind {
    /// The kind for a number, or `None` for one this build does not define.
    #[must_use]
    pub const fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::PageTip,
            1 => Self::SizeTip,
            2 => Self::TaskTip,
            3 => Self::TaskName,
            4 => Self::TaskMeans,
            5 => Self::SizeName,
            _ => return None,
        })
    }

    /// Its words, or `None` past the end of its list.
    pub(crate) fn at(self, index: usize) -> Option<&'static str> {
        match self {
            Self::PageTip => Some(tools::PAGE_TIP),
            Self::SizeTip => Some(tools::SIZE_TIP),
            Self::TaskTip => Some(tools::TASK_TIP),
            Self::TaskName => TASKS.get(index).map(|task| task.title()),
            Self::TaskMeans => TASKS.get(index).map(|task| tools::task_tip(*task)),
            Self::SizeName => tools::SIZES.get(index).map(|(name, _)| *name),
        }
    }
}

/// What the fields show: `QUORRA_FIELD_*`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum FieldTextKind {
    /// The page, by the document's name for it or by its place.
    Page = 0,
    /// What stands beside the page's field.
    Of = 1,
    /// The size.
    Size = 2,
    /// Why what was typed last into either field meant nothing; empty where it did.
    Refused = 3,
}

impl FieldTextKind {
    /// The kind for a number, or `None` for one this build does not define.
    #[must_use]
    pub const fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::Page,
            1 => Self::Of,
            2 => Self::Size,
            3 => Self::Refused,
            _ => return None,
        })
    }
}

/// The numbers of what the tools show, as `quorra_window_tools` answers them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(C)]
pub struct WindowTools {
    /// The task chosen, by its place in the choice.
    pub task: u32,
    /// 1 where the person hid the row and the bar.
    pub hidden: u32,
    /// The row of the menus whose tool is in the hand without a button in sight, or -1.
    pub hand: i32,
    /// What the pointer over the page shows: 0 what is under it, 1 a cross, 2 an open hand.
    pub aim: u32,
    /// The size's place in the field's list, or -1.
    pub size: i32,
}

/// The task at `index` of the choice.
pub(crate) fn task(index: u32) -> Option<Task> {
    TASKS.get(usize::try_from(index).ok()?).copied()
}

/// What stands in one list, from left to right.
pub(crate) fn places(list: ToolsKind, task: Task) -> Vec<Place> {
    match list {
        ToolsKind::Row => {
            // The field for a command before the button at the row's end, as in the ribbon: this
            // window's one row is a line of its own, and narrower than most windows (ADR 11205).
            let mut row = tools::layout(SYSTEM).row;
            row.insert(row.len().saturating_sub(1), Place::Search);
            row
        }
        ToolsKind::Bar => tools::bar(SYSTEM, task).shown,
        ToolsKind::Behind => tools::bar(SYSTEM, task).behind,
        ToolsKind::Foot => tools::layout(SYSTEM).foot,
    }
}

/// `place` as its kind and the row of the menus it is about: a command's own, and a submenu's
/// first. Zero for a place that is about none.
pub(crate) fn placed(place: Place) -> (PlaceKind, usize) {
    let row = |index| row_of(index).unwrap_or_default();
    match place {
        Place::Command(index) => (PlaceKind::Command, row(index)),
        Place::Menu(menu) => {
            let first = ENTRIES.iter().position(|entry| entry.within == Some(menu));
            (PlaceKind::Menu, first.map_or(0, row))
        }
        Place::Page => (PlaceKind::Page, 0),
        Place::Size => (PlaceKind::Size, 0),
        Place::Task => (PlaceKind::Task, 0),
        Place::Hand => (PlaceKind::Hand, 0),
        Place::Line => (PlaceKind::Line, 0),
        Place::Space => (PlaceKind::Space, 0),
        Place::File => (PlaceKind::File, 0),
        Place::Tabs => (PlaceKind::Tabs, 0),
        Place::Search => (PlaceKind::Search, 0),
    }
}

/// `look` as the numbers a caller reads.
pub(crate) fn numbers(look: &tools::Look) -> WindowTools {
    let at = |index: Option<usize>| {
        index
            .and_then(|index| i32::try_from(index).ok())
            .unwrap_or(-1)
    };
    let task = TASKS.iter().position(|task| *task == look.task);
    WindowTools {
        task: task
            .and_then(|at| u32::try_from(at).ok())
            .unwrap_or_default(),
        hidden: u32::from(look.hidden),
        hand: at(look.apart.and_then(row_of)),
        aim: match look.aim {
            Aim::Nothing => 0,
            Aim::Point => 1,
            Aim::Thing => 2,
        },
        size: at(look.size.chosen),
    }
}

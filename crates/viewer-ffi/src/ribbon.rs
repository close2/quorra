//! The ribbon crossed to C: its tabs and their groups, what gives way in a narrow window, the
//! letters, and the few steps it takes by itself (ADR 11204).
//!
//! `viewer_host::ribbon` decides all of it, as it does for the Qt and the GTK window (ADR 11188). A
//! tab is known by its place among [`ribbon::tabs`] and a group by its place in its tab; a command by its
//! row in the menus, as in [`crate::tools`].
//!
//! **A window without a document has a ribbon too**, and no [`Window`](crate::Window) to keep its state: its caller
//! keeps the [`RibbonState`] and hands it in, so that there is one rule for both.

use viewer_host::menu::{SAVE_A_COPY, Task};
use viewer_host::ribbon::{self, Group, Reach, Shape, Widths};
use viewer_host::tools::{Body, Form, Place, Tools};

use crate::keyboard::SYSTEM;
use crate::tools::{PlaceKind, placed};
use crate::{Status, menu};

/// Which list of places: `QUORRA_RIBBON_*`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum RibbonKind {
    /// The line of tabs, the same under every tab.
    Line = 0,
    /// What its *File* opens.
    File = 1,
    /// A group's large pictures.
    Large = 2,
    /// A group's small ones, three to a column.
    Small = 3,
    /// What the group's name opens.
    Behind = 4,
    /// The whole group as one menu.
    Whole = 5,
}

impl RibbonKind {
    /// The kind for a number, or `None` for one this build does not define.
    #[must_use]
    pub const fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::Line,
            1 => Self::File,
            2 => Self::Large,
            3 => Self::Small,
            4 => Self::Behind,
            5 => Self::Whole,
            _ => return None,
        })
    }
}

/// What is read of the ribbon in words: `QUORRA_RIBBON_TEXT_*`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum RibbonTextKind {
    /// The name of a tab.
    TabName = 0,
    /// What the tab shows, in one sentence.
    TabMeans = 1,
    /// The letters that open it with Alt, the one to be shown first.
    TabLetters = 2,
    /// The name of a group.
    GroupName = 3,
    /// The same on the one or two lines it has beneath a large picture.
    GroupLines = 4,
    /// The name of the button that opens the *File* menu.
    FileName = 5,
    /// What that menu holds.
    FileMeans = 6,
    /// The letters that open it, as a tab's.
    FileLetters = 7,
}

impl RibbonTextKind {
    /// The kind for a number, or `None` for one this build does not define.
    #[must_use]
    pub const fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::TabName,
            1 => Self::TabMeans,
            2 => Self::TabLetters,
            3 => Self::GroupName,
            4 => Self::GroupLines,
            5 => Self::FileName,
            6 => Self::FileMeans,
            7 => Self::FileLetters,
            _ => return None,
        })
    }

    /// Its words, or `None` past the end of its list.
    pub(crate) fn at(self, at: u32, in_tab: usize) -> Option<String> {
        let group = || groups(at)?.into_iter().nth(in_tab);
        Some(match self {
            Self::TabName => tab(at)?.title().to_owned(),
            Self::TabMeans => ribbon::tab_tip(tab(at)?).to_owned(),
            Self::TabLetters => letters_of(tab(at)?),
            Self::GroupName => group()?.name.to_owned(),
            Self::GroupLines => ribbon::in_two_lines(group()?.name),
            Self::FileName => Task::File.title().to_owned(),
            Self::FileMeans => ribbon::FILE_TIP.to_owned(),
            Self::FileLetters => letters_of(Task::File),
        })
    }
}

/// How a group is drawn: `QUORRA_SHAPE_*`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ShapeKind {
    /// With its large pictures.
    Large = 0,
    /// With small ones only.
    Small = 1,
    /// As one button that opens it.
    One = 2,
    /// Behind *more*, at the end.
    More = 3,
}

/// What a letter reaches: `QUORRA_REACH_*`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum ReachKind {
    /// The button of a command, by its row.
    Command = 0,
    /// The button of a submenu, by its first row.
    Menu = 1,
    /// What the group at a place opens.
    Group = 2,
}

/// A step the ribbon takes by itself: `QUORRA_RIBBON_*_TAB` and the others.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum RibbonStep {
    /// A tab was pressed: it opens, or folds the groups away where it was open.
    PressTab = 0,
    /// A tab was reached with an arrow or by its letter: it opens.
    ReachTab = 1,
    /// Ctrl+F1: the groups are folded away, or stand again.
    Fold = 2,
    /// Something else was pressed: what stands over the page goes.
    PutAway = 3,
    /// The window goes on where the one without a document stood.
    Begin = 4,
}

impl RibbonStep {
    /// The step for a number, or `None` for one this build does not define.
    #[must_use]
    pub const fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::PressTab,
            1 => Self::ReachTab,
            2 => Self::Fold,
            3 => Self::PutAway,
            4 => Self::Begin,
            _ => return None,
        })
    }
}

/// Which form the tools have and how the ribbon stands, as `quorra_window_ribbon` answers it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(C)]
pub struct RibbonState {
    /// 0 for the row, 1 for the ribbon.
    pub form: u32,
    /// The open tab, by its place among the tabs.
    pub tab: u32,
    /// Where its groups are: 0 beneath the tabs, 1 folded away, 2 over the page.
    pub body: u32,
}

impl RibbonState {
    /// How the ribbon of `tools` stands.
    pub(crate) fn of(tools: Tools) -> Self {
        let open = tools.open_tab();
        let tab = ribbon::tabs().position(|tab| tab == open);
        Self {
            form: match tools.form {
                Form::Small => 0,
                Form::Large => 1,
            },
            tab: tab
                .and_then(|at| u32::try_from(at).ok())
                .unwrap_or_default(),
            body: match tools.body {
                Body::Open => 0,
                Body::Folded => 1,
                Body::OverThePage => 2,
            },
        }
    }

    /// The tools of a window that has no document yet.
    pub(crate) fn first() -> Tools {
        let mut tools = Tools::default();
        tools.form = Form::first(SYSTEM);
        tools
    }

    /// `tools` put as this says.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] for a number that states nothing.
    pub(crate) fn put(self, tools: &mut Tools) -> Result<(), Status> {
        let form = match self.form {
            0 => Form::Small,
            1 => Form::Large,
            _ => return Err(Status::OutOfRange),
        };
        let body = match self.body {
            0 => Body::Open,
            1 => Body::Folded,
            2 => Body::OverThePage,
            _ => return Err(Status::OutOfRange),
        };
        tools.task = tab(self.tab).ok_or(Status::OutOfRange)?;
        tools.form = form;
        tools.body = body;
        Ok(())
    }
}

/// `step` taken by `tools`, `at` the tab it is about. Answers what the window says of it.
///
/// # Errors
///
/// [`Status::OutOfRange`] for a tab there is none of.
pub(crate) fn step(
    tools: &mut Tools,
    step: RibbonStep,
    at: u32,
) -> Result<Option<&'static str>, Status> {
    let of = || tab(at).ok_or(Status::OutOfRange);
    match step {
        RibbonStep::PressTab => return Ok(tools.press_tab(of()?)),
        RibbonStep::ReachTab => tools.reach_tab(of()?),
        RibbonStep::Fold => tools.fold(),
        RibbonStep::PutAway => tools.put_away(),
        RibbonStep::Begin => {}
    }
    Ok(None)
}

/// How the ribbon of a window without a document stands after `of_it`, where it stood as `state`.
///
/// # Errors
///
/// [`Status::OutOfRange`] for a state or a tab that states nothing.
pub(crate) fn without_a_window(
    state: RibbonState,
    of_it: RibbonStep,
    at: u32,
) -> Result<RibbonState, Status> {
    let mut tools = RibbonState::first();
    state.put(&mut tools)?;
    // What a window says of a step is owed by it, and here is none: the groups are seen to go.
    step(&mut tools, of_it, at)?;
    Ok(RibbonState::of(tools))
}

/// The letters that open the tab of `task`, or the menu of *File*.
fn letters_of(task: Task) -> String {
    format!("{}{}", task.letter(), ribbon::other_letters(task))
}

/// The tab at `at`.
fn tab(at: u32) -> Option<Task> {
    ribbon::tabs().nth(usize::try_from(at).ok()?)
}

/// The groups of the tab at `at`.
fn groups(at: u32) -> Option<Vec<Group>> {
    tab(at).map(ribbon::groups)
}

/// What stands in a list, each as [`placed`] says it, or nothing for a tab or a group there is none
/// of.
pub(crate) fn places(list: RibbonKind, tab: u32, group: usize) -> Option<Vec<(PlaceKind, usize)>> {
    let of = |pick: fn(Group) -> Vec<Place>| groups(tab)?.into_iter().nth(group).map(pick);
    let places = match list {
        RibbonKind::Line => ribbon::line(),
        RibbonKind::File => return Some(file_menu()),
        RibbonKind::Large => of(|group| group.large)?,
        RibbonKind::Small => of(|group| group.small)?,
        RibbonKind::Behind => of(|group| group.behind)?,
        RibbonKind::Whole => of(|group| group.as_menu())?,
    };
    Some(places.into_iter().map(placed).collect())
}

/// The *File* menu with *Save a Copy…* beneath *Save*, as [`menu::rows`] has it: the one row that
/// stands beside the shared table.
fn file_menu() -> Vec<(PlaceKind, usize)> {
    let copy = menu::rows()
        .iter()
        .position(|entry| entry.label == SAVE_A_COPY.label);
    let mut rows = Vec::new();
    for place in ribbon::file_menu(&[]) {
        let (kind, row) = placed(place);
        rows.push((kind, row));
        if kind == PlaceKind::Command && copy == Some(row.saturating_add(1)) {
            rows.extend(copy.map(|copy| (PlaceKind::Command, copy)));
        }
    }
    rows
}

/// The letter at `index` of the tab at `at`, with what it reaches.
pub(crate) fn letter(at: u32, index: usize) -> Option<(char, ReachKind, usize)> {
    let (reach, letter) = ribbon::letters(tab(at)?).into_iter().nth(index)?;
    Some(match reach {
        Reach::Group(group) => (letter, ReachKind::Group, group),
        Reach::Place(place) => {
            let (kind, row) = placed(place);
            let reached = if kind == PlaceKind::Menu {
                ReachKind::Menu
            } else {
                ReachKind::Command
            };
            (letter, reached, row)
        }
    })
}

/// The widest a thing is taken to be, so that what widths add up to stays a number.
const WIDEST: i32 = 1 << 16;

/// The shape of each group for the widths a caller measured, three to a group: large, small, one.
pub(crate) fn fit(widths: &[i32], room: i32, more: i32) -> Vec<u8> {
    let widths: Vec<Widths> = widths
        .as_chunks::<3>()
        .0
        .iter()
        .map(|[large, small, one]| Widths {
            large: (*large).clamp(0, WIDEST),
            small: (*small).clamp(0, WIDEST),
            one: (*one).clamp(0, WIDEST),
        })
        .collect();
    let shapes = ribbon::fit(&widths, room, more.clamp(0, WIDEST));
    let shapes = shapes.into_iter().map(|shape| match shape {
        Shape::Large => ShapeKind::Large,
        Shape::Small => ShapeKind::Small,
        Shape::One => ShapeKind::One,
        Shape::More => ShapeKind::More,
    });
    shapes.map(|shape| shape as u8).collect()
}

/// Whether the tabs are one button in `room`, and which places of the line stay.
pub(crate) fn fit_line(widths: &[i32], one_tab: i32, room: i32) -> (bool, Vec<u8>) {
    let widths: Vec<i32> = widths.iter().map(|wide| (*wide).clamp(0, WIDEST)).collect();
    let line = ribbon::fit_line(&widths, one_tab.clamp(0, WIDEST), room);
    (line.one_tab, line.stays.into_iter().map(u8::from).collect())
}

#[cfg(test)]
mod tests;

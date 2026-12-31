//! The list of every find and the switches of the find bar, for a C caller's window (ADR 11513).
//!
//! What it holds and says is [`viewer_host::find_list`]'s. While words stand in the find bar the window
//! looks at the finds with everything else, and owes a `QUORRA_OWED_FINDS` when the number beside the words
//! or anything of the list is another. **The caller says whether the list is in sight**: only then are the
//! moves of its rows kept, and it asks for the words of a row as it draws it.

use viewer_core::Matching;
use viewer_host::find_list::{self, Change, Row, in_a_window};
use viewer_host::native_window::{NativeWindow as _, Sitting};

use super::Window;
use super::owed::Owed;
use crate::Status;

/// What a C caller's window knows of the finds.
#[derive(Debug, Default)]
pub(super) struct Listing {
    /// Whether the caller shows the list.
    in_sight: bool,
    /// The file whose rows the caller has.
    has: Option<Sitting>,
    /// The file the caller was last told of the finds of.
    told_of: Option<Sitting>,
}

/// A name or a tip in the find bar: `QUORRA_FIND_BAR_*`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum FindBarTextKind {
    /// The switch for whole words.
    WholeWords = 0,
    /// What it does.
    WholeWordsTip = 1,
    /// The switch for capitals.
    SameCapitals = 2,
    /// What it does.
    SameCapitalsTip = 3,
    /// The button that opens the list.
    List = 4,
    /// What it does.
    ListTip = 5,
}

impl FindBarTextKind {
    /// The kind for a number, or `None` for one this build does not define.
    #[must_use]
    pub const fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::WholeWords,
            1 => Self::WholeWordsTip,
            2 => Self::SameCapitals,
            3 => Self::SameCapitalsTip,
            4 => Self::List,
            5 => Self::ListTip,
            _ => return None,
        })
    }

    /// The words.
    #[must_use]
    pub const fn text(self) -> &'static str {
        match self {
            Self::WholeWords => find_list::WHOLE_WORDS,
            Self::WholeWordsTip => find_list::WHOLE_WORDS_TIP,
            Self::SameCapitals => find_list::SAME_CAPITALS,
            Self::SameCapitalsTip => find_list::SAME_CAPITALS_TIP,
            Self::List => find_list::LIST,
            Self::ListTip => find_list::LIST_TIP,
        }
    }
}

/// What is read of the list round its rows: `QUORRA_FINDS_*`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum FindsTextKind {
    /// How many places there are, and how far the reading is.
    Status = 0,
    /// What could not be searched, and why.
    LastLine = 1,
}

impl FindsTextKind {
    /// The kind for a number, or `None` for one this build does not define.
    #[must_use]
    pub const fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::Status,
            1 => Self::LastLine,
            _ => return None,
        })
    }
}

/// What is read of a row: `QUORRA_FIND_*`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum FindTextKind {
    /// The words before the find; the page's name for a heading.
    Before = 0,
    /// The find.
    Found = 1,
    /// The words after it.
    After = 2,
    /// The whole row as a screen reader says it.
    Spoken = 3,
}

impl FindTextKind {
    /// The kind for a number, or `None` for one this build does not define.
    #[must_use]
    pub const fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::Before,
            1 => Self::Found,
            2 => Self::After,
            3 => Self::Spoken,
            _ => return None,
        })
    }
}

/// The list as it was when the caller read it, without the words of its rows: `quorra_finds`.
#[derive(Debug)]
pub struct Finds {
    /// How many rows there are.
    pub rows: usize,
    /// Whether they are other rows than the caller had, which it then takes anew.
    pub anew: bool,
    /// What the caller changes of the rows it has, in this order.
    pub changes: Vec<Change>,
    /// The row of the find a person is on.
    pub current: Option<usize>,
    /// The row to bring into sight now.
    pub top: Option<usize>,
    status: String,
    last_line: String,
}

impl Finds {
    /// A text of the list.
    #[must_use]
    pub fn text(&self, part: FindsTextKind) -> &str {
        match part {
            FindsTextKind::Status => &self.status,
            FindsTextKind::LastLine => &self.last_line,
        }
    }
}

/// One row: `quorra_find`.
#[derive(Debug)]
pub struct FoundRow(Row);

impl FoundRow {
    /// Whether it is the name of a page, over the finds on it.
    #[must_use]
    pub const fn is_heading(&self) -> bool {
        matches!(self.0, Row::Heading(_))
    }

    /// A text of the row, empty where it has none.
    #[must_use]
    pub fn text(&self, part: FindTextKind) -> &str {
        match (&self.0, part) {
            (Row::Heading(page), FindTextKind::Before | FindTextKind::Spoken) => page,
            (Row::Heading(_), FindTextKind::Found | FindTextKind::After) => "",
            (Row::Find(shown), FindTextKind::Before) => &shown.before,
            (Row::Find(shown), FindTextKind::Found) => &shown.found,
            (Row::Find(shown), FindTextKind::After) => &shown.after,
            (Row::Find(shown), FindTextKind::Spoken) => &shown.spoken,
        }
    }
}

impl Window {
    /// The list is on the caller's screen, or is no longer.
    pub fn finds_in_sight(&mut self, in_sight: bool) {
        self.listing = Listing {
            in_sight,
            ..Listing::default()
        };
        self.settle();
    }

    /// The finds brought up to the words in the bar and the document in front, and the caller told where
    /// anything of them moved.
    pub(super) fn look_at_the_finds(&mut self) {
        if self.state.waits_for_its_document() || !self.state.presented {
            return;
        }
        let changed = in_a_window::attend(self);
        let sitting = Some(self.state.showing.sitting());
        if changed || (self.finds_are_asked_for() && self.listing.told_of != sitting) {
            self.listing.told_of = sitting;
            self.owing.owe(Owed::Finds);
        }
        if !self.listing.in_sight {
            // Nobody has the rows they move, and whoever comes to have them takes them all.
            self.state.showing.finds.take_changes();
        }
    }

    /// Whether anybody waits for an answer: words stand in the bar, or the list is looked at.
    const fn finds_are_asked_for(&self) -> bool {
        self.listing.in_sight || !self.state.needle.is_empty()
    }

    /// Whether they are to be looked at again though nothing else happens: pages are still searched. Words
    /// typed before the first page is on the screen are looked for once it is, which settles the window.
    pub(super) const fn finds_want_a_look(&self) -> bool {
        self.state.showing.finds.wants_a_look()
    }

    /// The list as it is now, and what moved of its rows since it was last read, which is told once.
    /// `anew`, the caller takes every row anew.
    pub fn finds(&mut self, anew: bool) -> Finds {
        let sitting = Some(self.state.showing.sitting());
        let anew = anew || self.listing.has != sitting;
        self.listing.has = sitting;
        let list = &mut self.state.showing.finds;
        let moved = list.take_changes();
        let top = list.take_top();
        Finds {
            rows: list.rows().len(),
            anew,
            changes: if anew { Vec::new() } else { moved },
            current: list.current(),
            top,
            status: list.status(),
            last_line: list.last_line(&self.state.viewer),
        }
    }

    /// The row at `at`, asked for as it is drawn.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] past the rows.
    pub fn found_row(&self, at: usize) -> Result<FoundRow, Status> {
        self.state
            .showing
            .finds
            .row(&self.state.viewer, at)
            .map(FoundRow)
            .ok_or(Status::OutOfRange)
    }

    /// The page goes to the find in this row, and marks it.
    pub fn finds_choose(&mut self, at: usize) {
        in_a_window::choose(self, at);
        self.owing.owe(Owed::Finds);
        self.settle();
    }

    /// The keyboard goes `by` finds on and the page with it. The row it is on then, `None` where the list
    /// has no find.
    pub fn finds_step(&mut self, by: i32) -> Option<usize> {
        // not a repair: a step longer than the machine's word is a step to the end.
        let at = in_a_window::step(self, isize::try_from(by).unwrap_or(isize::MAX))?;
        self.owing.owe(Owed::Finds);
        self.settle();
        Some(at)
    }

    /// The two switches of the find bar.
    #[must_use]
    pub const fn find_switches(&self) -> Matching {
        self.state.viewer.matching()
    }

    /// The two switches, which count in every document of the window.
    pub fn find_switch(&mut self, matching: Matching) {
        in_a_window::match_as(self, matching);
        self.repaint();
        self.settle();
    }

    /// Why the list is empty, once that is known, and which pages could not be searched: a caller shows this
    /// in the place of the list.
    pub(super) fn why_no_finds(&self) -> Option<String> {
        let list = &self.state.showing.finds;
        (list.is_empty() == Some(true)).then(|| {
            match list.last_line(&self.state.viewer).as_str() {
                "" => list.status(),
                unsearched => format!("{}. {unsearched}", list.status()),
            }
        })
    }
}

//! The list of every comment of a document, for a C caller's window (ADR 11422).
//!
//! What it holds, finds and does is [`viewer_host::comment_list`]'s. **The caller says whether the list is
//! in sight**, and nothing is read before that. While it is, the window looks at it with everything else
//! and owes a `QUORRA_OWED_COMMENTS` when what is shown of it moved; the caller then reads what is round
//! the rows and which rows moved, and asks for the words of a row as it draws it.

use viewer_host::comment_list::{self, Act, Change, Offer, Row, State, Swatch, in_a_window};
use viewer_host::native_window::{NativeWindow as _, Sitting};
use viewer_host::panel::Tab;

use super::Window;
use super::owed::Owed;
use crate::Status;

/// What a C caller's window knows of the list.
#[derive(Debug, Default)]
pub(super) struct Commenting {
    /// Whether the caller shows it.
    in_sight: bool,
    /// The file whose rows the caller has.
    has: Option<Sitting>,
    /// The file the caller was last told of the list of.
    told_of: Option<Sitting>,
}

/// What is done to the chosen comments: `QUORRA_COMMENT_ACT_*`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum CommentActKind {
    /// Writes an answer, in the comment's box.
    Reply = 0,
    /// Marks them as dealt with, or takes that back.
    Done = 1,
    /// Changes a note's own words, in its box.
    Change = 2,
    /// Takes them off the page.
    Delete = 3,
    /// Marks several as accepted.
    Accept = 4,
    /// Marks several as rejected.
    Reject = 5,
    /// Gives several the highlighter's colour.
    Yellow = 6,
    /// A green.
    Green = 7,
    /// The underline's colour.
    Blue = 8,
    /// The strike-out's colour.
    Red = 9,
}

impl CommentActKind {
    /// All of them, each at its number.
    const ALL: [Self; 10] = [
        Self::Reply,
        Self::Done,
        Self::Change,
        Self::Delete,
        Self::Accept,
        Self::Reject,
        Self::Yellow,
        Self::Green,
        Self::Blue,
        Self::Red,
    ];

    /// The kind for a number, or `None` for one this build does not define.
    #[must_use]
    pub fn from_code(code: u32) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| *kind as u32 == code)
    }

    const fn of(act: Act) -> Self {
        match act {
            Act::Reply => Self::Reply,
            Act::Done => Self::Done,
            Act::Change => Self::Change,
            Act::Delete => Self::Delete,
            Act::Decide(State::Accept) => Self::Accept,
            Act::Decide(State::Reject) => Self::Reject,
            Act::Colour(Swatch::Yellow) => Self::Yellow,
            Act::Colour(Swatch::Green) => Self::Green,
            Act::Colour(Swatch::Blue) => Self::Blue,
            Act::Colour(Swatch::Red) => Self::Red,
        }
    }

    const fn act(self) -> Act {
        match self {
            Self::Reply => Act::Reply,
            Self::Done => Act::Done,
            Self::Change => Act::Change,
            Self::Delete => Act::Delete,
            Self::Accept => Act::Decide(State::Accept),
            Self::Reject => Act::Decide(State::Reject),
            Self::Yellow => Act::Colour(Swatch::Yellow),
            Self::Green => Act::Colour(Swatch::Green),
            Self::Blue => Act::Colour(Swatch::Blue),
            Self::Red => Act::Colour(Swatch::Red),
        }
    }
}

/// What is read of the list round its rows: `QUORRA_COMMENTS_*`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum CommentsTextKind {
    /// What the search says while nothing is typed in it.
    Hint = 0,
    /// The name of the switch that holds the list still.
    Pin = 1,
    /// What that does.
    PinTip = 2,
    /// The name of the switch for the page.
    Pale = 3,
    /// What that does.
    PaleTip = 4,
    /// How many comments there are, and how far the reading is.
    Status = 5,
    /// What is typed in the search.
    Sought = 6,
    /// The name of a way to go on with the search.
    OfferLabel = 7,
    /// What the search holds once that is taken.
    OfferText = 8,
    /// The name of an act.
    ActLabel = 9,
    /// What the act will do, or why it can do nothing now.
    ActTip = 10,
}

impl CommentsTextKind {
    /// The kind for a number, or `None` for one this build does not define.
    #[must_use]
    pub const fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::Hint,
            1 => Self::Pin,
            2 => Self::PinTip,
            3 => Self::Pale,
            4 => Self::PaleTip,
            5 => Self::Status,
            6 => Self::Sought,
            7 => Self::OfferLabel,
            8 => Self::OfferText,
            9 => Self::ActLabel,
            10 => Self::ActTip,
            _ => return None,
        })
    }
}

/// What is read of a row: `QUORRA_COMMENT_*`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum CommentTextKind {
    /// Who and when; the page's name for a heading.
    Head = 0,
    /// What the comment says.
    Words = 1,
    /// The words it marks, or the kind of thing it is where it has none.
    Marked = 2,
    /// The states it was given and its answers.
    Said = 3,
    /// The whole row as a screen reader says it.
    Spoken = 4,
}

impl CommentTextKind {
    /// The kind for a number, or `None` for one this build does not define.
    #[must_use]
    pub const fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::Head,
            1 => Self::Words,
            2 => Self::Marked,
            3 => Self::Said,
            4 => Self::Spoken,
            _ => return None,
        })
    }
}

/// An act as it stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CommentAct {
    /// Which.
    pub which: CommentActKind,
    /// Whether it can do something now.
    pub enabled: bool,
    /// Whether it is a tick that is on; `None` for one that is no tick.
    pub on: Option<bool>,
    /// The colour it gives.
    pub colour: Option<[u8; 3]>,
    tip: &'static str,
}

/// Rows next to each other, `many` from `first` on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Run {
    /// The first of them.
    pub first: usize,
    /// How many.
    pub many: usize,
}

/// The list as it was when the caller read it, without the words of its rows: `quorra_comments`.
#[derive(Debug)]
pub struct Comments {
    /// How many rows there are.
    pub rows: usize,
    /// Whether they are other rows than the caller had, which it then takes anew.
    pub anew: bool,
    /// What the caller changes of the rows it has, in this order.
    pub changes: Vec<Change>,
    /// Which rows are chosen.
    pub chosen: Vec<Run>,
    /// The row the keyboard is on.
    pub current: Option<usize>,
    /// The row to bring to the top now.
    pub top: Option<usize>,
    /// Whether the list holds still.
    pub pinned: bool,
    /// Whether what the search leaves out is pale on the page.
    pub pale: bool,
    /// What is done to the chosen rows.
    pub acts: Vec<CommentAct>,
    offers: Vec<Offer>,
    status: String,
    sought: String,
}

impl Comments {
    /// How many ways there are to go on with the search.
    #[must_use]
    pub const fn offers(&self) -> usize {
        self.offers.len()
    }

    /// A text of the list, `index` read for one that is a way to go on or an act.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] past those.
    pub fn text(&self, part: CommentsTextKind, index: usize) -> Result<String, Status> {
        let offer = || self.offers.get(index).ok_or(Status::OutOfRange);
        let act = || self.acts.get(index).ok_or(Status::OutOfRange);
        Ok(match part {
            CommentsTextKind::Hint => comment_list::SEARCH_HINT.to_owned(),
            CommentsTextKind::Pin => comment_list::PIN.to_owned(),
            CommentsTextKind::PinTip => comment_list::PIN_TIP.to_owned(),
            CommentsTextKind::Pale => comment_list::PALE.to_owned(),
            CommentsTextKind::PaleTip => comment_list::PALE_TIP.to_owned(),
            CommentsTextKind::Status => self.status.clone(),
            CommentsTextKind::Sought => self.sought.clone(),
            CommentsTextKind::OfferLabel => offer()?.label.clone(),
            CommentsTextKind::OfferText => offer()?.text.clone(),
            CommentsTextKind::ActLabel => act()?.which.act().label().to_owned(),
            CommentsTextKind::ActTip => act()?.tip.to_owned(),
        })
    }
}

/// One row: `quorra_comment`.
#[derive(Debug)]
pub struct Comment {
    row: Row,
    chosen: bool,
}

impl Comment {
    /// Whether it is the name of a page, over the comments on it.
    #[must_use]
    pub const fn is_heading(&self) -> bool {
        matches!(self.row, Row::Heading(_))
    }

    /// Whether it is among the chosen.
    #[must_use]
    pub const fn is_chosen(&self) -> bool {
        self.chosen
    }

    /// The colour its strip is drawn in.
    #[must_use]
    pub fn colour(&self) -> Option<[u8; 3]> {
        match &self.row {
            Row::Heading(_) => None,
            Row::Comment(entry) => entry.colour,
        }
    }

    /// A text of the row, empty where it has none.
    #[must_use]
    pub fn text(&self, part: CommentTextKind) -> String {
        match &self.row {
            Row::Heading(page) => match part {
                CommentTextKind::Head | CommentTextKind::Spoken => page.clone(),
                CommentTextKind::Words | CommentTextKind::Marked | CommentTextKind::Said => {
                    String::new()
                }
            },
            Row::Comment(entry) => match part {
                CommentTextKind::Head => entry.head.clone(),
                CommentTextKind::Words => entry.words.clone(),
                CommentTextKind::Marked => entry.marked.clone(),
                CommentTextKind::Said => entry.said_of_it(),
                CommentTextKind::Spoken => entry.spoken.clone(),
            },
        }
    }
}

impl Window {
    /// The list is on the caller's screen, or is no longer: then the reading stops.
    pub fn comments_in_sight(&mut self, in_sight: bool) {
        self.commenting = Commenting {
            in_sight,
            ..Commenting::default()
        };
        if !in_sight {
            self.state.showing.comments.leave();
        }
        self.settle();
    }

    /// The list brought up to the document in front while it is in sight, and the caller told where what
    /// it shows moved.
    pub(super) fn look_at_the_comments(&mut self) {
        if !self.commenting.in_sight || self.state.waits_for_its_document() || !self.state.presented
        {
            return;
        }
        let changed = in_a_window::attend(self);
        let sitting = Some(self.state.showing.sitting());
        if changed || self.commenting.told_of != sitting {
            self.commenting.told_of = sitting;
            self.owe_the_comments();
        }
    }

    /// Whether the list is to be looked at again though nothing else happens: pages are on their way, or
    /// it was turned to before the first page was on the screen.
    pub(super) fn comments_want_a_look(&self) -> bool {
        self.commenting.in_sight
            && (self.state.showing.comments.wants_a_look()
                || self.commenting.told_of != Some(self.state.showing.sitting()))
    }

    /// The list, and the ring round the comment gone to, which is one of the page's marks.
    fn owe_the_comments(&mut self) {
        self.owing.owe(Owed::Comments);
        self.owe_the_repaint();
    }

    /// The list as it is now, and what moved of its rows since it was last read, which is told once.
    /// `anew`, the caller takes every row anew; `typing`, the ways to go on with the search come too.
    pub fn comments(&mut self, anew: bool, typing: bool) -> Comments {
        let sitting = Some(self.state.showing.sitting());
        let anew = anew || self.commenting.has != sitting;
        self.commenting.has = sitting;
        let reader = self.state.preferences.author_text();
        let list = &mut self.state.showing.comments;
        let moved = list.take_changes();
        let top = list.take_top();
        let acts = list
            .acts(&self.state.viewer, &reader)
            .into_iter()
            .map(|shown| CommentAct {
                which: CommentActKind::of(shown.act),
                enabled: shown.dimmed.is_none(),
                on: shown.on,
                colour: match shown.act {
                    Act::Colour(swatch) => Some(swatch.shown()),
                    _ => None,
                },
                // not a repair: an act that can be done says what it will do.
                tip: shown.dimmed.unwrap_or(shown.act.tip()),
            })
            .collect();
        Comments {
            rows: list.rows().len(),
            anew,
            changes: if anew { Vec::new() } else { moved },
            chosen: runs(list),
            current: list.current(),
            top,
            pinned: list.is_pinned(),
            pale: list.pales(),
            acts,
            offers: if typing && !list.text().is_empty() {
                list.offers()
            } else {
                Vec::new()
            },
            status: list.status(),
            sought: list.text().to_owned(),
        }
    }

    /// The row at `at`, asked for as it is drawn.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] past the rows.
    pub fn comment(&self, at: usize) -> Result<Comment, Status> {
        let list = &self.state.showing.comments;
        Ok(Comment {
            row: list.row(&self.state.viewer, at).ok_or(Status::OutOfRange)?,
            chosen: list.is_chosen(at),
        })
    }

    /// What is typed in the search.
    pub fn comments_seek(&mut self, text: &str) {
        in_a_window::seek(self, text);
        self.owe_the_comments();
        self.settle();
    }

    /// The switch that holds the list still, which a person's scrolling presses in too.
    pub fn comments_pin(&mut self, on: bool) {
        self.state.showing.comments.pin(on);
        self.owe_the_comments();
        self.settle();
    }

    /// The switch *Pale on the page*.
    pub fn comments_pale(&mut self, on: bool) {
        in_a_window::switch_pale(self, on);
        self.owe_the_comments();
        self.settle();
    }

    /// The rows a person chose. One alone is the row the keyboard is on, and the page goes there.
    pub fn comments_choose(&mut self, chosen: &[Run]) {
        let list = &self.state.showing.comments;
        let end = list.rows().len();
        let rows: Vec<usize> = chosen
            .iter()
            .flat_map(|run| run.first.min(end)..run.first.saturating_add(run.many).min(end))
            .filter(|&row| list.entry(row).is_some())
            .collect();
        let current = match rows.as_slice() {
            [one] => Some(*one),
            _ => list.current(),
        };
        in_a_window::choose(self, &rows, current);
        self.owe_the_comments();
        self.settle();
    }

    /// The keyboard goes `by` comments on and the page with it, choosing all between where it `extends`.
    /// The row it is on then, `None` where the list has no comment.
    pub fn comments_step(&mut self, by: i32, extends: bool) -> Option<usize> {
        let list = &mut self.state.showing.comments;
        // not a repair: a step longer than the machine's word is a step to the end.
        let at = list.stepped(isize::try_from(by).unwrap_or(isize::MAX))?;
        if let Some(command) = list.press(at, extends, false) {
            self.dispatch_to_the_shown(command);
        }
        self.owe_the_comments();
        self.settle();
        Some(at)
    }

    /// `which` done to the chosen comments.
    pub fn comments_act(&mut self, which: CommentActKind) {
        in_a_window::act(self, which.act());
        self.owe_the_comments();
        self.settle();
    }

    /// The box of the comment the keyboard is on.
    pub fn comments_open(&mut self) {
        in_a_window::open(self);
        self.settle();
    }

    /// The outline of the comment just gone to, for as long as it is ringed.
    ///
    /// # Errors
    ///
    /// [`Status::NoAnswer`] at every other time.
    pub fn comment_ring(&self) -> Result<[f32; 8], Status> {
        in_a_window::ring(&self.state).ok_or(Status::NoAnswer)
    }

    /// Why the list is empty, once that is known.
    pub(super) fn why_no_comments(&self) -> Option<&'static str> {
        (self.state.showing.comments.is_empty() == Some(true))
            .then(|| Tab::Comments.nothing())
            .flatten()
    }
}

/// The chosen rows of `list`, those next to each other together.
fn runs(list: &comment_list::CommentList) -> Vec<Run> {
    let rows = match (list.chosen(), list.current()) {
        (0, _) => 0..0,
        (1, Some(at)) if list.is_chosen(at) => at..at.saturating_add(1),
        _ => 0..list.rows().len(),
    };
    let mut runs: Vec<Run> = Vec::new();
    for row in rows.filter(|&row| list.is_chosen(row)) {
        match runs.last_mut() {
            Some(run) if run.first.saturating_add(run.many) == row => {
                run.many = run.many.saturating_add(1);
            }
            _ => runs.push(Run {
                first: row,
                many: 1,
            }),
        }
    }
    runs
}

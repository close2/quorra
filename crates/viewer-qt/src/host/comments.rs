//! The list of every comment, for Qt (ADR 11378).
//!
//! What it holds, finds and does is [`viewer_host::comment_list`]'s; the widgets are
//! `cpp/comments.cpp`'s, which asks for a row as it draws it.

use viewer_host::comment_list::{self, Act, Row, State, Swatch, in_a_window};
use viewer_host::panel::Tab;

use crate::bridge::ffi::{
    QtCommentAct, QtCommentChange, QtCommentOffer, QtCommentRow, QtComments, QtQuad,
};

use super::Host;

/// The acts in the order their numbers cross.
const ACTS: [Act; 10] = [
    Act::Reply,
    Act::Done,
    Act::Change,
    Act::Delete,
    Act::Decide(State::Accept),
    Act::Decide(State::Reject),
    Act::Colour(Swatch::Yellow),
    Act::Colour(Swatch::Green),
    Act::Colour(Swatch::Blue),
    Act::Colour(Swatch::Red),
];

/// A place in the list as C++ holds it, where -1 is none.
pub(super) fn place(at: Option<usize>) -> i32 {
    at.and_then(|at| i32::try_from(at).ok()).unwrap_or(-1)
}

/// A colour as `QRgb`, opaque; 0 for none.
fn argb([red, green, blue]: [u8; 3]) -> u32 {
    u32::from_be_bytes([0xFF, red, green, blue])
}

impl Host {
    /// Which panel it is.
    #[expect(clippy::unused_self, reason = "the bridge asks the host")]
    pub(crate) fn comments_panel(&self) -> u8 {
        u8::try_from(Tab::Comments.index()).unwrap_or(u8::MAX)
    }

    /// The list brought up to the document while it is seen, and what of it a window shows changed
    /// since it last asked.
    pub(crate) fn comments_look(&mut self) -> bool {
        let changed = in_a_window::attend(self);
        // The ring round the place gone to is drawn with the page's marks.
        self.update.chrome |= changed;
        changed
    }

    /// Whether it is to be looked at again after a while.
    pub(crate) fn comments_want_a_look(&self) -> bool {
        self.state.showing.comments.wants_a_look()
    }

    /// Whether it was put up for a step from comment to comment.
    pub(crate) fn comments_are_stepping(&self) -> bool {
        self.state.showing.comments.is_stepping()
    }

    /// It is no longer seen.
    pub(crate) fn comments_leave(&mut self) {
        self.state.showing.comments.leave();
    }

    /// The list as it stands. `whole`, the rows are counted anew rather than told as changes; `typing`,
    /// the ways to go on with the search come with it.
    pub(crate) fn comments(&mut self, whole: bool, typing: bool) -> QtComments {
        let reader = self.state.preferences.author_text();
        let list = &mut self.state.showing.comments;
        let changes = list.take_changes();
        let top = place(list.take_top());
        let changes = if whole {
            Vec::new()
        } else {
            changes
                .into_iter()
                .map(|change| QtCommentChange {
                    at: change.at,
                    removed: change.removed,
                    added: change.added,
                })
                .collect()
        };
        let offers = if typing && !list.text().is_empty() {
            list.offers()
        } else {
            Vec::new()
        };
        if let Some(empty) = self.panels_empty.get_mut(Tab::Comments.index()) {
            *empty = list
                .is_empty()
                .filter(|empty| *empty)
                .and_then(|_| Tab::Comments.nothing());
        }
        let acts = list.acts(&self.state.viewer, &reader);
        QtComments {
            changes,
            rows: list.rows().len(),
            top,
            current: place(list.current()),
            many: list.chosen(),
            status: list.status(),
            pinned: list.is_pinned(),
            pales: list.pales(),
            text: list.text().to_owned(),
            offers: offers
                .into_iter()
                .map(|offer| QtCommentOffer {
                    label: offer.label,
                    text: offer.text,
                })
                .collect(),
            acts: acts
                .iter()
                .map(|shown| QtCommentAct {
                    which: ACTS
                        .iter()
                        .position(|act| *act == shown.act)
                        .and_then(|at| u8::try_from(at).ok())
                        .unwrap_or(u8::MAX),
                    label: shown.act.label().to_owned(),
                    // not a repair: an act that can be done says what it will do.
                    tip: shown.dimmed.unwrap_or(shown.act.tip()).to_owned(),
                    colour: match shown.act {
                        Act::Colour(swatch) => argb(swatch.shown()),
                        _ => 0,
                    },
                    tick: shown.on.is_some(),
                    on: shown.on == Some(true),
                    dimmed: shown.dimmed.is_some(),
                })
                .collect(),
        }
    }

    /// The words round the list that do not change: the search's hint, the pin and its tip, the other
    /// switch and its tip.
    #[expect(clippy::unused_self, reason = "the bridge asks the host")]
    pub(crate) fn comments_words(&self) -> Vec<String> {
        [
            comment_list::SEARCH_HINT,
            comment_list::PIN,
            comment_list::PIN_TIP,
            comment_list::PALE,
            comment_list::PALE_TIP,
        ]
        .map(str::to_owned)
        .into()
    }

    /// One row, asked for as it is drawn.
    pub(crate) fn comment_row(&self, at: usize) -> QtCommentRow {
        let list = &self.state.showing.comments;
        match list.row(&self.state.viewer, at) {
            None => QtCommentRow::default(),
            Some(Row::Heading(page)) => QtCommentRow {
                heading: true,
                spoken: page.clone(),
                head: page,
                ..QtCommentRow::default()
            },
            Some(Row::Comment(entry)) => QtCommentRow {
                heading: false,
                chosen: list.is_chosen(at),
                colour: entry.colour.map_or(0, argb),
                head: entry.head.clone(),
                words: entry.words.clone(),
                marked: entry.marked.clone(),
                said: entry.said_of_it(),
                spoken: entry.spoken.clone(),
            },
        }
    }

    /// The rows a person chose, and the one the keyboard is on.
    pub(crate) fn comments_choose(&mut self, rows: &[u32]) {
        let rows: Vec<usize> = rows
            .iter()
            .filter_map(|&row| usize::try_from(row).ok())
            .collect();
        let current = match rows.as_slice() {
            [one] => Some(*one),
            _ => self.state.showing.comments.current(),
        };
        in_a_window::choose(self, &rows, current);
    }

    /// The keyboard goes `by` comments on, choosing all between where it `extends`. The row it is on.
    pub(crate) fn comments_step(&mut self, by: i32, extends: bool) -> i32 {
        let list = &mut self.state.showing.comments;
        // not a repair: a step longer than the machine's word is a step to the end.
        let Some(at) = list.stepped(isize::try_from(by).unwrap_or(isize::MAX)) else {
            return -1;
        };
        if let Some(command) = list.press(at, extends, false) {
            self.dispatch(command);
        }
        place(Some(at))
    }

    /// What is typed over the list.
    pub(crate) fn comments_seek(&mut self, text: &str) {
        in_a_window::seek(self, text);
    }

    /// The switch that holds the list still.
    pub(crate) fn comments_pin(&mut self, on: bool) {
        self.state.showing.comments.pin(on);
    }

    /// The switch *Pale on the page*.
    pub(crate) fn comments_pale(&mut self, on: bool) {
        in_a_window::switch_pale(self, on);
    }

    /// The act of this number, done to what is chosen.
    pub(crate) fn comments_act(&mut self, which: u8) {
        if let Some(act) = ACTS.get(usize::from(which)) {
            in_a_window::act(self, *act);
            self.mind_the_popups();
        }
    }

    /// Enter on a row: the comment's box.
    pub(crate) fn comments_open(&mut self) {
        in_a_window::open(self);
        self.mind_the_popups();
    }

    /// The ring round the comment gone to.
    pub(super) fn comment_ring(&self) -> Option<QtQuad> {
        in_a_window::ring(&self.state).map(super::quad)
    }
}

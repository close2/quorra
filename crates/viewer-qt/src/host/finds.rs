//! The number beside the words in the find bar, and the list of every find, for Qt (ADR 11481).
//!
//! What it holds and says is [`viewer_host::find_list`]'s; the widgets are `cpp/finds.cpp`'s, which asks
//! for a row as it draws it.

use viewer_core::Matching;
use viewer_host::WindowAct;
use viewer_host::find_list::{self, Row, in_a_window};
use viewer_host::panel::Tab;

use crate::bridge::ffi::{QtCommentChange, QtFindRow, QtFinds};

use super::Host;
use super::comments::place;

impl Host {
    /// Which panel it is.
    #[expect(clippy::unused_self, reason = "the bridge asks the host")]
    pub(crate) fn finds_panel(&self) -> u8 {
        u8::try_from(Tab::Finds.index()).unwrap_or(u8::MAX)
    }

    /// The names of the two switches and of the way to the list, each before its tip.
    #[expect(clippy::unused_self, reason = "the bridge asks the host")]
    pub(crate) fn finds_words(&self) -> Vec<String> {
        [
            find_list::WHOLE_WORDS,
            find_list::WHOLE_WORDS_TIP,
            find_list::SAME_CAPITALS,
            find_list::SAME_CAPITALS_TIP,
            find_list::LIST,
            find_list::LIST_TIP,
        ]
        .map(str::to_owned)
        .into()
    }

    /// Whether there is something in the bar, or something found is still to be let go.
    pub(crate) fn finds_asked(&self) -> bool {
        !self.state.needle.is_empty() || !self.finds_beside().is_empty()
    }

    /// The finds brought up to the words in the bar and the document in front.
    pub(crate) fn finds_look(&mut self) -> bool {
        in_a_window::attend(self)
    }

    /// Whether they are to be looked at again after a while.
    pub(crate) fn finds_want_a_look(&self) -> bool {
        self.state.showing.finds.wants_a_look()
    }

    /// What stands beside the words in the bar.
    pub(crate) fn finds_beside(&self) -> String {
        self.state.showing.finds.beside_the_words()
    }

    /// The list as it stands. `whole`, the rows are counted anew rather than told as changes.
    pub(crate) fn finds(&mut self, whole: bool) -> QtFinds {
        let list = &mut self.state.showing.finds;
        let mut changes = list.take_changes();
        if whole {
            changes.clear();
        }
        QtFinds {
            changes: changes
                .into_iter()
                .map(|change| QtCommentChange {
                    at: change.at,
                    removed: change.removed,
                    added: change.added,
                })
                .collect(),
            rows: list.rows().len(),
            top: place(list.take_top()),
            current: place(list.current()),
            status: list.status(),
            last_line: list.last_line(&self.state.viewer),
        }
    }

    /// One row, asked for as it is drawn.
    pub(crate) fn find_row(&self, at: usize) -> QtFindRow {
        match self.state.showing.finds.row(&self.state.viewer, at) {
            None => QtFindRow::default(),
            Some(Row::Heading(page)) => QtFindRow {
                heading: true,
                spoken: page.clone(),
                before: page,
                ..QtFindRow::default()
            },
            Some(Row::Find(shown)) => QtFindRow {
                heading: false,
                before: shown.before,
                found: shown.found,
                after: shown.after,
                spoken: shown.spoken,
            },
        }
    }

    /// The page goes to the find in this row.
    pub(crate) fn finds_choose(&mut self, at: usize) {
        in_a_window::choose(self, at);
    }

    /// The keyboard goes `by` finds on, and the page with it. The row it is on.
    pub(crate) fn finds_step(&mut self, by: i32) -> i32 {
        // not a repair: a step longer than the machine's word is a step to the end.
        place(in_a_window::step(
            self,
            isize::try_from(by).unwrap_or(isize::MAX),
        ))
    }

    /// The row the keyboard comes into the list at: the find a person is on, or the first.
    pub(crate) fn finds_entrance(&self) -> i32 {
        place(self.state.showing.finds.stepped(0))
    }

    /// The two switches beside the words.
    pub(crate) fn finds_match(&mut self, whole_words: bool, same_capitals: bool) {
        in_a_window::match_as(
            self,
            Matching {
                whole_words,
                same_capitals,
            },
        );
        self.update.chrome = true;
    }

    /// The panel with the list is asked for.
    pub(crate) fn finds_show(&mut self) {
        self.window_act(WindowAct::ShowPanel(Tab::Finds));
    }

    /// Why the list has nothing in it, or nothing where it has something.
    pub(super) fn why_no_finds(&self) -> String {
        let list = &self.state.showing.finds;
        if list.is_empty() == Some(true) {
            list.status()
        } else {
            String::new()
        }
    }
}

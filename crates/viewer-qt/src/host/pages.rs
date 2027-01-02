//! The list of pages, as a person chooses in it: what was pressed, told to
//! [`viewer_host::page_choice`], and what is chosen, for the widget to show (ADR 11705).

use viewer_host::Modifiers;
use viewer_host::page_choice::{Came, Rows, in_a_window};

use super::Host;
use crate::keys;

/// What [`Host::page_key`] answers, which `page_list.cpp` reads: the key is not the list's.
const NOT_THE_LIST_S: u8 = 0;
/// It was the list's.
const THE_LIST_S: u8 = 1;
/// It was, and the keyboard goes back to the page.
const BACK_TO_THE_PAGE: u8 = 2;

impl Host {
    /// Page `index` was pressed with these keys held.
    pub(crate) fn page_pressed(&mut self, index: usize, shift: bool, ctrl: bool) {
        in_a_window::press(self, index, held(shift, ctrl));
    }

    /// The button came up; `dragged` where it had moved away meanwhile.
    pub(crate) fn page_released(&mut self, dragged: bool) {
        in_a_window::release(self, dragged);
    }

    /// A rectangle touches `pages` now, and it is finished where it `ends`.
    pub(crate) fn pages_round(&mut self, pages: &[usize], shift: bool, ctrl: bool, ends: bool) {
        in_a_window::round(self, Some(pages), held(shift, ctrl));
        if ends {
            in_a_window::round(self, None, held(shift, ctrl));
        }
    }

    /// A key was pressed in the list, whose pages stand `across` beside one another with `down` rows in
    /// sight.
    pub(crate) fn page_key(
        &mut self,
        code: u32,
        shift: bool,
        ctrl: bool,
        alt: bool,
        across: usize,
        down: usize,
    ) -> u8 {
        let Some(key) = keys::stated(code) else {
            return NOT_THE_LIST_S;
        };
        let held = Modifiers {
            shift: shift || keys::shifted_by_name(code),
            ctrl,
            alt,
        };
        match in_a_window::key(self, key, held, Rows { across, down }) {
            Came::NotHere => NOT_THE_LIST_S,
            Came::Here | Came::Show(_) => THE_LIST_S,
            Came::Read(_) | Came::Leave => BACK_TO_THE_PAGE,
        }
    }

    /// The list came on the screen, or went from it.
    pub(crate) fn pages_seen(&mut self, seen: bool) {
        in_a_window::choice(&mut self.state).seen(seen);
    }

    /// The chosen pages, from the first to the last.
    pub(crate) fn pages_chosen(&self) -> Vec<usize> {
        self.state.showing.choice.chosen().collect()
    }

    /// The page the keyboard is on in the list, or -1.
    pub(crate) fn page_at(&self) -> i32 {
        self.state
            .showing
            .choice
            .at()
            .and_then(|at| i32::try_from(at).ok())
            .unwrap_or(-1)
    }

    /// How many pages are chosen, in words, or nothing where the line under the list has nothing to say.
    pub(crate) fn pages_say(&self) -> String {
        self.state.showing.choice.says().unwrap_or_default()
    }

    /// The list is about to be filled: whether its pages are another document's than before.
    pub(crate) fn pages_are_another_s(&mut self) -> bool {
        // What is chosen is told how many pages there are.
        let _ = in_a_window::choice(&mut self.state);
        let document = self.state.documents.focused();
        self.pages_of.replace(document) != Some(document)
    }
}

/// Two keys held, which are those a press reads.
const fn held(shift: bool, ctrl: bool) -> Modifiers {
    Modifiers {
        shift,
        ctrl,
        alt: false,
    }
}

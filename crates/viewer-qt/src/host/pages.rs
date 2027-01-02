//! The list of pages, as a person chooses in it: what was pressed, told to
//! [`viewer_host::page_choice`], and what is chosen, for the widget to show (ADR 11705).

use viewer_host::page_choice::{Came, DropAt, Rows, edge_scroll, in_a_window};
use viewer_host::{Modifiers, page_grid, page_pictures};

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

    /// The chosen pages are dragged, and would stand beside page `index`, `behind` it or before it; nowhere
    /// where that is less than nought. How many they are.
    pub(crate) fn pages_dragged(&mut self, index: i32, behind: bool) -> usize {
        let at = usize::try_from(index)
            .ok()
            .map(|page| DropAt { page, behind });
        in_a_window::drag(self, at)
    }

    /// How far the list scrolls on with pages held at `y` of its `height`.
    #[expect(clippy::unused_self, reason = "the bridge asks the host")]
    pub(crate) fn pages_scroll(&self, y: f32, height: f32) -> i32 {
        whole(edge_scroll(y, height))
    }

    /// The pages that are cut, which are drawn paler.
    pub(crate) fn pages_cut(&self) -> Vec<usize> {
        self.state.showing.choice.cut().collect()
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
            Came::Here | Came::Show(_) | Came::Do(_) => THE_LIST_S,
            Came::Read(_) | Came::Leave => BACK_TO_THE_PAGE,
        }
    }

    /// The list came on the screen, or went from it.
    pub(crate) fn pages_seen(&mut self, seen: bool) {
        page_grid::seen(self, seen);
    }

    /// The second of two presses at once: whether the grid gives its place to that page.
    pub(crate) fn page_pressed_twice(&mut self, index: usize, shift: bool, ctrl: bool) -> bool {
        page_grid::press_twice(self, index, held(shift, ctrl))
    }

    /// Whether the list stands in the document's place.
    pub(crate) fn grid_is_open(&self) -> bool {
        // A presentation shows the page, and leaves the grid for after it.
        self.state.showing.grid.is_open() && self.state.presenting.chrome().other_windows
    }

    fn side(&self) -> f32 {
        page_grid::side(self.state.showing.grid, self.state.grid_size)
    }

    /// The longer side of a page, in logical pixels.
    pub(crate) fn pages_side(&self) -> i32 {
        whole(self.side())
    }

    /// The least and the most of it in the grid.
    #[expect(clippy::unused_self, reason = "the bridge asks the host")]
    pub(crate) fn grid_sizes(&self) -> Vec<i32> {
        vec![whole(page_grid::LEAST), whole(page_grid::MOST)]
    }

    /// What its slider is called.
    #[expect(clippy::unused_self, reason = "the bridge asks the host")]
    pub(crate) fn grid_size_called(&self) -> String {
        page_grid::SIZE_OF_THE_PICTURES.to_owned()
    }

    /// The edge of the side panel was pressed twice.
    pub(crate) fn grid_opens(&mut self) {
        page_grid::give(self, true);
    }

    /// The slider was moved.
    pub(crate) fn grid_size(&mut self, side: f32) {
        page_grid::size(self, side);
    }

    /// One step larger or smaller, where the grid is open: whether it is.
    pub(crate) fn grid_step(&mut self, larger: bool) -> bool {
        page_grid::step(self, larger)
    }

    /// The pages from `first` to the one before `behind` are in sight: those of which there is another
    /// picture.
    pub(crate) fn pages_look(&mut self, first: usize, behind: usize, scale: f32) -> Vec<usize> {
        let side = self.side();
        page_pictures::attend_in(self, first..behind, side, scale)
    }

    /// Whether to look again after a while.
    pub(crate) fn pages_want_a_look(&self) -> bool {
        self.state.page_pictures.wants_a_look() || !self.state.presented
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

/// A length in whole logical pixels.
#[expect(
    clippy::cast_possible_truncation,
    reason = "a length of a few hundred pixels"
)]
fn whole(length: f32) -> i32 {
    length.round() as i32
}

/// Two keys held, which are those a press reads.
const fn held(shift: bool, ctrl: bool) -> Modifiers {
    Modifiers {
        shift,
        ctrl,
        alt: false,
    }
}

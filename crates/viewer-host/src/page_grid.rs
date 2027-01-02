//! The list of pages and its grid: one thing in two sizes (ADR 11748).
//!
//! The grid is the side panel's list of pages given the document's place, with its pictures larger and as many
//! beside one another as there is room for. What is chosen, where it is scrolled to and what a key does are the
//! list's. Going back to reading gives the page its place again.
//!
//! Whether it is open belongs to a document: another one that is opened, or turned to, is read first. How large
//! the pictures are is the window's.

use crate::native_window::NativeWindow;

/// The longer side of a page in the list, in logical pixels.
pub const IN_THE_LIST: f32 = 140.0;

/// The smallest the slider goes: what a page is about can be told by its layout still.
pub const LEAST: f32 = 96.0;

/// The largest: a page of text can be read.
pub const MOST: f32 = 640.0;

/// What one press of a key or one notch of the wheel makes them larger or smaller by.
pub const STEP: f32 = 1.25;

/// How near the side panel's edge a double click on it is, in logical pixels, where a toolkit does not say.
pub const AT_THE_EDGE: f32 = 5.0;

/// What the slider is called for a screen reader, and as its tip.
pub const SIZE_OF_THE_PICTURES: &str = "Size of the pages";

/// Where the list of pages stands.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Stands {
    /// In the side panel, beside the page.
    #[default]
    InThePanel,
    /// In the document's place: it is the grid.
    InThePagesPlace,
}

impl Stands {
    /// Whether it is the grid.
    #[must_use]
    pub const fn is_open(self) -> bool {
        matches!(self, Self::InThePagesPlace)
    }
}

/// How large the grid's pictures are in one window.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GridSize(f32);

impl Default for GridSize {
    fn default() -> Self {
        Self(200.0)
    }
}

impl GridSize {
    /// The longer side of a page in the grid, in logical pixels.
    #[must_use]
    pub const fn side(self) -> f32 {
        self.0
    }

    /// The slider was moved to `side`.
    pub const fn set(&mut self, side: f32) {
        // not a repair: a slider states a place between its two ends, and a caller's other number means the
        // nearer of them.
        if side.is_finite() {
            self.0 = side.clamp(LEAST, MOST);
        }
    }

    /// One step larger, or smaller.
    pub fn step(&mut self, larger: bool) {
        self.set(if larger { self.0 * STEP } else { self.0 / STEP });
    }
}

/// How long the longer side of a page is where the list stands now, in logical pixels.
#[must_use]
pub const fn side(stands: Stands, size: GridSize) -> f32 {
    if stands.is_open() {
        size.side()
    } else {
        IN_THE_LIST
    }
}

/// *All Pages*: the grid in the document's place, or the page again where it has that already.
pub fn all_pages<W: NativeWindow + ?Sized>(window: &mut W) {
    let open = !window.state().showing.grid.is_open();
    give(window, open);
}

/// The list of pages has the document's place from now on, or the page has.
pub fn give<W: NativeWindow + ?Sized>(window: &mut W, open: bool) {
    let state = window.state_mut();
    // A document nobody can see the pages of yet has no grid.
    if state.showing.grid.is_open() == open || (open && state.waits_for_its_document()) {
        return;
    }
    state.showing.grid = if open {
        Stands::InThePagesPlace
    } else {
        Stands::InThePanel
    };
    window.show_the_grid();
}

/// The list or the grid came on the screen, or went from it: put away, it does nothing and draws nothing, and
/// the page has its place again.
pub fn seen<W: NativeWindow + ?Sized>(window: &mut W, seen: bool) {
    let state = window.state_mut();
    crate::page_choice::in_a_window::choice(state).seen(seen);
    if !seen {
        state.page_pictures.leave();
        give(window, false);
    }
}

/// The pictures of the grid are `side` logical pixels large from now on.
pub fn size<W: NativeWindow + ?Sized>(window: &mut W, side: f32) {
    let state = window.state_mut();
    let before = state.grid_size;
    state.grid_size.set(side);
    if state.grid_size != before {
        window.show_the_grid();
    }
}

/// One step larger or smaller, where the grid is open: whether it is.
pub fn step<W: NativeWindow + ?Sized>(window: &mut W, larger: bool) -> bool {
    let state = window.state_mut();
    if !state.showing.grid.is_open() {
        return false;
    }
    let mut to = state.grid_size;
    to.step(larger);
    size(window, to.side());
    true
}

/// A page of the grid was pressed twice: it is shown, and the document has its place again. In the list the
/// second press is a press.
pub fn press_twice<W: NativeWindow + ?Sized>(
    window: &mut W,
    page: usize,
    held: crate::Modifiers,
) -> bool {
    crate::page_choice::in_a_window::press(window, page, held);
    let goes = window.state().showing.grid.is_open() && held == crate::Modifiers::NONE;
    if goes {
        crate::page_choice::in_a_window::release(window, false);
        give(window, false);
    }
    goes
}

/// `command` as it is meant here: for the chosen pages where it is one about pages, and where the grid is open a
/// larger or smaller page is a larger or smaller picture, which is done already.
pub fn aimed<W: NativeWindow + ?Sized>(
    window: &mut W,
    command: viewer_core::Command,
) -> Option<viewer_core::Command> {
    use viewer_core::{Command, Zoom};

    let larger = match command {
        Command::Zoom { zoom: Zoom::In, .. } => Some(true),
        Command::Zoom {
            zoom: Zoom::Out, ..
        } => Some(false),
        _ => None,
    };
    if larger.is_some_and(|larger| step(window, larger)) {
        return None;
    }
    Some(window.state().showing.choice.aimed(command))
}

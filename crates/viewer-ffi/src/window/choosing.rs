//! Choosing pages in the list a caller draws of them (ADR 11705). The rules are
//! [`viewer_host::page_choice`]'s, as in the windows of this project.

use viewer_host::page_choice::{Came, Rows, in_a_window};

use super::Window;
use crate::Status;

/// Whose a key in the list was: `QUORRA_CAME_*`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum CameKind {
    /// Not the list's: it keeps the meaning it has over the page.
    NotHere = 0,
    /// The list's.
    Here = 1,
    /// The list's, and the keyboard goes back to the page.
    BackToThePage = 2,
}

/// The choice as a caller draws it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Chosen {
    /// The page the keyboard is on.
    pub at: Option<usize>,
    /// How many are chosen.
    pub count: usize,
    /// Another number whenever what is to be drawn of the choice is another.
    pub times: u64,
}

const fn held(shift: bool, ctrl: bool) -> viewer_host::Modifiers {
    viewer_host::Modifiers {
        shift,
        ctrl,
        alt: false,
    }
}

impl Window {
    fn is_a_page(&mut self, page: usize) -> Result<(), Status> {
        if page < in_a_window::choice(&mut self.state).pages() {
            Ok(())
        } else {
            Err(Status::OutOfRange)
        }
    }

    /// The button went down on `page` with these keys held.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] past the last page.
    pub fn press_a_page(&mut self, page: usize, shift: bool, ctrl: bool) -> Result<(), Status> {
        self.is_a_page(page)?;
        in_a_window::press(self, page, held(shift, ctrl));
        self.settle();
        Ok(())
    }

    /// It came up; `dragged` where it had moved away meanwhile.
    pub fn release_the_page(&mut self, dragged: bool) {
        in_a_window::release(self, dragged);
        self.settle();
    }

    /// A rectangle touches `pages` now, and is finished where it `ends`.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] where one of them is past the last page, and nothing is chosen.
    pub fn round_the_pages(
        &mut self,
        pages: &[usize],
        shift: bool,
        ctrl: bool,
        ends: bool,
    ) -> Result<(), Status> {
        for page in pages {
            self.is_a_page(*page)?;
        }
        in_a_window::round(self, Some(pages), held(shift, ctrl));
        if ends {
            in_a_window::round(self, None, held(shift, ctrl));
        }
        self.settle();
        Ok(())
    }

    /// `key` went down in the list, whose pages stand as `rows` says.
    pub fn key_in_the_pages(
        &mut self,
        key: viewer_host::Key,
        shift: bool,
        ctrl: bool,
        rows: Rows,
    ) -> CameKind {
        let came = in_a_window::key(self, key, held(shift, ctrl), rows);
        self.settle();
        match came {
            Came::NotHere => CameKind::NotHere,
            Came::Here | Came::Show(_) => CameKind::Here,
            Came::Read(_) | Came::Leave => CameKind::BackToThePage,
        }
    }

    /// The list came on the screen, or went from it. A choice nobody sees does nothing.
    pub fn pages_seen(&mut self, seen: bool) {
        in_a_window::choice(&mut self.state).seen(seen);
    }

    /// Whether `page` is chosen.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] past the last page.
    pub fn page_is_chosen(&self, page: usize) -> Result<bool, Status> {
        let choice = &self.state.showing.choice;
        (page < choice.pages())
            .then(|| choice.is_chosen(page))
            .ok_or(Status::OutOfRange)
    }

    /// The choice as a caller draws it, told first how many pages there are.
    pub fn pages_chosen(&mut self) -> Chosen {
        let choice = in_a_window::choice(&mut self.state);
        Chosen {
            at: choice.at(),
            count: choice.len(),
            times: choice.times(),
        }
    }

    /// What stands under the list: how many are chosen, where it is more than one.
    #[must_use]
    pub fn pages_say(&self) -> Option<String> {
        self.state.showing.choice.says()
    }
}

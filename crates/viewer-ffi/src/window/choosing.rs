//! Choosing pages in the list a caller draws of them (ADR 11705). The rules are
//! [`viewer_host::page_choice`]'s, as in the windows of this project.

use std::time::Duration;

use viewer_host::native_window::NativeWindow as _;
use viewer_host::page_choice::{Came, DropAt, Rows, in_a_window};
use viewer_host::{page_grid, page_pictures};

use super::Window;
use crate::Status;
use crate::answers::Miniature;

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

    /// The chosen pages are dragged, and would stand beside `page` if they were let go now, `behind` it or
    /// before it; nowhere where it is past the last one. How many they are: none where Escape was pressed
    /// since, or the press chose nothing (ADR 11749).
    pub fn drag_the_pages(&mut self, page: usize, behind: bool) -> usize {
        let many = in_a_window::drag(self, Some(DropAt { page, behind }));
        self.settle();
        many
    }

    /// Whether `page` is cut and waits to be pasted, and is drawn paler.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] past the last page.
    pub fn page_is_cut(&self, page: usize) -> Result<bool, Status> {
        let choice = &self.state.showing.choice;
        (page < choice.pages())
            .then(|| choice.is_cut(page))
            .ok_or(Status::OutOfRange)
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
        self.key_held_in_the_pages(key, held(shift, ctrl), rows)
    }

    /// The same with Alt held, for the arrows that take the chosen pages along.
    pub fn alt_key_in_the_pages(&mut self, key: viewer_host::Key, rows: Rows) -> CameKind {
        let alt = viewer_host::Modifiers {
            alt: true,
            ..viewer_host::Modifiers::NONE
        };
        self.key_held_in_the_pages(key, alt, rows)
    }

    fn key_held_in_the_pages(
        &mut self,
        key: viewer_host::Key,
        held: viewer_host::Modifiers,
        rows: Rows,
    ) -> CameKind {
        let came = in_a_window::key(self, key, held, rows);
        self.settle();
        match came {
            Came::NotHere => CameKind::NotHere,
            Came::Here | Came::Show(_) | Came::Do(_) => CameKind::Here,
            Came::Read(_) | Came::Leave => CameKind::BackToThePage,
        }
    }

    /// The list came on the screen, or went from it. A choice nobody sees does nothing.
    pub fn pages_seen(&mut self, seen: bool) {
        page_grid::seen(self, seen);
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

    /// The button went down on `page` for the second time at once. Whether that was the grid's way back to the
    /// page, which is shown then.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] past the last page.
    pub fn press_a_page_twice(
        &mut self,
        page: usize,
        shift: bool,
        ctrl: bool,
    ) -> Result<bool, Status> {
        self.is_a_page(page)?;
        let goes = page_grid::press_twice(self, page, held(shift, ctrl));
        self.settle();
        Ok(goes)
    }

    /// Whether the list of pages has the document's place, and how long the longer side of a page in it is
    /// now, in logical pixels (ADR 11748).
    #[must_use]
    pub fn grid(&self) -> (bool, f32) {
        let stands = self.state.showing.grid;
        (
            stands.is_open(),
            page_grid::side(stands, self.state.grid_size),
        )
    }

    /// What *All Pages* asks of the caller: 1 for the grid, 0 for the page.
    pub(super) const fn grid_wanted(&self) -> f32 {
        if self.state.showing.grid.is_open() {
            0.0
        } else {
            1.0
        }
    }

    /// The list of pages has the document's place from now on, or the page has.
    pub fn give_the_grid(&mut self, open: bool) {
        page_grid::give(self, open);
        self.settle();
    }

    /// The pages of the grid are `side` logical pixels large from now on, as far as that is between the two
    /// ends of its slider.
    pub fn size_the_grid(&mut self, side: f32) {
        page_grid::size(self, side);
    }

    /// The caller shows the `count` pages from `first` on, on a screen of `scale` pixels to a logical one:
    /// those of them of which there is another picture than was, and after how long the caller is to say so
    /// again though nothing moved (ADR 11747).
    pub fn pages_in_sight(
        &mut self,
        first: usize,
        count: usize,
        scale: f32,
    ) -> (Vec<usize>, Option<Duration>) {
        let pages = in_a_window::choice(&mut self.state).pages();
        let in_sight = first.min(pages)..first.saturating_add(count).min(pages);
        let (_, side) = self.grid();
        let mut came = page_pictures::attend_in(self, in_sight.clone(), side, scale);
        came.retain(|page| in_sight.contains(page));
        // Before the page is on the screen nothing is drawn, and the caller asks again.
        let again = !self.state().presented || self.state.page_pictures.wants_a_look();
        (came, again.then_some(page_pictures::LOOK))
    }

    /// The small picture of `page` as it is now.
    ///
    /// # Errors
    ///
    /// [`Status::NoAnswer`] while there is none, and where there will be none.
    pub fn page_picture(&self, page: usize) -> Result<Miniature, Status> {
        let picture = self
            .state
            .page_pictures
            .picture(page)
            .ok_or(Status::NoAnswer)?;
        Ok(Miniature::of(picture.image()))
    }

    /// What stands under the list: how many are chosen, where it is more than one.
    #[must_use]
    pub fn pages_say(&self) -> Option<String> {
        self.state.showing.choice.says()
    }
}

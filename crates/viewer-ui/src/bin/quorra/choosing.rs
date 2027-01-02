//! Choosing pages in the list of them (ADR 11705).
//!
//! The rules are [`viewer_host::page_choice`]'s, as in every other window; here is what this window's own list
//! hears, since no toolkit draws it.

use std::time::{Duration, Instant};

use viewer_core::{Command, DocumentId, PageTarget};
use viewer_host::list_dialogue::{ListAnswer, ListOf};
use viewer_host::page_choice::in_a_window::{NOT_LOOKED_AT, OTHERS_NOW, by_name};
use viewer_host::page_choice::looking::{LookFor, Looking};
use viewer_host::page_choice::{
    Came, EDGE_EVERY, PageChoice, PagesByName, WhichOnes, pages_chosen,
};
use viewer_host::page_grid::Stands;
use viewer_host::{Key, Modifiers};

use crate::app::App;

/// How far the pointer moves with the button down before the press is a drag, in logical pixels.
const A_DRAG: f32 = 6.0;

/// How soon a second press on a page belongs to the first.
const AT_ONCE: Duration = Duration::from_millis(400);

/// The button held down in the list of pages.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Held {
    /// The page it went down on, where it did not go down beside one.
    on: Option<usize>,
    /// The page beside which it did.
    beside: Option<usize>,
    /// Where that was, in device pixels of the panel.
    at: (f32, f32),
    /// The same in the whole list, whatever it is scrolled to since.
    from: (f32, f32),
    /// It has moved away since.
    moved: bool,
    /// It went down on the slider for the size of the grid's pages.
    sizes: bool,
}

impl Held {
    /// A press beside `page`, or beside none.
    const fn beside(page: Option<usize>, at: (f32, f32), from: (f32, f32)) -> Self {
        Self {
            on: None,
            beside: page,
            at,
            from,
            moved: false,
            sizes: false,
        }
    }
}

impl App {
    fn held_keys(&self) -> Modifiers {
        Modifiers {
            shift: self.shift,
            ctrl: self.control,
            alt: self.alt,
        }
    }

    /// The choice in the document in front, told how many pages there are.
    fn choice_now(&mut self) -> &mut PageChoice {
        let viewer_core::Answer::Count(count) = self.viewer.query(viewer_core::Query::PageCount)
        else {
            return &mut self.choice;
        };
        let front = match self.viewer.query(viewer_core::Query::CurrentPage) {
            viewer_core::Answer::Page { index, .. } => index,
            _ => 0,
        };
        self.choice.of(count, front);
        self.choice.seen(self.panel.shows_pages());
        &mut self.choice
    }

    /// `command` for the chosen pages, where it is one about pages.
    ///
    /// Where the grid is open a larger or smaller page is a larger or smaller picture, which is done already.
    pub(crate) fn for_the_chosen(&mut self, command: Command) -> Option<Command> {
        if let Command::Zoom { zoom, .. } = &command {
            let larger = match zoom {
                viewer_core::Zoom::In => Some(true),
                viewer_core::Zoom::Out => Some(false),
                _ => None,
            };
            if larger.is_some_and(|larger| self.step_the_grid(larger)) {
                return None;
            }
        }
        Some(self.choice_now().aimed(command))
    }

    /// The list of pages has the document's place from now on, or the page has (ADR 11748).
    pub(crate) fn give_the_pages_their_place(&mut self, open: bool) {
        if self.grid.is_open() == open {
            return;
        }
        if open {
            self.panel_before = self.panel.shown;
            self.panel.show(viewer_host::Tab::Pages);
            self.panel.take_the_keyboard();
            self.grid = Stands::InThePagesPlace;
        } else {
            self.grid = Stands::InThePanel;
            self.panel.shown = self.panel_before;
            self.panel.leave_the_keyboard();
        }
        self.stand_the_grid();
        self.resize_page();
        self.bring_the_page_into_sight();
    }

    /// The side panel comes, or goes. The grid goes back into it.
    pub(crate) fn panel_or_none(&mut self) {
        if self.grid.is_open() {
            self.give_the_pages_their_place(false);
            self.panel.shown = true;
        } else {
            self.panel.toggle();
        }
        self.resize_page();
    }

    /// Tells the panel where the list of pages stands, and how large.
    pub(crate) fn stand_the_grid(&mut self) {
        if self.grid.is_open() && !self.panel.shows_pages() {
            // Another tab was turned to, or the panel was put away: the page has its place again.
            self.grid = Stands::InThePanel;
            self.panel.stand_the_grid(None);
            self.resize_page();
            return;
        }
        let side = self.grid_size.side();
        let open = self.window().filter(|_| self.grid.is_open());
        #[expect(
            clippy::cast_precision_loss,
            reason = "a window's width in pixels, which is thousands"
        )]
        let grid =
            open.map(|(width, _, scale)| (self.page_width(width) as f32 / scale.max(0.01), side));
        self.panel.stand_the_grid(grid);
    }

    fn bring_the_page_into_sight(&mut self) {
        if let (Some(at), Some((height, scale))) = (self.choice_now().at(), self.panel_extent())
            && self.panel.shows_pages()
        {
            let mut panel = std::mem::take(&mut self.panel);
            panel.into_sight(at, self.content(&[]), height, scale);
            self.panel = panel;
        }
        self.redraw();
    }

    /// The grid's pages are `side` logical pixels large from now on.
    pub(crate) fn size_the_grid(&mut self, side: f32) {
        self.grid_size.set(side);
        self.stand_the_grid();
        self.bring_the_page_into_sight();
    }

    /// One step larger or smaller, where the grid is open: whether it is.
    pub(crate) fn step_the_grid(&mut self, larger: bool) -> bool {
        if self.grid.is_open() {
            let mut to = self.grid_size;
            to.step(larger);
            self.size_the_grid(to.side());
        }
        self.grid.is_open()
    }

    /// The pictures of the pages in sight, brought up to the list before a frame is drawn: whether another one
    /// came.
    pub(crate) fn mind_the_pages(&mut self, height: u32, scale: f32) -> bool {
        if self.lists_due || !self.panel.shows_pages() {
            return false;
        }
        let in_sight = self.panel.pages_seen(self.page_count, height, scale);
        let busy = self.turning.is_some() || self.viewer.awaits_a_read();
        let (document, side) = (self.documents.focused(), self.panel.page_side());
        let pictures = &mut self.page_pictures;
        let came = pictures.attend(&mut self.viewer, document, in_sight, side, scale, busy);
        !came.is_empty()
    }

    /// Whether a picture of a page is waited for, and when it is looked for again.
    pub(crate) fn look_at_the_pages(&mut self) -> Option<Instant> {
        if !self.page_pictures.wants_a_look() {
            self.pictures_due = None;
            return None;
        }
        let now = Instant::now();
        if self.pictures_due.is_none_or(|due| due <= now) {
            if let Some((height, scale)) = self.panel_extent()
                && self.mind_the_pages(height, scale)
            {
                self.redraw();
            }
            let again = self.page_pictures.wants_a_look();
            self.pictures_due = again
                .then(|| now.checked_add(viewer_host::page_pictures::LOOK))
                .flatten();
        }
        self.pictures_due
    }

    /// The button went down in the panel. Whether that was the second press on its edge, which gives the list of
    /// pages the document's place.
    pub(crate) fn press_the_edge(&mut self) -> bool {
        let scale = self.window().map_or(1.0, |(_, _, scale)| scale);
        #[expect(
            clippy::cast_precision_loss,
            reason = "a panel's width in pixels, which is hundreds"
        )]
        let edge = self.panel.inset(scale) as f32;
        let near = edge - self.in_the_panel().0 <= viewer_host::page_grid::AT_THE_EDGE * scale;
        if self.grid.is_open() || !near {
            self.edge_pressed = None;
            return false;
        }
        let twice = self
            .edge_pressed
            .replace(Instant::now())
            .is_some_and(|then| then.elapsed() < AT_ONCE);
        if twice {
            self.edge_pressed = None;
            self.give_the_pages_their_place(true);
        }
        twice
    }

    /// The button went down in the panel. Whether that was on the list of pages.
    pub(crate) fn press_the_pages(&mut self) -> bool {
        let at = self.in_the_panel();
        let scale = self.window().map_or(1.0, |(_, _, scale)| scale);
        let height = self.panel_extent().map_or(0, |(height, _)| height);
        if let Some(side) = self.panel.size_at(at, false, height, scale) {
            self.page_held = Some(Held {
                sizes: true,
                ..Held::beside(None, at, (0.0, 0.0))
            });
            self.size_the_grid(side);
            return true;
        }
        let Some(mut on) = self.panel.page_at(at, self.content(&[]), scale) else {
            return false;
        };
        if self.lists_due {
            viewer_host::tell!("note: {}", viewer_host::native_window::PANELS_BEHIND);
            return true;
        }
        self.panel.take_the_keyboard();
        let from = self.panel.in_the_list(at, scale);
        let first = self.page_pressed.take().filter(|(_, there, then)| {
            (at.0 - there.0).hypot(at.1 - there.1) <= A_DRAG * scale && then.elapsed() < AT_ONCE
        });
        let twice = first.is_some();
        match first {
            Some((page, ..)) => on.page = page,
            None if on.beside => {}
            None => self.page_pressed = Some((on.page, at, Instant::now())),
        }
        if twice && self.grid.is_open() && self.held_keys() == Modifiers::NONE {
            self.page_pressed = None;
            let choice = self.choice_now();
            let _ = choice.press(on.page, Modifiers::NONE);
            let _ = choice.release(false);
            self.did_to_the_pages(Came::Read(on.page));
            return true;
        }
        self.page_held = Some(Held {
            on: (!on.beside).then_some(on.page),
            ..Held::beside(on.beside.then_some(on.page), at, from)
        });
        if !on.beside {
            let held = self.held_keys();
            let came = self.choice_now().press(on.page, held);
            self.did_to_the_pages(came);
        }
        true
    }

    /// The pointer moved. Whether the button is held in the list of pages.
    pub(crate) fn drag_in_the_pages(&mut self) -> bool {
        let Some(mut pressed) = self.page_held else {
            return false;
        };
        let at = self.in_the_panel();
        let Some((height, scale)) = self.panel_extent() else {
            return true;
        };
        if pressed.sizes {
            if let Some(side) = self.panel.size_at(at, true, height, scale) {
                self.size_the_grid(side);
            }
            return true;
        }
        let far = (at.0 - pressed.at.0).hypot(at.1 - pressed.at.1);
        pressed.moved |= far > A_DRAG * scale;
        self.page_held = Some(pressed);
        if pressed.moved && pressed.on.is_none() {
            let mut panel = std::mem::take(&mut self.panel);
            let round = panel.pages_to(pressed.from, at, self.content(&[]), height, scale);
            self.panel = panel;
            let held = self.held_keys();
            self.choice_now().round(round, held);
            self.redraw();
        } else if pressed.moved {
            self.carry_the_pages();
        }
        true
    }

    /// The pages chosen are where the pointer is: the line stands where they would go.
    fn carry_the_pages(&mut self) {
        let Some((height, scale)) = self.panel_extent() else {
            return;
        };
        let at = self.in_the_panel();
        // The list may have been scrolled since.
        self.page_pressed = None;
        let drop = self.panel.drop_at(at, self.content(&[]), height, scale);
        let many = self.choice_now().drag(drop);
        self.panel.carry((many > 0).then_some(at));
        self.redraw();
    }

    /// Scrolls the list of pages on while pages are held near an edge of it, and says when to do so again.
    pub(crate) fn carry_the_pages_on(&mut self) -> Option<Instant> {
        let held = self.page_held?;
        if !held.moved || held.on.is_none() || self.choice.carries() == 0 {
            return None;
        }
        let (height, scale) = self.panel_extent()?;
        let mut panel = std::mem::take(&mut self.panel);
        let went = panel.scroll_with_pages(self.in_the_panel().1, self.content(&[]), height, scale);
        self.panel = panel;
        if !went {
            return None;
        }
        self.carry_the_pages();
        Instant::now().checked_add(EDGE_EVERY)
    }

    /// The button came up. Whether it had gone down in the list of pages.
    pub(crate) fn let_go_of_the_pages(&mut self) -> bool {
        let Some(pressed) = self.page_held.take() else {
            return false;
        };
        self.panel.band_ends();
        self.panel.carry(None);
        if pressed.sizes {
            return true;
        }
        let held = self.held_keys();
        let choice = self.choice_now();
        let came = match pressed.beside {
            None => choice.release(pressed.moved),
            Some(_) if pressed.moved => {
                choice.round_ends();
                Came::Here
            }
            // Beside the page, and nothing came of it: as good as on the page.
            Some(page) => match choice.press(page, held) {
                Came::Here => choice.release(false),
                came => came,
            },
        };
        self.did_to_the_pages(came);
        true
    }

    /// A key while the keyboard is in the list of pages, and whether it was the list's.
    pub(crate) fn key_in_the_pages(&mut self, key: Key) -> bool {
        let (height, scale) = self.panel_extent().unwrap_or((0, 1.0));
        let rows = viewer_host::page_choice::Rows {
            across: self.panel.across(),
            down: self.panel.whole_pages(height, scale),
        };
        let larger = match key {
            Key::Plus | Key::Equals => Some(true),
            Key::Minus => Some(false),
            _ => None,
        };
        if larger.is_some_and(|larger| self.step_the_grid(larger)) {
            return true;
        }
        let held = self.held_keys();
        let came = self.choice_now().key(key, held, rows);
        if came == Came::NotHere {
            return false;
        }
        if self.choice.carries() == 0 {
            self.panel.carry(None);
        }
        self.did_to_the_pages(came);
        true
    }

    fn did_to_the_pages(&mut self, came: Came) {
        match came {
            Came::Show(page) | Came::Read(page) => {
                self.dispatch(Command::GoTo(PageTarget::Index(page)));
            }
            Came::Do(work) => {
                let command = self.choice.work(work);
                self.dispatch(command);
            }
            Came::Here | Came::NotHere | Came::Leave => {}
        }
        if matches!(came, Came::Read(_) | Came::Leave) {
            self.give_the_pages_their_place(false);
            self.panel.leave_the_keyboard();
        }
        self.show_the_choice();
    }

    /// The list shows what is chosen now, and goes to the page the keyboard is on.
    pub(crate) fn show_the_choice(&mut self) {
        let at = self.choice_now().at();
        if let (Some(at), Some((height, scale))) = (at, self.panel_extent())
            && self.panel.shows_pages()
        {
            let mut panel = std::mem::take(&mut self.panel);
            panel.bring_the_page(at, self.content(&[]), height, scale);
            self.panel = panel;
        }
        self.redraw();
    }

    /// One of the commands of *Choose Pages*.
    pub(crate) fn choose_pages(&mut self, which: WhichOnes) {
        if !self.grid.is_open() {
            self.show_the_panel(viewer_host::Tab::Pages);
        }
        let choice = self.choice_now();
        if let Some(of) = choice.at_once(which) {
            choice.these(of);
            self.show_the_choice();
            return;
        }
        let what = match which {
            WhichOnes::SameSize => LookFor::TheSizeOf(choice.at().unwrap_or(0)),
            WhichOnes::Empty => LookFor::Empty,
            _ => {
                let Ok(of) = by_name(&self.viewer, self.documents.focused()) else {
                    self.say_of_the_pages(viewer_host::answering::NOT_ANSWERED_YET);
                    return;
                };
                let asked = of.asked();
                self.put_up_the_list(ListOf::PageRange(of), asked);
                return;
            }
        };
        let document = self.documents.focused();
        self.pages_looked_at = self
            .viewer
            .pages_reader(document)
            .and_then(|reader| Looking::begin(reader, document, what).ok());
        let said = self
            .pages_looked_at
            .as_ref()
            .map_or_else(|| NOT_LOOKED_AT.to_owned(), Looking::says);
        self.say_of_the_pages(&said);
    }

    /// The range was typed.
    pub(crate) fn page_range_chosen(&mut self, of: &PagesByName, answer: &ListAnswer) {
        if let Ok(pages) = of.named(answer.typed.line(0)) {
            self.choice_now().these(pages);
            self.show_the_choice();
        }
    }

    /// Chooses the pages that were looked for once they are found, and says when to look again.
    pub(crate) fn look_at_the_looked_for(&mut self) -> Option<Instant> {
        let looking = self.pages_looked_at.as_ref()?;
        let said = match looking.found() {
            Ok(None) => looking.says(),
            Err(()) => {
                self.pages_looked_at = None;
                NOT_LOOKED_AT.to_owned()
            }
            Ok(Some(found)) => {
                self.pages_looked_at = None;
                if found.document != self.documents.focused()
                    || self.choice_now().pages() != found.count
                {
                    OTHERS_NOW.to_owned()
                } else if let Some(none) = found.says() {
                    none.to_owned()
                } else {
                    self.choice_now().these(found.pages);
                    self.show_the_choice();
                    pages_chosen(self.choice.len(), found.count)
                }
            }
        };
        self.say_of_the_pages(&said);
        self.pages_looked_at
            .as_ref()
            .and_then(|_| Instant::now().checked_add(Looking::interval()))
    }

    fn say_of_the_pages(&mut self, said: &str) {
        self.refused.say(said.to_owned());
        self.redraw();
    }

    /// The pages of `document` went where `went` says, and the choice in it with them.
    pub(crate) fn choice_follows(&mut self, document: DocumentId, went: &[Option<usize>]) {
        self.pages_looked_at = None;
        self.page_held = None;
        self.panel.band_ends();
        self.panel.carry(None);
        self.page_pictures.rearranged(document, went);
        if document != self.documents.focused() {
            if let Some(parked) = self.documents.parked_mut(document) {
                let last = went.iter().flatten().max();
                parked
                    .choice
                    .follow(went, last.map_or(0, |last| last.saturating_add(1)));
            }
            return;
        }
        let count = match self.viewer.query(viewer_core::Query::PageCount) {
            viewer_core::Answer::Count(count) => count,
            _ => went.len(),
        };
        self.page_count = count;
        self.choice.follow(went, count);
        if let viewer_core::Answer::Page { index, .. } =
            self.viewer.query(viewer_core::Query::CurrentPage)
        {
            self.choice.turned_to(index);
        }
        self.show_the_choice();
    }

    /// The page in front of `document` is `page`.
    pub(crate) fn choice_turns(&mut self, document: DocumentId, page: usize) {
        if document == self.documents.focused() {
            let before = self.choice.times();
            self.choice.turned_to(page);
            if self.choice.times() != before {
                self.show_the_choice();
            }
        } else if let Some(parked) = self.documents.parked_mut(document) {
            parked.choice.turned_to(page);
        }
    }
}

//! Choosing pages in the list of them (ADR 11705).
//!
//! The rules are [`viewer_host::page_choice`]'s, as in every other window; here is what this window's own list
//! hears, since no toolkit draws it.

use std::time::Instant;

use viewer_core::{Command, DocumentId, PageTarget};
use viewer_host::list_dialogue::{ListAnswer, ListOf};
use viewer_host::page_choice::in_a_window::{NOT_LOOKED_AT, OTHERS_NOW, by_name};
use viewer_host::page_choice::looking::{LookFor, Looking};
use viewer_host::page_choice::{Came, PageChoice, PagesByName, WhichOnes, pages_chosen};
use viewer_host::{Key, Modifiers};

use crate::app::App;

/// How far the pointer moves with the button down before the press is a drag, in logical pixels.
const A_DRAG: f32 = 6.0;

/// The button held down in the list of pages.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Held {
    /// The page it went down on, where it did not go down beside one.
    on: Option<usize>,
    /// The page beside which it did.
    beside: Option<usize>,
    /// Where that was, in device pixels of the panel.
    at: (f32, f32),
    /// The same down the list, whatever it is scrolled to since.
    from: f32,
    /// It has moved away since.
    moved: bool,
}

impl App {
    fn held_keys(&self) -> Modifiers {
        Modifiers {
            shift: self.shift,
            ctrl: self.control,
            alt: false,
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
    pub(crate) fn for_the_chosen(&mut self, command: Command) -> Command {
        self.choice_now().aimed(command)
    }

    /// The button went down in the panel. Whether that was on the list of pages.
    pub(crate) fn press_the_pages(&mut self) -> bool {
        let at = self.in_the_panel();
        let scale = self.window().map_or(1.0, |(_, _, scale)| scale);
        let Some(on) = self.panel.page_at(at, self.content(&[]), scale) else {
            return false;
        };
        if self.lists_due {
            viewer_host::tell!("note: {}", viewer_host::native_window::PANELS_BEHIND);
            return true;
        }
        self.panel.take_the_keyboard();
        self.page_held = Some(Held {
            on: (!on.beside).then_some(on.page),
            beside: on.beside.then_some(on.page),
            at,
            from: on.down,
            moved: false,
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
        let far = (at.0 - pressed.at.0).hypot(at.1 - pressed.at.1);
        pressed.moved |= far > A_DRAG * scale;
        self.page_held = Some(pressed);
        if pressed.moved && pressed.on.is_none() {
            let mut panel = std::mem::take(&mut self.panel);
            let round = panel.pages_to(pressed.from, at.1, self.content(&[]), height, scale);
            self.panel = panel;
            let held = self.held_keys();
            self.choice_now().round(round, held);
            self.redraw();
        }
        true
    }

    /// The button came up. Whether it had gone down in the list of pages.
    pub(crate) fn let_go_of_the_pages(&mut self) -> bool {
        let Some(pressed) = self.page_held.take() else {
            return false;
        };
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
            across: 1,
            down: self.panel.whole_pages(height, scale),
        };
        let held = self.held_keys();
        let came = self.choice_now().key(key, held, rows);
        if came == Came::NotHere {
            return false;
        }
        self.did_to_the_pages(came);
        true
    }

    fn did_to_the_pages(&mut self, came: Came) {
        match came {
            Came::Show(page) | Came::Read(page) => {
                self.dispatch(Command::GoTo(PageTarget::Index(page)));
            }
            Came::Here | Came::NotHere | Came::Leave => {}
        }
        if matches!(came, Came::Read(_) | Came::Leave) {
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
        self.show_the_panel(viewer_host::Tab::Pages);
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

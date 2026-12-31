//! The number and the switches in this window's find bar, and the list of every find: what the pointer and
//! the keys do to them (ADR 11481).
//!
//! What they hold and say is [`viewer_host::find_list`]'s, and how they are drawn is
//! `viewer_ui::chrome::FindsPane`'s and `FindBar`'s.

use std::time::Instant;

use viewer_host::find_list::LOOK;
use viewer_host::panel::Tab;
use viewer_ui::chrome::{FindPart, SeenFinds};
use winit::keyboard::{Key, NamedKey};

use crate::app::App;

impl App {
    /// How much of the window's top the find bar covers, in device pixels.
    pub(crate) fn find_covers(&self, scale: f32) -> f32 {
        let width = self.window().map_or(u32::MAX, |(width, _, _)| width);
        self.find.covers(width, scale)
    }

    /// Whether the list is on the screen.
    pub(crate) fn finds_are_seen(&self) -> bool {
        self.panel.shown && self.panel.tab() == Tab::Finds
    }

    /// The finds brought up to the words in the bar and the document in front, before a frame is drawn or
    /// a press on the list is understood. Whether anything shown changed.
    pub(crate) fn mind_the_finds(&mut self) -> bool {
        if self.turning.is_some() || self.lists_due {
            return false;
        }
        let document = self.documents.focused();
        // The words go with the bar, so a bar that is closed looks for none.
        let changed = self.finds.attend(&self.viewer, document, &self.find.needle);
        self.panel.no_finds = self.finds.is_empty() == Some(true);
        self.find.count = self.finds.beside_the_words();
        if self.finds_are_seen() {
            let (height, scale) = self.panel_extent().unwrap_or((0, 1.0));
            if let Some(chrome) = &self.chrome {
                self.finds_pane
                    .follow(chrome, &mut self.finds, &self.viewer);
            }
            self.finds_pane.scroll(0.0, height, scale);
            if let Some(top) = self.finds.take_top() {
                self.finds_pane.bring(top, height, scale);
            }
        }
        changed
    }

    /// When the finds are looked at again, while pages are still searched.
    pub(crate) fn look_at_the_finds(&mut self) -> Option<Instant> {
        let now = Instant::now();
        if self.finds_due.is_none_or(|due| due <= now) {
            if self.mind_the_finds() {
                self.redraw();
            }
            self.finds_due = self
                .finds
                .wants_a_look()
                .then(|| now.checked_add(LOOK))
                .flatten();
        }
        self.finds_due
    }

    /// Draws the list into the panel's own.
    pub(crate) fn draw_the_finds(
        &self,
        into: &mut pdf_render::DisplayList,
        height: u32,
        scale: f32,
    ) {
        if let Some(chrome) = &self.chrome {
            let seen = SeenFinds {
                list: &self.finds,
                viewer: &self.viewer,
                height,
                scale,
            };
            self.finds_pane.draw(into, chrome, seen);
        }
    }

    /// The bar as a screen reader is told it, while it is up.
    pub(crate) fn find_aloud(&self) -> Option<viewer_accessibility::Asked> {
        self.find.aloud()
    }

    /// The row under the pointer.
    fn find_under_the_pointer(&self) -> Option<usize> {
        let (height, scale) = self.panel_extent()?;
        if !self.finds_are_seen() || !self.over_panel() {
            return None;
        }
        self.finds_pane.on(self.in_the_panel(), height, scale)
    }

    /// The pointer moved: whether what is lit in the list did too.
    pub(crate) fn hover_the_finds(&mut self) -> bool {
        let on = self.find_under_the_pointer();
        self.finds_pane.hover(on)
    }

    /// A press in the list. Whether it was in it.
    pub(crate) fn press_the_finds(&mut self) -> bool {
        let Some((_, scale)) = self.panel_extent() else {
            return false;
        };
        if !self.finds_are_seen() || self.panel.is_on_the_tabs(self.in_the_panel(), scale) {
            return false;
        }
        self.mind_the_finds();
        self.panel.take_the_keyboard();
        if let Some(at) = self.find_under_the_pointer() {
            self.choose_a_find(at);
        }
        self.redraw();
        true
    }

    fn choose_a_find(&mut self, at: usize) {
        if let Some(command) = self.finds.choose(at) {
            self.search = viewer_host::finding::Search::of(&self.find.needle);
            self.found_under_the_bar = true;
            self.dispatch(command);
        }
        self.finds_due = None;
    }

    /// The wheel over the list, by device pixels.
    pub(crate) fn wheel_the_finds(&mut self, by: f32) -> bool {
        if !self.finds_are_seen() {
            return false;
        }
        let Some((height, scale)) = self.panel_extent() else {
            return false;
        };
        self.finds_pane.scroll(by / scale.max(0.01), height, scale);
        self.redraw();
        true
    }

    /// A key while the keyboard is in the list. Whether it was the list's.
    pub(crate) fn finds_key(&mut self, key: &Key<&str>) -> bool {
        if !self.finds_are_seen() || !self.panel.has_the_keyboard() {
            return false;
        }
        // What is typed, and the key that asks for other words, go into the bar.
        if matches!(key, Key::Character(_) | Key::Named(NamedKey::Escape)) && self.find.shown {
            self.panel.leave_the_keyboard();
            self.find.part = FindPart::Words;
            return false;
        }
        if self.control || self.alt {
            return false;
        }
        let by = match key {
            Key::Named(NamedKey::ArrowDown) => 1,
            Key::Named(NamedKey::ArrowUp) => -1,
            Key::Named(NamedKey::PageDown) => 8,
            Key::Named(NamedKey::PageUp) => -8,
            Key::Named(NamedKey::Home) => isize::MIN,
            Key::Named(NamedKey::End) => isize::MAX,
            // Enter goes to the find as an arrow does, and the keyboard goes with it.
            Key::Named(NamedKey::Enter) => {
                if let Some(at) = self.finds.stepped(0) {
                    self.choose_a_find(at);
                }
                self.panel.leave_the_keyboard();
                self.redraw();
                return true;
            }
            _ => return false,
        };
        if let Some(at) = self.finds.stepped(by) {
            self.choose_a_find(at);
            self.mind_the_finds();
            if let Some((height, scale)) = self.panel_extent() {
                self.finds_pane.bring(at, height, scale);
            }
        }
        self.redraw();
        true
    }

    /// A press on the find bar. Whether it was on it.
    pub(crate) fn pressed_the_find_bar(&mut self, at: (f32, f32)) -> bool {
        let Some((width, _, scale)) = self.window() else {
            return false;
        };
        let at = (at.0, at.1 - self.tools_height());
        let part = self
            .chrome
            .as_ref()
            .and_then(|chrome| self.find.part_at(chrome, at, width, scale));
        let Some(part) = part else {
            return false;
        };
        self.panel.leave_the_keyboard();
        // A press on a switch leaves the keyboard in the words, where the next thing is typed.
        self.find.part = FindPart::Words;
        self.press_the_part(part);
        self.redraw();
        true
    }

    /// Turns the switch over, or opens the list.
    fn press_the_part(&mut self, part: FindPart) {
        let matching = &mut self.find.matching;
        match part {
            FindPart::Words => return,
            FindPart::WholeWords => matching.whole_words = !matching.whole_words,
            FindPart::SameCapitals => matching.same_capitals = !matching.same_capitals,
            FindPart::List => {
                self.window_act(viewer_host::WindowAct::ShowPanel(Tab::Finds));
                return;
            }
        }
        self.viewer.match_as(*matching);
        self.find.note.clear();
        self.finds_due = None;
    }

    /// A key while the bar is up, where it goes between the bar's parts or presses the one it is on.
    pub(crate) fn key_on_a_switch(&mut self, key: &Key<&str>) -> bool {
        match key {
            Key::Named(NamedKey::Tab) => {
                self.find.part = self.find.part.after(self.shift);
                true
            }
            Key::Named(NamedKey::Space | NamedKey::Enter) if self.find.part != FindPart::Words => {
                self.press_the_part(self.find.part);
                true
            }
            Key::Character(_) | Key::Named(NamedKey::Backspace) => {
                // What is typed is the words', wherever the keyboard was.
                self.find.part = FindPart::Words;
                false
            }
            _ => false,
        }
    }
}

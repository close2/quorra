//! The list of every comment in this window: what the pointer and the keys do to it (ADR 11378).
//!
//! What it holds and does is [`viewer_host::comment_list`]'s, and how it is drawn is
//! `viewer_ui::chrome::CommentsPane`'s.

use std::time::{Duration, Instant};

use viewer_core::Command;
use viewer_host::comment_list::{Act, LOOK, Stepped};
use viewer_host::panel::Tab;
use viewer_host::tell;
use viewer_ui::chrome::{On, Seen};
use winit::keyboard::{Key, NamedKey};

use crate::app::App;

/// Two presses on one row within this are a double click, as in a toolkit's list.
const TWICE: Duration = Duration::from_millis(400);

impl App {
    /// Whether the list is on the screen.
    pub(crate) fn comments_are_seen(&self) -> bool {
        self.panel.shown && self.panel.tab() == Tab::Comments
    }

    /// The list brought up to the document while it is seen, before a frame is drawn or a press on it is
    /// understood.
    pub(crate) fn mind_the_comments(&mut self) {
        if !self.comments_are_seen() || self.turning.is_some() || self.lists_due {
            self.comments.leave();
            return;
        }
        let document = self.documents.focused();
        self.comments_moved |= self.comments.attend(&self.viewer, document);
        self.panel.no_comments = self.comments.is_empty() == Some(true);
        let reader = self.preferences.author_text();
        let (height, scale) = self.panel_extent().unwrap_or((0, 1.0));
        if let Some(chrome) = &self.chrome {
            self.comments_pane
                .follow(chrome, &mut self.comments, &self.viewer, &reader);
            self.comments_pane.scroll(0.0, height, scale);
        }
        if let Some(command) = self.comments.paling() {
            self.dispatch(command);
        }
        match self.comments.take_step() {
            None => {}
            Some(Stepped::To(command)) => {
                self.comments_moved = true;
                self.dispatch(command);
            }
            Some(Stepped::Nowhere(said)) => tell!("{said}"),
        }
    }

    /// Whether the list waits for something, and when it is looked at again.
    pub(crate) fn look_at_the_comments(&mut self) -> Option<Instant> {
        if !self.comments_are_seen() {
            if self.comments.wants_a_look() {
                self.comments.leave();
            }
            return None;
        }
        let now = Instant::now();
        if self.comments_due.is_none_or(|due| due <= now) {
            self.mind_the_comments();
            if std::mem::take(&mut self.comments_moved) {
                self.redraw();
            }
            self.comments_due = self
                .comments
                .wants_a_look()
                .then(|| now.checked_add(LOOK))
                .flatten();
        }
        self.comments_due
    }

    /// Draws the list into the panel's own.
    pub(crate) fn draw_the_comments(
        &self,
        into: &mut pdf_render::DisplayList,
        height: u32,
        scale: f32,
    ) {
        if let (true, Some(chrome)) = (self.comments_are_seen(), &self.chrome) {
            let seen = Seen {
                list: &self.comments,
                viewer: &self.viewer,
                height,
                scale,
            };
            self.comments_pane.draw(into, chrome, seen);
        }
    }

    /// What of the list is under the pointer, where it is over the list.
    fn on_the_comments(&self) -> Option<On> {
        let (_, scale) = self.panel_extent()?;
        let at = self.in_the_panel();
        if !self.comments_are_seen() || !self.over_panel() || self.panel.is_on_the_tabs(at, scale) {
            return None;
        }
        self.chrome
            .as_ref()
            .map(|chrome| self.comments_pane.on(chrome, at, scale))
    }

    /// The pointer moved: whether what is lit in the list did too.
    pub(crate) fn hover_the_comments(&mut self) -> bool {
        let on = self.on_the_comments();
        self.comments_pane.hover(on)
    }

    /// A press in the list. Whether it was in it.
    pub(crate) fn press_the_comments(&mut self) -> bool {
        self.mind_the_comments();
        let Some(on) = self.on_the_comments() else {
            self.comments_pane.seeking = false;
            return false;
        };
        self.panel.take_the_keyboard();
        self.comments_pane.seeking = matches!(on, On::Search | On::Offer(_));
        match on {
            On::Search | On::Nothing => {}
            On::Pale => {
                let on = !self.comments.pales();
                self.comments.pale(on);
            }
            On::Pin => {
                let on = !self.comments.is_pinned();
                self.comments.pin(on);
            }
            On::Offer(nth) => {
                if let Some(text) = self
                    .comments_pane
                    .offer(nth)
                    .map(|offer| offer.text.clone())
                {
                    self.comments.seek(&text);
                }
            }
            On::Act(act) => self.act_on_the_comments(act),
            On::Row(at) => {
                let again = self.comments.current() == Some(at)
                    && self
                        .comments_pressed
                        .is_some_and(|since| since.elapsed() < TWICE);
                self.comments_pressed = Some(Instant::now());
                let went = self.comments.press(at, self.shift, self.control);
                self.went_to_a_comment(went);
                if again {
                    self.open_the_comment();
                }
            }
        }
        self.mind_the_comments();
        self.redraw();
        true
    }

    fn went_to_a_comment(&mut self, command: Option<Command>) {
        if let Some(command) = command {
            self.dispatch(command);
        }
        self.comments_due = None;
    }

    /// One of the acts, done to what is chosen.
    fn act_on_the_comments(&mut self, act: Act) {
        let reader = self.preferences.author_text();
        let came = self.comments.act(&self.viewer, &reader, act);
        if let Some((comment, act)) = came.in_the_box {
            self.panel.leave_the_keyboard();
            self.note_from_a_menu(comment, act);
        }
        if let Some((comment, deed)) = came.for_a_name {
            self.panel.leave_the_keyboard();
            self.name_for(comment, deed);
        }
        for command in came.send {
            self.dispatch(command);
        }
        if let Some(said) = came.said {
            tell!("note: {said}");
        }
        self.comments_due = None;
    }

    /// Enter or a double click on a row: its box, which then has the keyboard.
    fn open_the_comment(&mut self) {
        let Some(comment) = self
            .comments
            .current()
            .and_then(|at| self.comments.entry(at))
            .map(|entry| entry.annotation)
        else {
            return;
        };
        self.panel.leave_the_keyboard();
        self.open_the_note(comment);
    }

    /// The wheel over the list, by logical pixels: it holds still from then on.
    pub(crate) fn wheel_the_comments(&mut self, by: f32) -> bool {
        if !self.comments_are_seen() {
            return false;
        }
        let Some((height, scale)) = self.panel_extent() else {
            return false;
        };
        if !self.comments.is_pinned() {
            self.comments.pin(true);
        }
        self.comments_pane
            .scroll(by / scale.max(0.01), height, scale);
        self.redraw();
        true
    }

    /// A key while the keyboard is in the list. Whether it was the list's.
    pub(crate) fn comments_key(&mut self, key: &Key<&str>) -> bool {
        if !self.comments_are_seen() || !self.panel.has_the_keyboard() {
            return false;
        }
        if self.comments_pane.seeking && self.key_in_the_search(key) {
            self.mind_the_comments();
            self.redraw();
            return true;
        }
        if self.control || self.alt {
            return false;
        }
        let by = match key {
            Key::Named(NamedKey::ArrowDown) if self.comments_pane.seeking => 0,
            Key::Named(NamedKey::ArrowDown) => 1,
            Key::Named(NamedKey::ArrowUp) => -1,
            Key::Named(NamedKey::PageDown) => 8,
            Key::Named(NamedKey::PageUp) => -8,
            Key::Named(NamedKey::Home) => isize::MIN,
            Key::Named(NamedKey::End) => isize::MAX,
            Key::Named(NamedKey::Enter) => {
                self.open_the_comment();
                self.redraw();
                return true;
            }
            Key::Named(NamedKey::Tab) => {
                self.comments_pane.seeking = !self.comments_pane.seeking;
                self.redraw();
                return true;
            }
            Key::Named(named @ (NamedKey::Space | NamedKey::Delete)) => {
                self.act_on_the_comments(if *named == NamedKey::Space {
                    Act::Done
                } else {
                    Act::Delete
                });
                self.mind_the_comments();
                self.redraw();
                return true;
            }
            _ => return false,
        };
        self.comments_pane.seeking = false;
        if let Some(at) = self.comments.stepped(by) {
            let went = self.comments.press(at, self.shift, false);
            self.went_to_a_comment(went);
            self.mind_the_comments();
            if let Some((height, scale)) = self.panel_extent() {
                self.comments_pane.bring(at, height, scale);
            }
        }
        self.redraw();
        true
    }

    /// A key while one writes in the search. Whether it was the search's.
    fn key_in_the_search(&mut self, key: &Key<&str>) -> bool {
        if self.control || self.alt {
            return false;
        }
        let mut text = self.comments.text().to_owned();
        match key {
            Key::Named(NamedKey::Escape) if text.is_empty() => return false,
            Key::Named(NamedKey::Escape) => text.clear(),
            Key::Named(NamedKey::Backspace) => {
                text.pop();
            }
            Key::Named(NamedKey::Space) => text.push(' '),
            Key::Character(letters) => text.push_str(letters),
            // Enter takes the first way on, as a menu under the line would.
            Key::Named(NamedKey::Enter) => match self.comments_pane.offer(0) {
                Some(offer) => text.clone_from(&offer.text),
                None => return true,
            },
            _ => return false,
        }
        self.comments.seek(&text);
        true
    }
}

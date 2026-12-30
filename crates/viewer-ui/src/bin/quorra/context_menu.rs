//! The menu of a right click in this window (ADRs 10755, 11212).
//!
//! What it offers and what a line comes to are [`viewer_host::context_menu`]'s and the card is
//! [`viewer_ui::chrome::ContextCard`]. What is here is this window's half: when the menu has the keyboard
//! and the pointer, and the lines of a field being typed into, which this window draws itself.
//!
//! *Find a Command…* stands in the page's menu here, since this window has no other place for a mouse to
//! find it.

use viewer_host::command_search::chord_words;
use viewer_host::context_menu::{
    CarriedOut, Thing, carry_out, focused, offer_or_the_page, under, words,
};
use viewer_host::menu::{ENTRIES, Entry};
use viewer_host::{Mode, WindowAct, tell};
use viewer_ui::chrome::{ContextCard, ContextLine, ContextLineDoes, ContextPress};
use viewer_ui::winit_input::SYSTEM;
use winit::keyboard::{Key, NamedKey};

use crate::app::App;

/// The menu that is open, and what it was opened at.
#[derive(Debug)]
pub(crate) struct OpenMenu {
    pub(crate) card: ContextCard,
    /// Nothing for a list the tools opened, whose commands are the document's.
    pub(crate) thing: Option<Thing>,
}

/// Whether this window has `entry`: its fields fit already.
fn has(entry: &Entry) -> bool {
    entry.acts(SYSTEM) != Some(WindowAct::FitControls)
}

/// The lines of the field being typed into, which are those a field has in every program.
fn of_the_field() -> Vec<Vec<ContextLine>> {
    let line = |name: &'static str, letter: &'static str, key: &str| ContextLine {
        name: name.into(),
        key: Some(key.to_owned()),
        dimmed: None,
        does: ContextLineDoes::InTheField(letter),
    };
    vec![vec![
        line("Cut", "x", "Ctrl+X"),
        line("Copy", "c", "Ctrl+C"),
        line("Paste", "v", "Ctrl+V"),
    ]]
}

impl App {
    /// The second button of the mouse: the menu of what is under the pointer.
    pub(crate) fn other_button(&mut self) {
        // Over a menu that is open it opens the next one, as in every program.
        self.context_menu = None;
        self.redraw();
        if !self.may_open_a_menu() {
            return;
        }
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a pointer position in this window, which is thousands of pixels"
        )]
        let at = (self.cursor.0 as f32, self.cursor.1 as f32);
        if self.tool_at(at).is_some() {
            return;
        }
        if let Some(tab) = self.tab_under(at) {
            self.open_the_menu(Thing::Tab(tab), at, false);
        } else if !self.over_panel() {
            let thing = under(&self.viewer, self.on_page(self.cursor));
            self.open_the_menu(thing, at, false);
        }
    }

    /// A key as an open menu has it, or the menu key or Shift with F10, which open one at what the
    /// keyboard is on. Whether it was one of them.
    pub(crate) fn context_menu_key(&mut self, key: &Key<&str>) -> bool {
        if let Some(open) = &mut self.context_menu {
            let did = open.card.key(key);
            self.context_menu_pressed(did);
            return true;
        }
        let asks = match key {
            Key::Named(NamedKey::ContextMenu) => true,
            Key::Named(NamedKey::F10) => self.shift,
            _ => false,
        };
        if !asks || !self.may_open_a_menu() {
            return false;
        }
        let (thing, quad) = focused(&self.viewer, self.arranging.held());
        let (width, height, _) = self.window().unwrap_or((0, 0, 1.0));
        #[expect(
            clippy::cast_precision_loss,
            reason = "a window's extent in pixels, which is thousands"
        )]
        let (wide, tall) = (width as f32, height as f32);
        let edge = self.corner();
        // Beneath the thing, where it can be seen, or in the upper middle where it is the page.
        let at = quad.map_or((f32::midpoint(edge.0, wide), tall / 3.0), |quad| {
            let (left, top, _, down) = viewer_host::bounds(quad);
            (
                (left + edge.0).clamp(0.0, wide),
                (top + down + edge.1).clamp(0.0, tall),
            )
        });
        self.open_the_menu(thing, at, true);
        true
    }

    /// Whether nothing else has the keyboard and the pointer. In a presentation no chrome is shown.
    fn may_open_a_menu(&self) -> bool {
        let free = self.card_up().is_none()
            && !self.about.shown
            && !self.menu.shown
            && !self.commands.search.shown
            && !self.typed_line_is_up()
            && matches!(Mode::of(&self.presenting), Mode::Reading);
        free && !self.refused_while_held(true)
    }

    /// Opens the menu of `thing` at `at`, in device pixels of the window.
    fn open_the_menu(&mut self, thing: Thing, at: (f32, f32), by_key: bool) {
        // The keyboard's field is the one typed into, wherever in it the pointer is.
        let typing = matches!(thing, Thing::Field) && self.typing.is_some();
        let (thing, groups) = if typing {
            (thing, of_the_field())
        } else {
            let offer = offer_or_the_page(&self.viewer, thing, &has);
            let line = |&index: &usize| ContextLine {
                name: words(&ENTRIES[index]),
                key: ENTRIES[index].chord(SYSTEM).map(chord_words),
                dimmed: None,
                does: ContextLineDoes::Command(index),
            };
            let groups = offer.groups.iter();
            (
                offer.thing,
                groups
                    .map(|group| group.iter().map(line).collect())
                    .collect(),
            )
        };
        if groups.is_empty() {
            return;
        }
        self.context_menu = Some(OpenMenu {
            card: ContextCard::new(thing.name(), groups, at, by_key),
            thing: Some(thing),
        });
        self.redraw();
    }

    /// A press of the first button while the menu is open.
    pub(crate) fn pressed_the_context_menu(&mut self, at: (f32, f32)) {
        let window = self.window();
        let (Some(open), Some(chrome), Some(window)) =
            (&mut self.context_menu, self.chrome.as_ref(), window)
        else {
            return;
        };
        let did = open.card.press(at, chrome, window);
        self.context_menu_pressed(did);
    }

    /// The pointer moved. Whether an open menu has it.
    pub(crate) fn pointed_at_the_context_menu(&mut self) -> bool {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a pointer position in this window, which is thousands of pixels"
        )]
        let at = (self.cursor.0 as f32, self.cursor.1 as f32);
        let window = self.window();
        let (Some(open), Some(chrome), Some(window)) =
            (&mut self.context_menu, self.chrome.as_ref(), window)
        else {
            return self.context_menu.is_some();
        };
        if open.card.point_at(at, chrome, window) {
            self.redraw();
        }
        true
    }

    /// What a key or a press did to the menu.
    fn context_menu_pressed(&mut self, did: ContextPress) {
        match did {
            ContextPress::Nothing => {}
            ContextPress::Changed => self.redraw(),
            ContextPress::Closed => {
                self.context_menu = None;
                self.redraw();
            }
            ContextPress::Chose(does) => {
                let open = self.context_menu.take();
                self.redraw();
                let thing = open.as_ref().and_then(|open| open.thing);
                match does {
                    ContextLineDoes::InTheField(letter) => self.clip_in_the_field(letter),
                    ContextLineDoes::Command(entry) => match thing {
                        Some(thing) => self.do_in_the_menu(thing, entry),
                        None => self.do_the_command(&ENTRIES[entry]),
                    },
                    ContextLineDoes::Task(task) => self.choose_the_task(task),
                    ContextLineDoes::Size(size) => self.choose_the_size(size),
                    ContextLineDoes::Open(menu) => {
                        if let Some(open) = open {
                            self.open_the_menu_inside(menu, open.card.at());
                        }
                    }
                }
            }
        }
    }

    /// The line `entry` of the menu of `thing` was chosen.
    fn do_in_the_menu(&mut self, thing: Thing, entry: usize) {
        if self.refused_while_held(true) {
            return;
        }
        match carry_out(&self.viewer, thing, entry) {
            None => {}
            Some(CarriedOut::AsFromAMenu(entry)) => self.do_the_command(entry),
            Some(CarriedOut::Send(commands)) => {
                for command in commands {
                    self.dispatch(command);
                }
            }
            Some(CarriedOut::Hold(annotation)) => {
                tell!("note: {}", self.arranging.hold(annotation));
                self.mind_the_tools();
            }
            Some(CarriedOut::Find(words)) => {
                if !self.find.shown {
                    self.find.toggle();
                }
                self.find.needle = words;
                self.find.note.clear();
                self.redraw();
            }
            Some(CarriedOut::InTheBoxOf(comment, act)) => self.note_from_a_menu(comment, act),
            Some(CarriedOut::Close(tab)) => self.close_the_tab(tab),
            Some(CarriedOut::ShowSigned(place)) => self.show_as_signed(place),
        }
    }

    /// Closes the document of the tab at `index`; where it was behind, the one in front comes back.
    fn close_the_tab(&mut self, index: usize) {
        let front = self.documents.focused();
        let Some(closing) = self.documents.id_at(index) else {
            return;
        };
        self.show_document(closing);
        self.close_document();
        // Not while the question about its unsaved work is up, which is about the document in sight.
        if self.documents.index_of(closing).is_none() && self.documents.index_of(front).is_some() {
            self.show_document(front);
        }
    }

    /// The menu over the page, where it is open.
    pub(crate) fn context_menu_list(
        &self,
        width: u32,
        height: u32,
    ) -> Option<pdf_render::DisplayList> {
        let scale = self.window().map_or(1.0, |(_, _, scale)| scale);
        let open = self.context_menu.as_ref()?;
        Some(
            open.card
                .draw(self.chrome.as_ref()?, (width, height, scale)),
        )
    }
}

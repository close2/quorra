//! The menu of a right click, a long press or the menu key: what `viewer_host::context_menu` offers,
//! as the values the C++ side builds a `QMenu` from (ADRs 10755, 11212).
//!
//! The menu that is open is kept here, so that a chosen line is about the thing it was opened at.

use viewer_host::WindowAct;
use viewer_host::context_menu::{Asked, CarriedOut, Thing, open, words};
use viewer_host::menu::{ENTRIES, Entry};
use viewer_host::native_window::NativeWindow as _;
use viewer_host::tools::Place;

use crate::bridge::ffi::QtContextMenu;
use crate::keys;

use super::Host;

/// Whether this window has `entry`. *Find a Command…* has a button and a menu of its own here.
pub(super) fn has(entry: &Entry) -> bool {
    entry.acts(keys::SYSTEM) != Some(WindowAct::FindCommand)
}

impl Host {
    /// The menu of what is under the point, in device pixels of the viewport.
    pub(crate) fn menu_at(&mut self, x: f32, y: f32) -> QtContextMenu {
        self.menu_of(Asked::At((x, y)))
    }

    /// The menu of what the keyboard is on.
    pub(crate) fn menu_by_key(&mut self) -> QtContextMenu {
        self.menu_of(Asked::WithTheKeyboard)
    }

    /// The menu of the tab at `index` in the strip of documents.
    pub(crate) fn menu_of_tab(&mut self, index: usize) -> QtContextMenu {
        self.menu_of(Asked::AtTab(index))
    }

    /// The menu `asked` for, with no line where none opens.
    fn menu_of(&mut self, asked: Asked) -> QtContextMenu {
        let mut menu = QtContextMenu {
            name: String::new(),
            places: Vec::new(),
            beside: Vec::new(),
        };
        if let Some(held) = self.state.held() {
            self.say(held);
            return menu;
        }
        self.context_menu = open(&self.state, asked, &has);
        let Some(opened) = &self.context_menu else {
            return menu;
        };
        opened.offer.thing.name().clone_into(&mut menu.name);
        for group in &opened.offer.groups {
            if !menu.places.is_empty() {
                menu.places.push(self.placed(Place::Line));
            }
            for &index in group {
                let mut place = self.placed(Place::Command(index));
                for shown in &mut place.entries {
                    // What cannot be done here was left out, and the rest is about the thing the menu
                    // is at, whatever the entry waits for in the menus of the window.
                    shown.enabled = true;
                    shown.label = words(&ENTRIES[index]).into_owned();
                    ENTRIES[index].tip.clone_into(&mut shown.tip);
                    // To take hold of this comment is no mode that is on or off.
                    shown.checkable &= !matches!(opened.offer.thing, Thing::Comment(_));
                }
                menu.places.push(place);
            }
        }
        menu.beside = opened.beside.map(super::quad).into_iter().collect();
        menu
    }

    /// The line `entry` of the menu that is open was chosen. Answers the words the find bar opens
    /// with, or nothing where it does not.
    pub(crate) fn choose_in_the_menu(&mut self, entry: usize) -> String {
        if let Some(held) = self.state.held() {
            self.say(held);
            return String::new();
        }
        let carried = self
            .context_menu
            .take()
            .and_then(|opened| opened.chosen(&self.state, entry));
        match carried {
            None => {}
            Some(CarriedOut::AsFromAMenu(_)) => self.choose_command(entry),
            Some(CarriedOut::Send(commands)) => {
                for command in commands {
                    self.dispatch(command);
                }
            }
            Some(CarriedOut::Hold(annotation)) => {
                let said = self.state.showing.annotating.hold(annotation);
                self.say(said);
                self.update.chrome = true;
            }
            Some(CarriedOut::Find(words)) => {
                self.retype(&words);
                return words;
            }
            Some(CarriedOut::InTheBoxOf(comment, act)) => {
                viewer_host::noting::for_a_note(self, comment, act);
                self.mind_the_popups();
            }
            Some(CarriedOut::Close(tab)) => self.close_the_tab(tab),
            Some(CarriedOut::ShowSigned(place)) => self.show_as_signed(place),
        }
        String::new()
    }

    /// Closes the document of the tab at `index`; where it was behind, the one in front comes back.
    fn close_the_tab(&mut self, index: usize) {
        let front = self.state.documents.focused();
        let Some(closing) = self.state.documents.id_at(index) else {
            return;
        };
        if self.holds_for_the_print() {
            return;
        }
        self.show_document(closing);
        self.close_document();
        // Not while the question about its unsaved work is up, which is about the document in sight.
        let documents = &self.state.documents;
        if documents.index_of(closing).is_none() && documents.index_of(front).is_some() {
            self.show_document(front);
        }
    }
}

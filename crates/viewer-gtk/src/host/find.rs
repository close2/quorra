//! The find bar and the search it drives.

use std::rc::Rc;
use viewer_host::native_window::NativeWindow as _;

use gtk4::glib;
use gtk4::prelude::*;
use viewer_core::{Command, Find};

use super::{Host, with};

impl Host {
    /// The find bar's string changed: highlight what is on this page, and look no further.
    ///
    /// Deliberately **not** a `Command::Find` per keystroke. Typing changes what is highlighted on
    /// the page — which is a query over a readback that already exists — and a search across the
    /// document is what pressing Enter asks for. A host that started one on every character would
    /// be interpreting pages while a person was still deciding what to look for.
    pub(super) fn retype(&mut self, needle: String) {
        self.state.needle = needle;
        self.refresh();
    }

    /// The next occurrence of what stands in the find bar, or the previous one.
    ///
    /// The bar says what was typed a moment after the last key, so somebody who types a word and Enter at
    /// once would search for the word without its last letters, and mark or black out that.
    pub(super) fn find_what_is_typed(&mut self, backward: bool) {
        let typed = self.ui.find_entry.text();
        if typed != self.state.needle.as_str() {
            self.retype(typed.to_string());
        }
        self.find(backward);
    }

    /// The bar was revealed or closed. Closing it forgets the plan and the highlights.
    pub(super) fn find_bar_shown(&mut self, shown: bool) {
        if shown {
            self.ui.find_entry.grab_focus();
            return;
        }
        // Back to the page, and not to whatever follows the hidden entry in the window's order.
        self.ui.page_area.grab_focus();
        self.state.forget_the_searches();
        self.dispatch(Command::Find(Find::Stop));
    }

    /// One more page of the search, scheduled on GTK's idle queue.
    ///
    /// **The whole reason a step is one page.** `viewer-core` has no thread to read a thousand
    /// pages on (rule 4) and this host must not block the main loop for the 5.84 s that would
    /// cost, so each step is posted back through `glib::idle_add_local_once`: the window keeps
    /// repainting, the status line counts down, and the search finishes when it finishes.
    ///
    /// **One step is posted at a time.** Every pump ends here, a pointer's move among them, so a
    /// step posted by each would add a chain of steps per event. The mark is taken down before the
    /// host is borrowed, so that a step GTK raised while the host was busy is posted again by the
    /// pump that keeps it so (ADR 9765).
    pub(super) fn pump_search(&mut self) {
        if self.state.search_step().is_none() || self.search_posted.replace(true) {
            return;
        }
        let me = self.me.clone();
        let posted = Rc::clone(&self.search_posted);
        glib::idle_add_local_once(move || {
            posted.set(false);
            with(&me, |host| {
                // Asked again: the document in front may have changed since this was posted.
                if let Some(step) = host.state.search_step() {
                    host.dispatch(step);
                }
            });
        });
    }
}

/// The find bar, and it is somebody else's widget: a `GtkSearchBar` with a `GtkSearchEntry` in it,
/// so Ctrl+F, Escape, the clear icon and Ctrl+G all behave the way they do in every other GTK
/// application.
///
/// Nothing about it is drawn by this program — which is `doc/ui-boundary.md`'s whole argument,
/// applied to a find bar: what crosses from the core is the geometry of the matches and the
/// vocabulary of the search, and the *bar* is the platform's.
pub(crate) fn find_bar() -> (gtk4::SearchBar, gtk4::SearchEntry) {
    let entry = gtk4::SearchEntry::new();
    entry.update_property(&[gtk4::accessible::Property::Label("Find in the Document")]);
    entry.set_hexpand(true);
    entry.set_placeholder_text(Some("Find in document"));
    let bar = gtk4::SearchBar::new();
    bar.set_child(Some(&entry));
    bar.connect_entry(&entry);
    bar.set_show_close_button(true);
    (bar, entry)
}

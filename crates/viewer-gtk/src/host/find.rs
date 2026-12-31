//! The find bar and the search it drives.

use std::cell::RefCell;
use std::rc::{Rc, Weak};

use gtk4::prelude::*;
use gtk4::{glib, pango};
use viewer_core::{Command, Find};
use viewer_host::find_list::{self, in_a_window};
use viewer_host::native_window::NativeWindow as _;

use super::comments::later;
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
        self.look_at_the_finds_soon();
    }

    /// Brings the bar up, or back to the person where it stands, with the keyboard in it and its words
    /// marked.
    ///
    /// The keyboard moves here and not when the bar says it was revealed: the keys of a word typed at
    /// once are already waiting, and each goes where the keyboard is when it is its turn (ADR 11457).
    pub(super) fn show_the_find_bar(&self) {
        self.ui.find.set_search_mode(true);
        self.ui.find_entry.grab_focus();
        self.ui.find_entry.select_region(0, -1);
    }

    /// Looks for the words that stand in the bar.
    ///
    /// `GtkSearchEntry` tells of a change once a person has paused, and Enter does not wait for that
    /// pause: the words are read again here (ADR 11457).
    pub(super) fn find_what_stands(&mut self, backward: bool) {
        self.read_the_find_bar();
        self.find(backward);
    }

    /// The key that searches again; with nothing typed there is nothing to look for, so the bar asks
    /// what.
    pub(super) fn find_again(&mut self, backward: bool) {
        self.read_the_find_bar();
        if self.state.needle.is_empty() {
            self.show_the_find_bar();
        } else {
            self.find(backward);
        }
    }

    /// Takes the words in the bar where it is up and they are not those already taken.
    fn read_the_find_bar(&mut self) {
        let typed = self.ui.find_entry.text();
        if self.ui.find.is_search_mode() && typed != self.state.needle {
            self.retype(typed.to_string());
        }
    }

    /// The bar was closed, which forgets the plan and the highlights.
    pub(super) fn find_bar_closed(&mut self) {
        // Back to the page, and not to whatever follows the hidden entry in the window's order.
        self.ui.page_area.grab_focus();
        self.state.forget_the_searches();
        self.dispatch(Command::Find(Find::Stop));
        self.show_the_finds();
    }

    /// The switches beside the words: the marks on the page, the next find and the list follow them.
    fn match_as(&mut self, matching: viewer_core::Matching) {
        in_a_window::match_as(self, matching);
        self.refresh();
        self.look_at_the_finds_soon();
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

/// What stands beside the words in the bar: which find a person is on, the two switches, and the way to
/// the list of all finds.
#[derive(Debug, Clone)]
pub(super) struct Beside {
    /// *3 of 41*.
    pub(super) count: gtk4::Label,
    pub(super) whole_words: gtk4::ToggleButton,
    pub(super) same_capitals: gtk4::ToggleButton,
    pub(super) list: gtk4::Button,
}

/// `button` with `name` in it, of which a narrow window shows the beginning.
fn named<B>(button: B, name: &str, tip: &str) -> B
where
    B: IsA<gtk4::Button> + IsA<gtk4::Widget> + IsA<gtk4::Accessible>,
{
    let label = gtk4::Label::new(Some(name));
    label.set_ellipsize(pango::EllipsizeMode::End);
    label.set_width_chars(4);
    label.set_max_width_chars(i32::try_from(name.len()).unwrap_or(i32::MAX));
    button.set_child(Some(&label));
    button.set_tooltip_text(Some(tip));
    button.add_css_class("flat");
    button.add_css_class("quorra-tool");
    button.update_property(&[
        gtk4::accessible::Property::Label(name),
        gtk4::accessible::Property::Description(tip),
    ]);
    button
}

impl Beside {
    fn new() -> Self {
        // A screen reader hears of the number as it changes, without the keyboard leaving the words.
        let count = gtk4::Label::builder()
            .accessible_role(gtk4::AccessibleRole::Status)
            .ellipsize(pango::EllipsizeMode::End)
            .width_chars(8)
            .max_width_chars(44)
            .build();
        Self {
            count,
            whole_words: named(
                gtk4::ToggleButton::new(),
                find_list::WHOLE_WORDS,
                find_list::WHOLE_WORDS_TIP,
            ),
            same_capitals: named(
                gtk4::ToggleButton::new(),
                find_list::SAME_CAPITALS,
                find_list::SAME_CAPITALS_TIP,
            ),
            list: named(gtk4::Button::new(), find_list::LIST, find_list::LIST_TIP),
        }
    }

    /// The switches and the list, which a window that cannot serve them shows dimmed with the reason.
    fn cannot(&self) {
        for (button, why) in [
            (
                self.whole_words.upcast_ref::<gtk4::Button>(),
                find_list::CONFINED_SWITCHES,
            ),
            (
                self.same_capitals.upcast_ref(),
                find_list::CONFINED_SWITCHES,
            ),
            (&self.list, find_list::CONFINED),
        ] {
            button.set_sensitive(false);
            button.set_tooltip_text(Some(why));
            button.update_property(&[gtk4::accessible::Property::Description(why)]);
        }
    }

    pub(super) fn listen(&self, bar: &gtk4::SearchBar, me: &Weak<RefCell<Host>>) {
        for switch in [&self.whole_words, &self.same_capitals] {
            let (to, beside) = (me.clone(), self.clone());
            switch.connect_toggled(move |_| {
                let matching = viewer_core::Matching {
                    whole_words: beside.whole_words.is_active(),
                    same_capitals: beside.same_capitals.is_active(),
                };
                later(&to, move |host| host.match_as(matching));
            });
        }
        let to = me.clone();
        self.list.connect_clicked(move |_| {
            later(&to, |host| {
                host.window_act(viewer_host::WindowAct::ShowPanel(viewer_host::Tab::Finds));
            });
        });
        // The words' own Escape closes the bar; the buttons beside them have none.
        let keys = gtk4::EventControllerKey::new();
        let bar = bar.downgrade();
        keys.connect_key_pressed(move |keys, key, _, _| {
            // Tab goes through the bar before the window takes it for the links and fields of the page.
            let next = match key {
                gtk4::gdk::Key::Tab => gtk4::DirectionType::TabForward,
                gtk4::gdk::Key::ISO_Left_Tab => gtk4::DirectionType::TabBackward,
                gtk4::gdk::Key::Escape => {
                    if let Some(bar) = bar.upgrade() {
                        bar.set_search_mode(false);
                    }
                    return glib::Propagation::Stop;
                }
                _ => return glib::Propagation::Proceed,
            };
            if keys.widget().is_some_and(|row| row.child_focus(next)) {
                glib::Propagation::Stop
            } else {
                glib::Propagation::Proceed
            }
        });
        if let Some(row) = self.list.parent() {
            row.add_controller(keys);
        }
    }
}

/// The find bar, and it is somebody else's widget: a `GtkSearchBar` with a `GtkSearchEntry` in it,
/// so Ctrl+F, Escape, the clear icon and Ctrl+G all behave the way they do in every other GTK
/// application.
///
/// Nothing about it is drawn by this program — which is `doc/ui-boundary.md`'s whole argument,
/// applied to a find bar: what crosses from the core is the geometry of the matches and the
/// vocabulary of the search, and the *bar* is the platform's.
pub(super) fn find_bar() -> (gtk4::SearchBar, gtk4::SearchEntry, Beside) {
    let entry = gtk4::SearchEntry::new();
    entry.update_property(&[gtk4::accessible::Property::Label("Find in the Document")]);
    entry.set_hexpand(true);
    entry.set_placeholder_text(Some("Find in document"));
    let bar = gtk4::SearchBar::new();
    let beside = Beside::new();
    let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
    row.set_hexpand(true);
    row.append(&entry);
    row.append(&beside.count);
    row.append(&beside.whole_words);
    row.append(&beside.same_capitals);
    row.append(&beside.list);
    bar.set_child(Some(&row));
    bar.connect_entry(&entry);
    bar.set_show_close_button(true);
    // An entry sliding in is not on the screen before the next frame, and GTK throws away a key for one
    // that is not: the bar is there at once (ADR 11457). It still slides, in no time, since a bar that
    // appears in another way keeps its row while it is closed.
    if let Some(slides) = bar.first_child().and_downcast::<gtk4::Revealer>() {
        slides.set_transition_duration(0);
    }
    (bar, entry, beside)
}

/// The bar of a window whose pages' words are in another process: the switches and the list stand in it
/// dimmed, with the reason.
pub(crate) fn find_bar_without_a_list() -> (gtk4::SearchBar, gtk4::SearchEntry) {
    let (bar, entry, beside) = find_bar();
    beside.cannot();
    (bar, entry)
}

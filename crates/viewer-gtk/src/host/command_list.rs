//! *Find a Command…*: a list in which a person types what they want, in a window of its own or beneath
//! the field in the line of tabs (ADRs 11166, 11188).
//!
//! What is found, in which order and what each line says are [`viewer_host::command_search`]'s. A row
//! that can do nothing now is dimmed and says why beneath its name, which a menu's item here cannot.

use std::cell::RefCell;
use std::rc::Rc;

use gtk4::prelude::*;
use gtk4::{gdk, glib};
use viewer_host::command_search::{Line, PROMPT, found, nothing_found};

use super::input::SYSTEM;
use super::questions::closes_on_escape;
use super::{Host, with};

/// How far Page Up and Page Down go.
const A_PAGE: i32 = 8;

impl Host {
    /// The lines for what was typed.
    pub(super) fn command_lines(&self, typed: &str) -> Vec<Line> {
        let mut lines = found(SYSTEM, typed, &self.state.recent_commands, &|entry| {
            entry.dimmed(&self.state)
        });
        viewer_host::past::Steps::of(&self.state.viewer, self.state.documents.focused())
            .beneath(&mut lines);
        lines
    }

    /// Puts the list up, with nothing typed: beneath the field in the line of tabs where that is in
    /// sight, and else in a window of its own.
    pub(super) fn find_a_command(&self) {
        if let Some(field) = self.ui.tools.ribbon.search_in_sight() {
            field.grab_focus();
            return;
        }
        let dialog = gtk4::Window::builder()
            .title("Find a Command")
            .transient_for(&self.ui.window)
            .modal(true)
            .default_width(520)
            .default_height(560)
            .build();
        let column = gtk4::Box::new(gtk4::Orientation::Vertical, 8);
        column.set_margin_top(12);
        column.set_margin_bottom(12);
        column.set_margin_start(12);
        column.set_margin_end(12);
        let entry = gtk4::SearchEntry::new();
        entry.set_placeholder_text(Some(PROMPT));
        entry.update_property(&[gtk4::accessible::Property::Label("Find a Command")]);
        // The window under this one has the keyboard until the desktop has moved it, and what a person
        // types meanwhile comes here (ADR 11457).
        dialog.add_controller(brings_early_keys_to(&dialog, &entry));
        column.append(&entry);
        let closing = dialog.clone();
        column.append(&self.list_for(&entry, Rc::new(move || closing.close())));
        dialog.set_child(Some(&column));
        // Escape empties a search entry's search and is not passed on, so its own signal closes too.
        let closing = dialog.clone();
        entry.connect_stop_search(move |_| closing.close());
        closes_on_escape(&dialog);
        dialog.present();
        entry.grab_focus();
    }

    /// The field for a command in the line of tabs, whose list opens beneath it while it has the
    /// keyboard (ADR 10751).
    pub(super) fn search_field(&self) -> gtk4::SearchEntry {
        let entry = gtk4::SearchEntry::new();
        entry.set_placeholder_text(Some("Find a Command…"));
        entry.set_tooltip_text(Some(
            "Find a Command… (Alt+Q)\nFinds a command by what you want to do.",
        ));
        entry.set_width_chars(16);
        entry.set_max_width_chars(16);
        entry.set_valign(gtk4::Align::Center);
        entry.update_property(&[gtk4::accessible::Property::Label("Find a Command")]);
        let beneath = gtk4::Popover::new();
        // It takes no key and no press from the window: the keyboard stays in the field, and the
        // field losing it is what puts the list away.
        beneath.set_autohide(false);
        beneath.set_has_arrow(false);
        beneath.set_position(gtk4::PositionType::Bottom);
        beneath.set_parent(&entry);
        let me = self.me.clone();
        let done: Rc<dyn Fn()> = Rc::new(move || {
            let me = me.clone();
            glib::idle_add_local_once(move || {
                with(&me, |host| {
                    host.ui.page_area.grab_focus();
                });
            });
        });
        let list = self.list_for(&entry, Rc::clone(&done));
        list.set_size_request(440, 420);
        list.set_can_focus(false);
        beneath.set_child(Some(&list));
        let focus = gtk4::EventControllerFocus::new();
        let (opening, field) = (beneath.clone(), entry.clone());
        focus.connect_enter(move |_| {
            field.set_text("");
            field.emit_by_name::<()>("changed", &[]);
            opening.popup();
        });
        let (closing, field) = (beneath.clone(), entry.clone());
        focus.connect_leave(move |_| {
            closing.popdown();
            field.set_text("");
        });
        entry.add_controller(focus);
        entry.connect_stop_search(move |_| done());
        entry.connect_destroy(move |_| beneath.unparent());
        entry
    }

    /// The list of what is typed in `entry`, which moves its choice and takes it, and then calls
    /// `done` before the command is carried out.
    fn list_for(&self, entry: &gtk4::SearchEntry, done: Rc<dyn Fn()>) -> gtk4::ScrolledWindow {
        let list = gtk4::ListBox::new();
        list.set_activate_on_single_click(true);
        let none = gtk4::Label::new(None);
        none.set_wrap(true);
        none.set_margin_top(24);
        list.set_placeholder(Some(&none));
        let scroller = gtk4::ScrolledWindow::new();
        scroller.set_policy(gtk4::PolicyType::Never, gtk4::PolicyType::Automatic);
        scroller.set_vexpand(true);
        scroller.set_child(Some(&list));

        let lines = Rc::new(RefCell::new(Vec::new()));
        let fill = {
            let (lines, list, scroller) = (Rc::clone(&lines), list.clone(), scroller.clone());
            move |now: Vec<Line>, typed: &str| {
                while let Some(old) = list.row_at_index(0) {
                    list.remove(&old);
                }
                none.set_text(&nothing_found(typed));
                for line in &now {
                    list.append(&row(line));
                }
                *lines.borrow_mut() = now;
                list.select_row(list.row_at_index(0).as_ref());
                scroller.vadjustment().set_value(0.0);
            }
        };
        fill(self.command_lines(""), "");

        let me = self.me.clone();
        // At once, and not after `search-changed`'s wait: a person who types and presses Enter means the
        // words that stand there.
        entry.connect_changed(move |entry| {
            // The key that brings the keyboard to the field empties it while the window is still at that
            // key: the list is filled when the window is free.
            if me
                .upgrade()
                .is_some_and(|host| host.try_borrow_mut().is_err())
            {
                let entry = entry.clone();
                glib::idle_add_local_once(move || entry.emit_by_name::<()>("changed", &[]));
                return;
            }
            let typed = entry.text();
            with(&me, |host| fill(host.command_lines(&typed), &typed));
        });
        let choose = {
            let (me, list) = (self.me.clone(), list.clone());
            Rc::new(move || {
                let at = list
                    .selected_row()
                    .and_then(|row| usize::try_from(row.index()).ok());
                let Some(line) = at.and_then(|at| lines.borrow().get(at).cloned()) else {
                    return;
                };
                if line.dimmed.is_some() {
                    return;
                }
                done();
                let me = me.clone();
                // Once the list is gone, so that what the command shows or gives the keyboard to is
                // over the page and not beneath a window that is closing.
                glib::idle_add_local_once(move || {
                    with(&me, |host| {
                        host.state.recent_commands.used(line.entry);
                        host.choose_command(line.entry);
                    });
                });
            })
        };
        let entered = Rc::clone(&choose);
        entry.connect_activate(move |_| entered());
        list.connect_row_activated(move |list, row| {
            list.select_row(Some(row));
            choose();
        });
        entry.add_controller(moves_in(&list));
        scroller
    }
}

/// Brings a key that comes to `dialog` before it is the active window to `entry`, as if it had been typed
/// there: GTK gives a modal window the keys of the one beneath it, and to none of its fields.
fn brings_early_keys_to(
    dialog: &gtk4::Window,
    entry: &gtk4::SearchEntry,
) -> gtk4::EventControllerKey {
    let keys = gtk4::EventControllerKey::new();
    keys.set_propagation_phase(gtk4::PropagationPhase::Capture);
    let (dialog, entry) = (dialog.downgrade(), entry.downgrade());
    keys.connect_key_pressed(move |keys, _, _, _| {
        let (Some(dialog), Some(entry)) = (dialog.upgrade(), entry.upgrade()) else {
            return glib::Propagation::Proceed;
        };
        if dialog.is_active() {
            return glib::Propagation::Proceed;
        }
        let inside = entry.delegate();
        let taken = keys.forward(&entry) || inside.is_some_and(|inside| keys.forward(&inside));
        if taken {
            glib::Propagation::Stop
        } else {
            glib::Propagation::Proceed
        }
    });
    keys
}

/// The arrows and the page keys of the entry move the choice in `list`, and the keyboard stays in the
/// entry.
fn moves_in(list: &gtk4::ListBox) -> gtk4::EventControllerKey {
    let keys = gtk4::EventControllerKey::new();
    keys.set_propagation_phase(gtk4::PropagationPhase::Capture);
    let list = list.clone();
    keys.connect_key_pressed(move |_, key, _, _| {
        let by = match key {
            gdk::Key::Up => -1,
            gdk::Key::Down => 1,
            gdk::Key::Page_Up => A_PAGE.saturating_neg(),
            gdk::Key::Page_Down => A_PAGE,
            _ => return glib::Propagation::Proceed,
        };
        let at = list.selected_row().map_or(0, |row| row.index());
        let mut to = at.saturating_add(by).max(0);
        while to > at && list.row_at_index(to).is_none() {
            to = to.saturating_sub(1);
        }
        if let Some(row) = list.row_at_index(to) {
            list.select_row(Some(&row));
            bring_into_view(&list, &row);
        }
        glib::Propagation::Stop
    });
    keys
}

/// Scrolls so that `row` is seen: the list follows the keyboard's focus by itself, and the focus is in
/// the entry.
fn bring_into_view(list: &gtk4::ListBox, row: &gtk4::ListBoxRow) {
    let Some(place) = row.compute_bounds(list) else {
        return;
    };
    let scroller = list
        .ancestor(gtk4::ScrolledWindow::static_type())
        .and_downcast::<gtk4::ScrolledWindow>();
    if let Some(scroller) = scroller {
        let (top, tall) = (f64::from(place.y()), f64::from(place.height()));
        scroller.vadjustment().clamp_page(top, top + tall);
    }
}

/// One command: its picture, its name over the way to it, and its key at the end.
fn row(line: &Line) -> gtk4::ListBoxRow {
    let across = gtk4::Box::new(gtk4::Orientation::Horizontal, 12);
    across.set_margin_top(6);
    across.set_margin_bottom(6);
    across.set_margin_start(6);
    across.set_margin_end(6);
    let place = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
    place.set_size_request(20, -1);
    if let Some(picture) = super::tools::picture(line.name, viewer_host::picture::PictureSize::Row)
    {
        place.append(&picture);
    }
    across.append(&place);
    let words = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    words.set_hexpand(true);
    let name = gtk4::Label::new(Some(line.name));
    name.set_xalign(0.0);
    words.append(&name);
    let beneath = gtk4::Label::new(Some(&line.beneath()));
    beneath.set_xalign(0.0);
    beneath.set_wrap(true);
    beneath.add_css_class("caption");
    beneath.add_css_class("dim-label");
    words.append(&beneath);
    across.append(&words);
    if let Some(key) = &line.key {
        let key = gtk4::Label::new(Some(key));
        key.add_css_class("dim-label");
        across.append(&key);
    }
    if line.dimmed.is_some() {
        name.add_css_class("dim-label");
        place.set_opacity(0.5);
    }
    let row = gtk4::ListBoxRow::new();
    row.set_child(Some(&across));
    row
}

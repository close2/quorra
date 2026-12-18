//! The key table's commands as a menu bar in the header: `viewer_host::menu`'s entries, each with
//! its chord shown beside it (review 2392-Q10, ADR 4140).
//!
//! **Built once, after page one is on the screen** (`CLAUDE.md` section 2, "Nothing eager"; review
//! 2473-W06, ADR 8632). The bar is put in the header empty when the window is built and furnished
//! by [`furnish`] at the first frame on the screen — the moment §14.7's bridge waits for too — or
//! earlier where the pointer reaches the header before any frame does, which is a window whose
//! document shows no page. Measured under Xvfb at ADR 8632: building the table's model, actions and
//! bar took 46 ms (median of 25) and put a window's first frame at 178 ms against 129 ms without
//! it. The restrictions menu is built when opened because what it holds is a function of a policy;
//! this one is a fixed table, and its one toggle carries its state in a stateful action, which GTK
//! ticks by itself. So nothing here is re-read once it is built.

use std::cell::RefCell;
use std::rc::Weak;

use gtk4::prelude::*;
use gtk4::{gio, glib};

use super::input::keyval;
use super::{Host, with};

/// The action group the command menus' entries live in, inserted on the window.
pub(super) const MENU_ACTIONS: &str = "command";

/// An entry's action name inside [`MENU_ACTIONS`]: its index in [`viewer_host::menu::ENTRIES`].
fn action_name(index: usize) -> String {
    format!("entry-{index}")
}

/// The accelerator GTK shows beside an entry, in GTK's own words for it.
///
/// Shown and never installed: an accelerator set on the application would take the key before a
/// placed field with the keyboard could, and the key already reaches the table through the
/// window's controller (ADR 4140). A `GMenu` item's `accel` attribute is display only.
pub(super) fn accelerator(entry: &viewer_host::menu::Entry) -> Option<glib::GString> {
    let (key, held) = entry.chord()?;
    let mut modifiers = gtk4::gdk::ModifierType::empty();
    if held.shift {
        modifiers |= gtk4::gdk::ModifierType::SHIFT_MASK;
    }
    if held.ctrl {
        modifiers |= gtk4::gdk::ModifierType::CONTROL_MASK;
    }
    Some(gtk4::accelerator_name(keyval(key), modifiers))
}

/// The bar the command menus go in, empty until [`furnish`] fills it.
pub(super) fn command_bar() -> gtk4::PopoverMenuBar {
    gtk4::PopoverMenuBar::from_model(None::<&gio::MenuModel>)
}

/// Fills `bar` with the command menus and puts the actions their entries name on `window`; once,
/// so a second call does nothing.
pub(super) fn furnish(
    bar: &gtk4::PopoverMenuBar,
    window: &impl IsA<gtk4::Widget>,
    me: &Weak<RefCell<Host>>,
) {
    if bar.menu_model().is_some() {
        return;
    }
    let (model, actions) = command_menus(me);
    window.insert_action_group(MENU_ACTIONS, Some(&actions));
    bar.set_menu_model(Some(&model));
}

/// The command menus' model, one submenu per heading, and the actions their entries name.
pub(super) fn command_menus(me: &Weak<RefCell<Host>>) -> (gio::Menu, gio::SimpleActionGroup) {
    let actions = gio::SimpleActionGroup::new();
    let model = gio::Menu::new();
    for heading in viewer_host::menu::Heading::ALL {
        let section = gio::Menu::new();
        for (index, entry) in viewer_host::menu::ENTRIES.iter().enumerate() {
            if entry.heading != heading {
                continue;
            }
            let name = action_name(index);
            let toggle = matches!(entry.does, viewer_host::menu::Does::NullFontSubstitute);
            // A toggle starts off, which is A738's "off by default" and what `WindowState` holds
            // when a window opens.
            let action = if toggle {
                gio::SimpleAction::new_stateful(&name, None, &false.to_variant())
            } else {
                gio::SimpleAction::new(&name, None)
            };
            let listener = me.clone();
            action.connect_activate(move |action, _| {
                let mut now = None;
                with(&listener, |host| {
                    host.choose_command(index);
                    now = Some(host.state.null_font_substitute);
                });
                if toggle && let Some(now) = now {
                    action.set_state(&now.to_variant());
                }
            });
            actions.add_action(&action);
            let item =
                gio::MenuItem::new(Some(entry.label), Some(&format!("{MENU_ACTIONS}.{name}")));
            if let Some(accel) = accelerator(entry) {
                item.set_attribute_value("accel", Some(&accel.to_variant()));
            }
            section.append_item(&item);
        }
        model.append_submenu(Some(heading.title()), &section);
    }
    (model, actions)
}

impl Host {
    /// [`furnish`] over this window's bar: at the first frame on the screen, or when the pointer
    /// reaches the header before one (ADR 8632).
    pub(super) fn furnish_the_command_menus(&mut self) {
        furnish(&self.ui.commands, &self.ui.window, &self.me);
    }
}

//! The commands as two menus in the header: `viewer_host::menu`'s entries, each with its chord shown
//! beside it (review 2392-Q10, ADRs 4140, 11148).
//!
//! **Two buttons and no menu bar**, which is how GNOME's programs hold their commands: `⋮` has what
//! one does with the document, the three most wanted at its head and the headings below them, and
//! `☰`, which F10 opens, what is about the program (ADR 10750).
//!
//! **An entry that can do nothing now is not dimmed here.** A `GMenu` item has no tooltip, so a
//! dimmed one could not say why; chosen, it says the sentence ([`viewer_host::menu::chosen`]).
//!
//! **Built once, after page one is on the screen** (`CLAUDE.md` section 2, "Nothing eager"; review
//! 2473-W06, ADR 8632). The buttons are put in the header without a menu when the window is built
//! and furnished by [`CommandMenus::furnish`] at the first frame on the screen — the moment §14.7's
//! bridge waits for too — or earlier where the pointer reaches the header before any frame does,
//! which is a window whose document shows no page. Measured under Xvfb at ADR 8632: building the
//! table's model and actions took 46 ms (median of 25) and put a window's first frame at 178 ms
//! against 129 ms without it. What changes after that is the ticks, which are read when a menu
//! opens.

use std::cell::RefCell;
use std::rc::Weak;

use gtk4::prelude::*;
use gtk4::{gio, glib};
use viewer_host::menu::{ENTRIES, Entry, Heading, Needs};

use super::input::{SYSTEM, keyval};
use super::{Host, with};

/// The action group the command menus' entries live in, inserted on the window.
pub(super) const MENU_ACTIONS: &str = "command";

/// What stands at the head of the document's menu, before the headings: what a person opens a menu
/// for most often, by the labels the table has. They stand under *File* as well, where a person who
/// goes heading by heading looks for them.
const AT_THE_HEAD: [&str; 3] = ["Save", "Print…", "Details…"];

/// An entry's action name inside [`MENU_ACTIONS`]: its index in [`viewer_host::menu::ENTRIES`].
pub(super) fn action_name(index: usize) -> String {
    format!("entry-{index}")
}

/// The accelerator GTK shows beside an entry, in GTK's own words for it.
///
/// Shown and never installed: an accelerator set on the application would take the key before a
/// placed field with the keyboard could, and the key already reaches the table through the
/// window's controller (ADR 4140). A `GMenu` item's `accel` attribute is display only.
pub(super) fn accelerator(entry: &Entry) -> Option<glib::GString> {
    let (key, held) = entry.chord(SYSTEM)?;
    let mut modifiers = gtk4::gdk::ModifierType::empty();
    if held.shift {
        modifiers |= gtk4::gdk::ModifierType::SHIFT_MASK;
    }
    if held.ctrl {
        modifiers |= gtk4::gdk::ModifierType::CONTROL_MASK;
    }
    if held.alt {
        modifiers |= gtk4::gdk::ModifierType::ALT_MASK;
    }
    Some(gtk4::accelerator_name(keyval(key), modifiers))
}

/// The two buttons that open the command menus.
#[derive(Clone, Debug)]
pub(crate) struct CommandMenus {
    /// `⋮`: the commands about the document.
    pub(super) document: gtk4::MenuButton,
    /// `☰`: the commands about the program, which is the menu F10 opens.
    pub(super) program: gtk4::MenuButton,
    /// The actions the entries name, once the menus are there.
    actions: RefCell<Option<gio::SimpleActionGroup>>,
}

impl CommandMenus {
    /// The two buttons, without their menus until [`Self::furnish`].
    pub(super) fn new() -> Self {
        let button = |icon: &str, name: &str| {
            let button = gtk4::MenuButton::new();
            button.set_icon_name(icon);
            button.set_tooltip_text(Some(name));
            button.update_property(&[gtk4::accessible::Property::Label(name)]);
            button
        };
        let program = button("open-menu-symbolic", "Main Menu");
        program.set_primary(true);
        Self {
            document: button("view-more-symbolic", "Commands for This Document"),
            program,
            actions: RefCell::default(),
        }
    }

    /// Whether the menus are there to open.
    pub(super) fn is_furnished(&self) -> bool {
        self.document.menu_model().is_some()
    }

    /// Shown, or hidden as §12.2's `/HideMenubar` asks.
    pub(super) fn set_visible(&self, visible: bool) {
        self.document.set_visible(visible);
        self.program.set_visible(visible);
    }

    /// Gives the buttons their menus and puts the actions the entries name on `window`; once, so a
    /// second call does nothing.
    pub(super) fn furnish(&self, window: &impl IsA<gtk4::Widget>, me: &Weak<RefCell<Host>>) {
        if self.is_furnished() {
            return;
        }
        let actions = command_actions(me);
        window.insert_action_group(MENU_ACTIONS, Some(&actions));
        self.document.set_menu_model(Some(&document_menu()));
        self.program.set_menu_model(Some(&program_menu()));
        *self.actions.borrow_mut() = Some(actions);
        tick_as_it_opens(&self.document, me);
    }
}

/// Has the switches in the menu of `button` ticked as the window stands each time it opens: one may
/// have been moved by its key since the menu was last open.
pub(super) fn tick_as_it_opens(button: &gtk4::MenuButton, me: &Weak<RefCell<Host>>) {
    let listener = me.clone();
    button.connect_active_notify(move |button| {
        if button.is_active() {
            let menu = button.menu_model();
            with(&listener, |host| {
                host.tick_the_switches();
                if let Some(menu) = &menu {
                    host.say_what_is_undone(menu);
                }
            });
        }
    });
}

/// An action for every entry, which chooses it.
pub(super) fn command_actions(me: &Weak<RefCell<Host>>) -> gio::SimpleActionGroup {
    let actions = gio::SimpleActionGroup::new();
    for (index, entry) in ENTRIES.iter().enumerate() {
        let name = action_name(index);
        // A switch is ticked as the window stands when its menu opens ([`tick`]).
        let action = if entry.is_switch(SYSTEM) {
            gio::SimpleAction::new_stateful(&name, None, &false.to_variant())
        } else {
            gio::SimpleAction::new(&name, None)
        };
        let listener = me.clone();
        action.connect_activate(move |_, _| {
            with(&listener, |host| host.choose_command(index));
        });
        actions.add_action(&action);
    }
    actions
}

/// Whether `entry` is *Find a Command…*, which has a place of its own.
fn finds_commands(entry: &Entry) -> bool {
    entry.acts(SYSTEM) == Some(viewer_host::WindowAct::FindCommand)
}

/// The menu of `⋮`: what is wanted most, and one submenu for each heading.
pub(super) fn document_menu() -> gio::Menu {
    let menu = gio::Menu::new();
    let head = gio::Menu::new();
    for label in AT_THE_HEAD {
        for (index, entry) in ENTRIES.iter().enumerate() {
            if entry.label == label {
                head.append_item(&item(index, entry));
            }
        }
    }
    menu.append_section(None, &head);
    let headings = gio::Menu::new();
    for heading in Heading::shown() {
        let of_it = sections(
            heading
                .entries()
                .filter(|(_, entry)| !entry.is_of_the_program() && !finds_commands(entry)),
        );
        if of_it.n_items() > 0 {
            headings.append_submenu(Some(heading.title()), &of_it);
        }
    }
    menu.append_section(None, &headings);
    // At the foot, where a person who went through the headings in vain ends up.
    let foot = gio::Menu::new();
    for (index, entry) in ENTRIES.iter().enumerate() {
        if finds_commands(entry) {
            foot.append_item(&item(index, entry));
        }
    }
    menu.append_section(None, &foot);
    menu
}

/// The menu of `☰`: what is about the program.
pub(super) fn program_menu() -> gio::Menu {
    let menu = gio::Menu::new();
    for (index, entry) in ENTRIES.iter().enumerate() {
        if entry.is_of_the_program() {
            menu.append_item(&item(index, entry));
        }
    }
    menu
}

/// `entries` in the sections their lines divide them into, those inside a submenu in a menu of
/// their own.
fn sections<'a>(entries: impl Iterator<Item = (usize, &'a Entry)>) -> gio::Menu {
    let menu = gio::Menu::new();
    let mut section = gio::Menu::new();
    let mut inner: Option<(&str, gio::Menu, gio::Menu)> = None;
    menu.append_section(None, &section);
    for (index, entry) in entries {
        let within = entry.within.map(|submenu| submenu.label);
        let opens = within != inner.as_ref().map(|(label, ..)| *label);
        // The line above a submenu's first entry is above the submenu itself.
        if entry.line && (opens || within.is_none()) && section.n_items() > 0 {
            section = gio::Menu::new();
            menu.append_section(None, &section);
        }
        if opens {
            inner = within.map(|label| {
                let (whole, first) = (gio::Menu::new(), gio::Menu::new());
                whole.append_section(None, &first);
                section.append_submenu(Some(label), &whole);
                (label, whole, first)
            });
        }
        match &mut inner {
            Some((_, whole, part)) => {
                if entry.line && !opens {
                    *part = gio::Menu::new();
                    whole.append_section(None, part);
                }
                part.append_item(&item(index, entry));
            }
            None => section.append_item(&item(index, entry)),
        }
    }
    menu
}

/// Puts each of `named`, an action with its label and its item, where `menu` or a menu in it has the
/// action under another label.
fn rename(menu: &gio::MenuModel, named: &[(String, String, gio::MenuItem)]) {
    let said = |at: i32, attribute: &str| {
        menu.item_attribute_value(at, attribute, None)
            .and_then(|value| value.get::<String>())
    };
    for at in 0..menu.n_items() {
        for link in [gio::MENU_LINK_SECTION, gio::MENU_LINK_SUBMENU] {
            if let Some(inner) = menu.item_link(at, link) {
                rename(&inner, named);
            }
        }
        let action = said(at, gio::MENU_ATTRIBUTE_ACTION);
        if let Some((_, label, new)) = named
            .iter()
            .find(|(name, ..)| action.as_ref() == Some(name))
            && said(at, gio::MENU_ATTRIBUTE_LABEL).as_ref() != Some(label)
            && let Some(menu) = menu.downcast_ref::<gio::Menu>()
        {
            menu.remove(at);
            menu.insert_item(at, new);
        }
    }
}

/// One entry as a menu item: its label, its action and the chord shown beside it.
pub(super) fn item(index: usize, entry: &Entry) -> gio::MenuItem {
    let item = gio::MenuItem::new(
        Some(entry.label),
        Some(&format!("{MENU_ACTIONS}.{}", action_name(index))),
    );
    if let Some(accel) = accelerator(entry) {
        item.set_attribute_value("accel", Some(&accel.to_variant()));
    }
    item
}

impl Host {
    /// [`CommandMenus::furnish`] over this window's two buttons: at the first frame on the screen,
    /// or when the pointer reaches the header before one (ADR 8632).
    pub(super) fn furnish_the_command_menus(&mut self) {
        self.ui.commands.furnish(&self.ui.window, &self.me);
    }

    /// Has *Undo* and *Redo* in `menu` say what they would do now. A `GMenu` item cannot be changed,
    /// so one with another name takes its place; every other item stays the one it is.
    pub(super) fn say_what_is_undone(&self, menu: &gio::MenuModel) {
        let steps =
            viewer_host::past::Steps::of(&self.state.viewer, self.state.documents.focused());
        let named: Vec<_> = ENTRIES
            .iter()
            .enumerate()
            .filter(|(_, entry)| matches!(entry.needs, Needs::ToUndo | Needs::ToRedo))
            .map(|(index, entry)| {
                let new = item(index, entry);
                // An underscore of the document's is no letter to press.
                let label = entry.label_with(&steps).replace('_', "__");
                new.set_label(Some(&label));
                (format!("{MENU_ACTIONS}.{}", action_name(index)), label, new)
            })
            .collect();
        rename(menu, &named);
    }

    /// Ticks each switch's entry as the window stands.
    fn tick_the_switches(&self) {
        let actions = self.ui.commands.actions.borrow();
        let Some(actions) = actions.as_ref() else {
            return;
        };
        for (index, entry) in ENTRIES.iter().enumerate() {
            if let Some(on) = entry.checked(SYSTEM, &self.state)
                && let Some(action) = actions.lookup_action(&action_name(index))
                && let Ok(action) = action.downcast::<gio::SimpleAction>()
            {
                action.set_state(&on.to_variant());
            }
        }
    }
}

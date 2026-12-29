//! *Undo* and *Redo* say what they would do, in the window's menus and under the pointer over their
//! buttons (ADR 11256). Built on a display, under `Xvfb` in the gates.

use gtk4::gio;
use gtk4::prelude::*;
use viewer_core::{Command, Edit};
use viewer_host::menu::ENTRIES;

use super::Host;
use super::chrome_tests::{a_window, turn_until};

/// Every label in `menu` and in the menus inside it.
fn labels(menu: &gio::MenuModel) -> Vec<String> {
    let mut said = Vec::new();
    for at in 0..menu.n_items() {
        for link in [gio::MENU_LINK_SECTION, gio::MENU_LINK_SUBMENU] {
            if let Some(inner) = menu.item_link(at, link) {
                said.extend(labels(&inner));
            }
        }
        said.extend(
            menu.item_attribute_value(at, gio::MENU_ATTRIBUTE_LABEL, None)
                .and_then(|value| value.get::<String>()),
        );
    }
    said
}

/// The labels of `menu` that begin with *Undo* or *Redo*, as the menu opens over `host`.
fn opened(host: &Host, menu: &gio::MenuModel) -> Vec<String> {
    host.say_what_is_undone(menu);
    let mut said = labels(menu);
    said.retain(|label| label.starts_with("Undo") || label.starts_with("Redo"));
    said.dedup();
    said
}

#[gtk4::test]
fn undo_and_redo_say_what() {
    let host = a_window();
    turn_until(&host, "put up its first frame", |host| host.state.presented);
    let menu = super::commands::document_menu().upcast::<gio::MenuModel>();
    let mut host = host.borrow_mut();
    let large = ENTRIES
        .iter()
        .position(|entry| entry.label == "Large with Words");
    host.choose_command(large.expect("the table has it"));
    let before = labels(&menu);
    assert_eq!(opened(&host, &menu), ["Undo", "Redo"]);

    let note = Edit::Note {
        at: (100.0, 100.0),
        text: "ask_Ada".to_owned(),
    };
    host.state.viewer.handle(Command::Edit(note)).for_each(drop);
    host.show_the_tools();
    // The document calls its first page *Cover*. The underscore is doubled, or the letter after it would be one to press.
    assert_eq!(
        opened(&host, &menu),
        ["Undo: note \"ask__Ada\" on page Cover", "Redo"]
    );
    let tip = host
        .ui
        .tools
        .ribbon
        .lamps()
        .iter()
        .find(|lamp| ENTRIES[lamp.index].label == "Undo")
        .and_then(|lamp| lamp.button.tooltip_text());
    assert_eq!(
        tip.as_deref(),
        Some("Undo (Ctrl+Z)\nTakes back: note \"ask_Ada\" on page Cover.")
    );

    host.state.viewer.handle(Command::Undo).for_each(drop);
    assert_eq!(
        opened(&host, &menu),
        ["Undo", "Redo: note \"ask__Ada\" on page Cover"]
    );
    host.state.viewer.handle(Command::Redo).for_each(drop);
    host.state.viewer.handle(Command::Undo).for_each(drop);
    host.state.viewer.handle(Command::Undo).for_each(drop);
    assert_eq!(labels(&menu).len(), before.len(), "and nothing else moved");
}

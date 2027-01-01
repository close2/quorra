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
    host.state
        .viewer
        .handle(Command::Edit(note))
        .into_iter()
        .for_each(drop);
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

    host.state
        .viewer
        .handle(Command::Undo)
        .into_iter()
        .for_each(drop);
    assert_eq!(
        opened(&host, &menu),
        ["Undo", "Redo: note \"ask__Ada\" on page Cover"]
    );
    host.state
        .viewer
        .handle(Command::Redo)
        .into_iter()
        .for_each(drop);
    host.state
        .viewer
        .handle(Command::Undo)
        .into_iter()
        .for_each(drop);
    host.state
        .viewer
        .handle(Command::Undo)
        .into_iter()
        .for_each(drop);
    assert_eq!(labels(&menu).len(), before.len(), "and nothing else moved");
}

/// *What I Changed* stands in the panel once it is asked for, follows what is done without being built
/// again, and takes a change back from inside its line (ADR 11280).
#[gtk4::test]
fn what_was_changed_is_listed_and_followed() {
    use viewer_host::RowAction;

    let host = a_window();
    turn_until(&host, "put up its first frame", |host| host.state.presented);
    let note = |text: &str| {
        Command::Edit(Edit::Note {
            at: (100.0, 100.0),
            text: text.to_owned(),
        })
    };
    {
        let mut host = host.borrow_mut();
        host.dispatch(note("one"));
        assert!(host.state.changes_shown.is_none(), "nobody looks");
        let entry = ENTRIES
            .iter()
            .position(|entry| entry.label == "What I Changed");
        host.choose_command(entry.expect("the table has it"));
    }
    turn_until(&host, "listed the change", |host| {
        host.state.changes_shown.is_some_and(|count| count > 0)
    });
    let built = host.borrow().changes.clone().expect("a tree");
    assert_eq!(built.lines(), ["Note \"one\"", "The Document as Opened"]);
    host.borrow_mut().dispatch(note("two"));
    // The same tree, not another one: `built` sees the new line.
    assert_eq!(
        built.lines(),
        ["Note \"two\"", "Note \"one\"", "The Document as Opened"]
    );
    let opened = viewer_core::Moment::default();
    let act = host.borrow().row_sink();
    act(&RowAction::BackTo(opened));
    assert_eq!(host.borrow().state.viewer.past(super::DOCUMENT).len(), 2);
    assert!(
        host.borrow()
            .state
            .viewer
            .past(super::DOCUMENT)
            .iter()
            .all(|entry| entry.taken_back)
    );
}

/// Turned to by hand, the panel has the list as well: nobody has to ask for it by its name.
#[gtk4::test]
fn the_list_is_filled_as_its_panel_is_turned_to() {
    let host = a_window();
    turn_until(&host, "put up its first frame", |host| host.state.presented);
    let tabs = {
        let mut host = host.borrow_mut();
        host.dispatch(Command::Edit(Edit::Note {
            at: (100.0, 100.0),
            text: "one".to_owned(),
        }));
        host.ui
            .tabs
            .set_current_page(Some(super::panels::notebook_page(viewer_host::Tab::Pages)));
        host.panel_wanted = true;
        host.apply_chrome();
        assert!(host.state.changes_shown.is_none());
        host.ui.tabs.clone()
    };
    tabs.set_current_page(Some(super::panels::notebook_page(
        viewer_host::Tab::Document,
    )));
    turn_until(&host, "listed the change", |host| {
        host.state.changes_shown.is_some_and(|count| count > 0)
    });
}

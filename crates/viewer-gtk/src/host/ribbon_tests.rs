//! The large form of the tools in a window: made when a person asks for it, and never before
//! page one (ADRs 11127, 11188). Built on a display, under `Xvfb` in the gates.

use std::cell::RefCell;
use std::rc::Rc;

use gtk4::gdk::{Key, ModifierType};
use gtk4::prelude::*;
use viewer_host::menu::{ENTRIES, Task};
use viewer_host::ribbon::Shape;
use viewer_host::tools::{Body, Form};

use super::Host;
use super::chrome_tests::{a_window, turn_until};

/// Chooses the command called `label`, and lets the window show what came of it.
fn choose(host: &Rc<RefCell<Host>>, label: &str) {
    let index = ENTRIES
        .iter()
        .position(|entry| entry.label == label)
        .expect("the entry is in the table");
    let mut host = host.borrow_mut();
    host.choose_command(index);
    host.show_the_tools();
}

/// A window with page one up and its tools large.
fn a_large_window() -> Rc<RefCell<Host>> {
    let host = a_window();
    turn_until(&host, "put up its first frame", |host| host.state.presented);
    choose(&host, "Large with Words");
    host
}

/// Presses `key` with the window's own first look at it.
fn press(host: &Rc<RefCell<Host>>, key: Key, held: ModifierType) -> bool {
    let mut host = host.borrow_mut();
    let taken = host.tool_key(key, 0, held);
    host.show_the_tools();
    taken
}

/// **No tab and no picture of the ribbon is made before page one is up, nor after it until a person
/// asks**; a tab's groups are made when it is opened, and are kept.
#[gtk4::test]
fn the_ribbon_is_made_when_it_is_asked_for() {
    let host = a_window();
    assert!(!host.borrow().ui.tools.ribbon.is_built());
    turn_until(&host, "put up its first frame", |host| host.state.presented);
    assert!(!host.borrow().ui.tools.ribbon.is_built(), "nobody asked");
    assert!(!host.borrow().ui.tools.ribbon.room.is_visible());

    choose(&host, "Large with Words");
    let borrowed = host.borrow();
    let ribbon = &borrowed.ui.tools.ribbon;
    assert!(ribbon.is_built());
    assert!(ribbon.room.is_visible());
    let tabs: Vec<Task> = ribbon.tabs().iter().map(|(task, _)| *task).collect();
    assert_eq!(tabs, viewer_host::ribbon::tabs().collect::<Vec<_>>());
    let groups: Vec<&str> = ribbon.shapes().iter().map(|(name, _)| *name).collect();
    let model: Vec<&str> = viewer_host::ribbon::groups(Task::Read)
        .iter()
        .map(|group| group.name)
        .collect();
    assert_eq!(groups, model);
}

/// **One command changes the form and nothing a person was doing is lost**: the page they were on,
/// the tab they were in, and the entry they type a page in, which is one entry in both forms.
#[gtk4::test]
fn a_change_of_form_loses_nothing() {
    let host = a_window();
    turn_until(&host, "put up its first frame", |host| host.state.presented);
    host.borrow_mut().take_typed(true, "2");
    host.borrow_mut().show_the_tools();
    let entry = host.borrow().ui.tools.page_entry().expect("the entry");
    let page = entry.text();
    assert_ne!(page, "Cover", "the page was turned");

    choose(&host, "Large with Words");
    assert_eq!(entry.text(), page);
    assert_eq!(host.borrow().ui.tools.page_entry().as_ref(), Some(&entry));
    assert!(entry.is_ancestor(&host.borrow().ui.tools.ribbon.room));

    host.borrow_mut().press_the_tab(Task::Comment);
    choose(&host, "Small in One Row");
    let host = host.borrow();
    assert_eq!(host.state.tools.form, Form::Small);
    assert_eq!(host.state.tools.task, Task::Comment);
    assert!(!host.ui.tools.ribbon.room.is_visible());
    assert!(host.ui.tools.bar.is_visible());
    assert!(!entry.is_ancestor(&host.ui.tools.ribbon.room));
}

/// **Every tab and every button has its name for a screen reader**, and a button that cannot be
/// pressed says why in its tip.
#[gtk4::test]
fn the_ribbon_is_named() {
    let host = a_large_window();
    let tabs = host.borrow().ui.tools.ribbon.tabs();
    for (task, tab) in &tabs {
        assert!(
            gtk4::test_accessible_has_property(tab, gtk4::AccessibleProperty::Label),
            "{task:?} has no accessible label"
        );
        assert_eq!(tab.accessible_role(), gtk4::AccessibleRole::Tab);
        // The open tab pressed again folds the tools away.
        if host.borrow().state.tools.task != *task {
            host.borrow_mut().press_the_tab(*task);
        }
        let mut borrowed = host.borrow_mut();
        borrowed.show_the_tools();
        for lamp in borrowed.ui.tools.ribbon.lamps() {
            let entry = &ENTRIES[lamp.index];
            assert!(
                gtk4::test_accessible_has_property(&lamp.button, gtk4::AccessibleProperty::Label),
                "{} has no accessible label",
                entry.label
            );
            let tip = lamp.button.tooltip_text().map_or_default(String::from);
            assert!(tip.starts_with(entry.label), "{}: {tip}", entry.label);
            if !lamp.button.is_sensitive() {
                assert!(tip.lines().count() > 1, "{} is dimmed: {tip}", entry.label);
            }
        }
    }
}

/// **The keyboard reaches a command by letters, folds the tools and brings them back**, and what is
/// folded comes over the page and goes with Escape (ADR 11127).
#[gtk4::test]
fn letters_and_the_fold_are_keys() {
    let host = a_large_window();
    assert!(press(&host, Key::c, ModifierType::ALT_MASK));
    assert_eq!(host.borrow().state.tools.task, Task::Comment);
    assert!(press(&host, Key::Escape, ModifierType::empty()));

    assert!(press(&host, Key::F1, ModifierType::CONTROL_MASK));
    assert_eq!(host.borrow().state.tools.body, Body::Folded);
    assert!(!host.borrow().ui.tools.ribbon.over_the_page.is_visible());
    assert!(press(&host, Key::e, ModifierType::ALT_MASK));
    assert!(host.borrow().ui.tools.ribbon.over_the_page.is_visible());
    for _ in 0..3 {
        press(&host, Key::Escape, ModifierType::empty());
    }
    assert!(!host.borrow().ui.tools.ribbon.over_the_page.is_visible());
    assert_eq!(host.borrow().state.tools.body, Body::Folded);
    assert!(press(&host, Key::F1, ModifierType::CONTROL_MASK));
    assert_eq!(host.borrow().state.tools.body, Body::Open);
}

/// **A narrow window keeps every group**, smaller or as one button, and a wide one shows the
/// first of them large.
#[gtk4::test]
fn the_groups_give_way_as_the_window_narrows() {
    let host = a_large_window();
    let shapes_at = |width: i32| {
        turn_until(&host, "took its width", |host| {
            // Asked on every turn: a size asked for before the window has its first one is lost.
            host.ui.window.set_default_size(width, 600);
            host.ui.tools.ribbon.room.width().abs_diff(width) < 40
        });
        host.borrow().ui.tools.ribbon.fit();
        host.borrow().ui.tools.ribbon.shapes()
    };
    let wide = shapes_at(1270);
    let narrow = shapes_at(800);
    let names = |shapes: &[(&'static str, Shape)]| -> Vec<&'static str> {
        shapes.iter().map(|(name, _)| *name).collect()
    };
    assert_eq!(names(&wide), names(&narrow));
    assert_eq!(wide[0].1, Shape::Large, "{wide:?}");
    assert_ne!(narrow[0].1, Shape::Large, "{narrow:?}");
}

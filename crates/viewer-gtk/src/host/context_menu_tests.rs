//! The menu of a right click in a window: made when a person asks for it, with the lines of
//! `viewer_host::context_menu`, and doing what they say (ADR 11212). Built on a display, under
//! `Xvfb` in the gates.

use std::cell::RefCell;
use std::rc::Rc;

use gtk4::gdk::{Key, ModifierType};
use gtk4::prelude::*;
use viewer_core::{Answer, Command, Holding, Query, Selection};
use viewer_host::menu::ENTRIES;

use super::Host;
use super::chrome_tests::{a_window, turn_until};
use super::context_menu::{Resting, Tells};

/// Every widget of the kind `T` at or beneath `widget`.
pub(super) fn every<T: IsA<gtk4::Widget>>(widget: &gtk4::Widget) -> Vec<T> {
    let mut found: Vec<T> = widget.downcast_ref::<T>().cloned().into_iter().collect();
    let mut child = widget.first_child();
    while let Some(widget) = child {
        found.extend(every::<T>(&widget));
        child = widget.next_sibling();
    }
    found
}

/// The menus that stand over the page or the tabs.
pub(super) fn menus(host: &Rc<RefCell<Host>>) -> Vec<gtk4::PopoverMenu> {
    let host = host.borrow();
    let page: &gtk4::Widget = host.ui.page_area.upcast_ref();
    let tabs: &gtk4::Widget = host.ui.documents.upcast_ref();
    [page, tabs]
        .into_iter()
        .flat_map(|over| {
            let mut own = Vec::new();
            let mut child = over.first_child();
            while let Some(widget) = child {
                own.extend(widget.downcast_ref::<gtk4::PopoverMenu>().cloned());
                child = widget.next_sibling();
            }
            own
        })
        .collect()
}

/// The words of a menu's lines, group by group.
pub(super) fn lines(menu: &gtk4::PopoverMenu) -> Vec<Vec<String>> {
    let model = menu.menu_model().expect("the menu has a model");
    (0..model.n_items())
        .filter_map(|group| model.item_link(group, "section"))
        .map(|group| {
            (0..group.n_items())
                .filter_map(|line| group.item_attribute_value(line, "label", None))
                .filter_map(|label| label.get::<String>())
                .collect()
        })
        .collect()
}

fn entry(label: &str) -> usize {
    ENTRIES
        .iter()
        .position(|entry| entry.label == label)
        .expect("the table has it")
}

/// Chooses the line called `label` as a click on it does.
fn choose(menu: &gtk4::PopoverMenu, label: &str) {
    menu.activate_action(&format!("under.line-{}", entry(label)), None)
        .expect("the menu has the line");
}

fn shown(host: &Rc<RefCell<Host>>) {
    turn_until(host, "put up its first frame", |host| host.state.presented);
}

/// The middle of the first marked line, in device pixels of the viewport.
fn on_the_marking(host: &Host) -> Option<(f32, f32)> {
    let Answer::Selected(selected) = host.state.viewer.query(Query::Selection) else {
        return None;
    };
    let quad = selected.quads.first()?;
    Some((
        f32::midpoint(quad[0], quad[4]),
        f32::midpoint(quad[1], quad[5]),
    ))
}

/// Marks everything, and gives a point inside the marking in logical pixels.
fn marked(host: &Rc<RefCell<Host>>) -> (f64, f64) {
    host.borrow_mut().dispatch(Command::Select(Selection::All));
    let host = host.borrow();
    let (x, y) = on_the_marking(&host).expect("the page has words");
    (f64::from(x) / host.scale, f64::from(y) / host.scale)
}

/// **Nothing of it is made before the first right click**, and what was made goes when it closes.
#[gtk4::test]
fn the_menu_is_made_when_it_is_asked_for() {
    let host = a_window();
    assert_eq!(menus(&host).len(), 0);
    shown(&host);
    assert!(menus(&host).is_empty(), "nobody asked");

    host.borrow_mut().menu_at(3.0, 3.0);
    let open = menus(&host);
    assert_eq!(open.len(), 1);
    assert_eq!(
        lines(&open[0]),
        [
            vec!["Select All", "Note", "Text Box"],
            vec![
                "Fit Page",
                "Fit Width",
                "Rotate View Left",
                "Rotate View Right"
            ]
        ]
    );
    open[0].popdown();
    let page = host.borrow().ui.page_area.clone();
    turn_until(&host, "let go of the menu", |_| {
        let mut child = page.first_child();
        while let Some(widget) = child {
            if widget.is::<gtk4::PopoverMenu>() {
                return false;
            }
            child = widget.next_sibling();
        }
        true
    });
}

/// **At marked words the first line is small pictures**, each with its name for a person who does not
/// see it and for one who does not know it, and the marking stays.
#[gtk4::test]
fn marked_words_have_a_row_of_pictures() {
    let host = a_window();
    shown(&host);
    let (x, y) = marked(&host);
    host.borrow_mut().menu_at(x, y);
    let menu = menus(&host).pop().expect("the menu is open");
    let pictures: Vec<gtk4::Button> = every::<gtk4::Button>(menu.upcast_ref())
        .into_iter()
        .filter(|button| button.action_name().is_some())
        .collect();
    let names: Vec<_> = pictures
        .iter()
        .filter_map(WidgetExt::tooltip_text)
        .collect();
    assert_eq!(
        names,
        [
            "Copy",
            "Highlight",
            "Underline",
            "Wavy Underline",
            "Strike Out",
            "Note"
        ]
    );
    assert_eq!(lines(&menu), [vec![], vec!["Find…", "Black Out…"]]);
    assert!(
        on_the_marking(&host.borrow()).is_some(),
        "the marking stays"
    );

    choose(&menu, "Highlight");
    // Asked anew each time: the window is still finding its size, and the page moves with it.
    turn_until(&host, "highlighted the words", |host| {
        on_the_marking(host).is_some_and(|at| {
            let there = host.state.viewer.query(Query::Annotation(Holding::At(at)));
            matches!(there, Answer::Annotation { .. })
        })
    });
}

/// The menu key and Shift with F10 open it with nothing under the pointer; F10 alone is not one.
#[gtk4::test]
fn the_keyboard_opens_it() {
    let host = a_window();
    shown(&host);
    assert!(!host.borrow_mut().menu_key(Key::F10, ModifierType::empty()));
    assert_eq!(menus(&host).len(), 0);
    assert!(host.borrow_mut().menu_key(Key::Menu, ModifierType::empty()));
    let first = menus(&host).pop().expect("the menu is open");
    // An open menu holds the keyboard once the display has shown it, and its keys are its own.
    first.popdown();
    turn_until(&host, "gave the keyboard back", |host| {
        GtkWindowExt::focus(&host.ui.window)
            .is_none_or(|at| at.ancestor(gtk4::Popover::static_type()).is_none())
    });
    marked(&host);
    assert!(
        host.borrow_mut()
            .menu_key(Key::F10, ModifierType::SHIFT_MASK)
    );
    let menu = menus(&host).pop().expect("the menu is open");
    assert_eq!(
        lines(&menu).last(),
        Some(&vec!["Find…".to_owned(), "Black Out…".to_owned()])
    );
}

/// A line of the page's menu does what it does in the menus of the window.
#[gtk4::test]
fn a_line_is_the_command_of_that_name() {
    let host = a_window();
    shown(&host);
    host.borrow_mut().menu_at(3.0, 3.0);
    let menu = menus(&host).pop().expect("the menu is open");
    choose(&menu, "Text Box");
    turn_until(&host, "took the tool up", |host| {
        host.state.showing.annotating.is_armed()
    });
}

/// **A press that lasts is a menu and not a press on the page**; one that moves or is lifted is told
/// from where it began. A mouse's is told at once.
#[test]
fn a_finger_s_press_waits() {
    let resting = Resting::default();
    assert!(resting.begins(false, (5.0, 5.0)));
    assert_eq!(resting.goes_on(1.0, 0.0, false), Tells::This);

    assert!(!resting.begins(true, (5.0, 6.0)));
    assert_eq!(resting.goes_on(1.0, 1.0, false), Tells::Nothing);
    assert_eq!(
        resting.goes_on(40.0, 1.0, false),
        Tells::PressedFirst(5.0, 6.0)
    );
    assert_eq!(resting.goes_on(41.0, 1.0, false), Tells::This);

    assert!(!resting.begins(true, (5.0, 6.0)));
    assert_eq!(
        resting.goes_on(0.0, 0.0, true),
        Tells::PressedFirst(5.0, 6.0)
    );

    assert!(!resting.begins(true, (5.0, 6.0)));
    assert!(resting.lasts());
    assert_eq!(resting.goes_on(40.0, 1.0, false), Tells::Nothing);
    assert_eq!(resting.goes_on(40.0, 1.0, true), Tells::Nothing);
}

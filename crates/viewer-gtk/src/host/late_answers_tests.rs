//! The window over a worker as a person has it: nothing waits, and what was asked is answered at a later turn
//! of the loop (ADR 11641). The rest of the suite, run over workers, waits for every answer and so cannot
//! see what goes wrong between two of them. Built on a display, under `Xvfb` in the gates.

use gtk4::prelude::*;
use viewer_core::{Answer, Query};

use super::Host;
use super::chrome_tests::{a_window_on, turn_until};
use super::hearing::Later;
use super::print_losses_tests::written;
use crate::scratch_dir::ScratchFile;

/// A page of two words with a text field `name` that holds nothing, a link and a note.
pub(super) fn a_form(name: &str) -> ScratchFile {
    let line = "BT /F 20 Tf 20 200 Td (two words) Tj ET";
    let contents = format!("<< /Length {} >>\nstream\n{line}\nendstream", line.len());
    ScratchFile::holding(
        "viewer-gtk-late",
        &format!("{name}.pdf"),
        written(&[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] /DA (/F 12 Tf 0 g) \
             /DR << /Font << /F 5 0 R >> >> >> >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Annots [4 0 R 7 0 R 8 0 R 9 0 R] /Contents 6 0 R \
             /Resources << /Font << /F 5 0 R >> >> >>",
            "<< /Type /Annot /Subtype /Widget /P 3 0 R /F 4 /FT /Tx /T (name) \
             /Rect [20 350 220 380] /DA (/F 12 Tf 0 g) >>",
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>",
            &contents,
            "<< /Type /Annot /Subtype /Link /P 3 0 R /F 4 /Rect [20 300 220 330] /Border [0 0 0] \
             /A << /S /URI /URI (https://example.org/) >> >>",
            "<< /Type /Annot /Subtype /Text /P 3 0 R /F 28 /Rect [300 300 320 320] /Name /Note \
             /T (Ada) /Contents (Is this right?) /Popup 9 0 R >>",
            "<< /Type /Annot /Subtype /Popup /P 3 0 R /Rect [320 200 390 290] /Parent 8 0 R >>",
        ]),
    )
}

/// Whether the window has the size the display gave it and has heard all it asked: a point of the page is
/// then where it was a moment ago.
pub(super) fn rests(host: &Host) -> bool {
    let (viewer, page) = (&host.state.viewer, &host.ui.page_area);
    #[expect(clippy::cast_possible_truncation, reason = "a width inside a window")]
    let shown = (f64::from(host.state.viewport.0) / host.scale).round() as i32;
    page.is_mapped() && shown == page.width() && !viewer.waits() && !viewer.owes_an_answer()
}

/// The control over the field.
fn the_line(host: &Host) -> Option<gtk4::Entry> {
    host.placed
        .iter()
        .find_map(|placed| placed.widget.downcast_ref::<gtk4::Entry>().cloned())
}

/// What the field holds, as the viewer said last.
fn holds(host: &Host) -> Option<String> {
    let Answer::Fields(fields) = host.state.viewer.query(Query::Fields) else {
        return None;
    };
    fields
        .first()?
        .value
        .as_ref()
        .map(|value| value.text.clone())
}

/// Each letter is put behind what the control shows, which no answer from before the letter writes over;
/// and a save made at once behind them has them all.
#[gtk4::test]
fn letters_typed_faster_than_they_are_answered_all_stay() {
    let _later = Later::from_now_on();
    let document = a_form("letters");
    let host = a_window_on(&document);
    turn_until(&host, "placed the field", |host| the_line(host).is_some());
    let line = the_line(&host.borrow()).expect("the field was placed above");
    let context = gtk4::glib::MainContext::default();
    let word = "answered later";
    let mut waited = 0_u32;
    for letter in word.chars() {
        line.insert_text(&letter.to_string(), &mut -1);
        waited = waited.saturating_add(u32::from(host.borrow().state.viewer.waits()));
        for _ in 0..3 {
            context.iteration(false);
        }
    }
    assert_eq!(line.text(), word);
    assert!(waited > 0, "no answer was late, so this showed nothing");
    turn_until(&host, "heard of the last letter", |host| {
        holds(host).as_deref() == Some(word)
    });
    assert_eq!(line.text(), word);
}

/// The editor comes up over a box that was drawn as soon as the worker has said where it is, and keeps what
/// is typed into it.
#[gtk4::test]
fn a_box_made_by_key_is_typed_into() {
    let _later = Later::from_now_on();
    let document = a_form("box");
    let host = a_window_on(&document);
    turn_until(&host, "put up its first frame and rests", |host| {
        host.state.presented && rests(host)
    });
    let tool = viewer_host::menu::ENTRIES
        .iter()
        .position(|entry| entry.label == "Text Box")
        .expect("the table has it");
    host.borrow_mut().choose_command(tool);
    assert!(
        host.borrow_mut()
            .key(gtk4::gdk::Key::Return, viewer_host::Modifiers::NONE)
    );
    turn_until(&host, "put up the editor", |host| {
        host.text_box_editor.is_some()
    });
    let buffer = host
        .borrow()
        .text_box_editor
        .as_ref()
        .expect("it came up above")
        .buffer();
    let context = gtk4::glib::MainContext::default();
    for letter in ["o", "n", "e"] {
        buffer.insert_at_cursor(letter);
        context.iteration(false);
    }
    turn_until(&host, "heard of the last letter", |host| {
        !host.state.viewer.waits() && !host.state.viewer.owes_an_answer()
    });
    assert!(host.borrow().text_box_editor.is_some(), "it stays up");
    assert_eq!(super::notes::all_of(&buffer), "one");
}

/// Ctrl+A and Ctrl+C one behind the other: nobody has said yet what is selected, and the copy waits for it
/// and is made.
#[gtk4::test]
fn a_copy_right_behind_the_selection_is_made() {
    let _later = Later::from_now_on();
    let document = a_form("copy");
    let host = a_window_on(&document);
    turn_until(&host, "put up its first frame", |host| host.state.presented);
    for key in [gtk4::gdk::Key::a, gtk4::gdk::Key::c] {
        host.borrow_mut().key(key, viewer_host::Modifiers::CTRL);
    }
    turn_until(&host, "copied", |host| {
        host.ui.status.text().starts_with("copied 9 characters")
    });
}

/// §12.5.1's Tab gives the keyboard to the control over the field it reaches, though the worker says only
/// later which that is; a letter pressed in between is said to be nothing, since it may have been text.
#[gtk4::test]
fn the_keyboard_follows_a_tab_that_is_answered_later() {
    let _later = Later::from_now_on();
    let document = a_form("tab");
    let host = a_window_on(&document);
    turn_until(&host, "placed the field and rests", |host| {
        the_line(host).is_some() && rests(host)
    });
    let line = the_line(&host.borrow()).expect("the field was placed above");
    let none = viewer_host::Modifiers::default();
    host.borrow_mut().key(gtk4::gdk::Key::Tab, none);
    // A worker on a fast machine may have answered within the key's own turn of the loop.
    if host.borrow().state.keyboard_is_owed() {
        host.borrow_mut().key(gtk4::gdk::Key::_1, none);
        assert_eq!(
            host.borrow().ui.status.text(),
            viewer_host::in_order::KEYBOARD_NOT_SETTLED
        );
    }
    turn_until(&host, "gave the field the keyboard", |host| {
        let focused = GtkWindowExt::focus(&host.ui.window);
        focused.is_some_and(|focused| {
            focused == *line.upcast_ref::<gtk4::Widget>() || focused.is_ancestor(&line)
        })
    });
    assert!(!host.borrow().state.keyboard_is_owed());
    // What comes of a letter takes no control down either, so the next one goes where this one went.
    line.insert_text("x", &mut -1);
    turn_until(&host, "heard of the letter", |host| {
        holds(host).as_deref() == Some("x") && !host.state.viewer.waits()
    });
    assert_eq!(the_line(&host.borrow()), Some(line));
}

/// A right click on a link that nothing was asked about yet opens the link's menu, and not the page's: it
/// opens once the worker has said what is there.
#[gtk4::test]
fn a_menu_is_of_what_is_said_to_be_under_it() {
    let _later = Later::from_now_on();
    let document = a_form("menu");
    let host = a_window_on(&document);
    turn_until(&host, "placed the field and rests", |host| {
        the_line(host).is_some() && rests(host)
    });
    let Answer::Geometry(page) = host.borrow().state.viewer.query(Query::PageGeometry(0)) else {
        panic!("the page stands on the screen");
    };
    // The link's middle is 120 units from the page's left edge and 85 from its upper one.
    let place = |origin: f32, units: f32| {
        f64::from(units.mul_add(page.scale, origin)) / host.borrow().scale
    };
    let at = (place(page.origin.0, 120.0), place(page.origin.1, 85.0));
    host.borrow_mut().menu_at(at.0, at.1);
    turn_until(&host, "opened the menu", |host| host.menu_awaits.is_none());
    let menu = super::context_menu_tests::menus(&host)
        .pop()
        .expect("the menu is open");
    let lines = super::context_menu_tests::lines(&menu).concat();
    assert!(
        lines.iter().any(|line| line == "Follow the Link"),
        "the page's menu stood over a link: {lines:?}"
    );
    menu.popdown();
}

/// A click on a note that nothing was asked about yet puts up the note's box.
#[gtk4::test]
fn a_note_clicked_before_it_is_known_has_its_box() {
    let _later = Later::from_now_on();
    let document = a_form("note");
    let host = a_window_on(&document);
    turn_until(&host, "put up its first frame and rests", |host| {
        host.state.presented && rests(host)
    });
    let Answer::Geometry(page) = host.borrow().state.viewer.query(Query::PageGeometry(0)) else {
        panic!("the page stands on the screen");
    };
    // The note keeps its size whatever the scale is (Table 167), and stands at 300 units from the page's left
    // edge and 80 from its upper one.
    let place = |origin: f32, units: f32| {
        f64::from(units.mul_add(page.scale, origin)) / host.borrow().scale
    };
    let at = (place(page.origin.0, 303.0), place(page.origin.1, 83.0));
    for action in [
        viewer_core::PointerAction::Pressed,
        viewer_core::PointerAction::Released,
    ] {
        host.borrow_mut().pointer(at.0, at.1, action);
    }
    turn_until(&host, "put up the note's box", |host| {
        host.state.showing.noting.is_open()
    });
}

/// *Make Smaller…* asks whether the document may be changed and then for its bytes: the dialogue is there with
/// the bytes, though the viewer says nothing of the document while it is saved.
#[gtk4::test]
fn the_dialogue_of_a_smaller_copy_comes_with_the_bytes() {
    let _later = Later::from_now_on();
    let document = a_form("smaller");
    let host = a_window_on(&document);
    turn_until(&host, "came to rest", rests);
    host.borrow_mut()
        .window_act(viewer_host::WindowAct::MakeSmaller);
    turn_until(&host, "opened the dialogue", |host| {
        host.state.smaller.is_some()
    });
}

/// *Take Out What Is Marked…* likewise: what is marked is asked before the bytes are, and nothing is said of
/// it while they are made.
#[gtk4::test]
fn the_dialogue_of_what_is_taken_out_comes_with_the_bytes() {
    let _later = Later::from_now_on();
    let marked = written(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Annots [4 0 R] >>",
        "<< /Type /Annot /Subtype /Redact /P 3 0 R /Rect [20 20 120 60] /IC [0 0 0] >>",
    ]);
    let document = ScratchFile::holding("viewer-gtk-late", "marked.pdf", marked);
    let host = a_window_on(&document);
    turn_until(&host, "came to rest", rests);
    host.borrow_mut()
        .window_act(viewer_host::WindowAct::BlackOut(
            viewer_host::blackout::Act::TakeOut,
        ));
    turn_until(&host, "opened the dialogue", |host| {
        host.state.smaller.is_some()
    });
}

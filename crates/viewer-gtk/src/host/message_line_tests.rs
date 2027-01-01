//! The line above the page in this window (ADR 11213): nothing before page one, one line in a row of
//! its own, a page that keeps its place, the rest behind one button, and *Notices*. Built on a display,
//! under `Xvfb` in the gates.

use crate::scratch_dir::ScratchFile;
use std::cell::RefCell;
use std::rc::Rc;

use gtk4::prelude::*;
use viewer_core::{Answer, Command, Query, RotateView, Zoom};
use viewer_host::message_line::about;
use viewer_host::native_window::NativeWindow;

use super::Host;
use super::chrome_tests::{a_window_on, a_window_opening_beside, taken_in, turn_until};
use super::context_menu_tests::every;
use super::print_losses_tests::written;

/// A document of one page and `catalog`, whose cross-reference table is lost where `damaged`.
fn document(name: &str, catalog: &str, damaged: bool) -> ScratchFile {
    let path = ScratchFile::new("viewer-gtk-message", &format!("{name}.pdf"));
    let mut bytes = written(&[
        &format!("<< /Type /Catalog /Pages 2 0 R {catalog} >>"),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 900] >>",
        "<< /FT /Tx /T (name) >>",
    ]);
    if damaged {
        let at = bytes
            .windows(9)
            .rposition(|window| window == b"startxref")
            .expect("the file has one");
        bytes.truncate(at);
        bytes.extend_from_slice(b"startxref\n999999\n%%EOF\n");
    }
    std::fs::write(&path, bytes).expect("the temporary directory takes a document");
    path
}

/// The window over `path`, presented; nothing stands above its page before the page is seen.
fn presented(path: &std::path::Path) -> Rc<RefCell<Host>> {
    let host = a_window_on(path);
    host.borrow().ui.window.present();
    turn_until(&host, "showed page one", |host| {
        let seen = !host.state.showing.report_due.is_owed();
        assert!(
            seen || host.ui.message.line().is_none(),
            "a line stood before page one was seen"
        );
        seen
    });
    let _ = std::fs::remove_file(path);
    host
}

/// Turns the loop until the report on the document is in. It is made beside the window, and until it is in
/// a line may still come: its row is kept whatever moves (ADR 11213).
fn reported(host: &Rc<RefCell<Host>>) {
    turn_until(host, "had its report", |host| {
        let document = host.state.documents.focused();
        host.state.viewer.report_is_made(document)
    });
}

/// The number of the line in front.
fn front(host: &Host) -> u64 {
    let document = host.state.documents.focused();
    let front = host.state.messages.front(document).expect("it stands");
    front.message.number
}

/// Every label the line shows.
fn shown(host: &Host) -> Vec<String> {
    host.ui.message.line().map_or_else(Vec::new, |line| {
        every::<gtk4::Label>(line.upcast_ref())
            .iter()
            .map(|label| label.text().to_string())
            .collect()
    })
}

/// Turns the loop until it has nothing at hand.
fn rest() {
    let context = gtk4::glib::MainContext::default();
    for _ in 0..200 {
        if !context.iteration(false) {
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    }
}

#[gtk4::test]
fn a_plain_document_makes_no_line_and_no_row() {
    let host = presented(&document("plain", "", false));
    rest();
    let host = host.borrow();
    assert!(host.ui.message.line().is_none());
    assert!(!host.ui.message.is_dressed(), "not even its colours");
    assert_eq!(host.ui.beside.margin_top(), 0);
}

#[gtk4::test]
fn a_damaged_file_says_so_in_a_row_that_was_kept_for_it() {
    let host = presented(&document("damaged", "", true));
    turn_until(&host, "said the file is damaged", |host| {
        shown(host)
            .iter()
            .any(|label| label.starts_with("This file is damaged"))
    });
    turn_until(&host, "laid the line out", |host| {
        host.ui.message.line().is_some_and(|line| line.height() > 0)
    });
    {
        let host = host.borrow();
        let line = host.ui.message.line().expect("it stands");
        let margin = host.ui.beside.margin_top();
        assert!(margin > 0, "its row was there before page one");
        assert!(
            line.height() <= margin,
            "{} does not fit {margin}",
            line.height()
        );
    }
    reported(&host);
    // *Hide It*: the page stays where it is until it moves anyway.
    let mut host = host.borrow_mut();
    let number = front(&host);
    host.hide_the_line(number);
    assert!(host.ui.message.line().is_none());
    assert!(host.ui.beside.margin_top() > 0);
    host.dispatch(Command::Scroll { dx: 0.0, dy: 30.0 });
    assert_eq!(host.ui.beside.margin_top(), 0);
}

/// A line hidden while the report is still being made leaves its row through a scroll, since the report may
/// bring another; the first scroll after a report with nothing to say gives it back. The report is asked for
/// in the turn of the loop that ends [`presented`] and is taken in by a later one, so none of this is a
/// question of speed.
#[gtk4::test]
fn a_row_is_kept_while_the_report_is_made_and_goes_with_the_next_scroll() {
    if super::hearing::is_only_here("the test waits until the report is made") {
        return;
    }
    let host = presented(&document("reporting", "", true));
    let row = {
        let mut host = host.borrow_mut();
        let document = host.state.documents.focused();
        assert!(!host.state.viewer.report_is_made(document));
        let number = front(&host);
        host.hide_the_line(number);
        host.dispatch(Command::Scroll { dx: 0.0, dy: 30.0 });
        host.ui.beside.margin_top()
    };
    assert!(row > 0, "a line may still come");
    reported(&host);
    let mut host = host.borrow_mut();
    assert!(host.ui.message.line().is_none(), "none came");
    assert_eq!(host.ui.beside.margin_top(), row, "nothing moved");
    host.dispatch(Command::Scroll { dx: 0.0, dy: 30.0 });
    assert_eq!(host.ui.beside.margin_top(), 0);
}

/// Another size of the window moves the page too: the row of a line that stands stays, and the row of one
/// that was hidden goes, whichever side grew (ADR 11214).
#[gtk4::test]
fn another_size_gives_back_the_row_of_a_line_that_is_gone() {
    for (wider, taller) in [(60, 0), (0, 60)] {
        let host = presented(&document("another-size", "", true));
        turn_until(&host, "laid the line out", |host| {
            host.ui.message.line().is_some_and(|line| line.height() > 0)
        });
        rest();
        let grow = || {
            let window = host.borrow().ui.window.clone();
            let before = (window.width(), window.height());
            window.set_default_size(
                before.0.saturating_add(wider),
                before.1.saturating_add(taller),
            );
            turn_until(&host, "took another size", |host| {
                (host.ui.window.width(), host.ui.window.height()) != before
            });
            rest();
        };
        grow();
        assert!(host.borrow().ui.beside.margin_top() > 0, "the line stands");
        reported(&host);
        let number = front(&host.borrow());
        host.borrow_mut().hide_the_line(number);
        rest();
        assert!(host.borrow().ui.beside.margin_top() > 0, "nothing moved");
        grow();
        assert_eq!(host.borrow().ui.beside.margin_top(), 0);
        turn_until(&host, "gave the page the whole room", |host| {
            let whole = super::window::device(host.ui.message.around.height(), host.scale);
            Some(host.state.viewport.1) == whole
        });
        host.borrow().ui.window.close();
    }
}

/// The page has the room of a row that went, though nothing else asks the window to be laid out again: no
/// picture of the page is taken in while the host is held here. The row goes while GTK gives the window's
/// parts their new sizes, and what is asked of GTK then it forgets.
#[gtk4::test]
fn the_page_takes_the_room_of_a_row_that_went_by_itself() {
    let host = presented(&document("by-itself", "", true));
    turn_until(&host, "laid the line out", |host| {
        host.ui.message.line().is_some_and(|line| line.height() > 0)
    });
    rest();
    reported(&host);
    let number = front(&host.borrow());
    host.borrow_mut().hide_the_line(number);
    rest();
    let window = host.borrow().ui.window.clone();
    window.set_default_size(window.width().saturating_add(60), window.height());
    turn_until(&host, "took the row back", |host| {
        host.ui.beside.margin_top() == 0
    });
    let held = host.borrow();
    rest();
    let (page, whole) = (held.ui.page_area.height(), held.ui.message.around.height());
    assert_eq!(page, whole, "the page has the whole room");
    window.close();
}

#[gtk4::test]
fn a_line_that_comes_later_takes_a_row_only_when_the_page_moves() {
    let host = presented(&document("later", "", false));
    rest();
    let mut host = host.borrow_mut();
    let document = host.state.documents.focused();
    host.raise(Some(document), about::written(Err("the disk is full")));
    host.show_the_line();
    assert!(host.ui.message.line().is_some());
    assert_eq!(host.ui.beside.margin_top(), 0, "the page keeps its place");
    host.dispatch(Command::Scroll { dx: 0.0, dy: 30.0 });
    assert!(host.ui.beside.margin_top() > 0);
    // The same document's second word of it takes the first one's place, and nothing is made twice.
    let lines = {
        let around = host.ui.message.around.observe_children();
        around.n_items()
    };
    assert_eq!(lines, 3, "the page's area, the bar's place and one line");
}

/// The bar of a task comes and goes without the page moving, has its own row once the page moves
/// anyway, and the line stands beneath it (ADR 11296).
#[gtk4::test]
fn a_tasks_bar_moves_no_page() {
    let host = presented(&document("bar", "", false));
    rest();
    let mut host = host.borrow_mut();
    let place = |host: &Host| match host.state.viewer.query(Query::PageGeometry(0)) {
        Answer::Geometry(page) => (page.origin, page.scale, host.ui.beside.margin_top()),
        _ => panic!("the page is shown"),
    };
    let before = place(&host);
    for task in [viewer_host::menu::Task::Edit, viewer_host::menu::Task::Read] {
        host.state.tools.task = task;
        host.show_the_tools();
        assert_eq!(place(&host), before, "{task:?}");
    }
    host.state.tools.task = viewer_host::menu::Task::Edit;
    host.show_the_tools();
    let document = host.state.documents.focused();
    host.raise(Some(document), about::written(Err("the disk is full")));
    host.show_the_line();
    let bar = host.ui.tools.bar_height();
    assert_eq!(
        host.ui.message.line().map(WidgetExt::margin_top),
        Some(bar),
        "the line is beneath the bar"
    );
    assert_eq!(place(&host), before);
    host.dispatch(Command::Scroll { dx: 0.0, dy: 30.0 });
    assert!(host.ui.beside.margin_top() > bar, "both have a row");
}

#[gtk4::test]
fn the_rest_stand_behind_one_button_and_notices_keeps_them_all() {
    let host = presented(&document("three", "/AcroForm << /Fields [4 0 R] >>", true));
    turn_until(
        &host,
        "said there is one more and reported on the file",
        |host| {
            let kept = viewer_host::message_line::kept::so_far();
            let told = kept.newest_first().any(|notice| !notice.details.is_empty());
            told && shown(host).iter().any(|label| label == "1 more")
        },
    );
    host.borrow().show_what_was_said(None);
    let notices = gtk4::Window::list_toplevels()
        .into_iter()
        .filter_map(|window| window.downcast::<gtk4::Window>().ok())
        .find(|window| window.title().as_deref() == Some("Notices"))
        .expect("the list is open");
    let said: Vec<String> = every::<gtk4::Label>(notices.upcast_ref())
        .iter()
        .map(|label| label.text().to_string())
        .collect();
    for sentence in [
        "This file is damaged",
        "This document has fields to fill in",
    ] {
        assert!(
            said.iter().any(|label| label.starts_with(sentence)),
            "{sentence} is not among {said:?}"
        );
    }
    // What is known of the damage is folded beneath it, and is no part of the words in sight.
    let folds = every::<gtk4::Expander>(notices.upcast_ref());
    let first = folds.first().expect("the damage has a fold");
    assert!(folds.iter().all(|fold| !fold.is_expanded()));
    let facts = first.child().and_downcast::<gtk4::Label>();
    assert!(facts.is_some_and(|facts| facts.text().ends_with('.')));
    let copies = every::<gtk4::Button>(notices.upcast_ref())
        .iter()
        .filter(|button| button.label().as_deref() == Some("Copy"))
        .count();
    assert!(copies >= 2, "each notice is copied by itself: {copies}");
    notices.close();
}

#[gtk4::test]
fn f6_reaches_the_line_and_leaving_it_starts_its_time_again() {
    let host = presented(&document("keyboard", "", true));
    turn_until(&host, "said the file is damaged", |host| {
        host.ui.message.line().is_some_and(|line| line.height() > 0)
    });
    host.borrow_mut().ui.page_area.grab_focus();
    let on_the_line = |host: &Host| {
        GtkWindowExt::focus(&host.ui.window).is_some_and(|focused| {
            host.ui
                .message
                .line()
                .is_some_and(|line| focused.is_ancestor(line))
        })
    };
    host.borrow_mut()
        .tool_key(gtk4::gdk::Key::F6, 0, gtk4::gdk::ModifierType::empty());
    assert!(on_the_line(&host.borrow()));
    let line = host.borrow().ui.message.line().cloned();
    assert_eq!(
        line.map(|line| line.accessible_role()),
        Some(gtk4::AccessibleRole::Alert),
        "read aloud when it comes"
    );
}

/// The turn moves the page, so its sentence has a row from the beginning, and the whole page fits in what
/// the row leaves (ADR 11248).
#[gtk4::test]
fn a_turned_view_is_said_in_a_row_and_the_page_fits_beneath_it() {
    let host = presented(&document("turned", "", false));
    rest();
    host.borrow_mut().dispatch(Command::Zoom {
        zoom: Zoom::FitPage,
        at: None,
    });
    host.borrow_mut()
        .dispatch(Command::RotateView(RotateView::Left));
    assert!(host.borrow().ui.beside.margin_top() > 0);
    turn_until(&host, "said that only the view is turned", |host| {
        shown(host)
            .iter()
            .any(|label| label.starts_with("Only the view is turned"))
    });
    rest();
    let host = host.borrow();
    let Answer::Geometry(page) = host.state.viewer.query(Query::PageGeometry(0)) else {
        panic!("the page is shown");
    };
    assert!(page.page.width > page.page.height, "it lies on its side");
    let window = host.state.extent.expect("the window has a size");
    #[expect(
        clippy::cast_precision_loss,
        reason = "a window's size in pixels, which is thousands"
    )]
    let (wide, tall) = (window.width as f32, window.viewport().1 as f32);
    assert!(page.page.width * page.scale <= wide + 1.0);
    assert!(page.origin.1 >= 0.0);
    assert!(page.origin.1 + page.page.height * page.scale <= tall + 1.0);
}

/// The first page of a form drawn while it is read is drawn for the window less the line's row, and its
/// first frame is finished from that drawing (ADR 11214). The read is held until the drawing begins, which
/// a slow page's is by its length, so no speed of a machine decides it.
#[gtk4::test]
fn the_early_drawing_of_a_forms_first_page_is_used() {
    if super::hearing::is_only_here("the worker has the page to draw early") {
        return;
    }
    let path = ScratchFile::holding(
        "quorra-gtk-early-form",
        "it.pdf",
        written(&[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [5 0 R] >> >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Contents 4 0 R >>",
            "<< /Length 16 >>\nstream\n40 40 90 90 re f\nendstream",
            "<< /FT /Tx /T (name) >>",
        ]),
    );
    let host = a_window_opening_beside(viewer_host::Ahead::page_sized().holding_the_read(), &path);
    taken_in(&host);
    assert!(host.borrow().row_of_the_line() > 0);
    assert_eq!(host.borrow().state.drawing.finished_ahead(), 1);
}

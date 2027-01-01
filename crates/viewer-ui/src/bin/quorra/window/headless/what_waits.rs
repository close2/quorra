//! What waits while a question or a print stands, across a second document and a replaced file:
//! the list a question holds, the file that arrives, the answer already given (ADR 9930); and the
//! job whose pages need two papers, which waits for its own answer (ADR 9680).

use std::path::PathBuf;

use viewer_core::{Command, DocumentId, Printing, Query};
use viewer_host::ReaderWords;
use viewer_host::print_route::{PressRoute, Route};
use viewer_host::print_submission::{Accepts, Printer};
use winit::keyboard::{Key, NamedKey};

use super::{file_of, temporary, window_on};
use crate::app::{App, Pending};
use crate::typing::Choosing;

/// A page of its own size, written under `name`.
fn page(name: &str, side: u32) -> PathBuf {
    let path = temporary(name);
    std::fs::write(
        &path,
        file_of(&[
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            &format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {side} {side}] >>"),
        ]),
    )
    .expect("write the page");
    path
}

/// A window on one page, whose file is gone again once it is read.
fn window(name: &str) -> App {
    let path = page(name, 200);
    let app = window_on(&path, ReaderWords::default());
    let _ = std::fs::remove_file(&path);
    app
}

/// Names a second file in `app`, as a drop on the window does.
fn arrives(app: &mut App, name: &str) {
    let path = page(name, 300);
    app.arrivals.wait(viewer_host::Named::file(path), false);
    app.open_the_next();
}

/// Starts a print of the document in front, which the core grants at once.
fn prints(app: &mut App) {
    app.dispatch(Command::Print(Printing::Start(
        viewer_host::printing::unknown_sheet(None),
    )));
    assert!(app.printing, "control: the grant stands");
}

/// The press's route to a queue at an address nothing answers.
fn a_press_route() -> PressRoute {
    let printer = Printer::at("ipp://127.0.0.1:9/printers/test").expect("an ipp address");
    let accepts = Accepts {
        formats: vec!["application/pdf".to_owned()],
        colour: Some(true),
        ..Accepts::default()
    };
    Route::of("test", printer, Ok(accepts))
        .press()
        .cloned()
        .expect("the press's route")
}

/// The one document's name.
fn front(app: &App) -> DocumentId {
    app.documents.focused()
}

/// A drop-down list whose opening the core holds a question about is shown at the grant, though
/// another document came to the front meanwhile: the grant brings its own document back first
/// (ADR 9789), and what was asked for waited with it.
#[test]
fn a_list_asked_for_waits_with_its_document() {
    let mut app = window("list-asked.pdf");
    let first = front(&app);
    let field = pdf_model::view::QualifiedName::from("pick");
    // What a press on the drop-down leaves behind while the question stands.
    app.list_asked = Some(Choosing {
        field: field.clone(),
        annotation: pdf_syntax::ObjectId::new(4, 0),
        first: None,
        cursor: None,
    });
    arrives(&mut app, "list-asked-beside.pdf");
    assert_ne!(front(&app), first, "control: the second file is in front");
    assert!(app.list_asked.is_none(), "which asked for no list");

    app.show_document(first);
    app.list_opens(field.clone(), &mut std::collections::VecDeque::new());
    assert_eq!(
        app.choosing.as_ref().map(|choosing| &choosing.field),
        Some(&field)
    );
}

/// The list goes where its file is replaced in its tab: the field is the old file's.
#[test]
fn a_list_asked_for_goes_with_its_file() {
    let mut app = window("list-replaced.pdf");
    app.list_asked = Some(Choosing {
        field: pdf_model::view::QualifiedName::from("pick"),
        annotation: pdf_syntax::ObjectId::new(4, 0),
        first: None,
        cursor: None,
    });
    replaces(&mut app, "list-replacing.pdf");
    assert!(app.list_asked.is_none());
}

/// Opens another file under the name of the one in front, which takes its place in its tab.
fn replaces(app: &mut App, name: &str) {
    let path = page(name, 300);
    let bytes = std::fs::read(&path).expect("the page is read back");
    let _ = std::fs::remove_file(&path);
    let id = front(app);
    app.dispatch(Command::Open {
        id,
        bytes: bytes.into(),
        password: None,
        fragment: None,
    });
}

/// A file that arrives while a print stands waits for it to end: the print is of the document in
/// front, and an open takes the front (ADR 4363). Once it has ended the file opens.
#[test]
fn a_file_that_arrives_waits_for_the_print() {
    let mut app = window("printing.pdf");
    let first = front(&app);
    prints(&mut app);
    arrives(&mut app, "arriving.pdf");
    assert_eq!(app.documents.len(), 1, "nothing opened over the print");
    assert_eq!(front(&app), first);
    assert!(app.arrivals.waits(), "and the file is not lost");

    app.finish_the_print();
    assert!(app.arrival_due, "the loop's next turn opens it");
    app.open_the_next();
    assert_eq!(app.documents.len(), 2);
    assert_ne!(front(&app), first);
}

/// §7.6.4.1's password, typed during a print for a file already on its way, waits for the print as
/// the file would have: an open takes the front. It is tried once the print has ended.
#[test]
fn a_password_typed_during_a_print_waits_for_it() {
    let mut app = window("printing-while-asked.pdf");
    let first = front(&app);
    // On its way and not open, which is where a file that asks for its password waits.
    let path = page("asks-while-printing.pdf", 300);
    app.arrivals.wait(viewer_host::Named::file(path), false);
    assert!(app.arrivals.start(&mut app.documents).is_some());
    prints(&mut app);
    app.open_arriving("typed".to_owned().into());
    assert_eq!(app.documents.len(), 1, "nothing opened over the print");
    assert_eq!(front(&app), first);

    app.finish_the_print();
    app.open_the_next();
    assert_eq!(app.documents.len(), 2);
    assert_ne!(front(&app), first);
}

/// A yes kept until the print ends goes with the file that asked: the one that took its place in
/// the tab asked for no full screen (ADR 9837).
#[test]
fn an_answer_kept_for_the_print_goes_with_its_file() {
    let mut app = window("asked-full-screen.pdf");
    let document = front(&app);
    prints(&mut app);
    app.asked = Some(Pending::FullScreen { document });
    app.question_answered(true);
    assert_eq!(app.answered_during_the_print.len(), 1, "control: it waits");

    replaces(&mut app, "takes-its-place.pdf");
    assert!(app.answered_during_the_print.is_empty());
    app.finish_the_print();
    app.answer_what_waited_for_the_print();
    assert!(!app.presenting.full_screen(), "nothing presents");
}

/// A job whose pages are of two sizes asks before it is sent (ADR 9680), in this window as in its
/// panel and the confined window: the question names the reason, Escape sends nothing and leaves
/// the panel up, and Enter starts the job. The queue is an address nothing answers.
#[test]
fn a_job_of_two_page_sizes_asks_before_it_is_sent() {
    let path = temporary("two-sizes.pdf");
    std::fs::write(
        &path,
        file_of(&[
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>",
        ]),
    )
    .expect("write the pages");
    let mut app = window_on(&path, ReaderWords::default());
    let _ = std::fs::remove_file(&path);
    prints(&mut app);
    let route = a_press_route();
    let asks = |app: &App| {
        app.print_panel.as_ref().is_some_and(|panel| {
            panel
                .lines()
                .iter()
                .any(|line| line.text.contains("its pages are of several sizes"))
        })
    };

    app.hold_the_press_job(route.clone());
    assert!(asks(&app), "{:?}", app.print_panel);
    assert!(
        app.press_print.is_none(),
        "nothing starts before the answer"
    );
    app.pressed(&Key::Named(NamedKey::Escape));
    assert!(app.press_print.is_none(), "and nothing after a no");
    assert!(app.print_panel.is_some(), "which leaves the panel up");

    app.hold_the_press_job(route);
    app.pressed(&Key::Named(NamedKey::Enter));
    let print = app.press_print.as_mut().expect("a yes starts the job");
    print.stop();
}

/// While the viewer has not answered for a page the panel keeps the printer's route and hands it out
/// again at each look, for which the window's loop comes round; the answer starts the job, and Escape
/// takes the panel down with nothing sent (ADRs 10459, 11567).
#[test]
fn a_print_waits_in_its_panel_until_its_pages_are_answered_for() {
    let of_a_printed_page = |asked: viewer_seat::unheard::Asked<'_>| {
        matches!(
            asked,
            viewer_seat::unheard::Asked::Query(Query::PrintSize(_) | Query::PrintPage(_))
        )
    };
    let waits = |app: &App| {
        app.print_panel
            .as_ref()
            .is_some_and(viewer_host::print_route::panel::Panel::is_uncounted)
    };
    let mut app = window("waits-for-its-count.pdf");
    prints(&mut app);
    let silence = viewer_seat::unheard::for_the_next(3, of_a_printed_page);
    app.hold_the_press_job(a_press_route());
    assert!(waits(&app), "{:?}", app.print_panel);
    assert!(app.look_at_the_printing(), "the loop comes round again");
    assert!(app.look_at_the_printing(), "and again");
    assert!(app.press_print.is_none(), "with nothing sent");
    assert_eq!(silence.left(), 0);
    let _ = app.look_at_the_printing();
    assert!(!waits(&app), "the answer ends the wait");
    let print = app.press_print.as_mut().expect("and starts the job");
    print.stop();
    drop(silence);

    let mut app = window("gives-its-count-up.pdf");
    prints(&mut app);
    let _silence = viewer_seat::unheard::for_the_next(usize::MAX, of_a_printed_page);
    app.hold_the_press_job(a_press_route());
    app.pressed(&Key::Named(NamedKey::Escape));
    assert!(app.print_panel.is_none(), "Escape takes the panel down");
    assert!(!app.look_at_the_printing(), "and nothing is asked again");
    assert!(app.press_print.is_none(), "with nothing sent");
}

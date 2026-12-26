//! A close over work that is in no file is a question the window owes, and its yes is owed back as
//! the close (ADR 10054).

use std::fmt::Write as _;

use super::{OwedKind, Window};
use viewer_core::Command;
use viewer_host::in_order::Behind;
use viewer_host::native_window::NativeWindow as _;

/// A one-page form with a text field `name`, written as `name` in the temporary directory.
fn form(name: &str) -> std::path::PathBuf {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Annots [4 0 R] >>",
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (name) /DA (/Helv 12 Tf 0 g) \
         /Rect [20 350 220 380] >>",
    ];
    let mut pdf = String::from("%PDF-1.7\n");
    for (number, object) in (1..).zip(objects) {
        writeln!(pdf, "{number} 0 obj\n{object}\nendobj").expect("write");
    }
    pdf.push_str("trailer\n<< /Size 5 /Root 1 0 R >>\n%%EOF\n");
    let path = std::env::temp_dir().join(format!("quorra-ffi-{}-{name}", std::process::id()));
    std::fs::write(&path, pdf).expect("the form is written");
    path
}

/// A window on the form `name`, its field filled in.
fn filled(name: &str) -> Window {
    let path = form(name);
    let mut window =
        Window::open(&path, None, viewer_host::policy::Words::default()).expect("open");
    window.resize(400, 400, 1.0).expect("resize");
    window
        .set_field_text("name", "typed".to_owned())
        .expect("the field takes the text");
    let _ = window.take_owed();
    std::fs::remove_file(path).expect("the form is removed");
    window
}

/// The question owed, as its number and its words, and whether the window owes its own close.
fn owed(window: &mut Window) -> (Option<(u64, String)>, bool) {
    let owed = window.take_owed();
    let at = |wanted| (0..owed.len()).find(|index| owed.kind(*index) == Some(wanted));
    let question = at(OwedKind::Question).map(|index| {
        let number = owed.question(index).expect("a question is numbered");
        let words = owed.text(index).expect("a question has words");
        (number, words.to_owned())
    });
    (question, at(OwedKind::Close).is_some())
}

#[test]
fn the_last_document_with_unsaved_work_closes_only_on_a_yes() {
    let mut window = filled("last.pdf");
    assert!(!window.close_document(), "nothing closes unasked");
    let (question, closes) = owed(&mut window);
    let (number, words) = question.expect("the question is owed");
    assert!(words.contains("last.pdf") && !closes, "{words}");
    assert!(!window.close_document(), "and a second press");
    assert!(owed(&mut window).0.is_none(), "asks no second question");

    window.answer_question(number, false).expect("it waits");
    assert!(!owed(&mut window).1, "a no closes nothing");
    assert!(window.state.showing.dirty, "and the work is still here");

    assert!(!window.closing(), "the window's button asks the same");
    let (number, _) = owed(&mut window).0.expect("asked again");
    window.answer_question(number, true).expect("it waits");
    assert!(owed(&mut window).1, "a yes closes without saving");
}

#[test]
fn a_window_asks_about_the_tab_behind_and_a_clean_tab_closes_unasked() {
    let mut window = filled("behind.pdf");
    let beside = form("front.pdf");
    window.open_beside(&beside);
    std::fs::remove_file(beside).expect("the form is removed");
    assert_eq!((window.document_count(), window.focused_document()), (2, 1));
    let _ = window.take_owed();

    assert!(!window.closing(), "the tab behind holds work");
    let (number, words) = owed(&mut window).0.expect("the question is owed");
    assert!(
        words.contains("behind.pdf") && !words.contains("front.pdf"),
        "{words}"
    );
    window.answer_question(number, false).expect("it waits");

    assert!(!window.close_document(), "a document is left");
    assert_eq!(window.document_count(), 1, "the clean one closed unasked");
}

/// The field `name` typed into.
fn typed() -> Command {
    Command::Edit(viewer_core::Edit::SetField {
        field: pdf_model::view::QualifiedName::root("name"),
        value: viewer_core::Entered::Text("typed".to_owned()),
    })
}

/// `command` waits in the window, given as it stands.
fn waits(window: &mut Window, command: Command) {
    let front = window.state.documents.focused();
    let waiting = Behind::new(command, &window.state.viewer, front);
    window.state.behind_the_turn.push_back(waiting);
}

/// An edit that waits is the document's the viewer has in front, and not the tab's that was chosen
/// since: the close names the one and lets the other go (ADR 10262).
#[test]
fn an_edit_that_waits_before_a_change_of_tab_is_the_first_document_s() {
    let first = form("edited.pdf");
    let mut window =
        Window::open(&first, None, viewer_host::policy::Words::default()).expect("open");
    window.resize(400, 400, 1.0).expect("resize");
    let second = form("chosen.pdf");
    window.open_beside(&second);
    for path in [first, second] {
        std::fs::remove_file(path).expect("the form is removed");
    }
    window
        .choose_document(0)
        .expect("the first is brought back");
    let _ = window.take_owed();
    waits(&mut window, typed());
    let second = window.state.documents.id_at(1).expect("two are open");
    assert!(window.take_the_front(second, false));
    waits(&mut window, Command::Focus(second));

    assert!(!window.closing(), "the first holds work");
    let (number, words) = owed(&mut window).0.expect("the question is owed");
    assert!(
        words.contains("edited.pdf") && !words.contains("chosen.pdf"),
        "{words}"
    );
    window.answer_question(number, false).expect("it waits");
    assert!(
        window.may_close(viewer_host::unsaved::Closing::Tab),
        "the tab in front has none"
    );
    waits(&mut window, typed());
    assert!(
        !window.may_close(viewer_host::unsaved::Closing::Tab),
        "the control: and now it has"
    );
}

/// An edit that waits for a page's read has not reached the viewer, which has said nothing of it: the
/// close asks all the same (ADR 10181).
#[test]
fn an_edit_that_waits_for_a_read_is_asked_about() {
    let path = form("waiting.pdf");
    let mut window =
        Window::open(&path, None, viewer_host::policy::Words::default()).expect("open");
    window.resize(400, 400, 1.0).expect("resize");
    std::fs::remove_file(path).expect("the form is removed");
    let _ = window.take_owed();
    waits(&mut window, typed());
    assert!(!window.state.showing.dirty, "the viewer was given nothing");
    assert!(!window.closing(), "and the window's button asks");
    let (_, words) = owed(&mut window).0.expect("the question is owed");
    assert!(words.contains("waiting.pdf"), "{words}");
}

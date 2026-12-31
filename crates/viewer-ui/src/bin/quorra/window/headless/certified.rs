//! A change that whoever certified the document does not allow, as a person meets it (ADR 11520): the
//! question with its three answers, and the copy without signatures that the third one makes.

use viewer_core::{Command, Edit, RestrictionPolicy, RestrictionScope};
use viewer_host::ReaderWords;
use viewer_host::clean::Copying;
use viewer_host::message_line::{ActDoes, Reply, Subject};
use winit::keyboard::{Key, NamedKey};

use super::window_on;
use crate::app::App;

fn text_box(app: &mut App) {
    app.dispatch(Command::Edit(Edit::FreeText {
        from: (200.0, 200.0),
        to: (300.0, 260.0),
        colour: [0.0; 3],
    }));
}

/// A window at the levels that are delivered.
fn delivered(path: &std::path::Path) -> App {
    let mut app = window_on(path, ReaderWords::default());
    let levels = RestrictionPolicy::default();
    app.dispatch(Command::Restrict(RestrictionScope::Window(levels)));
    app
}

#[test]
fn a_certified_document_is_left_or_changed_or_copied_without_its_signatures() {
    let path = std::path::Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../pdf-signature/tests/fixtures/signed/06-certified-form-filled-then-approved.pdf"
    ));
    let mut app = delivered(path);
    app.first_page_seen();

    text_box(&mut app);
    assert!(app.question.shown);
    app.question_key(&Key::Named(NamedKey::Escape));
    assert!(!app.question.shown && !app.dirty, "left as it is");

    text_box(&mut app);
    app.question_key(&Key::Character("c"));
    assert!(!app.question.shown && !app.dirty);
    let name = "06-certified-form-filled-then-approved-unsigned.pdf";
    assert!(app.filing.line.needle.ends_with(name), "the place is asked");

    let directory = std::env::temp_dir().join(format!("certified-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).expect("a directory");
    let place = directory.join(name);
    app.save_a_copy(place.clone(), Some(Copying::Unsigned));
    let begun = std::time::Instant::now();
    while app.cleaner.is_running() {
        assert!(begun.elapsed() < std::time::Duration::from_mins(1));
        std::thread::sleep(std::time::Duration::from_millis(5));
        app.look_for_the_made_copy();
    }
    let front = app.documents.focused();
    let said = app.messages.all(front);
    let line = said
        .iter()
        .find(|message| message.saying.subject == Subject::CleanCopy)
        .expect("a line");
    assert!(line.saying.longer.contains("signatures are not in it"));
    let opens = line.saying.acts.iter().flatten();
    assert!(
        opens
            .clone()
            .any(|act| act.does == ActDoes::Reply(Reply::OpenTheNewFile))
    );
    let copy = std::fs::read(&place).expect("the copy");
    assert!(!copy.windows(10).any(|part| part == b"/ByteRange"));

    // The copy is nobody's certified document, so nothing is asked in it.
    let mut other = delivered(&place);
    text_box(&mut other);
    assert!(!other.question.shown && other.dirty);

    text_box(&mut app);
    app.question_key(&Key::Named(NamedKey::Enter));
    assert!(app.dirty);
    text_box(&mut app);
    assert!(!app.question.shown, "asked once in a document");
    let _ = std::fs::remove_dir_all(&directory);
}

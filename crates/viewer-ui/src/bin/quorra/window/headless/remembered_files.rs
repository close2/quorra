//! The files a person opened, in the window that draws its own: nothing kept before the yes, the page
//! offered and not gone to, and the closed tab back (ADRs 11402, 11404).

use std::path::PathBuf;

use viewer_core::{Command, PageTarget};
use viewer_host::remembered::{Files, Remember, Wants};
use viewer_host::unsaved::Closing;

use super::{file_of, temporary, window_on};
use crate::app::App;

/// A directory of the test's own, with a document of three pages in it.
struct Room(PathBuf);

impl Room {
    fn new(name: &str) -> Self {
        let room = temporary(&format!("remembered-{name}"));
        std::fs::create_dir_all(&room).expect("the directory is made");
        let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>";
        let pages = "<< /Type /Pages /Kids [3 0 R 4 0 R 5 0 R] /Count 3 >>";
        let bytes = file_of(&["<< /Type /Catalog /Pages 2 0 R >>", pages, page, page, page]);
        std::fs::write(room.join("three.pdf"), bytes).expect("write the document");
        Self(room)
    }

    /// The directory the list is in, which nobody has made.
    fn state(&self) -> PathBuf {
        self.0.join("state")
    }

    fn window(&self, remember: Remember) -> App {
        let mut app = window_on(
            &self.0.join("three.pdf"),
            viewer_host::ReaderWords::default(),
        );
        app.remembered = Files::kept_at(Some(self.state().join("files.txt")), false);
        app.look.remember = remember;
        app
    }

    fn list(&self) -> String {
        std::fs::read_to_string(self.state().join("files.txt")).unwrap_or_default()
    }
}

impl Drop for Room {
    fn drop(&mut self) {
        drop(std::fs::remove_dir_all(&self.0));
    }
}

/// Whether the line above the page says something with `words` in it.
fn says(app: &App, words: &str) -> bool {
    app.the_line()
        .is_some_and(|line| line.rows.iter().any(|row| row.sentence.contains(words)))
}

/// The question waits for page one, and until it is answered with yes there is no file and no directory,
/// whatever is opened, turned and closed.
#[test]
fn nothing_is_kept_before_the_person_says_yes() {
    let room = Room::new("asked");
    let mut app = room.window(Remember::Ask);
    assert!(!says(&app, "emember"), "before page one");
    app.first_page_seen();
    app.dispatch(Command::GoTo(PageTarget::Index(2)));
    app.remember_where_it_closed(Closing::Window);
    assert!(!room.state().exists());
    assert!(says(&app, "emember"));

    let mut app = room.window(Remember::Ask);
    app.first_page_seen();
    app.remember_files(true);
    app.remember_where_it_closed(Closing::Window);
    assert!(room.list().contains("three.pdf"));
}

/// Where a person stopped is offered over page one and not gone to; the answer goes there.
#[test]
fn the_page_somebody_stopped_at_is_offered() {
    let room = Room::new("page");
    let mut app = room.window(Remember::On);
    app.first_page_seen();
    app.dispatch(Command::GoTo(PageTarget::Index(2)));
    app.remember_where_it_closed(Closing::Window);

    let mut app = room.window(Remember::On);
    app.first_page_seen();
    let front = app.documents.focused();
    assert!(says(&app, "You were on page 3"));
    assert_eq!(app.viewer.page_of(front), Some((0, 3)));
    app.go_where_the_person_stopped(2);
    assert_eq!(app.viewer.page_of(front), Some((2, 3)));
    assert!(!says(&app, "You were on"), "the offer is taken");
}

/// *Forget All Files* takes the file itself.
#[test]
fn what_is_forgotten_leaves_no_file() {
    let room = Room::new("forgotten");
    let mut app = room.window(Remember::On);
    app.first_page_seen();
    app.wanted_of_the_files(Wants::ForgetAll);
    app.remember_where_it_closed(Closing::Window);
    assert_eq!(room.list(), "");
}

/// An issuer's answer that an earlier window kept is used before a word is said of the signature, and goes
/// with the files it was kept beside (ADR 11523). It is in force by the clock of whoever runs this, which
/// `fixtures/kept_revocation/README.md` says until when.
#[test]
fn an_issuer_that_has_answered_is_not_asked_again() {
    let room = Room::new("issuer");
    let made = std::path::Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../viewer-core/tests/fixtures/kept_revocation"
    ));
    let anchors = room.0.join("anchors");
    std::fs::create_dir(&anchors).expect("the directory is made");
    std::fs::copy(made.join("root.der"), anchors.join("root.der")).expect("the anchor");
    let list = std::fs::read(made.join("crl.der")).expect("the list");
    let files = || Files::kept_at(Some(room.state().join("files.txt")), false);
    let now = viewer_host::remembered::seconds();
    let place = "http://crl.example.test/root.crl";
    assert!(files().keep_answer_from(place, &list, Remember::On, now));

    let reader = viewer_host::ReaderWords {
        trust_anchors: Some(anchors),
        ..viewer_host::ReaderWords::default()
    };
    let mut app = window_on(&made.join("signed.pdf"), reader);
    app.remembered = files();
    app.look.remember = Remember::On;
    app.first_page_seen();
    for command in viewer_host::report::owed() {
        app.dispatch(command);
    }
    let began = std::time::Instant::now();
    while app.viewer.report_waits() {
        assert!(began.elapsed() < std::time::Duration::from_mins(2));
        app.take_the_preparation();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(says(&app, "The issuer's answer is of 31 December 2026."));

    app.remember_files(false);
    assert_eq!(files().answer_from(place, Remember::On, now), None);
}

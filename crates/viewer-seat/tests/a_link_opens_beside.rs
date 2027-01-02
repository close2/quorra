//! A link that asks for a window of its own, where every document has a worker of its own (ADR 11718).
//!
//! ISO 32000-2 §12.6.4.3, Table 203, of `/NewWindow`: "A flag specifying whether to open the destination
//! document in a new window." The document it names has another number of pages than the one it is in,
//! and the link names its third, so that a page says which document it is of and how it was reached.

#![cfg(target_os = "linux")]
#![expect(
    clippy::expect_used,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly"
)]

use std::fmt::Write as _;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use pdf_syntax::ObjectId;
use viewer_core::{Answer, Command, DocumentId, Event, Purpose, Query, QuestionNumber};

mod support;
#[path = "../../viewer-confined/tests/support/worker_process.rs"]
#[expect(
    dead_code,
    reason = "these tests have a worker for each document, and ask for no one of them"
)]
mod worker_process;

use support::{DOCUMENT, Window};
use worker_process::{kill, workers};

/// One test at a time: the workers are found as this process's children of that name.
static ALONE: Mutex<()> = Mutex::new(());

/// The name held out for the link's document.
const BESIDE: DocumentId = DocumentId(9);

/// The object number of the link.
const LINK: ObjectId = ObjectId::new(3, 0);

/// A document of `pages` empty pages, the first with a link of `action`.
fn document(pages: usize, action: &str) -> Vec<u8> {
    let mut kids = String::new();
    for page in 0..pages {
        write!(kids, "{} 0 R ", page.saturating_add(4)).expect("a string takes it");
    }
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        format!("<< /Type /Pages /Count {pages} /Kids [{kids}] >>"),
        format!("<< /Type /Annot /Subtype /Link /Rect [0 0 50 50] /A {action} >>"),
    ];
    for page in 0..pages {
        let links = if page == 0 { "/Annots [3 0 R]" } else { "" };
        objects.push(format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] {links} >>"
        ));
    }
    let mut out = String::from("%PDF-2.0\n");
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        write!(out, "{} 0 obj\n{body}\nendobj\n", index.saturating_add(1))
            .expect("a string takes it");
    }
    let (at, size) = (out.len(), objects.len().saturating_add(1));
    write!(out, "xref\n0 {size}\n0000000000 65535 f \n").expect("a string takes it");
    for offset in offsets {
        writeln!(out, "{offset:010} 00000 n ").expect("a string takes it");
    }
    write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{at}\n%%EOF\n"
    )
    .expect("a string takes it");
    out.into_bytes()
}

/// The go-to of another file, in a window of its own or not.
fn go_to(new_window: bool) -> String {
    format!("<< /S /GoToR /D [2 /Fit] /F (other.pdf) /NewWindow {new_window} >>")
}

/// Follows the link of the document in front and hands over `file`, with the name held out.
fn follows(window: &mut Window, file: Vec<u8>) {
    window.events.clear();
    window.did(Command::Activate(LINK));
    let question: QuestionNumber = window
        .events
        .iter()
        .find_map(|event| match event {
            Event::NeedsFile { number, .. } => Some(*number),
            _ => None,
        })
        .expect("the link names a file");
    window.send(Command::Beside(Some(BESIDE)));
    window.did(Command::InAnswerTo {
        question,
        answer: Box::new(Command::Supply {
            purpose: Purpose::RemoteDocument,
            bytes: Some(file),
        }),
    });
}

/// Waits until there are `many` workers.
fn there_are(many: usize) {
    let began = Instant::now();
    while workers().len() != many {
        assert!(began.elapsed() < Duration::from_secs(60), "{:?}", workers());
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// The document opens under the name that was held out, at the page the link names, in a worker of its
/// own: each outlives the other's, and comes back as itself.
#[test]
fn the_document_a_link_opens_beside_has_a_worker_of_its_own() {
    let _alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
    let mut window = Window::confined();
    window.open(document(2, &go_to(true)));
    window.settle();
    let first = workers();
    follows(&mut window, document(4, "null"));
    assert_eq!(
        window.seat.page_of(BESIDE),
        Some((2, 4)),
        "{:?}",
        window.events
    );
    assert_eq!(window.seat.page_of(DOCUMENT), Some((0, 2)));
    let in_front = window.seat.in_front().map(|front| front.document());
    assert_eq!(in_front, Some(BESIDE));
    there_are(2);

    let second = workers()
        .into_iter()
        .find(|pid| !first.contains(pid))
        .expect("it has one");
    kill(second);
    // A worker at rest is missed when it is next sent something.
    window.did(Command::Scroll { dx: 0.0, dy: 0.0 });
    assert_eq!(window.seat.page_of(BESIDE), Some((2, 4)));
    there_are(2);
    window.did(Command::Focus(DOCUMENT));
    assert_eq!(window.seat.page_of(DOCUMENT), Some((0, 2)));
    assert!(first.iter().all(|pid| workers().contains(pid)), "{first:?}");
}

/// What the entry says `false` of, and a file nobody reads here, leave one document and one worker.
#[test]
fn a_link_that_asks_for_no_window_replaces_and_a_broken_file_opens_nowhere() {
    let _alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
    let mut window = Window::confined();
    window.open(document(2, &go_to(false)));
    window.settle();
    follows(&mut window, document(4, "null"));
    assert_eq!(
        window.seat.page_of(DOCUMENT),
        Some((2, 4)),
        "{:?}",
        window.events
    );
    assert_eq!(window.seat.page_of(BESIDE), None);
    window.did(Command::Close(DOCUMENT));
    there_are(0);

    window.open(document(2, &go_to(true)));
    window.settle();
    follows(&mut window, b"no document".to_vec());
    assert!(
        window.events.iter().any(|event| matches!(
            event,
            Event::OpenFailed {
                document: BESIDE,
                ..
            }
        )),
        "{:?}",
        window.events
    );
    assert_eq!(window.seat.page_of(DOCUMENT), Some((0, 2)));
}

/// A file that asks for its password is asked about under its own name, opens at the link's page once it
/// is given, and is gone where it is not.
#[test]
fn a_linked_file_asks_for_its_password_under_its_own_name() {
    let _alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../doc/pdf.js/test/pdfs/issue6010_1.pdf");
    let Ok(locked) = std::fs::read(path) else {
        return;
    };
    let link = "<< /S /GoToR /D [0 /Fit] /F (locked.pdf) /NewWindow true >>";
    for is_given in [true, false] {
        let mut window = Window::confined();
        window.open(document(2, link));
        window.settle();
        follows(&mut window, locked.clone());
        assert!(
            window
                .events
                .iter()
                .any(|event| matches!(event, Event::PasswordRequired { document: BESIDE })),
            "{:?}",
            window.events
        );
        if is_given {
            window.did(Command::Open {
                id: BESIDE,
                bytes: locked.clone().into(),
                password: Some("abc".to_owned().into()),
                fragment: None,
            });
            assert_eq!(
                window.seat.page_of(BESIDE),
                Some((0, 1)),
                "{:?}",
                window.events
            );
            there_are(2);
        } else {
            window.did(Command::SupplyFor {
                document: DOCUMENT,
                purpose: Purpose::RemoteDocument,
                bytes: None,
            });
            there_are(1);
        }
        assert_eq!(window.seat.page_of(DOCUMENT), Some((0, 2)));
        drop(window);
        there_are(0);
    }
}

/// A window that is sized while a password is asked for shows the page at that size once it is given.
#[test]
fn a_window_sized_behind_its_prompt_shows_the_page() {
    let _alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../doc/pdf.js/test/pdfs/issue6010_1.pdf");
    let Ok(locked) = std::fs::read(path) else {
        return;
    };
    let open = |password: Option<&str>| Command::Open {
        id: DOCUMENT,
        bytes: locked.clone().into(),
        password: password.map(|word| word.to_owned().into()),
        fragment: Some("page=1".to_owned()),
    };
    let mut window = Window::confined();
    window.did(open(None));
    window.did(Command::Resize {
        width: 400,
        height: 300,
        scale: 1.0,
    });
    window.did(open(Some("wrong")));
    window.did(open(Some("abc")));
    window.hear_of(Query::Frame);
    let Ok(Answer::Frame(frames)) = window.seat.ask(Query::Frame) else {
        unreachable!("it is known");
    };
    assert_eq!(frames.len(), 1, "{:?}", window.events);
    assert!(frames[0].origin.1 < 300.0, "{:?}", frames[0].origin);
}

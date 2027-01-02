//! A document whose worker ends stays open: another takes its place and is brought to where the first one
//! was, and no other document of the window hears of it (ADRs 11572 and 11593).
//!
//! No clause decides any of this. The expectation is the owner's (`doc/questions/A2670`): the edits a person
//! made since the last save are kept on this side and made again. So **a window whose worker is killed at
//! every point of a list of commands is held to one whose document is read in its own process**, where
//! nothing can be killed: the view, the fields, whether there is unsaved work, and the picture.
//!
//! What is not held is what a person is in the middle of, which the last command before a death may have
//! been: a selection, a step of a search and the focus are the dead worker's, and a press that chose
//! nothing changes nothing.

#![cfg(target_os = "linux")]
#![expect(
    clippy::expect_used,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly"
)]

use std::path::Path;
use std::sync::{Mutex, PoisonError};

use pdf_model::view::{Entered, QualifiedName};
use viewer_core::{
    Answer, Command, DocumentId, Edit, Event, PageTarget, PageWork, PointerAction, Printing, Query,
    Sheet, ViewTurn, WhichPages,
};

#[path = "support/recorded.rs"]
mod recorded;
#[path = "../../../tools/conformance/test-support/scratch_dir.rs"]
mod scratch_dir;
mod support;
#[path = "../../viewer-confined/tests/support/three_pages.rs"]
#[expect(dead_code, reason = "none of its long documents is used here")]
mod three_pages;
#[path = "../../viewer-confined/tests/support/worker_process.rs"]
mod worker_process;

use recorded::{on_the_fields, pixels, recorded};
use support::{DOCUMENT, Window};
use three_pages::three_pages;
use worker_process::{kill, the_worker};

/// One test at a time: the workers are found as this process's children of that name.
static ALONE: Mutex<()> = Mutex::new(());

/// A second document.
const OTHER: DocumentId = DocumentId(2);

/// A command that changes nothing, which finds the worker gone.
const NOTHING: Command = Command::Scroll { dx: 0.0, dy: 0.0 };

/// When the worker is killed.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Killed {
    /// Before the command is sent, as it waits.
    Idle,
    /// With the command under way.
    AtWork,
}

/// The field on page two of [`three_pages`].
fn typed(text: &str) -> Command {
    Command::Edit(Edit::SetField {
        field: QualifiedName::root("name"),
        value: Entered::Text(text.to_owned()),
    })
}

/// Sends the worker `pid` the signal that stops it.
fn stop(pid: u32) {
    let stopped = std::process::Command::new("kill")
        .args(["-STOP", &pid.to_string()])
        .status()
        .expect("kill runs");
    assert!(stopped.success());
}

/// What has to be the same.
fn holds(here: &Window, across: &mut Window, after: &str) {
    for query in [
        Query::PageCount,
        Query::CurrentPage,
        Query::View,
        Query::Fields,
        Query::Dirty,
    ] {
        across.hear_of(query);
        assert_eq!(
            format!("{:?}", here.seat.ask(query).expect("known here")),
            format!("{:?}", across.seat.ask(query).expect("heard")),
            "{query:?} {after}"
        );
    }
}

/// Where the person is.
fn view(window: &Window) -> String {
    format!("{:?}", window.seat.query(Query::View))
}

/// Every sentence `window` heard.
fn told(window: &Window) -> Vec<&str> {
    window
        .events
        .iter()
        .filter_map(|event| match event {
            Event::Reported { notes, .. } => Some(notes.iter().map(String::as_str)),
            _ => None,
        })
        .flatten()
        .collect()
}

/// Runs the recorded list over `bytes` with a worker killed at each command.
fn comes_back_everywhere(of: &str, bytes: &[u8], killed: Killed) {
    let _alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
    pdf_font::substitute::no_machine_fonts();
    let (mut here, mut across) = (Window::here(), Window::confined());
    for window in [&mut here, &mut across] {
        window.open(bytes.to_vec());
        window.settle();
    }
    let on_the_fields = on_the_fields(&here);
    let fields = on_the_fields.len();
    let make = |step: usize| {
        on_the_fields.get(step).map_or_else(
            || {
                recorded()
                    .into_iter()
                    .nth(step.saturating_sub(fields))
                    .expect("one of them")
            },
            |command| command(),
        )
    };
    let steps = fields.saturating_add(recorded().len());
    for step in 0..steps {
        let after = format!(
            "of {of} after step {step}, {:?}, killed {killed:?}",
            make(step)
        );
        across.events.clear();
        let worker = the_worker();
        if killed == Killed::AtWork {
            stop(worker);
            across.send(make(step));
        }
        kill(worker);
        if killed == Killed::Idle {
            across.send(make(step));
        }
        here.did(make(step));
        across.settle();
        assert_eq!(across.seat.replaced(), [DOCUMENT], "{after}");
        if moves_about(&make(step)) && view(&here) != view(&across) {
            // It may be what the worker died of, and is the person's to give again.
            across.did(make(step));
        }
        holds(&here, &mut across, &after);
        let pressed = matches!(
            make(step),
            Command::Pointer {
                action: PointerAction::Pressed,
                ..
            }
        );
        // A button that is held down looks pressed, and in the new worker nothing holds it.
        if !pressed {
            assert!(pixels(&here) == pixels(&across), "the picture {after}");
        }
        assert_ne!(the_worker(), worker, "{after}");
        let told = told(&across);
        assert!(
            told.iter().any(|note| note.contains("opened again")),
            "{after}: {told:?}"
        );
    }
}

/// Whether `command` brings another page or place in sight and changes nothing.
const fn moves_about(command: &Command) -> bool {
    matches!(
        command,
        Command::GoTo(_) | Command::Find(_) | Command::Zoom { .. } | Command::Scroll { .. }
    )
}

#[test]
fn a_document_of_three_pages_comes_back_from_a_death_at_rest() {
    comes_back_everywhere("three_pages", &three_pages(false), Killed::Idle);
}

#[test]
fn a_document_of_three_pages_comes_back_from_a_death_at_work() {
    comes_back_everywhere("three_pages", &three_pages(false), Killed::AtWork);
}

/// Two forms of pdf.js's test documents, where the checkout has them.
#[test]
fn a_form_comes_back_from_a_death_at_rest_and_at_work() {
    let place = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../doc/pdf.js/test/pdfs");
    if !place.join("tracemonkey.pdf").exists() {
        println!("skipped: pdf.js's test documents are not in this checkout");
        return;
    }
    for name in ["annotation-text-widget", "annotation-button-widget"] {
        let bytes = std::fs::read(place.join(format!("{name}.pdf"))).expect(name);
        for killed in [Killed::Idle, Killed::AtWork] {
            comes_back_everywhere(name, &bytes, killed);
        }
    }
}

/// What was typed before and after a save, an undo and the page: each is there after a death, and what an
/// undo took back can be done again.
#[test]
fn the_edits_and_their_undoing_come_back() {
    let _alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
    let mut window = Window::confined();
    window.open(three_pages(false));
    window.did(Command::GoTo(PageTarget::Next));
    for text in ["one", "two", "three"] {
        window.did(typed(text));
        window.did(Command::Edit(Edit::DiscardRedactions));
    }
    window.did(Command::Undo);
    let holds = |window: &Window| {
        window
            .seat
            .field_holds(&QualifiedName::root("name"))
            .map(|value| value.text)
    };
    let before = holds(&window);
    kill(the_worker());
    window.did(NOTHING);
    assert_eq!(holds(&window), before);
    assert_eq!(window.seat.page_of(DOCUMENT), Some((1, 3)));
    window.did(Command::Redo);
    assert_eq!(holds(&window).as_deref(), Some("three"));
}

/// A file that another program wrote to is opened as it is now, and what was typed into the one that stood
/// there is named and not made in it; what is typed from then on is.
#[test]
fn a_file_another_program_wrote_to_is_not_given_the_edits() {
    let _alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
    let file =
        scratch_dir::ScratchFile::holding("viewer-seat", "written-to.pdf", three_pages(false));
    let mut window = Window::confined();
    window.open(pdf_syntax::FileBytes::on_disk(&file).expect("it is on the disk"));
    window.did(Command::GoTo(PageTarget::Next));
    window.did(typed("before"));
    let holds = |window: &Window| {
        window
            .seat
            .field_holds(&QualifiedName::root("name"))
            .map(|value| value.text)
    };
    let unsaved =
        |window: &Window| matches!(window.seat.ask(Query::Dirty), Ok(Answer::Dirty(true)));
    assert_eq!(holds(&window).as_deref(), Some("before"));
    assert!(unsaved(&window));
    let mut other = three_pages(false);
    other.extend_from_slice(b"% another program's\n");
    std::fs::write(&file, other).expect("it is written");
    window.events.clear();
    kill(the_worker());
    window.did(NOTHING);
    assert_ne!(holds(&window).as_deref(), Some("before"));
    assert!(!unsaved(&window));
    let told = told(&window);
    assert!(
        told.iter().any(|note| note.contains("not made again")),
        "{told:?}"
    );
    window.did(typed("after"));
    assert_eq!(holds(&window).as_deref(), Some("after"));
    assert!(unsaved(&window));
}

/// Pages that were turned, doubled, moved and taken out stand so after a death, under the number they had,
/// and an undo goes on from there.
#[test]
fn the_order_of_the_pages_comes_back() {
    let _alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
    pdf_font::substitute::no_machine_fonts();
    let (mut here, mut across) = (Window::here(), Window::confined());
    for window in [&mut here, &mut across] {
        window.open(three_pages(false));
        window.settle();
    }
    let pages = |page, work| {
        Command::Edit(Edit::Pages {
            which: WhichPages::These(vec![page]),
            work,
        })
    };
    let steps = [
        || PageWork::Duplicate,
        || PageWork::Turn(ViewTurn::Quarter),
        || PageWork::Down,
        || PageWork::Delete,
    ];
    let stands = |window: &Window| window.seat.pages_put_in(DOCUMENT);
    let both = |here: &mut Window, across: &mut Window, after: &str| {
        holds(here, across, after);
        across.hear_until(|window| stands(window).is_some());
        assert_eq!(stands(here), stands(across), "{after}");
        assert!(pixels(here) == pixels(across), "the picture {after}");
    };
    for (page, work) in steps.iter().enumerate() {
        for window in [&mut here, &mut across] {
            window.did(pages(page.min(1), work()));
        }
        kill(the_worker());
        across.did(NOTHING);
        both(&mut here, &mut across, &format!("after {:?}", work()));
    }
    for _ in steps {
        for window in [&mut here, &mut across] {
            window.did(Command::Undo);
        }
        both(&mut here, &mut across, "after an undo");
    }
    assert_eq!(stands(&here), Some(0), "the pages are as they came");
}

/// **The other document of the window hears nothing of it**: its worker is the same one, its page stands,
/// and it answers while the first hangs and while it is dead.
#[test]
fn a_worker_that_hangs_or_dies_touches_no_other_document() {
    let _alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
    let mut window = Window::confined();
    window.open(three_pages(false));
    window.settle();
    let first = the_worker();
    window.open_as(OTHER, three_pages(false));
    window.settle();
    assert_eq!(
        window.seat.in_front().map(|front| front.document()),
        Some(OTHER)
    );
    window.did(Command::GoTo(PageTarget::Last));

    // The first hangs with a command under way, and the person goes to the other.
    window.events.clear();
    window.send(Command::Focus(DOCUMENT));
    assert!(
        matches!(
            window.events[..],
            [
                Event::PageChanged {
                    document: DOCUMENT,
                    index: 0,
                    ..
                },
                ..
            ]
        ),
        "said at once: {:?}",
        window.events
    );
    stop(first);
    window.send(Command::GoTo(PageTarget::Next));
    assert!(window.seat.waits());
    window.send(Command::Focus(OTHER));
    assert!(!window.seat.waits(), "nothing is waited for");
    window.did(Command::GoTo(PageTarget::Previous));
    assert_eq!(window.seat.page_of(OTHER), Some((1, 3)));

    // It dies, which is said in its own name, and the other goes on.
    window.events.clear();
    kill(first);
    window.hear_until(|window| window.events.iter().any(is_of_the_first));
    window.did(Command::GoTo(PageTarget::Next));
    assert_eq!(window.seat.page_of(OTHER), Some((2, 3)));
    assert!(window.seat.ended().is_none());
    assert!(
        window.events.iter().all(|event| match event {
            Event::Reported { document, .. } => *document == DOCUMENT,
            Event::PageChanged { document, .. } => *document == OTHER,
            _ => true,
        }),
        "{:?}",
        window.events
    );

    // It comes in front as it was, and closing the other leaves it there.
    window.send(Command::Focus(DOCUMENT));
    window.settle();
    assert_eq!(window.seat.replaced(), [DOCUMENT]);
    assert_eq!(window.seat.page_of(DOCUMENT), Some((0, 3)));
    window.did(Command::Close(OTHER));
    assert_eq!(
        window.seat.in_front().map(|front| front.document()),
        Some(DOCUMENT)
    );
    window.did(Command::Close(DOCUMENT));
    assert!(window.seat.in_front().is_none());
    assert!(matches!(window.seat.ask(Query::Frame), Ok(Answer::None)));
}

fn is_of_the_first(event: &Event) -> bool {
    matches!(
        event,
        Event::Reported {
            document: DOCUMENT,
            ..
        }
    )
}

/// A worker that hangs as its document is closed is ended by the second word, and the document is closed.
#[test]
fn a_document_that_will_not_close_is_closed() {
    let _alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
    let mut window = Window::confined();
    window.open(three_pages(false));
    window.settle();
    stop(the_worker());
    window.send(Command::Close(DOCUMENT));
    assert!(window.seat.waits());
    window.events.clear();
    window.send(Command::Close(DOCUMENT));
    assert!(matches!(window.events[..], [Event::Closed(DOCUMENT)]));
    assert!(!window.seat.waits());
    assert!(window.seat.in_front().is_none());
}

/// A print that was granted is granted in the new worker without a word, and its pages are read there.
#[test]
fn a_print_goes_on_in_the_new_worker() {
    let _alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
    let mut window = Window::confined();
    window.open(three_pages(false));
    let sheet = Sheet {
        media: None,
        scale: 1.0,
        page_scale: 1.0,
    };
    window.did(Command::Print(Printing::Start(sheet)));
    let granted = |window: &Window| {
        let is_it = |event: &&Event| matches!(event, Event::Printing { .. });
        window.events.iter().filter(is_it).count()
    };
    assert_eq!(granted(&window), 1);
    window.hear_until(|window| window.seat.print_losses(0).is_ok());
    kill(the_worker());
    for page in 0..3 {
        window.hear_of(Query::PrintPage(page));
        assert!(matches!(
            window.seat.ask(Query::PrintPage(page)),
            Ok(Answer::PrintPage(_))
        ));
    }
    assert_eq!(granted(&window), 1, "the window has its dialogue");
}

/// A question a worker ends over is asked once more, and has no answer after the second time: the document
/// stands. Page two of this one never ends, on paper as on the screen.
#[test]
fn a_question_that_ends_the_worker_does_not_end_the_document() {
    let _alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
    let mut window = Window::confined();
    window.open(three_pages(true));
    window.did(Command::Print(Printing::Start(Sheet {
        media: None,
        scale: 1.0,
        page_scale: 1.0,
    })));
    let endless = Query::PrintPage(1);
    assert!(!window.seat.knows(endless));
    for _ in 0..2 {
        // Whatever the worker has still to do before it comes to that page, it comes no further.
        std::thread::sleep(std::time::Duration::from_millis(500));
        window.events.clear();
        kill(the_worker());
        window.hear_until(|window| window.events.iter().any(is_of_the_first));
        window.settle();
    }
    window.hear_of(endless);
    assert!(matches!(window.seat.ask(endless), Ok(Answer::None)));
    window.hear_of(Query::PrintPage(2));
    assert!(matches!(
        window.seat.ask(Query::PrintPage(2)),
        Ok(Answer::PrintPage(_))
    ));
}

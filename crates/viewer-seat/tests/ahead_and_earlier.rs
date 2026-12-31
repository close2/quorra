//! What a worker does for its window beside the page that shows: the page a person comes to next is read
//! before they do, and an earlier state of the document is opened by a worker of its own (ADRs 11593 and
//! 11595).
//!
//! No clause decides the first. ISO 32000-2 §7.5.6 has an update leave what was there "intact", which is
//! what makes the second a file.

#![cfg(target_os = "linux")]
#![expect(
    clippy::expect_used,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly"
)]

use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use pdf_model::view::{Entered, QualifiedName};
use viewer_core::{Command, DocumentId, Edit, Event, PageTarget, Query};

mod support;
#[path = "../../viewer-confined/tests/support/three_pages.rs"]
mod three_pages;
#[path = "../../viewer-confined/tests/support/worker_process.rs"]
mod worker_process;

use support::{DOCUMENT, Window};
use three_pages::{Takes, pages_taking, three_pages};
use worker_process::{kill, the_worker};

/// One test at a time: the workers are found as this process's children of that name.
static ALONE: Mutex<()> = Mutex::new(());

const NEXT: Command = Command::GoTo(PageTarget::Next);

/// The document an earlier state is opened as.
const THEN: DocumentId = DocumentId(2);

/// How long the read ahead may take before the test is failed: a bound on a hang.
const LOST: Duration = Duration::from_secs(120);

/// The processor time `pid` has used, in the system's ticks.
fn worked(pid: u32) -> u64 {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).expect("it runs");
    let after = stat.rsplit(')').next().unwrap_or_default();
    // `utime` and `stime` are the twelfth and thirteenth after the name.
    let ticks = after.split_whitespace().skip(11).take(2);
    ticks
        .filter_map(|ticks| ticks.parse::<u64>().ok())
        .fold(0, u64::saturating_add)
}

/// Whether every thread of `pid` waits for something.
fn rests(pid: u32) -> bool {
    let threads = std::fs::read_dir(format!("/proc/{pid}/task")).expect("it runs");
    threads.flatten().all(|thread| {
        std::fs::read_to_string(thread.path().join("stat")).is_ok_and(|stat| {
            stat.rsplit(')')
                .next()
                .is_some_and(|after| after.starts_with(" S"))
        })
    })
}

/// How many round trips a turn onto a page that takes long is, the worker having been let read it before
/// where `ahead`.
fn trips_of_a_turn(ahead: bool) -> u64 {
    let mut window = Window::confined();
    window.open(pages_taking(Takes::Long, Takes::NoTime));
    window.settle();
    if ahead {
        let worker = the_worker();
        let before = worked(worker);
        assert!(window.seat.read_ahead().is_none(), "the worker reads it");
        assert!(!window.seat.waits(), "and nobody waits for that");
        let began = Instant::now();
        // The page is some tenths of a second of work, of which this is a small part.
        while worked(worker) < before.saturating_add(5) || !rests(worker) {
            assert!(began.elapsed() < LOST, "it is read");
            std::thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(window.seat.page_of(DOCUMENT), Some((0, 3)));
    }
    let before = window.seat.traffic();
    window.did(NEXT);
    assert_eq!(window.seat.page_of(DOCUMENT), Some((1, 3)));
    window.hear_of(Query::Frame);
    let trips = window.seat.traffic().since(&before).round_trips;
    window.did(Command::Close(DOCUMENT));
    trips
}

/// **A page that was read ahead is there with the turn**, and one that was not is waited for.
#[test]
fn the_page_a_person_comes_to_next_was_read_before() {
    let _alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
    assert_eq!(trips_of_a_turn(true), 2, "the read ahead and the turn");
    assert!(
        trips_of_a_turn(false) > 1,
        "it is read while it is waited for"
    );
}

/// What the text field holds.
fn holds(window: &Window) -> Option<String> {
    window
        .seat
        .field_holds(&QualifiedName::root("name"))
        .map(|value| value.text)
}

/// The three pages with an update after them that fills the field.
fn filled_since() -> Vec<u8> {
    let mut window = Window::here();
    window.open(three_pages(false));
    window.did(Command::Edit(Edit::SetField {
        field: QualifiedName::root("name"),
        value: Entered::Text("since".to_owned()),
    }));
    window.did(Command::Save);
    let saved = window.events.into_iter().find_map(|event| match event {
        Event::Saved { bytes, .. } => Some(bytes),
        _ => None,
    });
    saved.expect("the field is saved")
}

/// The earlier state is a document of its own that cannot be changed, outlives the one it was opened out
/// of, and comes back as that state from the death of its worker.
#[test]
fn an_earlier_state_has_a_worker_of_its_own_and_comes_back_as_it_was() {
    let _alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
    let mut window = Window::confined();
    window.open(filled_since());
    window.settle();
    window.did(NEXT);
    window.hear_until(|window| holds(window).is_some());
    assert_eq!(holds(&window).as_deref(), Some("since"));
    let first = the_worker();

    window.did(Command::OpenEarlierState {
        id: THEN,
        of: DOCUMENT,
        state: 0,
    });
    let in_front = |window: &Window| window.seat.in_front().map(|front| front.document());
    assert_eq!(in_front(&window), Some(THEN), "{:?}", window.events);
    window.hear_of(Query::Fields);
    assert_ne!(holds(&window).as_deref(), Some("since"));
    let then = holds(&window);

    window.did(Command::Close(DOCUMENT));
    let began = Instant::now();
    while the_worker() == first {
        assert!(began.elapsed() < LOST, "the first one ends");
        std::thread::sleep(Duration::from_millis(5));
    }
    kill(the_worker());
    window.did(Command::GoTo(PageTarget::Last));
    assert_eq!(window.seat.replaced(), [THEN]);
    window.hear_of(Query::Fields);
    assert_eq!(holds(&window), then);
    window.events.clear();
    window.did(Command::Save);
    assert!(
        matches!(window.events[..], [Event::Refused { document: THEN, .. }]),
        "{:?}",
        window.events
    );
}

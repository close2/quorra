//! A window whose document is read by a confined worker never waits for it, and is told what it does not
//! know yet (ADRs 11568 and 11569).
//!
//! No clause decides any of this. The expectations are the owner's rule that a window goes on answering
//! while a page is read (`doc/questions/A1135`), and that what is not known is said as that and never
//! guessed (ADR 10459).
//!
//! **The worker is stopped by a signal**, and answers nothing until it is let go on: whatever returns
//! meanwhile did not wait for it, whatever the machine's speed. Page two of the document used for the
//! rest never ends (`three_pages`).

#![cfg(target_os = "linux")]
#![expect(
    clippy::expect_used,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly"
)]

use std::fmt::Write as _;
use std::sync::{Mutex, PoisonError};

use pdf_model::restriction::Operation;
use pdf_model::view::{Entered, QualifiedName};
use pdf_syntax::ObjectId;
use viewer_confined::ConfinedError;
use viewer_core::{
    Answer, Command, Edit, Event, Find, FindDirection, Holding, Matching, Moment, PageTarget,
    PageWork, PointerAction, Query, Selection, WhichPages, Zoom,
};
use viewer_seat::{NotYet, Seat};

mod support;
#[path = "../../viewer-confined/tests/support/three_pages.rs"]
#[expect(dead_code, reason = "only one of its long documents is used here")]
mod three_pages;
#[expect(dead_code, reason = "the worker is stopped here and never killed")]
#[path = "../../viewer-confined/tests/support/worker_process.rs"]
mod worker_process;

use support::{DOCUMENT, Window};
use three_pages::three_pages;

/// One test at a time: the worker is found as this process's one child of that name.
static ALONE: Mutex<()> = Mutex::new(());

const NEXT: Command = Command::GoTo(PageTarget::Next);
const PREVIOUS: Command = Command::GoTo(PageTarget::Previous);

/// The middle of the field on page two, and a point with nothing under it.
const FIELD: (f32, f32) = (150.0, 735.0);
const NOTHING: (f32, f32) = (10.0, 10.0);

/// Every question there is, each of a place, a page or a word where it names one.
fn every_question() -> Vec<Query<'static>> {
    let object = ObjectId::new(10, 0);
    vec![
        Query::PageCount,
        Query::CurrentPage,
        Query::View,
        Query::PageGeometry(0),
        Query::Outline,
        Query::Layers,
        Query::Attachments,
        Query::ExternalFiles,
        Query::Collection,
        Query::Articles,
        Query::PageLabel(0),
        Query::Thumbnail(0),
        Query::AttachmentPreview("a file"),
        Query::PrintPage(0),
        Query::PrintSize(0),
        Query::LinkAt(FIELD),
        Query::TextAt(FIELD),
        Query::FieldAt(FIELD),
        Query::Fields,
        Query::Caret {
            at: FIELD,
            offset: 0,
        },
        Query::Offset {
            at: FIELD,
            point: FIELD,
        },
        Query::FieldSelection {
            at: FIELD,
            from: 0,
            to: 1,
        },
        Query::FreeTextAt { at: FIELD },
        Query::Annotation(Holding::At(FIELD)),
        Query::Annotation(Holding::Object(object)),
        Query::Measure(&[[0.0, 0.0], [1.0, 1.0]]),
        Query::Dirty,
        Query::SaveReadsTypingLanguage,
        Query::TimerDue,
        Query::Properties,
        Query::TitleOnThePage,
        Query::HiddenAnnotations,
        Query::Opening,
        Query::Preferences,
        Query::Find("alpha"),
        Query::LogicalSelection,
        Query::Focus,
        Query::Screen(object),
        Query::Highlight,
        Query::Popups,
        Query::Selection,
        Query::Frame,
        Query::AccessibilityTree,
        Query::Reports,
        Query::Readback,
        Query::Text,
        Query::TrustedListReferences,
        Query::Signatures,
        Query::RevocationLocations,
    ]
}

/// Whether [`every_question`] has `query`'s variant: a question added to the vocabulary stops this from
/// compiling, and is then added there.
const fn is_in_every_question(query: Query<'_>) -> bool {
    match query {
        Query::PageCount
        | Query::CurrentPage
        | Query::View
        | Query::PageGeometry(_)
        | Query::Outline
        | Query::Layers
        | Query::Attachments
        | Query::ExternalFiles
        | Query::Collection
        | Query::Articles
        | Query::PageLabel(_)
        | Query::Thumbnail(_)
        | Query::AttachmentPreview(_)
        | Query::PrintPage(_)
        | Query::PrintSize(_)
        | Query::LinkAt(_)
        | Query::TextAt(_)
        | Query::FieldAt(_)
        | Query::Fields
        | Query::Caret { .. }
        | Query::Offset { .. }
        | Query::FieldSelection { .. }
        | Query::FreeTextAt { .. }
        | Query::Annotation(_)
        | Query::Measure(_)
        | Query::Dirty
        | Query::SaveReadsTypingLanguage
        | Query::TimerDue
        | Query::Properties
        | Query::TitleOnThePage
        | Query::HiddenAnnotations
        | Query::Opening
        | Query::Preferences
        | Query::Find(_)
        | Query::LogicalSelection
        | Query::Focus
        | Query::Screen(_)
        | Query::Highlight
        | Query::Popups
        | Query::Selection
        | Query::Frame
        | Query::AccessibilityTree
        | Query::Reports
        | Query::Readback
        | Query::Text
        | Query::TrustedListReferences
        | Query::Signatures
        | Query::RevocationLocations => true,
    }
}

/// A window over the three pages, settled at page one.
fn opened(endless: bool) -> Window {
    let mut window = Window::confined();
    window.open(three_pages(endless));
    window.settle();
    assert_eq!(window.seat.page_of(DOCUMENT), Some((0, 3)));
    window
}

/// Sends the worker `signal`.
fn signal(pid: u32, signal: &str) {
    let sent = std::process::Command::new("kill")
        .args([signal, &pid.to_string()])
        .status()
        .expect("kill runs");
    assert!(sent.success());
}

/// **Whatever a window asks returns while its worker stands still, and says that it is not known**; the
/// answers come once the worker goes on, in the order of what was sent.
#[test]
fn no_question_waits_for_a_worker_that_stands_still() {
    let _alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
    let mut window = opened(false);
    let worker = worker_process::the_worker();
    signal(worker, "-STOP");
    window.send(NEXT);
    assert!(window.seat.waits());
    for query in every_question() {
        assert!(is_in_every_question(query));
        let answer = window.seat.ask(query);
        // That nothing has the focus is known where the worker said so: a turn of the page gives it to
        // nothing (ADR 11724).
        let nothing_has_the_focus = query == Query::Focus && matches!(answer, Ok(Answer::None));
        assert!(
            nothing_has_the_focus || matches!(answer, Err(NotYet)),
            "{query:?} is not known"
        );
        assert_eq!(window.seat.knows(query), nothing_has_the_focus, "{query:?}");
        // Drawn as it was last, and not waited for.
        let _of_before = window.seat.query(query);
    }
    assert!(
        matches!(
            window.seat.query(Query::CurrentPage),
            Answer::Page { index: 0, .. }
        ),
        "what is drawn is of the page that stands"
    );
    everything_else_returns(&mut window.seat);
    window.hear();
    assert!(window.seat.waits(), "nothing was heard");
    signal(worker, "-CONT");
    window.settle();
    assert!(matches!(
        window.seat.ask(Query::CurrentPage),
        Ok(Answer::Page { index: 1, .. })
    ));
    for query in every_question() {
        window.hear_of(query);
    }
    window.hear_until(|window| {
        window.seat.allowed(Operation::Extract).is_ok()
            && window.seat.marked_pages(DOCUMENT).is_ok()
    });
}

/// The rest of what a window asks of its seat.
fn everything_else_returns(seat: &mut Seat) {
    assert_eq!(seat.allowed(Operation::Extract).err(), Some(NotYet));
    assert_eq!(seat.marked_pages(DOCUMENT).err(), Some(NotYet));
    let object = ObjectId::new(10, 0);
    let front = seat.in_front().expect("the document is still in front");
    assert_eq!(front.document(), DOCUMENT);
    assert_eq!(seat.stands_in(DOCUMENT), Some(front));
    assert!(seat.file_of(DOCUMENT).is_some());
    assert_eq!(seat.pages_in_sight(), [0]);
    let _ = (
        seat.opened_over(),
        seat.identifier_of(DOCUMENT),
        seat.undrawn(),
    );
    let _ = (seat.as_it_was(DOCUMENT), seat.file_to_compare(DOCUMENT));
    let _ = (seat.looks_as_signed(), seat.states_of(DOCUMENT));
    let _ = (seat.earlier_states(DOCUMENT), seat.readback_cache(DOCUMENT));
    let _ = (seat.refuses(Operation::Extract, None), seat.departures());
    let _ = (seat.link(Holding::At(FIELD)), seat.address_of(object));
    let _ = (seat.field_holds(&name()), seat.note_says(object));
    let _ = (seat.past(DOCUMENT), seat.past_count(DOCUMENT));
    let _ = (seat.undo_and_redo(DOCUMENT), seat.first_page_of(DOCUMENT));
    let _ = seat.step_place(DOCUMENT, Moment::default());
    let _ = (seat.pages_put_in(DOCUMENT), seat.marks(DOCUMENT));
    let _ = (seat.comments().is_some(), seat.words().is_some());
    let _ = (seat.words_count(DOCUMENT), seat.selected_words(DOCUMENT));
    let _ = (seat.facts(DOCUMENT), seat.report(DOCUMENT));
    let _ = (seat.signed().len(), seat.signature(Holding::At(FIELD)));
    let _ = (seat.signature_marks(), seat.holds_a_signature(DOCUMENT));
    let _ = (seat.preparation().is_some(), seat.read_ahead().is_some());
    let _ = seat.read_out(support::SIZE, 1.0).is_some();
    assert!(seat.read_the_rest().is_empty());
    assert!(seat.anticipate().is_empty());
}

/// The field on page two.
fn name() -> QualifiedName {
    QualifiedName::root("name")
}

/// While a page without end is read, what the page would say is not known and the rest is; the way back
/// is taken all the same, and a stop ends the worker and is said.
#[test]
fn a_page_without_end_holds_back_only_what_it_would_say() {
    let _alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
    let mut window = opened(true);
    window.send(NEXT);
    window.hear_of(Query::CurrentPage);
    assert_eq!(window.seat.page_of(DOCUMENT), Some((1, 3)));
    assert!(window.seat.waits(), "the page is being read");
    for query in [Query::Fields, Query::Selection, Query::Frame] {
        assert!(matches!(window.seat.ask(query), Err(NotYet)), "{query:?}");
    }
    // Where it will stand is known, so that a window shows what it kept of it there, and no more of the one
    // it leaves.
    for (page, stands) in [(1, true), (0, false)] {
        window.hear_of(Query::PageGeometry(page));
        let geometry = window.seat.query(Query::PageGeometry(page));
        assert_eq!(matches!(geometry, Answer::Geometry(_)), stands, "{page}");
    }
    // Nothing had the focus, and a turn gives it to nothing: an arrow key leaves the page.
    assert!(matches!(window.seat.ask(Query::Focus), Ok(Answer::None)));
    assert!(window.seat.knows(Query::Dirty));
    window.send(PREVIOUS);
    window.settle();
    assert_eq!(window.seat.page_of(DOCUMENT), Some((0, 3)));
    assert!(window.seat.knows(Query::Focus));

    window.send(NEXT);
    window.hear_of(Query::CurrentPage);
    window.seat.stop();
    window.hear_until(|window| window.seat.ended().is_some());
    assert!(
        matches!(window.seat.ended(), Some(ConfinedError::Cancelled)),
        "{:?}",
        window.seat.ended()
    );
    assert!(!window.seat.waits(), "nothing more is waited for");
    window.send(PREVIOUS);
    assert!(matches!(window.seat.ask(Query::Focus), Err(NotYet)));
}

/// A page of `operators` that leave no mark.
fn a_page_of_many(operators: usize) -> Vec<u8> {
    let contents = "0 g\n".repeat(operators);
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Count 1 /Kids [3 0 R] >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 600 800] /Resources << >> /Contents 4 0 R >>"
            .to_owned(),
        format!(
            "<< /Length {} >>\nstream\n{contents}\nendstream",
            contents.len()
        ),
    ];
    let mut out = String::from("%PDF-2.0\n");
    let mut table = String::from("0000000000 65535 f \n");
    for (number, object) in (1..).zip(&objects) {
        let _ = writeln!(table, "{:010} 00000 n ", out.len());
        let _ = writeln!(out, "{number} 0 obj\n{object}\nendobj");
    }
    let xref = out.len();
    let _ = write!(
        out,
        "xref\n0 5\n{table}trailer << /Size 5 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF"
    );
    out.into_bytes()
}

/// How far a page has got is known while it is read, and only then: what a window says of a long wait.
#[test]
fn a_page_being_read_says_how_far_it_has_got() {
    let _alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
    let mut window = Window::confined();
    assert!(window.seat.being_read().is_none(), "nothing is open");
    window.open(a_page_of_many(3_000_000));
    let mut seen = Vec::new();
    while window.seat.waits() {
        // Nothing wakes the window for a figure: it looks.
        window.hear();
        if let Some((_, reading)) = window.seat.being_read()
            && reading.operators > 0
            && seen.last() != Some(&reading.operators)
        {
            seen.push(reading.operators);
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    assert!(seen.len() > 2 && seen.is_sorted(), "{seen:?}");
    assert!(window.seat.being_read().is_none(), "the page is there");
}

/// What was sent together is done in order, and heard in order.
#[test]
fn what_is_sent_together_is_done_in_order() {
    let _alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
    let mut window = opened(false);
    let worker = worker_process::the_worker();
    signal(worker, "-STOP");
    window.events.clear();
    window.send(NEXT);
    window.send(Command::Edit(Edit::SetField {
        field: name(),
        value: Entered::Text("one".to_owned()),
    }));
    window.send(NEXT);
    window.send(PREVIOUS);
    signal(worker, "-CONT");
    window.settle();
    let heard: Vec<String> = window
        .events
        .iter()
        .filter_map(|event| match event {
            Event::PageChanged { index, .. } => Some(format!("page {index}")),
            Event::Dirty { dirty, .. } => Some(format!("dirty {dirty}")),
            _ => None,
        })
        .collect();
    assert_eq!(heard, ["page 1", "dirty true", "page 2", "page 1"]);
    assert!(
        window
            .seat
            .field_holds(&name())
            .is_some_and(|value| value.text == "one")
    );
}

/// Words that are to be matched otherwise are not answered as they were matched before, and are as soon as
/// the worker has looked for them so.
#[test]
fn a_search_read_otherwise_is_answered_anew() {
    let _alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
    let mut window = opened(false);
    let find = Query::Find("alph");
    window.hear_of(find);
    assert!(matches!(window.seat.ask(find), Ok(Answer::Found(places)) if places.len() == 1));
    window.seat.match_as(Matching {
        whole_words: true,
        ..Matching::default()
    });
    assert!(matches!(window.seat.ask(find), Err(NotYet)));
    window.hear_of(find);
    assert!(matches!(window.seat.ask(find), Ok(Answer::Found(places)) if places.is_empty()));
}

/// **No worker, no reader**: the seat says which program is missing and answers nothing. It is run as a
/// program that stands in a directory of its own, because the worker is looked for beside the program.
#[test]
fn a_worker_that_is_not_there_is_named() {
    const THIS: &str = "a_worker_that_is_not_there_is_named";
    const ALONE_THERE: &str = "without-a-worker";
    let this = std::env::current_exe().expect("this test");
    if this
        .parent()
        .is_none_or(|place| !place.ends_with(ALONE_THERE))
    {
        let place = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(ALONE_THERE);
        std::fs::create_dir_all(&place).expect("a directory");
        let program = place.join(THIS);
        let _none_of_before = std::fs::remove_file(&program);
        std::fs::hard_link(&this, &program).expect("the same program at another place");
        let ran = std::process::Command::new(&program)
            .args([THIS, "--exact"])
            .env_remove(viewer_confined::WORKER_PATH_VARIABLE)
            .status()
            .expect("the test runs again");
        assert!(ran.success());
        return;
    }
    let (wake, woken) = std::sync::mpsc::channel();
    let mut seat = Seat::confined(600, 800, 1.0, move || {
        let _the_test_is_over = wake.send(());
    });
    seat.handle(Command::Open {
        id: DOCUMENT,
        bytes: three_pages(false).into(),
        password: None,
        fragment: None,
    });
    while seat.ended().is_none() {
        woken.recv().expect("the end is said");
        assert!(seat.hear().is_empty(), "and nothing else");
    }
    assert!(
        matches!(seat.ended(), Some(ConfinedError::WorkerMissing { .. })),
        "{:?}",
        seat.ended()
    );
    let said = seat.ended().map_or_else(String::new, ToString::to_string);
    assert!(said.contains(viewer_confined::WORKER_PROGRAM), "{said}");
    assert!(matches!(seat.ask(Query::PageCount), Err(NotYet)));
    assert_eq!(seat.in_front(), None);
}

/// **What each thing a person does costs in waits of the courier for the worker**: one for a move of the
/// pointer, a typed key, a turn onto a page already read and a scroll, with everything a window asks
/// after it.
///
/// A window that draws its own caret asks where it is after each key, which is among them: that is as far
/// on as the text has grown.
#[test]
fn a_gesture_is_one_round_trip() {
    let _alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
    let mut window = opened(false);
    window.did(NEXT);
    window.did(PREVIOUS);
    window.did(NEXT);
    let pointer = |at, action| Command::Pointer { at, action };
    let typed = |text: &str| {
        Command::Edit(Edit::SetField {
            field: name(),
            value: Entered::Text(text.to_owned()),
        })
    };
    // Each is done twice: what a window asks lately is learnt from the first.
    let gestures: [(&str, Command, Command); 6] = [
        (
            "a move",
            pointer(NOTHING, PointerAction::Moved),
            pointer(FIELD, PointerAction::Moved),
        ),
        ("a key", typed("a"), typed("ab")),
        (
            "a scroll",
            Command::Scroll { dx: 0.0, dy: 5.0 },
            Command::Scroll { dx: 0.0, dy: -5.0 },
        ),
        ("a turn", PREVIOUS, NEXT),
        (
            "a selection",
            Command::Select(Selection::All),
            Command::Select(Selection::None),
        ),
        (
            "a step of a search",
            Command::Find(Find::Start {
                needle: "beta".to_owned(),
                direction: FindDirection::Forward,
            }),
            Command::Find(Find::Stop),
        ),
    ];
    for (what, first, second) in gestures {
        window.did(first);
        asked_after_it(&mut window);
        let before = window.seat.traffic();
        window.did(second);
        asked_after_it(&mut window);
        let after = window.seat.traffic();
        let trips = after.round_trips.saturating_sub(before.round_trips);
        println!(
            "{what}: {trips} round trips, {} bytes sent, {} received",
            after.bytes_sent.saturating_sub(before.bytes_sent),
            after.bytes_received.saturating_sub(before.bytes_received),
        );
        assert_eq!(trips, 1, "{what}");
    }
    let caret = |offset| Query::Caret { at: FIELD, offset };
    window.did(typed("abc"));
    window.hear_of(caret(3));
    let before = window.seat.traffic();
    window.did(typed("abcd"));
    window.hear_of(caret(4));
    let trips = window.seat.traffic().since(&before).round_trips;
    assert_eq!(trips, 1, "a key and where the caret is after it");
    let undone = |window: &Window| window.seat.undo_and_redo(DOCUMENT).0;
    window.hear_until(|window| undone(window).is_some());
    let before = window.seat.traffic();
    window.did(Command::Undo);
    window.did(typed("abcde"));
    assert!(undone(&window).is_some());
    let trips = window.seat.traffic().since(&before).round_trips;
    assert_eq!(trips, 2, "each with what Undo would do after it");
}

/// What a window asks after a command, all of which has to be there.
fn asked_after_it(window: &mut Window) {
    for query in [
        Query::Frame,
        Query::View,
        Query::CurrentPage,
        Query::Selection,
        Query::Highlight,
        Query::Focus,
        Query::Fields,
        Query::Popups,
        Query::Dirty,
        Query::TimerDue,
        Query::LinkAt(FIELD),
        Query::TextAt(FIELD),
        Query::FieldAt(FIELD),
        Query::Annotation(Holding::At(FIELD)),
        Query::PageGeometry(1),
    ] {
        window.hear_of(query);
    }
}

/// Takes page one out.
fn without_page_one() -> Command {
    Command::Edit(Edit::Pages {
        which: WhichPages::These(vec![0]),
        work: PageWork::Delete,
    })
}

/// **A file has the order its pages had when it was made**, though the person moved them before the file
/// came: what is compared with that file is held to that order and not to the one on the screen.
#[test]
fn the_order_of_a_saved_file_is_not_that_of_what_was_done_since() {
    let _alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
    let mut window = opened(false);
    window.did(Command::Edit(Edit::SetField {
        field: name(),
        value: Entered::Text("before the save".to_owned()),
    }));
    assert_eq!(window.seat.pages_as_saved(DOCUMENT), None);
    let worker = worker_process::the_worker();
    signal(worker, "-STOP");
    window.send(Command::Save);
    window.send(without_page_one());
    signal(worker, "-CONT");
    window.settle();
    window.hear_until(|window| window.seat.pages_put_in(DOCUMENT).is_some());
    assert_eq!(window.seat.pages_as_saved(DOCUMENT), Some(0));
    assert_ne!(window.seat.pages_put_in(DOCUMENT), Some(0));
    window.did(Command::Save);
    window.hear_until(|window| window.seat.pages_put_in(DOCUMENT).is_some());
    assert_eq!(
        window.seat.pages_as_saved(DOCUMENT),
        window.seat.pages_put_in(DOCUMENT)
    );
}

/// A page of a hundred thousand small marks, more than a page's pixels are, and under them enough large ones
/// that it is drawn for some time.
fn a_page_long_to_draw() -> Vec<u8> {
    let mut marks = "0.9 0.9 1 rg 20 20 572 752 re f\n".repeat(4_000);
    marks.push_str(&"0 0 1 rg 300 400 1 1 re f\n".repeat(100_000));
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Count 1 /Kids [3 0 R] >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << >> /Contents 4 0 R >>"
            .to_owned(),
        format!("<< /Length {} >>\nstream\n{marks}\nendstream", marks.len()),
    ];
    let mut out = String::from("%PDF-2.0\n");
    let mut table = String::from("xref\n0 5\n0000000000 65535 f \n");
    for (number, object) in (1..).zip(objects) {
        writeln!(table, "{:010} 00000 n ", out.len()).expect("a string takes it");
        write!(out, "{number} 0 obj\n{object}\nendobj\n").expect("a string takes it");
    }
    let at = out.len();
    write!(
        out,
        "{table}trailer\n<< /Size 5 /Root 1 0 R >>\nstartxref\n{at}\n%%EOF\n"
    )
    .expect("a string takes it");
    out.into_bytes()
}

/// **A page that is still drawn is known to stand where it does**, so that a window shows its last picture
/// there, at the size it will have, until the new one comes (ADR 11716).
#[test]
fn a_page_that_is_drawn_still_says_where_it_stands() {
    let _alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
    let mut window = Window::confined();
    window.open(a_page_long_to_draw());
    window.settle();
    window.hear_of(Query::PageGeometry(0));
    let stands = |window: &Window| match window.seat.ask(Query::PageGeometry(0)) {
        Ok(Answer::Geometry(geometry)) => Some((geometry.width, geometry.height)),
        _ => None,
    };
    let picture = |window: &Window| match window.seat.query(Query::Frame) {
        Answer::Frame(frames) => frames
            .first()
            .map(|frame| (frame.raster.width, frame.raster.height)),
        _ => None,
    };
    let before = stands(&window).expect("it is known");
    assert_eq!(picture(&window), Some(before));
    window.send(Command::Zoom {
        zoom: Zoom::In,
        at: None,
    });
    window.hear_until(|window| stands(window).is_some());
    let now = stands(&window).expect("it is known");
    assert!(now.0 > before.0, "{now:?}");
    assert!(window.seat.waits(), "its picture is still to come");
    assert_eq!(picture(&window), Some(before));
    window.settle();
    assert_eq!(stands(&window), Some(now));
    assert_eq!(picture(&window), Some(now));
}

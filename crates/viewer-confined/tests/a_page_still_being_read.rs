//! A page that is being read holds up nothing the host asks (ADR 10620).
//!
//! No clause decides any of this: §7.7.3.3 says what a page is and not when it is on a screen. The
//! expectations are the owner's rule that a window goes on answering while a page is read
//! (`doc/questions/A1135`), and ADR 10442's, that a worker's word asks for nothing.
//!
//! **Page two never ends**: forty levels of forms, each drawing the one below it twice, whose last
//! states a painting operator, are 2^40 readings that keep nothing (ADR 4077). So whatever is answered
//! while the view is on it was answered beside it, whatever the machine's speed, and a call that waited
//! would never return: [`within`] ends the worker then and fails the test by name.

#![cfg(target_os = "linux")]
#![expect(
    clippy::expect_used,
    clippy::panic,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly"
)]

use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use pdf_model::view::Entered;
use viewer_confined::{Ahead, Canceller, Confined, ConfinedError, Reply, Resuming};
use viewer_core::{
    Command, DocumentId, Edit, Event, Find, FindDirection, PageTarget, PointerAction, Query,
    Selection, Zoom,
};

#[path = "support/three_pages.rs"]
mod three_pages;
#[path = "support/worker_process.rs"]
mod worker_process;

use three_pages::{Takes, pages_taking, three_pages};
use worker_process::{kill, the_worker};

const DOCUMENT: DocumentId = DocumentId(1);
const OTHER: DocumentId = DocumentId(2);

/// One test at a time: the worker is found as this process's one child of that name.
static ALONE: Mutex<()> = Mutex::new(());

/// How long a call that waits for page two is let wait before the test is failed: a bound on a hang,
/// never a margin a passing test depends on.
const LOST: Duration = Duration::from_secs(120);

fn open(id: DocumentId, bytes: Vec<u8>) -> Command {
    Command::Open {
        id,
        bytes: bytes.into(),
        password: None,
        fragment: None,
    }
}

/// Runs `scenario` on a viewer with the document open at page one, and fails the test where a call in it
/// waits for a page without end.
fn within(endless: bool, scenario: impl FnOnce(&mut Confined, &Canceller) + Send + 'static) {
    on(three_pages(endless), scenario);
}

/// [`within`], on `document`.
fn on(document: Vec<u8>, scenario: impl FnOnce(&mut Confined, &Canceller) + Send + 'static) {
    let _alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
    let canceller = Canceller::new();
    let watched = canceller.clone();
    let (ended, ends) = std::sync::mpsc::channel::<()>();
    let running = std::thread::spawn(move || {
        let _ended = ended;
        let mut confined = Confined::start_with(&canceller).expect("a confined viewer starts");
        for command in [
            Command::Resize {
                width: 600,
                height: 800,
                scale: 1.0,
            },
            open(DOCUMENT, document),
        ] {
            confined.handle(&command).expect("the command crosses");
        }
        scenario(&mut confined, &canceller);
    });
    let waited = ends.recv_timeout(LOST) == Err(std::sync::mpsc::RecvTimeoutError::Timeout);
    if waited {
        watched.cancel();
    }
    let ran = running.join();
    assert!(!waited, "a call waited for a page without end: {ran:?}");
    if let Err(panic) = ran {
        std::panic::resume_unwind(panic);
    }
}

fn beside(confined: &mut Confined, command: &Command) -> Vec<Event> {
    confined
        .handle_beside(command)
        .expect("the command crosses")
}

fn page(confined: &mut Confined) -> usize {
    match confined.query(Query::View).expect("the question crosses") {
        Reply::View(view) => view.page,
        other => panic!("a view, not {other:?}"),
    }
}

/// The pages a frame shows.
fn shown(confined: &mut Confined) -> Vec<usize> {
    match confined.query(Query::Frame).expect("a frame crosses") {
        Reply::Frame(frames) => frames.iter().map(|framed| framed.page).collect(),
        other => panic!("a frame, not {other:?}"),
    }
}

const NEXT: Command = Command::GoTo(PageTarget::Next);
const PREVIOUS: Command = Command::GoTo(PageTarget::Previous);

/// The view's question, a pointer's move, a typed value, a save and a search's steps are each answered
/// while the page is read, with what they did, and the page goes on being read behind them.
#[test]
fn everything_but_the_page_is_answered_while_a_page_is_read() {
    within(true, |confined, _| {
        beside(confined, &NEXT);
        assert!(confined.is_reading(), "page two has no end");
        assert_eq!(page(confined), 1, "the view is on it already");
        assert_eq!(
            shown(confined),
            [0; 0],
            "and there is nothing of it to show"
        );
        beside(
            confined,
            &Command::Pointer {
                at: (100.0, 100.0),
                action: PointerAction::Moved,
            },
        );
        assert!(confined.is_reading());
        confined
            .query(Query::LinkAt((100.0, 100.0)))
            .expect("what is under the pointer is answered");

        let typed = beside(
            confined,
            &Command::Edit(Edit::SetField {
                field: "name".into(),
                value: Entered::Text("typed".to_owned()),
            }),
        );
        assert!(
            typed
                .iter()
                .any(|event| matches!(event, Event::Dirty { dirty: true, .. })),
            "the value is in the log: {typed:?}"
        );
        let saved = beside(confined, &Command::Save);
        let bytes = saved
            .iter()
            .find_map(|event| match event {
                Event::Saved { bytes, .. } => Some(bytes),
                _ => None,
            })
            .expect("the save is answered");
        assert!(
            bytes.windows(7).any(|window| window == b"(typed)"),
            "with what was typed"
        );
        assert!(confined.is_reading(), "and page two is still being read");
    });
}

/// A search that comes to the page being read waits for that page and not in it: each step is answered
/// with the pages that remain, and none is passed over.
#[test]
fn a_searchs_step_on_the_page_being_read_says_that_it_remains() {
    within(true, |confined, _| {
        beside(confined, &NEXT);
        let start = Command::Find(Find::Start {
            needle: "omega".to_owned(),
            direction: FindDirection::Forward,
        });
        let remain = |events: &[Event]| {
            events.iter().find_map(|event| match event {
                Event::Searched {
                    found: None,
                    remaining,
                    ..
                } => Some(*remaining),
                _ => None,
            })
        };
        let first = remain(&beside(confined, &start)).expect("the step is answered");
        assert!(first > 0, "the search is not over");
        let again = beside(confined, &Command::Find(Find::Continue));
        assert_eq!(remain(&again), Some(first), "page two was passed over");
        assert!(confined.is_reading());
    });
    within(false, |confined, _| {
        beside(confined, &NEXT);
        let mut events = beside(
            confined,
            &Command::Find(Find::Start {
                needle: "omega".to_owned(),
                direction: FindDirection::Forward,
            }),
        );
        while !events
            .iter()
            .any(|event| matches!(event, Event::Searched { found: Some(_), .. }))
        {
            events = beside(confined, &Command::Find(Find::Continue));
        }
        assert_eq!(page(confined), 2, "and it is found once page two is read");
    });
}

/// A second turn before the first one's page is read drops that page rather than wait behind it, and so
/// does a turn back; the turns are made in the order the person made them.
#[test]
fn a_second_turn_drops_the_page_the_first_one_waited_for() {
    within(true, |confined, _| {
        for (turn, stands) in [(NEXT, 2), (PREVIOUS, 1), (PREVIOUS, 0)] {
            if stands == 2 {
                beside(confined, &turn);
                assert!(confined.is_reading());
            }
            beside(confined, &turn);
            if stands == 1 {
                assert!(confined.is_reading(), "page two again");
                continue;
            }
            // Page two would never let this end.
            confined.read_to_the_end().expect("the page is read");
            assert!(!confined.is_reading());
            assert_eq!(page(confined), stands);
            assert_eq!(shown(confined), [stands]);
        }
    });
}

/// The page arrives with [`Confined::read_on`], drawn, and is the page a host that waits is given.
#[test]
fn the_page_arrives_when_its_host_asks_for_it() {
    within(false, |confined, _| {
        beside(confined, &NEXT);
        let mut asked = 0_usize;
        while confined.is_reading() {
            confined.read_on().expect("the page is read on");
            asked = asked.saturating_add(1);
        }
        assert_eq!(shown(confined), [1]);
        let before = confined.traffic().round_trips;
        confined.read_on().expect("nothing is asked");
        assert_eq!(confined.traffic().round_trips, before, "after {asked}");
        // And one made whole after one made beside has no page left out behind it.
        beside(confined, &NEXT);
        confined
            .handle(&Command::Zoom {
                zoom: Zoom::Scale(2.0),
                at: None,
            })
            .expect("the command crosses");
        assert!(!confined.is_reading());
        assert_eq!(shown(confined), [2]);
    });
}

/// Escape: the canceller ends a page that is being read, as it ends one a host waits for.
#[test]
fn a_page_being_read_is_the_persons_to_stop() {
    within(true, |confined, canceller| {
        beside(confined, &NEXT);
        let stopping = canceller.clone();
        let stopped = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(100));
            stopping.cancel();
        });
        let ended = confined.read_to_the_end();
        stopped.join().expect("the canceller's thread ends");
        assert!(matches!(ended, Err(ConfinedError::Cancelled)), "{ended:?}");
    });
}

/// A worker that dies while it reads a page for the screen died of that page, whatever it answered in
/// between: the next one does not read it ahead.
#[test]
fn a_page_that_ended_the_worker_behind_other_answers_is_the_one_blamed() {
    within(true, |confined, _| {
        let resuming = Resuming::new();
        confined.remember_in(resuming.memory());
        beside(confined, &NEXT);
        assert_eq!(page(confined), 1, "an answer in between");
        kill(the_worker());
        let death = confined.read_on().expect_err("the worker is dead");
        assert!(!matches!(death, ConfinedError::Cancelled), "{death}");

        let mut resuming = resuming;
        resuming.after(&death);
        let mut next = Confined::start().expect("another worker starts");
        next.remember_in(resuming.memory());
        for command in [
            Command::Resize {
                width: 600,
                height: 800,
                scale: 1.0,
            },
            open(DOCUMENT, three_pages(true)),
        ] {
            next.handle(&command).expect("the command crosses");
        }
        next.query(Query::Frame).expect("a frame crosses");
        assert_eq!(
            next.read_ahead().expect("a read ahead crosses"),
            Ahead::Nothing,
            "page two is read ahead of somebody on page one"
        );
    });
}

/// A document closed, or left for another, while a page of it is being read lets the page go; coming back
/// to it begins the page again.
#[test]
fn a_document_left_while_its_page_is_read_holds_up_no_other() {
    within(true, |confined, _| {
        confined
            .handle(&open(OTHER, three_pages(false)))
            .expect("the command crosses");
        beside(confined, &Command::Focus(DOCUMENT));
        beside(confined, &NEXT);
        assert!(confined.is_reading());

        beside(confined, &Command::Focus(OTHER));
        assert!(!confined.is_reading(), "the other's page one is read");
        assert_eq!(page(confined), 0);
        beside(confined, &NEXT);
        confined
            .read_to_the_end()
            .expect("the other's page two ends");
        assert_eq!((page(confined), shown(confined)), (1, vec![1]));

        beside(confined, &Command::Focus(DOCUMENT));
        assert!(confined.is_reading(), "page two again");
        beside(confined, &Command::Close(DOCUMENT));
        confined.read_to_the_end().expect("nothing is left to read");
        assert!(!confined.is_reading());
        assert_eq!(page(confined), 1, "the other is in front as it was left");
    });
}

/// **Nothing behind a second turn reads the page turned to in its own answer** (review 3453's C02): a
/// pointer's move in the exchange of two turns is answered beside page three, which never ends, as the
/// turns were beside page two.
#[test]
fn what_follows_a_second_turn_waits_for_no_page_either() {
    on(
        pages_taking(Takes::ForEver, Takes::ForEver),
        |confined, _| {
            let moved = Command::Pointer {
                at: (100.0, 100.0),
                action: PointerAction::Moved,
            };
            confined
                .handle_all_beside(&[NEXT, NEXT, moved])
                .expect("the commands cross");
            assert!(confined.is_reading(), "page three has no end");
            assert_eq!(page(confined), 2);
        },
    );
}

/// What a copy puts on the clipboard.
fn copied(confined: &mut Confined) -> Option<String> {
    beside(confined, &Command::Copy)
        .into_iter()
        .find_map(|event| match event {
            Event::Copied { page_order, .. } => Some(page_order),
            _ => None,
        })
}

/// **Everything selected on a page that is still being read is selected when it is there** (review
/// 3453's C03), and not where the view has left the page meanwhile, or the selection was ended.
#[test]
fn select_all_on_a_page_being_read_is_made_when_the_page_is_there() {
    const ALL: Command = Command::Select(Selection::All);
    for (then, selected) in [
        (None, true),
        (Some(Command::Select(Selection::None)), false),
        (Some(NEXT), false),
    ] {
        on(
            pages_taking(Takes::Long, Takes::NoTime),
            move |confined, _| {
                beside(confined, &NEXT);
                assert!(confined.is_reading(), "page two takes its time");
                beside(confined, &ALL);
                assert!(confined.is_reading(), "control: it still does");
                let left = matches!(then, Some(Command::GoTo(_)));
                if let Some(then) = then {
                    beside(confined, &then);
                }
                confined.read_to_the_end().expect("the page is read");
                if left {
                    beside(confined, &PREVIOUS);
                    confined.read_to_the_end().expect("page two is read");
                }
                assert_eq!(page(confined), 1);
                let text = copied(confined).unwrap_or_default();
                assert_eq!(text.contains("beta"), selected, "{text:?}");
            },
        );
    }
}

/// **A document opened in place of the one whose page is being read waits for none of it** (review
/// 3453's C07): it stands under the same identifier and at a page of the same index.
#[test]
fn a_document_in_place_of_another_does_not_wait_for_its_page() {
    within(true, |confined, _| {
        beside(confined, &NEXT);
        assert!(confined.is_reading());
        beside(
            confined,
            &Command::Open {
                id: DOCUMENT,
                bytes: three_pages(false).into(),
                password: None,
                fragment: Some("page=2".to_owned()),
            },
        );
        confined.read_to_the_end().expect("its own page is read");
        assert_eq!((page(confined), shown(confined)), (1, vec![1]));
    });
}

/// A page the window's size of so many marks that it crosses as pixels (ADR 0607).
fn a_page_of_many_marks() -> Vec<u8> {
    use std::fmt::Write as _;

    let marks = "1 0 0 rg 100 100 200 200 re f\n0 0 1 rg 300 400 1 1 re f\n".repeat(60_000);
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Count 1 /Kids [3 0 R] >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 600 800] /Contents 4 0 R >>".to_owned(),
        format!("<< /Length {} >>\nstream\n{marks}endstream", marks.len()),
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

/// The width and height of the pixels the one page of the frame crossed as, and of the page as it is
/// placed now.
fn pixels_and_page(confined: &mut Confined) -> ((u32, u32), (u32, u32)) {
    let Reply::Frame(frames) = confined.query(Query::Frame).expect("a frame crosses") else {
        panic!("a frame");
    };
    let [shown] = frames.as_slice() else {
        panic!("one page, not {}", frames.len());
    };
    let viewer_confined::Payload::Raster(raster) = &shown.payload else {
        panic!("the page crosses as pixels");
    };
    let pixels = (raster.width, raster.height);
    let Reply::Geometry(page) = confined.query(Query::PageGeometry(0)).expect("it crosses") else {
        panic!("the page is placed");
    };
    (pixels, (page.width, page.height))
}

/// **A zoom of a page that crosses as pixels is answered before the page is drawn** (ADR 11716): with where
/// the page is now and the pixels of before, which a window shows there meanwhile. A second zoom takes the
/// place of the first one's drawing, and the page comes at the size that stands.
#[test]
fn a_page_drawn_as_pixels_holds_no_answer_back() {
    on(a_page_of_many_marks(), |confined, _| {
        let (before, page) = pixels_and_page(confined);
        assert_eq!(before, page, "the first frame was waited for");
        let zoom = Command::Zoom {
            zoom: Zoom::In,
            at: None,
        };
        let mut placed = page;
        for _ in 0..2 {
            beside(confined, &zoom);
            assert!(confined.is_reading(), "the page is on its way");
            let (pixels, page) = pixels_and_page(confined);
            assert_eq!(pixels, before, "the pixels of before");
            assert!(page.0 > placed.0, "placed as the page is now");
            placed = page;
        }
        confined.read_to_the_end().expect("the page is drawn");
        assert!(!confined.is_reading());
        assert_eq!(pixels_and_page(confined), (placed, placed));
    });
}

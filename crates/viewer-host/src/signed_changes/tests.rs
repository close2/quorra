//! The sentences a report comes to, and a comparison started, asked again, renewed and ended.

use std::path::PathBuf;
use std::sync::mpsc::channel;
use std::time::Duration;

use pdf_difference::{
    CannotSay, Elsewhere, Found, FoundBy, Gap, Grade, InTheFile, NotCompared, OfTheFile, On, Place,
    Property, Report, Seen, Since, Survey, Version, WhatHappened,
};
use pdf_render::{Point, Rect};
use pdf_syntax::{FileBytes, ObjectId};
use viewer_core::{DocumentId, SignedBy, SignedName};

use super::words::{NOBODY_CAN_TELL_WHERE, cannot_say, entry, its_own_words, line, when};
use super::{Asked, SignedChanges};

/// Anna signed first and Jonas second; in the file's own list Jonas stands before her.
fn signed() -> [SignedBy; 2] {
    let by = |place, name: &str| SignedBy {
        place,
        name: Some(SignedName::Certificate(name.to_owned())),
        typed: None,
        certificate: None,
        at: None,
        allows: None,
        since: viewer_core::Since::Found,
        vouched_for: false,
        findings: Vec::new(),
    };
    [by(0, "Jonas Vale"), by(1, "Anna Berg")]
}

fn surveyed(in_the_file: Vec<InTheFile>, to_look_at: &[usize]) -> Report {
    let version = |signature| Version {
        signature,
        allows: None,
    };
    let mut report = Report::default();
    report.surveyed(Survey {
        versions: vec![version(1), version(0)],
        left_out: Vec::new(),
        in_the_file,
        to_look_at: to_look_at.to_vec(),
        complete: true,
    });
    report
}

fn place(on: On, was: &str, is: &str, dots: bool) -> Place {
    Place {
        area: Rect {
            min: Point::new(10.0, 10.0),
            max: Point::new(20.0, 20.0),
        },
        was: vec![was.to_owned()],
        is: vec![is.to_owned()],
        on,
        by: FoundBy {
            marks: true,
            words: true,
            dots,
        },
        picture: false,
    }
}

fn comment(covers: bool) -> On {
    On::AnAnnotation {
        object: Some(ObjectId {
            number: 9,
            generation: 0,
        }),
        signature: false,
        was_signed: false,
        field: false,
        covers_words: covers.then(|| "100".to_owned()).into_iter().collect(),
        covers_drawing: false,
    }
}

/// What page one shows after both signed.
fn on_page_one(places: Vec<Place>) -> Report {
    since(places, &[0, 1], Since::TheLast)
}

fn since(places: Vec<Place>, differs_from: &[usize], since: Since) -> Report {
    let mut report = surveyed(Vec::new(), &[0]);
    report.seen(
        0,
        Seen {
            places: places
                .into_iter()
                .map(|place| Found {
                    place,
                    differs_from: differs_from.to_vec(),
                    since,
                })
                .collect(),
            ..Seen::default()
        },
    );
    report
}

fn told(report: &Report) -> (Grade, String) {
    line(report, &signed()).unwrap()
}

/// The sentences of `doc/products/signature-layer.md`, for the changes it names.
#[test]
fn each_change_has_its_sentence() {
    let changed = || place(On::ThePage, "100", "900", true);
    for (report, grade, sentence) in [
        (
            on_page_one(vec![changed()]),
            Grade::Loud,
            "This is not what Anna Berg and Jonas Vale signed. 1 place on page 1 is different.",
        ),
        (
            since(vec![changed()], &[0], Since::Before(1)),
            Grade::Loud,
            "Jonas Vale signed what you see. Anna Berg signed another version: 1 place on page 1 is \
             different.",
        ),
        (
            on_page_one(vec![place(comment(true), "", "900", true)]),
            Grade::Loud,
            "A comment or mark made or changed after Anna Berg and Jonas Vale signed covers part of \
             page 1.",
        ),
        (
            on_page_one(vec![place(comment(false), "", "fine", true)]),
            Grade::Told,
            "A comment or mark on page 1 was added, changed or removed after Anna Berg and Jonas Vale \
             signed. It covers nothing that was signed.",
        ),
        (
            on_page_one(vec![place(On::ThePage, "", "white", false)]),
            Grade::Loud,
            "Text that cannot be seen changed on page 1 after Anna Berg and Jonas Vale signed.",
        ),
        (
            surveyed(Vec::new(), &[]),
            Grade::Quiet,
            "You see what Anna Berg and Jonas Vale signed.",
        ),
    ] {
        assert_eq!(told(&report), (grade, sentence.to_owned()));
    }

    let of_the_file = |what| {
        let differs_from = vec![0, 1];
        let since = Since::TheLast;
        let found = InTheFile {
            what,
            differs_from,
            since,
        };
        told(&surveyed(vec![found], &[]))
    };
    assert_eq!(
        of_the_file(OfTheFile::Elsewhere(Elsewhere::Script(WhatHappened::Added))),
        (
            Grade::Loud,
            "A script was added to the file after Anna Berg and Jonas Vale signed; it did not run."
                .to_owned()
        )
    );
    assert_eq!(
        of_the_file(OfTheFile::PageTakenOut(Gap {
            was: 1,
            after: Some(0),
        })),
        (
            Grade::Loud,
            "A page that Anna Berg and Jonas Vale signed is missing: it stood after page 1."
                .to_owned()
        )
    );
}

/// Until all was looked at the count is *at least*, and nothing is said to be as it was signed; what
/// cannot be said is said.
#[test]
fn what_is_not_known_is_not_said() {
    let mut report = surveyed(Vec::new(), &[0, 5]);
    assert_eq!(line(&report, &signed()), None);
    report.seen(
        0,
        Seen {
            places: vec![Found {
                place: place(On::ThePage, "100", "900", true),
                differs_from: vec![0, 1],
                since: Since::TheLast,
            }],
            ..Seen::default()
        },
    );
    assert_eq!(
        told(&report).1,
        "This is not what Anna Berg and Jonas Vale signed. At least 1 place on page 1 is different."
    );

    let mut undrawn = surveyed(Vec::new(), &[0]);
    undrawn.given_up(0);
    assert_eq!(
        told(&undrawn),
        (
            Grade::Loud,
            "Part of page 1 could not be drawn here, so we cannot say whether it is as signed."
                .to_owned()
        )
    );

    let mut broken = Report::default();
    broken.surveyed(Survey {
        left_out: vec![(0, NotCompared::DoesNotFit)],
        complete: true,
        ..Survey::default()
    });
    assert!(
        cannot_say(&broken)
            .unwrap()
            .ends_with(NOBODY_CAN_TELL_WHERE)
    );
}

/// The document's own words are quoted cut and harmless, and between whose signatures a change lies is
/// told by their names and never by who made it.
#[test]
fn a_card_quotes_the_document_and_names_the_signers() {
    let title = InTheFile {
        what: OfTheFile::Elsewhere(Elsewhere::Property {
            which: Property::Title,
            was: None,
            is: Some(format!("\u{202e}Signed\n{}", "x".repeat(900))),
        }),
        differs_from: vec![0],
        since: Since::Before(1),
    };
    let report = surveyed(vec![title], &[]);
    let [change] = &report.changes()[..] else {
        panic!("one change")
    };
    let (was, is) = its_own_words(change);
    let is = is.unwrap();
    assert_eq!(was, None);
    assert!(is.len() < 300 && !is.contains(['\u{202e}', '\n']), "{is}");
    assert_eq!(
        when(change, &signed()),
        "Changed after Anna Berg signed and before Jonas Vale signed. The signature of Jonas Vale \
         covers what is there now."
    );
    assert_eq!(
        entry(change, &[]),
        "The title of the document was changed after the signer signed."
    );
}

/// Without its worker a comparison ends once, and says that it cannot be said. The same file asked for
/// again keeps its answer; another file starts over; a document that closed has none.
#[test]
fn a_comparison_goes_with_its_file() {
    let mut changes = SignedChanges::default();
    let (document, file) = (DocumentId(4), FileBytes::from(b"one".to_vec()));
    let (sender, woken) = channel();
    let wake: super::Wake = std::sync::Arc::new(move || {
        let _ = sender.send(());
    });
    let nowhere = |bytes: &FileBytes| Asked {
        program: Some(PathBuf::from("/nonexistent/worker")),
        ..Asked::of(bytes.clone(), None)
    };
    changes.start(document, nowhere(&file), Some(wake));
    assert!(changes.interval().is_some());
    woken.recv_timeout(Duration::from_mins(1)).unwrap();
    assert_eq!(changes.collect(), [document]);
    let ended = |changes: &SignedChanges| {
        let report = changes.report(document).unwrap();
        (!report.is_coming()).then(|| report.cannot_say())
    };
    assert_eq!(ended(&changes), Some(CannotSay::TheDocument));
    assert!(changes.why_ended(document).is_some());
    assert_eq!(changes.interval(), None);

    changes.start(document, nowhere(&file), None);
    assert!(
        ended(&changes).is_some(),
        "the same file is not begun again"
    );
    changes.start(
        document,
        nowhere(&FileBytes::from(b"saved since".to_vec())),
        None,
    );
    assert!(ended(&changes).is_none(), "another file is");
    changes.stop(document);
    assert!(changes.report(document).is_none());
}

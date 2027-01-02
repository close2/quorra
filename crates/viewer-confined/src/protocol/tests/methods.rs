//! What a window asks by a method crosses as it was, and what no viewer would have said is refused.

use std::sync::Arc;

use pdf_model::restriction::Operation;
use pdf_render::{Point, Rect};
use pdf_syntax::{Date, ObjectId};
use viewer_core::{
    Allows, Damage, Day, Deed, Did, DocumentId, EarlierState, Facts, Finding, HeldBy, Holding,
    IssuersAnswered, Listed, LooksSigned, Marked, Marks, Matching, Moment, PageWords,
    PageWordsParts, PastEntry, PictureOf, Place, PlaceInTheFile, ShownAsSigned, SignatureMark,
    SignedBy, SignedName, Since, Step, Told, Topic, Unsearched, Word,
};

use crate::by_method::name_of;
use crate::protocol::{
    ProtocolError, body_of_answered, decode_answered, decode_method, encode_answered,
    encode_method, still_stands,
};
use crate::{About, Answered, Method, Past, Standing, Under};

const DOCUMENT: DocumentId = DocumentId(7);

fn object(number: u32) -> ObjectId {
    ObjectId {
        number,
        generation: 0,
    }
}

/// One question of each kind that shares the frame.
fn every_method() -> Vec<Method> {
    let area = Rect::from_corners(Point::new(1.0, 2.0), Point::new(30.0, 40.0));
    vec![
        Method::Standing(DOCUMENT),
        Method::About(DOCUMENT),
        Method::Past(DOCUMENT),
        Method::EarlierStates(DOCUMENT),
        Method::PageNames(DOCUMENT),
        Method::ShownAt(PlaceInTheFile::Area(3, area)),
        Method::ShownAt(PlaceInTheFile::Page(2)),
        Method::ShownAt(PlaceInTheFile::Box(object(9))),
        Method::SignatureMarks,
        Method::Refuses(Operation::Modify, None),
        Method::Refuses(Operation::Annotate, Some(object(4))),
        Method::Under(Holding::At((3.5, 4.5))),
        Method::Under(Holding::Object(object(4))),
        Method::NoteSays(object(5)),
        Method::MatchAs(Matching {
            whole_words: true,
            same_capitals: false,
        }),
        Method::Words(6),
        Method::Places {
            page: 6,
            needle: Arc::from("wörd"),
            matching: Matching::default(),
        },
        Method::Comments(6),
        Method::Picture(PictureOf::FirstPage(DOCUMENT)),
        Method::Picture(PictureOf::Page(DOCUMENT, 4)),
        Method::Picture(PictureOf::Step(DOCUMENT, Moment { edits: 3, acts: 1 })),
    ]
}

fn signature() -> SignedBy {
    SignedBy {
        place: 1,
        name: Some(SignedName::Certificate("A. Signer".to_owned())),
        typed: Some("somebody".to_owned()),
        certificate: Some(vec![0x30, 0]),
        at: Some(Date {
            year: 2026,
            month: 12,
            day: 31,
            hour: 23,
            minute: 59,
            second: 58,
            offset: Some(-330),
        }),
        allows: Some(Allows::FillingIn),
        since: Since::WhatIsAllowed,
        vouched_for: true,
        findings: Finding::EVERY
            .into_iter()
            .map(|finding| match finding {
                Finding::RanOut { .. } => Finding::RanOut {
                    on: Some(Day {
                        year: 2025,
                        month: 2,
                        day: 28,
                    }),
                },
                finding => finding,
            })
            .collect(),
    }
}

/// An answer with every field said, to each question whose answer has any.
#[expect(
    clippy::too_many_lines,
    reason = "one answer for each thing a viewer answers by a method, with every field said"
)]
fn answers() -> Vec<(Method, Answered)> {
    let topics = [
        Topic::Damage,
        Topic::Permissions,
        Topic::PageOrder,
        Topic::Asks,
        Topic::Files,
        Topic::Form,
        Topic::Structure,
        Topic::Signature {
            by: signature(),
            word: Word::TimeStamp,
        },
        Topic::PlacesToSign { count: 2 },
        Topic::AllSignatures {
            authority_named: true,
        },
    ];
    let about = About {
        facts: Some(Facts {
            damage: Damage::EndMissing,
            pages_in_a_guessed_order: true,
            asks_for_more: true,
            builds_its_own_pages: false,
            withheld: vec![Operation::Print, Operation::Extract],
            to_fill_in: true,
            files_inside: 3,
            signatures: Some(vec![signature()]),
            places_to_sign: 1,
            shown_as_signed: Some(ShownAsSigned {
                name: Some(SignedName::File("typed".to_owned())),
                at: None,
                holds: true,
            }),
            issuers_answered: Some(IssuersAnswered {
                from: -5,
                until: Some(9),
            }),
        }),
        report: Some(
            topics
                .into_iter()
                .map(|topic| Told {
                    topic,
                    notes: vec!["a sentence".to_owned()],
                })
                .collect(),
        ),
        signed: vec![signature()],
        revocation_wanted: vec![pdf_signature::revocation::wanted::Wanted {
            position: 1,
            serial_number: vec![1, 2],
            crls: vec!["http://a.example/".to_owned()],
            ocsp: Vec::new(),
            certificates: vec!["http://b.example/".to_owned()],
        }],
        own_certificate: Some(vec![1, 2, 3]),
        identifier: Some([vec![1], vec![2, 3]]),
        reference_refusals: vec![pdf_model::reference::Refusal::Unidentified {
            name: "a file".to_owned(),
        }],
    };
    let past = Past {
        count: 4,
        entries: [
            None,
            Some(HeldBy::Later(Moment { edits: 2, acts: 0 })),
            Some(HeldBy::AScript),
            Some(HeldBy::ItsReach),
            Some(HeldBy::NoChange),
            Some(HeldBy::Gone),
        ]
        .into_iter()
        .map(|held_by| PastEntry {
            at: Moment { edits: 1, acts: 2 },
            made: 9,
            step: Step {
                deed: Deed::Saved,
                pages: Vec::new(),
            },
            page_gone: false,
            taken_back: true,
            taken_out: false,
            held_by,
        })
        .collect(),
    };
    let words = PageWords::from_parts(PageWordsParts {
        text: Arc::from("שלום hidden word"),
        runs: vec![(0..8, true)],
        hidden: std::iter::once(9..15).collect(),
        tagged: true,
        unsearched: Some(Unsearched::NamelessLetters),
    });
    assert!(words.is_some());
    vec![
        (
            Method::Standing(DOCUMENT),
            Answered::Standing(Arc::new(Standing {
                past_count: 1,
                words_count: 2,
                information_count: 3,
                pages_put_in: 4,
                states: 5,
                report_is_made: true,
                was_signed: true,
                selected_words: Some((1, (2, 3))),
                undrawn: (6, 2),
                marks: Marks {
                    mine: 2,
                    in_file: true,
                },
                ..Standing::default()
            })),
        ),
        (Method::About(DOCUMENT), Answered::About(Arc::new(about))),
        (Method::Past(DOCUMENT), Answered::Past(Arc::new(past))),
        (
            Method::EarlierStates(DOCUMENT),
            Answered::EarlierStates(Arc::new(Listed {
                states: vec![EarlierState {
                    state: 2,
                    at: None,
                    did: Some(Did {
                        pages: (1, 2),
                        notes_added: 1,
                        signed: true,
                        ..Did::default()
                    }),
                }],
                older: 3,
            })),
        ),
        (
            Method::PageNames(DOCUMENT),
            Answered::PageNames(Arc::from(["iii".to_owned(), String::new()])),
        ),
        (
            Method::ShownAt(PlaceInTheFile::Page(0)),
            Answered::ShownAt(Some([1.0; 8])),
        ),
        (
            Method::SignatureMarks,
            Answered::SignatureMarks(Arc::from(vec![
                SignatureMark {
                    what: Marked::Signature(1),
                    page: Some(0),
                    quad: Some([2.0; 8]),
                },
                SignatureMark {
                    what: Marked::LooksSigned(LooksSigned::Words(Some("who".to_owned()))),
                    page: None,
                    quad: None,
                },
            ])),
        ),
        (
            Method::Refuses(Operation::Modify, None),
            Answered::Refuses(true),
        ),
        (
            Method::Under(Holding::At((0.0, 0.0))),
            Answered::Under(Under {
                link: Some(object(3)),
                address: Some("https://a.example/".to_owned()),
                signature: Some(1),
            }),
        ),
        (
            Method::NoteSays(object(3)),
            Answered::NoteSays(Some("a note".to_owned())),
        ),
        (Method::MatchAs(Matching::default()), Answered::MatchesSo),
        (Method::Words(0), Answered::Words(words)),
        (
            Method::Places {
                page: 0,
                needle: Arc::from("a"),
                matching: Matching::default(),
            },
            Answered::Places(Some(vec![Place {
                page: 0,
                quads: vec![[1.0; 8], [2.0; 8]],
            }])),
        ),
        (Method::Comments(0), Answered::Comments(None)),
        (
            Method::Picture(PictureOf::FirstPage(DOCUMENT)),
            Answered::Picture(None),
        ),
    ]
}

#[test]
fn every_question_crosses_with_the_name_of_what_is_held() {
    for method in every_method() {
        let bytes = encode_method(&method, 77);
        assert_eq!(decode_method(&bytes), Ok((method, 77)));
        for cut in 0..bytes.len() {
            assert!(decode_method(&bytes[..cut]).is_err());
        }
        let longer = [bytes.as_slice(), &[0]].concat();
        assert!(decode_method(&longer).is_err());
    }
    let long = Method::Places {
        page: 0,
        needle: Arc::from("é".repeat(5000)),
        matching: Matching::default(),
    };
    assert!(matches!(
        decode_method(&encode_method(&long, 0)),
        Err(ProtocolError::Impossible { .. })
    ));
}

#[test]
fn every_answer_crosses_as_it_was_and_no_part_of_one_does() {
    for (method, answer) in answers() {
        let bytes = encode_answered(&answer, 0);
        let read = decode_answered(&method, &bytes)
            .expect("what was written reads back")
            .expect("nothing was held");
        assert_eq!(format!("{read:?}"), format!("{answer:?}"));
        for cut in 0..bytes.len() {
            assert!(
                decode_answered(&method, &bytes[..cut]).is_err(),
                "{method:?} cut at {cut}"
            );
        }
    }
}

#[test]
fn an_answer_that_is_held_is_named_and_not_sent_again() {
    for (method, answer) in answers() {
        let bytes = encode_answered(&answer, 0);
        let name = name_of(body_of_answered(&bytes));
        assert_ne!(name, 0);
        assert_eq!(encode_answered(&answer, name), still_stands());
        assert!(matches!(
            decode_answered(&method, &still_stands()),
            Ok(None)
        ));
        assert_eq!(encode_answered(&answer, name ^ 1), bytes);
    }
}

#[test]
fn what_no_viewer_says_is_refused() {
    let words = |runs, hidden| {
        PageWords::from_parts(PageWordsParts {
            text: Arc::from("é word"),
            runs,
            hidden,
            tagged: false,
            unsearched: None,
        })
    };
    assert!(words(vec![(0..2, true)], std::iter::once(3..4).collect()).is_some());
    for (runs, hidden) in [
        // Inside a letter, past the end, backwards, out of order, and one over another.
        (vec![(1..2, true)], vec![]),
        (vec![(0..99, true)], vec![]),
        (vec![], vec![std::ops::Range { start: 4, end: 3 }]),
        (vec![], vec![5..6, 3..4]),
        (vec![], vec![3..5, 4..6]),
    ] {
        assert!(words(runs, hidden).is_none());
    }
    // A month that is none: the date is behind a place, two names and a certificate that are not there.
    let mut told = signature();
    told.findings = Vec::new();
    told.at = told.at.map(|at| Date { month: 13, ..at });
    let about = About {
        signed: vec![told],
        ..About::default()
    };
    let bytes = encode_answered(&Answered::About(Arc::new(about)), 0);
    assert!(matches!(
        decode_answered(&Method::About(DOCUMENT), &bytes),
        Err(ProtocolError::Unbuildable { .. })
    ));
    assert!(matches!(
        decode_answered(&Method::Words(0), &[2]),
        Ok(Some(Answered::Later))
    ));
    assert!(decode_answered(&Method::Words(0), &[3]).is_err());
}

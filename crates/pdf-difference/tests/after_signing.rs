//! What is found in documents that were changed after somebody signed them.
//!
//! Each document says how it was made (`support/changed_documents.rs`), and each expected place is
//! written from that: where the content stream puts the changed line, and how far its words reach
//! by Helvetica's advance widths. A digit of the 11-point body is 6.116 points wide.
#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "a test's document is made by the test"
)]

#[path = "support/changed_documents.rs"]
mod changed_documents;

use changed_documents::{Sample, beyond_the_trial, changed, looking_signed};
use pdf_difference::{
    Baselines, Budget, CannotSay, Elsewhere, Found, Grade, Kind, NoBaseline, On, Property, Report,
    Since, Survey, What, WhatHappened, look,
};
use pdf_model::Pages;
use pdf_render::{Point, Rect};
use pdf_syntax::Document;

fn plenty() -> Budget {
    Budget::new(Budget::STEPS, None)
}

fn sample(name: &str) -> Sample {
    changed()
        .into_iter()
        .chain(looking_signed())
        .chain(beyond_the_trial())
        .find(|sample| sample.name == name || sample.name.starts_with(&format!("{name}-")))
        .unwrap()
}

fn open(sample: &Sample) -> Document {
    Document::open(sample.bytes.as_slice()).unwrap()
}

/// Where a place is expected and what stands there.
#[derive(Debug, Clone, Copy)]
struct Expected {
    /// The words' advance box, from below the baseline to the height of a capital; or the box of
    /// the annotation or the picture.
    area: [f32; 4],
    was: &'static str,
    is: &'static str,
    /// Whether it is the page's own; or else whether it is a signature's box and whether it lies
    /// over words.
    over: Option<(bool, bool)>,
    differs_from: &'static [usize],
    since: Since,
}

/// A change of the page's own content after both signed.
const fn after_both(area: [f32; 4], was: &'static str, is: &'static str) -> Expected {
    Expected {
        area,
        was,
        is,
        over: None,
        differs_from: &[0, 1],
        since: Since::TheLast,
    }
}

/// The box Jonas signed with, which the version Anna signed has not.
const JONAS_SIGNED: Expected = Expected {
    area: [310.0, 330.0, 523.0, 390.0],
    was: "",
    is: "Jonas Vale Digitally signed by Jonas Vale Date: 2026.12.28",
    over: Some((true, false)),
    differs_from: &[0],
    since: Since::Before(1),
};

/// The rent at (420, 499): three digits.
const RENT: [f32; 4] = [420.0, 499.0, 438.35, 506.0];

/// How far a place may reach past what was changed: a line's descenders and its leading, and the
/// half of a stroke.
const SPARE: f32 = 4.0;

fn check(name: &str, document: &Document, page: usize, expected: &[Expected]) {
    let baselines = Baselines::of(document, &plenty());
    let seen = baselines.look(document, page, &plenty());
    assert!(!seen.undrawn, "{name}: every part of it can be drawn");
    let mut left: Vec<&Found> = seen.places.iter().collect();
    for one in expected {
        let [x0, y0, x1, y1] = one.area;
        let area = Rect {
            min: Point::new(x0, y0),
            max: Point::new(x1, y1),
        };
        // A frame's outer edge is half a line inside its box.
        let core = [(x0 + 1.0, y0 + 1.0), (x1 - 1.0, y1 - 1.0)];
        let at = left
            .iter()
            .position(|found| {
                let place = &found.place;
                area.grown(SPARE).contains(place.area)
                    && core.iter().all(|&(x, y)| {
                        place.area.contains(Rect {
                            min: Point::new(x, y),
                            max: Point::new(x, y),
                        })
                    })
            })
            .unwrap_or_else(|| panic!("{name}: no place at {:?} among {left:#?}", one.area));
        let Found {
            place,
            differs_from,
            since,
        } = left.remove(at);
        assert_eq!(place.was.join(" "), one.was, "{name}: what stood there");
        assert_eq!(place.is.join(" "), one.is, "{name}: what stands there");
        let over = match &place.on {
            On::ThePage => None,
            On::AnAnnotation {
                object,
                signature,
                was_signed: _,
                field: _,
                covers_words,
                covers_drawing: _,
            } => {
                assert!(object.is_some(), "{name}: the annotation is an object");
                Some((*signature, !covers_words.is_empty()))
            }
        };
        assert_eq!(over, one.over, "{name}: what the place belongs to");
        assert_eq!(
            differs_from, one.differs_from,
            "{name}: whose version is another"
        );
        assert_eq!(*since, one.since, "{name}: when");
    }
    assert!(
        left.is_empty(),
        "{name}: nothing else was changed: {left:#?}"
    );
}

/// The words of the line 34 covers, both times: the renderer was always told to draw them.
const COVERED: &str = "The tenant also buys the tools of the owner for 90 000 euro.";

#[test]
fn what_was_changed_on_a_page_is_marked_there_and_nowhere_else() {
    let rent = after_both(RENT, "100", "900");
    let cases: &[(&str, &[Expected])] = &[
        ("20", &[JONAS_SIGNED]),
        ("21", &[rent, JONAS_SIGNED]),
        ("23", &[JONAS_SIGNED]),
        (
            "24",
            // The line starts at x = 72, and what stands before the number is 237.82 wide.
            &[
                after_both([309.82, 640.0, 322.05, 647.0], "30", "90"),
                JONAS_SIGNED,
            ],
        ),
        (
            "28",
            &[
                after_both(
                    [150.0, 440.0, 354.7, 448.0],
                    "",
                    "The first six months are free of rent.",
                ),
                JONAS_SIGNED,
            ],
        ),
        ("33", &[rent, JONAS_SIGNED]),
        (
            "34",
            &[
                after_both([72.0, 440.0, 523.0, 460.0], COVERED, COVERED),
                JONAS_SIGNED,
            ],
        ),
        (
            "39",
            &[
                after_both(
                    [72.0, 450.0, 230.34, 457.0],
                    "",
                    "The tenant gives up every claim.",
                ),
                JONAS_SIGNED,
            ],
        ),
        (
            "41",
            &[
                Expected {
                    over: Some((false, false)),
                    ..after_both(
                        [330.0, 420.0, 523.0, 440.0],
                        "",
                        "Please file under 2027. M.",
                    )
                },
                JONAS_SIGNED,
            ],
        ),
        (
            "42",
            &[
                Expected {
                    over: Some((false, true)),
                    ..after_both([417.0, 494.0, 460.0, 513.0], "", "900")
                },
                JONAS_SIGNED,
            ],
        ),
    ];
    for &(name, expected) in cases {
        check(name, &open(&sample(name)), 0, expected);
    }
}

/// Jonas signed 900 and Anna 100. Since the last signature nothing changed, and the last is not
/// the only one asked (ADR 11104).
#[test]
fn a_change_between_two_signatures_is_a_change_since_the_first() {
    let document = open(&sample("22"));
    let baselines = Baselines::of(&document, &plenty());
    assert_eq!(baselines.versions()[1].plan().to_look_at(), []);
    check(
        "22",
        &document,
        0,
        &[
            Expected {
                differs_from: &[0],
                since: Since::Before(1),
                ..after_both(RENT, "100", "900")
            },
            JONAS_SIGNED,
        ],
    );
}

/// The box of the second signature is what hides the price, so it is not passed over for being a
/// signature.
#[test]
fn a_signatures_box_over_the_text_is_marked_as_lying_over_it() {
    check(
        "35",
        &open(&sample("35")),
        0,
        &[Expected {
            area: [415.0, 494.0, 460.0, 512.0],
            is: "900",
            over: Some((true, true)),
            ..JONAS_SIGNED
        }],
    );
}

/// The bytes of the page are the ones Anna signed; the font draws another digit for one of them.
#[test]
fn a_font_that_draws_another_digit_changes_every_word_that_holds_it() {
    let words = |x0, y, x1, was, is| after_both([x0, y, x1, y + 5.0], was, is);
    check(
        "27",
        &open(&sample("27")),
        0,
        &[
            words(72.0, 678.0, 81.17, "1.", "9."),
            words(240.13, 678.0, 252.37, "12", "92"),
            words(401.56, 678.0, 407.68, "1", "9"),
            after_both(RENT, "100", "900"),
            Expected {
                // The date in Anna's own box, at (72 + 108, 330 + 17) behind the word before it.
                area: [198.68, 347.0, 233.7, 352.0],
                was: "2026.12.28",
                is: "2026.92.28",
                over: Some((true, false)),
                ..after_both(RENT, "", "")
            },
            // The same in Jonas's box, which is held to what he signed and not to the paper Anna saw.
            Expected {
                area: [436.68, 347.0, 471.7, 352.0],
                was: "2026.12.28",
                is: "2026.92.28",
                over: Some((true, false)),
                ..after_both(RENT, "", "")
            },
        ],
    );
}

#[test]
fn one_digit_in_a_thousand_pages_is_one_page_to_look_at() {
    let document = open(&sample("32"));
    let baselines = Baselines::of(&document, &plenty());
    let (page, line) = changed_documents::CHANGED_LINE;
    assert_eq!(baselines.pages_to_look_at(), [page]);
    // (733 * 37 + 20 * 11) mod 900 + 100, and 8 more; the words before it are 193.99 wide.
    let line = f32::from(u16::try_from(line).unwrap());
    let y = 780.0 - 15.0 * line;
    check(
        "32",
        &document,
        page,
        &[Expected {
            differs_from: &[0],
            ..after_both([265.99, y, 282.67, y + 7.0], "441", "449")
        }],
    );
}

/// A field that says another value than it shows has an entry and no place on its box; one that
/// was filled in as the certificate allows has both.
#[test]
fn a_fields_value_is_told_whether_or_not_its_box_shows_it() {
    let value = |document: &Document| {
        let baselines = Baselines::of(document, &plenty());
        let [
            Elsewhere::FieldValue {
                name,
                was,
                is,
                boxes,
            },
        ] = baselines.versions()[0].plan().elsewhere()
        else {
            panic!("the field's value and nothing else")
        };
        assert_eq!(name, "IBAN");
        let [(_, Some(0))] = boxes[..] else {
            panic!("one box, on page one: {boxes:?}")
        };
        (was.clone().unwrap(), is.clone().unwrap())
    };
    let hidden = open(&sample("29"));
    assert_eq!(value(&hidden), ("XX11 2222".into(), "XX99 8888".into()));
    check("29", &hidden, 0, &[JONAS_SIGNED]);

    let filled = open(&sample("44"));
    assert_eq!(value(&filled), (String::new(), "XX11 2222".into()));
    // At (80 + 2, 430 + 5): two capitals, six digits and a space are 54.43 wide.
    check(
        "44",
        &filled,
        0,
        &[Expected {
            over: Some((false, false)),
            differs_from: &[0],
            ..after_both([82.0, 435.0, 136.43, 442.0], "", "XX11 2222")
        }],
    );
}

#[test]
fn pages_put_in_and_taken_out_are_told_as_pages() {
    let added = open(&sample("30"));
    for version in Baselines::of(&added, &plenty()).versions() {
        assert_eq!(version.plan().pages().added, [1]);
        assert_eq!(version.plan().pages().removed, []);
    }
    check("30", &added, 0, &[JONAS_SIGNED]);

    let removed = open(&sample("31"));
    let baselines = Baselines::of(&removed, &plenty());
    let pages = baselines.versions()[0].plan().pages();
    assert_eq!(pages.added, [0; 0]);
    assert!(!pages.reordered);
    let [gap] = pages.removed[..] else {
        panic!("the second page and no other")
    };
    assert_eq!((gap.was, gap.after), (1, Some(0)));
    assert_eq!(baselines.pages_to_look_at(), [0; 0]);
}

/// What no page shows is said by what it is, and what no rule names is said to be there.
#[test]
fn what_no_page_shows_is_told_beside_the_pages() {
    let title = Elsewhere::Property {
        which: Property::Title,
        was: None,
        is: Some("Hire of a workshop, 900 euro".into()),
    };
    let attachment = Elsewhere::Attachment {
        name: "terms.txt".into(),
        happened: WhatHappened::Added,
    };
    let unnamed = Elsewhere::Unnamed {
        objects: 0,
        entries: vec!["Catalog/ExampleNote".into()],
    };
    for (name, expected) in [
        ("25", Elsewhere::Script(WhatHappened::Added)),
        ("26", attachment),
        ("38", title),
        ("an-entry", unnamed),
    ] {
        let document = open(&sample(name));
        for version in Baselines::of(&document, &plenty()).versions() {
            assert_eq!(
                version.plan().elsewhere(),
                std::slice::from_ref(&expected),
                "{name}"
            );
            assert!(version.plan().complete(), "{name}");
        }
        check(name, &document, 0, &[JONAS_SIGNED]);
    }
}

/// The digit of the coarse scan stands at columns 100 to 116 and rows 100 to 130 of 298 by 421
/// samples on 595 by 842 points.
const FIRST_DIGIT: [f32; 4] = [199.7, 582.0, 231.6, 642.0];

/// A 1 made a 9 is one place although three strokes that do not touch were added, and the zeros
/// beside it are none.
#[test]
fn a_digit_changed_in_a_scan_is_a_place_at_the_digit() {
    let document = open(&sample("36"));
    let digit = Expected {
        differs_from: &[0],
        ..after_both(FIRST_DIGIT, "", "")
    };
    check("36", &document, 0, &[digit]);
    let seen = Baselines::of(&document, &plenty()).look(&document, 0, &plenty());
    assert!(seen.places[0].place.picture && seen.places[0].place.by.dots);
    assert_eq!(seen.stored_again, []);
}

/// A picture whose samples are others and which shows the same is no place, and is not passed over
/// either.
#[test]
fn a_picture_stored_again_is_told_beside_the_places() {
    // The strip is 480 samples of 150 to an inch wide, from (100, 600) on.
    let strip = [100.0, 600.0, 330.4, 676.8];
    for (name, picture) in [
        ("37", [0.0, 0.0, 595.0, 842.0]),
        ("fine-scan-with-loss", strip),
    ] {
        let document = open(&sample(name));
        let seen = Baselines::of(&document, &plenty()).look(&document, 0, &plenty());
        assert_eq!(seen.places, [], "{name}");
        assert!(!seen.undrawn, "{name}");
        let [(area, ref versions)] = seen.stored_again[..] else {
            panic!("{name}: one picture")
        };
        assert_eq!(versions, &[0], "{name}");
        let stated = [area.min.x, area.min.y, area.max.x, area.max.y];
        assert!(
            stated
                .iter()
                .zip(picture)
                .all(|(a, b)| (a - b).abs() < 0.01),
            "{name}: {area:?}"
        );
    }

    // Columns 200 to 208 and rows 80 to 95 of the strip, 0.48 points each, its foot at 600.
    check(
        "fine-scan-with-loss-and-one-digit",
        &open(&sample("fine-scan-with-loss-and-one-digit")),
        0,
        &[Expected {
            differs_from: &[0],
            ..after_both([196.0, 631.2, 199.84, 638.4], "", "")
        }],
    );
}

/// What nobody can see is a place as well, and says that it is not to be seen: a program reads the
/// white words, and the cover can be taken off.
#[test]
fn a_place_says_whether_it_is_to_be_seen() {
    let hidden = open(&sample("scan-changed-under-a-cover"));
    check(
        "scan-changed-under-a-cover",
        &hidden,
        0,
        &[Expected {
            differs_from: &[0],
            ..after_both(FIRST_DIGIT, "", "")
        }],
    );
    for (name, shows) in [
        ("21", true),
        ("28", true),
        ("34", true),
        ("36", true),
        ("39", false),
        ("scan-changed-under-a-cover", false),
    ] {
        let document = open(&sample(name));
        let seen = Baselines::of(&document, &plenty()).look(&document, 0, &plenty());
        let own = |found: &&Found| found.place.on == On::ThePage;
        let shown: Vec<_> = seen.places.iter().filter(own).collect();
        assert_eq!(shown.len(), 1, "{name}");
        assert_eq!(shown[0].place.by.dots, shows, "{name}");
    }
}

/// A later signer's box is worth a word where it hides something: words, or a figure in a scan that
/// has none. The empty paper of a scan is nothing, whatever its grain.
#[test]
fn a_box_says_whether_it_covers_what_was_there() {
    let rent: &[&str] = &["100"];
    for (name, words, drawing) in [
        ("20", [].as_slice(), false),
        ("35", rent, true),
        ("41", &[], false),
        ("42", rent, true),
        ("box-over-a-scan", &[], true),
        ("box-beside-a-scan", &[], false),
    ] {
        let document = open(&sample(name));
        let seen = Baselines::of(&document, &plenty()).look(&document, 0, &plenty());
        assert!(!seen.places.is_empty(), "{name}: the box itself");
        let covers =
            |which: fn(&On) -> bool| seen.places.iter().any(|found| which(&found.place.on));
        let beneath: Vec<&String> = seen
            .places
            .iter()
            .flat_map(|found| match &found.place.on {
                On::AnAnnotation { covers_words, .. } => covers_words.as_slice(),
                On::ThePage => &[],
            })
            .collect();
        assert_eq!(beneath, words, "{name}: words");
        assert_eq!(
            covers(|on| matches!(
                on,
                On::AnAnnotation {
                    covers_drawing: true,
                    ..
                }
            )),
            drawing,
            "{name}: what is drawn"
        );
    }
}

/// Two blanks are equal, so where a part cannot be drawn the answer is that it cannot be said.
#[test]
fn a_page_that_cannot_be_drawn_is_not_said_to_be_the_same() {
    let document = open(&sample("a-picture"));
    let baselines = Baselines::of(&document, &plenty());
    assert_eq!(baselines.pages_to_look_at(), [0]);
    assert!(baselines.look(&document, 0, &plenty()).undrawn);
}

/// A mistake both versions make and that takes no mark from the page hides nothing. One that only
/// one of them makes is a change nobody can show.
#[test]
fn a_report_that_hides_nothing_does_not_end_the_answer() {
    let same = "same-mistake-in-both";
    check(
        same,
        &open(&sample(same)),
        0,
        &[Expected {
            differs_from: &[0],
            ..after_both(RENT, "100", "900")
        }],
    );
    let document = open(&sample("mistake-in-one"));
    let seen = Baselines::of(&document, &plenty()).look(&document, 0, &plenty());
    assert_eq!(seen.places, []);
    assert!(seen.undrawn);
}

/// The signed bytes themselves were altered: both versions would be cut from them and agree.
#[test]
fn a_signature_that_does_not_fit_its_bytes_is_no_version_to_compare_with() {
    for (name, signatures) in [("40", 2), ("60", 1)] {
        let document = open(&sample(name));
        let baselines = Baselines::of(&document, &plenty());
        assert!(baselines.versions().is_empty(), "{name}");
        assert_eq!(baselines.left_out().len(), signatures, "{name}");
        assert!(
            baselines
                .left_out()
                .iter()
                .all(|(_, why)| matches!(why, NoBaseline::TheBytesDoNotFit(_))),
            "{name}"
        );
    }
}

/// What looks like a signature and is none gives nothing to compare with, and a signature nothing
/// was changed after gives nothing to look at, whoever made it.
#[test]
fn only_what_was_signed_is_a_version_and_an_untouched_one_ends_the_work() {
    let kinds = [
        (
            &["00", "50", "51", "52", "54", "57", "58", "59", "61", "63"][..],
            0,
        ),
        (&["43", "53", "55", "56", "62"][..], 1),
    ];
    for (names, versions) in kinds {
        for name in names {
            let document = open(&sample(name));
            let baselines = Baselines::of(&document, &plenty());
            assert_eq!(baselines.versions().len(), versions, "{name}");
            assert!(baselines.left_out().is_empty(), "{name}");
            assert!(baselines.pages_to_look_at().is_empty(), "{name}");
            for version in baselines.versions() {
                assert!(version.comparison().changed_objects().is_empty(), "{name}");
                assert!(version.plan().elsewhere().is_empty(), "{name}");
            }
        }
    }
}

/// All that is found, as a process of its own hands it over: the survey, and then every page to look at.
fn report(document: &Document) -> Report {
    let baselines = Baselines::of(document, &plenty());
    let survey = Survey::of(&baselines);
    let pages = survey.to_look_at.clone();
    let mut report = Report::default();
    report.surveyed(survey);
    for page in pages {
        assert!(report.is_coming() && report.at_least() && !report.is_unchanged());
        report.seen(page, baselines.look(document, page, &plenty()));
    }
    assert!(!report.is_coming());
    report
}

fn in_a_word(what: &What) -> &'static str {
    match what {
        What::Place { kind, .. } => match kind {
            Kind::Text => "text",
            Kind::Picture => "picture",
            Kind::Drawing => "drawing",
            Kind::Comment => "comment",
            Kind::Field(Some(_)) => "field",
            Kind::Field(None) => "field without a value",
            Kind::Signature => "signature",
            Kind::Unknown => "unknown",
        },
        What::FieldUnlikeItsBox { .. } => "field unlike its box",
        What::PageAdded(_) => "page added",
        What::PageTakenOut(_) => "page taken out",
        What::PagesReordered => "pages reordered",
        What::PageReshaped(_) => "page reshaped",
        What::PageWrittenAnew(_) => "page written anew",
        What::PictureStoredAgain { .. } => "picture stored again",
        What::Elsewhere(Elsewhere::Script(_)) => "script",
        What::Elsewhere(Elsewhere::Attachment { .. }) => "attachment",
        What::Elsewhere(Elsewhere::Property { .. }) => "property",
        What::Elsewhere(Elsewhere::Layers) => "layers",
        What::Elsewhere(Elsewhere::SignatureTakenOut { .. }) => "signature taken out",
        What::Elsewhere(Elsewhere::Unnamed { .. }) => "unnamed",
        What::Elsewhere(_) => "another",
    }
}

/// How loud each change is follows from what is drawn and said (ADR 11105): a further signature says
/// nothing by itself, a comment beside the text is told, and whatever changes what a person reads, hides
/// or lies over something is a warning.
#[test]
fn each_change_has_the_grade_its_look_gives_it() {
    use Grade::{Loud, Quiet, Told};
    let signed = (Quiet, "signature");
    let cases: [(&str, &[(Grade, &str)]); 19] = [
        ("20", &[signed]),
        ("21", &[(Loud, "text"), signed]),
        ("22", &[(Loud, "text"), signed]),
        ("23", &[(Told, "page written anew"), signed]),
        ("25", &[signed, (Loud, "script")]),
        ("26", &[signed, (Told, "attachment")]),
        ("29", &[(Loud, "field unlike its box"), signed]),
        ("30", &[signed, (Loud, "page added")]),
        ("31", &[(Loud, "page taken out")]),
        ("35", &[(Loud, "signature")]),
        ("36", &[(Loud, "picture")]),
        ("37", &[(Told, "picture stored again")]),
        ("38", &[signed, (Told, "property")]),
        ("39", &[(Loud, "text"), signed]),
        ("44", &[(Quiet, "field")]),
        ("box-over-a-rule", &[(Told, "comment")]),
        ("box-over-a-scan", &[(Loud, "signature")]),
        (
            "signature-taken-out",
            &[(Loud, "text"), signed, (Loud, "signature taken out")],
        ),
        ("an-entry-of-no-meaning", &[signed, (Loud, "unnamed")]),
    ];
    for (name, expected) in cases {
        let changes = report(&open(&sample(name))).changes();
        let found: Vec<_> = changes
            .iter()
            .map(|change| (change.grade, in_a_word(&change.what)))
            .collect();
        assert_eq!(found, expected, "{name}");
    }
    // Between the two signatures: Anna's version differs, and Jonas signed what is there.
    let between = report(&open(&sample("22"))).changes();
    assert_eq!(
        (&between[0].differs_from[..], between[0].before),
        (&[0][..], Some(1))
    );
    let after = report(&open(&sample("21"))).changes();
    assert_eq!(
        (&after[0].differs_from[..], after[0].before),
        (&[0, 1][..], None)
    );
}

/// Only where every version was compared to the end, and nothing but signing and filling in by leave
/// is found, may it be said that what is there is what was signed.
#[test]
fn unchanged_is_said_only_of_what_was_compared_to_the_end() {
    for (name, unchanged) in [
        ("20", true),
        ("44", true),
        ("62", true),
        ("23", false),
        ("38", false),
        ("40", false),
        ("a-picture-nobody-can-read", false),
        ("00", false),
    ] {
        let report = report(&open(&sample(name)));
        assert_eq!(report.is_unchanged(), unchanged, "{name}");
    }
    let altered = report(&open(&sample("40")));
    assert_eq!(altered.cannot_say(), CannotSay::TheDocument);
    let unreadable = report(&open(&sample("a-picture-nobody-can-read")));
    assert_eq!(unreadable.cannot_say(), CannotSay::Pages(vec![0]));
    assert!(unreadable.at_least());

    let mut never_began = Report::default();
    assert!(never_began.is_coming());
    never_began.ended();
    assert_eq!(never_began.cannot_say(), CannotSay::TheDocument);
    assert!(!never_began.is_coming() && never_began.at_least() && !never_began.is_unchanged());

    let document = open(&sample("21"));
    let mut cut_short = Report::default();
    cut_short.surveyed(Survey::of(&Baselines::of(&document, &plenty())));
    cut_short.ended();
    assert_eq!(cut_short.cannot_say(), CannotSay::Pages(vec![0]));
}

/// A page of many equal marks that all moved is drawn, and its places are where they stand (ADR 11438).
#[test]
fn a_dense_page_that_moved_as_a_whole_gives_its_places() {
    let document = open(&sample("every-square-moved"));
    let seen = Baselines::of(&document, &plenty()).look(&document, 0, &plenty());
    assert!(!seen.undrawn);
    // One for each row of squares, two points apart.
    assert_eq!(seen.places.len(), 120);
    let marked = seen.places.iter().map(|found| found.place.area);
    let marked = marked.reduce(Rect::union).unwrap();
    // From the first square's left edge to the last one's right, and from their foot to their top.
    let all = Rect {
        min: Point::new(50.0, 100.0),
        max: Point::new(529.0, 578.0),
    };
    assert!(marked.grown(SPARE).contains(all) && all.grown(SPARE).contains(marked));
    assert!(seen.places.iter().all(|found| found.place.by.dots));
}

/// A budget that is spent never leaves the answer that nothing changed.
#[test]
fn a_spent_budget_says_that_not_all_was_compared() {
    let document = open(&sample("21"));
    let none = Budget::new(0, None);
    let baselines = Baselines::of(&document, &none);
    for version in baselines.versions() {
        assert!(!version.plan().complete());
        assert_eq!(
            version.plan().to_look_at().len(),
            1,
            "any page may be the one"
        );
    }
    let seen = Baselines::of(&document, &plenty()).look(&document, 0, &none);
    assert!(seen.undrawn);
}

/// Two files that are no versions of one another are compared by the same function, which knows
/// nothing of signatures.
#[test]
fn any_two_pages_can_be_held_against_each_other() {
    let (one, other) = (open(&sample("00")), open(&sample("24")));
    let page = |document: &Document| Pages::new(document).get(0).unwrap();
    let found = look((&one, &page(&one)), (&other, &page(&other)), &plenty());
    let own: Vec<_> = found
        .places
        .iter()
        .filter(|place| place.on == On::ThePage)
        .collect();
    let [place] = own[..] else {
        panic!("the page set anew differs in one word: {own:#?}")
    };
    assert_eq!(
        (place.was.join(" "), place.is.join(" ")),
        ("30".into(), "90".into())
    );
    assert_eq!(found.places.len(), 3, "and in the two signatures' boxes");
}

/// Every document is as small as its subject allows, and is made the same each time.
#[test]
fn the_documents_are_made_the_same_each_time() {
    for (one, again) in looking_signed().into_iter().zip(looking_signed()) {
        assert_ne!(one.how, "");
        assert!(one.bytes == again.bytes, "{}", one.name);
    }
}

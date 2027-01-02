//! **One list of commands through both sides of the seat**: what a window hears, is answered and draws is
//! the same whether the document is read in its own process or by the confined worker (ADR 11570).
//!
//! Neither side is the other's expectation in the sense of principle 5: what a page looks like is held to
//! the standard elsewhere, and this holds two ways of reaching one viewer to each other.
//!
//! # The sample
//!
//! Chosen for what each document has a window ask or draw, and small, but for one:
//!
//! | document | what it covers |
//! |---|---|
//! | `three_pages` | turns, a field, words found on three pages |
//! | `invoice.pdf` | a page of this project's own, read in every checkout |
//! | `tracemonkey` | many pages, columns of text, embedded fonts, figures |
//! | `annotation-text-widget`, `-button-widget`, `-choice-widget` | fields typed into, pressed and chosen from |
//! | `annotation-link-text-popup` | a link, a note and its window |
//! | `annotation-highlight-without-appearance` | a mark whose look is made here |
//! | `blendmode`, `jpx_smaskindata`, `jbig2_symbol_offset` | groups, and the two decoders of pictures |
//! | `rotation` | pages turned in the file |
//! | `nested_outline`, `structure_simple`, `attachment` | what the panels and a screen reader ask |
//! | `issue7665` | a document that is encrypted and opens |
//! | `encrypted-attachment` | one that does not open without a password: a window with nothing in it |
//! | `empty` | a page with nothing on it |
//!
//! # What may differ, and why
//!
//! - **When something is heard.** One side answers before `handle` returns and the other after. The test
//!   waits for each command before the next, which is what makes "after the same command" mean something;
//!   what is sent without waiting is `behind_a_pipe`'s.
//! - **[`Event::NeedsRender`], and how often a [`Event::Damage`] is said.** A small page crosses as pixels
//!   and is asked of nobody, and a page that is asked for damages the window once when the worker has read
//!   it and once when it is drawn. So of these two the test holds what they are for: whenever one side's
//!   picture changed, both windows were told to draw, and the pictures are the same.
//! - **When the title of the section a page is in is first said.** It is read out of the outline after page
//!   one, by a thread of the window's on one side and of the worker's on the other, and the worker says it
//!   beside the next command after that. The test goes on once both have said it.
//! - **The streams of [`Query::Attachments`]**, which stay in the worker until a person takes a file out.
//!   What a list shows of each file is held to be the same.
//! - **The pictures of a page that [`viewer_core::ReadPlace`] is drawn for** are held by their pixels, as
//!   the frame is.
//!
//! **No font of the machine is used on either side**, because the worker can reach none and this seat
//! lends it none unless it is told to: a document that names a font it does not embed would differ by that font.

#![cfg(target_os = "linux")]
#![expect(
    clippy::expect_used,
    clippy::panic,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly"
)]

use std::path::Path;

use pdf_model::restriction::Operation;
use viewer_core::{
    Archiving, Command, Edit, Event, Find, Holding, Matching, PageTarget, PageWork, PlaceInTheFile,
    Printing, Query, Sheet, StepPlace, ViewTurn, WhichPages,
};

mod support;
#[path = "../../viewer-confined/tests/support/three_pages.rs"]
#[expect(dead_code, reason = "none of its long documents is used here")]
mod three_pages;

#[path = "support/recorded.rs"]
mod recorded;

use recorded::{PLACES, on_the_fields, pixels, recorded};
use support::Window;

/// The documents of pdf.js's test suite, by name.
const CORPUS: [&str; 16] = [
    "tracemonkey",
    "annotation-text-widget",
    "annotation-button-widget",
    "annotation-choice-widget",
    "annotation-link-text-popup",
    "annotation-highlight-without-appearance",
    "blendmode",
    "jpx_smaskindata",
    "jbig2_symbol_offset",
    "rotation",
    "nested_outline",
    "structure_simple",
    "attachment",
    "issue7665",
    ASKS_FOR_A_PASSWORD,
    "empty",
];

/// The one of them that is refused.
const ASKS_FOR_A_PASSWORD: &str = "encrypted-attachment";

/// What a window asks after every command.
fn after_each() -> Vec<Query<'static>> {
    let mut questions = vec![
        Query::PageCount,
        Query::CurrentPage,
        Query::View,
        Query::PageGeometry(0),
        Query::Fields,
        Query::Dirty,
        Query::SaveReadsTypingLanguage,
        Query::TimerDue,
        Query::Focus,
        Query::Highlight,
        Query::Popups,
        Query::Selection,
        Query::LogicalSelection,
        Query::Reports,
        Query::Readback,
    ];
    for at in PLACES {
        questions.extend([
            Query::LinkAt(at),
            Query::TextAt(at),
            Query::FieldAt(at),
            Query::FreeTextAt { at },
            Query::Annotation(Holding::At(at)),
        ]);
    }
    questions
}

/// What it asks where a panel is opened or a program reads the screen.
fn once() -> Vec<Query<'static>> {
    vec![
        Query::Outline,
        Query::Layers,
        Query::ExternalFiles,
        Query::Collection,
        Query::Articles,
        Query::PageLabel(0),
        Query::PageLabel(1),
        Query::Thumbnail(0),
        Query::Thumbnail(1),
        Query::AttachmentPreview("a file"),
        Query::PrintSize(0),
        Query::Measure(&[[100.0, 100.0], [200.0, 200.0]]),
        Query::Properties,
        Query::TitleOnThePage,
        Query::HiddenAnnotations,
        Query::Opening,
        Query::Preferences,
        Query::Find("the"),
        Query::AccessibilityTree,
        Query::Text,
        Query::TrustedListReferences,
        Query::Signatures,
        Query::RevocationLocations,
    ]
}

/// Both windows over one document.
struct Pair {
    of: String,
    here: Window,
    across: Window,
    /// How many pictures and answers were held to each other.
    held: (usize, usize),
}

impl Pair {
    /// Gives both what `command` makes, and holds what came of it.
    fn did(&mut self, command: impl Fn() -> Command) {
        let what = format!("{:?}", command());
        let before = pixels(&self.here);
        for window in [&mut self.here, &mut self.across] {
            window.events.clear();
            window.did(command());
        }
        self.holds(&what, &after_each());
        if pixels(&self.here) != before {
            for window in [&self.here, &self.across] {
                assert!(
                    window
                        .events
                        .iter()
                        .any(|event| matches!(event, Event::Damage(_))),
                    "{}: after {what} the picture changed and a window was not told",
                    self.of
                );
            }
        }
    }

    /// Reads the outline here, and where that names the section the page is in, waits until the worker has
    /// said the same: beside commands that change nothing, since it says nothing by itself.
    fn says_the_section(&mut self) {
        for window in [&mut self.here, &mut self.across] {
            window.events.clear();
        }
        self.here.prepare();
        let named = said(&self.here);
        while !named.is_empty() && said(&self.across).is_empty() {
            self.across.did(Command::Scroll { dx: 0.0, dy: 0.0 });
        }
    }

    /// The events, the answers to `questions` and the pictures of both.
    fn holds(&mut self, after: &str, questions: &[Query<'_>]) {
        let of = &self.of;
        assert_eq!(
            said(&self.here),
            said(&self.across),
            "{of}: the events after {after}"
        );
        for query in questions {
            self.across.hear_of(*query);
            let here = format!("{:?}", self.here.seat.ask(*query).expect("known here"));
            let across = format!("{:?}", self.across.seat.ask(*query).expect("heard"));
            assert!(
                here == across,
                "{of}: {query:?} after {after}\n here   {}\n across {}",
                around_the_difference(&here, &across),
                around_the_difference(&across, &here)
            );
            self.held.1 = self.held.1.saturating_add(1);
        }
        let _asked = self.across.seat.undo_and_redo(support::DOCUMENT);
        self.across
            .hear_until(|window| !window.seat.waits() && !window.seat.owes_an_answer());
        assert_eq!(
            self.here.seat.undo_and_redo(support::DOCUMENT),
            self.across.seat.undo_and_redo(support::DOCUMENT),
            "{of}: what is taken back after {after}"
        );
        assert_eq!(
            self.here.seat.pages_in_sight(),
            self.across.seat.pages_in_sight(),
            "{of}: the pages in sight after {after}"
        );
        assert!(
            pixels(&self.here) == pixels(&self.across),
            "{of}: the picture after {after}: {:?} here, {:?} across",
            places(&self.here),
            places(&self.across)
        );
        self.held.0 = self.held.0.saturating_add(1);
    }
}

/// Everything a window is told by a method and draws from, or decides a word of its own by: one line for
/// each, as it prints.
fn told(window: &mut Window) -> Vec<String> {
    let document = support::DOCUMENT;
    let seat = &mut window.seat;
    let marks = seat.signature_marks();
    let drawn = (seat.marks(document), marks);
    let seat = &*seat;
    let boxes = match seat.query(Query::Annotation(Holding::At(PLACES[2]))) {
        viewer_core::Answer::Annotation { annotation, .. } => vec![annotation],
        _ => Vec::new(),
    };
    let places = [PlaceInTheFile::Page(0), PlaceInTheFile::Page(1)]
        .into_iter()
        .chain(boxes.iter().copied().map(PlaceInTheFile::Box))
        .map(|place| seat.shown_at(place));
    let mut lines = vec![
        format!(
            "past {:?}",
            (seat.past(document), seat.past_count(document))
        ),
        format!("drawn {drawn:?}"),
        format!("places {:?}", places.collect::<Vec<_>>()),
        format!("facts {:?}", seat.facts(document)),
        format!("report {:?}", seat.report(document)),
        format!("signed {:?}", seat.signed()),
        format!(
            "certificates {:?}",
            (seat.revocation_wanted(document), seat.own_certificate())
        ),
        format!(
            "yes or no {:?}",
            [
                seat.report_is_made(document),
                seat.may_have_something_to_say(document),
                seat.front_may_have_something_to_say(),
                seat.holds_a_signature(document),
                seat.was_signed(document),
                seat.went_on_over_a_certification(document),
                seat.file_to_compare(document).is_some(),
                seat.refuses(Operation::Modify, None),
            ]
        ),
        format!(
            "counts {:?}",
            (
                seat.words_count(document),
                seat.pages_put_in(document),
                seat.states_of(document),
                seat.undrawn(),
            )
        ),
        format!("selected {:?}", seat.selected_words(document)),
        format!("file {:?}", seat.identifier_of(document)),
        format!("states {:?}", seat.earlier_states(document)),
        format!("not imported {:?}", seat.reference_refusals()),
    ];
    for at in PLACES {
        let link = seat.link(Holding::At(at));
        let signature = seat.signature(Holding::At(at));
        lines.push(format!("at {at:?} {link:?} {signature:?}"));
        if let Some(link) = link {
            lines.push(format!("leads to {:?}", seat.address_of(link)));
        }
    }
    for object in boxes {
        lines.push(format!("says {:?}", seat.note_says(object)));
    }
    if let Ok(viewer_core::Answer::Attachments(files)) = seat.ask(Query::Attachments) {
        for file in files {
            lines.push(format!(
                "a file {:?}",
                (
                    (&file.name, &file.file_name, &file.description),
                    (&file.media_type, file.size, &file.created, &file.modified),
                    (&file.checksum, &file.relationship),
                    pdf_model::attachment::compressed_size(&file.stream),
                )
            ));
        }
    }
    lines
}

/// [`told`] on both sides.
fn tells_the_same(pair: &mut Pair, after: &str) {
    let here = told(&mut pair.here);
    // Once asked it is on its way, and what is asked of an answer is asked when that is there.
    let mut across = told(&mut pair.across);
    while pair.across.seat.owes_an_answer() {
        pair.across
            .hear_until(|window| !window.seat.owes_an_answer());
        across = told(&mut pair.across);
    }
    for (here, across) in here.iter().zip(&across) {
        assert!(
            here == across,
            "{}: after {after}\n here   {}\n across {}",
            pair.of,
            around_the_difference(here, across),
            around_the_difference(across, here)
        );
    }
    assert_eq!(here.len(), across.len(), "{}", pair.of);
    pair.held.1 = pair.held.1.saturating_add(here.len());
}

/// What is read for a list beside the page on a thread of the window's: the words and the comments of
/// each page, the places of a word, and the small pictures.
fn reads_the_same(pair: &mut Pair) {
    let of = pair.of.clone();
    let matching = Matching {
        whole_words: true,
        same_capitals: false,
    };
    let readers = [&pair.here, &pair.across].map(|window| {
        (
            window.seat.words().expect("a document is open"),
            window.seat.comments().expect("a document is open"),
        )
    });
    let [(words, comments), (words_across, comments_across)] = &readers;
    assert_eq!(words.page_count(), words_across.page_count(), "{of}");
    for page in 0..words.page_count().min(3).saturating_add(1) {
        let parts = |reader: &viewer_core::WordsReader| reader.read(page).map(|read| read.parts());
        assert_eq!(
            parts(words),
            parts(words_across),
            "{of}: the words of {page}"
        );
        // Asked once more it is named and not sent, and is the same.
        assert_eq!(
            parts(words),
            parts(words_across),
            "{of}: the words of {page}"
        );
        assert_eq!(
            words.places(page, "the", matching),
            words_across.places(page, "the", matching),
            "{of}: the places on {page}"
        );
        let said = |reader: &viewer_core::CommentsReader| {
            reader
                .read(page)
                .map(|read| (read.page, read.comments, read.more))
        };
        assert_eq!(said(comments), said(comments_across), "{of}: {page}");
    }
    let pictures = |window: &mut Window| -> Vec<Option<Vec<u8>>> {
        let document = support::DOCUMENT;
        let mut readers: Vec<viewer_core::StepPlaceReader> =
            window.seat.first_page_of(document).into_iter().collect();
        for entry in window.seat.past(document).iter().take(2) {
            if let StepPlace::At(reader) = window.seat.step_place(document, entry.at) {
                readers.push(*reader);
            }
        }
        let target = pdf_render::TargetSpec {
            width: 60,
            height: 80,
            transform: pdf_render::Transform::new(0.1, 0.0, 0.0, -0.1, 0.0, 80.0),
        };
        readers
            .iter()
            .filter_map(viewer_core::StepPlaceReader::read)
            .map(|read| support::drawn_on(&read.list, Some(target)))
            .collect()
    };
    let (here, across) = (pictures(&mut pair.here), pictures(&mut pair.across));
    assert!(here == across, "{of}: {} small pictures", here.len());
}

/// Words looked for in the capitals they are typed in are found in the same places.
fn finds_the_same(pair: &mut Pair) {
    let matching = Matching {
        whole_words: false,
        same_capitals: true,
    };
    for window in [&mut pair.here, &mut pair.across] {
        window.seat.match_as(matching);
        window.settle();
    }
    for needle in ["The", "the"] {
        pair.holds("how words are matched", &[Query::Find(needle)]);
    }
    for window in [&mut pair.here, &mut pair.across] {
        window.seat.match_as(Matching::default());
        window.settle();
    }
    // A row of the list of finds, pressed.
    pair.did(|| {
        Command::Find(Find::Show {
            page: 0,
            range: (0, 1),
        })
    });
}

/// What is asked before something is begun: whether the document lets it be done, and which pages have
/// something marked for removal.
fn permits_the_same(pair: &mut Pair) {
    for operation in Operation::ALL {
        pair.across
            .hear_until(|window| window.seat.allowed(operation).is_ok());
        assert_eq!(
            pair.here.seat.allowed(operation),
            pair.across.seat.allowed(operation),
            "{}: {operation:?}",
            pair.of
        );
    }
    let marked = |window: &Window| window.seat.marked_pages(support::DOCUMENT);
    pair.across.hear_until(|window| marked(window).is_ok());
    assert_eq!(marked(&pair.here), marked(&pair.across), "{}", pair.of);
}

/// Prints the first two pages on both sides: what each would leave out, and everything a sheet is drawn
/// from.
fn prints_the_same(pair: &mut Pair) {
    let sheet = Sheet {
        media: Some([0.0, 0.0, 595.0, 842.0]),
        scale: 1.0,
        page_scale: 1.0,
    };
    pair.did(|| Command::Print(Printing::Start(sheet)));
    for page in 0..pair
        .here
        .seat
        .page_of(support::DOCUMENT)
        .map_or(0, |(_, of)| of.min(2))
    {
        let left_out = pair.here.seat.print_losses(page).expect("known here");
        pair.across
            .hear_until(|window| window.seat.print_losses(page).is_ok());
        assert_eq!(
            pair.across.seat.print_losses(page),
            Ok(left_out),
            "{}: page {page} on paper",
            pair.of
        );
        // The person looks about meanwhile, and the page is not read again for it.
        pair.across.did(Command::Scroll { dx: 0.0, dy: 0.0 });
        assert!(
            pair.across.seat.knows(Query::PrintPage(page)),
            "{}",
            pair.of
        );
        let sheets = [&pair.here, &pair.across].map(|window| {
            let answer = window.seat.ask(Query::PrintPage(page));
            let Ok(viewer_core::Answer::PrintPage(sheet)) = answer else {
                panic!("{}: page {page} is printed", pair.of);
            };
            // Its programs are watched where they are read, which is the one thing that does not cross.
            let of_the_sheet = (
                (sheet.page, sheet.target, &sheet.reports, &sheet.fields),
                (
                    &sheet.annotations_lost,
                    sheet.unmarked_glyphs,
                    sheet.colours_in_srgb,
                ),
                (sheet.glyphs.len(), sheet.images.len(), sheet.colours.len()),
                (sheet.tiled_fills.len(), sheet.press.is_some()),
            );
            (
                format!("{of_the_sheet:?}"),
                support::drawn_on(&sheet.list, sheet.target),
            )
        });
        let [here, across] = sheets;
        assert_eq!(here.0, across.0, "{}: page {page} on paper", pair.of);
        assert!(
            here.1 == across.1,
            "{}: page {page} drawn for paper",
            pair.of
        );
    }
    pair.did(|| Command::Print(Printing::Finish));
}

/// Each grants a conversion with the file it opened, which the worker's grant crosses without.
fn hands_over_the_same(pair: &mut Pair, file: &[u8]) {
    for window in [&mut pair.here, &mut pair.across] {
        window.events.clear();
        window.did(Command::Archive(Archiving {
            target: pdf_archive::Target::parse("2b").expect("a target"),
            profile: "at-least-a-scan".to_owned(),
        }));
        let granted: Vec<_> = window
            .events
            .iter()
            .filter_map(|event| match event {
                Event::Archiving { bytes, .. } => Some(bytes.whole().expect("it fits")),
                _ => None,
            })
            .collect();
        assert_eq!(granted, [file], "{}: the file to convert", pair.of);
    }
}

/// `text` from a little before the first place where it is not `other`.
fn around_the_difference(text: &str, other: &str) -> String {
    let same = text
        .chars()
        .zip(other.chars())
        .take_while(|(one, two)| one == two)
        .count();
    text.chars()
        .skip(same.saturating_sub(80))
        .take(400)
        .collect()
}

/// What was heard but for the drawing, in order.
fn said(window: &Window) -> Vec<String> {
    window
        .events
        .iter()
        .filter(|event| !matches!(event, Event::Damage(_)))
        .map(|event| format!("{event:?}"))
        .collect()
}

/// [`Picture`] without the pixels.
type Places = Vec<(usize, (f32, f32), (u32, u32))>;

/// [`pixels`] without the pixels.
fn places(window: &Window) -> Places {
    pixels(window)
        .into_iter()
        .map(|(page, origin, size, _)| (page, origin, size))
        .collect()
}

/// Runs the list over `bytes` on both sides.
fn both_sides_agree(of: &str, bytes: &[u8]) {
    pdf_font::substitute::no_machine_fonts();
    let mut pair = Pair {
        of: of.to_owned(),
        here: Window::here(),
        across: Window::confined(),
        held: (0, 0),
    };
    for window in [&mut pair.here, &mut pair.across] {
        window.settle();
        window.open(bytes.to_vec());
        window.settle();
    }
    pair.holds("the opening", &after_each());
    pair.says_the_section();
    pair.holds("the opening", &once());
    tells_the_same(&mut pair, "the opening");
    let opened = pair.here.seat.in_front().is_some();
    assert_eq!(pair.across.seat.in_front().is_some(), opened, "{of}");
    assert_eq!(opened, of != ASKS_FOR_A_PASSWORD, "{of}");
    for command in on_the_fields(&pair.here) {
        pair.did(command);
    }
    for step in 0..recorded().len() {
        pair.did(|| recorded().into_iter().nth(step).expect("one of them"));
    }
    pair.holds("the last command", &once());
    tells_the_same(&mut pair, "the last command");
    permits_the_same(&mut pair);
    finds_the_same(&mut pair);
    if opened {
        prints_the_same(&mut pair);
        hands_over_the_same(&mut pair, bytes);
        reads_the_same(&mut pair);
    }
    println!(
        "{of}: {} pictures and {} answers are the same; {} pages crossed as marks",
        pair.held.0,
        pair.held.1,
        pair.across.drawn.len()
    );
}

#[test]
fn a_document_of_three_pages_is_the_same_on_both_sides() {
    both_sides_agree("three_pages", &three_pages::three_pages(false));
}

#[test]
fn an_invoice_is_the_same_on_both_sides() {
    let place =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../doc/teaching/fixtures/invoice.pdf");
    both_sides_agree("invoice.pdf", &std::fs::read(place).expect("committed"));
}

/// A document with a signature that holds and one that only looks like it.
#[test]
fn a_signed_document_is_the_same_on_both_sides() {
    let place = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../crates/viewer-core/tests/fixtures/signature_marks/one-signed-one-drawn.pdf");
    both_sides_agree(
        "one-signed-one-drawn",
        &std::fs::read(place).expect("committed"),
    );
}

/// What is done to the pages, one thing after the other, with what takes it back and does it again.
fn on_the_pages() -> Vec<Command> {
    let pages = |which: &[usize], work| {
        Command::Edit(Edit::Pages {
            which: WhichPages::These(which.to_vec()),
            work,
        })
    };
    vec![
        pages(&[0], PageWork::Duplicate),
        pages(&[0], PageWork::Down),
        Command::GoTo(PageTarget::Last),
        pages(&[1], PageWork::Turn(ViewTurn::Quarter)),
        Command::Edit(Edit::Pages {
            which: WhichPages::InFront,
            work: PageWork::Up,
        }),
        Command::Undo,
        Command::Redo,
        pages(&[0], PageWork::Delete),
        pages(&[1], PageWork::Before(0)),
        Command::Undo,
        Command::GoTo(PageTarget::First),
    ]
}

/// The file a save makes, which is a whole one: the document came as bytes.
fn saved(window: &mut Window) -> Vec<u8> {
    window.events.clear();
    window.did(Command::Save);
    let file = window.events.iter().find_map(|event| match event {
        Event::Saved { bytes, .. } => Some(bytes.clone()),
        _ => None,
    });
    file.expect("the edits are written")
}

/// The pages put in another order, turned, doubled and taken out are the same on both sides, with what the
/// panels list of them and the file that is made; and that file opens with its pages so.
fn the_pages_move_the_same(of: &str, bytes: &[u8]) {
    pdf_font::substitute::no_machine_fonts();
    let mut pair = Pair {
        of: of.to_owned(),
        here: Window::here(),
        across: Window::confined(),
        held: (0, 0),
    };
    for window in [&mut pair.here, &mut pair.across] {
        window.open(bytes.to_vec());
        window.settle();
    }
    pair.holds("the opening", &after_each());
    pair.says_the_section();
    for step in 0..on_the_pages().len() {
        let command = || on_the_pages().into_iter().nth(step).expect("one of them");
        pair.did(command);
        let after = format!("{:?}", command());
        pair.holds(&after, &once());
        tells_the_same(&mut pair, &after);
    }
    finds_the_same(&mut pair);
    prints_the_same(&mut pair);
    reads_the_same(&mut pair);
    let files = [saved(&mut pair.here), saved(&mut pair.across)];
    let stands = pair.here.seat.pages_put_in(support::DOCUMENT);
    assert_ne!(stands, Some(0), "{of}: the pages are not as they came");
    for window in [&pair.here, &pair.across] {
        assert_eq!(
            window.seat.pages_as_saved(support::DOCUMENT),
            stands,
            "{of}"
        );
    }
    let [here, across] = files.map(|file| {
        let mut window = Window::here();
        window.open(file);
        window.settle();
        let pages = window.seat.page_of(support::DOCUMENT);
        (pages, pixels(&window))
    });
    assert!(
        here == across,
        "{of}: the files differ: {:?}, {:?}",
        here.0,
        across.0
    );
    assert_eq!(
        here.0,
        pair.here.seat.page_of(support::DOCUMENT),
        "{of}: the file has the pages that were on the screen"
    );
}

#[test]
fn pages_that_are_moved_are_the_same_on_both_sides() {
    the_pages_move_the_same("three_pages", &three_pages::three_pages(false));
    let place = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../crates/viewer-core/tests/fixtures/signature_marks/one-signed-one-drawn.pdf");
    the_pages_move_the_same(
        "one-signed-one-drawn",
        &std::fs::read(place).expect("committed"),
    );
}

/// The rest of the sample, where the checkout has it.
#[test]
fn the_sample_is_the_same_on_both_sides() {
    let place = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../doc/pdf.js/test/pdfs");
    if !place.join("tracemonkey.pdf").exists() {
        println!("skipped: pdf.js's test documents are not in this checkout");
        return;
    }
    for name in CORPUS {
        let bytes = std::fs::read(place.join(format!("{name}.pdf"))).expect(name);
        both_sides_agree(name, &bytes);
    }
}

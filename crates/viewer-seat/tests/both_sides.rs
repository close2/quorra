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
//! - **[`Query::Attachments`]**, which the confined side answers with "not yet", as `behind_a_pipe` says.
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
use viewer_core::{Command, Event, Holding, Printing, Query, Sheet};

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
        self.across.hear_until(|window| {
            let _asked = window.seat.undo_and_redo(support::DOCUMENT);
            !window.seat.waits()
        });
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
    permits_the_same(&mut pair);
    if opened {
        prints_the_same(&mut pair);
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

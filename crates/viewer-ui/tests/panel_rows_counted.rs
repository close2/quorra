//! What the side panel holds while it draws, scrolls and is pointed at follows the window's
//! height and not the document's length (review 3303's P15, ADR 10295).
//!
//! A binary of its own, because it counts what is held live through the test-support allocator,
//! which counts for the whole process; it holds one test for the same reason.

#![expect(
    clippy::expect_used,
    reason = "test code: an explanatory panic is the intended failure"
)]

#[path = "../../../tools/conformance/test-support/counting_allocator.rs"]
mod counting_allocator;

use pdf_model::metadata::Information;
use pdf_model::outline::{Item, Outline};
use pdf_syntax::ObjectId;
use viewer_ui::chrome::{Chrome, Content, Hit, Sidebar, Tab};

/// A window tall enough for a dozen pictures and a few dozen lines.
const HEIGHT: u32 = 1200;

/// An outline of `count` items at its top level.
fn outline(count: usize) -> Outline {
    let items = (0..count)
        .map(|at| Item {
            id: ObjectId::new(u32::try_from(at).expect("small"), 0),
            title: format!("Section {at}"),
            title_languages: Vec::new(),
            destination: None,
            open: true,
            italic: false,
            bold: false,
            colour: [0.0, 0.0, 0.0],
            children: Vec::new(),
        })
        .collect();
    Outline {
        items,
        stated_count: None,
        ..Outline::default()
    }
}

/// The most bytes `work` holds live at once.
fn peak_of<T>(work: impl FnOnce() -> T) -> (T, usize) {
    counting_allocator::count_from_here(usize::MAX);
    let answer = work();
    (answer, counting_allocator::peak().unwrap_or(usize::MAX))
}

/// Draws, scrolls half way, draws, points and clicks, on `tab` of a document of `length`, and
/// answers the most each held and what the click did.
fn gestures(chrome: &Chrome, tab: Tab, length: usize) -> ([usize; 5], Option<Hit>) {
    let information = Information::default();
    let outline = outline(length);
    let content = Content {
        choice: None,
        outline: &outline,
        layers: &[],
        attachments: &[],
        external_files: &[],
        articles: &[],
        collection: None,
        information: &information,
        metadata: None,
        page_count: length,
        pages: None,
        changes: &[],
        steps: None,
    };
    let mut panel = Sidebar::default();
    panel.show(tab);
    // Once before the count, for what the chrome's own text keeps.
    drop(panel.draw(chrome, content, HEIGHT, 1.0));
    let (_, top) = peak_of(|| panel.draw(chrome, content, HEIGHT, 1.0));
    let ((), scrolled) = peak_of(|| panel.scroll(5000.0, content, HEIGHT, 1.0));
    drop(panel.draw(chrome, content, HEIGHT, 1.0));
    let (_, middle) = peak_of(|| panel.draw(chrome, content, HEIGHT, 1.0));
    let (moved, pointed) = peak_of(|| panel.hover((90.0, 400.0), content, 1.0));
    assert!(moved, "the pointer is over a row");
    let (hit, clicked) = peak_of(|| panel.click((90.0, 400.0), content, 1.0));
    ([top, scrolled, middle, pointed, clicked], hit)
}

/// Ten thousand pages and twenty thousand hold the same, whichever gesture, and the row clicked
/// is the same row; so with as many items in an outline.
#[test]
fn a_panel_holds_the_rows_on_the_screen() {
    let chrome = Chrome::new().expect("the compiled-in faces parse");
    for tab in [Tab::Pages, Tab::Contents] {
        let (short, hit) = gestures(&chrome, tab, 10_000);
        let (long, same) = gestures(&chrome, tab, 20_000);
        println!("{tab:?}: draw, scroll, draw, point, click: {short:?} and {long:?} bytes");
        assert!(hit.is_some() && hit == same, "{hit:?} and {same:?}");
        for (ten, twenty) in short.into_iter().zip(long) {
            assert!(
                twenty <= ten + 4096,
                "{tab:?}: {ten} bytes at 10 000 and {twenty} at 20 000"
            );
        }
    }
}

//! A word found is a word shown: ISO 32000-2 Annex O's `search` is for "selecting the first matching
//! word in the document", and a selection off the screen is one nobody sees, so the page is
//! scrolled to it. The standard does not say how far; the choice is ADR 9770's.

#![expect(
    clippy::panic,
    reason = "test code: a query answered with something else must fail loudly"
)]

use pdf_model::viewer_preferences::PageLayout;
use viewer_core::{Answer, Command, DocumentId, Event, Find, FindDirection, Query, Viewer, Zoom};

/// The viewport's side, which is a third of the page's at the magnification [`opened`] sets.
const SIDE: f32 = 200.0;

/// `objects`, numbered from 1 in order, as a file with §7.5.4's cross-reference table.
fn assembled(objects: &[&str]) -> Vec<u8> {
    use std::fmt::Write as _;

    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (number, object) in (1..).zip(objects) {
        offsets.push(out.len());
        let _ = writeln!(out, "{number} 0 obj\n{object}\nendobj");
    }
    let xref_at = out.len();
    let size = offsets.len().saturating_add(1);
    let _ = writeln!(out, "xref\n0 {size}");
    out.push_str("0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    out.into_bytes()
}

/// Two pages of 200 units, `needle` near the top of each and again on its last line.
fn two_pages() -> Vec<u8> {
    let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 5 0 R \
                /Resources << /Font << /F 6 0 R >> >> >>";
    let content = "BT /F 10 Tf 20 180 Td (needle) Tj 140 -170 Td (needle) Tj ET";
    let stream = format!(
        "<< /Length {} >>\nstream\n{content}\nendstream",
        content.len()
    );
    assembled(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>",
        page,
        page,
        &stream,
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
    ])
}

/// A window a third as wide and as tall as the page it shows.
fn opened(layout: PageLayout) -> Viewer {
    let mut viewer = Viewer::new(200, 200, 1.0);
    for command in [
        Command::Open {
            id: DocumentId(1),
            bytes: two_pages().into(),
            password: None,
            fragment: None,
        },
        Command::Layout(layout),
        Command::Zoom {
            zoom: Zoom::Scale(3.0),
            at: None,
        },
    ] {
        viewer.handle(command).for_each(drop);
    }
    viewer
}

/// Looks for the next `needle` that way and answers its page.
fn found(viewer: &mut Viewer, direction: FindDirection) -> Option<usize> {
    let mut command = Command::Find(Find::Start {
        needle: "needle".to_owned(),
        direction,
    });
    for _ in 0..10 {
        for event in viewer.handle(command) {
            if let Event::Searched {
                found: Some(found), ..
            } = event
            {
                return Some(found.page);
            }
        }
        command = Command::Find(Find::Continue);
    }
    None
}

/// Asserts that every corner of what is selected is on the screen.
fn assert_shown(viewer: &Viewer) {
    let Answer::Selected(selection) = viewer.query(Query::Selection) else {
        panic!("the word found is selected");
    };
    assert_ne!(selection.quads, Vec::<[f32; 8]>::new());
    for at in selection.quads.iter().flatten() {
        assert!(
            (0.0..=SIDE).contains(at),
            "a word off the screen: {:?}",
            selection.quads
        );
    }
}

#[test]
fn every_word_found_is_brought_onto_the_screen() {
    for layout in [PageLayout::SinglePage, PageLayout::OneColumn] {
        let mut viewer = opened(layout);
        for page in [0, 0, 1, 1] {
            assert_eq!(found(&mut viewer, FindDirection::Forward), Some(page));
            assert_shown(&viewer);
            let Answer::Page { index, .. } = viewer.query(Query::CurrentPage) else {
                panic!("a page is in view");
            };
            assert_eq!(index, page, "the page found on is the one in view");
        }
        for page in [1, 0, 0] {
            assert_eq!(found(&mut viewer, FindDirection::Backward), Some(page));
            assert_shown(&viewer);
        }
    }
}

/// A word already in view moves nothing: a reader's place is theirs.
#[test]
fn a_word_in_view_leaves_the_page_where_it_is() {
    let mut viewer = opened(PageLayout::SinglePage);
    viewer
        .handle(Command::Zoom {
            zoom: Zoom::Scale(1.5),
            at: None,
        })
        .for_each(drop);
    // To the page's corner, whatever the magnification left of the scroll, and a little off it.
    for (dx, dy) in [(-SIDE, -SIDE), (10.0, 10.0)] {
        viewer.handle(Command::Scroll { dx, dy }).for_each(drop);
    }
    let Answer::View(before) = viewer.query(Query::View) else {
        panic!("a view");
    };
    assert_eq!(found(&mut viewer, FindDirection::Forward), Some(0));
    let Answer::View(after) = viewer.query(Query::View) else {
        panic!("a view");
    };
    assert_shown(&viewer);
    assert_eq!(before, after);
}

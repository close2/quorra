//! ISO 32000-2 §12.3.2.2, Table 149: a destination puts its point at the window's upper-left
//! corner on the page it names, in every arrangement of Table 29's `/PageLayout`, and the `/FitBH`
//! and `/FitBV` forms put the whole of the bounding box they fit inside the window.
//!
//! Every expected value is worked out in the comment beside it from the clause and the fixture's
//! numbers alone. A point `(x, y)` of a page at magnification `m` is `x·m` across and
//! `(height − y)·m` down from that page's raster's top-left corner, so it sits at the window's
//! corner exactly when the page's origin is `(−x·m, −(height − y)·m)`.

#![expect(
    clippy::expect_used,
    clippy::panic,
    reason = "a valid fixture and the viewer's queries on it must succeed"
)]

use std::fmt::Write as _;

use pdf_model::viewer_preferences::PageLayout;
use viewer_core::{Answer, Command, DocumentId, PageGeometry, Query, Viewer};

const DOCUMENT: DocumentId = DocumentId(93);

/// The viewport every test here opens: 600 by 800 device pixels at a display scale of one.
const VIEWPORT: (u32, u32) = (600, 800);

/// Builds a classic cross-reference table over `body`, each of whose objects ends in `endobj\n`.
fn assemble(body: &str) -> Vec<u8> {
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for object in body.split_inclusive("endobj\n") {
        offsets.push(out.len());
        out.push_str(object);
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

/// `pages` pages of 612 by 792, the first carrying one link annotation per destination in
/// `links`; the pages are objects 3, 4, 5 … and the links follow them.
fn linked(pages: usize, links: &[&str]) -> Vec<u8> {
    let first_link = pages.saturating_add(3);
    let page_ids: Vec<usize> = (3..first_link).collect();
    let kids: Vec<String> = page_ids.iter().map(|id| format!("{id} 0 R")).collect();
    let annots: Vec<String> = (0..links.len())
        .map(|index| format!("{} 0 R", first_link.saturating_add(index)))
        .collect();
    let mut body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [{}] /Count {pages} >>\nendobj\n",
        kids.join(" ")
    );
    for (index, id) in page_ids.iter().enumerate() {
        let annotations = if index == 0 {
            format!(" /Annots [{}]", annots.join(" "))
        } else {
            String::new()
        };
        let _ = write!(
            body,
            "{id} 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] \
             /Resources << >>{annotations} >>\nendobj\n"
        );
    }
    for (index, destination) in links.iter().enumerate() {
        let _ = write!(
            body,
            "{} 0 obj\n<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /Border [0 0 0] \
             /Dest {destination} >>\nendobj\n",
            first_link.saturating_add(index)
        );
    }
    assemble(&body)
}

/// Opens `bytes`, arranges it as `layout`, follows the first page's links in order, and answers
/// the geometry of `page`.
fn follow(bytes: Vec<u8>, layout: PageLayout, links: &[u32], page: usize) -> PageGeometry {
    let document = pdf_syntax::Document::open(bytes.clone()).expect("a complete PDF");
    assert!(!document.was_recovered(), "the fixture's offsets are exact");
    let mut viewer = Viewer::new(VIEWPORT.0, VIEWPORT.1, 1.0);
    let _ = viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .count();
    let _ = viewer.handle(Command::Layout(layout)).count();
    for link in links {
        let _ = viewer
            .handle(Command::Activate(pdf_syntax::ObjectId::new(*link, 0)))
            .count();
    }
    let Answer::Geometry(geometry) = viewer.query(Query::PageGeometry(page)) else {
        panic!("page {page} is shown after the jump");
    };
    geometry
}

/// Asserts that `geometry`'s page has its point `(x, y)` at the window's top-left corner.
fn at_corner(geometry: &PageGeometry, (x, y): (f32, f32), what: &str) {
    let across = geometry.origin.0 + x * geometry.scale;
    let down = geometry.origin.1 + (792.0 - y) * geometry.scale;
    assert!(
        across.abs() < 1.0 && down.abs() < 1.0,
        "{what}: the point lands at ({across}, {down}), not the corner; {geometry:?}"
    );
}

/// The right-hand page of a two-page spread: `/XYZ 100 700 2` makes the spread 2·612·2 plus a gap
/// wide, far wider than the 600-pixel window, and the point (100, 700) of the *second* page is
/// what the window's corner shows — origin (−200, −184) for that page.
#[test]
fn a_destination_on_the_right_page_of_a_spread_puts_its_point_at_the_window_corner() {
    let geometry = follow(
        linked(2, &["[4 0 R /XYZ 100 700 2]"]),
        PageLayout::TwoPageLeft,
        &[5],
        1,
    );
    assert!((geometry.scale - 2.0).abs() < 1e-3, "{geometry:?}");
    at_corner(&geometry, (100.0, 700.0), "the right-hand page");
}

/// The left-hand page of the same spread, which the row's own left edge already measured: the
/// right-hand page's fix may not move it.
#[test]
fn a_destination_on_the_left_page_of_a_spread_puts_its_point_at_the_window_corner() {
    let geometry = follow(
        linked(2, &["[3 0 R /XYZ 100 700 2]"]),
        PageLayout::TwoPageLeft,
        &[5],
        0,
    );
    at_corner(&geometry, (100.0, 700.0), "the left-hand page");
}

/// Table 29's `TwoColumnRight` stands page one alone as a cover, so pages two and three share the
/// second row and page three is its right-hand page. The arrangement is continuous, so the
/// vertical scroll is the row's too.
#[test]
fn a_destination_on_the_right_page_after_a_cover_puts_its_point_at_the_window_corner() {
    let geometry = follow(
        linked(3, &["[5 0 R /XYZ 100 700 2]"]),
        PageLayout::TwoColumnRight,
        &[6],
        2,
    );
    at_corner(
        &geometry,
        (100.0, 700.0),
        "the third page, right of the second",
    );
}

/// Table 149's null `left` keeps "the current value of that parameter": the first link puts the
/// left page's x = 100 at the corner, and the second, a `/XYZ null 700 null` to the right-hand
/// page, keeps x = 100 *of the page it lands on* — which needs the window's corner read back
/// through the same row offset the scroll is written with.
#[test]
fn a_null_left_kept_across_a_spread_is_the_same_page_coordinate() {
    let geometry = follow(
        linked(2, &["[3 0 R /XYZ 100 700 2]", "[4 0 R /XYZ null 700 null]"]),
        PageLayout::TwoPageLeft,
        &[5, 6],
        1,
    );
    at_corner(
        &geometry,
        (100.0, 700.0),
        "the retained left on the right-hand page",
    );
}

/// `/FitH` on the right-hand page: the magnification is 600 / 612, which makes the row two windows
/// wide, so the clamp no longer brings the page's left edge into the window by itself. "fit the
/// entire width of the page within the window" holds only with the page's left edge at the
/// window's: origin x = 0. At this magnification the page is 777 pixels tall, shorter than the
/// window, so the page-at-a-time arrangement centres it and `top` has nothing to scroll.
#[test]
fn fit_h_on_the_right_page_of_a_spread_shows_that_page_whole() {
    let geometry = follow(
        linked(2, &["[4 0 R /FitH 700]"]),
        PageLayout::TwoPageLeft,
        &[5],
        1,
    );
    assert!(
        (geometry.scale - 600.0 / 612.0).abs() < 1e-3,
        "{geometry:?}"
    );
    assert!(
        geometry.origin.0.abs() < 1.0,
        "the right-hand page's left edge is the window's: {geometry:?}"
    );
}

/// One page whose only content is the rectangle x 100 to 400, y 300 to 600, opened by `action`.
fn boxed(action: &str) -> PageGeometry {
    let content = "0 0 1 rg 100 300 300 300 re f\n";
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R /OpenAction {action} >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] \
         /Resources << >> /Contents 4 0 R >>\nendobj\n\
         4 0 obj\n<< /Length {} >>\nstream\n{content}endstream\nendobj\n",
        content.len()
    );
    follow(assemble(&body), PageLayout::SinglePage, &[], 0)
}

/// `/FitBH 700` fits the box's 300 units into 600 pixels, magnification 2; "fit the entire width
/// of its bounding box within the window" then needs x = 100 at the window's left edge and so
/// x = 400 at its right, whatever the view before the jump had across (here, the page's left).
#[test]
fn fit_bh_puts_the_whole_bounding_box_width_in_the_window() {
    let geometry = boxed("[3 0 R /FitBH 700]");
    assert!((geometry.scale - 2.0).abs() < 1e-3, "{geometry:?}");
    let left = geometry.origin.0 + 100.0 * geometry.scale;
    let right = geometry.origin.0 + 400.0 * geometry.scale;
    assert!(left.abs() < 1.0, "x 100 at {left}; {geometry:?}");
    assert!(
        (right - 600.0).abs() < 1.0,
        "x 400 at {right}; {geometry:?}"
    );
    at_corner(&geometry, (100.0, 700.0), "/FitBH's stated top");
}

/// `/FitBV 100` fits the box's 300 units into 800 pixels, magnification 8 / 3; "fit the entire
/// height of its bounding box within the window" needs y = 600 at the window's top and y = 300 at
/// its bottom.
#[test]
fn fit_bv_puts_the_whole_bounding_box_height_in_the_window() {
    let geometry = boxed("[3 0 R /FitBV 100]");
    assert!(
        (geometry.scale - 800.0 / 300.0).abs() < 1e-3,
        "{geometry:?}"
    );
    let top = geometry.origin.1 + (792.0 - 600.0) * geometry.scale;
    let bottom = geometry.origin.1 + (792.0 - 300.0) * geometry.scale;
    assert!(top.abs() < 1.0, "y 600 at {top}; {geometry:?}");
    assert!(
        (bottom - 800.0).abs() < 1.0,
        "y 300 at {bottom}; {geometry:?}"
    );
    at_corner(&geometry, (100.0, 600.0), "/FitBV's stated left");
}

//! §12.5.1's tab walk across what a page shows and across pages.

#![expect(
    clippy::panic,
    reason = "a test that cannot read its answer fails loudly"
)]

use std::fmt::Write as _;

use pdf_syntax::ObjectId;
use viewer_core::{Answer, Command, DocumentId, FocusMove, Query, Viewer};

/// A file of `objects`, numbered from 1.
fn pdf(objects: &[&str]) -> Vec<u8> {
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        let _ = write!(out, "{} 0 obj\n{body}\nendobj\n", index.saturating_add(1));
    }
    let xref_at = out.len();
    let size = objects.len().saturating_add(1);
    let _ = write!(out, "xref\n0 {size}\n0000000000 65535 f \n");
    for offset in offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    out.into_bytes()
}

/// Two pages. Page 1 holds a text note whose popup (object 6) is closed, then a text field's
/// widget (object 7); page 2 holds a second text field's widget (object 8).
fn two_page_form() -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [7 0 R 8 0 R] >> >>",
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Resources << >> \
         /Annots [5 0 R 6 0 R 7 0 R] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Resources << >> \
         /Annots [8 0 R] >>",
        "<< /Type /Annot /Subtype /Text /Rect [10 250 30 270] /Contents (note) /Popup 6 0 R >>",
        "<< /Type /Annot /Subtype /Popup /Rect [40 150 200 250] /Parent 5 0 R /Open false >>",
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (first) /Rect [10 10 150 40] /F 4 \
         /P 3 0 R >>",
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (second) /Rect [10 10 150 40] /F 4 \
         /P 4 0 R >>",
    ])
}

fn opened() -> Viewer {
    let mut viewer = Viewer::new(800, 1000, 1.0);
    viewer
        .handle(Command::Open {
            id: DocumentId(1),
            bytes: two_page_form().into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    viewer
}

/// The annotation the focus is on, and the page shown.
fn focus(viewer: &mut Viewer, step: FocusMove) -> (Option<ObjectId>, usize) {
    viewer.handle(Command::Focused(step)).for_each(drop);
    let focused = match viewer.query(Query::Focus) {
        Answer::Focus { object, .. } => Some(object),
        _ => None,
    };
    let Answer::Page { index, .. } = viewer.query(Query::CurrentPage) else {
        panic!("a document is open, so a page is shown");
    };
    (focused, index)
}

/// Table 186's `/Open`, default false: a closed popup draws nothing, so Tab passes it by and
/// reaches the field after the note, whose own activation is what opens the window.
#[test]
fn a_closed_popup_is_not_a_tab_stop() {
    let mut viewer = opened();
    assert_eq!(
        focus(&mut viewer, FocusMove::Next),
        (Some(ObjectId::new(5, 0)), 0),
        "the note first"
    );
    assert_eq!(
        focus(&mut viewer, FocusMove::Next),
        (Some(ObjectId::new(7, 0)), 0),
        "then the field, not the closed window"
    );
}

/// §12.5.1 states the order "on a page" and nothing about a document; this viewer goes on to the
/// next page's first stop and turns the page, so a form that spans pages is filled by Tab alone,
/// and back again with shift-tab (ADR 9440).
#[test]
fn tab_past_a_pages_last_stop_turns_to_the_next_page() {
    let mut viewer = opened();
    focus(&mut viewer, FocusMove::Next);
    focus(&mut viewer, FocusMove::Next);
    assert_eq!(
        focus(&mut viewer, FocusMove::Next),
        (Some(ObjectId::new(8, 0)), 1),
        "page 2's field, with page 2 shown"
    );
    assert_eq!(
        focus(&mut viewer, FocusMove::Previous),
        (Some(ObjectId::new(7, 0)), 0),
        "back to page 1's last stop"
    );
    focus(&mut viewer, FocusMove::Next);
    assert_eq!(
        focus(&mut viewer, FocusMove::Next),
        (Some(ObjectId::new(5, 0)), 0),
        "past the last page the walk starts again at the first"
    );
}

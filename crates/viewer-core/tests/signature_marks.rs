//! Which signatures stand where on a page, and what there only looks like one (ISO 32000-2 §12.7.5.5,
//! §12.8.1; ADRs 11106, 11107).
//!
//! The files are made by `fixtures/signature_marks/generate.py`, and **every place expected here is one
//! the generator states**: a page of 595 by 842 points in a window of the same number of pixels, the
//! boxes at the `/Rect`s and `re` operands it writes.
#![expect(clippy::expect_used, reason = "made files")]

use viewer_core::{Command, DocumentId, LooksSigned, Marked, PageTarget, SignatureMark, Viewer};

const DOCUMENT: DocumentId = DocumentId(1);

macro_rules! file {
    ($name:literal) => {
        include_bytes!(concat!("fixtures/signature_marks/", $name)).as_slice()
    };
}

/// `bytes` open in a window the first page fills, drawn, its report not yet asked for.
fn opened(bytes: &[u8]) -> Viewer {
    let mut viewer = Viewer::new(595, 842, 1.0);
    viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.to_vec().into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    viewer
}

fn reported(bytes: &[u8]) -> Viewer {
    let mut viewer = opened(bytes);
    viewer.handle(Command::Report).for_each(drop);
    viewer
}

/// The one of `marks` that is no signature.
fn drawn(marks: &[SignatureMark]) -> &SignatureMark {
    let mut drawn = marks
        .iter()
        .filter(|mark| matches!(mark.what, Marked::LooksSigned(_)));
    let one = drawn.next().expect("something looks signed");
    assert_eq!(drawn.next(), None, "one thing looks signed");
    one
}

/// Left, top, right and bottom of a mark's corners.
fn sides(mark: &SignatureMark) -> [f32; 4] {
    let quad = mark.quad.expect("its page is on the screen");
    let across = [quad[0], quad[2], quad[4], quad[6]];
    let down = [quad[1], quad[3], quad[5], quad[7]];
    let least = |of: [f32; 4]| of.into_iter().fold(f32::INFINITY, f32::min);
    let most = |of: [f32; 4]| of.into_iter().fold(f32::NEG_INFINITY, f32::max);
    [least(across), least(down), most(across), most(down)]
}

#[test]
fn nothing_is_looked_for_before_the_report() {
    let mut viewer = opened(file!("one-signed-one-drawn.pdf"));
    assert_eq!(viewer.signature_marks(), []);
}

#[test]
fn a_signature_stands_at_its_field_and_a_drawn_one_at_its_words() {
    let mut viewer = reported(file!("one-signed-one-drawn.pdf"));
    let marks = viewer.signature_marks();
    assert_eq!(marks.len(), 2, "{marks:?}");
    let signed = marks.first().expect("counted");
    assert_eq!(signed.what, Marked::Signature(0));
    assert_eq!(signed.page, Some(0));
    // /Rect [60 480 270 544] on a page 842 high.
    for (side, stated) in sides(signed).into_iter().zip([60.0, 298.0, 270.0, 362.0]) {
        assert!((side - stated).abs() < 1.0, "{side} for {stated}");
    }
    let drawn = drawn(&marks);
    assert_eq!(
        drawn.what,
        Marked::LooksSigned(LooksSigned::Words(Some("Jonas Vale".to_owned())))
    );
    // Three lines from 8 points inside a box at (60, 300), 64 high: all of them are in the frame, and
    // the frame ends near the box.
    let [left, top, right, bottom] = sides(drawn);
    assert!((55.0..=68.0).contains(&left), "{left}");
    assert!((478.0..=489.0).contains(&top), "{top}");
    assert!((160.0..=275.0).contains(&right), "{right}");
    assert!((526.0..=545.0).contains(&bottom), "{bottom}");
}

#[test]
fn a_mark_keeps_its_page_when_that_is_left() {
    let mut viewer = reported(file!("one-signed-one-drawn.pdf"));
    assert_eq!(viewer.signature_marks().len(), 2);
    viewer
        .handle(Command::GoTo(PageTarget::Index(2)))
        .for_each(drop);
    let marks = viewer.signature_marks();
    assert_eq!(marks.len(), 2);
    for mark in &marks {
        assert_eq!((mark.page, mark.quad), (Some(0), None), "{mark:?}");
    }
}

#[test]
fn a_page_nobody_looked_at_is_not_looked_through() {
    let mut viewer = opened(file!("drawn-only.pdf"));
    viewer
        .handle(Command::GoTo(PageTarget::Index(1)))
        .for_each(drop);
    viewer.handle(Command::Report).for_each(drop);
    let off = viewer.signature_marks();
    // Both pages may be read ahead of the screen; only the one on it counts.
    assert_eq!(off, []);
    viewer
        .handle(Command::GoTo(PageTarget::Index(0)))
        .for_each(drop);
    assert_eq!(viewer.signature_marks().len(), 1);
}

#[test]
fn a_signature_without_a_box_has_no_page() {
    let mut viewer = reported(include_bytes!(
        "../../pdf-signature/tests/fixtures/signed/self-made.pdf"
    ));
    let marks = viewer.signature_marks();
    assert_eq!(
        marks,
        [SignatureMark {
            what: Marked::Signature(0),
            page: None,
            quad: None
        }]
    );
}

#[test]
fn what_looks_signed_is_known_by_how_its_line_begins() {
    let what = |bytes: &[u8]| {
        let marks = reported(bytes).signature_marks();
        drawn(&marks).what.clone()
    };
    assert_eq!(
        what(file!("drawn-in-german.pdf")),
        Marked::LooksSigned(LooksSigned::Words(Some("Jörg Vale".to_owned())))
    );
    assert_eq!(
        what(file!("a-stamp.pdf")),
        Marked::LooksSigned(LooksSigned::Words(Some("Jonas Vale".to_owned())))
    );
    assert_eq!(
        what(file!("picture-in-an-empty-field.pdf")),
        Marked::LooksSigned(LooksSigned::PictureInAnEmptyField)
    );
}

#[test]
fn a_sentence_on_signing_and_a_place_to_sign_look_like_nothing() {
    for bytes in [
        file!("speaks-of-signing.pdf"),
        file!("an-empty-field.pdf"),
        include_bytes!("../../pdf-signature/tests/fixtures/signed/17-empty-signature-field.pdf"),
    ] {
        assert_eq!(reported(bytes).signature_marks(), []);
    }
}

//! ISO 32000-2 §12.5.6.23's marks as a person sets them and as a window shows them: the frame, the
//! colour under the pointer, what a save writes, and that nothing of the page is gone.

#![expect(clippy::expect_used, reason = "test code")]

use std::fmt::Write as _;

use pdf_model::view::{MarkFill, Pointer, ViewState};
use pdf_model::{Interpretation, Pages};
use pdf_syntax::{Document, Object, ObjectId};

const TEXT: &str = "0 0 1 rg 0 0 5 5 re f";

/// One page of 200 by 200 with one blue square on it, and `annotation` as object 5.
fn document(annotation: &str) -> Document {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Count 1 /Kids [3 0 R] >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R /Annots [5 0 R] >>"
            .to_owned(),
        format!("<< /Length {} >>\nstream\n{TEXT}\nendstream", TEXT.len()),
        annotation.to_owned(),
    ];
    let mut out = String::from("%PDF-1.7\n");
    let mut table = String::from("xref\n0 6\n0000000000 65535 f \n");
    for (at, body) in objects.iter().enumerate() {
        writeln!(table, "{:010} 00000 n ", out.len()).expect("a string takes it");
        write!(out, "{} 0 obj\n{body}\nendobj\n", at.saturating_add(1)).expect("a string takes it");
    }
    let xref = out.len();
    write!(
        out,
        "{table}trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n"
    )
    .expect("a string takes it");
    Document::open(out.into_bytes()).expect("a valid file")
}

const LINK: &str = "<< /Type /Annot /Subtype /Link /Rect [0 0 1 1] /Border [0 0 0] >>";
const BARE: &str = "<< /Type /Annot /Subtype /Redact /Rect [20 20 60 60] /F 4 >>";
const ITS_OWN: ObjectId = ObjectId {
    number: 5,
    generation: 0,
};
const QUADS: [[f32; 8]; 2] = [
    [20.0, 100.0, 90.0, 100.0, 90.0, 112.0, 20.0, 112.0],
    [20.0, 80.0, 50.0, 80.0, 50.0, 92.0, 20.0, 92.0],
];

fn drawn(document: &Document, view: &ViewState) -> Interpretation {
    let page = Pages::new(document).get(0).expect("page one");
    pdf_model::content::interpret_with(document, &page, view)
}

fn marks(document: &Document, view: &ViewState) -> usize {
    drawn(document, view).display_list.commands().len()
}

fn marked(document: &Document, fill: MarkFill) -> (ViewState, ObjectId) {
    let page = Pages::new(document).get(0).expect("page one").id;
    let mut view = ViewState::of(document);
    let id = view
        .add_redaction(document, page.expect("an object"), fill, &QUADS)
        .expect("two places are something to mark");
    (view, id)
}

#[test]
fn a_mark_is_a_frame_and_the_page_is_all_there() {
    let document = document(LINK);
    let bare = marks(&document, &ViewState::of(&document));
    let (view, _) = marked(&document, MarkFill::Black);
    let page = drawn(&document, &view);
    assert!(page.is_complete(), "{:?}", page.unsupported);
    // One frame for each quadrilateral, over a page whose own marks are as many as before.
    assert_eq!(page.display_list.commands().len(), bare + 2);
}

#[test]
fn the_pointer_and_the_keyboard_each_show_what_will_stand_there() {
    let document = document(LINK);
    let (mut view, id) = marked(&document, MarkFill::Black);
    let framed = marks(&document, &view);
    assert!(view.redaction_answers_the_pointer(&document, id));
    view.set_pointer(Some((id, Pointer::Over)));
    // §12.5.5's rollover appearance: a fill and a frame for each of the two.
    assert_eq!(marks(&document, &view), framed + 2);
    view.set_pointer(None);
    assert!(view.aim_at(Some(id)));
    assert_eq!(marks(&document, &view), framed + 2);
    assert!(view.aim_at(None));
    assert_eq!(marks(&document, &view), framed);
}

#[test]
fn a_mark_the_file_brings_is_framed_only_where_a_window_asks() {
    let document = document(BARE);
    let mut view = ViewState::of(&document);
    // Table 195 states no look for one without an appearance: a reader of pages alone says so.
    assert!(!drawn(&document, &view).is_complete());
    let alone = marks(&document, &view);
    let before = view.drawn();
    view.frame_the_marks(true);
    assert!(
        !before.moved_to(&view.drawn()).is_nothing(),
        "the page is to be drawn again"
    );
    let page = drawn(&document, &view);
    assert!(page.is_complete(), "{:?}", page.unsupported);
    assert_eq!(page.display_list.commands().len(), alone + 1);
    assert!(view.redaction_answers_the_pointer(&document, ITS_OWN));
    view.set_pointer(Some((ITS_OWN, Pointer::Over)));
    assert_eq!(marks(&document, &view), alone + 2);
}

#[test]
fn a_saved_mark_states_its_place_its_colour_and_its_looks() {
    let document = document(LINK);
    let (view, id) = marked(&document, MarkFill::Grey);
    let saved = view.save(&document).expect("it can be written").bytes;
    let saved = Document::open(saved).expect("what was written can be read");
    let written = saved.get(id);
    let dict = written.as_dict().expect("a dictionary");
    let numbers = |key: &str| -> Vec<f64> {
        saved
            .get_key(dict, key)
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Object::as_number)
            .collect()
    };
    assert_eq!(numbers("Rect"), [20.0, 80.0, 90.0, 112.0]);
    assert_eq!(numbers("QuadPoints").len(), 16);
    assert_eq!(numbers("IC"), [0.75, 0.75, 0.75]);
    // No words are ever put over the place.
    assert!(dict.get("OverlayText").is_none());
    let looks = saved.get_key(dict, "AP");
    let looks = looks.as_dict().expect("appearances");
    for look in ["N", "R", "D"] {
        assert!(looks.get(look).and_then(Object::as_reference).is_some());
        assert!(saved.get_key(looks, look).as_stream().is_some());
    }
}

#[test]
fn discarding_takes_back_only_what_this_session_marked() {
    let document = document(BARE);
    let (mut view, id) = marked(&document, MarkFill::Black);
    assert_eq!(
        view.redactions().map(|(id, _)| id).collect::<Vec<_>>(),
        [id]
    );
    assert_eq!(view.discard_redactions(), 1);
    assert_eq!(view.discard_redactions(), 0);
    assert!(view.is_redaction(&document, ITS_OWN));
}

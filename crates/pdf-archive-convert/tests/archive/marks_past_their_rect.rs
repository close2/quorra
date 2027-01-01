//! An annotation whose own clause puts its marks elsewhere than its `/Rect`, and which states no appearance.
//!
//! ISO 32000-2 §12.5.6.13's Table 186 states an ink annotation's `/InkList` in default user space, the page's,
//! and §8.10.2 clips a form `XObject` to its `/BBox`, which §12.5.5 maps onto `/Rect`. So the appearance written
//! for it shows the marks only where both hold them (ADR 11696).
use super::{Conforming, to_part_two};
use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Object, ObjectId};

fn numbers(written: &Document, dict: &Dictionary, key: &str) -> Vec<f64> {
    let items = written.get_key(dict, key);
    let items = items.as_array().expect("an array");
    items.iter().filter_map(Object::as_number).collect()
}

/// The `/Rect` and the `/BBox` that are written for an ink annotation from (60, 60) to (80, 60), two units
/// wide, whose own `/Rect` is this.
fn written_for(rect: &str) -> (Vec<f64>, Vec<f64>) {
    let source = Conforming {
        page: "/Annots [6 0 R]".to_owned(),
        objects: vec![format!(
            "<< /Type /Annot /Subtype /Ink /Rect [{rect}] /F 4 /C [1 0 0] /BS << /W 2 >> \
             /InkList [[60 60 80 60]] >>"
        )],
        ..Conforming::part_two()
    }
    .build();
    let (report, output) = to_part_two(&source);
    let output = output.unwrap_or_else(|| panic!("it is converted: {report:?}"));
    let written = Document::open(output).expect("the archive opens");
    let ink = (1..64)
        .filter_map(|number| written.get(ObjectId::new(number, 0)).as_dict().cloned())
        .find(|dict| dict.get("InkList").is_some())
        .expect("the annotation is written");
    let appearance = written.get_key(&ink, "AP");
    let normal = written.get_key(appearance.as_dict().expect("a dictionary"), "N");
    let form = normal.as_stream().expect("a stream").dict.clone();
    (
        numbers(&written, &ink, "Rect"),
        numbers(&written, &form, "BBox"),
    )
}

#[test]
fn a_rect_that_does_not_hold_the_marks_is_made_to() {
    let (rect, bbox) = written_for("10 10 20 20");
    assert_eq!(rect, bbox, "the map of \u{a7}12.5.5 is the identity");
    // The line is one unit high on either side, and what its own rectangle held stays in it.
    assert!(rect[0] <= 10.0 && rect[1] <= 10.0, "{rect:?}");
    assert!(rect[2] >= 80.0 && rect[3] >= 61.0, "{rect:?}");
    assert!(rect[2] <= 82.0 && rect[3] <= 62.0, "{rect:?}");
}

#[test]
fn a_rect_that_holds_the_marks_stays() {
    let (rect, bbox) = written_for("50 50 90 70");
    assert_eq!(rect, [50.0, 50.0, 90.0, 70.0]);
    assert_eq!(bbox, rect);
}

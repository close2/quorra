//! What a form's own values and a page's own annotations can make the reader do where they are
//! nested as deep, or listed as long, as the file likes: review 3170's C04 and C12 to C15 (ADR
//! 9536, ADR 9538, ADR 9539).
//!
//! Most of these ended the process or never returned, so each runs alone in a child under a stack
//! and a processor-time bound (review 2498's harness C8, ADR 4325).

#![expect(
    clippy::expect_used,
    clippy::panic,
    reason = "test code: a malformed fixture should fail loudly"
)]

use std::fmt::Write as _;
use std::time::Duration;

use pdf_model::Pages;
use pdf_model::action::{Action, SubmitForm};
use pdf_model::submission::{Submission, compose};
use pdf_model::view::ViewState;
use pdf_syntax::{Document, Object, ObjectId};

use crate::hostile_shapes::{self, Bounds};

/// A form of one field, object 4, whose dictionary is `field` beside its widget's own entries, on
/// the one page; `rest` is objects 5 onwards.
fn form_of(field: &str, rest: &[&[u8]]) -> Document {
    let mut objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] >> >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [4 0 R] >>".to_vec(),
        format!(
            "<< /Type /Annot /Subtype /Widget /Rect [10 10 90 30] /F 4 /DA (/Helv 12 Tf 0 g) \
             {field} >>"
        )
        .into_bytes(),
    ];
    objects.extend(rest.iter().map(|object| object.to_vec()));
    Document::open(hostile_shapes::file(&objects, 1, "")).expect("the table is exact")
}

/// Table 239's action over every field, under Table 240's `flags`.
fn submitting(flags: u32) -> SubmitForm {
    let holder = Document::open(
        format!(
            "%PDF-2.0\n1 0 obj\n<< /Type /Catalog >>\nendobj\n\
             2 0 obj\n<< /S /SubmitForm /F << /FS /URL /F (https://example.invalid/) >> \
             /Flags {flags} >>\nendobj\ntrailer\n<< /Root 1 0 R /Size 3 >>\n"
        )
        .into_bytes(),
    )
    .expect("the action parses");
    let read = pdf_model::action::read(&holder, &Object::Reference(ObjectId::new(2, 0)));
    match read.into_iter().next() {
        Some(Action::SubmitForm(submit)) => submit,
        other => panic!("Table 239's action is read whole: {other:?}"),
    }
}

/// What a submission of `document` as it was opened hands a host.
fn submitted(document: &Document, flags: u32) -> Submission {
    compose(document, &ViewState::of(document), &submitting(flags), None)
        .expect("the submission is composed")
}

/// Review 3170's C04: a text field whose `/V` is an array holding itself, drawn. §12.7.5.4's array
/// is of text strings, so an item that is an array states no value, and the page is drawn with the
/// field blank.
#[test]
fn a_field_value_holding_itself_draws_a_blank_field() {
    hostile_shapes::in_a_child(Bounds::new(Duration::from_secs(10), usize::MAX), || {
        let document = form_of("/FT /Tx /T (a) /V 5 0 R", &[b"[5 0 R]"]);
        let page = Pages::new(&document).get(0).expect("page one");
        let drawn = pdf_model::interpret(&document, &page);
        assert_eq!(drawn.text.len(), 0, "nothing is set: {:?}", drawn.text);
    })
    .assert_within_bounds();
}

/// Review 3170's C12: the same value submitted. The item that is an array is named and left out,
/// and the one beside it is sent.
#[test]
fn a_choice_value_holding_itself_is_submitted_without_that_item() {
    hostile_shapes::in_a_child(Bounds::new(Duration::from_secs(10), usize::MAX), || {
        // Table 233's bit 22, `MultiSelect`, is what lets the value be an array.
        let document = form_of(
            "/FT /Ch /Ff 2097152 /T (pick) /Opt [(one) (two)] /V 5 0 R",
            &[b"[(one) 5 0 R]"],
        );
        let submission = submitted(&document, 0);
        let body = String::from_utf8_lossy(&submission.body);
        // §7.3.4.3's hexadecimal string of "one", alone in the array.
        assert!(body.contains("/V [<6F6E65>]"), "{body}");
        assert!(
            submission.owed.iter().any(|line| line.contains("pick")),
            "the item left out is named: {:?}",
            submission.owed
        );
    })
    .assert_within_bounds();
}

/// Review 3170's C13: one `/T` of a hundred thousand partial names. §12.7.4.2 joins a field's
/// ancestors' partial names with full stops, and both data formats write one nested element for
/// each, so the field is refused by name rather than nested past the stack.
#[test]
fn a_name_of_a_hundred_thousand_parts_is_refused_by_name() {
    hostile_shapes::in_a_child(Bounds::new(Duration::from_secs(10), usize::MAX), || {
        let name = "a.".repeat(100_000);
        let document = form_of(&format!("/FT /Tx /T ({name}z) /V (sent)"), &[]);
        // Table 240's bit 6 is `XFDF`; without it the body is an FDF.
        for flags in [0, 32] {
            let submission = submitted(&document, flags);
            assert!(
                submission
                    .owed
                    .iter()
                    .any(|line| line.contains("partial names")),
                "flags {flags}: {} lines owed",
                submission.owed.len()
            );
            assert!(!String::from_utf8_lossy(&submission.body).contains("sent"));
        }
    })
    .assert_within_bounds();
}

/// A page whose annotations are `annotations`, objects 4 onwards, in that order.
fn page_of(annotations: &[String]) -> Document {
    let mut kids = String::new();
    for number in (4_usize..).take(annotations.len()) {
        let _ = write!(kids, "{number} 0 R ");
    }
    let mut objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [{kids}] >>")
            .into_bytes(),
    ];
    objects.extend(annotations.iter().map(|body| body.clone().into_bytes()));
    Document::open(hostile_shapes::file(&objects, 1, "")).expect("the table is exact")
}

/// Review 3170's C14: an ink annotation whose `/InkList` is an array holding itself, moved. Table
/// 185's array is of arrays of coordinates, two levels, so an item deeper than that is no stroke
/// and is carried as the file states it.
#[test]
fn an_ink_list_holding_itself_is_moved_two_levels_deep() {
    hostile_shapes::in_a_child(Bounds::new(Duration::from_secs(10), usize::MAX), || {
        let document = page_of(&[
            "<< /Type /Annot /Subtype /Ink /Rect [0 0 20 20] /InkList 5 0 R >>".to_owned(),
            "[5 0 R [1 2 3 4]]".to_owned(),
        ]);
        let mut view = ViewState::of(&document);
        view.move_annotation(&document, ObjectId::new(4, 0), [10.0, 0.0])
            .expect("the ink moves");
        let written = view.save(&document).expect("the move is saved");
        let reopened = Document::open(written.bytes).expect("the save reopens");
        let moved = reopened.get(ObjectId::new(4, 0));
        let strokes = reopened.get_key(moved.as_dict().expect("a dictionary"), "InkList");
        let strokes = strokes.as_array().expect("Table 185's array");
        let numbers = |stroke: &Object| -> Vec<Option<f64>> {
            stroke
                .as_array()
                .unwrap_or_default()
                .iter()
                .map(Object::as_number)
                .collect()
        };
        assert_eq!(
            strokes.get(1).map(numbers),
            Some(vec![Some(11.0), Some(2.0), Some(13.0), Some(4.0)]),
            "the stroke moved"
        );
        assert_eq!(
            strokes
                .first()
                .and_then(Object::as_array)
                .and_then(<[Object]>::first),
            Some(&Object::Reference(ObjectId::new(5, 0))),
            "what stands below the second level is carried as it is stated"
        );
    })
    .assert_within_bounds();
}

/// The same table from its other side: a list naming one stroke of a thousand points two thousand
/// times is four million coordinates from a file of kilobytes. The list is past what one move writes
/// out, so it is carried as the file states it and the cut is recorded.
#[test]
fn an_ink_list_naming_one_stroke_many_times_is_cut_by_name() {
    let document = page_of(&[
        format!(
            "<< /Type /Annot /Subtype /Ink /Rect [0 0 20 20] /InkList [{}] >>",
            hostile_shapes::references(5, 2000)
        ),
        format!("[{}]", "1 2 ".repeat(1000)),
    ]);
    let mut view = ViewState::of(&document);
    view.move_annotation(&document, ObjectId::new(4, 0), [10.0, 0.0])
        .expect("the ink moves");
    let written = view.save(&document).expect("the move is saved");
    assert!(
        written.bytes.len() < 16 << 20,
        "{} bytes written",
        written.bytes.len()
    );
    let cuts: Vec<&str> = document.cuts().iter().map(|cut| cut.bound.name).collect();
    assert_eq!(cuts, ["model/moved-coordinates"]);
}

/// Review 3170's C15: a thread of two thousand notes, each `/IRT` the one `/Annots` lists after it,
/// whose first note — the last listed — is deleted. Passing over the page once for each reply found
/// was some 10^12 comparisons.
#[test]
fn a_thread_listed_last_reply_first_is_removed_whole() {
    const NOTES: u32 = 2000;
    hostile_shapes::in_a_child(Bounds::new(Duration::from_secs(20), usize::MAX), || {
        let head = ObjectId::new(NOTES + 3, 0);
        let notes: Vec<String> = (4..=head.number)
            .map(|number| {
                let reply = if number == head.number {
                    String::new()
                } else {
                    format!("/IRT {} 0 R", number + 1)
                };
                format!("<< /Type /Annot /Subtype /Text /Rect [0 0 9 9] {reply} >>")
            })
            .collect();
        let document = page_of(&notes);
        let (_, gone) = ViewState::of(&document)
            .removal(&document, head)
            .expect("the note can be deleted");
        assert_eq!(gone.len(), notes.len());
        assert_eq!(gone.first(), Some(&head));
    })
    .assert_within_bounds();
}

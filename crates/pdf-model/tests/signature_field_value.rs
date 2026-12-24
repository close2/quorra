//! ISO 32000-2 §12.7.5.5 has a signature field's value be the signature, and §12.7.5.2.2 gives a
//! push button none: no route by which a value reaches a field writes one there, and each says so.

#![expect(
    clippy::expect_used,
    reason = "a broken fixture must fail where it is built"
)]

use std::fmt::Write as _;

use pdf_model::action::{Action, ResetForm};
use pdf_model::forms_data::FormsData;
use pdf_model::view::{Entered, ViewState};
use pdf_syntax::{Document, Object, ObjectId};

/// `objects`, numbered from 1, under a header, a table and a trailer.
fn file(header: &str, objects: &[&str]) -> Vec<u8> {
    let mut out = format!("{header}\n");
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        let _ = write!(out, "{} 0 obj\n{body}\nendobj\n", index.saturating_add(1));
    }
    let at = out.len();
    let size = objects.len().saturating_add(1);
    let _ = write!(out, "xref\n0 {size}\n0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{at}\n%%EOF\n"
    );
    out.into_bytes()
}

/// A signed signature field, object 4, that bears the name of object 5, which is listed first and
/// is a field of `kind`.
fn one_name(kind: &str) -> Document {
    Document::open(file(
        "%PDF-1.7",
        &[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [5 0 R 4 0 R] >> >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << >> \
             /Annots [5 0 R 4 0 R] >>",
            "<< /Type /Annot /Subtype /Widget /Rect [10 10 90 50] /F 4 /FT /Sig /T (name) \
             /V 6 0 R >>",
            &format!(
                "<< /Type /Annot /Subtype /Widget /Rect [10 60 90 90] /F 4 /T (name) {kind} >>"
            ),
            "<< /Type /Sig /Filter /Adobe.PPKLite /ByteRange [0 0 0 0] /Contents <00> >>",
        ],
    ))
    .expect("a valid file")
}

/// **A signature that bears a text field's name keeps its value** (§12.7.5.5), which field of the
/// name is listed first notwithstanding: the text field takes what was typed, and a list its item.
#[test]
fn a_name_a_field_and_a_signature_share_takes_its_value_into_the_field_alone() {
    let signature = Object::Reference(ObjectId::new(6, 0));
    for (kind, value) in [
        ("/FT /Tx", Entered::Text("x".to_owned())),
        ("/FT /Ch /Opt [(a) (x)]", Entered::Chosen(vec![1])),
    ] {
        let document = one_name(kind);
        let mut view = ViewState::of(&document);
        assert_eq!(view.set_field(&document, "name", &value), 1, "{kind}");
        assert_eq!(saved_value(&view, &document, 4), signature, "{kind}");
        assert_eq!(
            saved_value(&view, &document, 5),
            Object::String(b"x".to_vec().into()),
            "{kind}"
        );
        // Taking the value away takes no signature either.
        view.set_field(&document, "name", &Entered::Cleared);
        assert_eq!(
            saved_value(&view, &document, 4),
            signature,
            "{kind} cleared"
        );
    }
}

/// A form of a signed signature field, object 4, a push button, object 5, and a text field, 6.
fn form() -> Document {
    Document::open(file(
        "%PDF-1.7",
        &[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R 5 0 R 6 0 R] >> >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << >> \
             /Annots [4 0 R 5 0 R 6 0 R] >>",
            "<< /Type /Annot /Subtype /Widget /Rect [10 10 90 50] /F 4 /FT /Sig /T (signed) \
             /V 7 0 R >>",
            "<< /Type /Annot /Subtype /Widget /Rect [10 60 90 90] /F 4 /FT /Btn /T (send) \
             /Ff 65536 >>",
            "<< /Type /Annot /Subtype /Widget /Rect [10 100 90 130] /F 4 /FT /Tx /T (name) \
             /V (Ada) >>",
            "<< /Type /Sig /Filter /Adobe.PPKLite /Contents <00> >>",
        ],
    ))
    .expect("the fixture parses")
}

/// The `/V` of object `number` in what `view` saves of `document`, null where it has none.
fn saved_value(view: &ViewState, document: &Document, number: u32) -> Object {
    let saved = view.save(document).expect("the update is written");
    let saved = Document::open(saved.bytes).expect("the saved file opens");
    let field = saved.get(ObjectId::new(number, 0));
    field
        .as_dict()
        .and_then(|field| field.get("V"))
        .cloned()
        .unwrap_or(Object::Null)
}

/// Asserts that the signature stands and the button has no value in what `view` saves.
fn signature_and_button_stand(view: &ViewState, document: &Document) {
    assert_eq!(
        saved_value(view, document, 4),
        Object::Reference(ObjectId::new(7, 0))
    );
    assert_eq!(saved_value(view, document, 5), Object::Null);
}

/// An FDF field's `/V`, a text or the null that takes a value away, reaches the text field and
/// leaves the signature and the button as they are, each named among what was not imported.
#[test]
fn an_imported_value_is_written_over_no_signature_and_into_no_push_button() {
    for value in ["(holiday.jpg)", "null", "<< /Type /Sig /Contents <01> >>"] {
        let document = form();
        let fields = format!(
            "<< /FDF << /Fields [<< /T (signed) /V {value} >> << /T (send) /V {value} >> \
             << /T (name) /V (Grace) >>] >> >>"
        );
        let source = Document::open(file("%FDF-1.2", &[&fields])).expect("the form data opens");
        let data = FormsData::read(&source).expect("form data");
        let mut view = ViewState::of(&document);
        let outcome = view.import(&document, &data);
        // §7.3.9: an entry whose value is null is an absent one, so nothing was asked.
        let is_asked = value != "null";
        if is_asked {
            assert_eq!(outcome.widgets, 1, "{outcome:?}");
        }
        for field in ["signed", "send"] {
            let named = |line: &String| line.starts_with(field) && line.contains("not imported");
            assert!(
                outcome.refused.iter().any(named) == is_asked,
                "{value}: {:?}",
                outcome.refused
            );
        }
        signature_and_button_stand(&view, &document);
        assert_eq!(
            saved_value(&view, &document, 6),
            Object::String(b"Grace"[..].into())
        );
    }
}

/// A host that sends a value for the signature's field sets nothing, whatever the value.
#[test]
fn a_host_sets_no_signature_field() {
    let document = form();
    for value in [Entered::Text("x".to_owned()), Entered::Cleared] {
        let mut view = ViewState::of(&document);
        for field in ["signed", "send"] {
            assert_eq!(view.set_field(&document, field, &value), 0, "{value:?}");
        }
        assert_eq!(view.set_field(&document, "name", &value), 1);
        signature_and_button_stand(&view, &document);
    }
}

/// A reset of the whole form empties the text field, and a button of the document does not take a
/// signature off it.
#[test]
fn a_reset_leaves_a_signature() {
    let document = form();
    let mut view = ViewState::of(&document);
    view.perform(
        &document,
        &Action::ResetForm(ResetForm {
            fields: None,
            exclude: false,
        }),
    );
    signature_and_button_stand(&view, &document);
    assert_eq!(saved_value(&view, &document, 6), Object::Null);
    let reports = view.script_reports();
    assert!(
        matches!(reports, [one] if one.starts_with("signed") && one.contains("the reset")),
        "{reports:?}"
    );
}

/// §12.5.6.19's Table 192 puts `/BG` and `/BC` in the appearance characteristics dictionary, and
/// a widget that states them beside no `/MK` constructs what one without them does.
#[test]
fn characteristics_beside_no_dictionary_of_them_paint_nothing() {
    let drawn = |entries: &str| {
        let widget = format!(
            "<< /Type /Annot /Subtype /Widget /Rect [0 0 200 200] /F 4 /FT /Sig /T (t) \
             {entries} >>"
        );
        let document = Document::open(file(
            "%PDF-1.7",
            &[
                "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] >> >>",
                "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << >> \
                 /Annots [4 0 R] >>",
                &widget,
            ],
        ))
        .expect("the fixture parses");
        let page = pdf_model::Pages::new(&document).get(0).expect("page one");
        format!("{:?}", pdf_model::interpret(&document, &page).display_list)
    };
    let plain = drawn("");
    assert_eq!(drawn("/BG [1 1 1] /BC [0 0 0] /CA (Paid)"), plain);
    assert_ne!(drawn("/MK << /BG [1 1 1] >>"), plain);
}

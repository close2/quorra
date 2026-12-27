//! What a signing writes into its field beside the signature (ISO 32000-2 §12.8.2.2.2, Table 257's
//! "signing"): the entries Table 226 gives any field, what the seal is drawn with, and entries of
//! the signing program's own. Each stands beside the update that uses the same entry for something else.

use super::what_a_change_was::{LEVELS, SECOND_VALUE, after, permitted, refused, signed_with_page};
use super::*;
use crate::revision::Kind;

/// A signature that is neither the certification nor [`SECOND_VALUE`].
const THIRD_VALUE: &str = "<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached \
                           /ByteRange [0 4 5 6] /Contents <0ddba11> >>";
/// The form the seal draws, and a seal drawing it.
const DRAWN: &str =
    "<< /Type /XObject /Subtype /Form /BBox [0 0 9 9] /Length 0 >>\nstream\n\nendstream";
const SEAL: &str = "<< /Type /XObject /Subtype /Form /BBox [0 0 9 9] /Length 0 \
                    /Resources << /XObject << /FRM 10 0 R >> >> >>\nstream\n\nendstream";
/// What is a signature's own: its value, and the appearance of its widget.
const SIGNS: &str = "/V 8 0 R /AP << /N 9 0 R >>";

/// The catalog with `fields` beside the certification's, and the page with `annots`.
fn listing(fields: &str, annots: &str) -> [String; 2] {
    [
        CATALOG.replace("[5 0 R]", &format!("[5 0 R {fields}]")),
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [{annots}] >>"),
    ]
}

/// A field that is its own widget, with `more`.
fn merged(more: &str) -> String {
    format!(
        "<< /Type /Annot /Subtype /Widget /FT /Sig /T (Second) /F 132 /P 3 0 R \
         /Rect [0 0 9 9] {more} >>"
    )
}

/// The certified file after one update that signs in a new field with `entries` beside the
/// signature, and writes `others`.
fn added(entries: &str, others: &[(u32, &str)]) -> Comparison {
    let [catalog, page] = listing("7 0 R", "7 0 R");
    let field = merged(&format!("{SIGNS} {entries}"));
    let mut objects = vec![
        (1, catalog.as_str()),
        (3, page.as_str()),
        (7, field.as_str()),
        (8, SECOND_VALUE),
        (9, SEAL),
        (10, DRAWN),
    ];
    objects.extend_from_slice(others);
    let [_, page] = listing("", "");
    after(signed_with_page(CATALOG, &page, &[]), &objects)
}

/// The same where the new field and its widget are two objects, each with its own entries.
fn added_apart(field: &str, widget: &str) -> Comparison {
    let [catalog, page] = listing("6 0 R", "7 0 R");
    let field = format!("<< /FT /Sig /T (Second) /Kids [7 0 R] /V 8 0 R {field} >>");
    let widget = format!(
        "<< /Type /Annot /Subtype /Widget /Parent 6 0 R /F 132 /P 3 0 R /Rect [0 0 9 9] \
         /AP << /N 9 0 R >> {widget} >>"
    );
    let [_, before] = listing("", "");
    after(
        signed_with_page(CATALOG, &before, &[]),
        &[
            (1, catalog.as_str()),
            (3, page.as_str()),
            (6, field.as_str()),
            (7, widget.as_str()),
            (8, SECOND_VALUE),
            (9, SEAL),
            (10, DRAWN),
        ],
    )
}

/// The certified file, whose empty signature field states `was`, after one update that signs it with
/// `now` in it, and writes `others`.
fn waiting(was: &str, now: &str, others: &[(u32, &str)]) -> Comparison {
    let [catalog, page] = listing("6 0 R", "6 0 R");
    let bytes = signed_with_page(&catalog, &page, &[&merged(was)]);
    let field = merged(&format!("{SIGNS} {now}"));
    let mut objects = vec![
        (6, field.as_str()),
        (8, SECOND_VALUE),
        (9, SEAL),
        (10, DRAWN),
    ];
    objects.extend_from_slice(others);
    after(bytes, &objects)
}

/// Level 1 permits no change, and the levels above it permit signing.
fn is_signing(comparison: &Comparison) {
    let [no_change, filling, annotating] = LEVELS;
    refused(comparison, no_change);
    permitted(comparison, filling);
    permitted(comparison, annotating);
}

/// No level permits it.
fn is_refused(comparison: &Comparison) {
    for level in LEVELS {
        refused(comparison, level);
    }
}

/// **A field may name its signature as its default value too.** Table 226's `/DV`: "The default value
/// to which the field reverts when a reset-form action is executed (see 12.7.6.3, "Reset-form
/// action"). The format of this value is the same as that of V ." A reset then leaves the
/// signature where it is.
#[test]
fn a_signed_field_may_revert_to_its_own_signature() {
    is_signing(&added("/DV 8 0 R", &[]));
    is_signing(&added("/DV null", &[]));
    is_signing(&added_apart("/DV 8 0 R", ""));
    is_signing(&waiting("", "/DV 8 0 R", &[]));
}

/// **A default value that is not the signature is what the field holds after a reset**, and nobody
/// signed by it: the certification, a third signature, or what is none.
#[test]
fn a_signed_field_that_reverts_to_anything_else_is_not_signing() {
    let note = "<< /Type /Annot /Subtype /Text /Contents (Paid) /Rect [0 0 9 9] >>";
    for entries in [
        "/DV 4 0 R",
        "/DV 11 0 R",
        "/DV 12 0 R",
        "/DV 3 0 R",
        "/DV (Paid)",
        "/DV << /Type /Sig /ByteRange [0 4 5 6] /Contents <0ddba11> >>",
    ] {
        let others = [(11, THIRD_VALUE), (12, note)];
        is_refused(&added(entries, &others));
        is_refused(&waiting("", entries, &others));
    }
    // What its widget states is not the field's, and one that reverted to another value is changed.
    is_refused(&added_apart("", "/DV 8 0 R"));
    is_refused(&waiting("/DV (a)", "/DV 8 0 R", &[]));
    // The field above states it for every field below (Table 226's `/DV` is inheritable).
    is_refused(&added_apart("/DV 4 0 R", ""));
}

/// **The signature of one field is the default value of no other**: a field signed before, or a text
/// field, would be reset to it.
#[test]
fn a_new_signature_is_no_other_fields_default_value() {
    let [catalog, page] = listing("7 0 R", "7 0 R");
    let field = merged(SIGNS);
    let [_, before] = listing("", "");
    let bytes = signed_with_page(
        CATALOG,
        &before,
        &["<< /FT /Tx /T (Name) /Subtype /Widget /Rect [0 0 1 1] >>"],
    );
    for (number, other) in [
        (
            5,
            "<< /FT /Sig /T (Signature1) /V 4 0 R /Subtype /Widget /DV 8 0 R >>",
        ),
        (
            6,
            "<< /FT /Tx /T (Name) /Subtype /Widget /Rect [0 0 1 1] /DV 8 0 R >>",
        ),
    ] {
        is_refused(&after(
            bytes.clone(),
            &[
                (1, catalog.as_str()),
                (3, page.as_str()),
                (7, field.as_str()),
                (8, SECOND_VALUE),
                (9, SEAL),
                (10, DRAWN),
                (number, other),
            ],
        ));
    }
}

/// **A field may name in a `/DR` what its seal draws**, on whichever of its objects, whether the field
/// is new or waited. What the seal does not draw stays refused: a `/DR` shows nothing, and what it alone
/// names nobody looked at.
#[test]
fn a_signed_field_names_what_its_seal_is_drawn_with() {
    let named = "/DR << /XObject << /FRM 10 0 R >> >>";
    is_signing(&added(named, &[]));
    is_signing(&added_apart(named, ""));
    is_signing(&added_apart("", named));
    is_signing(&waiting("", named, &[]));

    let another = "/DR << /XObject << /FRM 11 0 R >> >>";
    for other in [
        DRAWN,
        THIRD_VALUE,
        "<< /Type /Annot /Subtype /Text /Contents (Paid) /Rect [0 0 9 9] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 9 9] >>",
    ] {
        is_refused(&added(another, &[(11, other)]));
        is_refused(&waiting("", another, &[(11, other)]));
    }
    // One that stood is what somebody else wrote.
    is_refused(&waiting("/DR << /Font << >> >>", named, &[]));
}

/// **An entry of no table says nothing where it holds nothing.** §7.3.7 lets a dictionary hold any
/// key, and Annex I.3 has one the standard does not describe change no reader's behaviour; Annex E.1
/// says what one is for: "to enable PDF processors to change behaviour based on such data". So
/// one with data in it is told, whatever it is called, and one without any has none to act on.
#[test]
fn an_entry_of_no_table_is_let_through_where_it_is_empty() {
    is_signing(&added("/ImgSrc () /W () /H ()", &[]));
    is_signing(&added("/ABCD_Seal null", &[]));
    is_signing(&added_apart("/ImgSrc ()", "/W ()"));
    is_signing(&waiting("", "/ImgSrc () /W ()", &[]));

    let picture = "<< /Type /XObject /Subtype /Image /Width 1 /Height 1 /ColorSpace /DeviceGray \
                   /BitsPerComponent 8 /Length 1 >>\nstream\n0\nendstream";
    for entries in [
        "/ImgSrc (paid.png)",
        "/ImgSrc 11 0 R",
        "/ImgSrc 9 0 R",
        "/W 5",
        "/ABCD_Seal << /Shows (Paid) >>",
        "/BG [1 1 1]",
        "/AA ()",
        "/PMD ()",
    ] {
        is_refused(&added(entries, &[(11, picture)]));
        is_refused(&waiting("", entries, &[(11, picture)]));
    }
    // An entry a widget's tables define acts or shows by them, and is no signing. On a widget that stood
    // it is that annotation modified, which level 3 lists.
    for entries in ["/A ()", "/OC ()", "/RV ()"] {
        is_refused(&added(entries, &[]));
        let [no_change, filling, _] = LEVELS;
        refused(&waiting("", entries, &[]), no_change);
        refused(&waiting("", entries, &[]), filling);
    }
    // An entry that held something and is emptied has changed.
    is_refused(&waiting("/ImgSrc (paid.png)", "/ImgSrc ()", &[]));
}

/// **One signature in two fields, each with a seal, is one signature at two places**, and the report
/// says that and not that it has no name for the change. ISO 32000-2 §12.7.5.5: "If more than one
/// location is associated with a signature, the meaning can become ambiguous."
#[test]
fn one_signature_with_two_seals_is_named_as_that() {
    let field = |name: &str| merged(SIGNS).replace("(Second)", name);
    let (first, second) = (field("(a)"), field("(b)"));
    let [catalog, page] = listing("6 0 R 7 0 R", "6 0 R 7 0 R");
    let [_, before] = listing("", "");
    let comparison = after(
        signed_with_page(CATALOG, &before, &[]),
        &[
            (1, catalog.as_str()),
            (3, page.as_str()),
            (6, first.as_str()),
            (7, second.as_str()),
            (8, SECOND_VALUE),
            (9, SEAL),
            (10, DRAWN),
        ],
    );
    is_refused(&comparison);
    let shown: Vec<u32> = comparison
        .kinds()
        .iter()
        .filter(|(kind, _)| *kind == Kind::SignatureAtTwoPlaces)
        .flat_map(|(_, objects)| objects.named().to_vec())
        .collect();
    assert_eq!(shown, [6, 7]);
}

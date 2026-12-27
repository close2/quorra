//! What a signing writes into its field beside the signature (ISO 32000-2 §12.8.2.2.2, Table 257's
//! "signing"): the entries Table 226 gives any field, what the seal is drawn with, and entries of
//! the signing program's own. Each stands beside the update that uses the same entry for something else.

use super::what_a_change_was::{
    LEVELS, SECOND_VALUE, TIMESTAMP, after, permitted, refused, signed_with_page,
};
use super::*;
use crate::revision::{Kind, goes_with_the_signature};
use pdf_syntax::{Dictionary, Object};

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

/// **A field states its own `/DV` and its own `/V`**, and the first goes with the second only where that is
/// the signature: one whose signature is its widget's and that itself says something else is not signed.
#[test]
fn a_default_value_goes_with_no_value_but_a_signature() {
    let [catalog, page] = listing("6 0 R", "7 0 R");
    let [_, before] = listing("", "");
    let widget = format!(
        "<< /Type /Annot /Subtype /Widget /Parent 6 0 R /F 132 /P 3 0 R /Rect [0 0 9 9] {SIGNS} >>"
    );
    let with = |entries: &str| {
        let field = format!("<< /FT /Sig /T (Second) /Kids [7 0 R] {entries} >>");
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
    };
    is_signing(&with(""));
    for entries in [
        "/V (Paid) /DV (Paid)",
        "/V (Paid)",
        "/V << /Paid true >> /DV << /Paid true >>",
        "/V 3 0 R /DV 3 0 R",
    ] {
        is_refused(&with(entries));
    }
}

/// **A signature is the value of the field it is written in and of no field below it.** Table 226's `/V`
/// is inheritable, so a field under a signed one that states no value of its own would have it as well.
#[test]
fn a_signature_is_not_the_value_of_a_field_below() {
    let [catalog, page] = listing("6 0 R", "7 0 R");
    let field = |more: &str| format!("<< /FT /Sig /T (a) /Kids [7 0 R] {more} >>");
    let below = |more: &str| {
        format!(
            "<< /Type /Annot /Subtype /Widget /Parent 6 0 R /P 3 0 R /F 132 /Rect [0 0 9 9] {more} >>"
        )
    };
    let signed_above = |under: &str, more: &str| {
        let bytes = signed_with_page(&catalog, &page, &[&field(""), &below(under)]);
        after(
            bytes,
            &[
                (6, field(&format!("/V 8 0 R {more}")).as_str()),
                (8, SECOND_VALUE),
            ],
        )
    };
    // Its own widget has no name, and takes nothing by another's.
    is_signing(&signed_above("", ""));
    for under in ["/FT /Tx /T (name)", "/T (name)"] {
        is_refused(&signed_above(under, ""));
        is_refused(&signed_above(under, "/DV 8 0 R"));
    }
    // A time-stamp is a signature's value too, and no store's data where a field below takes it.
    let bytes = signed_with_page(&catalog, &page, &[&field(""), &below("/T (name)")]);
    is_refused(&after(
        bytes,
        &[(6, field("/V 8 0 R").as_str()), (8, TIMESTAMP)],
    ));
    // Nor where the update adds both and neither of them shows.
    let [_, before] = listing("", "");
    let (above, unseen) = (
        field("/V 8 0 R"),
        "<< /Type /Annot /Subtype /Widget /Parent 6 0 R /P 3 0 R /T (name) /Rect [0 0 0 0] >>",
    );
    is_refused(&after(
        signed_with_page(CATALOG, &before, &[]),
        &[
            (1, catalog.as_str()),
            (3, page.as_str()),
            (6, above.as_str()),
            (7, unseen),
            (8, TIMESTAMP),
        ],
    ));
    // One that states its value has it still.
    is_signing(&signed_above("/FT /Tx /T (name) /V (Ada)", ""));

    // The same of a signature where the update adds both.
    let (above, under) = (field("/V 8 0 R"), below("/T (name) /AP << /N 9 0 R >>"));
    is_refused(&after(
        signed_with_page(CATALOG, &before, &[]),
        &[
            (1, catalog.as_str()),
            (3, page.as_str()),
            (6, above.as_str()),
            (7, under.as_str()),
            (8, SECOND_VALUE),
            (9, SEAL),
            (10, DRAWN),
        ],
    ));
}

/// **The signature of one field is written as the default value of no other**: a field signed before, or
/// a text field, would be reset to it.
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
    is_signing(&added("/ABCD_Seal ()", &[]));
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
    // An entry of a table is none of nobody's, on a field that waited as on one that is added, though a
    // signing may write it with something in it.
    for entry in [
        "/Lock ()",
        "/SV ()",
        "/Lang ()",
        "/Ff ()",
        "/TU ()",
        "/Contents ()",
        "/DA ()",
    ] {
        let [no_change, filling, _] = LEVELS;
        refused(&waiting("", entry, &[]), no_change);
        refused(&waiting("", entry, &[]), filling);
    }
    is_refused(&waiting("", "/Lock ()", &[]));
    // An entry that held something and is emptied has changed.
    is_refused(&waiting("/ImgSrc (paid.png)", "/ImgSrc ()", &[]));
}

/// The same of every entry a table gives a widget or a field, and of the one Adobe's supplement adds: the
/// list here is read from the tables themselves.
#[test]
fn an_entry_of_a_table_is_never_nobodys() {
    let of_the_tables = [
        // Table 166, every annotation.
        "Type Subtype Rect Contents P NM M F AP AS Border C StructParent OC AF ca CA BM Lang",
        // Table 191, a widget; and Adobe's Supplement to ISO 32000, ExtensionLevel 3, for a barcode's.
        "Subtype H MK A AA BS Parent PMD",
        // Table 226, every field.
        "FT Parent Kids T TU TM Ff V DV AA",
        // Table 228, variable text; Tables 230, 232, 234 and 235, a button, a text, a choice, a signature.
        "DA Q DS RV Opt MaxLen TI I Lock SV",
    ];
    let dict = Dictionary::default();
    let empty = Object::String(Vec::new().into());
    for key in of_the_tables.iter().flat_map(|table| table.split(' ')) {
        assert!(
            !goes_with_the_signature(&dict, key.as_bytes(), &empty),
            "/{key}"
        );
    }
    assert!(goes_with_the_signature(&dict, b"ImgSrc", &empty));
}

/// **A widget that gains an empty name is a field of its own**: "A field dictionary that does not have a
/// partial field name ( T entry) of its own shall not be considered a field but simply a Widget
/// annotation" (§12.7.4.2).
#[test]
fn a_widget_does_not_become_a_field_as_it_is_signed() {
    let [catalog, page] = listing("6 0 R", "7 0 R");
    let field = |more: &str| format!("<< /FT /Sig /T (Second) /Kids [7 0 R] {more} >>");
    let widget = |more: &str| {
        format!(
            "<< /Type /Annot /Subtype /Widget /Parent 6 0 R /P 3 0 R /F 132 /Rect [0 0 9 9] {more} >>"
        )
    };
    let with = |more: &str| {
        let bytes = signed_with_page(&catalog, &page, &[&field(""), &widget("")]);
        after(
            bytes,
            &[
                (6, field("/V 8 0 R").as_str()),
                (7, widget(&format!("/AP << /N 9 0 R >> {more}")).as_str()),
                (8, SECOND_VALUE),
                (9, SEAL),
                (10, DRAWN),
            ],
        )
    };
    is_signing(&with(""));
    is_refused(&with("/T ()"));
}

/// **One signature in two fields, each with a seal, is one signature at two places**, and the report
/// says that and not that it has no name for the change. ISO 32000-2 §12.7.5.5: "If more than one
/// location is associated with a signature, the meaning can become ambiguous."
#[test]
fn one_signature_with_two_seals_is_named_as_that() {
    let field = |name: &str| merged(SIGNS).replace("(Second)", name);
    let (first, second) = (field("(a)"), field("(b)"));
    let [catalog, both] = listing("6 0 R 7 0 R", "6 0 R 7 0 R");
    let [_, one] = listing("", "6 0 R");
    let [_, before] = listing("", "");
    let with = |page: &str, first: &str, second: &str| {
        after(
            signed_with_page(CATALOG, &before, &[]),
            &[
                (1, catalog.as_str()),
                (3, page),
                (6, first),
                (7, second),
                (8, SECOND_VALUE),
                (9, SEAL),
                (10, DRAWN),
            ],
        )
    };
    let of_kind = |comparison: &Comparison, wanted: Kind| -> Vec<u32> {
        let kinds = comparison.kinds();
        let of_it = kinds.iter().filter(|(kind, _)| *kind == wanted);
        of_it
            .flat_map(|(_, objects)| objects.named().to_vec())
            .collect()
    };
    // The signature with them, so that nothing calls it one applied.
    let twice = with(&both, &first, &second);
    is_refused(&twice);
    assert_eq!(of_kind(&twice, Kind::SignatureAtTwoPlaces), [6, 7, 8]);
    assert_eq!(of_kind(&twice, Kind::Signing), []);
    // What the seals draw is told as that.
    assert_eq!(of_kind(&twice, Kind::FieldAppearance), [9, 10]);

    // One that no page lists stands nowhere, and one place is not two. It is refused without that name.
    let at_one = with(&one, &first, &second);
    is_refused(&at_one);
    assert_eq!(of_kind(&at_one, Kind::SignatureAtTwoPlaces), []);
    // So does a field that states an appearance beside its one widget.
    let field = format!("<< /FT /Sig /T (Second) /Kids [6 0 R] {SIGNS} >>");
    let widget = merged("/Parent 7 0 R /AP << /N 9 0 R >>").replace("/FT /Sig /T (Second)", "");
    let above = with(&one, &widget, &field);
    is_refused(&above);
    assert_eq!(of_kind(&above, Kind::SignatureAtTwoPlaces), []);
}

/// **The form's flags describe signatures and apply none.** ISO 32000-2 Table 257 permits "filling in
/// forms, instantiating page templates, and signing; other changes shall invalidate the signature". An
/// update that writes Table 225's flags and signs nothing is none of the three, though what the flags
/// say was so already: the document has a signature field, and a signature a full save would break.
#[test]
fn flags_that_no_signature_accounts_for_are_named_and_are_no_signing() {
    let named = |comparison: &Comparison, wanted: Kind| -> Vec<u32> {
        comparison
            .kinds()
            .iter()
            .filter(|(kind, _)| *kind == wanted)
            .flat_map(|(_, objects)| objects.named.iter().copied())
            .collect()
    };
    let form = |more: &str| format!("<< /Fields [5 0 R 7 0 R] {more} >>");
    let [catalog, page] = listing("", "7 0 R");
    let apart = catalog.replace("<< /Fields [5 0 R ] /SigFlags 3 >>", "6 0 R");
    assert_ne!(apart, catalog);
    let update = |was: &str, now: &str, others: &[(u32, &str)]| {
        let now = form(now);
        let mut objects = vec![(6, now.as_str())];
        objects.extend_from_slice(others);
        let signed = signed_with_page(&apart, &page, &[&form(was), &merged("")]);
        after(signed, &objects)
    };
    let field = merged(SIGNS);
    let signs = [
        (7, field.as_str()),
        (8, SECOND_VALUE),
        (9, SEAL),
        (10, DRAWN),
    ];
    for (was, now) in [
        ("", "/SigFlags 3"),
        ("", "/SigFlags 1"),
        ("/SigFlags 1", "/SigFlags 3"),
        ("/SigFlags 3", "/SigFlags 1"),
        ("/SigFlags 3", ""),
        ("/SigFlags 3", "/SigFlags 7"),
    ] {
        let alone = update(was, now, &[]);
        is_refused(&alone);
        assert_eq!(named(&alone, Kind::SignatureFlags), [6], "{was} to {now}");
        assert_eq!(named(&alone, Kind::Signing), [], "{was} to {now}");
    }
    // The same in the catalog, where the form is written there.
    let inline = catalog.replace(" /SigFlags 3", "");
    let direct = after(
        signed_with_page(&inline, &page, &[]),
        &[(1, catalog.as_str())],
    );
    is_refused(&direct);
    assert_eq!(named(&direct, Kind::SignatureFlags), [1]);
    // A signature accounts for flags gained, and for none lost.
    let signed = update("", "/SigFlags 3", &signs);
    is_signing(&signed);
    assert_eq!(named(&signed, Kind::SignatureFlags), []);
    let lost = update("/SigFlags 3", "/SigFlags 1", &signs);
    is_refused(&lost);
    assert_eq!(named(&lost, Kind::SignatureFlags), [6]);
    // The name covers the flags and nothing that is written beside them.
    for beside in [
        "/NeedAppearances true",
        "/DA (/Helv 0 Tf 1 g)",
        "/Q 2",
        "/XFA 11 0 R",
        "/Paid (yes)",
    ] {
        let more = update("", &format!("/SigFlags 3 {beside}"), &[(11, DRAWN)]);
        is_refused(&more);
        assert_eq!(named(&more, Kind::SignatureFlags), [], "{beside}");
    }
    // Nor does it take in an object the flags name.
    let by_number = update("", "/SigFlags 11 0 R", &[(11, DRAWN)]);
    is_refused(&by_number);
    assert_eq!(named(&by_number, Kind::SignatureFlags), [6]);
    assert_eq!(named(&by_number, Kind::Unclassified), [11]);
}

//! What is in the file and hangs nowhere in the document, and what only seems to be named by it
//! (ISO 32000-2 §7.7.1, ADR 9957).

use super::what_a_change_was::{LEVELS, SECOND_VALUE, after, compared, permitted, refused};
use super::*;

/// Validation data: a stream no page shows.
const STREAM: &str = "<< /Length 0 >>\nstream\n\nendstream";

/// The catalog with a store that is object `store`.
fn with_the_store(store: u32) -> String {
    CATALOG.replace("/AcroForm", &format!("/DSS {store} 0 R /AcroForm"))
}

/// **A store a later update replaced is no change to the document, and no other use of what both
/// stores hold.** A file kept for long gains a store again and again, and each update writes a new
/// dictionary that names the old data and more. The old dictionary stays in the file.
#[test]
fn a_store_renewed_leaves_the_old_one_out_of_the_document() {
    let mut bytes = signed_file(&[]);
    let old = "<< /Certs [7 0 R] /VRI << /00 << /Cert [7 0 R] >> >> >>";
    let (first, second) = (with_the_store(6), with_the_store(8));
    update(&mut bytes, &[(1, &first), (6, old), (7, STREAM)], &[], 1);
    let new = "<< /Certs [7 0 R 9 0 R] >>";
    update(&mut bytes, &[(1, &second), (8, new), (9, STREAM)], &[], 1);
    let comparison = compared(bytes);
    assert_eq!(
        detail(&comparison, Modification::None),
        [
            "1 ValidationMaterial Disregarded",
            "6 OutsideTheDocument Disregarded",
            "7 ValidationMaterial Disregarded",
            "8 ValidationMaterial Disregarded",
            "9 ValidationMaterial Disregarded",
        ]
    );
    for level in LEVELS {
        permitted(&comparison, level);
    }
}

/// An annotation nothing hangs on a page is in no document, and changes none.
#[test]
fn an_annotation_no_page_names_is_no_change() {
    let note = "<< /Type /Annot /Subtype /Text /Rect [1 1 6 6] /Popup 7 0 R >>";
    let popup = "<< /Type /Annot /Subtype /Popup /Rect [1 1 6 6] /Parent 6 0 R >>";
    let comparison = after(signed_file(&[]), &[(6, note), (7, popup)]);
    assert_eq!(
        detail(&comparison, Modification::None),
        [
            "6 OutsideTheDocument Permitted",
            "7 OutsideTheDocument Permitted"
        ]
    );
}

/// A page is found by what it says of itself where the tree yields none, so one that hangs nowhere
/// is still a page added.
#[test]
fn a_page_no_tree_names_is_a_change_all_the_same() {
    let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 90 90] >>";
    let comparison = after(signed_file(&[]), &[(6, page)]);
    for level in LEVELS {
        refused(&comparison, level);
    }
}

/// What an object the signed file held and used nowhere names is the document's once an update
/// uses that object: the way there leads through one that did not change.
#[test]
fn what_an_unused_object_names_is_reached_with_it() {
    let signed = signed_file(&["<< /Inner 50 0 R >>"]);
    let catalog = CATALOG.replace("/AcroForm", "/Outlines 6 0 R /AcroForm");
    let note = "<< /Type /Annot /Subtype /Text /Rect [1 1 6 6] >>";
    let hung = after(signed.clone(), &[(1, &catalog), (50, note)]);
    assert_eq!(
        detail(&hung, Modification::FormFillingAndAnnotation),
        ["1 Unclassified NotPermitted", "50 Annotation Permitted"]
    );
    let unused = after(signed, &[(50, note)]);
    assert_eq!(
        detail(&unused, Modification::None),
        ["50 OutsideTheDocument Permitted"]
    );
}

/// **The page an annotation says it is on is named by nothing but a page.** A producer that takes
/// pages out leaves widgets whose `/P` is undefined, and the next signer's program gives that
/// number to its field. The number awaited by anything else as well is a change to that.
#[test]
fn a_field_under_the_number_of_a_page_taken_out_is_a_field() {
    let widget = "<< /FT /Tx /T (kept) /Type /Annot /Subtype /Widget /Rect [1 1 6 6] /P 50 0 R >>";
    let catalog = |fields: &str, more: &str| {
        CATALOG
            .replace("[5 0 R]", fields)
            .replace("/AcroForm", &format!("{more} /AcroForm"))
    };
    let field = "<< /FT /Sig /T (b) /V 51 0 R >>";
    let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 90 90] >>";
    let with = |more: &str, added: &[(u32, &str)]| {
        let before = catalog("[5 0 R 6 0 R]", more);
        let now = catalog("[5 0 R 6 0 R 50 0 R]", more);
        let mut objects = vec![(1, &*now)];
        objects.extend_from_slice(added);
        after(signed_file_under(&before, &[widget]), &objects)
    };
    let signed = [(50, field), (51, SECOND_VALUE)];
    permitted(&with("", &signed), Modification::FormFilling);
    // The element of a structure tree names its page in the same way.
    let element = "/StructTreeRoot << /K << /S /P /Pg 50 0 R >> >>";
    permitted(&with(element, &signed), Modification::FormFilling);
    refused(
        &with("/Outlines 50 0 R", &signed),
        Modification::FormFilling,
    );
    refused(
        &with("", &[(50, page)]),
        Modification::FormFillingAndAnnotation,
    );
}

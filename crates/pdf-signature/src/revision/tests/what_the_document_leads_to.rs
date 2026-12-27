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

/// **What a signed entry names as its page is named by the document** (review 3390 C01): an object an
/// update defines under that number was not held by a store, and did not leave with one. Nothing in the
/// update need name it, so it is the object itself that has to be judged.
#[test]
fn an_object_a_signed_entry_names_as_its_page_is_not_outside_the_document() {
    let widget = "<< /FT /Tx /T (kept) /Type /Annot /Subtype /Widget /Rect [1 1 6 6] /P 50 0 R >>";
    let of_the_widget = CATALOG.replace("[5 0 R]", "[5 0 R 6 0 R]");
    let of_an_element = CATALOG.replace("/AcroForm", "/StructTreeRoot 6 0 R /AcroForm");
    let tree = "<< /Type /StructTreeRoot /K << /S /P /Pg 50 0 R >> >>";
    let page = "<< /Type 51 0 R /Parent 2 0 R /MediaBox [0 0 90 90] >>";
    let note = "<< /Note (x) /More 51 0 R >>";
    for (catalog, extra) in [(&of_the_widget, widget), (&of_an_element, tree)] {
        for objects in [
            vec![(50, "<< /Note (x) >>")],
            vec![(50, note), (51, "(y)")],
            vec![(50, page), (51, "/Page")],
        ] {
            let comparison = after(signed_file_under(catalog, &[extra]), &objects);
            for level in LEVELS {
                refused(&comparison, level);
            }
        }
        // A store given that number is one, and is the document's until another takes its place.
        let stored =
            |store: u32| catalog.replace("/AcroForm", &format!("/DSS {store} 0 R /AcroForm"));
        let (first, second) = (stored(50), stored(60));
        let store = "<< /Type /DSS /Certs [52 0 R] >>";
        let mut bytes = signed_file_under(catalog, &[extra]);
        update(
            &mut bytes,
            &[(1, &first), (50, store), (52, STREAM)],
            &[],
            1,
        );
        permitted(&compared(bytes.clone()), Modification::None);
        update(&mut bytes, &[(1, &second), (60, store)], &[], 1);
        let left = compared(bytes);
        for level in LEVELS {
            refused(&left, level);
        }
    }
}

/// A page says that it is one in a `/Type` that may be an object of its own (§7.3.10), and a reader that
/// looks for pages follows it.
#[test]
fn a_page_whose_type_is_its_own_object_is_a_change_as_well() {
    let page = "<< /Type 7 0 R /Parent 2 0 R /MediaBox [0 0 90 90] >>";
    let comparison = after(signed_file(&[]), &[(6, page), (7, "/Page")]);
    for level in LEVELS {
        refused(&comparison, level);
    }
}

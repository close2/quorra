//! What a tagged page states about the objects optional content skipped whole.
//!
//! ISO 32000-2 Table 93 says of a form's `/OC` that "[i]f it is determined to be invisible, the
//! entire form shall be skipped, as if there were no Do operator to invoke it", §8.11.3.1 skips a
//! `Do` inside a hidden section the same way, and §8.11.3.3 hides an annotation whose group is
//! off. Nothing such an object holds is interpreted, so `Interpretation::hidden_objects` is the
//! only statement the page makes about it — what a structure element whose content is there
//! needs, by §14.7.5.2's `/Stm` or §14.7.5.3's `/Obj`, to be told apart from one whose content is
//! on another page (ADR 7213).

#![expect(
    clippy::expect_used,
    reason = "test code: a fixture that does not open must fail loudly"
)]

use std::collections::BTreeSet;
use std::fmt::Write as _;

use pdf_model::Pages;
use pdf_model::content::interpret;
use pdf_syntax::{Document, ObjectId};

/// One page: `Shown` in a sequence of its own, then `content_after`, with three objects a group
/// the default configuration turns off may hide — the form `/Fm1` (object 13, no `/OC`, holding
/// a sequence of `Inner`), the form `/Fm2` (object 14, `/OC` naming the group) and a `Square`
/// annotation (object 15, `/OC` naming the group). `marked` states `/MarkInfo << /Marked true >>`.
fn page_of(content_after: &str, marked: bool) -> Vec<u8> {
    let content =
        format!("/P <</MCID 0>> BDC BT /F1 24 Tf 20 150 Td (Shown) Tj ET EMC {content_after}");
    let inner = "/P <</MCID 0>> BDC BT /F1 24 Tf 20 100 Td (Inner) Tj ET EMC";
    let square = "0 0 1 rg 0 0 50 50 re f";
    let mark_info = if marked {
        "/MarkInfo << /Marked true >>"
    } else {
        ""
    };
    let objects = [
        format!(
            "<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 7 0 R {mark_info} \
             /OCProperties << /OCGs [5 0 R] /D << /Order [5 0 R] /OFF [5 0 R] >> >> >>"
        ),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 600 200] /Contents 4 0 R \
         /Resources << /Font << /F1 6 0 R >> /Properties << /oc1 5 0 R >> \
         /XObject << /Fm1 13 0 R /Fm2 14 0 R >> >> /Annots [15 0 R] /StructParents 0 >>"
            .to_owned(),
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        ),
        "<< /Type /OCG /Name (parts) >>".to_owned(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"
            .to_owned(),
        "<< /Type /StructTreeRoot /K [8 0 R] >>".to_owned(),
        "<< /Type /StructElem /S /Sect /T (Chapter) /P 7 0 R /Pg 3 0 R \
         /K [9 0 R 10 0 R 11 0 R 12 0 R] >>"
            .to_owned(),
        "<< /Type /StructElem /S /P /P 8 0 R /Pg 3 0 R /K [0] >>".to_owned(),
        "<< /Type /StructElem /S /P /T (Inside a form) /P 8 0 R /Pg 3 0 R \
         /K << /Type /MCR /Stm 13 0 R /MCID 0 >> >>"
            .to_owned(),
        "<< /Type /StructElem /S /Figure /Alt (An object) /P 8 0 R /Pg 3 0 R \
         /K << /Type /OBJR /Obj 14 0 R >> >>"
            .to_owned(),
        "<< /Type /StructElem /S /Annot /Alt (A note) /P 8 0 R /Pg 3 0 R \
         /K << /Type /OBJR /Obj 15 0 R >> >>"
            .to_owned(),
        format!(
            "<< /Type /XObject /Subtype /Form /BBox [0 0 600 200] /StructParents 1 \
             /Resources << /Font << /F1 6 0 R >> >> /Length {} >>\nstream\n{inner}\nendstream",
            inner.len()
        ),
        format!(
            "<< /Type /XObject /Subtype /Form /BBox [0 0 50 50] /OC 5 0 R /StructParent 2 \
             /Length {} >>\nstream\n{square}\nendstream",
            square.len()
        ),
        "<< /Type /Annot /Subtype /Square /Rect [500 20 560 80] /OC 5 0 R /StructParent 3 \
         /P 3 0 R /AP << /N 16 0 R >> >>"
            .to_owned(),
        format!(
            "<< /Type /XObject /Subtype /Form /BBox [0 0 60 60] /Length {} >>\nstream\n{square}\nendstream",
            square.len()
        ),
    ];
    let mut pdf = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (number, object) in (1..).zip(&objects) {
        offsets.push(pdf.len());
        write!(pdf, "{number} 0 obj\n{object}\nendobj\n").expect("String write");
    }
    let xref = pdf.len();
    let size = objects.len().saturating_add(1);
    write!(pdf, "xref\n0 {size}\n0000000000 65535 f \n").expect("String write");
    for offset in offsets {
        writeln!(pdf, "{offset:010} 00000 n ").expect("String write");
    }
    write!(
        pdf,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n"
    )
    .expect("String write");
    pdf.into_bytes()
}

/// The page's `hidden_objects`, by object number.
fn hidden(bytes: Vec<u8>) -> BTreeSet<u32> {
    let document = Document::open(bytes).expect("the fixture opens");
    let pages = Pages::new(&document);
    let page = pages.get(0).expect("the page exists");
    interpret(&document, &page)
        .hidden_objects
        .iter()
        .map(|id: &ObjectId| id.number)
        .collect()
}

/// The three ways a tagged page skips an object whole are each stated: a form drawn inside a
/// hidden section (§8.11.3.1), a form whose own `/OC` is off (Table 93), and an annotation whose
/// `/OC` is off (§8.11.3.3).
#[test]
fn a_form_inside_a_hidden_section_a_hidden_form_and_a_hidden_annotation_are_stated() {
    let after = "/OC /oc1 BDC /Fm1 Do EMC q 1 0 0 1 300 100 cm /Fm2 Do Q";
    assert_eq!(hidden(page_of(after, true)), BTreeSet::from([13, 14, 15]));
}

/// A form drawn once shown and once hidden was shown, and what it drew is in `marked`: it is not
/// stated hidden, whichever order the two came in.
#[test]
fn a_form_the_page_also_draws_shown_is_not_hidden() {
    let shown_first = "/Fm1 Do /OC /oc1 BDC /Fm1 Do EMC";
    let shown_last = "/OC /oc1 BDC /Fm1 Do EMC /Fm1 Do";
    assert_eq!(hidden(page_of(shown_first, true)), BTreeSet::from([15]));
    assert_eq!(hidden(page_of(shown_last, true)), BTreeSet::from([15]));
}

/// The record exists for the structure tree, so a page whose document does not claim §14.8's rules
/// pays nothing for it.
#[test]
fn an_untagged_page_states_nothing() {
    let after = "/OC /oc1 BDC /Fm1 Do EMC q 1 0 0 1 300 100 cm /Fm2 Do Q";
    assert_eq!(hidden(page_of(after, false)), BTreeSet::new());
}

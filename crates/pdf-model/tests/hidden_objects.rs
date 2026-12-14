//! What a tagged page states about the objects optional content skipped whole.
//!
//! ISO 32000-2 Table 93 says of a form's `/OC` that "[i]f it is determined to be invisible, the
//! entire form shall be skipped, as if there were no Do operator to invoke it", §8.11.3.1 skips a
//! `Do` inside a hidden section the same way, and §8.11.3.3 hides an annotation whose group is
//! off. Nothing such an object holds is interpreted, so `Interpretation::hidden_objects` is the
//! only statement the page makes about it — what a structure element whose content is there
//! needs, by §14.7.5.2's `/Stm` or §14.7.5.3's `/Obj`, to be told apart from one whose content is
//! on another page (ADR 7213).
//!
//! A skipped form's own bytes still say what it would have invoked and marked: a `Do` operand is a
//! name its resources resolve (§7.8.3), and a `BDC`'s `/MCID` is in its property list (§14.6.2).
//! §14.7.5.3 lets a structure element name a form "directly or indirectly referenced by a page
//! description", so the forms a skipped form reaches are stated hidden too, and the identifiers
//! they carry are stated beside them (ADR 7286).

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
    assemble(&objects)
}

/// A file of `objects`, numbered from 1, with its cross-reference table and trailer.
fn assemble(objects: &[String]) -> Vec<u8> {
    let mut pdf = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (number, object) in (1..).zip(objects) {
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
/// `/OC` is off (§8.11.3.3), with the appearance stream it would have drawn.
#[test]
fn a_form_inside_a_hidden_section_a_hidden_form_and_a_hidden_annotation_are_stated() {
    let after = "/OC /oc1 BDC /Fm1 Do EMC q 1 0 0 1 300 100 cm /Fm2 Do Q";
    // The annotation's appearance stream (object 16) with it: nothing of the annotation was drawn,
    // and a marked-content reference's `/Stm` may name the stream (ADR 7349).
    assert_eq!(
        hidden(page_of(after, true)),
        BTreeSet::from([13, 14, 15, 16])
    );
}

/// A form drawn once shown and once hidden was shown, and what it drew is in `marked`: it is not
/// stated hidden, whichever order the two came in.
#[test]
fn a_form_the_page_also_draws_shown_is_not_hidden() {
    let shown_first = "/Fm1 Do /OC /oc1 BDC /Fm1 Do EMC";
    let shown_last = "/OC /oc1 BDC /Fm1 Do EMC /Fm1 Do";
    assert_eq!(hidden(page_of(shown_first, true)), BTreeSet::from([15, 16]));
    assert_eq!(hidden(page_of(shown_last, true)), BTreeSet::from([15, 16]));
}

/// The record exists for the structure tree, so a page whose document does not claim §14.8's rules
/// pays nothing for it.
#[test]
fn an_untagged_page_states_nothing() {
    let after = "/OC /oc1 BDC /Fm1 Do EMC q 1 0 0 1 300 100 cm /Fm2 Do Q";
    assert_eq!(hidden(page_of(after, false)), BTreeSet::new());
}

/// One tagged page whose content is `content`, and four objects it may skip: `/Outer` (object 8, no
/// `/OC`) and `/Guarded` (object 13, `/OC` naming the group the default configuration turns off),
/// each invoking the form `/Deep` (object 9). `/Outer` also holds an inline image whose eight bytes
/// of data spell `/Trap Do` — `/Trap` (object 12) is in its resources and nothing else names it —
/// then `/MCID 3` inline and `/MCID 4` through `/Properties`, the image `/Img` (object 10) and a
/// name its resources do not define. `/Deep` carries `/MCID 7`.
fn nested_page(content: &str, marked: bool) -> Vec<u8> {
    let outer = "BI /W 8 /H 1 /CS /G /BPC 8 ID /Trap Do EI \
                 /P <</MCID 3>> BDC /Deep Do EMC /Span /mc BDC /Img Do EMC /Nothing Do";
    let deep = "/P <</MCID 7>> BDC BT /F1 24 Tf 20 100 Td (Deep) Tj ET EMC";
    let guarded = "/Deep Do";
    let mark_info = if marked {
        "/MarkInfo << /Marked true >>"
    } else {
        ""
    };
    let form = |extra: &str, body: &str| {
        format!(
            "<< /Type /XObject /Subtype /Form /BBox [0 0 600 200] {extra} /Length {} >>\n\
             stream\n{body}\nendstream",
            body.len()
        )
    };
    let objects = [
        format!(
            "<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 7 0 R {mark_info} \
             /OCProperties << /OCGs [5 0 R] /D << /Order [5 0 R] /OFF [5 0 R] >> >> >>"
        ),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 600 200] /Contents 4 0 R \
         /Resources << /Font << /F1 6 0 R >> /Properties << /oc1 5 0 R >> \
         /XObject << /Outer 8 0 R /Deep 9 0 R /Guarded 13 0 R >> >> /StructParents 0 >>"
            .to_owned(),
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        ),
        "<< /Type /OCG /Name (parts) >>".to_owned(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"
            .to_owned(),
        "<< /Type /StructTreeRoot /K [] >>".to_owned(),
        form(
            "/Resources << /Font << /F1 6 0 R >> /Properties << /mc 11 0 R >> \
             /XObject << /Deep 9 0 R /Img 10 0 R /Trap 12 0 R >> >>",
            outer,
        ),
        form("/Resources << /Font << /F1 6 0 R >> >>", deep),
        "<< /Type /XObject /Subtype /Image /Width 1 /Height 1 /ColorSpace /DeviceGray \
         /BitsPerComponent 8 /Length 1 >>\nstream\n\u{0}\nendstream"
            .to_owned(),
        "<< /MCID 4 >>".to_owned(),
        form("/Resources << >>", "0 0 10 10 re f"),
        form(
            "/OC 5 0 R /Resources << /XObject << /Deep 9 0 R >> >>",
            guarded,
        ),
    ];
    assemble(&objects)
}

/// The page's interpretation of `bytes`.
fn interpreted(bytes: Vec<u8>) -> pdf_model::Interpretation {
    let document = Document::open(bytes).expect("the fixture opens");
    let pages = Pages::new(&document);
    let page = pages.get(0).expect("the page exists");
    interpret(&document, &page)
}

/// The page's `hidden_identifiers`, by object number.
fn identifiers(interpretation: &pdf_model::Interpretation) -> Vec<(u32, Vec<i64>)> {
    interpretation
        .hidden_identifiers
        .iter()
        .map(|(form, identifiers)| (form.number, identifiers.iter().copied().collect()))
        .collect()
}

/// A form a skipped form invokes, and the image it invokes, are stated hidden: Table 93 skips the
/// whole of a form whose `/OC` is off, and §8.11.3.1 a `Do` inside a hidden section, so nothing
/// either would have invoked was drawn through it (ADR 7286). Both of the skipping routes are
/// read. The inline image's data is stepped over as the interpreter steps over it, so the `/Trap
/// Do` its samples spell is not met.
#[test]
fn what_a_skipped_form_invokes_is_stated_hidden_whichever_route_skipped_it() {
    let in_a_section = interpreted(nested_page("/OC /oc1 BDC /Outer Do EMC", true));
    let numbers: BTreeSet<u32> = in_a_section
        .hidden_objects
        .iter()
        .map(|id| id.number)
        .collect();
    assert_eq!(numbers, BTreeSet::from([8, 9, 10]));
    let guarded = interpreted(nested_page("/Guarded Do", true));
    let numbers: BTreeSet<u32> = guarded.hidden_objects.iter().map(|id| id.number).collect();
    assert_eq!(numbers, BTreeSet::from([9, 13]));
}

/// The identifiers a skipped form's `BDC`s carry are stated by form, inline and through
/// `/Properties` alike (§14.6.2), for each form the walk reached; a form that marks none is not
/// listed (ADR 7286).
#[test]
fn a_skipped_forms_identifiers_are_stated_by_form() {
    let page = interpreted(nested_page("/OC /oc1 BDC /Outer Do EMC", true));
    assert_eq!(identifiers(&page), [(8, vec![3, 4]), (9, vec![7])]);
}

/// A form the page draws elsewhere was shown, and what it holds is in `marked`, so neither record
/// states it — whichever came first.
#[test]
fn a_form_a_skipped_form_invokes_that_the_page_also_draws_is_not_hidden() {
    for content in [
        "/OC /oc1 BDC /Outer Do EMC /Deep Do",
        "/Deep Do /OC /oc1 BDC /Outer Do EMC",
    ] {
        let page = interpreted(nested_page(content, true));
        let numbers: BTreeSet<u32> = page.hidden_objects.iter().map(|id| id.number).collect();
        assert_eq!(numbers, BTreeSet::from([8, 10]), "{content}");
        assert_eq!(identifiers(&page), [(8, vec![3, 4])], "{content}");
        assert!(
            page.marked.iter().any(|span| span.mcid == 7),
            "the shown form's sequence was interpreted: {content}"
        );
    }
}

/// Reading a skipped form draws nothing and says nothing: the name its resources do not define is
/// not reported, because Table 93 skipped the `Do` that would have looked it up.
#[test]
fn a_skipped_form_is_read_without_a_report() {
    let page = interpreted(nested_page("/OC /oc1 BDC /Outer Do EMC", true));
    assert_eq!(page.unsupported, Vec::new());
    assert_eq!(page.repaired, Vec::<&pdf_syntax::RepairClass>::new());
    assert!(page.marked.is_empty(), "nothing it holds was interpreted");
}

/// An untagged page does not read a skipped form: the records exist for the structure tree.
#[test]
fn an_untagged_page_reads_no_skipped_form() {
    let page = interpreted(nested_page("/OC /oc1 BDC /Outer Do EMC", false));
    assert!(page.hidden_objects.is_empty());
    assert!(page.hidden_identifiers.is_empty());
}

/// A reading wanted for its marks first leaves the walk, as it leaves §14.9's element reads, and
/// says it did, so the readback is taken from a reading that asks (ADR 3285): the page drawn first
/// at launch and at a turn pays nothing for it. The skipped form itself is still stated.
#[test]
fn a_reading_that_draws_first_leaves_the_walk_and_says_so() {
    let document =
        Document::open(nested_page("/OC /oc1 BDC /Outer Do EMC", true)).expect("the fixture opens");
    let pages = Pages::new(&document);
    let page = pages.get(0).expect("the page exists");
    let mut drawing = pdf_model::view::ViewState::of(&document);
    assert!(drawing.set_structure_deferred(true));
    let drawn = pdf_model::content::interpret_with(&document, &page, &drawing);
    assert!(drawn.structure_deferred, "the walk was left, and said so");
    let numbers: BTreeSet<u32> = drawn.hidden_objects.iter().map(|id| id.number).collect();
    assert_eq!(numbers, BTreeSet::from([8]));
    assert!(drawn.hidden_identifiers.is_empty());
}

/// One tagged page with two `Square` annotations a group the default configuration turns off
/// hides, each drawing nothing on the page itself: object 8 states `/OC` and its normal appearance
/// is object 9, whose sequence carries `/MCID 2` and which invokes the form `/Inner` (object 10,
/// `/MCID 0`); object 11 states no `/OC`, and its normal appearance, object 12, states it instead and
/// invokes the form `/Other` (object 13, `/MCID 1`). `/Inner` is also in the page's resources, so
/// `content` may draw it.
fn annotated_page(content: &str, marked: bool) -> Vec<u8> {
    let appearance = "/P <</MCID 2>> BDC 0 0 1 rg 0 0 50 50 re f EMC /Inner Do";
    let inner = "/P <</MCID 0>> BDC BT /F1 24 Tf 20 100 Td (Inner) Tj ET EMC";
    let other_appearance = "/Other Do";
    let other = "/P <</MCID 1>> BDC BT /F1 24 Tf 20 50 Td (Other) Tj ET EMC";
    let mark_info = if marked {
        "/MarkInfo << /Marked true >>"
    } else {
        ""
    };
    let form = |extra: &str, body: &str| {
        format!(
            "<< /Type /XObject /Subtype /Form /BBox [0 0 600 200] {extra} /Length {} >>\n\
             stream\n{body}\nendstream",
            body.len()
        )
    };
    let objects = [
        format!(
            "<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 7 0 R {mark_info} \
             /OCProperties << /OCGs [5 0 R] /D << /Order [5 0 R] /OFF [5 0 R] >> >> >>"
        ),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 600 200] /Contents 4 0 R \
         /Resources << /Font << /F1 6 0 R >> /XObject << /Inner 10 0 R >> >> \
         /Annots [8 0 R 11 0 R] /StructParents 0 >>"
            .to_owned(),
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        ),
        "<< /Type /OCG /Name (parts) >>".to_owned(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"
            .to_owned(),
        "<< /Type /StructTreeRoot /K [] >>".to_owned(),
        "<< /Type /Annot /Subtype /Square /Rect [500 20 560 80] /OC 5 0 R /P 3 0 R \
         /AP << /N 9 0 R >> >>"
            .to_owned(),
        form(
            "/Resources << /Font << /F1 6 0 R >> /XObject << /Inner 10 0 R >> >>",
            appearance,
        ),
        form("/Resources << /Font << /F1 6 0 R >> >>", inner),
        "<< /Type /Annot /Subtype /Square /Rect [400 20 460 80] /P 3 0 R /AP << /N 12 0 R >> >>"
            .to_owned(),
        form(
            "/OC 5 0 R /Resources << /XObject << /Other 13 0 R >> >>",
            other_appearance,
        ),
        form("/Resources << /Font << /F1 6 0 R >> >>", other),
    ];
    assemble(&objects)
}

/// What a hidden annotation's appearance stream invokes is stated hidden, and the identifiers it
/// and those forms carry are stated by form, whichever route hid it: §8.11.3.3's `/OC` on the
/// annotation, or Table 93's on the appearance stream, which §12.5.5 makes a form. §14.7.5.3 names
/// an `XObject` "directly or indirectly referenced by a page description or an annotation" as a
/// content item, so a structure element may name either form (ADR 7349). Nothing is reported.
#[test]
fn what_a_hidden_appearance_stream_invokes_is_stated_hidden_whichever_route_hid_it() {
    let page = interpreted(annotated_page("", true));
    let numbers: BTreeSet<u32> = page.hidden_objects.iter().map(|id| id.number).collect();
    assert_eq!(numbers, BTreeSet::from([8, 9, 10, 11, 12, 13]));
    assert_eq!(
        identifiers(&page),
        [(9, vec![2]), (10, vec![0]), (13, vec![1])]
    );
    assert_eq!(page.unsupported, Vec::new());
    assert!(page.marked.is_empty(), "nothing it holds was interpreted");
}

/// A form a hidden appearance stream invokes that the page draws was shown, so neither record
/// states it.
#[test]
fn a_form_a_hidden_appearance_invokes_that_the_page_draws_is_not_hidden() {
    let page = interpreted(annotated_page("/Inner Do", true));
    let numbers: BTreeSet<u32> = page.hidden_objects.iter().map(|id| id.number).collect();
    assert_eq!(numbers, BTreeSet::from([8, 9, 11, 12, 13]));
    assert_eq!(identifiers(&page), [(9, vec![2]), (13, vec![1])]);
}

/// The appearance walk is the skipped-form walk's, so it keeps its conditions: an untagged page
/// reads nothing, and a reading that draws first leaves it and says so (ADR 3285). Which appearance
/// a hidden annotation would have drawn is part of what that reading leaves; the annotation itself
/// and an appearance stream whose own `/OC` is off are still stated.
#[test]
fn a_hidden_appearance_is_read_only_where_the_structure_asks() {
    let untagged = interpreted(annotated_page("", false));
    assert!(untagged.hidden_objects.is_empty());
    assert!(untagged.hidden_identifiers.is_empty());
    let document = Document::open(annotated_page("", true)).expect("the fixture opens");
    let pages = Pages::new(&document);
    let page = pages.get(0).expect("the page exists");
    let mut drawing = pdf_model::view::ViewState::of(&document);
    assert!(drawing.set_structure_deferred(true));
    let drawn = pdf_model::content::interpret_with(&document, &page, &drawing);
    assert!(drawn.structure_deferred, "the walk was left, and said so");
    let numbers: BTreeSet<u32> = drawn.hidden_objects.iter().map(|id| id.number).collect();
    assert_eq!(numbers, BTreeSet::from([8, 11, 12]));
    assert!(drawn.hidden_identifiers.is_empty());
}

//! `pdf_model::repair`'s classes reach the document's one channel where the reader makes them,
//! for a viewer as much as for a validator (ADR 3477, ADR 3541).
//!
//! Each fixture is one page whose single departure is the one named, beside a twin that states
//! the same page as ISO 32000-2 asks; the twin logs nothing, the damaged page logs its class at
//! the site the class belongs to.
#![expect(
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    reason = "test code: a fixture that does not open should fail loudly, and every offset is a \
              few hundred bytes into a file built here"
)]

use std::fmt::Write as _;

use pdf_model::repair;
use pdf_model::{Pages, content};
use pdf_syntax::{Document, ObjectId, RepairClass, Site};

/// A whole file from object bodies, numbered from 1, with an exact cross-reference table.
fn file(objects: &[String]) -> Document {
    let mut bytes: Vec<u8> = b"%PDF-1.7\n%\xe2\xe3\xcf\xd3\n".to_vec();
    let mut offsets = Vec::with_capacity(objects.len());
    for (index, body) in objects.iter().enumerate() {
        offsets.push(bytes.len());
        bytes.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", index + 1).as_bytes());
    }
    let xref = bytes.len();
    let size = objects.len() + 1;
    let mut table = format!("xref\n0 {size}\n0000000000 65535 f \n");
    for offset in offsets {
        let _ = writeln!(table, "{offset:010} 00000 n ");
    }
    let _ = write!(
        table,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n"
    );
    bytes.extend_from_slice(table.as_bytes());
    Document::open(bytes).expect("the fixture opens")
}

/// One page, its dictionary carrying `extra` and its content stream `operators`.
fn page(operators: &str, extra: &str) -> Document {
    file(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Contents 4 0 R \
             /Resources << >> {extra} >>"
        ),
        format!(
            "<< /Length {} >>\nstream\n{operators}\nendstream",
            operators.len()
        ),
    ])
}

const PAGE: ObjectId = ObjectId::new(3, 0);

/// The page read and drawn, and the classes its document logged, with their sites.
fn logged(document: &Document) -> Vec<(&'static str, Site)> {
    let pages = Pages::new(document);
    let page = pages.get(0).expect("the page is read");
    let _ = content::interpret(document, &page);
    document
        .repairs()
        .into_iter()
        .map(|repair| (repair.class.name, repair.at))
        .collect()
}

fn has(document: &Document, class: &RepairClass, at: Site) {
    let log = logged(document);
    assert!(
        log.contains(&(class.name, at)),
        "{} at {at:?} is in the log, which holds {log:?}",
        class.name
    );
}

/// The page drawn, and whether its own report — the one the viewer words for the person reading
/// — says the repair `class` (review 2194's T05, ADR 6213): a tolerance the validator hears of
/// and the reader does not is the silence trap 5 names.
fn said(document: &Document, class: &RepairClass) {
    let pages = Pages::new(document);
    let page = pages.get(0).expect("the page is read");
    let interpretation = content::interpret(document, &page);
    assert!(
        interpretation.repaired.contains(&class),
        "{} is said in the page's report, which holds {:?}",
        class.name,
        interpretation.repaired
    );
}

/// A page stating every entry as Table 31 asks needs no repair.
#[test]
fn a_well_formed_page_logs_nothing() {
    assert_eq!(logged(&page("0 0 m 1 1 l S", "")), []);
}

/// Table 86: what `Do` finds "shall be a stream whose Type entry, if present, is `XObject`", and the
/// effect of the operator depends on the `/Subtype`, so the form is drawn and the entry is said.
#[test]
fn an_external_object_of_another_type_is_drawn_and_said() {
    let form = |stated: &str| {
        let content = "0 0 5 5 re f";
        file(&[
            "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Contents 4 0 R \
             /Resources << /XObject << /X 5 0 R >> >> >>"
                .to_owned(),
            "<< /Length 5 >>\nstream\n/X Do\nendstream".to_owned(),
            format!(
                "<< {stated} /Subtype /Form /BBox [0 0 10 10] /Length {} >>\nstream\n{content}\n\
                 endstream",
                content.len()
            ),
        ])
    };
    said(&form("/Type /Font"), &repair::XOBJECT_TYPE_WRONG);
    for stated in ["/Type /XObject", ""] {
        assert_eq!(logged(&form(stated)), [], "{stated:?}");
    }
}

/// Table 31: `/Rotate` "shall be a multiple of 90".
#[test]
fn a_rotation_of_forty_five_is_logged_at_the_page() {
    has(
        &page("0 0 m 1 1 l S", "/Rotate 45"),
        &repair::ROTATE_NOT_A_MULTIPLE_OF_NINETY,
        Site::Object(PAGE),
    );
}

/// §7.3.3: "A real number shall not be present when an integer is expected." The clause binds the
/// writer; a reader takes `90.0` for the 90 it spells and logs it (`doc/questions/A31`, `A39`). A
/// value between two integers names neither, so `90.5` turns nothing and is logged as before.
#[test]
fn a_rotation_written_as_a_real_turns_the_page_and_is_logged() {
    let turned = |entry: &str| {
        let document = page("0 0 m 1 1 l S", entry);
        let rotate = Pages::new(&document)
            .get(0)
            .expect("the page is read")
            .rotate;
        (rotate, document)
    };
    let (rotate, document) = turned("/Rotate 90.0");
    assert_eq!(rotate, 90);
    let at = Site::Object(PAGE);
    has(
        &document,
        &pdf_syntax::repair::INTEGER_WRITTEN_AS_A_REAL,
        at,
    );
    assert!(!logged(&document).contains(&(repair::ROTATE_NOT_AN_INTEGER.name, at)));

    let (rotate, document) = turned("/Rotate 90.5");
    assert_eq!(rotate, 0);
    has(&document, &repair::ROTATE_NOT_AN_INTEGER, at);
    assert!(!logged(&document).contains(&(pdf_syntax::repair::INTEGER_WRITTEN_AS_A_REAL.name, at)));

    let (rotate, document) = turned("/Rotate 90");
    assert_eq!(rotate, 90);
    assert_eq!(logged(&document), []);
}

/// §7.3.3, over the entries that decide what a page shows: the page written with integers and the
/// same page with each of them written as a real, `1` as `1.0`, are one display list, and the second
/// logs what it needed (`doc/questions/A31`, ADR 9716).
#[test]
fn a_page_whose_integers_are_written_as_reals_is_the_same_page() {
    // `#` stands after every integer entry's value, and is dropped or becomes `.0`.
    let written = |after: &str| {
        let whole = |body: &str| body.replace('#', after);
        let stream = |entries: &str, data: &str| {
            format!(
                "<< {} /Length {} >>\nstream\n{data}\nendstream",
                whole(entries),
                data.len()
            )
        };
        let content = "/GS gs 0 0 m 5 5 l S /Tile cs /Tile scn 0 0 4 4 re f /Shade sh \
                       q 4 0 0 4 0 0 cm /Im Do Q q 4 0 0 4 5 5 cm /Keyed Do Q \
                       BT /F1 4 Tf 1 1 Td (AB) Tj /F3 4 Tf (a) Tj ET"
            .replace("/Tile cs", "/Pattern cs");
        file(&[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [14 0 R] >> >>".to_owned(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
            whole(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Contents 4 0 R /Rotate 90# \
                 /Annots [13 0 R 14 0 R] /Resources << /ExtGState << /GS 5 0 R >> \
                 /Pattern << /Tile 6 0 R >> /Shading << /Shade 7 0 R >> \
                 /XObject << /Im 8 0 R /Keyed 9 0 R >> /Font << /F1 10 0 R /F3 11 0 R >> >> >>",
            ),
            stream("", &content),
            whole("<< /LC 1# /LJ 2# /OPM 1# /OP true >>"),
            stream(
                "/PatternType 1# /PaintType 1# /TilingType 2# /BBox [0 0 2 2] /XStep 2 /YStep 2 \
                 /Resources << >>",
                "1 0 0 rg 0 0 1 1 re f",
            ),
            whole(
                "<< /ShadingType 2# /ColorSpace [/Indexed /DeviceRGB 1# <FF000000FF00>] \
                 /Coords [0 0 10 0] >>",
            )
            .replace("[/Indexed /DeviceRGB 1.0 <FF000000FF00>]", "/DeviceGray")
            .replace("[/Indexed /DeviceRGB 1 <FF000000FF00>]", "/DeviceGray")
            .replace(
                ">>",
                &whole("/Function << /FunctionType 2# /Domain [0 1] /C0 [0] /C1 [1] /N 1 >> >>"),
            ),
            stream(
                "/Type /XObject /Subtype /Image /Width 2 /Height 1 /BitsPerComponent 8# \
                 /ColorSpace [/Indexed /DeviceRGB 1# <FF000000FF00>] /Filter [/ASCIIHexDecode \
                 /LZWDecode] /DecodeParms [null << /Predictor 1# /EarlyChange 1# >>]",
                "800000500808>",
            ),
            stream(
                "/Type /XObject /Subtype /Image /Width 2 /Height 1 /BitsPerComponent 8# \
                 /ColorSpace /DeviceGray /Mask [0# 1#] /Filter /ASCIIHexDecode",
                "00FF>",
            ),
            whole(
                "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /FirstChar 65# /LastChar 66# \
                 /Widths [2000 500] /Encoding << /Differences [66# /C] >> >>",
            ),
            whole(
                "<< /Type /Font /Subtype /Type3 /FontBBox [0 0 1 1] /FontMatrix [1 0 0 1 0 0] \
                 /FirstChar 97# /LastChar 97# /Widths [1] /CharProcs << /box 12 0 R >> \
                 /Encoding << /Differences [97# /box] >> /Resources << >> >>",
            ),
            stream("", "1 0 0 0 1 1 d1 0 0 1 1 re f"),
            // Hidden by Table 167's bit 2, so its appearance is no mark.
            whole("<< /Type /Annot /Subtype /Square /Rect [1 1 9 9] /F 2# /C [1 0 0] >>"),
            whole(
                "<< /Type /Annot /Subtype /Widget /FT /Tx /T (f) /Rect [0 0 9 3] /F 4# /V (ab) \
                 /DA (/Helv 2 Tf 0 g) /Q 2# /Ff 0# /MaxLen 2# /MK << /R 90# /BC [0] >> >>",
            ),
        ])
    };
    let drawn = |document: &Document| {
        let page = Pages::new(document).get(0).expect("the page is read");
        let read = content::interpret(document, &page);
        assert!(read.unsupported.is_empty(), "{:?}", read.unsupported);
        (format!("{:?}", read.display_list), read.text, page.rotate)
    };
    let integers = written("");
    let reals = written(".0");
    let expected = drawn(&integers);
    assert!(expected.1.contains("AC"), "{:?}", expected.1);
    let is_real = |document: &Document| {
        document
            .repairs()
            .iter()
            .any(|repair| repair.class.name == pdf_syntax::repair::INTEGER_WRITTEN_AS_A_REAL.name)
    };
    assert!(!is_real(&integers));
    assert!(drawn(&reals) == expected, "the reals' page is another page");
    assert!(is_real(&reals));
}

/// Table 31: `/MediaBox` is a rectangle.
#[test]
fn a_media_box_that_is_a_name_is_logged_at_the_page() {
    let document = file(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox /Letter /Contents 4 0 R /Resources << >> >>"
            .to_owned(),
        "<< /Length 0 >>\nstream\n\nendstream".to_owned(),
    ]);
    has(
        &document,
        &repair::MEDIA_BOX_SUBSTITUTED,
        Site::Object(PAGE),
    );
}

/// §8.4.2: "Occurrences of the q and Q operators shall be balanced within a given content
/// stream". The interpreter ignores the `Q` and logs it at the page's content.
#[test]
fn a_restore_with_nothing_saved_is_logged_at_the_content() {
    has(
        &page("Q 0 0 m 1 1 l S", ""),
        &repair::RESTORE_WITH_NOTHING_SAVED,
        Site::Content(Some(PAGE)),
    );
}

/// §8.4.2's balance, the other half: a `q` the page's content ends without balancing is logged at
/// the content and said in the page's report (ADR 9511), as the grammar a validator walks reads
/// it at the stream's end.
#[test]
fn a_save_left_open_is_logged_at_the_content() {
    let open = page("q 0 0 10 10 re f", "");
    has(&open, &repair::SAVE_LEFT_OPEN, Site::Content(Some(PAGE)));
    said(&open, &repair::SAVE_LEFT_OPEN);
    let balanced = page("q 0 0 10 10 re f Q", "");
    assert!(
        !logged(&balanced)
            .iter()
            .any(|(name, _)| *name == repair::SAVE_LEFT_OPEN.name),
        "a balanced q is no repair"
    );
}

/// §8.6.8: three `sc` operands under `DeviceGray`.
#[test]
fn colour_operands_that_do_not_fit_are_logged_at_the_content() {
    has(
        &page("/DeviceGray cs 1 0 0 sc 0 0 m 1 1 l S", ""),
        &repair::COLOUR_OPERANDS_DO_NOT_FIT_THE_SPACE,
        Site::Content(Some(PAGE)),
    );
}

/// The content reader a viewer draws through logs what lexing needed, so the viewer is not
/// silent about a string that never ends.
#[test]
fn the_page_reader_logs_its_lexical_repairs() {
    has(
        &page("0 0 m 1 1 l S (open", ""),
        &pdf_syntax::repair::STRING_UNTERMINATED,
        Site::Content(Some(PAGE)),
    );
}

/// §7.8.2: "operands shall not be left over when an operator finishes execution". The `5` in
/// front of `m`'s two is dropped, and logged at the page's content.
#[test]
fn operands_left_over_are_logged_at_the_content() {
    has(
        &page("5 0 0 m 1 1 l S", ""),
        &repair::OPERANDS_LEFT_OVER,
        Site::Content(Some(PAGE)),
    );
    said(&page("5 0 0 m 1 1 l S", ""), &repair::OPERANDS_LEFT_OVER);
}

/// §7.8.2: `BX` and `EX` "shall occur in pairs" — an `EX` ending nothing, and a `BX` left open.
#[test]
fn unbalanced_compatibility_sections_are_logged_at_the_content() {
    for operators in ["EX 0 0 m 1 1 l S", "BX 0 0 m 1 1 l S"] {
        has(
            &page(operators, ""),
            &repair::COMPATIBILITY_SECTIONS_UNBALANCED,
            Site::Content(Some(PAGE)),
        );
        said(
            &page(operators, ""),
            &repair::COMPATIBILITY_SECTIONS_UNBALANCED,
        );
    }
    assert_eq!(logged(&page("BX 0 0 m 1 1 l S EX", "")), []);
}

/// Table 352: `BMC` is "terminated by a balancing EMC operator" — an `EMC` balancing nothing,
/// and a sequence left open.
#[test]
fn unbalanced_marked_content_is_logged_at_the_content() {
    for operators in ["EMC 0 0 m 1 1 l S", "/Span BMC 0 0 m 1 1 l S"] {
        has(
            &page(operators, ""),
            &repair::MARKED_CONTENT_UNBALANCED,
            Site::Content(Some(PAGE)),
        );
        said(&page(operators, ""), &repair::MARKED_CONTENT_UNBALANCED);
    }
    assert_eq!(logged(&page("/Span BMC 0 0 m 1 1 l S EMC", "")), []);
}

/// §14.6.2: a named property list is "a named resource in the Properties subdictionary"; this
/// page's resources hold none.
#[test]
fn a_property_list_the_resources_do_not_hold_is_logged_at_the_content() {
    has(
        &page("/OC /Missing BDC 0 0 m 1 1 l S EMC", ""),
        &repair::PROPERTY_LIST_UNRESOLVED,
        Site::Content(Some(PAGE)),
    );
    said(
        &page("/OC /Missing BDC 0 0 m 1 1 l S EMC", ""),
        &repair::PROPERTY_LIST_UNRESOLVED,
    );
}

/// One page whose resources hold `/GS0` as `state` and `/Fm0` as a form stating `form`.
fn page_with_resources(operators: &str, state: &str, form: &str) -> Document {
    file(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Contents 4 0 R \
             /Resources << /ExtGState << /GS0 {state} >> /XObject << /Fm0 5 0 R >> >> >>"
        ),
        format!(
            "<< /Length {} >>\nstream\n{operators}\nendstream",
            operators.len()
        ),
        format!(
            "<< /Type /XObject /Subtype /Form {form} /Length 13 >>\nstream\n0 0 m 1 1 l S\nendstream"
        ),
    ])
}

/// Table 57: `/LW` is a number and `/SA` a boolean; `/TR` is a function, an array of four or
/// `/Identity`. Each of the wrong type is ignored, and logged at the content that set it.
#[test]
fn graphics_state_entries_of_the_wrong_type_are_logged_at_the_content() {
    let box_ = "/BBox [0 0 1 1]";
    has(
        &page_with_resources("/GS0 gs 0 0 m 1 1 l S", "<< /LW /Thick >>", box_),
        &repair::GRAPHICS_STATE_ENTRY_OF_THE_WRONG_TYPE,
        Site::Content(Some(PAGE)),
    );
    said(
        &page_with_resources("/GS0 gs 0 0 m 1 1 l S", "<< /LW /Thick >>", box_),
        &repair::GRAPHICS_STATE_ENTRY_OF_THE_WRONG_TYPE,
    );
    has(
        &page_with_resources("/GS0 gs 0 0 m 1 1 l S", "<< /SA 1 >>", box_),
        &repair::GRAPHICS_STATE_ENTRY_OF_THE_WRONG_TYPE,
        Site::Content(Some(PAGE)),
    );
    has(
        &page_with_resources("/GS0 gs 0 0 m 1 1 l S", "<< /TR /Inverted >>", box_),
        &repair::TRANSFER_FUNCTION_UNREADABLE,
        Site::Content(Some(PAGE)),
    );
    said(
        &page_with_resources("/GS0 gs 0 0 m 1 1 l S", "<< /TR /Inverted >>", box_),
        &repair::TRANSFER_FUNCTION_UNREADABLE,
    );
    assert_eq!(
        logged(&page_with_resources(
            "/GS0 gs 0 0 m 1 1 l S",
            "<< /LW 2 /SA true /TR /Identity >>",
            box_
        )),
        []
    );
}

/// Table 93: `/BBox` is required and four numbers; `/Matrix` is six. A form missing the first
/// and stating five numbers for the second is drawn, and both are logged at the content that
/// invoked it.
#[test]
fn a_form_with_no_bbox_and_a_short_matrix_is_logged_at_the_content() {
    let document = page_with_resources("/Fm0 Do", "<< >>", "/Matrix [1 0 0 1 0]");
    has(
        &document,
        &repair::FORM_BBOX_UNUSABLE,
        Site::Content(Some(PAGE)),
    );
    has(
        &document,
        &repair::FORM_MATRIX_MALFORMED,
        Site::Content(Some(PAGE)),
    );
    said(&document, &repair::FORM_BBOX_UNUSABLE);
    said(&document, &repair::FORM_MATRIX_MALFORMED);
    assert_eq!(
        logged(&page_with_resources(
            "/Fm0 Do",
            "<< >>",
            "/BBox [0 0 1 1] /Matrix [1 0 0 1 0 0]"
        )),
        []
    );
}

/// Table 74 makes a tiling pattern's `/BBox` and `/Resources` "(Required)": one of them absent or
/// of another shape is read past — the cell tiled from the origin at the step's size, the names
/// looked up in nothing — and logged at the content that painted with it (ADR 3792).
#[test]
fn a_tiling_pattern_without_its_required_entries_is_logged_at_the_content() {
    let painted = |entries: &str| {
        let cell = "0 0 1 1 re f";
        logged(&file(&[
            "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Contents 4 0 R /Resources << \
             /Pattern << /P0 5 0 R >> >> >>"
                .to_owned(),
            "<< /Length 32 >>\nstream\n/Pattern cs /P0 scn 0 0 9 9 re f\nendstream".to_owned(),
            format!(
                "<< /PatternType 1 /PaintType 1 /TilingType 1 /XStep 2 /YStep 2 {entries} \
                 /Length {} >>\nstream\n{cell}\nendstream",
                cell.len()
            ),
        ]))
    };
    let unusable = (
        repair::TILING_PATTERN_ENTRY_UNUSABLE.name,
        Site::Content(Some(PAGE)),
    );
    assert!(painted("/Resources << >>").contains(&unusable));
    assert!(painted("/BBox [0 0 1 1]").contains(&unusable));
    assert!(painted("/BBox [0 0 1] /Resources << >>").contains(&unusable));
    assert_eq!(painted("/BBox [0 0 1 1] /Resources << >>"), []);
}

/// §11.6.5.1's `/G` is a form `XObject`, so a soft mask's group with a `/Resources` Table 93 does
/// not allow is read as a form's is — as absent, the page's names in force — and logged as a
/// form's is (ADR 3792).
#[test]
fn a_soft_mask_group_with_resources_of_the_wrong_type_is_logged() {
    let masked = |resources: &str| {
        logged(&page_with_resources(
            "/GS0 gs 0 0 m 1 1 l S",
            "<< /SMask << /S /Luminosity /G 5 0 R >> >>",
            &format!("/BBox [0 0 1 1] /Group << /S /Transparency /CS /DeviceGray >> {resources}"),
        ))
    };
    assert!(
        masked("/Resources 7")
            .iter()
            .any(|(class, _)| *class == repair::FORM_RESOURCES_NOT_A_DICTIONARY.name),
        "{:?}",
        masked("/Resources 7")
    );
    assert_eq!(masked("/Resources << >>"), []);
}

/// Table 93: a form's `/Resources` is a dictionary. An integer there is read as absent, the form's
/// names then looked up in the page's, and logged at the content that invoked it.
#[test]
fn a_form_with_resources_of_the_wrong_type_is_logged_at_the_content() {
    let box_ = "/BBox [0 0 1 1]";
    has(
        &page_with_resources("/Fm0 Do", "<< >>", &format!("{box_} /Resources 7")),
        &repair::FORM_RESOURCES_NOT_A_DICTIONARY,
        Site::Content(Some(PAGE)),
    );
    assert_eq!(
        logged(&page_with_resources(
            "/Fm0 Do",
            "<< >>",
            &format!("{box_} /Resources << >>")
        )),
        []
    );
}

/// ISO 32000-2 §8.10.3: a form's `/Group` "shall be a subsidiary group attributes dictionary",
/// whose `/S` Table 94 makes "(Required)". One that is no dictionary, or states no `/S`, is read
/// as no group and logged at the content that invoked the form; one of another subtype is
/// §11.6.6's ordinary form, and no repair.
#[test]
fn a_form_group_that_states_no_subtype_is_logged_at_the_content() {
    let form = |group: &str| {
        page_with_resources(
            "/Fm0 Do",
            "<< >>",
            &format!("/BBox [0 0 1 1] /Group {group}"),
        )
    };
    for unusable in ["7", "<< /I true >>", "<< /S 3 >>"] {
        has(
            &form(unusable),
            &repair::GROUP_ATTRIBUTES_UNUSABLE,
            Site::Content(Some(PAGE)),
        );
    }
    assert_eq!(logged(&form("<< /S /Transparency /I true >>")), []);
    assert_eq!(logged(&form("<< /S /Other >>")), []);
    assert_eq!(logged(&form("null")), []);
}

/// Table 31's page `/Group` is the same group attributes dictionary (§8.10.3), so a page whose
/// `/Group` states no subtype is read as stating no group, and logged at the page object.
#[test]
fn a_page_group_that_states_no_subtype_is_logged_at_the_page() {
    has(
        &page("0 0 m 1 1 l S", "/Group << /CS /DeviceRGB >>"),
        &repair::GROUP_ATTRIBUTES_UNUSABLE,
        Site::Object(PAGE),
    );
    has(
        &page("0 0 m 1 1 l S", "/Group /Transparency"),
        &repair::GROUP_ATTRIBUTES_UNUSABLE,
        Site::Object(PAGE),
    );
    assert_eq!(
        logged(&page(
            "0 0 m 1 1 l S",
            "/Group << /S /Transparency /CS /DeviceRGB >>"
        )),
        []
    );
}

/// ISO 32000-2 §11.3.7.2: "All of the shape and opacity inputs shall have values in the range
/// 0.0 to 1.0 (inclusive)". A `/CA` of 2 is read as 1, and logged.
#[test]
fn an_alpha_constant_out_of_range_is_logged_at_the_content() {
    let box_ = "/BBox [0 0 1 1]";
    has(
        &page_with_resources("/GS0 gs 0 0 m 1 1 l S", "<< /CA 2 >>", box_),
        &repair::ALPHA_CONSTANT_OUT_OF_RANGE,
        Site::Content(Some(PAGE)),
    );
    assert_eq!(
        logged(&page_with_resources(
            "/GS0 gs 0 0 m 1 1 l S",
            "<< /CA 0.5 /ca 1 >>",
            box_
        )),
        []
    );
}

/// ISO 32000-2 §11.6.3: a `/BM` name "shall be either a name object, designating one of the
/// standard blend modes listed in" Tables 134 and 135, or an array of such names. A name outside
/// both is read as `Normal` and logged; a known one, and an array whose names none are known
/// (the clause's own "or Normal if it recognizes none of them"), are not.
#[test]
fn a_blend_mode_no_table_lists_is_logged_at_the_content() {
    let box_ = "/BBox [0 0 1 1]";
    has(
        &page_with_resources("/GS0 gs 0 0 m 1 1 l S", "<< /BM /Blurry >>", box_),
        &repair::BLEND_MODE_UNKNOWN,
        Site::Content(Some(PAGE)),
    );
    for state in [
        "<< /BM /Multiply >>",
        "<< /BM [/Blurry /Screen] >>",
        "<< /BM [/Blurry] >>",
    ] {
        assert_eq!(
            logged(&page_with_resources("/GS0 gs 0 0 m 1 1 l S", state, box_)),
            [],
            "{state}"
        );
    }
}

/// Table 57's `/HT` is a dictionary, a stream or the name `/Default`, and Table 128's
/// `/TransferFunction` a function or `/Identity`. Each of the wrong kind is logged.
#[test]
fn an_unreadable_halftone_and_its_transfer_function_are_logged_at_the_content() {
    let box_ = "/BBox [0 0 1 1]";
    has(
        &page_with_resources("/GS0 gs 0 0 m 1 1 l S", "<< /HT 5 >>", box_),
        &repair::HALFTONE_UNREADABLE,
        Site::Content(Some(PAGE)),
    );
    has(
        &page_with_resources(
            "/GS0 gs 0 0 m 1 1 l S",
            "<< /HT << /HalftoneType 1 /TransferFunction /Inverted >> >>",
            box_,
        ),
        &repair::HALFTONE_TRANSFER_FUNCTION_UNREADABLE,
        Site::Content(Some(PAGE)),
    );
    assert_eq!(
        logged(&page_with_resources(
            "/GS0 gs 0 0 m 1 1 l S",
            "<< /HT << /HalftoneType 1 /TransferFunction /Identity >> >>",
            box_
        )),
        []
    );
}

/// A document whose catalog states `extra`.
fn catalog(extra: &str) -> Document {
    file(&[
        format!("<< /Type /Catalog /Pages 2 0 R {extra} >>"),
        "<< /Type /Pages /Kids [] /Count 0 >>".to_owned(),
    ])
}

fn logged_alone(document: &Document) -> Vec<(&'static str, Site)> {
    document
        .repairs()
        .into_iter()
        .map(|repair| (repair.class.name, repair.at))
        .collect()
}

/// Table 29's `/PageLayout` names one of six layouts and Table 147's `/HideToolbar` is a boolean:
/// a name outside the table and a value of another type are read as the defaults, and logged at
/// the catalog. `/PrintScaling`'s unrecognised value is the clause's own `AppDefault`.
#[test]
fn display_entries_and_viewer_preferences_of_the_wrong_kind_are_logged_at_the_catalog() {
    let document = catalog("/PageLayout /Sideways");
    let _ = pdf_model::viewer_preferences::Opening::read(&document);
    assert_eq!(
        logged_alone(&document),
        [(
            repair::CATALOG_DISPLAY_ENTRY_UNUSABLE.name,
            Site::Object(ObjectId::new(1, 0))
        )]
    );
    let document = catalog("/ViewerPreferences << /HideToolbar 1 >>");
    let _ = pdf_model::viewer_preferences::ViewerPreferences::read(&document);
    assert_eq!(
        logged_alone(&document),
        [(
            repair::VIEWER_PREFERENCE_UNUSABLE.name,
            Site::Object(ObjectId::new(1, 0))
        )]
    );
    let document = catalog(
        "/PageLayout /TwoPageLeft /ViewerPreferences << /HideToolbar true /PrintScaling /Fit >>",
    );
    let _ = pdf_model::viewer_preferences::Opening::read(&document);
    let _ = pdf_model::viewer_preferences::ViewerPreferences::read(&document);
    assert_eq!(logged_alone(&document), []);
}

/// Table 215's `/H` is a boolean: one of another type is read as its default, and logged.
#[test]
fn an_action_entry_of_the_wrong_type_is_logged() {
    let document = catalog("");
    let action = pdf_syntax::Object::Dictionary(
        pdf_syntax::Parser::new(b"<< /S /Hide /T (a) /H 1 >>")
            .parse_object()
            .expect("the action parses")
            .as_dict()
            .expect("a dictionary")
            .clone(),
    );
    let _ = pdf_model::action::read(&document, &action);
    assert_eq!(
        logged_alone(&document),
        [(repair::ACTION_ENTRY_UNUSABLE.name, Site::WholeFile)]
    );
}

/// One page drawing `a` and `b` in a Type 3 font whose dictionary states `widths` and
/// `differences` as Table 110 and Table 112 read them.
fn type3_page(widths: &str, differences: &str) -> Document {
    let glyph = "0 0 0 0 0 0 d1";
    file(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Contents 4 0 R \
         /Resources << /Font << /F1 5 0 R >> >> >>"
            .to_owned(),
        {
            let operators = "BT /F1 1 Tf (ab) Tj ET";
            format!(
                "<< /Length {} >>\nstream\n{operators}\nendstream",
                operators.len()
            )
        },
        format!(
            "<< /Type /Font /Subtype /Type3 /FontBBox [0 0 0 0] \
             /FontMatrix [0.001 0 0 0.001 0 0] /CharProcs << /a 6 0 R /b 6 0 R >> \
             /Encoding << /Type /Encoding /Differences {differences} >> {widths} >>"
        ),
        format!("<< /Length {} >>\nstream\n{glyph}\nendstream", glyph.len()),
    ])
}

/// Table 110 makes `/FirstChar`, `/LastChar` and `/Widths` required, the last one number per code
/// of the range; a Type 3 font stating them so logs nothing, and one whose array falls short of its
/// range, or that states none, logs `font/widths-malformed`, its missing code given 0.
#[test]
fn a_type3_font_whose_widths_fall_short_is_logged() {
    let stated = type3_page("/FirstChar 97 /LastChar 98 /Widths [500 500]", "[97 /a /b]");
    assert_eq!(logged(&stated), []);
    let short = type3_page("/FirstChar 97 /LastChar 98 /Widths [500]", "[97 /a /b]");
    has(&short, &pdf_font::repair::WIDTHS_MALFORMED, Site::WholeFile);
    let absent = type3_page("", "[97 /a /b]");
    has(
        &absent,
        &pdf_font::repair::WIDTHS_MALFORMED,
        Site::WholeFile,
    );
}

/// §9.6.5.1: each code in `/Differences` is "the first index in a sequence of character codes",
/// a byte for a simple font; a name before any code is read past and logged.
#[test]
fn a_type3_differences_array_with_a_name_before_a_code_is_logged() {
    has(
        &type3_page(
            "/FirstChar 97 /LastChar 98 /Widths [500 500]",
            "[/a 97 /a /b]",
        ),
        &pdf_font::repair::DIFFERENCES_MALFORMED,
        Site::WholeFile,
    );
}

/// A dictionary written in PDF syntax, for a reader handed one directly.
fn dictionary(text: &str) -> pdf_syntax::Dictionary {
    pdf_syntax::Parser::new(text.as_bytes())
        .parse_object()
        .expect("the dictionary parses")
        .as_dict()
        .expect("a dictionary")
        .clone()
}

/// Table 31 types a page's `/Annots` an array: one of another type lists no annotation, and is
/// logged once by the one function every reader of the entry goes through (ADR 3750).
#[test]
fn a_page_annots_that_is_no_array_is_logged() {
    has(
        &page("", "/Annots 5"),
        &repair::PAGE_ANNOTS_NOT_AN_ARRAY,
        Site::WholeFile,
    );
    assert_eq!(logged(&page("", "/Annots []")), []);
}

/// ISO 32000-2 §8.9.7: `/L` "shall be present on all inline images". A stated length that is no
/// non-negative integer is read past, even where §8.9.3's arithmetic then finds `EI` (ADR 3749).
#[test]
fn an_inline_image_length_that_is_no_length_is_logged_at_the_content() {
    has(
        &page("BI /W 1 /H 1 /BPC 8 /CS /G /L -1 ID x EI", ""),
        &repair::INLINE_IMAGE_DATA_EXTENT,
        Site::Content(Some(PAGE)),
    );
    assert_eq!(
        logged(&page("BI /W 1 /H 1 /BPC 8 /CS /G /L 1 ID x EI", "")),
        []
    );
}

/// Table 98 makes `/D` required: an `/OCProperties` without a configuration dictionary is read
/// with every group on, and logged (ADR 3749).
#[test]
fn an_optional_content_configuration_that_is_no_dictionary_is_logged() {
    let document = catalog("/OCProperties << /OCGs [] /D 5 >>");
    let _ = pdf_model::optional_content::OptionalContent::read(&document);
    assert_eq!(
        logged_alone(&document),
        [(
            repair::OPTIONAL_CONTENT_ENTRY_UNUSABLE.name,
            Site::WholeFile
        )]
    );
    let document = catalog("/OCProperties << /OCGs [] /D << >> >>");
    let _ = pdf_model::optional_content::OptionalContent::read(&document);
    assert_eq!(logged_alone(&document), []);
}

/// Table 272's `/Names` is "(Required; PDF 2.0)": a point data dictionary without it is read as
/// naming no column, and logged (ADR 3749).
#[test]
fn a_point_data_dictionary_without_its_names_is_logged() {
    let document = catalog("");
    let _ = pdf_model::measurement::point_data(
        &document,
        &dictionary("<< /PtData << /Type /PtData /Subtype /Cloud /XPTS [[1 2]] >> >>"),
    );
    assert_eq!(
        logged_alone(&document),
        [(repair::MEASUREMENT_ENTRY_UNUSABLE.name, Site::WholeFile)]
    );
    let document = catalog("");
    let _ = pdf_model::measurement::point_data(
        &document,
        &dictionary(
            "<< /PtData << /Type /PtData /Subtype /Cloud /Names [/LAT /LON] /XPTS [[1 2]] >> >>",
        ),
    );
    assert_eq!(logged_alone(&document), []);
}

/// A document holding one embedded file stream, object 3, whose dictionary carries `extra`.
fn embedded(extra: &str) -> Document {
    file(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [] /Count 0 >>".to_owned(),
        format!("<< /Type /EmbeddedFile /Length 1 {extra} >>\nstream\nx\nendstream"),
    ])
}

/// Table 43 makes `/F` "Required if the DOS, Mac, and Unix entries are all absent", and Table 44
/// types `/Params` a dictionary: a specification naming no file is shown with the empty name,
/// a `/Params` of another type is read as absent, and each is logged (ADR 3751).
#[test]
fn a_file_specification_naming_no_file_is_logged() {
    let specification = |entries: &str| {
        pdf_syntax::Object::Dictionary(dictionary(&format!(
            "<< /Type /Filespec /EF << /F 3 0 R >> {entries} >>"
        )))
    };
    let document = embedded("");
    let read = pdf_model::attachment::associated_in_array(&document, &[specification("")]);
    assert_eq!(read.len(), 1, "the file is still read");
    assert_eq!(
        logged_alone(&document),
        [(
            repair::FILE_SPECIFICATION_ENTRY_UNUSABLE.name,
            Site::WholeFile
        )]
    );
    let document = embedded("/Params 5");
    let _ = pdf_model::attachment::associated_in_array(&document, &[specification("/UF (a)")]);
    assert_eq!(
        logged_alone(&document),
        [(
            repair::FILE_SPECIFICATION_ENTRY_UNUSABLE.name,
            Site::WholeFile
        )]
    );
    let document = embedded("/Params << /Size 1 >>");
    let _ = pdf_model::attachment::associated_in_array(&document, &[specification("/F (a)")]);
    assert_eq!(logged_alone(&document), []);
}

/// XML 1.0 defines five entities and character references to characters: a packet's reference
/// to neither is kept as written, and logged at its metadata stream (ADR 3752).
#[test]
fn an_xmp_reference_xml_does_not_define_is_logged_at_the_stream() {
    let metadata = |producer: &str| {
        let packet = format!(
            "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\"><rdf:RDF \
             xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\"><rdf:Description \
             rdf:about=\"\" xmlns:pdf=\"http://ns.adobe.com/pdf/1.3/\"><pdf:Producer>{producer}\
             </pdf:Producer></rdf:Description></rdf:RDF></x:xmpmeta>"
        );
        file(&[
            "<< /Type /Catalog /Pages 2 0 R /Metadata 3 0 R >>".to_owned(),
            "<< /Type /Pages /Kids [] /Count 0 >>".to_owned(),
            format!(
                "<< /Type /Metadata /Subtype /XML /Length {} >>\nstream\n{packet}\nendstream",
                packet.len()
            ),
        ])
    };
    let document = metadata("a&#xZZ;b");
    let read = pdf_model::xmp::Xmp::document(&document).expect("the catalog states a packet");
    assert!(read.is_ok(), "the packet is still read: {read:?}");
    assert_eq!(
        logged_alone(&document),
        [(
            repair::XMP_REFERENCE_UNDEFINED.name,
            Site::Object(ObjectId::new(3, 0))
        )]
    );
    let document = metadata("a&amp;b&#x41;");
    let _ = pdf_model::xmp::Xmp::document(&document);
    assert_eq!(logged_alone(&document), []);
}

/// Table 158's `/Position` "shall range from 0 to 100" and Table 159's `/ID` is required: a split
/// past the range is read at its end and a folder without an identifier as folder 0, each
/// logged (ADR 3757).
#[test]
fn a_collection_split_or_folder_entry_out_of_its_table_is_logged() {
    let collection = |entries: &str| {
        let document = catalog(&format!("/Collection << {entries} >>"));
        let read = pdf_model::collection::Collection::read(&document);
        (read, logged_alone(&document))
    };
    let unusable = [(repair::COLLECTION_ENTRY_UNUSABLE.name, Site::WholeFile)];
    let (read, log) = collection("/Split << /Direction /V /Position 150 >>");
    assert_eq!(
        read.and_then(|read| read.split)
            .and_then(|split| split.position),
        Some(100.0)
    );
    assert_eq!(log, unusable);
    let (_, log) = collection("/Folders << /Name (root) >>");
    assert_eq!(log, unusable);
    let (_, log) = collection("/Split << /Position 40 >> /Folders << /ID 0 /Name (root) >>");
    assert_eq!(log, []);
}

/// Table 396 makes `/BoxColorInfo` a dictionary and Table 397 a box style's `/W` a number: an
/// entry of another type is drawn in its default, said, and logged (ADR 3757).
#[test]
fn a_box_colour_info_entry_out_of_its_table_is_logged() {
    let read = |extra: &str| {
        let document = page("", extra);
        let page = Pages::new(&document).get(0).expect("the page is read");
        let _ = pdf_model::guidelines::of(&document, &page);
        logged_alone(&document)
    };
    let unusable = [(repair::BOX_COLOUR_INFO_UNUSABLE.name, Site::WholeFile)];
    assert_eq!(read("/BoxColorInfo 5"), unusable);
    assert_eq!(
        read("/CropBox [0 0 10 10] /BoxColorInfo << /CropBox << /W /Thick >> >>"),
        unusable
    );
    assert_eq!(
        read("/CropBox [0 0 10 10] /BoxColorInfo << /CropBox << /W 2 >> >>"),
        []
    );
}

/// ISO 32000-2 §D.1, Table D.1:
///
/// > PDF processors shall not have a predefined encoding named StandardEncoding.
///
/// A Type 3 font's `/BaseEncoding` naming it names no table, and is logged under the class every
/// simple font's is (ADR 3753); its `/Differences` still name its glyphs.
#[test]
fn a_type3_base_encoding_naming_the_standard_encoding_is_logged() {
    has(
        &type3_page(
            "/FirstChar 97 /LastChar 98 /Widths [500 500]",
            "[97 /a /b] /BaseEncoding /StandardEncoding",
        ),
        &pdf_font::repair::ENCODING_NAME_STANDARD,
        Site::WholeFile,
    );
}

/// ISO 32000-2 §9.6.5.1 and Table 112: a `/BaseEncoding` "shall be the name of one of the
/// predefined encodings", and a Type 3 font's naming another names no table, logged under the
/// class every simple font's is; its `/Differences` still name its glyphs.
#[test]
fn a_type3_base_encoding_naming_no_predefined_encoding_is_logged() {
    has(
        &type3_page(
            "/FirstChar 97 /LastChar 98 /Widths [500 500]",
            "[97 /a /b] /BaseEncoding /SymbolEncoding",
        ),
        &pdf_font::repair::ENCODING_NAME_UNKNOWN,
        Site::WholeFile,
    );
}

/// Table 151 makes an outline item's `/F` an integer and its `/C` three numbers from 0.0 to 1.0:
/// an `/F` of another type is read as its default 0, a component past the range as the nearer
/// end, each logged at the item.
#[test]
fn an_outline_item_entry_out_of_its_table_is_logged_at_the_item() {
    let outline = |item: &str| {
        let document = file(&[
            "<< /Type /Catalog /Pages 2 0 R /Outlines 3 0 R >>".to_owned(),
            "<< /Type /Pages /Kids [] /Count 0 >>".to_owned(),
            "<< /First 4 0 R /Last 4 0 R /Count 1 >>".to_owned(),
            format!("<< /Title (a) /Parent 3 0 R {item} >>"),
        ]);
        let _ = pdf_model::outline::Outline::read(&document, &Pages::new(&document));
        logged_alone(&document)
    };
    let unusable = [(
        repair::OUTLINE_ENTRY_UNUSABLE.name,
        Site::Object(ObjectId::new(4, 0)),
    )];
    assert_eq!(outline("/F /Bold"), unusable);
    assert_eq!(outline("/C [2 0 0]"), unusable);
    assert_eq!(outline("/C 1"), unusable);
    assert_eq!(outline("/F 3 /C [1 0.5 0]"), []);
    assert_eq!(outline(""), []);
}

/// Table 161's `/St` "shall be greater than or equal to 1. Default value: 1.": a start below 1,
/// or of another type, is read as 1 and logged.
#[test]
fn a_page_label_start_below_one_is_logged() {
    let labels = |range: &str| {
        let document = catalog(&format!("/PageLabels << /Nums [0 << /S /D {range} >>] >>"));
        let read = pdf_model::page_label::PageLabels::read(&document);
        (read.label(0), logged_alone(&document))
    };
    let unusable = [(repair::PAGE_LABEL_ENTRY_UNUSABLE.name, Site::WholeFile)];
    assert_eq!(labels("/St 0"), (Some("1".to_owned()), unusable.to_vec()));
    assert_eq!(labels("/St (5)"), (Some("1".to_owned()), unusable.to_vec()));
    assert_eq!(labels("/St 5"), (Some("5".to_owned()), Vec::new()));
}

/// Table 142's `/BC` "shall consist of n numbers, where n is the number of components in the
/// colour space specified by the CS entry in the group attributes dictionary": one that does not
/// is read as absent, the space's initial colour the backdrop, and logged.
#[test]
fn a_soft_mask_backdrop_of_the_wrong_length_is_logged() {
    let form = "/BBox [0 0 1 1] /Group << /S /Transparency /CS /DeviceRGB >>";
    let drawn = |backdrop: &str| {
        logged(&page_with_resources(
            "/GS0 gs 0 0 m 1 1 l S",
            &format!("<< /SMask << /S /Luminosity /G 5 0 R {backdrop} >> >>"),
            form,
        ))
    };
    assert!(
        drawn("/BC [0.5]").contains(&(repair::SOFT_MASK_BACKDROP_UNUSABLE.name, Site::WholeFile))
    );
    assert_eq!(drawn("/BC [0.5 0.5 0.5]"), []);
}

/// Table 273's `/Penalty` is "An integer value that shall be between 0 and 100 (inclusive)" with
/// "Default value is 100": one past the range is read as its nearer end, one of another type as
/// the default, each logged at the requirement.
#[test]
fn a_requirement_penalty_out_of_its_range_is_logged() {
    let penalty = |stated: &str| {
        let document = file(&[
            "<< /Type /Catalog /Pages 2 0 R /Requirements [3 0 R] >>".to_owned(),
            "<< /Type /Pages /Kids [] /Count 0 >>".to_owned(),
            format!("<< /Type /Requirement /S /EnableJavaScripts {stated} >>"),
        ]);
        let read = pdf_model::requirements::read(&document);
        (
            read.first().map(|requirement| requirement.penalty),
            logged_alone(&document),
        )
    };
    let unusable = vec![(
        repair::REQUIREMENT_ENTRY_UNUSABLE.name,
        Site::Object(ObjectId::new(3, 0)),
    )];
    assert_eq!(penalty("/Penalty 250"), (Some(100), unusable.clone()));
    assert_eq!(penalty("/Penalty -3"), (Some(0), unusable.clone()));
    assert_eq!(penalty("/Penalty /High"), (Some(100), unusable));
    assert_eq!(penalty("/Penalty 40"), (Some(40), vec![]));
    assert_eq!(penalty(""), (Some(100), vec![]));
}

/// Table 212's `/Volume` is "in the range -1.0 to 1.0": one past it is held to the range, and,
/// like a `/Volume` or `/Repeat` of another type, logged as the action's entry.
#[test]
fn a_sound_action_entry_out_of_its_table_is_logged() {
    let played = |action: &str| {
        let document = catalog("");
        let parsed = pdf_syntax::Parser::new(action.as_bytes())
            .parse_object()
            .expect("the action parses");
        let _ = pdf_model::media::Playing::of_sound_action(
            &document,
            parsed.as_dict().expect("a dictionary"),
        );
        logged_alone(&document)
    };
    let unusable = [(repair::ACTION_ENTRY_UNUSABLE.name, Site::WholeFile)];
    assert_eq!(played("<< /S /Sound /Volume 3 >>"), unusable);
    assert_eq!(played("<< /S /Sound /Volume /Loud >>"), unusable);
    assert_eq!(played("<< /S /Sound /Repeat 1 >>"), unusable);
    assert_eq!(played("<< /S /Sound /Volume 0.5 /Repeat true >>"), []);
}

/// §9.10.3 maps codes "to Unicode character sequences expressed in UTF-16BE encoding": a
/// destination holding an unpaired surrogate is an entry that does not read, and the loader logs
/// the map damaged.
#[test]
fn a_to_unicode_destination_that_is_no_utf16_is_logged() {
    let map = "/CIDInit /ProcSet findresource begin 12 dict begin begincmap\n\
               1 begincodespacerange <00> <FF> endcodespacerange\n\
               1 beginbfchar <61> <D800> endbfchar\nendcmap end end";
    let document = file(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [] /Count 0 >>".to_owned(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /ToUnicode 4 0 R >>".to_owned(),
        format!("<< /Length {} >>\nstream\n{map}\nendstream", map.len()),
    ]);
    let object = document.get(ObjectId::new(3, 0));
    let font = object.as_dict().expect("a font dictionary");
    let _ = pdf_font::to_unicode(&document, font);
    assert!(
        logged_alone(&document).contains(&(
            pdf_font::repair::TO_UNICODE_DAMAGED.name,
            Site::Object(ObjectId::new(4, 0))
        )),
        "{:?}",
        logged_alone(&document)
    );
}

/// Table 122's `/Style` is a dictionary whose `/Panose` is a 12-byte string: one of another
/// length is read as absent where a substitute is chosen, and logged.
#[test]
fn a_panose_that_is_not_twelve_bytes_is_logged() {
    let derived = |style: &str| {
        let document = file(&[
            "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
            "<< /Type /Pages /Kids [] /Count 0 >>".to_owned(),
            "<< /Type /Font /Subtype /TrueType /BaseFont /Unheard /FontDescriptor 4 0 R >>"
                .to_owned(),
            format!(
                "<< /Type /FontDescriptor /FontName /Unheard /Flags 32 /ItalicAngle 0 {style} >>"
            ),
        ]);
        let object = document.get(ObjectId::new(3, 0));
        let font = object.as_dict().expect("a font dictionary");
        let descriptor = document.get(ObjectId::new(4, 0));
        let _ = pdf_font::substitute::Request::derive(&document, font, descriptor.as_dict());
        logged_alone(&document)
    };
    let unusable = [(
        pdf_font::repair::DESCRIPTOR_STYLE_UNUSABLE.name,
        Site::WholeFile,
    )];
    assert_eq!(derived("/Style << /Panose <0102> >>"), unusable);
    assert_eq!(derived("/Style 7"), unusable);
    assert_eq!(
        derived("/Style << /Panose <000002020300000000000000> >>"),
        []
    );
    assert_eq!(derived("/Style << >>"), []);
    assert_eq!(derived(""), []);
}

/// Table 234's `/Opt` elements are "either a text string … or an array consisting of two text
/// strings": a pair that is not two text strings, or an element of neither shape, is read as the
/// strings it holds and logged.
#[test]
fn a_choice_option_of_neither_shape_is_logged() {
    let options = |opt: &str| {
        let document = file(&[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] >> >>".to_owned(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Resources << >> \
             /Annots [4 0 R] >>"
                .to_owned(),
            format!(
                "<< /Type /Annot /Subtype /Widget /Rect [0 0 50 20] /P 3 0 R /FT /Ch /T (c) \
                 /Opt {opt} >>"
            ),
        ]);
        let page = Pages::new(&document).get(0).expect("the page is read");
        let view = pdf_model::view::ViewState::of(&document);
        let _ = pdf_model::form::fields(&document, &page, &view);
        logged_alone(&document)
    };
    let unusable = [(repair::FIELD_ENTRY_UNUSABLE.name, Site::WholeFile)];
    assert!(options("[[(x)]]").contains(&unusable[0]));
    assert!(options("[7]").contains(&unusable[0]));
    assert_eq!(options("[[(x) (Ex)] (y)]"), []);
}

/// An appearance stream's `/Resources` that Table 93 does not allow, a dictionary, is read as
/// absent and logged, as a form's is; one absent inherits the page's without a log.
#[test]
fn an_appearance_with_resources_of_the_wrong_type_is_logged() {
    let drawn = |resources: &str| {
        let document = file(&[
            "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Resources << >> \
             /Annots [4 0 R] >>"
                .to_owned(),
            "<< /Type /Annot /Subtype /Square /Rect [0 0 5 5] /AP << /N 5 0 R >> >>".to_owned(),
            format!(
                "<< /Type /XObject /Subtype /Form /BBox [0 0 5 5] {resources} /Length 3 >>\n\
                 stream\n0 g\nendstream"
            ),
        ]);
        logged(&document)
            .into_iter()
            .map(|(class, _)| class)
            .collect::<Vec<_>>()
    };
    assert!(drawn("/Resources 5").contains(&repair::FORM_RESOURCES_NOT_A_DICTIONARY.name));
    assert!(!drawn("").contains(&repair::FORM_RESOURCES_NOT_A_DICTIONARY.name));
}

/// A font is loaded once and drawn by many pages, so a repair its load logged is said by every
/// page that selects it with `Tf`, once a page, including a page served the font from the cache
/// that outlives the page (review 2194's T04, ADR 6261). The twin whose `/Widths` holds only
/// numbers (ISO 32000-2 §9.6.2.1, Table 109) says nothing.
#[test]
fn a_font_repair_is_said_by_every_page_that_selects_the_font() {
    let said_per_page = |widths: &str| {
        let operators = "BT /F1 12 Tf (AB) Tj /F1 10 Tf (A) Tj ET";
        let page = |contents: usize| {
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Contents {contents} 0 R \
                 /Resources << /Font << /F1 5 0 R >> >> >>"
            )
        };
        let document = file(&[
            "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
            "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".to_owned(),
            page(6),
            page(6),
            format!(
                "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /FirstChar 65 \
                 /LastChar 66 /Widths {widths} >>"
            ),
            format!(
                "<< /Length {} >>\nstream\n{operators}\nendstream",
                operators.len()
            ),
        ]);
        let state = pdf_model::view::ViewState::of(&document);
        let fonts = content::FontCache::new();
        let pages = Pages::new(&document);
        (0..2)
            .map(|index| {
                let page = pages.get(index).expect("the page is read");
                content::interpret_with_fonts(&document, &page, &state, &fonts)
                    .repaired
                    .iter()
                    .map(|class| class.name)
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>()
    };
    let malformed = pdf_font::repair::WIDTHS_MALFORMED.name;
    assert_eq!(said_per_page("[500 /x]"), [[malformed], [malformed]]);
    assert_eq!(said_per_page("[500 500]"), [[""; 0]; 2]);
}

/// Table 74 (§8.7.3.1) and the type 2 pattern table (§8.7.4.1) state a pattern's `/Matrix` as "an
/// array of six numbers" whose default is the identity. One with a member that is no number, one
/// of five numbers and one that is no array state no matrix: the pattern is read under the
/// default, logged at the content that painted with it, and said in the page's report. A matrix of
/// six numbers, or none, logs nothing.
#[test]
fn a_pattern_matrix_that_is_not_six_numbers_is_logged_at_the_content() {
    let painted = |pattern: String| {
        file(&[
            "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Contents 4 0 R /Resources << \
             /Pattern << /P0 5 0 R >> >> >>"
                .to_owned(),
            "<< /Length 32 >>\nstream\n/Pattern cs /P0 scn 0 0 9 9 re f\nendstream".to_owned(),
            pattern,
        ])
    };
    let tiling = |entry: &str| {
        let cell = "0 0 1 1 re f";
        format!(
            "<< /PatternType 1 /PaintType 1 /TilingType 1 /XStep 2 /YStep 2 /BBox [0 0 1 1] \
             /Resources << >> {entry} /Length {} >>\nstream\n{cell}\nendstream",
            cell.len()
        )
    };
    let shading = |entry: &str| {
        format!(
            "<< /PatternType 2 {entry} /Shading << /ShadingType 2 /ColorSpace /DeviceGray \
             /Coords [0 0 1 0] /Function << /FunctionType 2 /Domain [0 1] /C0 [0] /C1 [1] /N 1 >> \
             >> >>"
        )
    };
    let malformed = (
        repair::PATTERN_MATRIX_MALFORMED.name,
        Site::Content(Some(PAGE)),
    );
    for entry in [
        "/Matrix [2 0 0 /X 2 0 0]",
        "/Matrix [2 0 0 2 0]",
        "/Matrix 2",
    ] {
        for pattern in [tiling(entry), shading(entry)] {
            let document = painted(pattern.clone());
            assert!(logged(&document).contains(&malformed), "{pattern}");
            said(&document, &repair::PATTERN_MATRIX_MALFORMED);
        }
    }
    for entry in ["/Matrix [2 0 0 2 0 0]", ""] {
        for pattern in [tiling(entry), shading(entry)] {
            assert_eq!(logged(&painted(pattern.clone())), [], "{pattern}");
        }
    }
}

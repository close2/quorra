//! A fault of a content stream's own bytes is reported as the stream's, by name.
//!
//! The archive's photograph (`pdf-archive-convert`'s `fonts/photographed.rs`, ADRs 2516 and 2618)
//! bakes in what the window drew of a page whose stream is malformed, and keeps refused a page
//! the window left short of what a well-formed document asked for. That line is drawn on these
//! reports, so each one below is asserted as the kind the clause makes it: a fault the file wrote,
//! never "an image or a shading this reader could not build". The pages that came to this file are
//! govdocs pages whose `/Contents` fail their own Flate check value and so decode to bytes no
//! producer wrote (ADR 2759).

#![expect(
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    reason = "test code: a malformed fixture should fail loudly, and the one length computed \
              here is a fixed string's"
)]

use std::fmt::Write as _;

use pdf_model::Unsupported;
use pdf_model::content::StreamSyntaxFault;
use pdf_render::Rasterizer as _;
use pdf_syntax::Document;

/// A one-page document whose page states `resources` and draws `content`.
fn fixture(content: &str, resources: &str) -> Vec<u8> {
    fixture_stating(content, resources, "[0 0 100 100]", "")
}

/// [`fixture`], its page's `/MediaBox` being `media_box` and `extra` holding the objects from 5 on.
fn fixture_stating(content: &str, resources: &str, media_box: &str, extra: &str) -> Vec<u8> {
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox {media_box} \
         /Resources << {resources} >> /Contents 4 0 R >>\nendobj\n\
         4 0 obj\n<< /Length {} >>\nstream\n{content}\nendstream\nendobj\n{extra}",
        content.len() + 1
    );
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for object in body.split_inclusive("endobj\n") {
        offsets.push(out.len());
        out.push_str(object);
    }
    let xref_at = out.len();
    let size = offsets.len() + 1;
    let _ = writeln!(out, "xref\n0 {size}");
    out.push_str("0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    out.into_bytes()
}

/// What interpreting the content stream reported.
fn reports(content: &str, resources: &str) -> Vec<Unsupported> {
    let document = Document::open(fixture(content, resources)).expect("the fixture is a valid PDF");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    pdf_model::interpret(&document, &page).unsupported
}

/// ISO 32000-2 Table 73: `sc`'s operand count "depends on the current … colour space", three for
/// `DeviceRGB`. Two operands match no device family either, so the colour in force stays and the
/// page says the operands were the stream's fault.
#[test]
fn a_colour_given_operands_its_space_does_not_take_is_the_stream_s_fault() {
    assert_eq!(
        reports("/DeviceRGB cs 0.5 0.5 sc 0 0 10 10 re f", ""),
        vec![Unsupported::ColourOperands {
            stroking: false,
            given: 2,
            takes: 3,
        }]
    );
    assert_eq!(
        reports("/DeviceRGB CS 1 1 1 1 1 SC", ""),
        vec![Unsupported::ColourOperands {
            stroking: true,
            given: 5,
            takes: 3,
        }]
    );
}

/// §7.8.3: "A content stream's named resources shall be defined by a resource dictionary". `sh`
/// names its shading as `Do` names its form, and a name the dictionary does not define is the
/// same fault.
#[test]
fn a_shading_name_the_resources_do_not_define_is_a_missing_resource() {
    assert_eq!(
        reports("/Sh0 sh", ""),
        vec![Unsupported::MissingResource {
            category: "Shading",
            detail: String::from("/Sh0 is not in /Shading"),
        }]
    );
}

/// §8.9.7: "BI and ID shall bracket a series of key-value pairs". A number where a key belongs is
/// the stream's syntax; the image is not drawn and nothing else is lost.
#[test]
fn an_inline_image_whose_pairs_are_not_pairs_is_malformed_not_unbuilt() {
    let found = reports("BI /W 1 /H 1 /BPC 8 /CS /G 7 ID \x00 EI 0 0 10 10 re f", "");
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        matches!(&found[0], Unsupported::MalformedInlineImage { detail }
            if detail == "Integer(7) where a key was expected"),
        "{found:?}"
    );
    // Table 91 marks `/W` required; the pairs that would state it are the stream's.
    assert_eq!(
        reports("BI /H 1 /BPC 8 /CS /G ID \x00 EI", ""),
        vec![Unsupported::MalformedInlineImage {
            detail: String::from("no /W, which Table 91 requires"),
        }]
    );
}

/// The three sentences an `Operator` report carries for a stream's own syntax, each named by
/// [`Unsupported::stream_syntax_fault`]: §8.9.7 admits `EI` "only … between a BI and its
/// balancing EI" (of `ID`, and `EI` closes what `BI` opens); Table 86 gives `Do` one operand, a
/// name; §8.5.4 has `W` modify "the succeeding painting operator", and the stream ended first.
#[test]
fn a_stray_image_operator_a_nameless_do_and_a_pending_clip_are_faults_of_the_stream() {
    let faults = |content: &str| -> Vec<Option<StreamSyntaxFault>> {
        reports(content, "")
            .iter()
            .map(Unsupported::stream_syntax_fault)
            .collect()
    };
    assert_eq!(
        faults("EI"),
        vec![Some(StreamSyntaxFault::ImageOperatorOutsideAnImage)]
    );
    assert_eq!(
        faults("1 Do"),
        vec![Some(StreamSyntaxFault::DoWithoutAName)]
    );
    assert_eq!(
        faults("0 0 10 10 re W"),
        vec![Some(StreamSyntaxFault::ClipLeftPending)]
    );
    // An operator nobody defines is not one of them: the fence decides that one.
    assert_eq!(faults("Frobnicate"), vec![None]);
}

/// §8.4.3.6: "The dash array's elements shall be numbers"; Table 57 gives `/D` the same pattern.
/// `[3 (x) 1]` is no dash array, so neither route sets a pattern and each says so (ADR 3335); a
/// pattern of numbers is said nothing of.
#[test]
fn a_dash_array_of_something_other_than_numbers_is_a_fault_of_the_stream() {
    let faults = |content: &str, resources: &str| -> Vec<Option<StreamSyntaxFault>> {
        reports(content, resources)
            .iter()
            .map(Unsupported::stream_syntax_fault)
            .collect()
    };
    assert_eq!(
        faults("[3 (x) 1] 0 d 0 0 m 10 0 l S", ""),
        vec![Some(StreamSyntaxFault::DashNotNumbers)]
    );
    assert_eq!(
        faults("[3 1] /x d 0 0 m 10 0 l S", ""),
        vec![Some(StreamSyntaxFault::DashNotNumbers)]
    );
    assert_eq!(
        faults(
            "/G gs 0 0 m 10 0 l S",
            "/ExtGState << /G << /D [[3 (x) 1] 0] >> >>"
        ),
        vec![Some(StreamSyntaxFault::DashNotNumbers)]
    );
    assert_eq!(faults("[3 1] 0 d 0 0 m 10 0 l S", ""), vec![]);
}

/// §7.3.6 makes an array "a one-dimensional collection of objects arranged sequentially", and a
/// keyword is no object, so `Tc` between two strings of a `TJ` array is neither an element nor an
/// operator (`operator-in-TJ-array.pdf`'s shape). It is stepped over and said, once, as the
/// stream's own fault; the array reaches `TJ` whole, so nothing else is reported of it.
#[test]
fn a_keyword_inside_an_array_is_reported_once_and_the_array_still_reaches_its_operator() {
    let faults: Vec<Option<StreamSyntaxFault>> = reports(
        "BT /F1 10 Tf 10 50 Td [(Grandes) 0.0 Tc -250 (Clienteles)] TJ ET",
        "/Font << /F1 << /Type /Font /Subtype /Type1 /BaseFont /Helvetica >> >>",
    )
    .iter()
    .map(Unsupported::stream_syntax_fault)
    .collect();
    assert_eq!(faults, vec![Some(StreamSyntaxFault::KeywordInsideAnArray)]);
}

/// §7.3.2 makes `true` and `false` boolean objects and §7.3.9 `null` the null object, and §7.8.2
/// makes a content stream's objects operands, so none of the three is an operator nobody lists.
/// Read from the back as §7.8.2's "immediately precede" has it, `re` still finds its four numbers.
#[test]
fn a_boolean_or_null_is_an_operand_not_an_operator() {
    assert_eq!(reports("true null false 0 0 10 10 re f", ""), vec![]);
}

/// A real past f32's range (Annex C's Table C.1 bounds a conforming one inside it) is no position
/// on a page, so the `l` it stands in is declined and the rest of the path is drawn; an infinity in
/// the display list would have the backend refuse the whole page (`150277`'s page 57, ADR 2759).
#[test]
fn a_coordinate_past_the_range_of_a_real_is_declined_and_the_page_still_draws() {
    let huge = format!("1{}", "0".repeat(40));
    let content = format!("0 0 m 10 {huge} l 10 10 l 0 10 l f");
    let document = Document::open(fixture(&content, "")).expect("the fixture is a valid PDF");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let list = pdf_model::interpret(&document, &page).display_list;
    let text = format!("{:?}", list.commands());
    assert!(text.contains("Fill"), "{text}");
    assert!(!text.contains("inf"), "{text}");
}

/// Table 93's `/BBox` is where a form is clipped, and a box written past an `f32`'s range is one that
/// takes nothing off: the form's mark is drawn, and still where the page doubles the form, which would
/// make an infinity of the largest number there is.
#[test]
fn a_form_whose_box_is_past_the_range_of_a_real_is_drawn_unclipped() {
    let far = format!("1{}", "0".repeat(39));
    // The second is a box an `f32` holds and no count of pixels does.
    for corner in [far.as_str(), "10000000000"] {
        let mark = "1 0 0 rg 10 10 20 20 re f";
        let form = format!(
            "5 0 obj\n<< /Type /XObject /Subtype /Form /BBox [-{corner} -{corner} {corner} {corner}] \
             /Length {} >>\nstream\n{mark}\nendstream\nendobj\n",
            mark.len() + 1
        );
        let document = Document::open(fixture_stating(
            "2 0 0 2 0 0 cm /Fm Do",
            "/XObject << /Fm 5 0 R >>",
            "[0 0 100 100]",
            &form,
        ))
        .expect("the fixture is a valid PDF");
        let page = pdf_model::Pages::new(&document).get(0).expect("page one");
        assert_eq!(
            pdf_model::interpret(&document, &page).unsupported,
            vec![],
            "{corner}"
        );
        assert_eq!(
            red_at_the_middle_of_the_square(&document),
            Ok(true),
            "{corner}: the square is red"
        );
    }
}

/// §12.5.5 fits an appearance's `/BBox`, carried by its `/Matrix`, to the annotation's `/Rect`. A
/// number of either past an `f32`'s range, or two inside it whose difference is not, places the
/// appearance nowhere anyone can say; the page under it is drawn all the same.
#[test]
fn an_appearance_past_the_range_of_a_real_leaves_the_page_drawn() {
    let far = format!("1{}", "0".repeat(39));
    let near = format!("3{}", "0".repeat(38));
    let mark = "0 0 1 rg 0 0 10 10 re f";
    for entries in [
        format!("/BBox [-{far} -{far} {far} {far}]"),
        format!("/BBox [-{near} -{near} {near} {near}]"),
        "/BBox [-10000000000 -10000000000 10000000000 10000000000]".to_owned(),
        format!("/BBox [0 0 10 10] /Matrix [{far} 0 0 {far} 0 0]"),
        format!("/BBox [0 0 10 10] /Matrix [{near} 0 0 {near} 0 0]"),
        format!("/BBox [0 0 10 10] /Matrix [1 0 0 1 {near} {near}]"),
    ] {
        let annotation = format!(
            "5 0 obj\n<< /Type /Annot /Subtype /Stamp /Rect [70 70 90 90] /F 4 \
             /AP << /N 6 0 R >> >>\nendobj\n\
             6 0 obj\n<< /Type /XObject /Subtype /Form {entries} /Length {} >>\nstream\n{mark}\n\
             endstream\nendobj\n",
            mark.len() + 1
        );
        let document = Document::open(fixture_stating(
            "1 0 0 rg 20 20 40 40 re f",
            "",
            "[0 0 100 100] /Annots [5 0 R]",
            &annotation,
        ))
        .expect("the fixture is a valid PDF");
        assert_eq!(
            red_at_the_middle_of_the_square(&document),
            Ok(true),
            "{entries}"
        );
    }
}

/// Whether the page's square from (20, 20) to (60, 60) is red where the CPU backend draws it, or
/// why that backend refused the page.
fn red_at_the_middle_of_the_square(document: &Document) -> Result<bool, String> {
    let page = pdf_model::Pages::new(document).get(0).expect("page one");
    let list = pdf_model::interpret(document, &page).display_list;
    let target = pdf_render::TargetSpec::for_page(&list, 1.0, 1 << 20).expect("a target");
    let raster = render_cpu::CpuRasterizer::new()
        .rasterize(&list, target)
        .map_err(|refusal| refusal.to_string())?;
    let at = (60 * raster.width as usize + 40) * 4;
    Ok(raster.data.get(at..at + 4) == Some(&[255, 0, 0, 255][..]))
}

/// §7.9.5's rectangle is four numbers, and one past an `f32`'s range is none: the page is given the
/// media box a missing one is given, and says so.
#[test]
fn a_media_box_past_the_range_of_a_real_is_substituted_and_said() {
    let far = format!("1{}", "0".repeat(39));
    let media_box = format!("[0 0 {far} {far}]");
    let document = Document::open(fixture_stating("", "", &media_box, ""))
        .expect("the fixture is a valid PDF");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    assert_eq!(page.media_box, pdf_model::Page::DEFAULT_MEDIA_BOX);
    assert_eq!(
        page.substituted_media_box,
        Some(pdf_model::MediaBoxSubstitution::NotARectangle)
    );
    assert!(
        pdf_model::interpret(&document, &page)
            .unsupported
            .iter()
            .any(|report| matches!(report, Unsupported::MediaBox { .. }))
    );
}

/// The entries and sums that narrow to an infinity one way or another: each is declined where it is
/// read, and the list the page makes holds none.
#[test]
fn no_number_past_the_range_of_a_real_reaches_the_display_list() {
    let far = format!("1{}", "0".repeat(39));
    // Within the range, and twice it is not.
    let near = format!("3{}", "0".repeat(38));
    for (content, resources) in [
        ("/G gs 0 0 m 10 0 l S".to_owned(), format!("/LW {far}")),
        ("/G gs 0 0 m 10 0 l S".to_owned(), format!("/ML {far}")),
        (
            "/G gs 0 0 m 10 0 l S".to_owned(),
            format!("/D [[3 1] {far}]"),
        ),
        (
            "/G gs 0 0 m 10 0 l S".to_owned(),
            format!("/D [[{far} 1] 0]"),
        ),
        (
            format!("{near} 0 {near} 10 re f 0 0 5 5 re f"),
            String::new(),
        ),
    ] {
        let resources = format!("/ExtGState << /G << {resources} >> >>");
        let document =
            Document::open(fixture(&content, &resources)).expect("the fixture is a valid PDF");
        let page = pdf_model::Pages::new(&document).get(0).expect("page one");
        let list = pdf_model::interpret(&document, &page).display_list;
        let text = format!("{:?}", list.commands());
        assert!(!list.commands().is_empty(), "{content} {resources}");
        assert!(!text.contains("inf"), "{content} {resources}: {text}");
    }
}

/// A dash pattern past `pdf_render::MAX_DASHES` is drawn as its coverage rather than cut (ADR
/// 3334), so the page names the bound it reached: §8.4.3.6's `[0.00001 0.00001]` along 80 units is
/// four million dashes, and `[1 1]` forty.
#[test]
fn a_dash_pattern_past_the_bound_names_it() {
    assert_eq!(
        reports("[0.00001 0.00001] 0 d 10 50 m 90 50 l S", ""),
        vec![Unsupported::LimitReached {
            limit: "MAX_DASHES"
        }]
    );
    assert_eq!(reports("[1 1] 0 d 10 50 m 90 50 l S", ""), vec![]);
}

/// The text object's own faults (ADRs 3353 to 3355), each named as the stream's: Table 105's
/// "a second BT shall not appear before an ET"; §9.4.2's and §9.4.3's operators "shall only appear
/// within text objects"; Table 107's `TJ` "array" whose "[e]ach element ... shall be either a
/// string or a number", with §7.8.2's "operands shall not be left over" for what stands outside
/// it, and the same of `d`; and Table 103's operand types. A well-formed text object is said
/// nothing of.
#[test]
fn a_text_objects_faults_are_faults_of_the_stream() {
    const FONT: &str = "/Font << /F1 << /Type /Font /Subtype /Type1 /BaseFont /Helvetica >> >>";
    let faults = |content: &str| -> Vec<StreamSyntaxFault> {
        reports(content, FONT)
            .iter()
            .filter_map(Unsupported::stream_syntax_fault)
            .collect()
    };
    assert_eq!(
        faults("BT /F1 10 Tf 0 0 Td [(A) -50 (B)] TJ ET"),
        vec![],
        "control: a well-formed text object"
    );
    assert_eq!(
        faults("BT /F1 10 Tf (A) Tj BT (B) Tj ET"),
        vec![StreamSyntaxFault::TextObjectNested]
    );
    for stray in ["ET", "0 0 Td", "(A) Tj", "[(A)] TJ"] {
        assert_eq!(
            faults(&format!("/F1 10 Tf {stray}")),
            vec![StreamSyntaxFault::TextOperatorOutsideATextObject],
            "{stray}"
        );
    }
    assert_eq!(
        faults("BT /F1 10 Tf 5 [(A)] TJ ET"),
        vec![StreamSyntaxFault::OperandOutsideItsArray]
    );
    assert_eq!(
        faults("BT /F1 10 Tf (A) TJ ET"),
        vec![StreamSyntaxFault::OperandOutsideItsArray]
    );
    assert_eq!(
        faults("BT /F1 10 Tf [(A) /x] TJ ET"),
        vec![StreamSyntaxFault::TextArrayElementOfTheWrongType]
    );
    assert_eq!(
        faults("7 [3 1] 0 d 0 0 m 10 0 l S"),
        vec![StreamSyntaxFault::OperandOutsideItsArray]
    );
    for wrong in [
        "/F1 (x) Tf",
        "(x) Tc",
        "/x Tw",
        "(x) Tz",
        "(x) TL",
        "(x) Ts",
        "1.5 Tr",
    ] {
        assert_eq!(
            faults(&format!("BT /F1 10 Tf {wrong} ET")),
            vec![StreamSyntaxFault::TextStateOperandOfTheWrongType],
            "{wrong}"
        );
    }
    // Tables 106 and 107 (ADR 3379): a positioning operand, or `"`'s spacing, not a number.
    for wrong in [
        "(x) 0 Td",
        "0 /y TD",
        "1 0 0 1 (e) 0 Tm",
        "(aw) 0 (A) \"",
        "0 /ac (A) \"",
    ] {
        assert_eq!(
            faults(&format!("BT /F1 10 Tf {wrong} ET")),
            vec![StreamSyntaxFault::TextOperandNotANumber],
            "{wrong}"
        );
    }
    // Table 107 (ADR 3419): `Tj`'s, `'`'s and `"`'s `string` operand not a string.
    for wrong in ["/A Tj", "65 '", "1 2 /A \"", "true Tj"] {
        assert_eq!(
            faults(&format!("BT /F1 10 Tf {wrong} ET")),
            vec![StreamSyntaxFault::TextOperandNotAString],
            "{wrong}"
        );
    }
    for right in [
        "1 2 Td",
        "1 2 TD",
        "1 0 0 1 5 5 Tm",
        "1 2 (A) \"",
        "(A) Tj",
        "<41> '",
    ] {
        assert_eq!(
            faults(&format!("BT /F1 10 Tf {right} ET")),
            vec![],
            "control: {right}"
        );
    }
}

//! The state the redaction's walk reads a content stream in is the state the standard gives it.
//!
//! The walk decides what lies under a region from the current point, the text state and the
//! resources in force. Each test here states a stream in which one of the three is set by
//! something other than the operator directly before, redacts one mark, and asks two things of
//! the written page: that the mark is gone, and that every other mark stands where it stood. The
//! expected values are the clauses', named at each test.

#![expect(
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic,
    reason = "test code: a fixture that cannot be read must fail loudly, and every index is into a \
              list the fixture itself states"
)]

use std::fmt::Write as _;

use pdf_syntax::{Document, Limits};
use pdf_transform::redact::RedactPlan;
use pdf_transform::{Budget, MemorySinks, Origin, Plan, Policy, Report, Source, apply};

mod support;

/// Writes `objects` (numbered from one) into a §7.5.4 cross-referenced file.
fn assemble(objects: &[String]) -> Vec<u8> {
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (index, object) in objects.iter().enumerate() {
        offsets.push(out.len());
        let _ = writeln!(out, "{} 0 obj\n{object}\nendobj", index + 1);
    }
    let at = out.len();
    let size = objects.len() + 1;
    let _ = writeln!(out, "xref\n0 {size}\n0000000000 65535 f ");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{at}\n%%EOF\n"
    );
    out.into_bytes()
}

/// A stream object's text with its `/Length` stated.
fn stream(entries: &str, data: &str) -> String {
    format!(
        "<< {entries} /Length {} >>\nstream\n{data}\nendstream",
        data.len()
    )
}

/// A one-page document 200 points square: `resources` is the text of the page's own `/Resources`,
/// `region` the `/Rect` of its one `/Redact` annotation, and `more` the objects from number 6 on.
fn page(content: &str, resources: &str, region: &str, more: &[&str]) -> Vec<u8> {
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << {resources} >> \
             /Contents 4 0 R /Annots [5 0 R] >>"
        ),
        stream("", content),
        format!("<< /Type /Annot /Subtype /Redact /Rect [{region}] >>"),
    ];
    objects.extend(more.iter().map(|object| (*object).to_owned()));
    assemble(&objects)
}

/// Two pages 200 points square, the first redacted over `region`: `tree` is what the `/Pages` node
/// adds, `pages` what each page adds beside its content, and `more` the objects from number 8 on.
fn two_pages(
    tree: &str,
    pages: [&str; 2],
    content: [&str; 2],
    region: &str,
    more: &[String],
) -> Vec<u8> {
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        format!("<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 {tree} >>"),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] {} /Contents 5 0 R \
             /Annots [7 0 R] >>",
            pages[0]
        ),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] {} /Contents 6 0 R >>",
            pages[1]
        ),
        stream("", content[0]),
        stream("", content[1]),
        format!("<< /Type /Annot /Subtype /Redact /Rect [{region}] >>"),
    ];
    objects.extend(more.iter().cloned());
    assemble(&objects)
}

/// Applies the document's redactions under the default policy, and the file written, if one was.
fn redact(bytes: &[u8]) -> (Report, Option<Vec<u8>>) {
    let sinks = MemorySinks::new();
    let report = apply(
        &Plan::Redact(RedactPlan {
            source: 0,
            names: "out.pdf".parse().expect("a pattern"),
            image_samples: None,
            on_refusal: pdf_transform::redact::OnRefusal::WriteNothing,
        }),
        &[Source::new(bytes.to_vec())],
        &sinks,
        &Policy::default(),
        &Budget::default(),
    )
    .expect("the redaction runs");
    let out = sinks.into_outputs().pop().map(|(_, bytes)| bytes);
    (report, out)
}

/// [`redact`] where a file must be written.
fn redacted(bytes: &[u8]) -> (Report, Vec<u8>) {
    let (report, out) = redact(bytes);
    let out = out.unwrap_or_else(|| panic!("no file was written: {:?}", report.refused));
    (report, out)
}

fn open(bytes: &[u8]) -> Document {
    Document::open_with_limits(bytes.to_vec(), Limits::DEFAULT).expect("it opens")
}

/// Whether the reference backend leaves page one's paper white at a page point.
fn blank_at(bytes: &[u8], x: u32, y: u32) -> bool {
    let raster = support::oracle(bytes, 0);
    let column = x * raster.width / 200;
    let row = raster.height - 1 - y * raster.height / 200;
    let at = usize::try_from((row * raster.width + column) * 4).expect("a raster index");
    raster.data[at..at + 3] == [255, 255, 255]
}

/// Where each code page one shows is placed, by its text.
fn placed(bytes: &[u8]) -> Vec<(String, [f32; 8])> {
    let document = open(bytes);
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let shown = pdf_model::interpret(&document, &page);
    shown
        .text_layer
        .iter()
        .map(|glyph| (shown.text[glyph.span.clone()].to_owned(), glyph.quad))
        .collect()
}

/// Asserts that `B` stands in the written file where it stood in the source, and that no `A` does.
fn b_stands_and_a_is_gone(source: &[u8], out: &[u8]) {
    let find = |bytes: &[u8]| {
        placed(bytes)
            .into_iter()
            .find(|(text, _)| text == "B")
            .expect("B is shown")
            .1
    };
    for (was, is) in find(source).iter().zip(find(out)) {
        assert!(
            (was - is).abs() < 0.01,
            "B moved: {:?} then {:?}",
            find(source),
            find(out)
        );
    }
    assert!(placed(out).iter().all(|(text, _)| text != "A"));
}

const HELVETICA: &str =
    "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>";
const COURIER: &str =
    "<< /Type /Font /Subtype /Type1 /BaseFont /Courier /Encoding /WinAnsiEncoding >>";

/// §8.5.2.1's Table 58 has `h` leave a current point: "Appending another segment to the current
/// path shall begin a new subpath, even if the new segment begins at the endpoint reached by the
/// h operation." The curve and the lines below start at the closed subpath's first point, (20, 20).
#[test]
fn a_segment_after_a_closed_subpath_is_walked_from_that_subpath_s_start() {
    // The curve from (20, 20) to (180, 20) rises to y = 140 at x = 100, clear of the subpath
    // closed before it, which is what makes the region meet the curve alone.
    let curves = [
        "20 20 m 40 20 l 40 40 l h 20 180 180 180 180 20 c f",
        "20 20 20 20 re 20 180 180 180 180 20 c f",
        "20 20 m 40 20 l 40 40 l h 180 180 180 20 v f",
        "20 20 m 40 20 l 40 40 l h 20 180 180 20 y f",
    ];
    for content in curves {
        let source = page(content, "", "90 60 110 70", &[]);
        assert!(
            !blank_at(&source, 100, 65),
            "{content}: the curve covers the region"
        );
        let (report, out) = redacted(&source);
        let Origin::Redacted { paths, .. } = report.outputs[0].origin else {
            panic!("a redacted origin");
        };
        assert_eq!(paths, 1, "{content}: the path is cut");
        assert!(blank_at(&out, 100, 65), "{content}: the region is clear");
        assert!(!blank_at(&out, 100, 40), "{content}: the rest is painted");
    }
    // The triangle (20, 20), (20, 180), (180, 180): its first corner is the closed subpath's.
    let source = page(
        "20 20 m 40 20 l 40 40 l h 20 180 l 180 180 l f",
        "",
        "100 160 110 170",
        &[],
    );
    let (_, out) = redacted(&source);
    assert!(blank_at(&out, 105, 165));
    assert!(
        !blank_at(&out, 30, 60),
        "the triangle's lower half is painted"
    );
}

/// §7.8.2 has an operator's operands "immediately precede that operator", so of one more than it
/// takes the first is left over and the segment is the one the last two state.
#[test]
fn a_segment_with_an_operand_to_spare_is_walked() {
    let source = page("20 20 m 180 20 l 9 180 180 l f", "", "150 60 160 70", &[]);
    assert!(!blank_at(&source, 155, 65));
    let (_, out) = redacted(&source);
    assert!(blank_at(&out, 155, 65), "the region is clear");
    assert!(!blank_at(&out, 120, 65), "the rest is painted");
}

/// §8.4.2: "The Q operator shall restore the entire graphics state to its former value", the text
/// state's parameters among it (Table 51), and §8.10.1 has `Do` restore what a form set.
#[test]
fn the_text_state_a_nested_level_set_ends_with_the_level() {
    let fonts = "/Font << /F1 6 0 R /F2 7 0 R >> /XObject << /Fm 8 0 R >>";
    let inner = "BT /F2 24 Tf 2 Tc 3 Tw 50 Tz 1 Tr 20 20 Td (x) Tj ET";
    let form = stream(
        &format!("/Type /XObject /Subtype /Form /BBox [0 0 200 200] /Resources << {fonts} >>"),
        inner,
    );
    let shown = "BT 72 150 Td (AB) Tj ET";
    for nested in [format!("q {inner} Q"), "/Fm Do".to_owned()] {
        let source = page(
            &format!("/F1 12 Tf {nested} {shown}"),
            fonts,
            "72 148 78 160",
            &[HELVETICA, COURIER, &form],
        );
        let (_, out) = redacted(&source);
        b_stands_and_a_is_gone(&source, &out);
    }
}

/// The font a `Q` brings back is the one a kept code is counted under, so what describes its
/// glyphs is kept with it (§8.4.2, §9.9).
#[test]
fn a_font_still_shown_after_a_restore_keeps_what_describes_it() {
    let source = page(
        "BT /F1 12 Tf 72 150 Td (A) Tj ET q /F2 24 Tf Q BT 72 50 Td (B) Tj ET",
        "/Font << /F1 6 0 R /F2 7 0 R >>",
        "70 145 90 165",
        &[HELVETICA, COURIER],
    );
    let (_, out) = redacted(&source);
    b_stands_and_a_is_gone(&source, &out);
    let document = open(&out);
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let fonts = document.get_key(&page.resources, "Font");
    let font = document.get_key(fonts.as_dict().expect("fonts"), "F1");
    assert!(
        font.as_dict()
            .is_some_and(|font| font.get("Encoding").is_some()),
        "F1 still shows B, and was written without its /Encoding: {font:?}"
    );
}

/// §9.4.3's `"` sets the word and character spacing it is given, which stay in force after it: §9.4.4
/// moves the pen by `Tc` after every code, so the A taken out took five points with it that the B
/// keeps its distance by.
#[test]
fn the_spacing_a_quote_operator_set_is_in_force_after_it() {
    let source = page(
        "BT /F1 12 Tf 14 TL 20 164 Td 0 5 (x) \" 0 -14 Td (AB) Tj ET",
        "/Font << /F1 6 0 R >>",
        "18 130 26 145",
        &[HELVETICA],
    );
    let (_, out) = redacted(&source);
    b_stands_and_a_is_gone(&source, &out);
}

/// §9.4.4's `tx = ((w0 − Tj/1000) × Tfs + Tc + Tw) × Th`: both spacings, a code 32 taken with the A,
/// and a horizontal scale.
#[test]
fn what_is_shown_after_a_removed_word_keeps_its_place_under_both_spacings() {
    let source = page(
        "BT /F1 12 Tf 3 Tc 7 Tw 80 Tz 20 150 Td (A  B) Tj ET",
        "/Font << /F1 6 0 R >>",
        "18 148 34 170",
        &[HELVETICA],
    );
    let (_, out) = redacted(&source);
    b_stands_and_a_is_gone(&source, &out);
}

/// Table 107 makes `aw ac string "` the same as the two spacings set and the string shown by `'`, which
/// moves to the next line first. Both spacings outlast it.
#[test]
fn a_quote_operator_loses_a_letter_and_keeps_its_line_and_its_spacings() {
    for (string, after) in [("(AB)", ""), ("(Ax)", " (B) Tj")] {
        let source = page(
            &format!("BT /F1 12 Tf 14 TL 20 164 Td 2 5 {string} \"{after} ET"),
            "/Font << /F1 6 0 R >>",
            "18 148 26 160",
            &[HELVETICA],
        );
        let (_, out) = redacted(&source);
        b_stands_and_a_is_gone(&source, &out);
    }
}

/// §8.4.5's Table 57 gives a graphics state dictionary's `/Font` the font and size: "These two
/// objects correspond to the operands of the Tf operator".
#[test]
fn a_graphics_state_s_font_is_the_font_in_force() {
    let source = page(
        "/F1 12 Tf /G1 gs BT 72 150 Td (AB) Tj ET",
        "/Font << /F1 6 0 R >> /ExtGState << /G1 << /Font [7 0 R 24] >> >>",
        "72 148 82 170",
        &[HELVETICA, COURIER],
    );
    let (_, out) = redacted(&source);
    b_stands_and_a_is_gone(&source, &out);
}

/// A two by two grey image, so that a cleared sample (0) is told from a kept one.
fn picture() -> String {
    stream(
        "/Type /XObject /Subtype /Image /Width 2 /Height 2 /BitsPerComponent 8 \
         /ColorSpace /DeviceGray /Filter /ASCIIHexDecode",
        "80808080>",
    )
}

/// Asserts that the second page draws what it drew, and that the first page's region holds no
/// sample it held (a cleared sample is black).
fn only_the_first_page_changed(source: &[u8]) {
    let (_, out) = redacted(source);
    let (before, after) = (support::oracle(source, 1), support::oracle(&out, 1));
    assert!(before.data.contains(&0x80), "page two shows it");
    assert!(
        before.data == after.data,
        "the redaction of page one changed page two"
    );
    let cleared = support::oracle(&out, 0);
    assert!(
        cleared.data.iter().all(|byte| *byte != 0x80),
        "page one still shows the image's samples"
    );
}

/// An image is one page's to overwrite only where every dictionary between the page and it is that
/// page's alone. §7.7.3.4 gives a page that states no `/Resources` its ancestor's, and a reference
/// to an object that is not there states none (§7.3.10); §7.8.3 lets two pages, or two forms, name
/// one resource dictionary or one table of it.
#[test]
fn an_image_reached_through_a_shared_dictionary_is_cleared_for_one_page_only() {
    let draw = "q 100 0 0 100 50 50 cm /Im Do Q";
    let whole = "40 40 160 160";
    // A page whose /Resources names an object the file does not hold inherits the tree's.
    only_the_first_page_changed(&two_pages(
        "/Resources << /XObject << /Im 8 0 R >> >>",
        ["/Resources 99 0 R", ""],
        [draw, draw],
        whole,
        &[picture()],
    ));
    // Two forms, one a page, share a resource dictionary.
    let form = stream(
        "/Type /XObject /Subtype /Form /BBox [0 0 200 200] /Resources 10 0 R",
        draw,
    );
    only_the_first_page_changed(&two_pages(
        "",
        [
            "/Resources << /XObject << /Fm 8 0 R >> >>",
            "/Resources << /XObject << /Fm 9 0 R >> >>",
        ],
        ["/Fm Do", "/Fm Do"],
        whole,
        &[
            form.clone(),
            form,
            "<< /XObject << /Im 11 0 R >> >>".to_owned(),
            picture(),
        ],
    ));
    // Two pages share a /Pattern table, whose one cell draws the image.
    let cell = stream(
        "/Type /Pattern /PatternType 1 /PaintType 1 /TilingType 1 /BBox [0 0 200 200] \
         /XStep 200 /YStep 200 /Resources << /XObject << /Im 10 0 R >> >>",
        draw,
    );
    let painted = "/Pattern cs /P1 scn 0 0 200 200 re f";
    only_the_first_page_changed(&two_pages(
        "",
        ["/Resources << /Pattern 8 0 R >>"; 2],
        [painted, painted],
        whole,
        &["<< /P1 9 0 R >>".to_owned(), cell, picture()],
    ));
}

/// The same through a soft mask's group (§11.6.5.1): the mask of a graphics state two pages share
/// is both pages', and so is an image its group draws.
#[test]
fn an_image_in_a_shared_soft_mask_is_cleared_for_one_page_only() {
    let group = stream(
        "/Type /XObject /Subtype /Form /BBox [0 0 200 200] \
         /Group << /S /Transparency /CS /DeviceGray >> /Resources << /XObject << /Im 10 0 R >> >>",
        "q 100 0 0 100 50 50 cm /Im Do Q",
    );
    let painted = "/G1 gs 0 0 200 200 re f";
    let source = two_pages(
        "",
        ["/Resources << /ExtGState 8 0 R >>"; 2],
        [painted, painted],
        "40 40 160 160",
        &[
            "<< /G1 << /SMask << /S /Luminosity /G 9 0 R >> >> >>".to_owned(),
            group,
            picture(),
        ],
    );
    let (_, out) = redacted(&source);
    assert!(
        support::oracle(&source, 1).data == support::oracle(&out, 1).data,
        "the redaction of page one changed page two"
    );
}

/// Every warning and departure of a report, one to a line.
fn said(report: &Report) -> String {
    let warnings = report.warnings.iter().map(|warning| &warning.detail);
    let departures = report.departures.iter().map(|departure| &departure.detail);
    warnings
        .chain(departures)
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join("\n")
}

/// §8.4.3.3's Table 53 squares a projecting cap off half the line width past the endpoint, so the
/// cap's corners of a diagonal line lie half the width times √2 from its end: here at (164.1, 150)
/// for a line 20 wide ending at (150, 150). §8.4.3.5's limit of 1 leaves the cap the furthest mark.
#[test]
fn the_corner_of_a_projecting_cap_is_a_mark_the_region_can_meet() {
    let source = page(
        "1 M 2 J 20 w 50 50 m 150 150 l S",
        "",
        "163 149 166 151",
        &[],
    );
    let (report, _) = redacted(&source);
    let Origin::Redacted { paths, .. } = report.outputs[0].origin else {
        panic!("a redacted origin");
    };
    assert_eq!(paths, 1, "the stroke is cut");
}

/// A page tiled 10 by 10 shows its cell in every tile alike (§8.7.3.1), so the answer does not
/// depend on which of them the region covers.
#[test]
fn a_tile_past_the_first_ones_is_read_as_the_first_is() {
    let paints = "/Pattern cs /P1 scn 0 0 200 200 re f";
    let resources = "/Pattern << /P1 6 0 R >>";
    let entries = "/Type /Pattern /PatternType 1 /PaintType 1 /TilingType 1 /BBox [0 0 10 10] \
                   /XStep 10 /YStep 10";
    let text = stream(
        &format!("{entries} /Resources << /Font << /F1 7 0 R >> >>"),
        "BT /F1 8 Tf 1 1 Td (S) Tj ET",
    );
    for region in ["1 1 9 9", "181 181 199 199"] {
        let source = page(paints, resources, region, &[&text, HELVETICA]);
        let (report, out) = redact(&source);
        assert!(out.is_none(), "{region}: a cell's text is not edited");
        assert!(
            report.refused[0].detail.contains("its cell shows text"),
            "{region}: {:?}",
            report.refused
        );
    }
    // A cell of paths is the pattern itself, shown by the tiles outside the region, and is kept
    // whether the region covers four of them or a hundred.
    let dot = stream(&format!("{entries} /Resources << >>"), "2 2 4 4 re f");
    for region in ["181 181 199 199", "0 0 100 100"] {
        let (_, out) = redacted(&page(paints, resources, region, &[&dot]));
        assert!(!blank_at(&out, 154, 154), "{region}: the rest is painted");
    }
    // An image is samples of its own, which a hundred tiles are not read for.
    let image = stream(
        &format!("{entries} /Resources << /XObject << /Im 7 0 R >> >>"),
        "q 4 0 0 4 2 2 cm /Im Do Q",
    );
    let (_, out) = redact(&page(
        paints,
        resources,
        "0 0 100 100",
        &[&image, &picture()],
    ));
    assert!(out.is_none());
}

/// §11.6.5.1's soft mask in force is the one the outer `gs` set, whatever state its group's own
/// content sets: a copy of it made for one placement still states a mask.
#[test]
fn a_mask_whose_group_sets_a_state_of_its_own_is_copied_as_the_mask() {
    let group = stream(
        "/Type /XObject /Subtype /Form /BBox [0 0 200 200] \
         /Group << /S /Transparency /CS /DeviceGray >> \
         /Resources << /ExtGState << /G2 << /LW 3 >> >> >>",
        "/G2 gs 1 g 10 10 30 30 re f",
    );
    let source = page(
        "q /G1 gs 0 0 200 200 re f Q q 1 0 0 1 100 100 cm /G1 gs 0 0 90 90 re f Q",
        "/ExtGState << /G1 << /SMask << /S /Luminosity /G 6 0 R >> >> >>",
        "15 15 20 20",
        &[&group],
    );
    assert!(blank_at(&source, 170, 170), "the mask hides this");
    let (_, out) = redacted(&source);
    assert!(blank_at(&out, 17, 17), "the region is clear");
    for (x, y) in [(170, 170), (60, 60)] {
        assert!(
            blank_at(&out, x, y),
            "({x}, {y}) is still hidden by the mask"
        );
    }
    for (x, y) in [(30, 30), (115, 115)] {
        assert!(
            !blank_at(&out, x, y),
            "({x}, {y}) is still shown through it"
        );
    }
}

/// §12.5.6.23 has the removal take "all content identified by the redaction annotation"; one whose
/// region is not eight numbers a quadrilateral nor a rectangle (Table 195) identifies content this
/// reader cannot find, and its page is refused beside a readable one as it is alone.
#[test]
fn a_redaction_whose_region_cannot_be_read_refuses_its_page() {
    let broken = "/QuadPoints [1 2 3 4 5 6 7]";
    let stray = "/QuadPoints [10 (x) 10 50 10 50 50 10 50]";
    for region in [broken, stray] {
        for others in ["", "5 0 R "] {
            let source = page(
                "0 0 200 200 re f",
                "",
                "20 20 40 40",
                &[&format!("<< /Type /Annot /Subtype /Redact {region} >>")],
            );
            let source = String::from_utf8(source)
                .expect("the fixture is ASCII")
                .replace("/Annots [5 0 R]", &format!("/Annots [{others}6 0 R]"));
            let (report, out) = redact(source.as_bytes());
            assert!(out.is_none(), "{region}, {others:?}: a file was written");
            assert_eq!(report.refused[0].page, Some(1));
            assert!(
                report.refused[0].detail.contains("(object 6)"),
                "{:?}",
                report.refused
            );
        }
    }
}

/// §14.13 associates files with an image, a form, a page, a structure element and a marked-content
/// sequence. The first two are written again by the removal and lose theirs; the others are reached
/// in part, keep theirs, and the report names each.
#[test]
fn an_associated_file_goes_with_what_was_removed_or_is_named() {
    let file = "<< /Type /Filespec /F (source.csv) /AFRelationship /Source /EF << /F 9 0 R >> >>";
    let embedded = stream("/Type /EmbeddedFile", "SECRETDATA");
    let resources = "/XObject << /X 6 0 R >> /Properties << /Files 7 0 R >>";
    let with = |object: &str| object.replacen("<<", "<< /AF [8 0 R]", 1);
    let list = "<< >>";
    let holds = |bytes: &[u8]| {
        bytes
            .windows(b"SECRETDATA".len())
            .any(|window| window == b"SECRETDATA")
    };
    // The image, wholly in the region; and the form, met in part.
    let form = stream(
        "/Type /XObject /Subtype /Form /BBox [0 0 200 200]",
        "10 10 100 100 re f",
    );
    for (content, object) in [
        ("q 100 0 0 100 50 50 cm /X Do Q", with(&picture())),
        ("/X Do", with(&form)),
    ] {
        let source = page(
            content,
            resources,
            "60 60 80 80",
            &[&object, list, file, &embedded],
        );
        let (report, out) = redacted(&source);
        assert!(
            !holds(&out),
            "{content}: the associated file is still written"
        );
        assert!(said(&report).contains("source.csv"), "{}", said(&report));
    }
    // The page, and a sequence of its content: kept, and named.
    let bar = "10 10 100 100 re f";
    let on_page = String::from_utf8(page(
        bar,
        resources,
        "60 60 80 80",
        &[&picture(), list, file, &embedded],
    ))
    .expect("the fixture is ASCII")
    .replace("/Type /Page /Parent", "/Type /Page /AF [8 0 R] /Parent");
    let in_content = page(
        &format!("/AF /Files BDC {bar} EMC"),
        resources,
        "60 60 80 80",
        &[&picture(), "[8 0 R]", file, &embedded],
    );
    for (source, owner) in [
        (on_page.into_bytes(), "the page"),
        (in_content, "a marked-content sequence tagged /AF"),
    ] {
        let (report, out) = redacted(&source);
        assert!(holds(&out), "{owner}: it is kept");
        assert!(
            report.warnings.iter().any(|warning| {
                warning.detail.contains(owner) && warning.detail.contains("source.csv")
            }),
            "{owner}: {}",
            said(&report)
        );
    }
}

/// The same for a structure element (§14.13.6): the one whose sequence the region meets in part.
#[test]
fn a_structure_elements_associated_file_is_named() {
    let source = String::from_utf8(page(
        "/P << /MCID 0 >> BDC 10 10 100 100 re f EMC",
        "",
        "60 60 80 80",
        &[
            "<< /Type /StructTreeRoot /K 7 0 R /ParentTree << /Nums [0 [7 0 R]] >> >>",
            "<< /Type /StructElem /S /P /P 6 0 R /Pg 3 0 R /K 0 /AF [8 0 R] >>",
            "<< /Type /Filespec /F (source.csv) /EF << /F 9 0 R >> >>",
            &stream("/Type /EmbeddedFile", "SECRETDATA"),
        ],
    ))
    .expect("the fixture is ASCII")
    .replace("/Type /Catalog", "/Type /Catalog /StructTreeRoot 6 0 R")
    .replace(
        "/Type /Page /Parent",
        "/Type /Page /StructParents 0 /Parent",
    );
    let (report, _) = redacted(source.as_bytes());
    assert!(
        report
            .warnings
            .iter()
            .any(|warning| warning.detail.contains("source.csv")),
        "{}",
        said(&report)
    );
}

/// The file of what the removal took whole — a structure element (§14.13.6) or an annotation
/// (§14.13.9) — goes with it and is said, and is named as still written where the
/// `/EmbeddedFiles` tree reaches it too. The document's own (§14.13.2) and a document part's
/// (§14.13.8) are kept and named, the region having taken part of what each is associated with.
#[test]
fn every_associated_file_the_removal_touches_is_said() {
    let element = "/K 0 /AF [8 0 R]";
    let write = |catalog: &str, page_adds: &str, element: &str, redact: &str| {
        String::from_utf8(page(
            "/P << /MCID 0 >> BDC 62 62 10 10 re f EMC 10 10 20 20 re f",
            "",
            "60 60 80 80",
            &[
                "<< /Type /StructTreeRoot /K 7 0 R /ParentTree << /Nums [0 [7 0 R]] >> >>",
                &format!("<< /Type /StructElem /S /P /P 6 0 R /Pg 3 0 R {element} >>"),
                "<< /Type /Filespec /F (source.csv) /EF << /F 9 0 R >> >>",
                &stream("/Type /EmbeddedFile", "SECRETDATA"),
                "<< /Type /DPartRoot /DPartRootNode 11 0 R >>",
                "<< /Type /DPart /Parent 10 0 R /AF [8 0 R] /Start 3 0 R >>",
            ],
        ))
        .expect("the fixture is ASCII")
        .replace(
            "/Type /Catalog",
            &format!("/Type /Catalog /StructTreeRoot 6 0 R {catalog}"),
        )
        .replace(
            "/Type /Page /Parent",
            &format!("/Type /Page /StructParents 0 {page_adds} /Parent"),
        )
        .replace("/Subtype /Redact", &format!("/Subtype /Redact {redact}"))
        .into_bytes()
    };
    let named = "/Names << /EmbeddedFiles << /Names [(a) 8 0 R] >> >>";
    let on_annotation = "/AF [8 0 R]";
    let on_part = "/DPart 11 0 R";
    for (what, source, stays) in [
        ("an element", write("", "", element, ""), false),
        ("an element", write(named, "", element, ""), true),
        ("an annotation", write("", "", "/K 0", on_annotation), false),
        (
            "an annotation",
            write(named, "", "/K 0", on_annotation),
            true,
        ),
        ("the document", write("/AF [8 0 R]", "", "/K 0", ""), true),
        (
            "a part",
            write("/DPartRoot 10 0 R", on_part, "/K 0", ""),
            true,
        ),
    ] {
        let (report, out) = redacted(&source);
        let written = out.windows(10).any(|window| window == b"SECRETDATA");
        assert_eq!(written, stays, "{what}: {}", said(&report));
        let warned = report
            .warnings
            .iter()
            .any(|warning| warning.detail.contains("source.csv"));
        assert_eq!(warned, stays, "{what}: {}", said(&report));
        assert!(
            said(&report).contains("source.csv"),
            "{what}: {}",
            said(&report)
        );
    }
}

/// §12.7.5.3 lets a text field's value be a text stream, and §12.7.4.3 restates it as rich text in
/// `/RV`: a script that spells either is found as one that spells a string is.
#[test]
fn a_field_value_held_as_a_stream_is_looked_for_in_scripts() {
    let answer = |value: &str| {
        let source = String::from_utf8(page(
            "0 0 1 1 re f",
            "",
            "20 20 80 40",
            &[
                &format!(
                    "<< /Type /Annot /Subtype /Widget /FT /Tx /T (n) {value} /Rect [30 25 70 35] >>"
                ),
                "<< /S /JavaScript /JS (this.getField\\(\"n\"\\).value = \"SECRET\";) >>",
                &stream("", "SECRET"),
            ],
        ))
        .expect("the fixture is ASCII")
        .replace(
            "/Type /Catalog",
            "/Type /Catalog /OpenAction 7 0 R /AcroForm << /Fields [6 0 R] >>",
        )
        .replace("/Annots [5 0 R]", "/Annots [5 0 R 6 0 R]");
        let sinks = MemorySinks::new();
        let refusal = apply(
            &Plan::Redact(RedactPlan {
                source: 0,
                names: "out.pdf".parse().expect("a pattern"),
                image_samples: None,
                on_refusal: pdf_transform::redact::OnRefusal::WriteNothing,
            }),
            &[Source::new(source.into_bytes())],
            &sinks,
            &Policy::default(),
            &Budget::default(),
        )
        .err()
        .map(|refusal| refusal.to_string());
        (refusal, sinks.into_outputs().len())
    };
    let string = answer("/V (SECRET)");
    assert!(
        string
            .0
            .as_deref()
            .is_some_and(|why| why.contains("script")),
        "a string's value is found: {string:?}"
    );
    assert_eq!(answer("/V 8 0 R"), string, "a stream's value");
    let rich = "/RV (<body><p>SEC<b>RET</b></p></body>)";
    assert_eq!(answer(rich), string, "a rich text value");
    let numbered = "/RV (<body><p>SE&#67;&#x52;ET</p></body>)";
    assert_eq!(answer(numbered), string, "a character by its number");
}

/// Asserts that every pixel of page one a point or more clear of `region` has the colour it had.
fn unchanged_outside(source: &[u8], out: &[u8], region: [u32; 4]) {
    let (was, is) = (support::oracle(source, 0), support::oracle(out, 0));
    assert_eq!((was.width, was.height), (is.width, is.height));
    let [x0, y0, x1, y1] = region;
    for y in 0..200 {
        for x in 0..200 {
            if (x0.saturating_sub(1)..=x1).contains(&x) && (y0.saturating_sub(1)..=y1).contains(&y)
            {
                continue;
            }
            let at = |raster: &pdf_render::Raster| {
                let column = x * raster.width / 200;
                let row = raster.height - 1 - y * raster.height / 200;
                let at = usize::try_from((row * raster.width + column) * 4).expect("an index");
                [raster.data[at], raster.data[at + 1], raster.data[at + 2]]
            };
            let (before, after) = (at(&was), at(&is));
            assert!(
                before.iter().zip(after).all(|(a, b)| a.abs_diff(b) <= 1),
                "({x}, {y}) was {before:?} and is {after:?}"
            );
        }
    }
}

/// §8.5.3.3.2's rule paints a point whose winding number is not zero. The two lobes of this figure
/// of eight wind opposite ways, so their areas cancel in the sum and both are painted; the region
/// is over one corner of the lower one.
#[test]
fn a_figure_of_eight_keeps_what_the_region_does_not_cover() {
    let source = page(
        "20 20 m 180 180 l 20 180 l 180 20 l h f",
        "",
        "20 20 60 60",
        &[],
    );
    let (_, out) = redacted(&source);
    assert!(blank_at(&out, 50, 40), "the covered corner is gone");
    assert!(!blank_at(&out, 100, 150), "the other lobe is painted");
    assert!(
        !blank_at(&out, 100, 70),
        "the rest of the covered lobe is painted"
    );
    assert!(blank_at(&out, 40, 100), "between the lobes is paper");
}

/// §12.5.6.23 identifies the content in the region: the first of two placements of one shading.
/// The second, by the same name under another transform, paints as the producer wrote it, whether
/// the resources state the shading directly or name an object.
#[test]
fn a_shading_painted_again_outside_the_region_is_the_producer_s_there() {
    let shading = "<< /ShadingType 1 /ColorSpace /DeviceGray /Function 6 0 R >>";
    let function = stream(
        "/FunctionType 0 /Domain [0 1 0 1] /Range [0 1] /Size [4 4] /BitsPerSample 8",
        "PPPPPPPPPPPPPPPP",
    );
    let content = "q 20 60 60 60 re W n 60 0 0 60 20 60 cm /Sh1 sh Q \
                   q 120 60 60 60 re W n 60 0 0 60 120 60 cm /Sh1 sh Q";
    for (entry, more) in [
        (shading, vec![function.as_str()]),
        ("7 0 R", vec![function.as_str(), shading]),
    ] {
        let source = page(
            content,
            &format!("/Shading << /Sh1 {entry} >>"),
            "15 55 60 125",
            &more,
        );
        let (_, out) = redacted(&source);
        assert!(blank_at(&out, 40, 90), "{entry}: the covered part is gone");
        assert!(!blank_at(&out, 70, 90), "{entry}: the rest of it stands");
        unchanged_outside(&source, &out, [15, 55, 60, 125]);
        // The draw the region cut names data the region's share of is gone from.
        let document = open(&out);
        let page = pdf_model::Pages::new(&document).get(0).expect("page one");
        let shadings = document.get_key(&page.resources, "Shading");
        let names = shadings.as_dict().expect("a table").iter().count();
        assert_eq!(
            names, 2,
            "{entry}: the producer's entry and the replacement"
        );
    }
}

/// A function-based shading over the unit square, and the function it samples as object 6.
const SQUARE: &str = "<< /ShadingType 1 /ColorSpace /DeviceGray /Function 6 0 R >>";

fn dark_samples() -> String {
    stream(
        "/FunctionType 0 /Domain [0 1 0 1] /Range [0 1] /Size [4 4] /BitsPerSample 8",
        "PPPPPPPPPPPPPPPP",
    )
}

/// The names page one's `/Shading` table holds.
fn shading_names(bytes: &[u8]) -> Vec<String> {
    let document = open(bytes);
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let table = document.get_key(&page.resources, "Shading");
    let table = table.as_dict().expect("a table");
    table.iter().map(|(name, _)| name.to_string()).collect()
}

/// §12.5.6.23 removes the content the region identifies and no other. The first square is under
/// the region whole, so nothing of its `sh` is left to name a replacement, and the same shading
/// painted under another transform is the producer's in every pixel.
#[test]
fn a_shading_cut_whole_leaves_its_other_placement_as_it_was() {
    let function = dark_samples();
    let content = "q 20 60 60 60 re W n 60 0 0 60 20 60 cm /Sh1 sh Q \
                   q 120 60 60 60 re W n 60 0 0 60 120 60 cm /Sh1 sh Q";
    for (entry, more) in [
        (SQUARE, vec![function.as_str()]),
        ("7 0 R", vec![function.as_str(), SQUARE]),
    ] {
        let resources = format!("/Shading << /Sh1 {entry} >>");
        let source = page(content, &resources, "15 55 90 125", &more);
        let (_, out) = redacted(&source);
        assert!(
            blank_at(&out, 50, 90),
            "{entry}: the covered square is gone"
        );
        assert!(!blank_at(&out, 150, 90), "{entry}: the other square stands");
        unchanged_outside(&source, &out, [15, 55, 90, 125]);
        assert_eq!(shading_names(&out).len(), 1, "{entry}: nothing is added");
    }
}

/// §12.5.6.23 removes the content the region identifies and no other. The page's square loses what
/// lies under the region, and what a tile shows there is not the square's: the pattern's cell
/// paints with the same shading at another place, one tile of it under the region and one clear of
/// it, so the cell is kept (§8.7.3.1) and with it the producer's shading, which the page's copy
/// may not take the place of; the same where no tile meets the region and no cell is walked.
#[test]
fn a_shading_a_kept_cell_paints_too_is_cut_where_the_page_paints_it() {
    let function = dark_samples();
    let shading = "<< /Type /Pattern /PatternType 2 /Matrix [60 0 0 60 20 60] /Shading 9 0 R >>";
    let cell = stream(
        "/Type /Pattern /PatternType 1 /PaintType 1 /TilingType 1 /BBox [0 0 100 100] \
         /XStep 100 /YStep 100 /Matrix [1 0 0 1 -20 0] \
         /Resources << /Pattern << /Sh1 7 0 R >> >>",
        "/Pattern cs /Sh1 scn 20 60 60 60 re f",
    );
    let square = "/Pattern cs /Sh1 scn 20 60 60 60 re f";
    let tiles = "/Pattern cs /P1 scn 20 75 10 5 re 110 70 60 20 re f";
    let clear = "/Pattern cs /P1 scn 110 70 40 20 re f";
    for content in [
        format!("{square} {tiles}"),
        format!("{tiles} {square}"),
        format!("{square} {clear}"),
    ] {
        let source = page(
            &content,
            "/Pattern << /Sh1 7 0 R /P1 8 0 R >>",
            "15 55 60 125",
            &[&function, shading, &cell, SQUARE],
        );
        let (report, out) = redacted(&source);
        // The producer's shading is still in the file, and part of it nothing shows any more.
        assert!(
            report
                .warnings
                .iter()
                .any(|warning| warning.detail.contains("still in this file")
                    && warning.detail.contains("the shading or pattern object 7")),
            "{:?}",
            report.warnings
        );
        assert!(blank_at(&out, 40, 80), "the covered part is gone");
        assert!(!blank_at(&out, 70, 90), "the rest of the square stands");
        assert!(!blank_at(&out, 130, 80), "the other tile stands");
        unchanged_outside(&source, &out, [15, 55, 60, 125]);
    }
}

/// §7.8.3 has a form that states no `/Resources` resolve its names in the page's. The form paints
/// the page's shading outside the region while the page's own `sh` is cut, whole or in part.
#[test]
fn a_shading_a_form_paints_by_the_pages_name_is_the_producer_s_there() {
    let function = dark_samples();
    let form = stream(
        "/Type /XObject /Subtype /Form /BBox [0 0 200 200]",
        "q 120 60 60 60 re W n 60 0 0 60 120 60 cm /Sh1 sh Q",
    );
    for content in [
        "/X Do q 20 60 60 60 re W n 60 0 0 60 20 60 cm /Sh1 sh Q",
        "q 20 60 60 60 re W n 60 0 0 60 20 60 cm /Sh1 sh Q /X Do",
    ] {
        for region in ["15 55 60 125", "15 55 90 125"] {
            for (entry, more) in [
                (SQUARE, vec![function.as_str(), form.as_str()]),
                ("8 0 R", vec![function.as_str(), form.as_str(), SQUARE]),
            ] {
                let resources = format!("/Shading << /Sh1 {entry} >> /XObject << /X 7 0 R >>");
                let source = page(content, &resources, region, &more);
                let (_, out) = redacted(&source);
                assert!(blank_at(&out, 40, 90), "{entry}: the covered part is gone");
                unchanged_outside(&source, &out, [15, 55, 90, 125]);
            }
        }
    }
}

/// A form's direct entry is the form's own (§7.8.3, Table 93), whatever the page calls one of the
/// same name. The two pages share one resource dictionary; the form of page one draws its `/Sh1`
/// outside the region and nothing draws the page's outside it, so the shared table keeps no copy of
/// what the region covered.
#[test]
fn a_forms_own_shading_does_not_keep_the_pages_of_the_same_name() {
    let samples = |data: &str| {
        stream(
            "/FunctionType 0 /Domain [0 1 0 1] /Range [0 1] /Size [4 4] /BitsPerSample 8",
            data,
        )
    };
    let more = [
        format!(
            "<< /Shading << /Sh1 {} >> /XObject << /X 10 0 R >> >>",
            SQUARE.replace("6 0 R", "9 0 R")
        ),
        samples("SECRETSECRETSECR"),
        stream(
            &format!(
                "/Type /XObject /Subtype /Form /BBox [0 0 200 200] /Resources << /Shading << /Sh1 \
                 {} >> >>",
                SQUARE.replace("6 0 R", "11 0 R")
            ),
            "q 120 60 60 60 re W n 60 0 0 60 120 60 cm /Sh1 sh Q",
        ),
        samples("PPPPPPPPPPPPPPPP"),
    ];
    let source = two_pages(
        "",
        ["/Resources 8 0 R", "/Resources 8 0 R"],
        [
            "/X Do q 20 60 60 60 re W n 60 0 0 60 20 60 cm /Sh1 sh Q",
            "0 0 10 10 re f",
        ],
        "15 55 90 125",
        &more,
    );
    let (_, out) = redacted(&source);
    assert!(
        !out.windows(12).any(|window| window == b"SECRETSECRET"),
        "the samples the region covered are still written"
    );
}

/// §11.7.4.4: "the combined fill and stroke shall be treated as a single graphics object, as if
/// they were enclosed in a transparency group". What the region leaves of a path painted by `B` is
/// still one object, so the inner half of its outline has the colour it had, whichever of the
/// states that show a fill through a stroke is in force.
#[test]
fn a_translucent_fill_and_stroke_are_one_object_after_the_cut() {
    let mask = stream(
        "/Type /XObject /Subtype /Form /BBox [0 0 200 200] \
         /Group << /S /Transparency /CS /DeviceGray >>",
        "0.5 g 0 0 200 200 re f",
    );
    let soft = "/SMask << /S /Luminosity /G 6 0 R >>";
    for (state, colours, width) in [
        ("/ca 0.5 /CA 0.5", "0 0 1 rg 1 0 0 RG", 20),
        ("/ca 0.3 /CA 0.8", "0 0 1 rg /CS0 CS 1 0 0 SC", 20),
        ("/BM /Multiply", "0 1 1 rg 1 1 0 RG", 20),
        ("/BM [/Screen /Normal] /ca 0.6", "0 0 1 rg 1 0 0 RG", 20),
        ("/ca 0.5 /CA 0.5 /OP true", "0.5 0 0 0 k 0 0.5 0 0 K", 20),
        (soft, "0 0 1 rg 1 0 0 RG", 20),
        ("/ca 0.5 /CA 0.5", "0 0 1 rg 1 0 0 RG", 0),
        ("/CA 0.5", "0 0 1 rg 1 0 0 RG", 20),
    ] {
        let source = page(
            &format!("0.9 1 0.9 rg 0 0 200 200 re f {colours} /G1 gs {width} w 40 40 120 120 re B"),
            &format!("/ExtGState << /G1 << {state} >> >> /ColorSpace << /CS0 /DeviceRGB >>"),
            "20 20 60 60",
            &[&mask],
        );
        let (report, out) = redacted(&source);
        let Origin::Redacted { paths, .. } = report.outputs[0].origin else {
            panic!("a redacted origin");
        };
        // The soft mask's own rectangle is a third.
        let cut = if state == soft { 3 } else { 2 };
        assert_eq!(paths, cut, "{state}: the paper and the path are cut");
        if state != soft {
            unchanged_outside(&source, &out, [20, 20, 60, 60]);
            continue;
        }
        // Half red over the paper's (0.9, 1, 0.9), with no blue of the fill under it.
        let raster = support::oracle(&out, 0);
        let at = usize::try_from(
            (99 * raster.height / 200 * raster.width + 155 * raster.width / 200) * 4,
        )
        .expect("an index");
        let shown = &raster.data[at..at + 3];
        assert!(
            shown
                .iter()
                .zip([242u8, 127, 115])
                .all(|(a, b)| a.abs_diff(b) <= 1),
            "{shown:?}"
        );
    }
}

/// The group the two cuts are painted in would move a pattern (§8.7.3.1), so a path painted in one
/// is refused by name; an opaque one needs no group and is cut.
#[test]
fn a_translucent_fill_and_stroke_in_a_pattern_are_refused_by_name() {
    let resources = |alpha: &str| {
        format!(
            "/ExtGState << /G1 << /CA {alpha} >> >> /Pattern << /P1 << /PatternType 2 /Shading \
             << /ShadingType 2 /ColorSpace /DeviceGray /Coords [0 0 200 0] /Function \
             << /FunctionType 2 /Domain [0 1] /N 1 /C0 [0] /C1 [0.5] >> >> >> >>"
        )
    };
    let content = "/Pattern cs /P1 scn /G1 gs 20 w 40 40 120 120 re B";
    let (report, out) = redact(&page(content, &resources("0.5"), "20 20 60 60", &[]));
    assert!(out.is_none());
    let refused = report.refused.iter().map(|declined| &declined.detail);
    assert!(refused.clone().any(|why| why.contains("§11.7.4.4")));
    let opaque = page(content, &resources("1"), "20 20 60 60", &[]);
    let (_, out) = redacted(&opaque);
    unchanged_outside(&opaque, &out, [20, 20, 60, 60]);
}

/// The fixture of the tests below: a tiling pattern of a square cell `side` points wide that draws a
/// square of 20 in its lower left, and `content` painting with it over a region on that square.
fn tiled_over(content: &str, side: u32, more: &str) -> Vec<u8> {
    let cell = stream(
        &format!(
            "/Type /Pattern /PatternType 1 /PaintType 1 /TilingType 1 /BBox [0 0 {side} {side}] \
             /XStep {side} /YStep {side} /Resources << >>"
        ),
        "10 10 20 20 re f",
    );
    page(
        &format!("/Pattern cs /P1 scn /Pattern CS /P1 SCN {content}"),
        &format!("/Pattern << /P1 6 0 R >> {more}"),
        "5 5 35 35",
        &[&cell, "<< /Type /ExtGState /ca 0 >>"],
    )
}

/// **A covered mark stays in a cell only where another tile shows it** (ISO 32000-2 §8.7.3.1,
/// §12.5.6.23). A box that touches a second tile shows nothing of its drawing, nor does a path that
/// is no rectangle, a clip, the page's edge or a form's box that leaves it out, or an area another
/// subpath takes away: the page is refused by name.
#[test]
fn a_cell_is_kept_only_where_a_clear_tile_shows_what_the_region_covers() {
    for content in [
        "0 0 100.01 100 re f",
        "0 0 100 100 re f",
        "0 0 105 100 re f",
        // The rectangle's outline: a band ten wide, half of it past the tile.
        "10 w 5 5 90 90 re S",
        // An L that covers the first tile and passes below the drawing in the second.
        "0 0 m 200 0 l 200 5 l 100 5 l 100 100 l 0 100 l h f",
        "0 0 m 200 0 l 0 100 l h f",
        "q 0 0 105 200 re W n 0 0 200 100 re f Q",
        "q 0 0 m 200 0 l 0 200 l h W n 0 0 200 100 re f Q",
        "0 0 200 100 re 105 5 40 40 re f*",
    ] {
        let (report, out) = redact(&tiled_over(content, 100, ""));
        assert!(
            out.is_none(),
            "{content}: the covered drawing is in the cell"
        );
        assert!(
            report.refused[0].detail.contains("does not rewrite a cell"),
            "{content}: {:?}",
            report.refused
        );
    }
    // What a clear tile shows whole is the pattern itself, and stays: in full, in the part the
    // region covers, past a joint of two rectangles, and in a band of a stroke.
    for content in [
        "0 0 200 100 re f",
        "0 0 135 100 re f",
        "0 0 100 100 re 100 0 100 100 re f",
        "q 0 0 200 100 re W n 0 0 200 200 re f Q",
        "80 w 0 40 m 200 40 l S",
    ] {
        let source = tiled_over(content, 100, "");
        let (_, out) = redacted(&source);
        assert!(blank_at(&out, 20, 20), "{content}: the region is clear");
        assert!(!blank_at(&out, 120, 20), "{content}: the other tile stands");
        unchanged_outside(&source, &out, [5, 5, 35, 35]);
    }
}

/// The same past the page's edge, inside a form's box and under an alpha of 0: a tile nobody sees
/// shows nothing.
#[test]
fn a_tile_nobody_sees_shows_nothing_of_a_cell() {
    let (_, out) = redact(&tiled_over("0 0 400 200 re f", 200, ""));
    assert!(out.is_none(), "the second tile is past the page");

    let (_, out) = redact(&tiled_over(
        "/G1 gs 0 0 200 100 re f",
        100,
        "/ExtGState << /G1 7 0 R >>",
    ));
    assert!(out.is_none(), "the fill is transparent");

    for (bounds, is_seen) in [("[0 0 105 100]", false), ("[0 0 200 100]", true)] {
        let cell = stream(
            "/Type /Pattern /PatternType 1 /PaintType 1 /TilingType 1 /BBox [0 0 100 100] \
             /XStep 100 /YStep 100 /Resources << >>",
            "10 10 20 20 re f",
        );
        let form = stream(
            &format!(
                "/Type /XObject /Subtype /Form /BBox {bounds} \
                 /Resources << /Pattern << /P1 7 0 R >> >>"
            ),
            "/Pattern cs /P1 scn 0 0 200 100 re f",
        );
        let (_, out) = redact(&page(
            "/X Do",
            "/XObject << /X 6 0 R >>",
            "5 5 35 35",
            &[&form, &cell],
        ));
        assert_eq!(out.is_some(), is_seen, "{bounds}");
    }
}

/// An image in a cell drawn once is cleared in place, and marks that show the cell at another tile
/// would lose the samples there, before the cut or after it: the page is refused. Marks that show
/// the same tile lose nothing they showed outside the region.
#[test]
fn an_image_a_second_path_shows_through_the_pattern_is_not_cleared_there() {
    let cell = stream(
        "/Type /Pattern /PatternType 1 /PaintType 1 /TilingType 1 /BBox [0 0 100 100] \
         /XStep 100 /YStep 100 /Resources << /XObject << /Im 7 0 R >> >>",
        "q 80 0 0 80 10 10 cm /Im Do Q",
    );
    for (paths, is_written) in [
        ("0 0 100 100 re f 100 0 100 100 re f", false),
        ("100 0 100 100 re f 0 0 100 100 re f", false),
        ("0 0 100 100 re f 80 80 15 15 re f", true),
    ] {
        let (report, out) = redact(&page(
            &format!("/Pattern cs /P1 scn {paths}"),
            "/Pattern << /P1 6 0 R >>",
            "20 20 60 60",
            &[&cell, &picture()],
        ));
        assert_eq!(out.is_some(), is_written, "{paths}: {:?}", report.refused);
        if !is_written {
            assert!(
                report.refused[0].detail.contains("at another tile"),
                "{paths}: {:?}",
                report.refused
            );
        }
    }
}

/// A form the region misses at one placement keeps its object, and the reader is told what is left
/// in the file wherever that placement stands (§12.5.6.23, ADR 10538).
#[test]
fn a_form_kept_for_another_placement_is_named_wherever_that_is() {
    let form = stream(
        "/Type /XObject /Subtype /Form /BBox [0 0 50 50] /Resources << >>",
        "10 10 20 20 re f",
    );
    for second in [
        "1 0 0 1 100 100 cm /X Do",
        "1 0 0 1 180 180 cm /X Do",
        "100 100 5 5 re W n 1 0 0 1 100 100 cm /X Do",
    ] {
        let source = page(
            &format!("q /X Do Q q {second} Q"),
            "/XObject << /X 6 0 R >>",
            "5 5 25 35",
            &[&form],
        );
        let (report, _) = redacted(&source);
        let named = report.warnings.iter().any(|warning| {
            warning
                .detail
                .contains("still in this file: the form object 6 is")
        });
        assert!(named, "{second}: {:?}", report.warnings);
    }
}

/// Every decoded stream of the file whose dictionary states `key` as the name `value`.
fn streams_with(bytes: &[u8], key: &str, value: &str) -> Vec<Vec<u8>> {
    let document = open(bytes);
    (1..64)
        .filter_map(|number| {
            let object = document.get(pdf_syntax::object::ObjectId::new(number, 0));
            let stream = object.as_stream()?;
            let named = document.get_key(&stream.dict, key);
            (named.as_name()?.as_bytes() == value.as_bytes()).then(|| {
                document
                    .decoded_stream_data(stream)
                    .map(|data| data.to_vec())
            })?
        })
        .collect()
}

/// A tiling pattern of one image 80 points square and eight samples a side, at (110, 0) of a cell
/// that repeats every 400 points; and the image, as the object after it.
fn one_image_cell(number: usize) -> [String; 2] {
    let cell = stream(
        &format!(
            "/Type /Pattern /PatternType 1 /PaintType 1 /TilingType 1 /BBox [0 0 200 200] \
             /XStep 400 /YStep 400 /Resources << /XObject << /Im {} 0 R >> >>",
            number + 1
        ),
        "q 80 0 0 80 110 0 cm /Im Do Q",
    );
    let image = stream(
        "/Type /XObject /Subtype /Image /Width 8 /Height 8 /BitsPerComponent 8 \
         /ColorSpace /DeviceGray",
        &"P".repeat(64),
    );
    [cell, image]
}

/// Asserts that the one image of a [`one_image_cell`] lost what the region `120 20 160 60` covers
/// and kept what stands clear of it.
fn the_cells_image_is_cleared_there(out: &[u8], case: &str) {
    let images = streams_with(out, "Subtype", "Image");
    let grey: Vec<_> = images.iter().filter(|data| data.len() == 64).collect();
    assert_eq!(
        grey.len(),
        1,
        "{case}: the producer's image is left beside it"
    );
    // The region covers the columns 1 to 4 and, from the top, the rows 2 to 5.
    for (row, column, is_kept) in [(2, 1, false), (5, 4, false), (3, 6, true), (7, 2, true)] {
        assert_eq!(
            grey[0][row * 8 + column] == b'P',
            is_kept,
            "{case}: sample {column} of row {row}"
        );
    }
}

/// A stencil mask is painted in the current colour (ISO 32000-2 §8.9.6.2), so in a pattern it shows
/// the pattern's own marks, and §12.5.6.23 removes those under the region: "clipping or image masks
/// shall not be used to hide that data".
#[test]
fn a_stencil_painted_in_a_pattern_shows_the_pattern() {
    let [cell, image] = one_image_cell(6);
    let mask = stream(
        "/Type /XObject /Subtype /Image /ImageMask true /Width 1 /Height 1 /BitsPerComponent 1 \
         /Filter /ASCIIHexDecode",
        "00>",
    );
    for paints in [
        "q 200 0 0 200 0 0 cm /M Do Q",
        "q 200 0 0 200 0 0 cm BI /W 1 /H 1 /IM true /BPC 1 /F /AHx ID 00> EI Q",
    ] {
        let (_, out) = redacted(&page(
            &format!("/Pattern cs /P1 scn {paints}"),
            "/Pattern << /P1 6 0 R >> /XObject << /M 8 0 R >>",
            "120 20 160 60",
            &[&cell, &image, &mask],
        ));
        the_cells_image_is_cleared_there(&out, paints);
    }

    // A shading pattern's located data goes the same way.
    let pattern = "<< /Type /Pattern /PatternType 2 /Matrix [200 0 0 200 0 0] /Shading \
                   << /ShadingType 1 /ColorSpace /DeviceGray /Function 7 0 R >> >>";
    let (_, out) = redacted(&page(
        "/Pattern cs /P1 scn q 200 0 0 200 0 0 cm /M Do Q",
        "/Pattern << /P1 6 0 R >> /XObject << /M 8 0 R >>",
        "20 20 120 120",
        &[pattern, &fine_samples(), &mask],
    ));
    assert!(!holds_the_samples(&out), "the producer's samples are left");

    // Clear of every region, a stencil shows a tile whose image may not be cleared for the other.
    let [cell, image] = one_image_cell(6);
    let cell = cell
        .replace("/XStep 400", "/XStep 100")
        .replace("[0 0 200 200]", "[110 0 190 80]");
    let (report, out) = redact(&page(
        "/Pattern cs /P1 scn 110 0 80 80 re f q 80 0 0 80 10 0 cm /M Do Q",
        "/Pattern << /P1 6 0 R >> /XObject << /M 8 0 R >>",
        "120 20 160 60",
        &[&cell, &image, &mask],
    ));
    assert!(out.is_none(), "{:?}", report.warnings);
    assert!(
        report.refused[0].detail.contains("at another tile"),
        "{:?}",
        report.refused
    );
}

/// A function of two inputs sampled ten times each way, so that over the 200 points of a page the
/// cells of several samples lie wholly inside a region of 60.
fn fine_samples() -> String {
    stream(
        "/FunctionType 0 /Domain [0 1 0 1] /Range [0 1] /Size [10 10] /BitsPerSample 8",
        &"P".repeat(100),
    )
}

/// Whether a stream of the file still states [`fine_samples`] whole.
fn holds_the_samples(bytes: &[u8]) -> bool {
    let document = open(bytes);
    (1..64).any(|number| {
        let object = document.get(pdf_syntax::object::ObjectId::new(number, 0));
        object
            .as_stream()
            .and_then(|stream| document.decoded_stream_data(stream))
            .is_some_and(|data| data.trim_ascii_end() == "P".repeat(100).as_bytes())
    })
}

/// `scn` names a pattern in its own stream's resources and §8.7.3.1 places it against that stream;
/// a form inherits the colour (§8.10.1) and neither renames nor moves it.
#[test]
fn a_pattern_a_form_inherits_is_the_one_its_page_selected() {
    let [cell, image] = one_image_cell(6);
    // The form's own `/P1` draws nothing under the region.
    let other = stream(
        "/Type /Pattern /PatternType 1 /PaintType 1 /TilingType 1 /BBox [0 0 5 5] /XStep 400 \
         /YStep 400 /Resources << >>",
        "0 0 1 1 re f",
    );
    for resources in ["", "/Resources << /Pattern << /P1 9 0 R >> >>"] {
        let form = stream(
            &format!("/Type /XObject /Subtype /Form /BBox [0 0 100 100] {resources}"),
            "0 0 100 100 re f",
        );
        let (_, out) = redacted(&page(
            "/Pattern cs /P1 scn 1 0 0 1 100 0 cm /X Do",
            "/Pattern << /P1 6 0 R >> /XObject << /X 8 0 R >>",
            "120 20 160 60",
            &[&cell, &image, &form, &other],
        ));
        the_cells_image_is_cleared_there(&out, resources);
    }
}

/// The same of a shading pattern, whose located data is destroyed in the stream that names it: the
/// page draws what it drew outside the region and holds no whole copy of the samples.
#[test]
fn a_shading_pattern_a_form_inherits_is_cut_where_its_page_names_it() {
    let pattern = "<< /Type /Pattern /PatternType 2 /Matrix [200 0 0 200 0 0] /Shading \
                   << /ShadingType 1 /ColorSpace /DeviceGray /Function 7 0 R >> >>";
    let form = stream(
        "/Type /XObject /Subtype /Form /BBox [0 0 100 200] /Resources << >>",
        "0 0 100 200 re f",
    );
    for entry in ["6 0 R", pattern] {
        let source = page(
            "/Pattern cs /P1 scn q 1 0 0 1 100 0 cm /X Do Q",
            &format!("/Pattern << /P1 {entry} >> /XObject << /X 8 0 R >>"),
            "120 20 180 80",
            &[pattern, &fine_samples(), &form],
        );
        let (_, out) = redacted(&source);
        assert!(!holds_the_samples(&out), "{entry}: the samples are left");
        assert!(blank_at(&out, 140, 40), "{entry}: the covered part is gone");
        unchanged_outside(&source, &out, [120, 20, 180, 80]);
    }
}

/// A stroke cut in a form is written back as a fill, whose colour is restated in the form's own
/// names: one the page selected by a name of its own is refused rather than restated as another.
#[test]
fn a_stroke_in_a_colour_the_page_named_is_not_restated_by_a_forms_name() {
    let form = stream(
        "/Type /XObject /Subtype /Form /BBox [0 0 100 100] /Resources << >>",
        "1 J 40 w 0 40 m 100 40 l S",
    );
    for (colour, resources) in [
        (
            "/Pattern CS /P1 SCN",
            "/Pattern << /P1 << /PatternType 2 /Shading << /ShadingType 2 /ColorSpace \
             /DeviceGray /Coords [0 0 200 0] /Function << /FunctionType 2 /Domain [0 1] /N 1 \
             /C0 [0] /C1 [0.5] >> >> >> >>",
        ),
        (
            "/C1 CS 0.2 SC",
            "/ColorSpace << /C1 [/CalGray << /WhitePoint [0.95 1 1.09] >>] >>",
        ),
        // A device colour is the page's default space where it names one (§8.6.5.6).
        (
            "0.2 G",
            "/ColorSpace << /DefaultGray [/CalGray << /Whit\
             ePoint [0.95 1 1.09] /Gamma 3 >>] >>",
        ),
        (
            "/DeviceGray CS 0.2 SC",
            "/ColorSpace << /DefaultGray [/CalGray << /Whit\
             ePoint [0.95 1 1.09] /Gamma 3 >>] >>",
        ),
    ] {
        let (report, out) = redact(&page(
            &format!("{colour} 1 0 0 1 100 0 cm /X Do"),
            &format!("{resources} /XObject << /X 6 0 R >>"),
            "120 20 160 60",
            &[&form],
        ));
        assert!(out.is_none(), "{colour}");
        assert!(
            report.refused[0].detail.contains("cannot restate"),
            "{colour}: {:?}",
            report.refused
        );
    }
}

/// `W` takes effect once the path has been painted (ISO 32000-2 §8.5.4), so the stroke that sets a
/// clip is painted, pattern and all, under the clip in force before it.
#[test]
fn a_stroke_that_sets_the_clip_is_painted_outside_it() {
    let [cell, image] = one_image_cell(6);
    for painted in ["80 w 0 40 m 200 40 l W S", "40 w 170 0 100 200 re W S"] {
        let region = "120 20 160 60";
        let source = page(
            &format!("/Pattern CS /P1 SCN {painted}"),
            "/Pattern << /P1 6 0 R >>",
            region,
            &[&cell, &image],
        );
        let (report, out) = redact(&source);
        match out {
            Some(out) => the_cells_image_is_cleared_there(&out, painted),
            None => assert!(
                report.refused[0].detail.contains("8.7.3"),
                "{painted}: {:?}",
                report.refused
            ),
        }
    }
}

/// Table 75 allows any step but zero and §7.9.5 any two opposite corners of a rectangle: tiles past
/// what this removal can place, or of a box stated from its far corner, are refused or found, never
/// passed over.
#[test]
fn a_tile_that_cannot_be_placed_refuses_the_page() {
    let far = one_image_cell(6);
    let far = [
        far[0].replace("/XStep 400", "/XStep 1.5 /Matrix [1 0 0 1 -3000000 0]"),
        far[1].clone(),
    ];
    let content = "/Pattern cs /P1 scn 0 0 200 200 re f";
    let (report, out) = redact(&page(
        content,
        "/Pattern << /P1 6 0 R >>",
        "120 20 160 60",
        &[&far[0], &far[1]],
    ));
    assert!(out.is_none(), "{:?}", report.warnings);

    // Tiles 1 to 4 lay their marks on the region from the right; the range read from the box as it
    // is written ends at 0.
    let turned = stream(
        "/Type /Pattern /PatternType 1 /PaintType 1 /TilingType 1 /BBox [100 100 0 0] /XStep 10 \
         /YStep 400 /Resources << /XObject << /Im 7 0 R >> >>",
        "q 5 0 0 80 0 0 cm /Im Do Q",
    );
    let (report, out) = redact(&page(
        "/Pattern cs /P1 scn 0 0 50 50 re f",
        "/Pattern << /P1 6 0 R >>",
        "30 5 36 45",
        &[&turned, &far[1]],
    ));
    assert!(out.is_none(), "{:?}", report.warnings);
}

/// **A Type 3 glyph is painted as its own description says**, whatever the text rendering mode
/// (§9.3.6: "the text shall be rendered using the glyph descriptions in the Type 3 font"), so one
/// that fills shows the fill pattern under `1 Tr`, and one that strokes the stroking pattern under
/// `0 Tr`. The image in the cell was seen through the glyph and goes with it.
#[test]
fn a_type_3_glyph_shows_the_pattern_its_description_paints_in() {
    let [cell, image] = one_image_cell(6);
    let font = "<< /Type /Font /Subtype /Type3 /FontBBox [0 0 1000 1000] \
                /FontMatrix [0.001 0 0 0.001 0 0] /FirstChar 97 /LastChar 97 /Widths [1000] \
                /CharProcs << /a 9 0 R >> /Encoding << /Differences [97 /a] >> >>";
    let fills = "1000 0 0 0 1000 1000 d1 0 0 1000 1000 re f";
    let strokes = "1000 0 0 0 1000 1000 d1 900 w 0 500 m 1000 500 l S";
    for (glyph, colour, mode) in [
        (fills, "/Pattern cs /P1 scn", 0),
        (fills, "/Pattern cs /P1 scn", 1),
        (strokes, "/Pattern CS /P1 SCN", 0),
        (strokes, "/Pattern CS /P1 SCN", 1),
    ] {
        let bytes = page(
            &format!("{colour} BT {mode} Tr /F1 80 Tf 110 0 Td (a) Tj ET"),
            "/Pattern << /P1 6 0 R >> /Font << /F1 8 0 R >>",
            "120 20 160 60",
            &[&cell, &image, font, &stream("", glyph)],
        );
        let (report, out) = redacted(&bytes);
        assert!(report.refused.is_empty(), "{:?}", report.refused);
        the_cells_image_is_cleared_there(&out, &format!("{mode} Tr, {glyph}"));
    }
}

/// A grey picture of eight samples a side, every one of them the same.
fn grey_picture(more: &str) -> String {
    stream(
        &format!(
            "/Type /XObject /Subtype /Image /Width 8 /Height 8 /BitsPerComponent 8 \
             /ColorSpace /DeviceGray {more}"
        ),
        &"P".repeat(64),
    )
}

/// Asserts that the written page is blank or black in the middle of `region`, and is the source's a
/// point clear of every one of `regions`.
fn cut_there_and_nowhere_else(case: &str, source: &[u8], region: [u32; 4]) -> Report {
    let (report, out) = redacted(source);
    let raster = support::oracle(&out, 0);
    let [x0, y0, x1, y1] = region;
    let grey = support::oracle(source, 0);
    let at = |raster: &pdf_render::Raster| {
        let column = u32::midpoint(x0, x1) * raster.width / 200;
        let row = raster.height - 1 - u32::midpoint(y0, y1) * raster.height / 200;
        let at = usize::try_from((row * raster.width + column) * 4).expect("an index");
        raster.data[at]
    };
    assert_ne!(
        at(&raster),
        at(&grey),
        "{case}: the region shows what it did"
    );
    unchanged_outside(source, &out, region);
    report
}

/// **An object drawn twice is cut in the placement marked and nowhere else** (ISO 32000-2
/// §12.5.6.23: "remove all content identified by the redaction annotation"). §8.10.1 and §8.9.5
/// have each `Do` paint the whole object under its own transform, so what the region covers at one
/// placement is content nobody marked at the other, whichever of the ways a page has to draw one
/// image twice.
#[test]
fn an_image_drawn_twice_is_cut_where_it_was_marked() {
    let near = "q 80 0 0 80 10 10 cm /Im Do Q";
    let far = "q 80 0 0 80 110 110 cm /Im Do Q";
    let region = [20, 20, 60, 60];
    let shown = "20 20 60 60";
    let image = grey_picture("");
    for content in [format!("{near} {far}"), format!("{far} {near}")] {
        let source = page(&content, "/XObject << /Im 6 0 R >>", shown, &[&image]);
        cut_there_and_nowhere_else(&content, &source, region);
    }

    // One in a form, in the page's names or its own; both in one form drawn twice; and a form in a
    // form.
    for resources in ["", "/Resources << /XObject << /Im 6 0 R >> >>"] {
        let form = stream(
            &format!("/Type /XObject /Subtype /Form /BBox [0 0 200 200] {resources}"),
            near,
        );
        let outer = stream(
            "/Type /XObject /Subtype /Form /BBox [0 0 200 200] \
             /Resources << /XObject << /X 7 0 R >> >>",
            "q /X Do Q",
        );
        for content in [
            format!("/X Do {far}"),
            "/X Do q 1 0 0 1 100 100 cm /X Do Q".to_owned(),
            "/Y Do q 1 0 0 1 100 100 cm /Y Do Q".to_owned(),
            "q 1 0 0 1 100 100 cm /Y Do Q /Y Do".to_owned(),
        ] {
            let source = page(
                &content,
                "/XObject << /Im 6 0 R /X 7 0 R /Y 8 0 R >>",
                shown,
                &[&image, &form, &outer],
            );
            cut_there_and_nowhere_else(&format!("{resources} {content}"), &source, region);
        }
    }

    // A cell and a glyph no region meets.
    let cell = stream(
        "/Type /Pattern /PatternType 1 /PaintType 1 /TilingType 1 /BBox [0 0 100 100] \
         /XStep 100 /YStep 100 /Resources << /XObject << /Im 6 0 R >> >>",
        "q 80 0 0 80 10 10 cm /Im Do Q",
    );
    let font = "<< /Type /Font /Subtype /Type3 /FontBBox [0 0 100 100] /FontMatrix [0.01 0 0 0.01 0 0] \
                /FirstChar 97 /LastChar 97 /Widths [100] /CharProcs << /a 9 0 R >> \
                /Resources << /XObject << /Im 6 0 R >> >> /Encoding << /Differences [97 /a] >> >>";
    let glyph = stream("", "100 0 d0 q 80 0 0 80 10 10 cm /Im Do Q");
    for other in [
        "/Pattern cs /P1 scn 100 100 100 100 re f",
        "BT /F1 100 Tf 100 100 Td (a) Tj ET",
    ] {
        let source = page(
            &format!("{near} {other}"),
            "/XObject << /Im 6 0 R >> /Pattern << /P1 7 0 R >> /Font << /F1 8 0 R >>",
            shown,
            &[&image, &cell, font, &glyph],
        );
        cut_there_and_nowhere_else(other, &source, region);
    }
}

/// Both placements marked, each in another part: each loses its own part and keeps the other's.
#[test]
fn an_image_marked_differently_at_two_placements_is_cut_each_way() {
    let image = grey_picture("");
    let source = String::from_utf8(page(
        "q 80 0 0 80 10 10 cm /Im Do Q q 80 0 0 80 110 110 cm /Im Do Q",
        "/XObject << /Im 6 0 R >>",
        "10 10 50 90",
        &[&image],
    ))
    .expect("text");
    // The second region, over the upper half of the second placement, of the same length as the
    // first's /Rect so that no offset moves.
    let source = source.replace(
        "/Rect [10 10 50 90]",
        "/Rect [10 10 190 190] /QuadPoints [10 90 50 90 10 10 50 10 110 190 190 190 110 150 190 150]",
    );
    let (_, out) = redacted(source.as_bytes());
    let raster = support::oracle(&out, 0);
    let grey_at = |x: u32, y: u32| {
        let column = x * raster.width / 200;
        let row = raster.height - 1 - y * raster.height / 200;
        let at = usize::try_from((row * raster.width + column) * 4).expect("an index");
        raster.data[at] == b'P'
    };
    assert!(!grey_at(30, 70) && !grey_at(30, 30), "the left half went");
    assert!(grey_at(70, 70) && grey_at(70, 30), "the right half stands");
    assert!(
        !grey_at(130, 170) && !grey_at(170, 170),
        "the upper half went"
    );
    assert!(
        grey_at(130, 130) && grey_at(170, 130),
        "the lower half stands"
    );
}

/// §11.6.5.2's soft mask and §8.9.6.3's explicit one belong to each picture that names them: two
/// pictures of one mask, and the mask of the one not marked keeps its shape.
#[test]
fn a_mask_two_pictures_name_is_cut_for_the_one_marked() {
    let soft = stream(
        "/Type /XObject /Subtype /Image /Width 8 /Height 8 /BitsPerComponent 8 \
         /ColorSpace /DeviceGray",
        &"z".repeat(64),
    );
    let explicit = stream(
        "/Type /XObject /Subtype /Image /Width 8 /Height 8 /BitsPerComponent 1 /ImageMask true \
         /Decode [1 0] /Filter /ASCIIHexDecode",
        "FFFFFFFFFFFFFFFF>",
    );
    for (key, mask) in [("SMask", &soft), ("Mask", &explicit)] {
        let named = grey_picture(&format!("/{key} 6 0 R"));
        for content in [
            "q 80 0 0 80 10 10 cm /A Do Q q 80 0 0 80 110 110 cm /B Do Q",
            "q 80 0 0 80 110 110 cm /B Do Q q 80 0 0 80 10 10 cm /A Do Q",
            "q 80 0 0 80 10 10 cm /A Do Q q 80 0 0 80 110 110 cm /A Do Q",
        ] {
            let source = page(
                content,
                "/XObject << /A 7 0 R /B 8 0 R >>",
                "20 20 60 60",
                &[mask, &named, &named],
            );
            cut_there_and_nowhere_else(&format!("{key}: {content}"), &source, [20, 20, 60, 60]);
        }
    }
}

/// A shading's located data is each placement's own: a shading pattern the page's own path is cut
/// in and a form names by the page's `/Resources` (§7.8.3) is placed by §8.7.3.1 against the form
/// there; and one `sh` two placements of which are cut keeps at each what the other lost.
#[test]
fn a_shadings_data_are_destroyed_for_the_placement_marked() {
    let samples = fine_samples();
    let pattern = "<< /Type /Pattern /PatternType 2 /Matrix [100 0 0 100 0 0] /Shading \
                   << /ShadingType 1 /ColorSpace /DeviceGray /Function 6 0 R >> >>";
    let form = stream(
        "/Type /XObject /Subtype /Form /BBox [0 0 200 200]",
        "/Pattern cs /P1 scn 0 0 100 100 re f",
    );
    let square = "/Pattern cs /P1 scn 0 0 100 100 re f";
    let elsewhere = "q 1 0 0 1 100 100 cm /X Do Q";
    for content in [
        format!("{square} {elsewhere}"),
        format!("{elsewhere} {square}"),
    ] {
        for entry in ["7 0 R", pattern] {
            let source = page(
                &content,
                &format!("/Pattern << /P1 {entry} >> /XObject << /X 8 0 R >>"),
                "10 10 70 70",
                &[&samples, pattern, &form],
            );
            cut_there_and_nowhere_else(&format!("{entry}: {content}"), &source, [10, 10, 70, 70]);
        }
    }
    // The same stroke colour, which a cut stroke is written back in as a fill.
    let source = page(
        &format!("/Pattern CS /P1 SCN 60 w 0 50 m 100 50 l S {elsewhere}"),
        "/Pattern << /P1 7 0 R >> /XObject << /X 8 0 R >>",
        "10 10 70 70",
        &[&samples, pattern, &form],
    );
    cut_there_and_nowhere_else("stroked", &source, [10, 10, 70, 70]);

    // One shading, cut by one region at two placements that leave it different parts.
    let shading = "<< /ShadingType 1 /ColorSpace /DeviceGray /Function 6 0 R >>";
    let own = |x: u32, y: u32| {
        format!("q 1 0 0 1 {x} {y} cm 0 0 100 100 re W n 100 0 0 100 0 0 cm /Sh1 sh Q")
    };
    let paints = stream(
        "/Type /XObject /Subtype /Form /BBox [0 0 200 200] \
         /Resources << /Shading << /Sh1 7 0 R >> >>",
        &own(0, 0),
    );
    let direct = stream(
        &format!(
            "/Type /XObject /Subtype /Form /BBox [0 0 200 200] \
             /Resources << /Shading << /Sh1 {shading} >> >>"
        ),
        &own(0, 0),
    );
    let twice = "/X Do q 1 0 0 1 100 0 cm /X Do Q";
    for (content, form) in [
        (format!("{} {}", own(0, 0), own(100, 0)), &paints),
        (twice.to_owned(), &paints),
        (twice.to_owned(), &direct),
        (format!("{} q 1 0 0 1 100 0 cm /X Do Q", own(0, 0)), &paints),
    ] {
        let source = page(
            &content,
            "/Shading << /Sh1 7 0 R >> /XObject << /X 8 0 R >>",
            "30 10 170 90",
            &[&samples, shading, form],
        );
        cut_there_and_nowhere_else(&content, &source, [30, 10, 170, 90]);
    }
}

/// **An array with an element that is no number is read by the redaction as the page reads it**
/// (ADR 9988). A place in a dash array, a `/Matrix` or a `/BBox` has its own meaning, so a reader
/// that closes the gap cuts something the page does not show, or leaves what it does.
#[test]
fn an_array_that_is_not_all_numbers_is_read_as_the_page_reads_it() {
    // §8.4.3.6: "The dash array's elements shall be numbers". One that is not states no pattern,
    // and the one in force stays (ADR 3335); a negative phase is incremented until positive.
    let line = "40 w 0 50 m 200 50 l S";
    for dash in [
        "[30 (x) 30] 0 d",
        "[30 /N 30] 0 d",
        "[30 30] /N d",
        "[30 [20] 30] 0 d",
        "[9 9] [30 30] 0 d",
        "[30 30] -20 d",
        "[10 10] 0 d [30 (x) 30] 0 d",
        "/G1 gs",
        "/G2 gs",
        "/G3 gs",
        "[10 10] 0 d /G1 gs",
    ] {
        let source = page(
            &format!("{dash} {line}"),
            "/ExtGState << /G1 << /D [[30 (x) 30] 0] >> /G2 << /D [[30 30] -20] >> \
             /G3 << /D [[30 30]] >> >>",
            "10 10 30 90",
            &[],
        );
        cut_there_and_nowhere_else(dash, &source, [10, 10, 30, 90]);
    }

    // Table 93: a form's `/Matrix` is six numbers and its `/BBox` four, each in its place, and an
    // array longer than that is read as far (ADR 9883).
    for entries in [
        "/BBox [0 0 200 200] /Matrix [1 0 0 1 60 60 0]",
        "/BBox [0 0 200 200] /Matrix [1 0 0 1 60 60 (x)]",
        "/BBox [0 0 200 200 9] /Matrix [1 0 0 1 60 60]",
        "/BBox [0 0 200 200] /Matrix [1 0 (x) 0 1 60 60]",
    ] {
        let form = stream(
            &format!("/Type /XObject /Subtype /Form {entries}"),
            ".5 g 0 0 100 100 re f",
        );
        let source = page("/X Do", "/XObject << /X 6 0 R >>", "70 70 90 90", &[&form]);
        cut_there_and_nowhere_else(entries, &source, [70, 70, 90, 90]);
    }

    // Table 74's `/BBox` is a rectangle only as four numbers, and the page then clips the cell to
    // none; a cell placed by numbers moved past the gap would be another cell.
    let cell = stream(
        "/Type /Pattern /PatternType 1 /PaintType 1 /TilingType 1 /BBox [0 0 (x) 20 20] \
         /XStep 20 /YStep 20 /Resources << >>",
        ".5 g 0 0 20 20 re f",
    );
    let source = page(
        "/Pattern cs /P1 scn 0 0 100 100 re f",
        "/Pattern << /P1 6 0 R >>",
        "10 10 70 70",
        &[&cell],
    );
    let (report, out) = redact(&source);
    assert!(out.is_none(), "{report:?}");
}

/// **Text in a Type 3 font adds nothing to the clip**, so taking it out changes none and its page
/// is cut like any other. §9.3.6: "If text rendering mode is set to a value of 4, 5, 6 or 7,
/// nothing shall be added to the clipping path."
#[test]
fn type_3_text_in_a_clipping_mode_is_cut() {
    let font = "<< /Type /Font /Subtype /Type3 /FontBBox [0 0 1000 1000] \
                /FontMatrix [0.001 0 0 0.001 0 0] /FirstChar 97 /LastChar 97 /Widths [1000] \
                /CharProcs << /a 7 0 R >> /Encoding << /Differences [97 /a] >> >>";
    let glyph = stream("", "1000 0 0 0 1000 1000 d1 0 0 1000 1000 re f");
    for mode in 4..=7 {
        let source = page(
            &format!("BT {mode} Tr /F1 40 Tf 20 20 Td (aaa) Tj ET .5 g 0 150 200 40 re f"),
            "/Font << /F1 6 0 R >>",
            "65 25 95 55",
            &[font, &glyph],
        );
        // The middle one of three, a point clear of its neighbours.
        let (report, out) = redacted(&source);
        assert!(report.refused.is_empty(), "{:?}", report.refused);
        unchanged_outside(&source, &out, [59, 19, 101, 61]);
        // Mode 7 paints nothing, so the count and not the picture says which went.
        let told = format!("{:?}", report.outputs);
        assert!(told.contains("glyphs: 1"), "{mode} Tr: {told}");
    }
}

/// **Where the region takes an object at one placement and misses it at another, the producer's
/// object stays in the file and the report says so** (§12.5.6.23), on a layer (§8.11.3) or not.
#[test]
fn an_original_kept_for_another_placement_is_named() {
    let layer = "<< /Type /OCG /Name (Layer) >>";
    let image = grey_picture("");
    let near = "q 80 0 0 80 10 10 cm /Im Do Q";
    let far = "q 80 0 0 80 110 110 cm /Im Do Q";
    let form = |entries: &str, content: &str| {
        stream(
            &format!("/Type /XObject /Subtype /Form /BBox [0 0 200 200] {entries}"),
            content,
        )
    };
    let square = form("", ".5 g 10 10 80 80 re f");
    let small = "q .5 0 0 .5 100 100 cm /X Do Q";
    for (content, held, object) in [
        (format!("{near} {far}"), form("", far), "image object 7"),
        (
            format!("{near} /OC /L BDC {far} EMC"),
            form("", far),
            "image object 7",
        ),
        (
            format!("{near} /OC /L BDC /Y Do EMC"),
            form("", far),
            "image object 7",
        ),
        (
            format!("{near} /Y Do"),
            form("/OC 6 0 R", far),
            "image object 7",
        ),
        (format!("{near} /Y Do"), form("", far), "image object 7"),
        (format!("/X Do {small}"), form("", far), "form object 8"),
        (
            format!("/X Do /OC /L BDC {small} EMC"),
            form("", far),
            "form object 8",
        ),
        (
            "/X Do /Y Do".to_owned(),
            form("/OC 6 0 R", small),
            "form object 8",
        ),
    ] {
        let source = page(
            &content,
            "/Properties << /L 6 0 R >> /XObject << /Im 7 0 R /X 8 0 R /Y 9 0 R >>",
            "20 20 60 60",
            &[layer, &image, &square, &held],
        );
        let (report, _) = redacted(&source);
        let told = format!("still in this file: the {object} is");
        let mut warnings = report.warnings.iter();
        let is_said = warnings.any(|warning| warning.detail.contains(&told));
        assert!(is_said, "{content}: {:?}", report.warnings);
    }
}

/// **Nothing of what was marked stays in the file beside the copies** (§12.5.6.23: "remove all
/// traces of the specified content"). An image marked at each of two placements, one whole and one
/// in its left half: its left samples are in no object of the file, whoever names it, nor are its
/// variants, its packet, the page's thumbnail, or the revision before the last.
#[test]
fn an_image_marked_at_two_placements_leaves_nothing_of_it() {
    let row = "LLLLRRRR";
    let image = stream(
        "/Type /XObject /Subtype /Image /Width 8 /Height 8 /BitsPerComponent 8 \
         /ColorSpace /DeviceGray /SMask 7 0 R /Metadata 9 0 R \
         /Alternates [<< /Image 8 0 R >>]",
        &row.repeat(8),
    );
    let mask = stream(
        "/Type /XObject /Subtype /Image /Width 8 /Height 8 /BitsPerComponent 8 \
         /ColorSpace /DeviceGray",
        &"MMMMNNNN".repeat(8),
    );
    let variant = stream(
        "/Type /XObject /Subtype /Image /Width 8 /Height 8 /BitsPerComponent 8 \
         /ColorSpace /DeviceGray",
        &"AAAAAAAA".repeat(8),
    );
    let packet = stream("/Type /Metadata /Subtype /XML", "<x>XXXX a thumbnail</x>");
    let form = stream(
        "/Type /XObject /Subtype /Form /BBox [0 0 200 200] \
         /Resources << /XObject << /Im 6 0 R /Unused 6 0 R >> >>",
        "q 80 0 0 80 10 110 cm /Im Do Q",
    );
    let whole = "q 80 0 0 80 10 10 cm /Im Do Q";
    for (content, name) in [
        (
            format!("{whole} q 80 0 0 80 10 110 cm /Im Do Q"),
            "both on the page",
        ),
        (format!("{whole} /X Do"), "one in a form"),
        (
            format!("{whole} q 80 0 0 80 10 110 cm /Other Do Q"),
            "under two names",
        ),
    ] {
        let first = page(
            &content,
            "/XObject << /Im 6 0 R /Other 6 0 R /Never 6 0 R /X 10 0 R >>",
            "0 0 100 100",
            &[&image, &mask, &variant, &packet, &form],
        );
        // The region is a second revision's: the first has none, and is under it in the file.
        let two = "<< /Type /Annot /Subtype /Redact /Rect [0 0 100 200] \
                   /QuadPoints [0 100 100 100 0 0 100 0 0 200 50 200 0 100 50 100] >>";
        let at = first.len();
        let previous = String::from_utf8_lossy(&first)
            .rsplit("startxref\n")
            .next()
            .and_then(|tail| tail.lines().next().map(str::to_owned))
            .expect("an offset");
        let mut source = first.clone();
        source.extend_from_slice(format!("5 0 obj\n{two}\nendobj\n").as_bytes());
        let xref = source.len();
        source.extend_from_slice(
            format!(
                "xref\n5 1\n{at:010} 00000 n \ntrailer\n<< /Size 11 /Root 1 0 R /Prev {previous} \
                 >>\nstartxref\n{xref}\n%%EOF\n"
            )
            .as_bytes(),
        );
        let (report, out) = redacted(&source);
        let read = Document::open(out.clone()).expect("the output opens");
        let mut kept = out;
        for number in read.xref().object_numbers() {
            let object = read.get(pdf_syntax::ObjectId::new(number, 0));
            if let Some(data) = object
                .as_stream()
                .and_then(|stream| read.decoded_stream_data(stream))
            {
                kept.extend_from_slice(&data);
            }
        }
        for trace in ["LLLL", "MMMM", "AAAA", "XXXX"] {
            assert!(
                !kept.windows(4).any(|bytes| bytes == trace.as_bytes()),
                "{name}: {trace} is in the file: {:?}",
                report.warnings
            );
        }
        // What the second placement kept is there, so the traces were looked for where they are.
        assert!(kept.windows(4).any(|bytes| bytes == b"RRRR"), "{name}");
    }
}

/// §8.4.3.5 lets a mitre reach the miter limit times half the line width, which is 155 points for this line of 31,
/// and a straight one with butt caps has no join: it paints 15.5 points to each side and no further. The mark is
/// beside what it paints, so the line stays in the producer's own words; a second one, which the mark cuts,
/// does not.
#[test]
fn a_wide_line_no_mark_reaches_is_left_as_it_was_written() {
    let source = page(
        "31 w 100 100 m 180 100 l S 20 40 m 60 40 l S",
        "",
        "40 20 80 60",
        &[],
    );
    let (_, out) = redacted(&source);
    let document = open(&out);
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let content = String::from_utf8_lossy(&page.content(&document)).into_owned();
    assert!(content.contains("100 100 m 180 100 l S"), "{content}");
    assert!(!content.contains("20 40 m 60 40 l S"), "{content}");
}

/// §10.7.5's stroke adjustment gives a line the dots every line of its width gets, and a filled area has no such
/// thing, so what a mark leaves of a rule, of a frame and of dashes is stroked as the rest of the table is: cut
/// off square at the mark's edge, a hundredth of a point past it. A mark that covers half the width of a line,
/// and a line that crosses its edge at a slant, leave areas no line has.
#[test]
fn what_is_left_of_a_line_a_mark_crosses_is_still_a_line() {
    let left_of = |content: &str| {
        let source = page(content, "", "40 20 80 60", &[]);
        let (_, out) = redacted(&source);
        let document = open(&out);
        let page = pdf_model::Pages::new(&document).get(0).expect("page one");
        String::from_utf8_lossy(&page.content(&document)).into_owned()
    };
    let stroked = left_of("2 w 20 40 m 100 40 l S");
    for end in ["39.99 40 l", "80.01 40 m"] {
        assert!(stroked.contains(end), "{stroked}");
    }
    // The frame's two corners outside the mark keep their mitres, its lower left one where it was started too.
    let frame = left_of("2 w 20 40 100 100 re S");
    assert!(
        frame.contains("80.01 40 m\n120 40 l\n") && frame.contains("\n20 40 l\n39.99 40 l\nS"),
        "{frame}"
    );
    let dashes = left_of("2 w [10 5] 0 d 20 40 m 100 40 l S");
    assert!(
        dashes.contains("[] 0 d") && dashes.contains("39.99 40 l"),
        "{dashes}"
    );
    for area in [
        "2 w 20 60 m 100 60 l S",
        "2 w 20 30 m 100 50 l S",
        "1 J 2 w 20 40 m 100 40 l S",
    ] {
        let left = left_of(area);
        assert!(left.contains("f\nQ"), "{left}");
    }
}

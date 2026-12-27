//! What a redaction leaves of a marked thing in the file, and what its report says of it.
//!
//! §12.5.6.23 asks a processor to "remove all traces of the specified content". An object drawn at a
//! placement the region missed keeps its samples or its marks for that placement, so the file may
//! hold what was marked; the report may be silent about that only where the reader is certain to see
//! it there. Every test here looks for the marked samples, words or coordinates in the written file
//! itself, each stream decoded, and holds the report to what it finds.

#![expect(
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "test code: a fixture that cannot be read must fail loudly, and every index is into a \
              list the fixture itself states"
)]

use std::fmt::Write as _;

use pdf_syntax::{Document, ObjectId};
use pdf_transform::redact::RedactPlan;
use pdf_transform::{Budget, MemorySinks, Plan, Policy, Report, Source, apply};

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

/// Whether the file holds `trace`, in its own bytes or in what any of its streams decodes to.
fn holds(file: &[u8], trace: &str) -> bool {
    let read = Document::open(file.to_vec()).expect("the output opens");
    let within = |data: &[u8]| {
        data.windows(trace.len())
            .any(|bytes| bytes == trace.as_bytes())
    };
    within(file)
        || read.xref().object_numbers().into_iter().any(|number| {
            let object = read.get(ObjectId::new(number, 0));
            object
                .as_stream()
                .and_then(|stream| read.decoded_stream_data(stream))
                .is_some_and(|data| within(&data))
        })
}

/// Whether the report names what `object` is as kept in the file.
fn names(report: &Report, object: &str) -> bool {
    report.warnings.iter().any(|warning| {
        warning.detail.contains(&format!("{object} "))
            && warning.detail.contains("this page's region")
    })
}

/// Redacts `source` and asserts that the file still holds `trace`, and that the report says so of
/// `object` exactly where `is_said`.
fn stays(case: &str, source: &[u8], trace: &str, (object, is_said): (&str, bool)) {
    let (report, out) = redacted(source);
    assert!(
        holds(&out, trace),
        "{case}: {trace} is gone, so nothing is asked"
    );
    assert_eq!(
        names(&report, object),
        is_said,
        "{case}: {:?}",
        report.warnings
    );
}

/// Redacts `source` and asserts that the file holds nothing of `trace` and no report says it does.
fn goes(case: &str, source: &[u8], trace: &str) {
    let (report, out) = redacted(source);
    assert!(!holds(&out, trace), "{case}: {trace} stays");
    assert!(
        !report
            .warnings
            .iter()
            .any(|warning| warning.detail.contains("this page's region")),
        "{case}: {:?}",
        report.warnings
    );
}

/// A grey picture of eight samples a side: `L` in its left half and `R` in its right.
fn picture(more: &str) -> String {
    stream(
        &format!(
            "/Type /XObject /Subtype /Image /Width 8 /Height 8 /BitsPerComponent 8 \
             /ColorSpace /DeviceGray {more}"
        ),
        &"LLLLRRRR".repeat(8),
    )
}

/// A form 200 points square.
fn form(entries: &str, content: &str) -> String {
    stream(
        &format!("/Type /XObject /Subtype /Form /BBox [0 0 200 200] {entries}"),
        content,
    )
}

/// The picture where the region takes all of it, and where it takes none.
const NEAR: &str = "q 80 0 0 80 10 10 cm /Im Do Q";
const FAR: &str = "q 80 0 0 80 110 110 cm /Im Do Q";
const REGION: &str = "5 5 95 95";
const FONT: &str = "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>";

/// **A form a tiling cell or a Type 3 font also holds stays whole, and is named.** §8.7.3.1's cell
/// and §9.6.4's glyph description are streams this removal does not enter where no region meets
/// them, so what they show of the form is not known.
#[test]
fn a_form_a_cell_or_a_glyph_holds_is_named() {
    let font = "<< /Type /Font /Subtype /Type3 /FontBBox [0 0 100 100] /FontMatrix [0.01 0 0 0.01 0 0] \
                /FirstChar 97 /LastChar 97 /Widths [100] /CharProcs << /a 9 0 R >> \
                /Resources << /XObject << /X 6 0 R >> >> /Encoding << /Differences [97 /a] >> >>";
    let glyph = stream("", "100 0 d0 /X Do");
    for (marks, trace) in [
        ("20 20 40.125 40.125 re f", "40.125"),
        ("BT /F2 12 Tf 20 20 Td (SECRET) Tj ET", "(SECRET)"),
    ] {
        let held = form("/Resources << /Font << /F2 10 0 R >> >>", marks);
        // The second cell only lists the form, and draws none of it.
        for draws in ["/X Do", "0 0 9 9 re f"] {
            let cell = stream(
                "/Type /Pattern /PatternType 1 /PaintType 1 /TilingType 1 /BBox [0 0 100 100] \
                 /XStep 100 /YStep 100 /Resources << /XObject << /X 6 0 R >> >>",
                draws,
            );
            for other in [
                "/Pattern cs /P1 scn 100 100 100 100 re f",
                "BT /F1 100 Tf 100 100 Td (a) Tj ET",
            ] {
                let source = page(
                    &format!("/X Do {other}"),
                    "/XObject << /X 6 0 R >> /Pattern << /P1 7 0 R >> /Font << /F1 8 0 R >>",
                    REGION,
                    &[&held, &cell, font, &glyph, FONT],
                );
                let case = format!("{marks}, {other}, {draws}");
                // Words shown through a stream the walk does not enter refuse the page by name.
                let (report, file) = redact(&source);
                if marks.contains("Tj") && file.is_none() {
                    assert!(!report.refused.is_empty(), "{case}");
                    continue;
                }
                stays(&case, &source, trace, ("the form object 6", true));
            }
        }
    }
}

/// **A picture kept for a placement is unnamed only where that placement is certain to be seen**
/// (§12.5.6.23): each row here is a way ISO 32000-2 has of hiding all or some of it, and the marked
/// samples are whole in the file under every one.
#[test]
#[expect(
    clippy::too_many_lines,
    reason = "a table: one row for each way of hiding, all asked the same question"
)]
fn a_picture_kept_where_it_may_be_hidden_is_named() {
    let plain = picture("");
    let group = "/Group << /S /Transparency >>";
    let text = "BT /F1 60 Tf 120 120 Td (HIDE) Tj ET";
    let rows: &[(&str, String, &str, bool)] = &[
        ("nothing hides it", format!("{NEAR} {FAR}"), "", false),
        ("drawn first", format!("{FAR} {NEAR}"), "", false),
        ("in a plain form", format!("{NEAR} /Y Do"), "", false),
        (
            "a mark before it",
            format!("{NEAR} 1 g 100 100 99 99 re f {FAR}"),
            "",
            false,
        ),
        (
            "a mark clear of it",
            format!("{NEAR} {FAR} 0 120 50 50 re f"),
            "",
            false,
        ),
        // §11.6.4.4, §11.6.4.3, §11.3.5, §11.7.4.
        ("alpha 0", format!("{NEAR} q /A0 gs {FAR} Q"), "", true),
        ("half alpha", format!("{NEAR} q /A5 gs {FAR} Q"), "", true),
        ("a blend mode", format!("{NEAR} q /BM gs {FAR} Q"), "", true),
        (
            "under a soft mask",
            format!("{NEAR} q /SM gs {FAR} Q"),
            "",
            true,
        ),
        ("overprinted", format!("{NEAR} q /OP gs {FAR} Q"), "", true),
        (
            "a transfer function",
            format!("{NEAR} q /TR gs {FAR} Q"),
            "",
            true,
        ),
        // §11.4: the group's own alpha is reset inside it.
        ("in a group", format!("{NEAR} /Y Do"), group, true),
        (
            "in a group at alpha 0",
            format!("{NEAR} q /A0 gs /Y Do Q"),
            group,
            true,
        ),
        (
            "in a mask's group",
            format!("{NEAR} /MK gs 0 0 9 9 re f"),
            group,
            true,
        ),
        // §8.11.
        (
            "on a layer",
            format!("{NEAR} /OC /L BDC {FAR} EMC"),
            "",
            true,
        ),
        (
            "in a form on a layer",
            format!("{NEAR} /Y Do"),
            "/OC 9 0 R",
            true,
        ),
        // §8.5.4, §8.3.
        (
            "clipped",
            format!("{NEAR} q 110 110 9 9 re W n {FAR} Q"),
            "",
            true,
        ),
        (
            "off the page",
            format!("{NEAR} q 80 0 0 80 160 110 cm /Im Do Q"),
            "",
            true,
        ),
        (
            "a point wide",
            format!("{NEAR} q 1 0 0 1 150 150 cm /Im Do Q"),
            "",
            true,
        ),
        (
            "of no height",
            format!("{NEAR} q 80 0 0 0 110 110 cm /Im Do Q"),
            "",
            true,
        ),
        // §8.2's painting model: an opaque mark covers what is under it.
        (
            "a fill over it",
            format!("{NEAR} {FAR} 1 g 110 110 80 80 re f"),
            "",
            true,
        ),
        (
            "a fill over a part",
            format!("{NEAR} {FAR} 1 g 100 100 20 20 re f"),
            "",
            true,
        ),
        (
            "a stroke over it",
            format!("{NEAR} {FAR} 1 G 99 w 100 95 m 199 95 l S"),
            "",
            true,
        ),
        (
            "a picture over it",
            format!("{NEAR} {FAR} q 80 0 0 80 110 110 cm /Other Do Q"),
            "",
            true,
        ),
        (
            "a shading over it",
            format!("{NEAR} {FAR} /Sh sh"),
            "",
            true,
        ),
        ("text over it", format!("{NEAR} {FAR} {text}"), "", true),
        (
            "a form's fill over it",
            format!("{NEAR} {FAR} /W Do"),
            "",
            true,
        ),
        (
            "an inline image over it",
            format!("{NEAR} {FAR} q 80 0 0 80 110 110 cm BI /W 1 /H 1 /BPC 8 /CS /G ID x EI Q"),
            "",
            true,
        ),
    ];
    for (case, content, entries, is_said) in rows {
        let held = form(entries, FAR);
        let source = page(
            content,
            "/Properties << /L 9 0 R >> /Font << /F1 10 0 R >> \
             /XObject << /Im 6 0 R /Y 7 0 R /Other 8 0 R /W 11 0 R >> \
             /Shading << /Sh << /ShadingType 2 /ColorSpace /DeviceGray /Coords [0 0 200 0] \
             /Extend [true true] \
             /Function << /FunctionType 2 /Domain [0 1] /C0 [1] /C1 [1] /N 1 >> >> >> \
             /ExtGState << /A0 << /ca 0 >> /A5 << /ca .5 >> /BM << /BM /Multiply >> \
             /OP << /op true >> /TR << /TR << /FunctionType 2 /Domain [0 1] /C0 [1] /C1 [1] /N 1 >> \
             >> /MK << /SMask << /S /Luminosity /G 7 0 R >> >> \
             /SM << /SMask << /S /Luminosity /G 12 0 R >> >> >>",
            REGION,
            &[
                &plain,
                &held,
                &picture("/Name /Other"),
                "<< /Type /OCG /Name (Layer) >>",
                FONT,
                &form("", "1 g 110 110 80 80 re f"),
                &form(
                    "/Group << /S /Transparency /CS /DeviceGray >>",
                    "0 g 0 0 9 9 re f",
                ),
            ],
        );
        stays(case, &source, "LLLLRRRR", ("the image object 6", *is_said));
    }
}

/// The picture's own dictionary may hide its samples too: a mask, a stencil's one colour, a
/// `/Decode` that maps every sample to one value, a layer (§8.9.5, §8.9.6, §8.11.3.3).
#[test]
fn a_picture_whose_dictionary_may_hide_its_samples_is_named() {
    let mask = stream(
        "/Type /XObject /Subtype /Image /Width 8 /Height 8 /BitsPerComponent 8 \
         /ColorSpace /DeviceGray",
        &"z".repeat(64),
    );
    for (entries, is_said) in [
        ("/Interpolate true /Intent /Perceptual", false),
        ("/SMask 7 0 R", true),
        ("/Mask [0 200]", true),
        ("/Decode [0 0]", true),
        ("/OC 8 0 R", true),
    ] {
        let source = page(
            &format!("{NEAR} {FAR}"),
            "/XObject << /Im 6 0 R >>",
            REGION,
            &[&picture(entries), &mask, "<< /Type /OCG /Name (Layer) >>"],
        );
        stays(
            entries,
            &source,
            "LLLLRRRR",
            ("the image object 6", is_said),
        );
    }
    // §8.6.6.3: the palette may give every sample one colour.
    let indexed = picture("").replace("/DeviceGray", "[/Indexed /DeviceGray 255 9 0 R]");
    let source = page(
        &format!("{NEAR} {FAR}"),
        "/XObject << /Im 6 0 R >>",
        REGION,
        &[&indexed, &mask, FONT, &stream("", &" ".repeat(256))],
    );
    stays("indexed", &source, "LLLLRRRR", ("the image object 6", true));
}

/// An annotation's appearance is drawn over the page's content (§12.5.5), so one over the kept
/// placement may cover it; the `/Redact` annotation itself is not written.
#[test]
fn a_picture_an_annotation_may_cover_is_named() {
    for (rect, is_said) in [("110 110 190 190", true), ("0 110 50 190", false)] {
        let source = page(
            &format!("{NEAR} {FAR}"),
            "/XObject << /Im 6 0 R >>",
            REGION,
            &[
                &picture(""),
                &format!(
                    "<< /Type /Annot /Subtype /Square /Rect [{rect}] /F 4 /AP << /N 8 0 R >> >>"
                ),
                &form("", "1 g 0 0 200 200 re f"),
            ],
        );
        let source = String::from_utf8(source)
            .expect("text")
            // Of one length, so that no offset moves.
            .replace("/Annots [5 0 R] >>", "/Annots[5 0 R 7 0 R]>>")
            .replace("/Contents 4 0 R /Annots", "/Contents 4 0 R/Annots")
            .replace("[0 0 200 200] /Resources <<", "[0 0 200 200]/Resources<<");
        stays(
            rect,
            source.as_bytes(),
            "LLLLRRRR",
            ("the image object 6", is_said),
        );
    }
}

/// **A form kept for a placement the region missed is always named**: its stream may hide, clip or
/// cover any of its own marks, by as many ways as there are operators.
#[test]
fn a_form_kept_for_another_placement_is_named() {
    let words = "BT /F1 12 Tf 20 20 Td (SECRET) Tj ET";
    for (case, content) in [
        ("shown", words.to_owned()),
        ("a hidden section", format!("/OC /L BDC {words} EMC")),
        ("white paper over it", format!("{words} 1 g 0 0 90 90 re f")),
        ("invisible", format!("3 Tr {words}")),
        ("a drawing", "20 20 40.125 9 re f % (SECRET)".to_owned()),
    ] {
        // All of it lies on the page at both placements, so nothing but its content hides any.
        let held = form(
            "/Resources << /Font << /F1 7 0 R >> /Properties << /L 8 0 R >> >>",
            &content,
        )
        .replace("[0 0 200 200]", "[0 0 100 100]");
        let source = page(
            "/X Do q 1 0 0 1 100 100 cm /X Do Q",
            "/XObject << /X 6 0 R >>",
            REGION,
            &[&held, FONT, "<< /Type /OCG /Name (Layer) >>"],
        );
        stays(case, &source, "(SECRET)", ("the form object 6", true));
    }
}

/// **The report does not say that marked samples stayed where they did not.** Two placements cut
/// each its own way leave no original in the file, nor does a mask two pictures name.
#[test]
fn a_picture_cut_at_every_placement_is_not_said_to_stay() {
    // Both halves of the pair of placements are marked: the left of one, the whole of the other.
    let source = region_of(
        page(
            &format!("{NEAR} {FAR}"),
            "/XObject << /Im 6 0 R >>",
            "10 10 50 90",
            &[&picture("")],
        ),
        "10 90 50 90 10 10 50 10 100 199 199 199 100 100 199 100",
    );
    goes("one half and the whole", &source, "LLLL");

    let mask = stream(
        "/Type /XObject /Subtype /Image /Width 8 /Height 8 /BitsPerComponent 8 \
         /ColorSpace /DeviceGray",
        &"MMMMNNNN".repeat(8),
    );
    let masked = picture("/SMask 6 0 R");
    let of_two = |points| {
        let source = page(
            "q 80 0 0 80 10 10 cm /A Do Q q 80 0 0 80 110 110 cm /B Do Q",
            "/XObject << /A 7 0 R /B 8 0 R >>",
            "10 10 50 90",
            &[&mask, &masked, &masked],
        );
        region_of(source, points)
    };
    let alike = of_two("10 90 50 90 10 10 50 10 110 190 150 190 110 110 150 110");
    goes("a mask of two pictures cut alike", &alike, "MMMM");

    // One picture's mask keeps the half that the other's lost, which is said as that and no more.
    let (report, file) = redacted(&of_two(
        "10 90 50 90 10 10 50 10 100 199 199 199 100 100 199 100",
    ));
    assert!(!holds(&file, "MMMM"), "the half marked at both is left");
    assert!(holds(&file, "NNNN"), "the half one picture keeps is gone");
    let said: Vec<&str> = report.warnings.iter().map(|w| w.detail.as_str()).collect();
    assert!(
        said.iter().any(|said| said.contains("the image object 6"))
            && !said
                .iter()
                .any(|said| said.contains("as the producer wrote it")),
        "{said:?}"
    );
}

/// `source` with its redaction's region the quadrilaterals `points`.
fn region_of(source: Vec<u8>, points: &str) -> Vec<u8> {
    let source = String::from_utf8(source).expect("text");
    // The annotation is object 5 and the objects after it move, so the table is written again.
    let start = source.find("/Rect [").expect("a rectangle");
    let end = start + source[start..].find(']').expect("its end") + 1;
    let edited = format!(
        "{}/Rect [0 0 200 200] /QuadPoints [{points}]{}",
        &source[..start],
        &source[end..]
    );
    let table = edited.rfind("xref\n0 ").expect("a table");
    let body = &edited[..table];
    let mut objects = Vec::new();
    for part in body.split("\nendobj\n") {
        if let Some((_, object)) = part.split_once(" 0 obj\n") {
            objects.push(object.to_owned());
        }
    }
    assemble(&objects)
}

/// **What was marked at one placement and stays in another's copy is named**, unless the reader is
/// certain to see it there: here the other placement is on a layer (§8.11).
#[test]
fn what_another_placements_copy_keeps_is_named() {
    let quads = "10 90 50 90 10 10 50 10 150 199 199 199 150 100 199 100";
    let layer = "<< /Type /OCG /Name (Layer) >>";
    for (second, is_said) in [
        (FAR.to_owned(), false),
        (format!("/OC /L BDC {FAR} EMC"), true),
    ] {
        let source = region_of(
            page(
                &format!("{NEAR} {second}"),
                "/XObject << /Im 6 0 R >> /Properties << /L 7 0 R >>",
                "1 1 2 2",
                &[&picture(""), layer],
            ),
            quads,
        );
        stays(&second, &source, "LLLL", ("the image object 6", is_said));
    }
    // A form's two placements lose a word each, and each copy keeps the other's.
    let words = "BT /F1 12 Tf 10 20 Td (SECRET) Tj ET BT /F1 12 Tf 10 70 Td (PUBLIC) Tj ET";
    let source = region_of(
        page(
            "/X Do /OC /L BDC q 1 0 0 1 100 0 cm /X Do Q EMC",
            "/XObject << /X 6 0 R >> /Properties << /L 7 0 R >>",
            "1 1 2 2",
            &[
                &form("/Resources << /Font << /F1 8 0 R >> >>", words),
                layer,
                FONT,
            ],
        ),
        "5 40 95 40 5 10 95 10 105 90 195 90 105 60 195 60",
    );
    stays("a form", &source, "SECRET", ("the form object 6", true));
}

/// **A cell kept because other tiles show it is named where none of them is certain to be seen**
/// (§8.7.3.1, ADR 9964): the marks a region covers are the cell's, which this removal keeps whole.
#[test]
fn a_cell_kept_for_tiles_that_may_be_hidden_is_named() {
    let cell = stream(
        "/Type /Pattern /PatternType 1 /PaintType 1 /TilingType 1 /BBox [0 0 50 50] /XStep 50 \
         /YStep 50 /Resources << >>",
        "10 10 20.125 20 re f",
    );
    let paint = "/Pattern cs /P1 scn 0 0 200 200 re f";
    for (case, content, is_said) in [
        ("other tiles show it", paint.to_owned(), false),
        ("a layer", format!("/OC /L BDC {paint} EMC"), true),
        ("covered", format!("{paint} 1 g 0 0 200 200 re f"), true),
        ("half alpha", format!("/A gs {paint}"), true),
    ] {
        let source = page(
            &content,
            "/Pattern << /P1 6 0 R >> /Properties << /L 7 0 R >> /ExtGState << /A << /ca .5 >> >>",
            "5 5 45 45",
            &[&cell, "<< /Type /OCG /Name (Layer) >>"],
        );
        stays(
            case,
            &source,
            "20.125",
            ("the tiling pattern object 6", is_said),
        );
    }
}

/// **A Type 3 glyph's description only the removed code drew is named** (§9.6.4): it is a drawing of
/// what was marked, and stays in the font other codes are shown in.
#[test]
fn a_glyph_description_only_the_region_showed_is_named() {
    let font = "<< /Type /Font /Subtype /Type3 /FontBBox [0 0 100 100] /FontMatrix [0.01 0 0 0.01 0 0] \
                /FirstChar 97 /LastChar 98 /Widths [100 100] /CharProcs << /a 7 0 R /b 8 0 R >> \
                /Encoding << /Differences [97 /a /b] >> >>";
    for (shown, is_said) in [("b", true), ("ba", false)] {
        let source = page(
            &format!("BT /F1 40 Tf 20 20 Td (a) Tj 80 80 Td ({shown}) Tj ET"),
            "/Font << /F1 6 0 R >>",
            "15 15 65 65",
            &[
                font,
                &stream("", "100 0 d0 10 10 40.125 40 re f"),
                &stream("", "100 0 d0 10 10 40 40 re f"),
            ],
        );
        stays(
            shown,
            &source,
            "40.125",
            ("the Type 3 font object 6", is_said),
        );
    }
}

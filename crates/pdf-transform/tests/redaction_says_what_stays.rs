//! What a redaction leaves of a marked thing in the file, and what its report says of it.
//!
//! §12.5.6.23 asks a processor to "remove all traces of the specified content". An object that
//! something else uses keeps its samples or its marks for that use, so the file may hold what was
//! marked, and the report then says so, whether or not anybody sees it there (ADR 10538). Every test
//! here looks for the marked samples, words or coordinates in the written file itself, each stream
//! decoded, and holds the report to what it finds.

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

/// The report's lines that say something marked is still in the file.
fn lines(report: &Report) -> Vec<&str> {
    let warnings = report.warnings.iter();
    let details = warnings.map(|warning| warning.detail.as_str());
    details
        .filter(|detail| detail.contains("still in this file"))
        .collect()
}

/// Whether one such line names `object`, by the whole of its number.
fn names(report: &Report, object: &str) -> bool {
    lines(report).iter().any(|line| {
        line.match_indices(object).any(|(at, _)| {
            let after = line[at + object.len()..].chars().next();
            !after.is_some_and(|after| after.is_ascii_digit())
        })
    })
}

/// Redacts `source` and asserts that the file still holds `trace`, and that one line of the report
/// says so of `object`.
fn stays(case: &str, source: &[u8], trace: &str, object: &str) -> Report {
    let (report, out) = redacted(source);
    assert!(
        holds(&out, trace),
        "{case}: {trace} is gone, so nothing is asked"
    );
    assert!(names(&report, object), "{case}: {:?}", report.warnings);
    report
}

/// Redacts `source` and asserts that the file holds nothing of `trace` and no report says it does.
fn goes(case: &str, source: &[u8], trace: &str) {
    let (report, out) = redacted(source);
    assert!(!holds(&out, trace), "{case}: {trace} stays");
    assert_eq!(lines(&report), Vec::<&str>::new(), "{case}");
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
                stays(&case, &source, trace, "the form object 6");
            }
        }
    }
}

/// **A picture kept for another placement is named wherever that placement is** (§12.5.6.23): the
/// marked samples are whole in the file under every row, seen by everybody in the first and by
/// nobody in most of the others.
#[test]
#[expect(
    clippy::too_many_lines,
    reason = "a table: one row for each way of drawing, all asked the same question"
)]
fn a_picture_kept_for_another_placement_is_named() {
    let group = "/Group << /S /Transparency >>";
    let text = "BT /F1 60 Tf 120 120 Td (HIDE) Tj ET";
    let glyph = "BT /F3 90 Tf 100 105 Td (a) Tj ET";
    let clipped = "0 0 200 200 re W n";
    let rows: &[(&str, String, &str)] = &[
        ("nothing hides it", format!("{NEAR} {FAR}"), ""),
        ("drawn first", format!("{FAR} {NEAR}"), ""),
        ("in a plain form", format!("{NEAR} /Y Do"), ""),
        // §11.6.4.4, §11.6.4.3, §11.3.5, §11.7.4.
        ("alpha 0", format!("{NEAR} q /A0 gs {FAR} Q"), ""),
        ("a blend mode", format!("{NEAR} q /BM gs {FAR} Q"), ""),
        ("under a soft mask", format!("{NEAR} q /SM gs {FAR} Q"), ""),
        ("overprinted", format!("{NEAR} q /OP gs {FAR} Q"), ""),
        // §11.4: the group's own alpha is reset inside it.
        (
            "in a group at alpha 0",
            format!("{NEAR} q /A0 gs /Y Do Q"),
            group,
        ),
        (
            "in a mask's group",
            format!("{NEAR} /MK gs 0 0 9 9 re f"),
            group,
        ),
        // §8.11, with an operand of no operator before `BDC`'s two as well (§7.8.2).
        ("on a layer", format!("{NEAR} /OC /L BDC {FAR} EMC"), ""),
        (
            "an operand too many",
            format!("{NEAR} 0 /OC /L BDC {FAR} EMC"),
            "",
        ),
        ("in a form on a layer", format!("{NEAR} /Y Do"), "/OC 9 0 R"),
        // §8.5.4, §8.3.
        (
            "clipped",
            format!("{NEAR} q 110 110 9 9 re W n {FAR} Q"),
            "",
        ),
        (
            "off the page",
            format!("{NEAR} q 80 0 0 80 160 110 cm /Im Do Q"),
            "",
        ),
        (
            "of no height",
            format!("{NEAR} q 80 0 0 0 110 110 cm /Im Do Q"),
            "",
        ),
        // §8.2's painting model: an opaque mark covers what is under it.
        (
            "a fill over it",
            format!("{NEAR} {FAR} 1 g 110 110 80 80 re f"),
            "",
        ),
        ("text over it", format!("{NEAR} {FAR} {text}"), ""),
        (
            "a glyph of no width over it",
            format!("{NEAR} {FAR} {glyph}"),
            "",
        ),
        (
            "the same in a clip",
            format!("{NEAR} {clipped} {FAR} {glyph}"),
            "",
        ),
        ("a form's fill over it", format!("{NEAR} {FAR} /W Do"), ""),
    ];
    for (case, content, entries) in rows {
        let held = form(entries, FAR);
        let source = page(
            content,
            "/Properties << /L 9 0 R >> /Font << /F1 10 0 R /F3 13 0 R >> \
             /XObject << /Im 6 0 R /Y 7 0 R /Other 8 0 R /W 11 0 R >> \
             /ExtGState << /A0 << /ca 0 >> /BM << /BM /Multiply >> /OP << /op true >> \
             /MK << /SMask << /S /Luminosity /G 7 0 R >> >> \
             /SM << /SMask << /S /Luminosity /G 12 0 R >> >> >>",
            REGION,
            &[
                &picture(""),
                &held,
                &picture("/Name /Other"),
                "<< /Type /OCG /Name (Layer) >>",
                FONT,
                &form("", "1 g 110 110 80 80 re f"),
                &form(
                    "/Group << /S /Transparency /CS /DeviceGray >>",
                    "0 g 0 0 9 9 re f",
                ),
                // §9.6.4: the marks of a `d0` glyph go past its width and its font's box.
                "<< /Type /Font /Subtype /Type3 /FontBBox [0 0 1 1] /FontMatrix [0.01 0 0 0.01 0 0] \
                 /FirstChar 97 /LastChar 97 /Widths [0] /CharProcs << /a 14 0 R >> \
                 /Encoding << /Differences [97 /a] >> >>",
                &stream("", "0 0 d0 0 0 100 100 re f"),
            ],
        );
        stays(case, &source, "LLLLRRRR", "the image object 6");
    }
}

/// The picture's own dictionary may hide its samples too, and is asked nothing either.
#[test]
fn a_picture_with_a_dictionary_that_hides_it_is_named() {
    let mask = stream(
        "/Type /XObject /Subtype /Image /Width 8 /Height 8 /BitsPerComponent 8 \
         /ColorSpace /DeviceGray",
        &"z".repeat(64),
    );
    for entries in [
        "/Interpolate true",
        "/SMask 7 0 R",
        "/Decode [0 0]",
        "/OC 8 0 R",
    ] {
        let source = page(
            &format!("{NEAR} {FAR}"),
            "/XObject << /Im 6 0 R >>",
            REGION,
            &[&picture(entries), &mask, "<< /Type /OCG /Name (Layer) >>"],
        );
        let report = stays(entries, &source, "LLLLRRRR", "the image object 6");
        // A mask stays with its picture and is said with it.
        assert_eq!(lines(&report).len(), 1, "{entries}: {:?}", lines(&report));
        assert_eq!(
            names(&report, "the image object 7"),
            entries.contains("SMask")
        );
    }
}

/// `source` with `annotation`, an object of it, among the page's annotations.
fn annotated(source: Vec<u8>, annotation: &str) -> Vec<u8> {
    let objects = objects_of(source).into_iter();
    let edited: Vec<String> = objects
        .map(|object| object.replace("/Annots [5 0 R]", &format!("/Annots [5 0 R {annotation}]")))
        .collect();
    assemble(&edited)
}

/// An annotation may cover the kept placement from outside its own `/Rect` (Table 181's
/// `/Vertices`, §12.5.6.22's `/FixedPrint`); no annotation is asked about.
#[test]
fn a_picture_an_annotation_covers_is_named() {
    let polygon = "<< /Type /Annot /Subtype /Polygon /Rect [0 110 50 190] /Vertices \
                   [105 105 195 105 195 195 105 195] /IC [1] /C [1] /F 4 >>";
    let watermark = "<< /Type /Annot /Subtype /Watermark /Rect [0 110 50 190] /F 4 \
                     /AP << /N 8 0 R >> \
                     /FixedPrint << /Type /FixedPrint /Matrix [1 0 0 1 0 0] /H .55 /V .55 >> >>";
    for annotation in [polygon, watermark] {
        let source = page(
            &format!("{NEAR} {FAR}"),
            "/XObject << /Im 6 0 R >>",
            REGION,
            &[&picture(""), annotation, &form("", "1 g 0 0 200 200 re f")],
        );
        let source = annotated(source, "7 0 R");
        stays(annotation, &source, "LLLLRRRR", "the image object 6");
    }
}

/// **A form kept for a placement the region missed is named**, whatever its stream does with its
/// marks.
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
        stays(case, &source, "(SECRET)", "the form object 6");
    }
}

/// **What is in no other use goes, and nothing is said of it**: a picture, a drawing, a word and a
/// form that the page draws once.
#[test]
fn what_is_used_once_goes_without_a_line() {
    let words = "BT /F1 12 Tf 20 20 Td (SECRET) Tj ET";
    let held = form("/Resources << /Font << /F1 8 0 R >> >>", words);
    let more = [picture(""), held, FONT.to_owned()];
    let more: Vec<&str> = more.iter().map(String::as_str).collect();
    for (case, content, trace) in [
        ("a picture", NEAR, "LLLL"),
        (
            "a picture drawn alike twice",
            &format!("{NEAR} {NEAR}"),
            "LLLL",
        ),
        ("a drawing", "20 20 40.125 9 re f", "40.125"),
        ("a word", words, "SECRET"),
        ("a form", "/X Do", "SECRET"),
    ] {
        // A form nothing draws would hold the word on its own account.
        let form = if case == "a form" { "/X 7 0 R" } else { "" };
        let resources = format!("/XObject << /Im 6 0 R {form} >> /Font << /F1 8 0 R >>");
        goes(case, &page(content, &resources, REGION, &more), trace);
    }
}

/// **The report does not say that marked samples stayed where they did not.** Two placements cut
/// each its own way leave no original in the file, nor does a mask two pictures name.
#[test]
fn a_picture_cut_at_every_placement_is_not_said_to_stay() {
    let twice = |points| {
        let source = page(
            &format!("{NEAR} {FAR}"),
            "/XObject << /Im 6 0 R >>",
            "10 10 50 90",
            &[&picture("")],
        );
        region_of(source, points)
    };
    // The left half of one placement is marked, and the whole of the other.
    let source = twice("10 90 50 90 10 10 50 10 100 199 199 199 100 100 199 100");
    // The half that one placement keeps was marked at the other, which is said as that and no more.
    let (report, file) = redacted(&source);
    assert!(!holds(&file, "LLLL"), "the half marked at both is left");
    assert!(holds(&file, "RRRR"), "the half one placement keeps is gone");
    let said = lines(&report);
    assert!(
        said.len() == 1 && said[0].contains("cut differently"),
        "{said:?}"
    );
    let alike = twice("10 90 50 90 10 10 50 10 110 190 150 190 110 110 150 110");
    goes("one half twice", &alike, "LLLL");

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
    let said = lines(&report);
    assert!(names(&report, "the image object 6"), "{said:?}");
    assert!(
        !said
            .iter()
            .any(|said| said.contains("as the producer wrote it")),
        "{said:?}"
    );
}

/// `source` with its redaction's region the quadrilaterals `points`.
fn region_of(source: Vec<u8>, points: &str) -> Vec<u8> {
    let source = String::from_utf8(source).expect("text");
    let start = source.find("/Rect [").expect("a rectangle");
    let end = start + source[start..].find(']').expect("its end") + 1;
    let edited = format!(
        "{}/Rect [0 0 200 200] /QuadPoints [{points}]{}",
        &source[..start],
        &source[end..]
    );
    assemble(&objects_of(edited.into_bytes()))
}

/// The objects of a file [`assemble`] wrote, for one of them to be written otherwise.
fn objects_of(source: Vec<u8>) -> Vec<String> {
    let source = String::from_utf8(source).expect("text");
    let table = source.rfind("xref\n0 ").expect("a table");
    let parts = source[..table].split("\nendobj\n");
    parts
        .filter_map(|part| part.split_once(" 0 obj\n"))
        .map(|(_, object)| object.to_owned())
        .collect()
}

/// **What was marked at one placement and stays in another's copy is named**, whether the reader
/// sees it there or it is on a layer (§8.11).
#[test]
fn what_another_placements_copy_keeps_is_named() {
    let quads = "10 90 50 90 10 10 50 10 150 199 199 199 150 100 199 100";
    let layer = "<< /Type /OCG /Name (Layer) >>";
    for second in [FAR.to_owned(), format!("/OC /L BDC {FAR} EMC")] {
        let source = region_of(
            page(
                &format!("{NEAR} {second}"),
                "/XObject << /Im 6 0 R >> /Properties << /L 7 0 R >>",
                "1 1 2 2",
                &[&picture(""), layer],
            ),
            quads,
        );
        let report = stays(&second, &source, "LLLL", "the image object 6");
        assert!(lines(&report)[0].contains("cut differently"));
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
    stays("a form", &source, "SECRET", "the form object 6");
}

/// **A cell kept because other tiles show it is named** (§8.7.3.1, ADR 9964): the marks a region
/// covers are the cell's, which this removal keeps whole, and which the cell may itself paint over.
#[test]
fn a_cell_kept_for_other_tiles_is_named() {
    let paint = "/Pattern cs /P1 scn 0 0 200 200 re f";
    let mark = "10 10 20.125 20 re f";
    for (case, content, cell) in [
        ("other tiles show it", paint.to_owned(), mark.to_owned()),
        (
            "covered",
            format!("{paint} 1 g 0 0 200 200 re f"),
            mark.to_owned(),
        ),
        (
            "by the cell itself",
            paint.to_owned(),
            format!("{mark} 1 g 0 0 50 50 re f"),
        ),
    ] {
        let cell = stream(
            "/Type /Pattern /PatternType 1 /PaintType 1 /TilingType 1 /BBox [0 0 50 50] /XStep 50 \
             /YStep 50 /Resources << >>",
            &cell,
        );
        let source = page(&content, "/Pattern << /P1 6 0 R >>", "5 5 45 45", &[&cell]);
        stays(case, &source, "20.125", "the tiling pattern object 6");
    }
}

/// A Type 3 font of two glyphs, `a` object 7 and `b` object 8.
const GLYPHS: &str = "<< /Type /Font /Subtype /Type3 /FontBBox [0 0 100 100] \
                      /FontMatrix [0.01 0 0 0.01 0 0] /FirstChar 97 /LastChar 98 \
                      /Widths [100 100] /CharProcs << /a 7 0 R /b 8 0 R >> \
                      /Encoding << /Differences [97 /a /b] >> >>";

/// **A Type 3 glyph's description is named where its code was taken** (§9.6.4): it is a drawing of
/// what was marked and stays in the font, shown elsewhere, shown where nobody sees it, or not at
/// all.
#[test]
fn a_glyph_description_whose_code_was_taken_is_named() {
    let taken = "BT /F1 40 Tf 20 20 Td (a) Tj ET";
    for shown in [
        "BT /F1 40 Tf 100 100 Td (b) Tj ET",
        "BT /F1 40 Tf 100 100 Td (a) Tj ET",
        "/A0 gs BT /F1 40 Tf 120 120 Td (a) Tj ET",
        "BT /F1 40 Tf 300 300 Td (a) Tj ET",
        "BT /F1 40 Tf 120 120 Td (a) Tj ET 1 g 100 100 100 100 re f",
        "",
    ] {
        let source = page(
            &format!("{taken} {shown}"),
            "/Font << /F1 6 0 R >> /ExtGState << /A0 << /ca 0 >> >>",
            "15 15 65 65",
            &[
                GLYPHS,
                &stream("", "100 0 d0 10 10 40.125 40 re f"),
                &stream("", "100 0 d0 10 10 40 40 re f"),
            ],
        );
        let report = stays(shown, &source, "40.125", "the Type 3 font object 6");
        assert_eq!(lines(&report).len(), 1, "{shown}: {:?}", report.warnings);
        assert!(lines(&report)[0].contains("the shape of 1 character"));
        // No other line says the same of the font (ADR 4037).
        let of_the_font = |detail: &str| detail.contains("drew only inside the region");
        assert!(
            !report
                .warnings
                .iter()
                .any(|warning| of_the_font(&warning.detail))
        );
    }
}

/// A document whose every page has its own `/Redact`, or none: each page is its content's object
/// number, its resources and its region, and `more` are the objects from `first` on.
struct Pages<'a> {
    pages: &'a [(usize, &'a str, Option<&'a str>)],
    more: &'a [&'a str],
}

impl Pages<'_> {
    /// The number of the first object of `more`.
    const fn first(pages: usize) -> usize {
        3 + 2 * pages
    }

    fn write(&self) -> Vec<u8> {
        let count = self.pages.len();
        let numbers = (0..count).map(|at| format!("{} 0 R", 3 + 2 * at));
        let kids = numbers.collect::<Vec<_>>().join(" ");
        let mut objects = vec![
            "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
            format!("<< /Type /Pages /Kids [{kids}] /Count {count} >>"),
        ];
        for (at, (content, resources, region)) in self.pages.iter().enumerate() {
            let annotations =
                region.map_or_else(String::new, |_| format!("/Annots [{} 0 R]", 4 + 2 * at));
            objects.push(format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << {resources} >> \
                 /Contents {content} 0 R {annotations} >>"
            ));
            let region = region.unwrap_or("0 0 0 0");
            objects.push(format!(
                "<< /Type /Annot /Subtype /Redact /Rect [{region}] >>"
            ));
        }
        objects.extend(self.more.iter().map(|object| (*object).to_owned()));
        assemble(&objects)
    }
}

/// **One object is one line, however many pages cut it**: here each page marks another part of the
/// form that all three draw.
#[test]
fn a_form_three_pages_cut_has_one_line() {
    let first = Pages::first(3);
    let resources = format!("/XObject << /X {} 0 R >>", first + 1);
    let held = form(
        "",
        "10 10 20.125 9 re f 10 50 20.25 9 re f 10 90 20.375 9 re f",
    );
    let drawn = stream("", "/X Do");
    let source = Pages {
        pages: &[
            (first, &resources, Some("5 5 95 25")),
            (first, &resources, Some("5 45 95 65")),
            (first, &resources, Some("5 85 95 105")),
        ],
        more: &[&drawn, &held],
    }
    .write();
    let object = format!("the form object {}", first + 1);
    let report = stays("three pages", &source, "20.125", &object);
    assert_eq!(lines(&report).len(), 1, "{:?}", lines(&report));
    assert!(
        lines(&report)[0].contains("pages 1 to 3"),
        "{:?}",
        lines(&report)
    );
}

/// A glyph taken on one page and shown on the next: the line names the page that uses the font, and
/// does not say that the glyph was drawn under the region only.
#[test]
fn a_font_of_two_pages_has_one_true_line() {
    let first = Pages::first(2);
    let resources = format!("/Font << /F1 {} 0 R >>", first + 1);
    let font = GLYPHS
        .replace("7 0 R", &format!("{} 0 R", first + 2))
        .replace("8 0 R", &format!("{} 0 R", first + 3));
    let source = Pages {
        pages: &[
            (first, &resources, Some("15 15 65 65")),
            (first + 4, &resources, None),
        ],
        more: &[
            &stream("", "BT /F1 40 Tf 20 20 Td (a) Tj ET"),
            &font,
            &stream("", "100 0 d0 10 10 40.125 40 re f"),
            &stream("", "100 0 d0 10 10 40 40 re f"),
            &stream("", "BT /F1 40 Tf 20 20 Td (a) Tj ET"),
        ],
    }
    .write();
    let object = format!("the Type 3 font object {}", first + 1);
    let report = stays("two pages", &source, "40.125", &object);
    let line = lines(&report)[0];
    assert!(line.contains("page 2 uses it too"), "{line}");
    assert!(!line.contains("only"), "{line}");
}

/// **A content stream two pages name is one object too** (Table 31): the page that marked nothing
/// keeps the producer's, and two pages that mark other parts of it each keep the other's.
#[test]
fn a_content_stream_another_page_names_is_named() {
    let first = Pages::first(2);
    let content = stream("", "10 10 20.125 9 re f 10 50 20.25 9 re f");
    let object = format!("the page content object {first}");
    let of = |second: Option<&str>| {
        Pages {
            pages: &[(first, "", Some("5 5 95 25")), (first, "", second)],
            more: &[&content],
        }
        .write()
    };
    let report = stays("one page", &of(None), "20.125", &object);
    assert!(
        lines(&report)[0].contains("page 2 uses it"),
        "{:?}",
        lines(&report)
    );
    stays("other parts", &of(Some("5 45 95 65")), "20.125", &object);
    goes("the same part", &of(Some("5 5 95 25")), "20.125");
}

/// **An annotation taken with the region leaves its appearance where another shows it** (§12.5.5): a
/// stamp two pages carry is one form object.
#[test]
fn an_appearance_another_annotation_shows_is_named() {
    let stamp = "<< /Type /Annot /Subtype /Stamp /F 4 /AP << /N 8 0 R >> /Rect";
    let near = format!("{stamp} [10 10 90 90] >>");
    for (far, is_kept) in [
        (format!("{stamp} [110 110 190 190] >>"), true),
        (
            "<< /Type /Annot /Subtype /Link /Rect [110 110 190 190] >>".to_owned(),
            false,
        ),
    ] {
        let source = page(
            "",
            "",
            REGION,
            &[&near, &far, &form("", "10 10 40.125 40 re f")],
        );
        let source = annotated(source, "6 0 R 7 0 R");
        if is_kept {
            stays("a stamp", &source, "40.125", "the form object 8");
        } else {
            goes("a stamp of its own", &source, "40.125");
        }
    }
}

/// The report's lines about what stays come first, and no object has two.
#[test]
fn what_stays_is_said_first() {
    let words = "BT /F1 12 Tf 20 20 Td (!!!) Tj ET";
    let source = page(
        &format!("{NEAR} {FAR} {words}"),
        "/XObject << /Im 6 0 R >> /Font << /F1 7 0 R >>",
        REGION,
        &[&picture(""), FONT],
    );
    let report = stays("first", &source, "LLLLRRRR", "the image object 6");
    assert!(report.warnings.len() > 1, "{:?}", report.warnings);
    assert!(
        report.warnings[0].detail.contains("still in this file"),
        "{:?}",
        report.warnings
    );
}

/// The lines of one kind end at a bound, and count what they do not name: forty pictures, each
/// marked on its own page and drawn on the next.
#[test]
fn many_objects_share_a_few_lines() {
    let count = 40;
    let first = Pages::first(count);
    let resources: Vec<String> = (0..count)
        .map(|at| {
            let own = first + 2 + at;
            let before = first + 2 + (at + count - 1) % count;
            format!("/XObject << /Im {own} 0 R /Other {before} 0 R >>")
        })
        .collect();
    let pages: Vec<(usize, &str, Option<&str>)> = resources
        .iter()
        .map(|resources| (first, resources.as_str(), Some(REGION)))
        .collect();
    let mut more = vec![
        stream("", &format!("{NEAR} q 80 0 0 80 110 110 cm /Other Do Q")),
        FONT.to_owned(),
    ];
    more.extend((0..count).map(|_| picture("")));
    let more: Vec<&str> = more.iter().map(String::as_str).collect();
    let (report, _) = redacted(
        &Pages {
            pages: &pages,
            more: &more,
        }
        .write(),
    );
    let lines = lines(&report);
    assert!(lines.len() <= 6, "{lines:?}");
    assert!(
        lines.iter().any(|line| line.contains("more objects")),
        "{lines:?}"
    );
}

/// **A description inside a sequence goes with what it describes** where an operand of no operator
/// stands before `BDC`'s two: §7.8.2 has operands "immediately precede" their operator.
#[test]
fn a_description_behind_an_operand_too_many_goes() {
    let source = page(
        &format!("0 /Span << /Alt (A PORTRAIT OF SMITH) >> BDC {NEAR} EMC"),
        "/XObject << /Im 6 0 R >>",
        REGION,
        &[&picture("")],
    );
    goes("an operand too many", &source, "PORTRAIT");
}

/// **Whatever of the marked content the file still holds, a line of the report says so**
/// (§12.5.6.23), however the page came to draw it: each row draws `trace` under the region, by one
/// of the ways a page has, and lets something else reach the same object where the way allows it.
#[test]
#[expect(
    clippy::too_many_lines,
    reason = "a table: one row for each way of drawing, all asked the same question"
)]
fn whatever_the_file_still_holds_is_said() {
    let grey = "/Type /XObject /Subtype /Image /Width 8 /Height 8 /BitsPerComponent 8 \
                /ColorSpace /DeviceGray";
    let mask = stream(grey, &"ZZZZzzzz".repeat(8));
    let group = "/Group << /S /Transparency /CS /DeviceGray >>";
    let held = "/Resources << /XObject << /Im 6 0 R /Z 9 0 R >> /Font << /F1 7 0 R >> >>";
    let drawing = "10 10 40.125 40 re f";
    let words = "BT /F1 12 Tf 20 20 Td (SECRET) Tj ET";
    let black = "0 0 200 200 re f";
    let glyph = |content: &str| stream("", &format!("100 0 d0 {content}"));
    let type_3 = GLYPHS
        .replace("/a 7 0 R /b 8 0 R", "/a 10 0 R /b 10 0 R")
        .replace(
            "/Type /Font ",
            "/Type /Font /Resources << /Font << /F1 7 0 R >> /XObject << /Im 6 0 R >> >> ",
        );
    let cell = |content: &str| {
        stream(
            &format!(
                "/Type /Pattern /PatternType 1 /PaintType 1 /TilingType 1 /BBox [0 0 100 100] \
                 /XStep 100 /YStep 100 {held}"
            ),
            content,
        )
    };
    let tiles = format!("/Pattern cs /P scn {black}");
    // What the page draws, then objects 8, 9, 10 and 11, then what it draws under the region.
    let rows: &[(&str, String, [String; 4], &str)] = &[
        (
            "a soft mask's picture",
            format!("q /SM gs {black} Q"),
            [
                form(&format!("{group} {held}"), NEAR),
                String::new(),
                String::new(),
                String::new(),
            ],
            "LLLL",
        ),
        (
            "a soft mask's drawing",
            "q /SM gs 10 10 80 80 re f Q".to_owned(),
            [
                form(&format!("{group} {held}"), drawing),
                String::new(),
                String::new(),
                String::new(),
            ],
            "40.125",
        ),
        (
            "a mask of two pictures",
            format!("{} {}", NEAR.replace("Im", "A"), FAR.replace("Im", "B")),
            [
                mask,
                stream(&format!("{grey} /SMask 8 0 R"), &"PPPPQQQQ".repeat(8)),
                stream(&format!("{grey} /SMask 8 0 R"), &"RRRRSSSS".repeat(8)),
                String::new(),
            ],
            "ZZZZ",
        ),
        (
            "a form two forms draw",
            "/X Do /Y Do".to_owned(),
            [
                form(held, "/Z Do"),
                form(held, words),
                form(held, "1 0 0 1 100 100 cm /Z Do"),
                String::new(),
            ],
            "SECRET",
        ),
        (
            "a picture a cell draws too",
            format!("{NEAR} /Pattern cs /P scn 110 110 80 80 re f"),
            [String::new(), String::new(), String::new(), cell(NEAR)],
            "LLLL",
        ),
        (
            "a picture in a cell",
            tiles.clone(),
            [String::new(), String::new(), String::new(), cell(NEAR)],
            "LLLL",
        ),
        (
            "a word in a cell",
            tiles,
            [String::new(), String::new(), String::new(), cell(words)],
            "SECRET",
        ),
        (
            "a word in a glyph",
            "BT /T 40 Tf 20 20 Td (a) Tj ET".to_owned(),
            [
                String::new(),
                type_3.clone(),
                glyph("BT /F1 50 Tf (SECRET) Tj ET"),
                String::new(),
            ],
            "SECRET",
        ),
        (
            "a picture in a glyph",
            "BT /T 40 Tf 20 20 Td [(a) 5 (b)] TJ ET".to_owned(),
            [
                String::new(),
                type_3,
                glyph("q 80 0 0 80 0 0 cm /Im Do Q"),
                String::new(),
            ],
            "LLLL",
        ),
        (
            "a fill's clip",
            format!("q 10 10 m 50.125 60 l 60 10 l h W n {black} Q"),
            Default::default(),
            "50.125",
        ),
        (
            "a picture's clip",
            format!("q 10 10 m 50.125 60 l 60 10 l W n {NEAR} Q"),
            Default::default(),
            "50.125",
        ),
        (
            "a stroke",
            "10 10 m 50.125 60 l S 100 100 m 150 150 l S".to_owned(),
            Default::default(),
            "50.125",
        ),
        (
            "a curve",
            "10 10 m 20 50.125 40 50 60 10 c b".to_owned(),
            Default::default(),
            "50.125",
        ),
    ];
    let mut silent = Vec::new();
    for (case, content, more, trace) in rows {
        let own = [picture(""), FONT.to_owned()];
        let empty = "<< /Spare true >>".to_owned();
        let more = more
            .iter()
            .map(|object| if object.is_empty() { &empty } else { object });
        let more: Vec<&str> = own.iter().chain(more).map(String::as_str).collect();
        let source = page(
            content,
            "/XObject << /Im 6 0 R /A 9 0 R /B 10 0 R /X 8 0 R /Y 10 0 R >> \
             /Font << /F1 7 0 R /T 9 0 R >> /Pattern << /P 11 0 R >> \
             /ExtGState << /SM << /SMask << /S /Luminosity /G 8 0 R >> >> >>",
            REGION,
            &more,
        );
        let (report, out) = redact(&source);
        // A page refused is written nowhere, and keeps nothing.
        let Some(out) = out else {
            continue;
        };
        if holds(&out, trace) && lines(&report).is_empty() {
            silent.push((case, report.refused, report.warnings));
        }
    }
    assert!(silent.is_empty(), "{silent:#?}");
}

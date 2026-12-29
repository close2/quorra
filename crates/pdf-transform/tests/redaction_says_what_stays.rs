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

/// Whether the file holds `trace`, in its own bytes, in what any of its streams decodes to, or in a
/// string written in hexadecimal digits (§7.3.4.3).
fn holds(file: &[u8], trace: &str) -> bool {
    let read = Document::open(file.to_vec()).expect("the output opens");
    let within = |data: &[u8]| {
        data.windows(trace.len())
            .any(|bytes| bytes == trace.as_bytes())
    };
    let digits = trace.bytes().fold(String::new(), |mut digits, byte| {
        let _ = write!(digits, "{byte:02X}");
        digits
    });
    let is_spelled = file
        .windows(digits.len())
        .any(|bytes| bytes.eq_ignore_ascii_case(digits.as_bytes()));
    within(file)
        || is_spelled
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
    // What becomes of each: the page refused, the mark gone, or the object that is named.
    let expected = [
        "gone",
        "gone",
        "the image object 8",
        "the form object 9",
        "the image object 6",
        "refused",
        "refused",
        "the Type 3 font object 9",
        "the Type 3 font object 9",
        "gone",
        "gone",
        "gone",
        "gone",
    ];
    assert_eq!(rows.len(), expected.len());
    let mut wrong = Vec::new();
    for ((case, content, more, trace), expected) in rows.iter().zip(expected) {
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
        let held = out.as_ref().map(|out| holds(out, trace));
        let is_right = match (expected, held) {
            // A page refused is written nowhere, and keeps nothing.
            ("refused", None) => !report.refused.is_empty(),
            ("gone", Some(false)) => lines(&report).is_empty(),
            (object, Some(true)) => names(&report, object),
            _ => false,
        };
        if !is_right {
            wrong.push(format!("{case}: {held:?}, {:?}", lines(&report)));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// `source` with `entries` among its catalog's.
fn catalogued(source: Vec<u8>, entries: &str) -> Vec<u8> {
    let mut objects = objects_of(source);
    objects[0] = objects[0].replace("/Type /Catalog", &format!("/Type /Catalog {entries}"));
    assemble(&objects)
}

/// **What only the structure tree points at goes** (§14.7.5.2, Table 357): a marked-content
/// reference's `/Stm` names the stream its sequence is in and keeps it for nobody, so neither the
/// look of a stamp the region took nor the content of the page stays for it, and the reference to
/// the stamp's sequence goes with the stamp.
#[test]
fn what_only_the_structure_tree_points_at_goes() {
    let tree = "/StructTreeRoot 9 0 R /MarkInfo << /Marked true >>";
    let root = "<< /Type /StructTreeRoot /K 10 0 R >>";
    let element = |item: &str| {
        format!("<< /Type /StructElem /S /Figure /P 9 0 R /Pg 3 0 R /K << /Type /MCR {item} >> >>")
    };
    let drawing = "/Span << /MCID 0 >> BDC 10 10 40.125 40 re f EMC";
    let stamp = |at: &str| {
        format!("<< /Type /Annot /Subtype /Stamp /F 4 /AP << /N 7 0 R >> /Rect [{at}] >>")
    };
    let (near, far) = (stamp("10 10 90 90"), stamp("110 110 190 190"));
    let of_stamp = element("/Pg 3 0 R /Stm 7 0 R /StmOwn 6 0 R /MCID 0");
    let tagged = |annotations: &str| {
        let more = [&near, &form("", drawing), &far, root, &of_stamp];
        let source = annotated(page("", "", REGION, &more), annotations);
        catalogued(source, tree)
    };
    let alone = tagged("6 0 R");
    goes("a stamp", &alone, "40.125");
    assert!(!holds(&redacted(&alone).1, "/MCR"), "the reference stays");
    // Shown by a second stamp the look stays, and the reference to the first one's sequence goes.
    let shared = tagged("6 0 R 8 0 R");
    stays("a stamp of two", &shared, "40.125", "the form object 7");
    assert!(!holds(&redacted(&shared).1, "/MCR"), "the reference stays");

    let content = "/P << /MCID 0 >> BDC 20 20 40.125 9 re f 100 100 30 9 re f EMC";
    let empty = "<< /Spare true >>";
    let of_page = element("/Pg 3 0 R /Stm 4 0 R /MCID 0");
    let source = page(content, "", REGION, &[empty, empty, empty, root, &of_page]);
    let source = catalogued(source, tree);
    goes("the page's content", &source, "40.125");
    // What is left of the sequence is still the element's.
    assert!(holds(&redacted(&source).1, "/MCR"), "the reference went");
}

/// **Whichever key keeps a stream the region cut, the report names the stream** (§12.5.6.23): each
/// row is a place the standard gives a reference in, and each is asked of an appearance taken with
/// its annotation, of the page's content, of a picture and of a form.
#[test]
#[expect(
    clippy::too_many_lines,
    reason = "a table: one row for each key, all asked the same question"
)]
fn whichever_key_keeps_a_stream_it_is_named() {
    let grey = "/Type /XObject /Subtype /Image /Width 1 /Height 1 /BitsPerComponent 8 \
                /ColorSpace /DeviceGray";
    let nested = |entries: &str| stream(entries, "");
    let of_catalog = |holder: String| (String::from("/Held 11 0 R"), holder);
    // What the catalog states, object 11, and whether the stream stays for it; `@` is the stream.
    let rows: Vec<(&str, (String, String), bool)> = vec![
        // §14.7.5: what a structure element names. `/Stm` keeps nothing.
        (
            "a marked-content reference's /Stm",
            of_catalog("<< /Type /MCR /Stm @ /MCID 0 >>".to_owned()),
            false,
        ),
        (
            "an object reference's /Obj",
            of_catalog("<< /Type /OBJR /Obj @ >>".to_owned()),
            true,
        ),
        // §12.5.5 and Table 192: the looks of an annotation, by state, and a button's icons.
        (
            "/AP /N",
            of_catalog("<< /AP << /N @ >> >>".to_owned()),
            true,
        ),
        (
            "/AP /R",
            of_catalog("<< /AP << /R @ >> >>".to_owned()),
            true,
        ),
        (
            "/AP /D of a state",
            of_catalog("<< /AP << /D << /On @ >> >> >>".to_owned()),
            true,
        ),
        (
            "/MK /I",
            of_catalog("<< /MK << /I @ >> >>".to_owned()),
            true,
        ),
        (
            "/MK /RI",
            of_catalog("<< /MK << /RI @ >> >>".to_owned()),
            true,
        ),
        (
            "/MK /IX",
            of_catalog("<< /MK << /IX @ >> >>".to_owned()),
            true,
        ),
        ("/RO", of_catalog("<< /RO @ >>".to_owned()), true),
        // §7.7.4 and §12.7.7: what the name dictionary maps.
        (
            "the /AP name tree",
            (
                "/Names << /AP << /Names [(a) @] >> >>".to_owned(),
                String::new(),
            ),
            true,
        ),
        (
            "a template page",
            (
                "/Names << /Templates << /Names [(a) 11 0 R] >> >>".to_owned(),
                "<< /Type /Template /MediaBox [0 0 9 9] /Contents @ >>".to_owned(),
            ),
            true,
        ),
        // §7.8.3: the resources of a form, a pattern, and a Type 3 font.
        (
            "a form's /XObject",
            of_catalog(form("/Resources << /XObject << /X @ >> >>", "")),
            true,
        ),
        (
            "a pattern's /XObject",
            of_catalog(nested(
                "/PatternType 1 /PaintType 1 /TilingType 1 /BBox [0 0 9 9] /XStep 9 /YStep 9 \
                 /Resources << /XObject << /X @ >> >>",
            )),
            true,
        ),
        (
            "a Type 3 font's /XObject",
            of_catalog(
                "<< /Type /Font /Subtype /Type3 /Resources << /XObject << /X @ >> >> >>".to_owned(),
            ),
            true,
        ),
        (
            "a glyph's description",
            of_catalog("<< /Type /Font /Subtype /Type3 /CharProcs << /a @ >> >>".to_owned()),
            true,
        ),
        // Table 57's soft mask and transfer function, Table 87's keys of an image.
        (
            "a soft mask's /G",
            of_catalog("<< /SMask << /S /Luminosity /G @ >> >>".to_owned()),
            true,
        ),
        (
            "an image's /SMask",
            of_catalog(nested(&format!("{grey} /SMask @"))),
            true,
        ),
        (
            "an image's /Mask",
            of_catalog(nested(&format!("{grey} /Mask @"))),
            true,
        ),
        (
            "an image's /Alternates",
            of_catalog(nested(&format!("{grey} /Alternates [<< /Image @ >>]"))),
            true,
        ),
        // §12.3.4, §14.5, §14.13, §14.3.2 and Table 299's poster.
        ("a /Thumb", of_catalog("<< /Thumb @ >>".to_owned()), true),
        (
            "private data",
            of_catalog("<< /PieceInfo << /Any << /Private << /P @ >> >> >> >>".to_owned()),
            true,
        ),
        (
            "an associated file",
            of_catalog("<< /AF [<< /Type /Filespec /F (a) /EF << /F @ >> >>] >>".to_owned()),
            true,
        ),
        (
            "a poster",
            of_catalog("<< /Movie << /Poster @ >> >>".to_owned()),
            true,
        ),
    ];
    let drawing = "20 20 40.125 9 re f";
    let look = form("", drawing);
    let subjects: [(&str, &str, usize, &str); 4] = [
        ("", "40.125", 6, "the form object 6"),
        (drawing, "40.125", 4, "the page content object 4"),
        (NEAR, "LLLL", 7, "the image object 7"),
        ("/X Do", "40.125", 8, "the form object 8"),
    ];
    for (case, (catalog, holder), is_kept) in &rows {
        for (content, trace, number, object) in subjects {
            let of = |text: &str| text.replace('@', &format!("{number} 0 R"));
            let holder = if holder.is_empty() {
                "<< >>"
            } else {
                holder.as_str()
            };
            let holder = of(holder);
            // Each of the others is written without the marks, so that one stream alone has them.
            let spare = "<< /Spare true >>".to_owned();
            let only = |at: usize, text: String| if at == number { text } else { spare.clone() };
            let stamp = "<< /Type /Annot /Subtype /Stamp /F 4 /AP << /N 6 0 R >> \
                         /Rect [10 10 90 90] >>";
            let source = page(
                content,
                "/XObject << /Im 7 0 R /X 8 0 R >>",
                REGION,
                &[
                    &only(6, look.clone()),
                    &only(7, picture("")),
                    &only(8, look.clone()),
                    &only(6, stamp.to_owned()),
                    &spare,
                    &holder,
                ],
            );
            let source = catalogued(source, &of(catalog));
            let source = if number == 6 {
                annotated(source, "9 0 R")
            } else {
                source
            };
            let case = format!("{case} names {object}");
            // A picture or a form that nothing draws besides is written without the marks in its own
            // place, for whatever names it; the others have no place of their own to be written in.
            if *is_kept && number < 7 {
                stays(&case, &source, trace, object);
            } else if holds(&redacted(&source).1, trace) {
                assert!(*is_kept, "{case}");
                stays(&case, &source, trace, object);
            } else {
                goes(&case, &source, trace);
            }
        }
    }
}

/// **A look taken with its annotation is named with all it draws through** (§12.5.5): a Type 3 font,
/// a tiling pattern, a shading and its function that something else uses, and a button's icon.
#[test]
fn what_a_look_taken_whole_draws_through_is_named() {
    let glyph = stream("", "100 0 d0 10 10 40.125 40 re f");
    let font = GLYPHS.replace("7 0 R /b 8 0 R", "9 0 R");
    let cell = stream(
        "/Type /Pattern /PatternType 1 /PaintType 1 /TilingType 1 /BBox [0 0 100 100] /XStep 100 \
         /YStep 100 /Resources << >>",
        "10 10 40.125 40 re f",
    );
    let pattern = "<< /PatternType 2 /Shading << /ShadingType 2 /ColorSpace /DeviceGray \
                   /Coords [10 10 40.125 40] /Function 9 0 R >> >>";
    let function = "<< /FunctionType 2 /Domain [0 1] /N 1 /C0 [0.40125] /C1 [1] >>";
    let icon = form("", "10 10 40.125 40 re f");
    let unsaid = icon.replace("/Type /XObject /Subtype /Form ", "");
    for (case, resources, marks, held, object) in [
        (
            "a font",
            "/Font << /H 8 0 R >>",
            "BT /H 60 Tf (a) Tj ET",
            font.as_str(),
            "the Type 3 font object 8",
        ),
        (
            "a cell",
            "/Pattern << /H 8 0 R >>",
            "/Pattern cs /H scn 0 0 80 80 re f",
            &cell,
            "the tiling pattern object 8",
        ),
        (
            "a shading",
            "/Pattern << /H 8 0 R >>",
            "/Pattern cs /H scn 0 0 80 80 re f",
            pattern,
            "the shading or pattern object 8",
        ),
        ("an icon", "", "", &icon, "the form object 8"),
        ("an icon of no kind", "", "", &unsaid, "the form object 8"),
    ] {
        let more = if case == "a shading" {
            function
        } else {
            &glyph
        };
        let look = form(&format!("/Resources << {resources} >>"), marks);
        let stamp = "<< /Type /Annot /Subtype /Widget /FT /Btn /F 4 /AP << /N 7 0 R >> \
                     /MK << /I 8 0 R >> /Rect [10 10 90 90] >>";
        let stamp = if case.starts_with("an icon") {
            stamp.to_owned()
        } else {
            stamp.replace("/MK << /I 8 0 R >> ", "")
        };
        let source = annotated(page("", "", REGION, &[&stamp, &look, held, more]), "6 0 R");
        goes(&format!("{case} of its own"), &source, "0.125");
        let source = catalogued(source, "/Held 8 0 R");
        let report = stays(case, &source, "0.125", object);
        if case == "a shading" {
            assert!(names(&report, "the shading data object 9"), "{report:?}");
        }
    }
}

/// A glyph's description that a font of a look taken whole shares with another font is named, though
/// the font of the look is written nowhere.
#[test]
fn a_description_two_fonts_share_is_named() {
    let glyph = stream("", "100 0 d0 10 10 40.125 40 re f");
    let look = form(
        "/Resources << /Font << /H 8 0 R >> >>",
        "BT /H 60 Tf (a) Tj ET",
    );
    let stamp = "<< /Type /Annot /Subtype /Stamp /F 4 /AP << /N 7 0 R >> /Rect [10 10 90 90] >>";
    let font = GLYPHS.replace("7 0 R /b 8 0 R", "9 0 R");
    let more = [stamp, &look, &font, &glyph, &font];
    let source = annotated(page("", "", REGION, &more), "6 0 R");
    goes("a font of its own", &source, "40.125");
    let source = catalogued(source, "/Held 10 0 R");
    let report = stays(
        "shared",
        &source,
        "40.125",
        "the glyph description object 9",
    );
    assert_eq!(lines(&report).len(), 1, "{:?}", lines(&report));
}

/// An annotation two redacted pages have is taken once, so a look it shares with a third stays for
/// that one, though a structure element points at it.
#[test]
fn an_annotation_of_two_pages_is_counted_once() {
    let first = Pages::first(3);
    let stamp = |rect: &str| {
        let look = first + 3;
        format!("<< /Type /Annot /Subtype /Stamp /F 4 /AP << /N {look} 0 R >> /Rect [{rect}] >>")
    };
    let source = Pages {
        pages: &[
            (first, "", Some(REGION)),
            (first, "", Some(REGION)),
            (first, "", None),
        ],
        more: &[
            &stream("", ""),
            &stamp("10 10 90 90"),
            &stamp("10 10 90 90"),
            &form("", "/Span << /MCID 0 >> BDC 10 10 40.125 40 re f EMC"),
            &format!("<< /Type /MCR /Stm {} 0 R /MCID 0 >>", first + 3),
        ],
    }
    .write();
    let mut objects = objects_of(source);
    for (at, annotation) in [(2, first + 1), (4, first + 1), (6, first + 2)] {
        objects[at] = objects[at].replace("/Annots [", &format!("/Annots [{annotation} 0 R "));
        if !objects[at].contains("/Annots") {
            let entry = format!("/Type /Page /Annots [{annotation} 0 R]");
            objects[at] = objects[at].replace("/Type /Page", &entry);
        }
    }
    let source = catalogued(assemble(&objects), &format!("/Held {} 0 R", first + 4));
    let object = format!("the form object {}", first + 3);
    stays("two pages", &source, "40.125", &object);
}

/// **A drawing made of rectangles is named** (§8.5.4): twelve bars, each a clip and one large fill or
/// a picture of one sample, leave their places, from which a reader draws them again. One picture
/// written in strips, and the few rectangles that bound other marks, say nothing. Where nothing of the
/// bars is left, their places go with them.
#[test]
fn a_drawing_made_of_rectangles_is_named() {
    let places = |bar: fn(usize, usize) -> String| {
        let bars = (0..12).map(|at| bar(12 + 6 * at, 2 + at % 3));
        bars.collect::<Vec<_>>().join(" ")
    };
    let clipped = places(|x, width| format!("q {x}.125 15 {width} 70 re W n 0 0 200 200 re f Q"));
    let pictures = places(|x, width| format!("q {width} 0 0 70 {x}.125 15 cm /Bar Do Q"));
    let inline = places(|x, width| {
        format!("q {width} 0 0 70 {x}.125 15 cm BI /W 1 /H 1 /IM true ID \u{0} EI Q")
    });
    let shaded = places(|x, width| format!("q {x}.125 15 {width} 70 re W n /S sh Q"));
    let bar = stream(
        "/Type /XObject /Subtype /Image /Width 1 /Height 1 /BitsPerComponent 8 \
         /ColorSpace /DeviceGray",
        "K",
    );
    let resources = "/XObject << /Bar 6 0 R >> /Shading << /S << /ShadingType 2 \
                     /ColorSpace /DeviceGray /Coords [0 0 0 200] \
                     /Function << /FunctionType 2 /Domain [0 1] /N 1 >> >> >>";
    let of = |content: &str| page(content, resources, REGION, &[&bar]);
    goes(&shaded, &of(&shaded), "24.125");
    for content in [&clipped, &pictures, &inline] {
        let report = stays(
            content,
            &of(content),
            "24.125",
            "the places of 12 rectangles",
        );
        assert_eq!(lines(&report).len(), 1, "{:?}", lines(&report));
    }
    let strips = (0..8).map(|at| format!("q 80 0 0 10 10.125 {} cm /Bar Do Q", 10 + 10 * at));
    let strips = strips.collect::<Vec<_>>().join(" ");
    let three = clipped.split(" Q").take(3).collect::<Vec<_>>().join(" Q") + " Q";
    let lines_of_text = (0..9).map(|at| {
        let y = 12 + 9 * at;
        format!("q 10.125 {y} 80 9 re W n 20 {y} 9 5 re f Q")
    });
    let lines_of_text = lines_of_text.collect::<Vec<_>>().join(" ");
    for content in [&strips, &three, &lines_of_text] {
        let (report, _) = redacted(&of(content));
        assert_eq!(lines(&report), Vec::<&str>::new(), "{content}");
    }
}

/// **What draws a drawing is not only which places there are** (ADR 10699): the widths and the gaps of a
/// bar code are its drawing however many rows repeat it, and so are the colours or the pictures of the
/// squares of a full grid. A full grid of one colour says nothing.
#[test]
fn a_drawing_that_fills_its_grid_is_named() {
    let bar = |sample: &str| {
        stream(
            "/Type /XObject /Subtype /Image /Width 1 /Height 1 /BitsPerComponent 8 \
             /ColorSpace /DeviceGray",
            sample,
        )
    };
    let of = |content: &str| {
        let resources = "/XObject << /Dark 6 0 R /Light 7 0 R >>";
        page(content, resources, REGION, &[&bar("K"), &bar("W")])
    };
    let labels = |mark: fn(usize, usize, usize) -> String| {
        let bars = (0..24).map(|at| mark(12 + 6 * (at % 12), 15 + 40 * (at / 12), 2 + at % 3));
        bars.collect::<Vec<_>>().join(" ")
    };
    let clips = labels(|x, y, width| format!("q {x} {y} {width} 30 re W n 0 0 200 200 re f Q"));
    let pictures = labels(|x, y, width| format!("q {width} 0 0 30 {x} {y} cm /Dark Do Q"));
    for content in [&clips, &pictures] {
        let (report, _) = redacted(&of(content));
        assert_eq!(lines(&report).len(), 1, "{:?}", lines(&report));
        assert!(names(&report, "the places of 24 rectangles"), "{content}");
    }
    let squares = |mark: &dyn Fn(usize, usize, bool) -> String| {
        let squares = (0..16).map(|at| {
            let (column, row) = (at % 4, at / 4);
            mark(10 + 20 * column, 10 + 20 * row, (column * row) % 2 == 0)
        });
        squares.collect::<Vec<_>>().join(" ")
    };
    let clip = "20 20 re W n 0 0 200 200 re f Q";
    let coloured = squares(&|x, y, is_dark| {
        let grey = u8::from(!is_dark);
        format!("q {grey} g {x} {y} {clip}")
    });
    let shown = squares(&|x, y, is_dark| {
        let name = if is_dark { "Dark" } else { "Light" };
        format!("q 20 0 0 20 {x} {y} cm /{name} Do Q")
    });
    for content in [&coloured, &shown] {
        let (report, _) = redacted(&of(content));
        assert!(
            names(&report, "the places of 16 rectangles"),
            "{content}: {:?}",
            lines(&report)
        );
    }
    let alike = squares(&|x, y, _| format!("q {x} {y} {clip}"));
    assert_eq!(lines(&redacted(&of(&alike)).0), Vec::<&str>::new());
}

/// How many pictures a report says were cleared.
fn cleared(report: &Report) -> usize {
    match &report.outputs[0].origin {
        pdf_transform::Origin::Redacted { images, .. } => *images,
        other => panic!("{other:?}"),
    }
}

/// **A sample goes where the region covers any of its area**, whether or not it covers its middle:
/// §8.9.5.2 has a sample paint a cell of the unit square, and its value is what the covered part of
/// the cell showed. A picture the box of whose corners alone meets the region keeps every sample and
/// is not counted.
#[test]
fn a_sample_covered_in_part_goes() {
    let row = stream(
        "/Type /XObject /Subtype /Image /Width 8 /Height 1 /BitsPerComponent 8 \
         /ColorSpace /DeviceGray",
        "LLLLRRRR",
    );
    let inline = "BI /W 8 /H 1 /BPC 8 /CS /G ID LLLLRRRR EI";
    let of = |place: &str, draws: &str, region: &str| {
        let content = format!("q {place} cm {draws} Q");
        page(&content, "/XObject << /Im 6 0 R >>", region, &[&row])
    };
    let lower = "80 0 0 50 10 10";
    for draws in ["/Im Do", inline] {
        // An object the resources name is written whatever draws it.
        let trace = if draws == inline {
            "LLLLRRRR EI"
        } else {
            "LLLL"
        };
        goes("all of it", &of(lower, draws, "5 5 95 65"), trace);
        let (report, _) = redacted(&of(lower, draws, "5 5 95 30"));
        assert_eq!(cleared(&report), 1, "{draws}");
        // The region ends on the line between two samples, and takes the first four; a second one
        // ends less past the line than the rounding of a place on a page.
        for region in ["10 5 50 65", "10 5 50.0005 65"] {
            let (_, file) = redacted(&of(lower, draws, region));
            if draws != inline {
                assert!(holds(&file, "RRRR") && !holds(&file, "LLLL"), "{region}");
            }
        }
        // A picture of no height is all under a region that holds its line.
        goes("no height", &of("80 0 0 0 10 20", draws, REGION), trace);
        // A square on its corner, the region in the box round it and clear of it.
        let source = of("50 50 -50 50 100 50", draws, "50 50 60 60");
        let (report, file) = redacted(&source);
        assert!(holds(&file, "LLLLRRRR"), "{draws}");
        assert_eq!(cleared(&report), 0, "{draws}");
        assert_eq!(lines(&report), Vec::<&str>::new(), "{draws}");
    }
}

/// **The words of a sequence go with it wherever they stand before `BDC`** (§14.9.4, §7.8.2): in the
/// operator's own list, in one an operand too many follows, in a list inside it, and in a string
/// that is nobody's operand. A list named from the resources refuses the page there too.
#[test]
fn the_words_of_a_sequence_go_wherever_they_stand() {
    for before in [
        "/Span << /ActualText (SECRET) >> BDC",
        "/Span << /ActualText (SECRET) >> 5 BDC",
        "/Span << /ActualText (SECRET) >> true BDC",
        "/Span << /ActualText (SECRET) >> /P2 BDC",
        "/Span << /ActualText (SECRET) >> << /MCID 0 >> BDC",
        "/Span << /MCID 0 /X [<< /Alt (SECRET) >>] >> BDC",
        "/Span (SECRET) << /MCID 0 >> BDC",
        "[(SECRET)] /Span << /MCID 0 >> BDC",
        "<< /ActualText (SECRET) >> /Span BMC",
    ] {
        let source = page(
            &format!("{before} {NEAR} EMC 100 100 9 9 re f"),
            "/XObject << /Im 6 0 R >>",
            REGION,
            &[&picture("")],
        );
        goes(before, &source, "SECRET");
        // One the removal does not reach keeps its words.
        let far = page(
            &format!("{before} {FAR} EMC {NEAR}"),
            "/XObject << /Im 6 0 R >>",
            REGION,
            &[&picture("")],
        );
        assert!(holds(&redacted(&far).1, "SECRET"), "{before}");
    }
    for before in ["/Span /P1 BDC", "/Span /P1 5 BDC", "/Span /P1 null BDC"] {
        let source = page(
            &format!("{before} {NEAR} EMC"),
            "/XObject << /Im 6 0 R >> /Properties << /P1 << /ActualText (SECRET) >> >>",
            REGION,
            &[&picture("")],
        );
        let (report, file) = redact(&source);
        assert!(file.is_none(), "{before}: {:?}", report.warnings);
    }
}

/// **Two copies are the same only where all they hold is** (§8.9.7): what stands in the data of an
/// inline picture opens no array and begins no comment, and a number in an array is compared unless
/// the array is a `TJ`'s.
#[test]
fn copies_that_differ_behind_an_inline_picture_are_named() {
    for before in [
        "BI /W 1 /H 1 /BPC 8 /CS /G ID [ EI",
        "BI /W 1 /H 1 /BPC 8 /CS /G ID % EI",
        "[1 2] 0 d",
    ] {
        let held = form("", &format!("{before} 10 10 80.125 80 re f"))
            .replace("[0 0 200 200]", "[0 0 100 100]");
        let source = region_of(
            page(
                "/X Do q 1 0 0 1 100 0 cm /X Do Q",
                "/XObject << /X 6 0 R >>",
                "1 1 2 2",
                &[&held],
            ),
            "5 95 50 95 5 5 50 5 150 95 195 95 150 5 195 5",
        );
        let (report, _) = redacted(&source);
        assert!(names(&report, "the form object 6"), "{before}: {report:?}");
        assert!(lines(&report)[0].contains("cut differently"), "{before}");
    }
}

/// **A line names the pages that hold the marks, and no other** (§12.5.6.23): the alternate of a
/// picture page 1 cut is page 2's, and a content stream page 2 rewrites for its own region still
/// holds in it what page 1 marked.
#[test]
fn a_line_names_the_pages_that_hold_the_marks() {
    let first = Pages::first(2);
    let resources = format!("/XObject << /Im {} 0 R >>", first + 1);
    let alternates = format!("/Alternates [<< /Image {} 0 R >>]", first + 2);
    let source = Pages {
        pages: &[(first, &resources, Some(REGION)), (first, &resources, None)],
        more: &[
            &stream("", NEAR),
            &picture(&alternates),
            &picture("/Name /Alternate"),
        ],
    }
    .write();
    let (picture_named, alternate) = (
        format!("the image object {}", first + 1),
        format!("image object {}", first + 2),
    );
    let report = stays("an alternate", &source, "LLLLRRRR", &picture_named);
    let said = lines(&report);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(
        names(&report, &alternate) && said[0].contains("page 2 uses them"),
        "{said:?}"
    );

    let first = Pages::first(3);
    let source = Pages {
        pages: &[
            (first, "", Some("5 5 95 25")),
            (first, "", Some("5 100 95 120")),
            (first, "", None),
        ],
        more: &[&stream("", "10 10 20.125 9 re f")],
    }
    .write();
    let object = format!("the page content object {first}");
    let report = stays("a stream of three", &source, "20.125", &object);
    let said = lines(&report);
    assert!(said[0].contains("marked on page 1 is"), "{said:?}");
    assert!(said[0].contains("pages 2 to 3 use it"), "{said:?}");
}

/// **The words come before the shapes**: that marked text stands elsewhere is said before what is
/// said of a clip and of a Type 3 glyph. The clip is one that is not cut: another operator stands in its
/// path (§8.2).
#[test]
fn repeated_words_are_said_before_shapes() {
    let words = "BT /F1 12 Tf 20 20 Td (SECRET) Tj ET";
    let clip = "q 10 10 m 50.125 60 l 1 w 60 10 l h W n 0 0 200 200 re f Q";
    let source = page(
        &format!("{clip} {words} {NEAR} {FAR}"),
        "/XObject << /Im 6 0 R >> /Font << /F1 7 0 R >>",
        REGION,
        &[&picture(""), FONT],
    );
    let source = catalogued(source, "/Outlines 8 0 R");
    let mut objects = objects_of(source);
    objects.push("<< /Type /Outlines /First 9 0 R /Last 9 0 R /Count 1 >>".to_owned());
    objects.push("<< /Title (Secret plans) /Parent 8 0 R /Dest [3 0 R /Fit] >>".to_owned());
    let (report, _) = redacted(&assemble(&objects));
    let at = |words: &str| {
        let mut warnings = report.warnings.iter();
        let found = warnings.position(|warning| warning.detail.contains(words));
        found.unwrap_or_else(|| panic!("{words}: {:?}", report.warnings))
    };
    assert_eq!(at("the image object 6"), 0);
    assert!(at("the image object 6") < at("also stands in"));
    assert!(at("also stands in") < at("clipping paths"));
}

/// **A cap says what it leaves out, and what a joined line says is true of each page in it**: ten
/// pictures of the same two pages, and pictures of page sets that all differ, used and not used.
#[test]
fn a_cap_says_what_it_leaves_out() {
    let first = Pages::first(2);
    let table = (0..10).map(|at| format!("/I{at} {} 0 R", first + 1 + at));
    let resources = format!("/XObject << {} >>", table.collect::<Vec<_>>().join(" "));
    let draws = (0..10).map(|at| NEAR.replace("/Im", &format!("/I{at}")));
    let mut more = vec![stream("", &draws.collect::<Vec<_>>().join(" "))];
    more.extend((0..10).map(|_| picture("")));
    let more: Vec<&str> = more.iter().map(String::as_str).collect();
    let source = Pages {
        pages: &[(first, &resources, Some(REGION)), (first, &resources, None)],
        more: &more,
    }
    .write();
    let (report, _) = redacted(&source);
    let pictures: Vec<&str> = lines(&report)
        .into_iter()
        .filter(|line| line.contains("image object"))
        .collect();
    assert_eq!(pictures.len(), 1, "{pictures:?}");
    assert!(
        pictures[0].contains("and 2 more objects of the same pages"),
        "{pictures:?}"
    );

    // Each page marks a picture of its own, which the next page draws.
    let count = 21;
    let first = Pages::first(count);
    let resources: Vec<String> = (0..count)
        .map(|at| {
            let own = first + 1 + at;
            let before = first + 1 + (at + count - 1) % count;
            format!("/XObject << /Im {own} 0 R /Other {before} 0 R >>")
        })
        .collect();
    let pages: Vec<(usize, &str, Option<&str>)> = resources
        .iter()
        .map(|resources| (first, resources.as_str(), Some(REGION)))
        .collect();
    let mut more = vec![stream(
        "",
        &format!("{NEAR} q 80 0 0 80 110 110 cm /Other Do Q"),
    )];
    more.extend((0..count).map(|_| picture("")));
    let last = the_last_of_six(&pages, &more, "", "the image object");
    assert!(last.contains("one or more of pages"), "{last}");
    assert!(last.contains("To take one out"), "{last}");

    // Each page's content is held by the catalog alone.
    let pages: Vec<(usize, &str, Option<&str>)> = (0..count)
        .map(|at| (first + at, "", Some(REGION)))
        .collect();
    let more = vec![stream("", "10 10 40.125 9 re f"); count];
    let held = (0..count).map(|at| format!("{} 0 R", first + at));
    let held = format!("/Held [{}]", held.collect::<Vec<_>>().join(" "));
    let last = the_last_of_six(&pages, &more, &held, "the page content object");
    assert!(last.contains("could not take them out"), "{last}");
}

/// The last line that names an `object`, of a file whose lines on them reach the cap of six; the
/// catalog states `entries` too.
fn the_last_of_six(
    pages: &[(usize, &str, Option<&str>)],
    more: &[String],
    entries: &str,
    object: &str,
) -> String {
    let more: Vec<&str> = more.iter().map(String::as_str).collect();
    let source = Pages { pages, more: &more }.write();
    let (report, _) = redacted(&catalogued(source, entries));
    let mut said = lines(&report);
    said.retain(|line| line.contains(object));
    assert_eq!(said.len(), 6, "{said:?}");
    assert!(said[5].contains("more objects of these pages"), "{said:?}");
    said[5].to_owned()
}

/// Page numbers past the sixth run of them are counted, up to the last: a picture eight pages mark,
/// one here and one there.
#[test]
fn many_runs_of_pages_end_in_the_last() {
    let count = 17;
    let first = Pages::first(count);
    let resources = format!("/XObject << /Im {} 0 R >>", first + 1);
    let pages: Vec<(usize, &str, Option<&str>)> = (0..count)
        .map(|at| (first, resources.as_str(), (at % 2 == 0).then_some(REGION)))
        .collect();
    let source = Pages {
        pages: &pages,
        more: &[&stream("", NEAR), &picture("")],
    }
    .write();
    let object = format!("the image object {}", first + 1);
    let report = stays("nine pages", &source, "LLLLRRRR", &object);
    let said = lines(&report)
        .into_iter()
        .find(|line| line.contains(&object))
        .expect("the picture's line");
    assert!(
        said.contains("pages 1, 3, 5, 7, 9, 11 and 3 more up to page 17"),
        "{said}"
    );
    assert!(
        said.contains("pages 2, 4, 6, 8, 10, 12 and 2 more up to page 16"),
        "{said}"
    );
}

/// A form a pattern holds as well is said to be held there, and one nothing of the kind holds is not.
#[test]
fn a_form_a_pattern_holds_says_so() {
    let cell = stream(
        "/Type /Pattern /PatternType 1 /PaintType 1 /TilingType 1 /BBox [0 0 100 100] /XStep 100 \
         /YStep 100 /Resources << /XObject << /X 6 0 R >> >>",
        "0 0 9 9 re f",
    );
    for (other, is_held) in [
        ("/Pattern cs /P scn 100 100 100 100 re f", true),
        ("q 1 0 0 1 100 100 cm /X Do Q", false),
    ] {
        let source = page(
            &format!("/X Do {other}"),
            "/XObject << /X 6 0 R >> /Pattern << /P 7 0 R >>",
            REGION,
            &[&form("", "20 20 40.125 40 re f"), &cell],
        );
        let report = stays(other, &source, "40.125", "the form object 6");
        let said = lines(&report)[0];
        assert_eq!(said.contains("may hold it as well"), is_held, "{said}");
    }
}

/// Two Type 3 fonts of which the same is true share one line, which counts the characters of both.
#[test]
fn two_fonts_share_one_line() {
    let glyph = stream("", "100 0 d0 10 10 40.125 40 re f");
    let source = page(
        "BT /F1 40 Tf 20 20 Td (a) Tj /F2 40 Tf (b) Tj ET",
        "/Font << /F1 6 0 R /F2 9 0 R >>",
        REGION,
        &[GLYPHS, &glyph, &glyph, GLYPHS],
    );
    let report = stays("two fonts", &source, "40.125", "the Type 3 font object 6");
    let said = lines(&report);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(names(&report, "the Type 3 font object 9"), "{said:?}");
    assert!(said[0].contains("the shapes of 2 characters"), "{said:?}");
}

/// **The function of a shading holds the colours under the region** (§8.7.4.5), and is named where
/// something else keeps it.
#[test]
fn the_function_of_a_cut_shading_is_named() {
    let samples = stream(
        "/FunctionType 0 /Domain [0 1 0 1] /Range [0 1] /Size [8 8] /BitsPerSample 8",
        &"LLLLRRRR".repeat(8),
    );
    let source = page(
        "q 200 0 0 200 0 0 cm /S sh Q",
        "/Shading << /S << /ShadingType 1 /ColorSpace /DeviceGray /Function 6 0 R >> >>",
        "0 0 130 200",
        &[&samples],
    );
    goes("a function of its own", &source, "LLLL");
    let source = catalogued(source, "/Held 6 0 R");
    stays(
        "a function of two",
        &source,
        "LLLLRRRR",
        "the shading data object 6",
    );
}

/// Whether a warning of the report has every one of `words`.
fn said(report: &Report, words: &[&str]) -> bool {
    let mut warnings = report.warnings.iter();
    warnings.any(|warning| words.iter().all(|word| warning.detail.contains(word)))
}

/// Whether a departure of the report has every one of `words`.
fn departs(report: &Report, words: &[&str]) -> bool {
    let mut departures = report.departures.iter();
    departures.any(|departure| words.iter().all(|word| departure.detail.contains(word)))
}

/// A page whose region takes the word SECRET that it shows, then `more` of its content; its objects
/// from number 7 are `objects`, and number 6 is its font.
fn worded(more: &str, resources: &str, objects: &[&str]) -> Vec<u8> {
    let objects: Vec<&str> = [FONT].into_iter().chain(objects.iter().copied()).collect();
    page(
        &format!("BT /F1 12 Tf 20 20 Td (SECRET) Tj ET {more}"),
        &format!("/Font << /F1 6 0 R >> {resources}"),
        REGION,
        &objects,
    )
}

/// **What a form stands in for goes with it, or is named** (§8.10.4, §14.11.7): the entry that leads to
/// the other file is not written, whatever marks the form itself has, and the file is not either where
/// nothing else names it.
#[test]
fn what_a_form_stands_in_for_goes_or_is_named() {
    let inside = "<< /Type /Filespec /F (plan.pdf) /EF << /F 8 0 R >> >>";
    let file = stream("/Type /EmbeddedFile", "ORIGINAL");
    let reference = "/Ref << /F 7 0 R /Page 0 /ID [(a) (b)] >>";
    let opi = "/OPI << /1.3 << /Type /OPI /Version 1.3 /F 7 0 R >> >>";
    let of = |entries: &str, content: &str, file: &str, names: &str| {
        let proxy = form(entries, content);
        let outer = form("/Resources << /XObject << /X 6 0 R >> >>", "/X Do");
        let more = stream("/Type /EmbeddedFile", "ORIGINAL");
        let objects = [proxy.as_str(), names, more.as_str(), outer.as_str()];
        page(file, "/XObject << /X 6 0 R /Y 9 0 R >>", REGION, &objects)
    };
    assert!(file.contains("ORIGINAL"));
    for entries in [reference, opi] {
        for (case, content, draws) in [
            ("marks under the region", "20 20 40.125 9 re f", "/X Do"),
            ("no marks", "", "/X Do"),
            ("marks elsewhere", "150 150 9 9 re f", "/X Do"),
            ("through another form", "", "/Y Do"),
        ] {
            let case = format!("{case}, {entries}");
            let source = of(entries, content, draws, inside);
            let (report, file) = redacted(&source);
            for trace in ["ORIGINAL", "plan.pdf", "/Ref ", "/OPI "] {
                assert!(!holds(&file, trace), "{case}: {trace} stays");
            }
            assert!(departs(&report, &["plan.pdf", "went with it"]), "{case}");
            assert_eq!(lines(&report), Vec::<&str>::new(), "{case}");
            // The same file, named as an attachment too.
            let names = "/Names << /EmbeddedFiles << /Names [(a) 7 0 R] >> >>";
            let (report, file) = redacted(&catalogued(source, names));
            assert!(holds(&file, "ORIGINAL") && !holds(&file, "/Ref "), "{case}");
            assert!(
                said(&report, &["plan.pdf", "still written in 7 0 R"]),
                "{case}"
            );
            // A file beside this one.
            let beside = "<< /Type /Filespec /F (plan.pdf) >>";
            let (report, file) = redacted(&of(entries, content, draws, beside));
            assert!(!holds(&file, "plan.pdf"), "{case}");
            assert!(said(&report, &["plan.pdf", "did not change"]), "{case}");
        }
        // Drawn where no region meets it too, it stays there.
        let twice = "/X Do q 1 0 0 1 300 0 cm /X Do Q";
        let source = of(entries, "", twice, inside);
        stays(entries, &source, "ORIGINAL", "the form object 6");
        // Clear of the region it is another thing's.
        let clear = "q 1 0 0 1 100 0 cm /X Do Q";
        let (report, file) = redacted(&of(entries, "", clear, inside));
        assert!(holds(&file, "ORIGINAL"), "{entries}");
        assert!(!said(&report, &["plan.pdf"]), "{entries}");
    }
}

/// **The proxy of a picture is no other** (§14.11.7), nor is one in the look of an annotation the
/// region took.
#[test]
fn a_picture_that_stands_in_for_another_file_says_so() {
    let opi = "/OPI << /2.0 << /Type /OPI /Version 2.0 /F 7 0 R >> >>";
    let beside = "<< /Type /Filespec /F (plan.tif) >>";
    let resources = "/XObject << /Im 6 0 R >>";
    let source = page(NEAR, resources, REGION, &[&picture(opi), beside]);
    let (report, file) = redacted(&source);
    assert!(!holds(&file, "plan.tif"));
    assert!(
        said(&report, &["plan.tif", "object 6"]),
        "{:?}",
        report.warnings
    );
    let look = form("/Ref << /F 7 0 R /Page 0 >>", "");
    let stamp = "<< /Type /Annot /Subtype /Stamp /Rect [10 10 90 90] /AP << /N 6 0 R >> >>";
    let source = page("", "", REGION, &[&look, beside, stamp]);
    let (report, file) = redacted(&annotated(source, "8 0 R"));
    assert!(!holds(&file, "plan.tif"));
    assert!(
        said(&report, &["plan.tif", "object 6"]),
        "{:?}",
        report.warnings
    );
}

/// **A page that was made from another says so**: from a named page of the same file (§12.7.7), which
/// no reader shows, and from the Web (§14.10).
#[test]
fn a_page_made_from_another_says_so() {
    let source = |entries: &str, names: &str| {
        let mut objects = objects_of(page(
            NEAR,
            "/XObject << /Im 6 0 R >>",
            REGION,
            &[&picture("")],
        ));
        objects[2] = objects[2].replace("/Type /Page ", &format!("/Type /Page {entries} "));
        catalogued(assemble(&objects), names)
    };
    let templates = "/Names << /Templates << /Names [(form) 3 0 R] >> >>";
    let (report, _) = redacted(&source("/TemplateInstantiated /form", templates));
    assert!(
        said(&report, &["named page \"form\""]),
        "{:?}",
        report.warnings
    );
    let captured = "/Names << /IDS << /Names [(0123456789abcdef) null] >> >>";
    let (report, _) = redacted(&source("/ID (0123456789abcdef)", captured));
    assert!(
        said(&report, &["captured from the Web"]),
        "{:?}",
        report.warnings
    );
    let (report, _) = redacted(&source("", captured));
    assert!(!said(&report, &["captured from the Web"]));
}

/// The width, the height and the samples of each picture in `file`, eight bits to a pixel.
fn pictures_of(file: &[u8]) -> Vec<(usize, usize, Vec<u8>)> {
    let read = Document::open(file.to_vec()).expect("the output opens");
    let numbers = read.xref().object_numbers();
    numbers
        .filter_map(|number| {
            let object = read.get(ObjectId::new(number, 0));
            let stream = object.as_stream()?;
            let side = |key: &str| usize::try_from(read.integer_key(&stream.dict, key)?).ok();
            let (width, height) = (side("Width")?, side("Height")?);
            let samples = read.decoded_stream_data(stream)?;
            (samples.len() == width * height).then(|| (width, height, samples.to_vec()))
        })
        .collect()
}

/// **What is true of many pages is said once** (ADR 10538), of the pages by their numbers.
#[test]
fn pages_made_from_one_page_share_a_line() {
    let first = Pages::first(3);
    let resources = format!("/XObject << /Im {} 0 R >>", first + 1);
    let page = (first, resources.as_str(), Some(REGION));
    let source = Pages {
        pages: &[page, page, page],
        more: &[&stream("", NEAR), &picture("")],
    }
    .write();
    let mut objects = objects_of(source);
    for at in [2, 4, 6] {
        let entries = "/Type /Page /TemplateInstantiated /form /ID (0123456789abcdef) ";
        objects[at] = objects[at].replace("/Type /Page ", entries);
    }
    let names = "/Names << /Templates << /Names [(form) 3 0 R] >> \
                 /IDS << /Names [(0123456789abcdef) null] >> >>";
    let (report, _) = redacted(&catalogued(assemble(&objects), names));
    for words in ["named page \"form\"", "captured from the Web"] {
        let warnings = report.warnings.iter();
        let of: Vec<_> = warnings
            .filter(|warning| warning.detail.contains(words))
            .collect();
        assert_eq!(of.len(), 1, "{of:?}");
        assert!(of[0].detail.contains("pages 1 to 3"), "{of:?}");
    }
}

/// **The other separations of a marked page are named where they are not marked** (§14.11.4): each is a
/// page of its own, and prints the same page in another ink.
#[test]
fn a_separation_without_a_mark_is_named() {
    let first = Pages::first(2);
    let resources = format!("/XObject << /Im {} 0 R >>", first + 1);
    let report = |second: Option<&str>| {
        let source = Pages {
            pages: &[
                (first, &resources, Some(REGION)),
                (first + 2, &resources, second),
            ],
            more: &[&stream("", NEAR), &picture(""), &stream("", "0 0 9 9 re f")],
        }
        .write();
        let mut objects = objects_of(source);
        for (at, ink) in [(2, "Black"), (4, "Gold")] {
            let entries = format!(
                "/Type /Page /SeparationInfo << /Pages [3 0 R 5 0 R] /DeviceColorant /{ink} >> "
            );
            objects[at] = objects[at].replace("/Type /Page ", &entries);
        }
        redacted(&assemble(&objects)).0
    };
    let one = report(None);
    assert!(
        said(&one, &["§14.11.4", "marked on page 1", "on page 2"]),
        "{:?}",
        one.warnings
    );
    assert!(!said(&report(Some("5 5 9 9")), &["§14.11.4"]));
}

/// **A character whose shape stands in for another file names it** (§9.6.4, §8.10.4): the shape stays in
/// the font, and so does what it leads to.
#[test]
fn a_shape_that_stands_in_for_a_file_names_it() {
    let font = "<< /Type /Font /Subtype /Type3 /FontBBox [0 0 100 100] /FontMatrix [0.01 0 0 0.01 0 0] \
                /FirstChar 97 /LastChar 97 /Widths [100] /CharProcs << /a 7 0 R >> \
                /Resources << /XObject << /X 8 0 R >> >> /Encoding << /Differences [97 /a] >> >>";
    let source = page(
        "BT /F1 40 Tf 20 20 Td (a) Tj ET",
        "/Font << /F1 6 0 R >>",
        REGION,
        &[
            font,
            &stream("", "100 0 d0 /X Do"),
            &form("/Ref << /F 9 0 R /Page 0 >>", "10 10 40 40 re f"),
            "<< /Type /Filespec /F (plan.pdf) /EF << /F 10 0 R >> >>",
            &stream("/Type /EmbeddedFile", "ORIGINAL"),
        ],
    );
    let (report, file) = redacted(&source);
    if holds(&file, "ORIGINAL") {
        assert!(said(&report, &["plan.pdf"]), "{:?}", report.warnings);
    } else {
        assert!(departs(&report, &["plan.pdf"]), "{:?}", report.departures);
    }
}

/// The value of the picture in `file` at the point `at` of the page, where the picture is placed
/// by `matrix`: §8.9.5.2's sample that holds the point.
fn sample_at(file: &[u8], matrix: [f64; 6], at: (f64, f64)) -> u8 {
    let read = Document::open(file.to_vec()).expect("the output opens");
    let numbers = read.xref().object_numbers();
    let mut images = numbers.filter_map(|number| {
        let object = read.get(ObjectId::new(number, 0));
        let stream = object.as_stream()?.clone();
        let subtype = read.get_key(&stream.dict, "Subtype");
        (subtype.as_name()?.as_bytes() == b"Image").then_some(stream)
    });
    let image = images.next().expect("a picture");
    let side = |key: &str| {
        let side = read.integer_key(&image.dict, key).expect("a side");
        usize::try_from(side).expect("a size")
    };
    let (width, height) = (side("Width"), side("Height"));
    let samples = read.decoded_stream_data(&image).expect("samples");
    assert_eq!(samples.len(), width * height);
    let [a, b, c, d, left, foot] = matrix;
    let at = (at.0 - left, at.1 - foot);
    let determinant = a * d - b * c;
    let across = (at.0 * d - at.1 * c) / determinant;
    let up = (at.1 * a - at.0 * b) / determinant;
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss,
        reason = "a place in a small picture"
    )]
    let index = |part: f64, count: usize| ((part * count as f64) as usize).min(count - 1);
    samples[index(1.0 - up, height) * width + index(across, width)]
}

/// **A large sample loses what the region covers and little more** (§12.5.6.23): the sample is written
/// as many, and those clear of the region keep its value. A page's background may be one sample.
#[test]
fn a_large_sample_is_cut_and_not_lost() {
    let one = stream(
        "/Type /XObject /Subtype /Image /Width 1 /Height 1 /BitsPerComponent 8 \
         /ColorSpace /DeviceGray",
        "K",
    );
    let resources = "/XObject << /Im 6 0 R >>";
    let whole = [200.0, 0.0, 0.0, 200.0, 0.0, 0.0];
    let content = "q 200 0 0 200 0 0 cm /Im Do Q";
    let (report, file) = redacted(&page(content, resources, "10 10 20 20", &[&one]));
    for (place, value) in [
        ((150.0, 150.0), b'K'),
        ((15.0, 150.0), b'K'),
        ((15.0, 23.0), b'K'),
        ((7.0, 15.0), b'K'),
        ((10.1, 10.1), 0),
        ((19.9, 19.9), 0),
        ((15.0, 15.0), 0),
    ] {
        assert_eq!(sample_at(&file, whole, place), value, "{place:?}");
    }
    assert_eq!(cleared(&report), 1);
    // Two placements that lose different parts of it.
    let two = "q 90 0 0 90 0 0 cm /Im Do Q q 90 0 0 90 100 100 cm /Im Do Q";
    let source = region_of(
        page(two, resources, "0 0 9 9", &[&one]),
        "10 10 20 10 10 20 20 20 150 150 160 150 150 160 160 160",
    );
    let (report, file) = redacted(&source);
    assert_eq!(cleared(&report), 1, "one picture, cut in two copies");
    let mut lost = Vec::new();
    for (width, height, samples) in pictures_of(&file) {
        // The upper left corner of the copy's place, and where in it each of the two regions is.
        let grey = |x: usize, y: usize| samples[(90 - y) * height / 90 * width + x * width / 90];
        lost.push((grey(15, 15), grey(55, 55), grey(80, 20)));
    }
    lost.sort_unstable();
    assert_eq!(lost, [(0, b'K', b'K'), (b'K', 0, b'K')]);
    // In the content itself: the first of its samples is the upper left one.
    let inline = "q 200 0 0 200 0 0 cm BI /W 1 /H 1 /BPC 8 /CS /G ID K EI Q";
    let (_, file) = redacted(&page(inline, "", "10 10 20 20", &[]));
    let read = Document::open(file).expect("the output opens");
    let pages = pdf_model::Pages::new(&read);
    let page_read = pages.get(0).expect("a page");
    let content = page_read.content(&read);
    let start = content.windows(2).position(|two| two == b"BI").expect("BI") + 2;
    let scan = pdf_model::inline_image::scan(&read, &content, start, &page_read.resources, true);
    let image = scan.image.expect("an image");
    let samples = read.image_stream(&image).expect("samples");
    assert_eq!(samples.data.first(), Some(&b'K'));
    assert!(samples.data.contains(&0) && samples.data.len() > 1);
    // Turned by 45 degrees, the region over the lowest corner.
    let turned = [50.0, 50.0, -50.0, 50.0, 100.0, 50.0];
    let content = "q 50 50 -50 50 100 50 cm /Im Do Q";
    let source = page(content, resources, "95 45 105 55", &[&picture("")]);
    let (_, file) = redacted(&source);
    for (place, value) in [
        ((100.0, 51.0), 0),
        ((104.0, 54.5), 0),
        ((100.0, 62.0), b'L'),
        ((100.0, 140.0), b'R'),
        ((145.0, 100.0), b'R'),
    ] {
        assert_eq!(sample_at(&file, turned, place), value, "{place:?}");
    }
}

/// **A picture that is written with other samples says what that costs** (§8.9.5): one so large on the page
/// that its pieces cannot be as small as the mark, and one that asks to be smoothed (§8.9.5.3), which is
/// smoothed between smaller samples then.
#[test]
fn what_cutting_a_picture_costs_is_said() {
    let of = |entries: &str, data: &str, side: u32| {
        let picture = stream(
            &format!(
                "/Type /XObject /Subtype /Image /BitsPerComponent 8 /ColorSpace /DeviceGray {entries}"
            ),
            data,
        );
        let content = format!("q {side} 0 0 {side} 0 0 cm /Im Do Q");
        let resources = "/XObject << /Im 6 0 R >>";
        redacted(&page(&content, resources, "10 10 20 20", &[&picture])).0
    };
    let one = "/Width 1 /Height 1";
    assert!(said(
        &of(one, "K", 1_000_000),
        &["lost more than was marked"]
    ));
    assert!(!said(&of(one, "K", 200), &["lost more than was marked"]));
    let four = "/Width 2 /Height 2";
    let smooth = format!("{four} /Interpolate true");
    assert!(said(&of(&smooth, "ABCD", 200), &["less smooth"]));
    assert!(!said(&of(four, "ABCD", 200), &["less smooth"]));
    let inline = "q 200 0 0 200 0 0 cm BI /W 2 /H 2 /BPC 8 /CS /G /I true ID ABCD EI Q";
    let (report, _) = redacted(&page(inline, "", "10 10 20 20", &[]));
    assert!(said(&report, &["less smooth"]), "{:?}", report.warnings);
}

/// **Bytes past the samples a picture states go when it is cut** (§8.9.5): a picture cropped by its
/// `/Height` alone still has the rows below.
#[test]
fn bytes_past_the_samples_are_not_written_again() {
    let cropped = stream(
        "/Type /XObject /Subtype /Image /Width 8 /Height 1 /BitsPerComponent 8 \
         /ColorSpace /DeviceGray",
        "LLLLRRRRSECRET",
    );
    let resources = "/XObject << /Im 6 0 R >>";
    let source = page(NEAR, resources, "5 5 50 95", &[&cropped]);
    let (_, file) = redacted(&source);
    assert!(holds(&file, "RRRR") && !holds(&file, "SECRET"));
}

/// A mask on a grid of its own (§8.9.6.3) is cut on that grid, and each keeps what no region covers.
#[test]
fn a_mask_of_another_size_than_its_picture_is_cut_on_its_own() {
    let entries = "/Type /XObject /Subtype /Image";
    let picture =
        format!("{entries} /Width 1 /Height 1 /BitsPerComponent 8 /ColorSpace /DeviceGray");
    let mask = format!("{entries} /Width 2 /Height 2 /BitsPerComponent 1 /ImageMask true");
    let source = page(
        "q 200 0 0 200 0 0 cm /Im Do Q",
        "/XObject << /Im 6 0 R >>",
        "10 10 20 20",
        &[
            &stream(&format!("{picture} /Mask 7 0 R"), "K"),
            // One bit a sample, the first highest: 0 1, then 1 0.
            &stream(&format!("{mask} /Filter /ASCIIHexDecode"), "4080>"),
        ],
    );
    let (_, file) = redacted(&source);
    let read = Document::open(file).expect("the output opens");
    let mut found = 0;
    for number in read.xref().object_numbers() {
        let object = read.get(ObjectId::new(number, 0));
        let Some(stream) = object.as_stream() else {
            continue;
        };
        if read.get_key(&stream.dict, "ImageMask") != pdf_syntax::object::Object::Boolean(true) {
            continue;
        }
        found += 1;
        let side = |key: &str| {
            let side = read.integer_key(&stream.dict, key).expect("a side");
            usize::try_from(side).expect("a size")
        };
        assert_eq!((side("Width"), side("Height")), (100, 100));
        let samples = read.decoded_stream_data(stream).expect("samples");
        let bit = |x: usize, y: usize| {
            samples[(99 - y / 2) * side("Width").div_ceil(8) + x / 2 / 8] >> (7 - x / 2 % 8) & 1
        };
        // The upper left, the upper right, the lower left clear of the region, and the lower right.
        let clear = [(50, 150), (150, 150), (50, 50), (150, 50)].map(|(x, y)| bit(x, y));
        assert_eq!(clear, [0, 1, 1, 0]);
        assert_eq!([bit(12, 12), bit(18, 18)], [0, 0]);
    }
    assert_eq!(found, 1);
}

/// A picture blended with its soft mask's `/Matte` and the mask have one size (§11.6.5.2, Table 143), so
/// both are cut alike.
#[test]
fn a_picture_and_the_mask_it_is_blended_with_are_cut_alike() {
    let one = |more: &str| {
        let entries = "/Type /XObject /Subtype /Image /Width 1 /Height 1 /BitsPerComponent 8 \
                       /ColorSpace /DeviceGray";
        stream(&format!("{entries} {more}"), "K")
    };
    let source = page(
        "q 200 0 0 200 0 0 cm /Im Do Q",
        "/XObject << /Im 6 0 R >>",
        "10 10 20 20",
        &[&one("/SMask 7 0 R"), &one("/Matte [0]")],
    );
    let (_, file) = redacted(&source);
    let read = Document::open(file).expect("the output opens");
    let numbers = read.xref().object_numbers();
    let sizes: Vec<(i64, i64)> = numbers
        .filter_map(|number| {
            let object = read.get(ObjectId::new(number, 0));
            let dict = &object.as_stream()?.dict;
            Some((
                read.integer_key(dict, "Width")?,
                read.integer_key(dict, "Height")?,
            ))
        })
        .collect();
    assert_eq!(sizes, [(100, 100), (100, 100)]);
}

/// **Words that no operator shows go with those that were shown** (§7.2.4, §7.8.2, §14.6): in a
/// comment, in a string before an operator that takes none and in a marked-content point's list, of the
/// page or of a form that lost nothing itself.
#[test]
fn words_nothing_shows_go_too() {
    for idle in [
        "BT /F1 12 Tf 120 120 Td (SECRET) (x) Tj ET",
        "BT /F1 12 Tf 120 120 Td [(SECRET)] [(x)] TJ ET",
        "/Span << /ActualText (SECRET) >> DP",
        "% SECRET\n",
        "(SECRET) 0 g",
        "(SECRET)",
        "(SECRET) foo",
        "/Span << /ActualText (Contract with SECRET) >> DP",
    ] {
        let source = worded(idle, "", &[]);
        let (report, file) = redacted(&source);
        assert!(!holds(&file, "SECRET"), "{idle}");
        assert!(
            !said(&report, &["also stands in"]),
            "{idle}: {:?}",
            report.warnings
        );
        // A form the region does not meet is the producer's own, and is named.
        let held = form("/Resources << /Font << /F1 6 0 R >> >>", idle);
        let source = worded("/X Do", "/XObject << /X 7 0 R >>", &[&held]);
        let (report, file) = redacted(&source);
        assert!(holds(&file, "SECRET"), "{idle}");
        assert!(
            said(&report, &["also stands in", "object 7"]),
            "{idle}: {:?}",
            report.warnings
        );
        // One it does meet is written again.
        let shown = form(
            "/Resources << /Font << /F1 6 0 R >> >>",
            &format!("BT /F1 12 Tf 20 20 Td (SECRET) Tj ET {idle}"),
        );
        let resources = "/XObject << /X 6 0 R >>";
        let source = page(
            "/X Do",
            resources,
            REGION,
            &[&shown.replace("/F1 6 0", "/F1 7 0"), FONT],
        );
        assert!(!holds(&redacted(&source).1, "SECRET"), "{idle}, in a form");
    }
    // What a sequence that stays says of itself is named; its look is not changed.
    let kept = "/Span << /ActualText (SECRET) >> BDC 120 120 9 9 re f EMC";
    let (report, file) = redacted(&worded(kept, "", &[]));
    assert!(holds(&file, "SECRET"));
    assert!(
        said(&report, &["also stands in", "page 1"]),
        "{:?}",
        report.warnings
    );
}

/// **Names and the entries of an inline picture are read too** (§14.6.1, §7.8.3, Table 91): a name that
/// holds a word of what was marked is said to stay, and an entry that no reader takes goes from a picture
/// that is cut.
#[test]
fn names_that_hold_the_words_are_named() {
    let bar = stream(
        "/Type /XObject /Subtype /Image /Width 1 /Height 1 /BitsPerComponent 8 \
         /ColorSpace /DeviceGray",
        "K",
    );
    let drawn = "q 9 0 0 9 120 120 cm /SECRET Do Q";
    let inline =
        |matrix: &str| format!("q {matrix} cm BI /W 1 /H 1 /BPC 8 /CS /G /Note (SECRET) ID x EI Q");
    for (content, resources) in [
        ("/SECRET BMC 120 120 9 9 re f EMC", ""),
        ("/SECRET MP", ""),
        (drawn, "/XObject << /SECRET 7 0 R >>"),
        (&inline("9 0 0 9 120 120"), ""),
    ] {
        let (report, file) = redacted(&worded(content, resources, &[&bar]));
        assert!(holds(&file, "SECRET"), "{content}");
        assert!(
            said(&report, &["also stands in", "page 1"])
                || said(&report, &["also stands in", "names of resources"]),
            "{content}: {:?}",
            report.warnings
        );
    }
    let (report, file) = redacted(&worded(&inline("80 0 0 80 10 10"), "", &[]));
    assert!(!holds(&file, "SECRET"));
    assert!(!said(&report, &["also stands in"]), "{:?}", report.warnings);
}

/// **A word of what was marked is looked for, not only the whole of it** (ADR 10698): a title that has
/// the name alone, or the sentence without its full stop, or another sentence with the name.
#[test]
fn a_word_of_what_was_marked_is_found_elsewhere() {
    let content = "BT /F1 12 Tf 20 20 Td (Contract with SECRET.) Tj ET";
    let shown = |more: &str| {
        let content = format!("{content} {more}");
        let resources = "/Font << /F1 6 0 R >>";
        page(&content, resources, "5 5 195 95", &[FONT])
    };
    let titled = |title: &str| {
        let mut objects = objects_of(shown(""));
        objects.push("<< /Type /Outlines /First 8 0 R /Last 8 0 R /Count 1 >>".to_owned());
        objects.push(format!("<< /Title ({title}) /Parent 7 0 R >>"));
        catalogued(assemble(&objects), "/Outlines 7 0 R")
    };
    for title in [
        "SECRET",
        "Contract with SECRET",
        "The secret plan",
        "SE\\103RET",
    ] {
        let (report, _) = redacted(&titled(title));
        assert!(
            said(&report, &["also stands in", "object 8"]),
            "{title}: {:?}",
            report.warnings
        );
    }
    for title in ["Annex 1", "Secretary", "The end"] {
        let (report, _) = redacted(&titled(title));
        assert!(
            !said(&report, &["also stands in"]),
            "{title}: {:?}",
            report.warnings
        );
    }
    let named = catalogued(shown(""), "/Dests << /SECRET [3 0 R /Fit] >>");
    let (report, _) = redacted(&named);
    assert!(said(&report, &["also stands in", "/Dests"]));
    assert!(
        !report
            .warnings
            .iter()
            .any(|warning| warning.detail.contains("SECRET")),
        "a report quotes nothing of what was marked: {:?}",
        report.warnings
    );
    let (_, file) = redacted(&shown("/Span << /ActualText (SECRET) >> DP"));
    assert!(!holds(&file, "SECRET"));
}

/// The array of a `TJ` is the last before it (§7.8.2), so the region takes what that one shows.
#[test]
fn the_last_array_is_the_one_shown() {
    let content = "BT /F1 12 Tf 20 20 Td [(x)] [(SECRET)] TJ 120 120 Td (Kept) Tj ET";
    let source = page(content, "/Font << /F1 6 0 R >>", REGION, &[FONT]);
    let (_, file) = redacted(&source);
    assert!(!holds(&file, "SECRET") && holds(&file, "(Kept)"));
}

/// **What an annotation the region took holds is named where something else keeps it**, whatever the
/// kind of the annotation and wherever it is written: 3D artwork of two annotations (§13.6), a file of
/// one written in `/Annots` itself (§12.5.6.15), a rendition of an additional action (§12.6.3).
#[test]
fn what_a_taken_annotation_holds_is_named() {
    let artwork = stream("/Type /3D /Subtype /U3D", "ARTWORK");
    let three = |rect: &str| format!("<< /Type /Annot /Subtype /3D /Rect [{rect}] /3DD 6 0 R >>");
    let source = page(
        "",
        "",
        REGION,
        &[&artwork, &three("10 10 90 90"), &three("110 110 190 190")],
    );
    let (report, file) = redacted(&annotated(source, "7 0 R 8 0 R"));
    assert!(holds(&file, "ARTWORK"));
    assert!(
        said(&report, &["7 0 R", "/3DD", "6 0 R"]),
        "{:?}",
        report.warnings
    );

    let file_of = "<< /Type /Filespec /F (a.txt) /EF << /F 7 0 R >> >>";
    let data = stream("/Type /EmbeddedFile", "ATTACHED");
    let direct = "<< /Type /Annot /Subtype /FileAttachment /Rect [10 10 90 90] /FS 6 0 R >>";
    let names = "/Names << /EmbeddedFiles << /Names [(a) 6 0 R] >> >>";
    let source = annotated(page("", "", REGION, &[file_of, &data]), direct);
    goes("a file of its own", &source, "ATTACHED");
    let (report, file) = redacted(&catalogued(source, names));
    assert!(holds(&file, "ATTACHED"));
    assert!(
        said(&report, &["page 1", "/FS", "6 0 R"]),
        "{:?}",
        report.warnings
    );

    let screen = "<< /Type /Annot /Subtype /Screen /Rect [10 10 90 90] \
                  /AA << /PO << /S /Rendition /OP 0 /R 7 0 R >> >> >>";
    let rendition = "<< /Type /Rendition /S /MR /C << /S /MCD /D 8 0 R >> >>";
    let clip = stream("/Subtype /Clip", "CLIP");
    let source = annotated(page("", "", REGION, &[screen, rendition, &clip]), "6 0 R");
    let (report, _) = redacted(&catalogued(source, "/Held 7 0 R"));
    assert!(
        said(&report, &["6 0 R", "/AA", "7 0 R"]),
        "{:?}",
        report.warnings
    );
}

/// A field whose widget is written in `/Annots` itself loses its value with it (Table 226).
#[test]
fn the_value_of_a_direct_widget_goes() {
    let field = "<< /FT /Tx /T (name) /V (SECRET) /Kids [] >>";
    let widget = "<< /Type /Annot /Subtype /Widget /Rect [10 10 90 90] /Parent 6 0 R >>";
    let source = annotated(page("", "", REGION, &[field]), widget);
    goes(
        "a direct widget",
        &catalogued(source, "/AcroForm << /Fields [6 0 R] >>"),
        "SECRET",
    );
}

/// **An attachment that cannot be searched is named** (§7.11.4), and a text without the word is not.
#[test]
fn an_attachment_nothing_can_be_read_in_is_named() {
    let of = |name: &str, entries: &str, data: &str| {
        let specification = format!("<< /Type /Filespec /F ({name}) /EF << /F 8 0 R >> >>");
        let source = worded("", "", &[&specification, &stream(entries, data)]);
        catalogued(
            source,
            "/Names << /EmbeddedFiles << /Names [(a) 7 0 R] >> >>",
        )
    };
    for (name, entries, data) in [
        (
            "source.docx",
            "/Type /EmbeddedFile",
            "PK\u{3}\u{4}\u{0}\u{1}",
        ),
        ("other.pdf", "", "%PDF-1.7 and more"),
        ("broken.txt", "/Filter /Nope", "text"),
        (
            "mail.eml",
            "/Type /EmbeddedFile",
            "Subject: plan\nContent-Transfer-Encoding: base64\n\nU0VDUkVU\n",
        ),
        ("a.rtf", "/Type /EmbeddedFile", "{\\rtf1 SE\\'43RET}"),
    ] {
        let (report, _) = redacted(&of(name, entries, data));
        assert!(
            said(&report, &[name, "could not be searched"]),
            "{:?}",
            report.warnings
        );
    }
    for (data, stands) in [
        ("nothing of note\n", false),
        ("the SECRET itself", true),
        ("<p>&#83;ECRET</p>", true),
        ("<p><b>S</b>ECRET</p>", true),
        ("{\"title\": \"\\u0053ECRET\"}", true),
        ("<p>Terms &amp; conditions</p>", false),
    ] {
        let (report, _) = redacted(&of("a.txt", "/Type /EmbeddedFile", data));
        assert!(!said(&report, &["could not be searched"]), "{data}");
        assert_eq!(said(&report, &["also stands in"]), stands, "{data}");
    }
    let script = "/OpenAction << /S /JavaScript /JS 7 0 R >>";
    let source = worded("", "", &[&stream("/Filter /Nope", "x")]);
    let (report, _) = redacted(&catalogued(source, script));
    assert!(
        said(&report, &["object 7", "could not be searched"]),
        "{:?}",
        report.warnings
    );
}

/// **The data of points under the region go** (§12.10.5): of the viewports it meets, and of the forms
/// it cuts. A viewport clear of it keeps its own.
#[test]
fn the_data_of_points_go() {
    let data = "/PtData << /Type /PtData /Subtype /Cloud /Names [/LAT /LON /ALT] \
                /XPTS [[1 2 40.125]] >>";
    let viewport = |area: &str| format!("/VP [<< /Type /Viewport /BBox [{area}] {data} >>]");
    let with = |entries: &str| {
        let mut objects = objects_of(page(
            NEAR,
            "/XObject << /Im 6 0 R >>",
            REGION,
            &[&picture("")],
        ));
        objects[2] = objects[2].replace("/Type /Page ", &format!("/Type /Page {entries} "));
        assemble(&objects)
    };
    let near = with(&viewport("0 0 100 100"));
    goes("a viewport", &near, "40.125");
    assert!(departs(&redacted(&near).0, &["/PtData"]));
    assert!(holds(
        &redacted(&with(&viewport("100 100 200 200"))).1,
        "40.125"
    ));
    // The data are of all the form's area, whatever marks it has there.
    for content in ["20 20 9 9 re f", "150 150 9 9 re f"] {
        let cut = form(data, content);
        let source = page("/X Do", "/XObject << /X 6 0 R >>", REGION, &[&cut]);
        goes(content, &source, "40.125");
    }
}

/// **A destination is named by words** (§12.3.2.4), as a key of the catalog's `/Dests` and as the name a
/// link goes to.
#[test]
fn the_name_of_a_destination_is_read() {
    let named = catalogued(worded("", "", &[]), "/Dests << /SECRET [3 0 R /Fit] >>");
    let (report, _) = redacted(&named);
    assert!(
        said(&report, &["also stands in", "/Dests"]),
        "{:?}",
        report.warnings
    );
    let link = "<< /Type /Annot /Subtype /Link /Rect [110 110 190 190] /Dest /SECRET >>";
    let (report, _) = redacted(&annotated(worded("", "", &[link]), "7 0 R"));
    assert!(
        said(&report, &["also stands in", "object 7"]),
        "{:?}",
        report.warnings
    );
}

/// **A look that draws nothing holds nothing**: two check boxes share one empty form as their off state,
/// and the first goes.
#[test]
fn an_empty_look_is_not_named() {
    let button = |rect: &str, on: &str| {
        format!(
            "<< /Type /Annot /Subtype /Widget /FT /Btn /Rect [{rect}] /AS /Yes \
             /AP << /N << /Yes {on} 0 R /Off 9 0 R >> >> >>"
        )
    };
    for empty in ["", "q Q"] {
        let source = page(
            "",
            "",
            REGION,
            &[
                &button("10 10 90 90", "8"),
                &button("110 110 190 190", "10"),
                &form("", "20 20 40.125 9 re f"),
                &form("", empty),
                &form("", "9 9 9 9 re f"),
            ],
        );
        goes(empty, &annotated(source, "6 0 R 7 0 R"), "40.125");
    }
}

/// **Places that say nothing give no line**: pictures that show something of their own, a table of
/// touching cells, and strips the last of which is smaller.
#[test]
fn places_that_say_nothing_are_not_named() {
    let bar = stream(
        "/Type /XObject /Subtype /Image /Width 1 /Height 1 /BitsPerComponent 8 \
         /ColorSpace /DeviceGray",
        "K",
    );
    let four = [(10, 10), (52, 10), (10, 55), (54, 58)];
    let pictures = four.map(|(x, y)| format!("q 30 0 0 30 {x} {y} cm /Im Do Q"));
    let cells = (0..6).map(|at| {
        let (x, y) = ([10, 40][at % 2], [10, 25, 60][at / 2]);
        let (width, height) = ([30, 50][at % 2], [15, 35, 20][at / 2]);
        format!("q {x} {y} {width} {height} re W n 0 0 200 200 re f Q")
    });
    let strips = (0..8).map(|at| {
        let height = if at == 7 { 4 } else { 10 };
        format!("q 80 0 0 {height} 10 {} cm /Bar Do Q", 10 + 10 * at)
    });
    for content in [
        pictures.join(" "),
        cells.collect::<Vec<_>>().join(" "),
        strips.collect::<Vec<_>>().join(" "),
    ] {
        let resources = "/XObject << /Im 6 0 R /Bar 7 0 R >>";
        let (report, _) = redacted(&page(&content, resources, REGION, &[&picture(""), &bar]));
        assert_eq!(lines(&report), Vec::<&str>::new(), "{content}");
    }
}

//! Applying a redaction, ISO 32000-2 §12.5.6.23 (`doc/questions/A64`).
//!
//! The calibration trap 13 asks for: a page with text inside and outside a `/QuadPoints`
//! region, where after application the inside text is **gone from the content stream** and
//! unrecoverable by extraction, the outside byte-identical, and the file re-opens and
//! re-extracts. Plus the overlay departure, the refusals, and the census — a `/Redact` planted
//! inside an object stream (§7.5.7), which a byte-grep cannot see and the parsed census must.

#![expect(
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::cast_precision_loss,
    reason = "test code: a fixture that cannot be built must fail loudly, its byte offsets are \
              small integers a panic on overflow would only make louder, and a raster coordinate \
              on a 200-unit page is far inside f32's exact range"
)]

use std::fmt::Write as _;

use pdf_model::colour::Conversion;
use pdf_render::Color;
use pdf_syntax::serialize::{Assembly, Form, ObjectStreams, Options, Streams, flate_encode};
use pdf_syntax::{Document, Limits, Object};
use pdf_transform::optimize::OptimizePlan;
use pdf_transform::redact::{OnRefusal, RedactPlan};
use pdf_transform::{
    Budget, Departure, MemorySinks, Origin, Plan, Policy, Protect, Refusal, Secret, Source, apply,
    apply_protected,
};

#[path = "support/irreversible.rs"]
mod irreversible;
mod support;

/// Assembles a one-page PDF: Helvetica in `/F1`, a 200×200 media box, the given content stream
/// and the given annotation dictionaries in `/Annots`.
fn build(content: &str, annotations: &[&str]) -> Vec<u8> {
    let mut objects: Vec<String> = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        String::new(), // page, filled once the annotation object numbers are known
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len() + 1
        ),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
    ];
    let mut annot_refs = String::new();
    for annotation in annotations {
        let number = objects.len() + 1;
        let _ = write!(annot_refs, "{number} 0 R ");
        objects.push((*annotation).to_owned());
    }
    let annots = if annotations.is_empty() {
        String::new()
    } else {
        format!(" /Annots [{}]", annot_refs.trim_end())
    };
    objects[2] = format!(
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << /Font << /F1 5 0 R \
         >> >> /Contents 4 0 R{annots} >>"
    );
    assemble(&objects)
}

/// Writes a flat object list into a §7.5.4 cross-referenced file, objects numbered from one.
fn assemble(objects: &[String]) -> Vec<u8> {
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (index, object) in objects.iter().enumerate() {
        offsets.push(out.len());
        let _ = writeln!(out, "{} 0 obj {object} endobj", index + 1);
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

/// Applies a redaction to the bytes, returning the report and the one output file.
fn redact(bytes: &[u8]) -> (pdf_transform::Report, Vec<u8>) {
    redact_within(bytes, None)
}

/// [`redact`] with the operator's `--image-samples` budget stated.
///
/// Where the walk refuses a page, the default writes nothing (A1188, ADR 3961), and that is
/// checked here for every such fixture; the output returned is then the partial one asked for
/// explicitly, so a test can read what a refused page keeps, and the report is the default's.
fn redact_within(bytes: &[u8], image_samples: Option<u64>) -> (pdf_transform::Report, Vec<u8>) {
    let (report, mut outputs) = redact_asking(bytes, image_samples, OnRefusal::WriteNothing);
    let refused = refused_pages(&report);
    if refused.is_empty() {
        assert_eq!(outputs.len(), 1, "one input, one output");
        let out = outputs.remove(0).1;
        assert_no_survivors(bytes, &[], &out);
        return (report, out);
    }
    assert!(
        outputs.is_empty(),
        "A1188: a refused page writes no file by default, and {} were written",
        outputs.len()
    );
    assert!(
        report.refused.last().is_some_and(
            |last| last.page.is_none() && last.subject == "§12.5.6.23 redaction output"
        ),
        "the output not written is itself named: {:?}",
        report.refused
    );
    let (partial, mut outputs) = redact_asking(bytes, image_samples, OnRefusal::WritePartial);
    assert_eq!(
        refused_pages(&partial),
        refused,
        "the same pages are refused"
    );
    assert_eq!(outputs.len(), 1, "the partial output asked for is written");
    let (name, out) = outputs.remove(0);
    assert_eq!(
        name, "out.NOT-FULLY-REDACTED.pdf",
        "the name says what the file is"
    );
    assert_no_survivors(bytes, &refused, &out);
    (report, out)
}

/// One redaction applied under `on_refusal`, with its report and every file it wrote.
fn redact_asking(
    bytes: &[u8],
    image_samples: Option<u64>,
    on_refusal: OnRefusal,
) -> (pdf_transform::Report, Vec<(String, Vec<u8>)>) {
    let sinks = MemorySinks::new();
    let report = apply(
        &Plan::Redact(RedactPlan {
            source: 0,
            names: "out.pdf".parse().expect("a pattern"),
            image_samples,
            on_refusal,
        }),
        &[Source::new(bytes.to_vec())],
        &sinks,
        &Policy::default(),
        &Budget::default(),
    )
    .expect("the redaction applies");
    (report, sinks.into_outputs())
}

/// The pages a redaction's report refused, counted from 1.
fn refused_pages(report: &pdf_transform::Report) -> Vec<usize> {
    report
        .refused
        .iter()
        .filter_map(|declined| declined.page)
        .collect()
}

/// [`covered_survivors`] found nothing outside `refused`.
fn assert_no_survivors(source: &[u8], refused: &[usize], out: &[u8]) {
    let left = covered_survivors(source, refused, out);
    assert!(
        left.is_empty(),
        "§12.5.6.23 \"shall remove all traces of the specified content\", and the written file \
         still holds what the region covered: {left:#?}"
    );
}

/// What a font dictionary says of its glyphs in words (2324-D11): each text its `/ToUnicode` maps
/// a code to, and all of them in code order; each glyph name its `/Encoding` `/Differences`
/// gives, and all of them in order. A font program's own glyph names are in its decoded stream,
/// which the scan reads as bytes.
fn font_readings(document: &Document, object: &Object) -> Vec<String> {
    let Some(font) = object.as_dict() else {
        return Vec::new();
    };
    let mut readings = Vec::new();
    if let Some(stream) = document.get_key(font, "ToUnicode").as_stream()
        && let Some(data) = document.decoded_stream_data(stream)
    {
        let map = pdf_font::tounicode::ToUnicode::parse(&data);
        let mut all = String::new();
        for mapping in map.mappings() {
            if let pdf_font::tounicode::Mapping::Single { text, .. } = mapping {
                readings.push(text.to_owned());
                all.push_str(text);
            }
        }
        readings.push(all);
    }
    let encoding = document.get_key(font, "Encoding");
    if let Some(encoding) = encoding.as_dict()
        && let Some(differences) = document.get_key(encoding, "Differences").as_array()
    {
        let names: Vec<String> = differences
            .iter()
            .filter_map(Object::as_name)
            .map(|name| String::from_utf8_lossy(name.as_bytes()).into_owned())
            .collect();
        readings.push(names.concat());
        readings.extend(names);
    }
    readings
}

/// What the region covered, read from the source: the text of every placed code whose box meets a
/// region box, in runs, and the region boxes themselves in the display list's space, per page.
struct Covered {
    /// Per page index, the region boxes in the display list's own space.
    regions: Vec<(usize, Vec<pdf_render::geom::Rect>)>,
    /// The runs of text the regions covered that the source carries nowhere outside them.
    runs: Vec<String>,
}

/// The display-space boxes of each `/Redact` annotation on a page: a box per `/QuadPoints`
/// quadrilateral, or the `/Rect` where none is stated (Table 195).
fn region_rects(document: &Document, page: &pdf_model::Page) -> Vec<pdf_render::geom::Rect> {
    let base = pdf_model::content::base_transform(page);
    let numbers = |object: &Object| -> Vec<f32> {
        document.resolve(object).as_array().map_or_default(|items| {
            items
                .iter()
                .filter_map(|item| document.resolve(item).as_number())
                .map(f64_to_f32)
                .collect()
        })
    };
    let annotations = page.dict.get("Annots").map(|a| document.resolve(a));
    let mut out = Vec::new();
    for annotation in annotations.iter().filter_map(|a| a.as_array()).flatten() {
        let annotation = document.resolve(annotation);
        let Some(dict) = annotation.as_dict() else {
            continue;
        };
        let is_redact = dict
            .get("Subtype")
            .and_then(Object::as_name)
            .is_some_and(|name| name.as_bytes() == b"Redact");
        if !is_redact {
            continue;
        }
        let quads = dict.get("QuadPoints").map_or_default(&numbers);
        let boxes: Vec<Vec<f32>> = if quads.len() >= 8 {
            quads
                .as_chunks::<8>()
                .0
                .iter()
                .map(|quad| quad.to_vec())
                .collect()
        } else {
            vec![dict.get("Rect").map_or_default(&numbers)]
        };
        for points in boxes.iter().filter(|points| points.len() >= 4) {
            let mut corners = points
                .as_chunks::<2>()
                .0
                .iter()
                .map(|pair| base.apply(pdf_render::geom::Point::new(pair[0], pair[1])));
            let Some(first) = corners.next() else {
                continue;
            };
            let mut rect = pdf_render::geom::Rect::from_corners(first, first);
            for corner in corners {
                rect = rect.union(pdf_render::geom::Rect::from_corners(corner, corner));
            }
            out.push(rect);
        }
    }
    out
}

/// A page number narrowed to the display list's precision.
#[expect(
    clippy::cast_possible_truncation,
    reason = "a fixture's page coordinates are small numbers, inside f32"
)]
fn f64_to_f32(value: f64) -> f32 {
    value as f32
}

/// Whether any `/Redact` annotation of the page states Table 195's `/RO`.
fn states_an_overlay(document: &Document, page: &pdf_model::Page) -> bool {
    let annotations = page.dict.get("Annots").map(|a| document.resolve(a));
    annotations
        .iter()
        .filter_map(|a| a.as_array())
        .flatten()
        .filter_map(|annotation| document.resolve(annotation).as_dict().cloned())
        .any(|dict| dict.get("RO").is_some())
}

/// A placed code's box, the bounding box of its quadrilateral.
fn quad_rect(quad: &[f32; 8]) -> pdf_render::geom::Rect {
    let mut rect = pdf_render::geom::Rect::from_corners(
        pdf_render::geom::Point::new(quad[0], quad[1]),
        pdf_render::geom::Point::new(quad[0], quad[1]),
    );
    for pair in quad.as_chunks::<2>().0 {
        let point = pdf_render::geom::Point::new(pair[0], pair[1]);
        rect = rect.union(pdf_render::geom::Rect::from_corners(point, point));
    }
    rect
}

/// Whether two boxes overlap with an area, the touch excluded — the removal's own rule (a touch
/// removes nothing).
fn meets(a: pdf_render::geom::Rect, b: pdf_render::geom::Rect) -> bool {
    a.min.x < b.max.x && a.max.x > b.min.x && a.min.y < b.max.y && a.max.y > b.min.y
}

/// The text each run of consecutive placed codes the regions meet reads back as, and the text of
/// every code they do not meet.
fn split_text(
    interpretation: &pdf_model::Interpretation,
    regions: &[pdf_render::geom::Rect],
) -> (Vec<String>, String) {
    let mut runs: Vec<String> = Vec::new();
    let mut outside = String::new();
    let mut current = String::new();
    for placed in &interpretation.text_layer {
        let text = interpretation.text.get(placed.span.clone()).unwrap_or("");
        if regions
            .iter()
            .any(|region| meets(quad_rect(&placed.quad), *region))
        {
            current.push_str(text);
            outside.push(' ');
        } else {
            outside.push_str(text);
            current.push(' ');
        }
    }
    runs.push(current);
    outside.push('\n');
    let runs = runs
        .iter()
        .flat_map(|run| run.split_whitespace())
        .map(str::to_owned)
        .collect();
    (runs, outside)
}

/// What the source's regions covered (see [`Covered`]).
fn covered(source: &[u8]) -> Covered {
    let document =
        Document::open_with_limits(source.to_vec(), Limits::DEFAULT).expect("the source opens");
    let pages = pdf_model::Pages::new(&document);
    let mut regions = Vec::new();
    let mut runs: Vec<String> = Vec::new();
    let mut outside = String::new();
    for index in 0..pages.len() {
        let Some(page) = pages.get(index) else {
            continue;
        };
        let rects = region_rects(&document, &page);
        let draw = pdf_transform::render::page_to_draw(&page, None, false);
        let interpretation = pdf_model::interpret(&document, &draw);
        let (mut inside, _) = split_text(&interpretation, &rects);
        // A word this short is too common to be searched for across a whole file; the placed
        // check below still sees every code.
        inside.retain(|word| word.chars().filter(|c| c.is_alphanumeric()).count() >= 3);
        // What the page's annotations show outside the regions is the source's too, and an
        // appearance that draws a form the region also covers keeps that form's words in the file.
        let shown = pdf_transform::render::page_to_draw(&page, None, true);
        let (_, out) = split_text(&pdf_model::interpret(&document, &shown), &rects);
        outside.push_str(&out);
        runs.extend(inside);
        if !rects.is_empty() {
            regions.push((index, rects));
        }
    }
    // A word the source also shows outside every region is not the region's to remove, so it is
    // no evidence of a trace where it is found.
    runs.retain(|run| !outside.contains(run.as_str()));
    runs.sort();
    runs.dedup();
    Covered { regions, runs }
}

/// The five byte readings a run is searched under: Latin-1, and UTF-16 either way at either
/// alignment.
fn byte_readings(bytes: &[u8]) -> Vec<String> {
    let units = |bytes: &[u8], big: bool| -> String {
        let units: Vec<u16> = bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| {
                if big {
                    u16::from_be_bytes(*pair)
                } else {
                    u16::from_le_bytes(*pair)
                }
            })
            .collect();
        String::from_utf16_lossy(&units)
    };
    let odd = bytes.get(1..).unwrap_or_default();
    vec![
        bytes.iter().copied().map(char::from).collect(),
        units(bytes, true),
        units(bytes, false),
        units(odd, true),
        units(odd, false),
    ]
}

/// Every string an object holds, at any depth, under every reading.
fn object_strings(object: &Object, out: &mut Vec<String>, depth: usize) {
    if depth > 32 {
        return;
    }
    match object {
        Object::String(bytes) => {
            out.extend(byte_readings(bytes));
            out.push(pdf_syntax::text_string(bytes));
        }
        Object::Array(items) => {
            for item in items.iter() {
                object_strings(item, out, depth + 1);
            }
        }
        Object::Dictionary(dict) => {
            for (_, value) in dict.iter() {
                object_strings(value, out, depth + 1);
            }
        }
        Object::Stream(stream) => {
            for (_, value) in stream.dict.iter() {
                object_strings(value, out, depth + 1);
            }
        }
        _ => {}
    }
}

/// The RGBA samples of every image the display list draws whose centre lies in a region, one list
/// per image drawn. Clips are not applied: a sample clipped away is still in the file, and a
/// clip that hides one is exactly what §12.5.6.23 forbids.
fn region_samples(
    commands: &[pdf_render::Command],
    regions: &[pdf_render::geom::Rect],
    out: &mut Vec<Vec<[u8; 4]>>,
) {
    for command in commands {
        match command {
            pdf_render::Command::Image {
                image: pdf_render::ImageSource::Decoded(image),
                transform,
                ..
            } => {
                let mut samples = Vec::new();
                // The raster as the four bytes a sample its layout states (ADR 6453): a grey
                // or a stencil's coverage is held one byte a sample (ADR 6605).
                let rgba = image.rgba_samples();
                for row in 0..image.height {
                    for col in 0..image.width {
                        let u = (col as f32 + 0.5) / image.width as f32;
                        let v = 1.0 - (row as f32 + 0.5) / image.height as f32;
                        let point = transform.apply(pdf_render::geom::Point::new(u, v));
                        let inside = regions.iter().any(|region| {
                            point.x > region.min.x
                                && point.x < region.max.x
                                && point.y > region.min.y
                                && point.y < region.max.y
                        });
                        if inside {
                            let at = ((row * image.width + col) * 4) as usize;
                            samples.push([rgba[at], rgba[at + 1], rgba[at + 2], rgba[at + 3]]);
                        }
                    }
                }
                out.push(samples);
            }
            pdf_render::Command::Group { commands, .. } => {
                region_samples(commands, regions, out);
            }
            pdf_render::Command::Shaped { object, .. } => {
                region_samples(std::slice::from_ref(object), regions, out);
            }
            _ => {}
        }
    }
}

/// The shared whole-file scan every redaction in this file passes (2324-D09): each place the
/// written file still holds what a region covered.
///
/// The covered text is read from the source independently of the removal — every placed code
/// whose box meets a region box, in runs of words the source shows nowhere outside the regions —
/// and searched for in the output's raw bytes, in every string of every object under five
/// readings, in every stream decoded, and in the text the output's page places in the region.
/// The covered image data is checked in the output's own drawing: every image sample whose centre
/// lies in a region must be one destroyed value, wherever the source's were not all one value.
/// `refused` is empty except for a partial output asked for explicitly (A1188, ADR 3961), whose
/// refused pages are written as the file had them: their regions, and the whole-file search that
/// would find their text, are left out there and nowhere else.
fn covered_survivors(source: &[u8], refused: &[usize], out: &[u8]) -> Vec<String> {
    let covered = covered(source);
    let mut found = Vec::new();
    let document = Document::open_with_limits(out.to_vec(), Limits::DEFAULT).expect("it opens");
    if refused.is_empty() {
        let mut places: Vec<(String, String)> = byte_readings(out)
            .into_iter()
            .map(|text| ("raw".to_owned(), text))
            .collect();
        let size = document
            .trailer()
            .get("Size")
            .and_then(Object::as_integer)
            .and_then(|size| u32::try_from(size).ok())
            .unwrap_or(0);
        for number in 1..size {
            let object = document.get(pdf_syntax::ObjectId {
                number,
                generation: 0,
            });
            let mut strings = Vec::new();
            object_strings(&object, &mut strings, 0);
            places.extend(
                strings
                    .into_iter()
                    .map(|text| (format!("object {number}"), text)),
            );
            places.extend(
                font_readings(&document, &object)
                    .into_iter()
                    .map(|text| (format!("the font of object {number}"), text)),
            );
            if let Some(stream) = object.as_stream()
                && let Some(data) = document.decoded_stream_data(stream)
            {
                places.extend(
                    byte_readings(&data)
                        .into_iter()
                        .map(|text| (format!("stream {number}"), text)),
                );
            }
        }
        for run in &covered.runs {
            for (place, text) in &places {
                if text.contains(run.as_str()) {
                    found.push(format!("{run:?} in {place}"));
                }
            }
        }
    }
    let source_document =
        Document::open_with_limits(source.to_vec(), Limits::DEFAULT).expect("the source opens");
    let pages = pdf_model::Pages::new(&document);
    let source_pages = pdf_model::Pages::new(&source_document);
    for (index, rects) in &covered.regions {
        if refused.contains(&(index + 1)) {
            continue;
        }
        let page = pages.get(*index).expect("the output keeps every page");
        let interpretation = pdf_model::interpret(&document, &page);
        let (inside, _) = split_text(&interpretation, rects);
        // A region with Table 195's `/RO` has the producer's form drawn over it after the
        // removal, and that form's text is placed there by right; anywhere else no code the
        // output places may meet a region at all.
        let overlaid = source_pages
            .get(*index)
            .is_some_and(|page| states_an_overlay(&source_document, &page));
        for word in inside
            .iter()
            .filter(|word| !overlaid || covered.runs.contains(word))
        {
            found.push(format!(
                "{word:?} placed in the region of page {}",
                index + 1
            ));
        }
        let source_page = source_pages.get(*index).expect("the source page");
        let draw = pdf_transform::render::page_to_draw(&source_page, None, false);
        let mut before = Vec::new();
        region_samples(
            pdf_model::interpret(&source_document, &draw)
                .display_list
                .commands(),
            rects,
            &mut before,
        );
        let held = before
            .iter()
            .any(|samples| samples.windows(2).any(|pair| pair[0] != pair[1]));
        let mut after = Vec::new();
        region_samples(interpretation.display_list.commands(), rects, &mut after);
        for samples in &after {
            if held && samples.windows(2).any(|pair| pair[0] != pair[1]) {
                found.push(format!(
                    "an image on page {} still holds distinct samples in the region",
                    index + 1
                ));
            }
        }
    }
    found.sort();
    found.dedup();
    found
}

/// The extracted text of a document's first page — the same string
/// `pdf_model::interpret(...).text` gives, which is what `pdf-retrieve` returns by default.
fn page_text(bytes: &[u8]) -> String {
    let document = Document::open_with_limits(bytes.to_vec(), Limits::DEFAULT).expect("it opens");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    pdf_model::interpret(&document, &page).text
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack
        .windows(needle.len())
        .any(|window| window == needle)
}

/// The calibration: inside a `/QuadPoints` region the text is gone from the content stream and
/// unrecoverable; outside it the bytes are identical; the file re-opens and re-extracts.
#[test]
fn text_inside_a_quadpoints_region_is_removed_and_outside_it_is_byte_identical() {
    // "KEEP" sits at y = 150, "SECRET" at y = 50; the region is the band [10,40]–[130,66].
    let content = "BT /F1 12 Tf 20 150 Td (KEEP) Tj ET\nBT /F1 12 Tf 20 50 Td (SECRET) Tj ET";
    let bytes = build(
        content,
        &["<< /Type /Annot /Subtype /Redact /Rect [10 40 130 66] \
           /QuadPoints [10 66 130 66 10 40 130 40] >>"],
    );
    assert!(contains(&bytes, b"SECRET"), "the fixture holds the secret");

    let (report, out) = redact(&bytes);

    assert!(
        report.refused.is_empty(),
        "nothing was refused: {:?}",
        report.refused
    );
    assert!(
        !contains(&out, b"SECRET"),
        "the removed text is gone from the file, not merely covered"
    );
    assert!(
        contains(&out, b"(KEEP)"),
        "the surviving show operator is byte-identical"
    );
    assert!(
        !contains(&out, b"/Redact"),
        "§12.5.6.23: the redaction annotation is removed too"
    );

    let text = page_text(&out);
    assert!(
        text.contains("KEEP"),
        "the outside text re-extracts: {text:?}"
    );
    assert!(
        !text.contains("SECRET"),
        "the removed text is unrecoverable by extraction: {text:?}"
    );

    let Some(Origin::Redacted {
        annotations,
        glyphs,
        ..
    }) = report.outputs.first().map(|output| output.origin.clone())
    else {
        panic!("the report states a redacted origin");
    };
    assert_eq!(annotations, 1, "one annotation applied");
    assert_eq!(glyphs, 6, "the six glyphs of SECRET were removed");
}

/// Text on an optional-content layer the default configuration turns off is still in the file,
/// and a layer is a reader's setting: the removal takes it as it takes drawn text. §8.11.3.1 hides
/// a section's marks and not its codes, so the interpreter places every code it shows and the
/// walk's count of codes holds across the hidden section (ADR 5557).
#[test]
fn text_on_a_layer_that_is_off_is_removed_as_drawn_text_is() {
    let content = "BT /F1 12 Tf 20 150 Td (KEEP) Tj ET\n\
                   /OC /Hidden BDC BT /F1 12 Tf 20 50 Td (SECRET) Tj ET EMC\n\
                   BT /F1 12 Tf 20 100 Td (AFTER) Tj ET";
    let bytes = assemble(&[
        "<< /Type /Catalog /Pages 2 0 R /OCProperties << /OCGs [6 0 R] /D << /OFF [6 0 R] >> \
         >> >>"
            .to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << /Font << /F1 5 0 R \
         >> /Properties << /Hidden 6 0 R >> >> /Contents 4 0 R /Annots [7 0 R] >>"
            .to_owned(),
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len() + 1
        ),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
        "<< /Type /OCG /Name (hidden) >>".to_owned(),
        "<< /Type /Annot /Subtype /Redact /Rect [10 40 130 66] >>".to_owned(),
    ]);
    assert!(contains(&bytes, b"SECRET"), "the fixture holds the secret");

    let (report, out) = redact(&bytes);

    assert!(
        report.refused.is_empty(),
        "nothing was refused: {:?}",
        report.refused
    );
    assert!(
        !contains(&out, b"SECRET"),
        "the hidden text is gone from the file"
    );
    let text = page_text(&out);
    assert!(
        text.contains("KEEP") && text.contains("AFTER"),
        "the text on either side of the hidden section survives: {text:?}"
    );
    let Some(Origin::Redacted { glyphs, .. }) =
        report.outputs.first().map(|output| output.origin.clone())
    else {
        panic!("the report states a redacted origin");
    };
    assert_eq!(glyphs, 6, "the six glyphs of SECRET were removed");
}

/// Per-glyph removal inside one show operator: `[(A) -5000 (B)] TJ` places B far to the right,
/// where a narrow region catches it and leaves A. The advance restoration (§9.4.4's `w0`, read
/// from the placed quad) keeps A where it was.
#[test]
fn one_glyph_is_removed_from_the_middle_of_a_show_operator() {
    let content = "BT /F1 12 Tf 20 100 Td [(A) -5000 (B)] TJ ET";
    let bytes = build(
        content,
        &["<< /Type /Annot /Subtype /Redact /Rect [78 94 130 112] >>"],
    );
    let (report, out) = redact(&bytes);

    assert!(
        report.refused.is_empty(),
        "nothing refused: {:?}",
        report.refused
    );
    let Some(Origin::Redacted { glyphs, .. }) =
        report.outputs.first().map(|output| output.origin.clone())
    else {
        panic!("a redacted origin");
    };
    assert_eq!(glyphs, 1, "exactly the one glyph in the region went");
    let text = page_text(&out);
    assert_eq!(text.trim(), "A", "B is gone and A survives: {text:?}");
    assert!(contains(&out, b"TJ"), "the operator was rebuilt as a TJ");
}

/// The whole-file scan's calibration (2324-D09): the page's content is `FlateDecode`, so a search
/// of the raw bytes cannot see a code the removal kept, and the scan [`redact`] runs on every
/// output — every stream decoded, and the codes the output places in the region — is what must.
/// Planting a kept code in `redact/text.rs` fails this test through that scan alone.
#[test]
fn a_removed_code_in_a_compressed_stream_is_searched_for_decoded() {
    let content = b"BT /F1 12 Tf 20 100 Td (KEEP) Tj 0 -50 Td (SECRETX) Tj ET";
    let encoded = flate_encode(content, 6).expect("the fixture's content compresses");
    let mut stream = format!(
        "<< /Length {} /Filter /FlateDecode >>\nstream\n",
        encoded.len()
    )
    .into_bytes();
    stream.extend_from_slice(&encoded);
    stream.extend_from_slice(b"\nendstream");
    let bytes = assemble_bytes(&[
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << /Font << /F1 5 0 R \
          >> >> /Contents 4 0 R /Annots [6 0 R] >>"
            .to_vec(),
        stream,
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
        b"<< /Type /Annot /Subtype /Redact /Rect [10 40 150 66] >>".to_vec(),
    ]);
    assert!(
        !contains(&bytes, b"SECRETX"),
        "the source's words are compressed, out of a raw search's reach"
    );
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    assert_eq!(page_text(&out).trim(), "KEEP");
}

/// A redaction that states `/OverlayText` gets the removal and a reported departure: the content
/// is gone, the overlay is not composed (A64/A65's provenance fence).
#[test]
fn an_overlay_is_a_reported_departure_not_a_drawn_mark() {
    let content = "BT /F1 12 Tf 20 50 Td (SECRET) Tj ET";
    let bytes = build(
        content,
        &["<< /Type /Annot /Subtype /Redact /Rect [10 40 130 66] \
           /IC [0 0 0] /OverlayText (REDACTED) /DA (/Helv 0 Tf 0 g) >>"],
    );
    let (report, out) = redact(&bytes);

    assert!(!contains(&out, b"SECRET"), "the content is still removed");
    assert!(
        !contains(&out, b"REDACTED"),
        "the overlay text is not composed onto the page"
    );
    let departures: Vec<&Departure> = report.departures.iter().collect();
    assert_eq!(departures.len(), 1, "the departure is reported once");
    assert_eq!(departures[0].page, Some(1), "on the page it happened");
    assert!(
        departures[0].detail.contains("overlay"),
        "the departure says what was not composed: {:?}",
        departures[0]
    );
}

/// A page whose region also holds a painted path is refused by name — the content and the
/// annotation are left as the file wrote them, never cut wrong (trap 5).
/// Every mark the display list carries, as its extent in the display list's own space.
///
/// A redaction's proof is that no mark survives whose extent meets the region, so the walk has to
/// see *every* command — a group's elements as much as a page-level fill, since a group draws
/// what its elements draw. Clips are not applied: a mark clipped away would read here as a mark,
/// which is the safe direction for a test asserting that nothing is left.
fn mark_extents(commands: &[pdf_render::Command]) -> Vec<pdf_render::geom::Rect> {
    let mut out = Vec::new();
    for command in commands {
        match command {
            pdf_render::Command::Fill {
                path, transform, ..
            }
            | pdf_render::Command::Stroke {
                path, transform, ..
            } => out.extend(path.bounds(*transform)),
            pdf_render::Command::Image { transform, .. } => {
                // §8.9.4 places an image in the unit square of user space; its extent is that
                // square under the placing transform.
                out.push(pdf_render::geom::Rect::from_corners(
                    transform.apply(pdf_render::geom::Point::new(0.0, 0.0)),
                    transform.apply(pdf_render::geom::Point::new(1.0, 1.0)),
                ));
            }
            pdf_render::Command::Group { commands, .. } => {
                out.extend(mark_extents(commands));
            }
            pdf_render::Command::Shaped { object, .. } => {
                out.extend(mark_extents(std::slice::from_ref(object)));
            }
            // The enum is non-exhaustive; a command this walk does not know is a mark it cannot
            // measure, so it is reported as covering everything and the caller's assertion fails
            // — never as nothing, which would make a new command read as a clean region.
            _ => out.push(pdf_render::geom::Rect::from_corners(
                pdf_render::geom::Point::new(f32::MIN, f32::MIN),
                pdf_render::geom::Point::new(f32::MAX, f32::MAX),
            )),
        }
    }
    out
}

/// Asserts that no mark in the output's first page reaches into the user-space region.
///
/// The region is mapped through `base_transform` into the display list's own space, which is the
/// space the marks are in — `doc/traps` 12a: the display list's space is not the page's, and the
/// flip lives in that one function.
/// The colour at one page point of a rasterised page, as three eight-bit components.
///
/// The fixtures' page is `PAGE_POINTS` square and the reference rasterises it at its own
/// resolution, so the point is scaled by the raster's width rather than assumed to be a pixel.
/// Integer arithmetic throughout, because every point asked about here is a whole number.
fn page_pixel(raster: &pdf_render::Raster, x: u32, y: u32) -> [u8; 3] {
    let column = x.saturating_mul(raster.width) / PAGE_POINTS;
    let row = y.saturating_mul(raster.height) / PAGE_POINTS;
    let scan = raster.height.saturating_sub(1).saturating_sub(row);
    let at = usize::try_from(scan.saturating_mul(raster.width).saturating_add(column))
        .expect("a raster index fits a usize")
        .saturating_mul(4);
    [raster.data[at], raster.data[at + 1], raster.data[at + 2]]
}

/// The side of the square page every fixture in this file draws on, in points.
const PAGE_POINTS: u32 = 200;

fn no_mark_meets(bytes: &[u8], region: [f32; 4]) {
    let document = Document::open_with_limits(bytes.to_vec(), Limits::DEFAULT).expect("it opens");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let base = pdf_model::content::base_transform(&page);
    let corners = [
        base.apply(pdf_render::geom::Point::new(region[0], region[1])),
        base.apply(pdf_render::geom::Point::new(region[2], region[3])),
    ];
    let quad = pdf_render::geom::Rect::from_corners(corners[0], corners[1]);
    let list = pdf_model::interpret(&document, &page).display_list;
    for extent in mark_extents(list.commands()) {
        assert!(
            extent.intersection(quad).is_none(),
            "a mark at {extent:?} still reaches the redacted region {quad:?}"
        );
    }
}

/// A painted path partly under the region keeps the part outside it and loses the part inside:
/// §12.5.6.23 asks for the content to be *removed*, so the geometry that described the removed
/// marks is gone from the content stream rather than covered or clipped.
#[test]
fn a_painted_path_is_cut_to_the_region_s_complement() {
    // A black bar from x = 20 to x = 120 at y = 40..60; the region takes everything from x = 60.
    let content = "0 0 0 rg 20 40 100 20 re f";
    let bytes = build(
        content,
        &["<< /Type /Annot /Subtype /Redact /Rect [60 30 140 80] >>"],
    );
    let (report, out) = redact(&bytes);

    assert!(
        report.refused.is_empty(),
        "the path is cut, not refused: {:?}",
        report.refused
    );
    let Some(Origin::Redacted { paths, .. }) =
        report.outputs.first().map(|output| output.origin.clone())
    else {
        panic!("a redacted origin");
    };
    assert_eq!(paths, 1, "one painted path was cut");
    assert!(
        !contains(&out, b"20 40 100 20 re"),
        "the rectangle that described the removed marks is gone from the file"
    );
    no_mark_meets(&out, [60.0, 30.0, 140.0, 80.0]);

    // What survives is the bar's left end, and it is still painted.
    let document = Document::open_with_limits(out.clone(), Limits::DEFAULT).expect("it opens");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let extents = mark_extents(
        pdf_model::interpret(&document, &page)
            .display_list
            .commands(),
    );
    assert_eq!(extents.len(), 1, "one surviving mark: {extents:?}");
    let base = pdf_model::content::base_transform(&page);
    let expected = pdf_render::geom::Rect::from_corners(
        base.apply(pdf_render::geom::Point::new(20.0, 40.0)),
        base.apply(pdf_render::geom::Point::new(60.0, 60.0)),
    );
    let survivor = extents[0];
    assert!(
        (survivor.min.x - expected.min.x).abs() < 0.05
            && (survivor.max.x - expected.max.x).abs() < 0.05
            && (survivor.min.y - expected.min.y).abs() < 0.05
            && (survivor.max.y - expected.max.y).abs() < 0.05,
        "the survivor is the bar's left end: {survivor:?} vs {expected:?}"
    );
}

/// The pixels a page draws, at 150 dpi through the correctness-oracle backend.
fn pixels(bytes: &[u8]) -> pdf_render::Raster {
    support::oracle(bytes, 0)
}

/// The cut proved in pixels rather than in operators: outside the region the redacted page is
/// identical to the original, and inside it nothing is drawn.
///
/// The comparison skips a one-pixel band around the region, because the cut deliberately reaches
/// [`REGION_PAD`]'s hundredth of a point past the quad so that writing the new vertices back and
/// reading them as §7.3.3 reals cannot leave a sliver of the removed marks alive. A boundary
/// pixel therefore carries a fraction of a percent less coverage, which is the safe direction and
/// not a difference the comparison is about.
#[test]
fn the_cut_page_is_pixel_identical_outside_the_region_and_empty_inside_it() {
    let content = "0 0 0 rg 20 40 100 20 re f\n0 0 1 rg 20 150 30 10 re f";
    let bytes = build(
        content,
        &["<< /Type /Annot /Subtype /Redact /Rect [60 30 140 80] >>"],
    );
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);

    let before = pixels(&bytes);
    let after = pixels(&out);
    assert_eq!((before.width, before.height), (after.width, after.height));
    assert_eq!(before.format, after.format);

    // The region in the raster's own space: 150 dpi over 72 units to the inch, and y measured
    // down from the top of a 200-unit page (trap 12a).
    let scale = 150.0_f32 / 72.0;
    let left = 60.0 * scale;
    let right = 140.0 * scale;
    let top = (200.0 - 80.0) * scale;
    let bottom = (200.0 - 30.0) * scale;

    let stride = before.width as usize * 4;
    let mut inside = 0usize;
    let mut marked = false;
    for y in 0..before.height {
        for x in 0..before.width {
            let at = y as usize * stride + x as usize * 4;
            let (fx, fy) = (x as f32, y as f32);
            // A one-pixel band either side of the boundary is skipped: the cut reaches a
            // hundredth of a point past the quad by construction (`paths::REGION_PAD`), and a
            // boundary pixel's coverage is a rasteriser's business rather than this test's.
            let well_inside =
                fx > left + 1.0 && fx < right - 1.0 && fy > top + 1.0 && fy < bottom - 1.0;
            let well_outside =
                fx < left - 1.0 || fx > right + 1.0 || fy < top - 1.0 || fy > bottom + 1.0;
            if well_inside {
                inside += 1;
                marked |= before.data[at] != 0xFF;
                // Nothing is drawn there: the oracle's page starts white and stays white.
                assert_eq!(
                    &after.data[at..at + 3],
                    &[0xFF, 0xFF, 0xFF],
                    "a pixel at ({x}, {y}) inside the region is still marked"
                );
            } else if well_outside {
                assert_eq!(
                    &after.data[at..at + 4],
                    &before.data[at..at + 4],
                    "a pixel at ({x}, {y}) outside the region changed"
                );
            }
        }
    }
    assert!(inside > 1000, "the region covers a real part of the page");
    // And the comparison could have failed: the original does mark the region.
    assert!(
        marked,
        "the original page marks the region, so the test can fail"
    );
}

/// A painted path wholly inside the region loses every one of its marks, and the painting
/// operator goes with the geometry — an empty path painted is not what the producer wrote.
#[test]
fn a_painted_path_inside_the_region_is_deleted_entirely() {
    let content = "0 0 0 rg 20 40 30 10 re f\n0 0 0 rg 20 150 30 10 re f";
    let bytes = build(
        content,
        &["<< /Type /Annot /Subtype /Redact /Rect [10 30 140 80] >>"],
    );
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    assert!(
        !contains(&out, b"20 40 30 10 re"),
        "the deleted path's geometry is gone"
    );
    assert!(
        contains(&out, b"20 150 30 10 re"),
        "the path clear of the region crosses the output byte for byte"
    );
    no_mark_meets(&out, [10.0, 30.0, 140.0, 80.0]);
}

/// A painted path nowhere near the region is left exactly as the producer wrote it.
#[test]
fn a_painted_path_clear_of_the_region_is_byte_identical() {
    let content = "0 0 0 rg 20 150 30 10 re f\nBT /F1 12 Tf 20 50 Td (SECRET) Tj ET";
    let bytes = build(
        content,
        &["<< /Type /Annot /Subtype /Redact /Rect [10 40 130 66] >>"],
    );
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    assert!(!contains(&out, b"SECRET"), "the text under the region went");
    assert!(
        contains(&out, b"20 150 30 10 re f"),
        "the path's own bytes are untouched"
    );
    let Some(Origin::Redacted { paths, .. }) =
        report.outputs.first().map(|output| output.origin.clone())
    else {
        panic!("a redacted origin");
    };
    assert_eq!(paths, 0, "nothing was cut");
}

/// A stroked path meeting the region is cut as the **outline** it marks (§8.5.3.2), and the
/// proof is in pixels: outside the region the page is identical, inside it nothing is drawn.
///
/// The fixture's outline is *exact*, which is what lets the assertion be byte equality: a
/// straight segment offset by half the line width, closed by butt caps and turned by miter
/// joins, is computed in closed form. An outline holding an arc is fitted within a bound instead,
/// and `a_stroke_whose_outline_holds_an_arc_is_cut_at_the_region_edge` holds it to that.
#[test]
fn a_stroked_path_is_cut_as_the_outline_it_marks() {
    let content = "0 0 0 RG 2 w 0 J 0 j 20 50 m 120 50 l S";
    let bytes = build(
        content,
        &["<< /Type /Annot /Subtype /Redact /Rect [60 30 140 80] >>"],
    );
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    let Some(Origin::Redacted { paths, .. }) =
        report.outputs.first().map(|output| output.origin.clone())
    else {
        panic!("a redacted origin");
    };
    assert_eq!(paths, 1, "one stroked path was cut");
    assert!(
        !contains(&out, b"20 50 m 120 50 l S"),
        "the centre line that described the removed marks is gone from the file"
    );
    no_mark_meets(&out, [60.0, 30.0, 140.0, 80.0]);

    let before = pixels(&bytes);
    let after = pixels(&out);
    let scale = 150.0_f32 / 72.0;
    let (left, right) = (60.0 * scale, 140.0 * scale);
    let (top, bottom) = ((200.0 - 80.0) * scale, (200.0 - 30.0) * scale);
    let stride = before.width as usize * 4;
    let mut marked = false;
    for y in 0..before.height {
        for x in 0..before.width {
            let at = y as usize * stride + x as usize * 4;
            let (fx, fy) = (x as f32, y as f32);
            if fx > left + 1.0 && fx < right - 1.0 && fy > top + 1.0 && fy < bottom - 1.0 {
                marked |= before.data[at] != 0xFF;
                assert_eq!(
                    &after.data[at..at + 3],
                    &[0xFF, 0xFF, 0xFF],
                    "a pixel at ({x}, {y}) inside the region is still marked"
                );
            } else if fx < left - 1.0 || fx > right + 1.0 || fy < top - 1.0 || fy > bottom + 1.0 {
                assert_eq!(
                    &after.data[at..at + 4],
                    &before.data[at..at + 4],
                    "a pixel at ({x}, {y}) outside the region changed"
                );
            }
        }
    }
    assert!(
        marked,
        "the original stroke marks the region, so the test can fail"
    );
}

/// The distance from `point` to the segment `from`–`to`, all in default user space.
fn distance_to_segment(point: (f64, f64), from: (f64, f64), to: (f64, f64)) -> f64 {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let along = ((point.0 - from.0) * dx + (point.1 - from.1) * dy) / (dx * dx + dy * dy);
    let t = along.clamp(0.0, 1.0);
    (point.0 - (from.0 + t * dx)).hypot(point.1 - (from.1 + t * dy))
}

/// The eight-bit grey a pixel of [`pixels`]' raster owes, from the fraction of it `inside`
/// covers — black ink on white paper, sampled on a 32 × 32 grid, which is a quarter of an
/// eight-bit step at worst. `inside` is asked in default user space (trap 12a's flip).
fn exact_grey(x: u32, y: u32, inside: &dyn Fn(f64, f64) -> bool) -> f64 {
    let to_user = 72.0 / 150.0;
    let mut covered = 0_u32;
    for row in 0..32 {
        for column in 0..32 {
            let px = f64::from(x) + (f64::from(column) + 0.5) / 32.0;
            let py = f64::from(y) + (f64::from(row) + 0.5) / 32.0;
            if inside(px * to_user, 200.0 - py * to_user) {
                covered += 1;
            }
        }
    }
    255.0 - 255.0 * f64::from(covered) / 1024.0
}

/// Holds the redacted page to the clause's own geometry outside the region, and asserts that
/// every pixel inside it is unmarked and that the original did mark it.
///
/// `inside` is the stroke §8.5.3.2 describes, stated from §8.4.3's parameters directly — the
/// set of points within half the line width of the path, closed off as the cap style says — so
/// the reference is the clause and neither backend. Every pixel outside the region that the
/// redaction changed has to be within two steps of that reference, and no further from it than
/// the original page was: the redacted page may re-resolve an edge pixel towards the geometry,
/// and a mark that moved fails both.
fn held_to_the_geometry_outside(before: &[u8], after: &[u8], inside: &dyn Fn(f64, f64) -> bool) {
    let before = pixels(before);
    let after = pixels(after);
    let scale = 150.0_f32 / 72.0;
    let (left, right) = (60.0 * scale, 140.0 * scale);
    let (top, bottom) = ((200.0 - 80.0) * scale, (200.0 - 30.0) * scale);
    let stride = before.width as usize * 4;
    let mut marked = false;
    for y in 0..before.height {
        for x in 0..before.width {
            let at = y as usize * stride + x as usize * 4;
            let (fx, fy) = (x as f32, y as f32);
            if fx > left + 1.0 && fx < right - 1.0 && fy > top + 1.0 && fy < bottom - 1.0 {
                marked |= before.data[at] != 0xFF;
                assert_eq!(
                    &after.data[at..at + 3],
                    &[0xFF, 0xFF, 0xFF],
                    "a pixel at ({x}, {y}) inside the region is still marked"
                );
            } else if (fx < left - 1.0 || fx > right + 1.0 || fy < top - 1.0 || fy > bottom + 1.0)
                && after.data[at..at + 4] != before.data[at..at + 4]
            {
                let exact = exact_grey(x, y, inside);
                let drawn = f64::from(after.data[at]);
                let original = f64::from(before.data[at]);
                assert!(
                    (drawn - exact).abs() <= 2.0
                        && (drawn - exact).abs() <= (original - exact).abs() + 1.0,
                    "a pixel at ({x}, {y}) outside the region moved from {original} to {drawn}, \
                     where the stroke's own geometry covers it to {exact:.1}"
                );
            }
        }
    }
    assert!(
        marked,
        "the original marks the region, so the test can fail"
    );
}

/// What a stroke marks, as a predicate on a point of default user space.
type Marks<'a> = &'a dyn Fn(f64, f64) -> bool;

/// A stroke whose outline holds an arc is cut as that outline (§8.4.3.3, §8.4.3.4, §8.5.2.2):
/// a round cap, a round join and a stroked curve each lose their marks inside the region, and
/// the centre line that described the removed marks is gone from the file.
///
/// Outside the region the arc is written back as cubics within `redact::ARC_TOLERANCE` of it,
/// and the test holds those pixels to the stroke the clauses describe rather than to the
/// oracle's own expansion of it: §8.4.3.3's "semicircular arc with a diameter equal to the line
/// width" around the endpoint, and for the curve every point within half the width of §8.5.2.2's
/// polynomial, sampled finely enough that the chord departs from it by a thousandth of a pixel.
/// Where the two pages differ, it is the redacted one that is the nearer to that geometry.
#[test]
fn a_stroke_whose_outline_holds_an_arc_is_cut_at_the_region_edge() {
    // The curve's centre line, 400 chords of §8.5.2.2's cubic.
    let bezier = |t: f64| {
        let points = [(20.0, 40.0), (30.0, 75.0), (50.0, 75.0), (100.0, 45.0)];
        let u = 1.0 - t;
        let weights = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
        points
            .iter()
            .zip(weights)
            .fold((0.0, 0.0), |sum, (point, weight)| {
                (sum.0 + weight * point.0, sum.1 + weight * point.1)
            })
    };
    let chords: Vec<(f64, f64)> = (0..=400)
        .map(|step| bezier(f64::from(step) / 400.0))
        .collect();
    let round_cap =
        |x: f64, y: f64| distance_to_segment((x, y), (20.0, 50.0), (120.0, 50.0)) <= 3.0;
    let round_join = |x: f64, y: f64| {
        let first = ((20.0, 20.0), (60.0, 55.0));
        let second = ((60.0, 55.0), (20.0, 90.0));
        // Butt caps: a point is marked where it lies within half the width of a segment and
        // between the two perpendiculars through its ends, or within the join's disc.
        let beside = |(from, to): ((f64, f64), (f64, f64))| {
            let (dx, dy) = (to.0 - from.0, to.1 - from.1);
            let along = ((x - from.0) * dx + (y - from.1) * dy) / (dx * dx + dy * dy);
            (0.0..=1.0).contains(&along) && distance_to_segment((x, y), from, to) <= 3.0
        };
        beside(first) || beside(second) || (x - 60.0).hypot(y - 55.0) <= 3.0
    };
    let curve = |x: f64, y: f64| {
        chords
            .windows(2)
            .any(|chord| distance_to_segment((x, y), chord[0], chord[1]) <= 3.0)
    };
    let cases: [(&str, &str, &str, Marks); 3] = [
        (
            "a round cap",
            "0 0 0 RG 6 w 1 J 0 j 20 50 m 120 50 l S",
            "20 50 m 120 50 l S",
            &round_cap,
        ),
        (
            "a round join",
            "0 0 0 RG 6 w 0 J 1 j 20 20 m 60 55 l 20 90 l S",
            "20 20 m 60 55 l 20 90 l S",
            &round_join,
        ),
        (
            "a stroked curve",
            "0 0 0 RG 6 w 0 J 0 j 20 40 m 30 75 50 75 100 45 c S",
            "20 40 m 30 75 50 75 100 45 c S",
            &curve,
        ),
    ];
    for (what, content, centre_line, inside) in cases {
        let bytes = build(
            content,
            &["<< /Type /Annot /Subtype /Redact /Rect [60 30 140 80] >>"],
        );
        let (report, out) = redact(&bytes);
        assert!(report.refused.is_empty(), "{what}: {:?}", report.refused);
        let Some(Origin::Redacted { paths, .. }) =
            report.outputs.first().map(|output| output.origin.clone())
        else {
            panic!("{what}: a redacted origin");
        };
        assert_eq!(paths, 1, "{what}: one stroked path was cut");
        assert!(
            !contains(&out, centre_line.as_bytes()),
            "{what}: the centre line that described the removed marks is gone from the file"
        );
        no_mark_meets(&out, [60.0, 30.0, 140.0, 80.0]);
        held_to_the_geometry_outside(&bytes, &out, inside);
    }
}

/// A zero-width stroke is cut as the path it is drawn along (§8.4.3.2, ADR 1363): the stretch
/// inside the region is gone from the content stream, the rest is stroked again at the same zero
/// width, and the page is identical outside the region and blank inside it.
#[test]
fn a_zero_width_stroke_is_cut_as_a_path() {
    let content = "0 0 0 RG 0 w 0 J 20 50 m 120 50 l S";
    let region = [60.0, 30.0, 140.0, 80.0];
    let bytes = build(
        content,
        &["<< /Type /Annot /Subtype /Redact /Rect [60 30 140 80] >>"],
    );
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    assert!(
        contains(&out, b"20 50 m\n59.99 50 l\nS\n"),
        "the survivor is the path up to the widened region's edge, stroked again"
    );
    assert!(!contains(&out, b"120 50 l"), "the removed end is gone");
    no_mark_meets(&out, region);
    held_outside_and_blank_inside(&bytes, &out, region, &[]);
}

/// A dashed zero-width stroke is dashed before it is cut, and the dashes are written as subpaths
/// of their own under a solid pattern, so a surviving piece marks the stretches it marked before.
#[test]
fn a_dashed_zero_width_stroke_is_dashed_before_it_is_cut() {
    let content = "0 0 1 RG 0 w [6 4] 3 d 20 100 m 180 100 l S";
    let region = [93.0, 80.0, 117.0, 120.0];
    let bytes = build(
        content,
        &["<< /Type /Annot /Subtype /Redact /Rect [93 80 117 120] >>"],
    );
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    assert!(
        contains(&out, b"q\n[] 0 d\n"),
        "the dashes are stroked solid"
    );
    assert!(
        contains(&out, b"20 100 m\n23 100 l\n"),
        "the first dash is the phase's remainder of the pattern, as §8.4.3.6 marks it"
    );
    held_outside_and_blank_inside(&bytes, &out, region, &[]);
}

/// A zero-width §8.5.2.2 curve is split at the roots where it meets the region's edges and stays
/// a curve on either side, ending on the widened region's edge lines.
#[test]
fn a_zero_width_curve_is_cut_at_its_roots() {
    let content = "1 0 0 RG 0 w 20 40 m 60 160 140 160 180 40 c S";
    let region = [90.0, 100.0, 110.0, 180.0];
    let bytes = build(
        content,
        &["<< /Type /Annot /Subtype /Redact /Rect [90 100 110 180] >>"],
    );
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    let text = String::from_utf8_lossy(&out);
    let tail = &text[text.find("RG").expect("the content")..];
    assert_eq!(
        tail.matches(" m\n").count(),
        2,
        "two runs survive, one either side: {tail}"
    );
    assert!(
        !tail.contains(" l\n"),
        "each run is the source's curve, split at its roots: {tail}"
    );
    // The arch is symmetric about x = 100, so it crosses both widened edges at one height.
    assert!(
        tail.contains("89.99 128.88359 c\n110.01 128.88359 m\n"),
        "the runs end and begin on the edges x = 89.99 and 110.01: {tail}"
    );
    // Inside the region nothing is drawn. Outside it the survivors are the source curve exactly,
    // but a renderer flattens each piece to its own tolerance, so the hairline's anti-aliased
    // coverage there is not held to the original pixel for pixel; the geometry above is.
    let after = pixels(&out);
    let scale = after.width as f32 / PAGE_POINTS as f32;
    for y in 0..after.height {
        for x in 0..after.width {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            let (px, py) = (fx / scale, PAGE_POINTS as f32 - fy / scale);
            if px > region[0] + 1.0
                && px < region[2] - 1.0
                && py > region[1] + 1.0
                && py < region[3] - 1.0
            {
                let at = (y * after.width + x) as usize * 4;
                assert_eq!(
                    &after.data[at..at + 3],
                    &[0xFF, 0xFF, 0xFF],
                    "({x}, {y}) inside"
                );
            }
        }
    }
}

/// The surviving outline is painted in the **stroking** colour, replayed under Table 74's
/// non-stroking operator with the producer's own operand bytes.
#[test]
fn the_surviving_outline_is_filled_in_the_stroking_colour() {
    let content = "1 0 0 rg 0 0 1 RG 2 w 1 J 0 j 20 50 m 120 50 l S";
    let bytes = build(
        content,
        &["<< /Type /Annot /Subtype /Redact /Rect [60 30 140 80] >>"],
    );
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    assert!(
        contains(&out, b"0 0 1 rg"),
        "the stroking colour is replayed as the non-stroking one"
    );
    // And it is balanced, so the fill colour the producer set is what comes back afterwards.
    assert!(contains(&out, b"q\n0 0 1 rg"), "the replay is inside a q");

    // In pixels: what survives is blue, which is the stroke's colour and not the fill's.
    let after = pixels(&out);
    // 150 dpi over 72 units to the inch, and y measured down from the top of a 200-unit page
    // (trap 12a). A point in the surviving half of the bar, left of the region.
    let stride = after.width as usize * 4;
    let x = 40 * 150 / 72;
    let y = (200 - 50) * 150 / 72;
    let at = y * stride + x * 4;
    assert_eq!(
        &after.data[at..at + 3],
        &[0x00, 0x00, 0xFF],
        "the survivor is the stroke's blue"
    );
}

/// §8.4.3.6's dash pattern is applied **before** the outline is cut: a dashed stroke marks the
/// on-stretches alone, so the outline that is cut is the dashes' and each is its own contour.
#[test]
fn a_dashed_stroke_is_dashed_before_the_outline_is_cut() {
    let content = "0 0 0 RG 2 w 0 J 0 j [10 10] 0 d 20 50 m 120 50 l S";
    let bytes = build(
        content,
        &["<< /Type /Annot /Subtype /Redact /Rect [60 30 140 80] >>"],
    );
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    no_mark_meets(&out, [60.0, 30.0, 140.0, 80.0]);

    // Two dashes lie clear of the region — 20..30 and 40..50 — so the cut outline is two
    // contours, and a solid stroke would have been one.
    let document = Document::open_with_limits(out.clone(), Limits::DEFAULT).expect("it opens");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let extents = mark_extents(
        pdf_model::interpret(&document, &page)
            .display_list
            .commands(),
    );
    assert_eq!(extents.len(), 1, "one painted mark: {extents:?}");
    let content = String::from_utf8_lossy(&page.content(&document)).to_string();
    assert_eq!(
        content.matches(" m\n").count(),
        2,
        "two dashes survive as two contours: {content}"
    );
}

/// A path with a §8.5.2.2 Bézier segment is cut at the parameters where the curve meets the
/// region's edges, which is a root rather than a sample: the surviving piece is still a curve,
/// and it is the producer's own curve restricted to a sub-interval of itself.
#[test]
fn a_curved_path_is_cut_at_the_roots_where_it_meets_the_region() {
    let content = "0 0 0 rg 20 40 m 60 90 100 90 120 40 c h f";
    let bytes = build(
        content,
        &["<< /Type /Annot /Subtype /Redact /Rect [60 30 140 80] >>"],
    );
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    assert!(
        !contains(&out, b"60 90 100 90 120 40 c"),
        "the control points that described the removed marks are gone from the file"
    );
    no_mark_meets(&out, [60.0, 30.0, 140.0, 80.0]);

    let document = Document::open_with_limits(out.clone(), Limits::DEFAULT).expect("it opens");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let content = String::from_utf8_lossy(&page.content(&document)).to_string();
    assert!(
        content.contains(" c\n"),
        "what survives is still a curve, not a chord: {content}"
    );
}

/// The curved cut proved in pixels: inside the region nothing is drawn, and outside it no mark
/// has moved.
///
/// **What "no mark has moved" is asserted as, and why it is not byte equality.** The cut writes
/// back the producer's own curve restricted to a sub-interval of itself, which is the same curve
/// — but the rasteriser flattens a cubic adaptively, and its subdivision of a sub-curve is not
/// the same subdivision it gave that stretch of the whole curve. So a pixel *on the curve's own
/// edge* can resolve one eight-bit step differently. The assertion is therefore the property
/// that discriminates a moved mark from a re-subdivided one: a pixel the original painted fully,
/// or left untouched, is identical, and a pixel that differs had **partial coverage** in the
/// original and differs by at most one step. A mark that actually moved would turn a white pixel
/// grey or a black one lighter, and both of those fail here. The stroke's cut is byte-identical
/// outside the region, because its outline is made of straight lines and has nothing to flatten.
#[test]
fn no_mark_moves_outside_the_region_when_a_curve_is_cut() {
    let content = "0 0 0 rg 20 40 m 60 90 100 90 120 40 c h f";
    let bytes = build(
        content,
        &["<< /Type /Annot /Subtype /Redact /Rect [60 30 140 80] >>"],
    );
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);

    let before = pixels(&bytes);
    let after = pixels(&out);
    let scale = 150.0_f32 / 72.0;
    let (left, right) = (60.0 * scale, 140.0 * scale);
    let (top, bottom) = ((200.0 - 80.0) * scale, (200.0 - 30.0) * scale);
    let stride = before.width as usize * 4;
    let mut marked = false;
    let mut differing = 0usize;
    for y in 0..before.height {
        for x in 0..before.width {
            let at = y as usize * stride + x as usize * 4;
            let (fx, fy) = (x as f32, y as f32);
            if fx > left + 1.0 && fx < right - 1.0 && fy > top + 1.0 && fy < bottom - 1.0 {
                marked |= before.data[at] != 0xFF;
                assert_eq!(
                    &after.data[at..at + 3],
                    &[0xFF, 0xFF, 0xFF],
                    "a pixel at ({x}, {y}) inside the region is still marked"
                );
            } else if fx < left - 1.0 || fx > right + 1.0 || fy < top - 1.0 || fy > bottom + 1.0 {
                for channel in 0..4 {
                    let delta =
                        i32::from(after.data[at + channel]) - i32::from(before.data[at + channel]);
                    if delta == 0 {
                        continue;
                    }
                    differing += 1;
                    assert!(
                        delta.abs() <= 1,
                        "a pixel at ({x}, {y}) outside the region moved by {delta}"
                    );
                    let coverage = before.data[at];
                    assert!(
                        coverage > 0 && coverage < 0xFF,
                        "a pixel at ({x}, {y}) the original painted whole changed"
                    );
                }
            }
        }
    }
    assert!(
        differing > 0,
        "the two rasters are not identical, which is what the bound above is about"
    );
    assert!(
        marked,
        "the original curve marks the region, so the test can fail"
    );
}

/// A path that is also §8.5.4's clipping boundary keeps the boundary and loses the marks.
///
/// The clause separates the two acts in time, which is what lets a cut take one without the
/// other:
///
/// > Although the clipping path operator appears before the painting operator, it shall not
/// > alter the clipping path at the point where it appears. Rather, it shall modify the effect
/// > of the succeeding painting operator. After the path has been painted, the clipping path in
/// > the graphics state shall be set to the intersection of the current clipping path and the
/// > newly constructed path.
///
/// So the marks are painted under the clip already in force, and the boundary is set afterwards
/// from the path the producer constructed. The removal writes exactly that back — the cut marks,
/// then the producer's own bytes through the clipping operator, then `n`, which "shall cause no
/// marks to be placed on the page, but can be used with a clipping path operator to establish a
/// new clipping path". The fixture proves both halves at once: a black bar is clipped to itself
/// and then a blue fill covers the whole page, so the blue can only stay inside `20 40 100 20`
/// if the boundary survived, and the black can only leave the region if its marks were cut.
#[test]
fn a_clipping_path_keeps_its_boundary_while_its_marks_are_cut() {
    let content = "0 0 0 rg 20 40 100 20 re W f\n0 0 1 rg 0 0 200 200 re f";
    let bytes = build(
        content,
        &["<< /Type /Annot /Subtype /Redact /Rect [60 30 140 80] >>"],
    );
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    // In pixels, because the clip is not a mark and a bounding box cannot see it. The blue fill
    // covers the whole page and may only show through the boundary the black bar established, so
    // a point well outside that boundary is the page's own white either way; a point inside it
    // and outside the region is blue; and a point inside both is nothing at all, which is the
    // marks having been cut.
    let raster = pixels(&out);
    let at = |x: u32, y: u32| page_pixel(&raster, x, y);
    assert_eq!(
        at(160, 150),
        [255, 255, 255],
        "the clip still keeps the blue fill off the rest of the page"
    );
    assert_eq!(
        at(30, 50),
        [0, 0, 255],
        "and still lets it through where the producer's path put it"
    );
    assert_eq!(
        at(80, 50),
        [255, 255, 255],
        "inside the region both paths lost their marks"
    );
}

/// A clipping operator before the last construction still bounds the whole path.
///
/// §8.5.4 only *permits* the tidy order — the operator "may appear after the last path
/// construction operator and before the path-painting operator that terminates a path object" —
/// and what it bounds is "the newly constructed path", which is whole at the painting operator
/// and not before it. So the boundary's bytes are taken there, and a second rectangle built
/// after the `W` is part of the boundary exactly as the clause says. Without that, the second
/// rectangle would be missing from the re-stated boundary and the blue fill would not reach it.
#[test]
fn a_clipping_operator_before_the_last_construction_still_bounds_the_whole_path() {
    let content = "0 0 0 rg 20 40 100 20 re W 140 40 20 20 re f\n0 0 1 rg 0 0 200 200 re f";
    let bytes = build(
        content,
        &["<< /Type /Annot /Subtype /Redact /Rect [60 30 140 80] >>"],
    );
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);

    let raster = pixels(&out);
    let at = |x: u32, y: u32| page_pixel(&raster, x, y);
    assert_eq!(
        at(30, 50),
        [0, 0, 255],
        "the part of the boundary built before the clipping operator is in it"
    );
    assert_eq!(
        at(150, 50),
        [0, 0, 255],
        "and so is the part built after it"
    );
    assert_eq!(
        at(180, 150),
        [255, 255, 255],
        "the boundary is still a boundary"
    );
    assert_eq!(
        at(80, 50),
        [255, 255, 255],
        "and the marks inside the region are gone"
    );
}

/// 3406-N01: an outline that marks were painted through is a trace of them, so its part under the
/// region goes, and what is seen through the rest of it is what was seen (§8.5.4, §12.5.6.23).
///
/// The shapes are a star that winds twice round its middle under each of the two rules, a circle of
/// curves, a ring, and a triangle of which nothing is outside the region. Every point named below is
/// inside the region but those of the outlines' other parts, which stay.
#[test]
fn an_outline_that_clips_loses_its_part_under_the_region() {
    let star = "100.125 170 m 60.25 40 l 165 120 l 35 120 l 140.5 50.25 l h";
    let circle = "150 90.5 m 150 118 128 140.75 100 140.75 c 72 140.75 50 118 50 90.75 c \
                  50 63 72 40.25 100 40.25 c 128 40.25 150 63 150 90.5 c h";
    let ring = "30 30 140 120 re 60.5 50 m 60.5 130 l 130 130 l 130 50.5 l h";
    let within = "80.5 60 m 100 95.25 l 130 60 l h";
    let region = [70, 45, 170, 105];
    let annotation = "<< /Type /Annot /Subtype /Redact /Rect [70 45 170 105] >>";
    for (outline, rule, gone) in [
        (star, "W", "140.5"),
        (star, "W*", "140.5"),
        (circle, "W", "90.5"),
        (ring, "W*", "50.5"),
        (within, "W", "95.25"),
    ] {
        let content = |paint: &str| format!("0 0 1 rg {outline} {rule} {paint} 0 0 200 200 re f");
        for paint in ["n", "f"] {
            let bytes = build(&content(paint), &[annotation]);
            let before = pixels(&build(&content(paint), &[]));
            let (report, out) = redact(&bytes);
            let case = format!("{outline} {rule} {paint}");
            assert!(report.refused.is_empty(), "{case}: {:?}", report.refused);
            assert_eq!(report.warnings, [], "{case}");
            let after = pixels(&out);
            for x in 0..200 {
                for y in 0..200 {
                    let is_beside = |at: u32, edge: u32| at.abs_diff(edge) <= 1;
                    let [x0, y0, x1, y1] = region;
                    if [x0, x1].iter().any(|edge| is_beside(x, *edge))
                        || [y0, y1].iter().any(|edge| is_beside(y, *edge))
                    {
                        continue;
                    }
                    let is_inside = (x0..x1).contains(&x) && (y0..y1).contains(&y);
                    let expected = if is_inside {
                        [255, 255, 255]
                    } else {
                        page_pixel(&before, x, y)
                    };
                    let found = page_pixel(&after, x, y);
                    // The shared sides of the pieces show no line.
                    let mut both = found.iter().zip(expected);
                    let is_near = both.all(|(a, b)| a.abs_diff(b) <= CURVE_STEPS);
                    assert!(is_near, "{case} at {x} {y}: {found:?} and not {expected:?}");
                }
            }
            let written = byte_readings(&out).join("\n");
            assert!(!written.contains(gone), "{case}: {written}");
        }
    }
}

/// 3420-N01: where a mark stood is a trace of it, so the operators that place a mark the region takes go
/// with it, and those that later marks rest on leave every one of them where it was (§8.4.2, §9.4.2,
/// §12.5.6.23).
#[test]
fn the_places_of_what_was_taken_go() {
    let region = [70.0, 45.0, 170.0, 105.0];
    let annotation = "<< /Type /Annot /Subtype /Redact /Rect [70 45 170 105] >>";
    // Of each, what is written no more and what still is.
    let cases: [(&str, &str, &[&str], &[&str]); 9] = [
        (
            "a shape placed by its own transform",
            "q 1 0 0 1 81.25 52.5 cm 0 0 9 9 re f Q q 1 0 0 1 20 150 cm 0 0 9 9 re f Q",
            &["81.25", "52.5"],
            &["20 150"],
        ),
        (
            "a transform a mark outside rests on too",
            "q 1 0 0 1 81.25 52.5 cm 0 0 9 9 re f 0 90 9 9 re f Q",
            &[],
            &["81.25"],
        ),
        (
            "a clip of its own, in a q of its own",
            "q q 81.25 52.5 20 20 re W n 75 48 60 40 re f Q Q 20 150 9 9 re f",
            &["81.25", "52.5"],
            &["20 150"],
        ),
        (
            "words between words",
            "BT /F1 12 Tf 20 150 Td (KEEP) Tj 61.25 -92.5 Td (GO) Tj 10.5 -7.25 Td (GO) Tj \
             -61.75 -29.75 Td (STAY) Tj ET",
            &["61.25", "92.5", "10.5", "7.25", "61.75", "29.75"],
            &["10 -129.5 Td"],
        ),
        (
            "words placed by a matrix",
            "BT /F1 12 Tf 1 0 0 1 81.25 52.5 Tm (GO) Tj 1 0 0 1 20 20 Tm (STAY) Tj ET",
            &["81.25", "52.5"],
            &["20 20"],
        ),
        (
            "words after a matrix that placed what goes",
            "BT /F1 12 Tf 2 0 0 2 81.25 52.5 Tm (G) Tj -30.625 45.5 Td (STAY) Tj ET",
            &["81.25", "52.5", "30.625", "45.5"],
            &["2 0 0 2 20 143.5 Tm"],
        ),
        (
            "words with nothing after them",
            "BT /F1 12 Tf 20 150 Td (KEEP) Tj 61.25 -92.5 Td (GO) Tj 3.75 -5.5 TD ET \
             BT /F1 12 Tf 20 20 Td (STAY) Tj ET",
            &["61.25", "92.5", "3.75"],
            &["20 20"],
        ),
        (
            "a leading that a later line reads",
            "BT /F1 12 Tf 81.25 82.5 Td (GO) Tj 3.75 -15.5 TD ET \
             BT 20 150 Td (KEEP) Tj T* (STAY) Tj ET",
            &["81.25", "82.5", "3.75"],
            &["15.5 TL"],
        ),
        (
            "words on the line of what goes",
            "BT /F1 12 Tf 34 60 Td (KEEP  ) Tj (GOES) Tj 0 90 Td (STAY) Tj ET",
            &[],
            &["0 90 Td"],
        ),
    ];
    for (case, content, gone, kept) in cases {
        let content = format!("0 0 1 rg {content}");
        assert!(gone.iter().all(|trace| content.contains(trace)), "{case}");
        let bytes = build(&content, &[annotation]);
        let (report, out) = redact(&bytes);
        assert!(report.refused.is_empty(), "{case}: {:?}", report.refused);
        held_outside_within(&bytes, &out, region, 0);
        let written = byte_readings(&out).join("\n");
        for trace in gone {
            assert!(!written.contains(trace), "{case}, {trace}: {written}");
        }
        for trace in kept {
            assert!(written.contains(trace), "{case}, {trace}: {written}");
        }
    }
}

/// How far a pixel on a curved clip may move where the clip is cut, in steps of eight bits.
///
/// A piece of a curve lies on the curve (`redact::paths`), and a rasteriser draws each piece by lines
/// of its own, so the edge between two crossings moves by less than its flatness tolerance (§10.7.2).
const CURVE_STEPS: u8 = 2;

/// A document with no `/Redact` annotation is written unchanged, and its text re-extracts.
#[test]
fn a_document_without_redactions_is_written_and_unchanged() {
    let content = "BT /F1 12 Tf 20 100 Td (HELLO) Tj ET";
    let bytes = build(content, &[]);
    let (report, out) = redact(&bytes);
    assert_eq!(report.refused, [] as [pdf_transform::Declined; 0]);
    assert_eq!(report.departures, [] as [Departure; 0]);
    assert_eq!(page_text(&out).trim(), "HELLO");
    let Some(Origin::Redacted { glyphs, .. }) =
        report.outputs.first().map(|output| output.origin.clone())
    else {
        panic!("a redacted origin");
    };
    assert_eq!(glyphs, 0, "nothing was removed");
}

/// The census: a `/Redact` planted inside an object stream (§7.5.7) is invisible to a byte-grep
/// and must be seen by the parsed census — and applied.
#[test]
fn a_redaction_hidden_in_an_object_stream_is_found_and_applied() {
    let bytes = object_stream_fixture();
    assert!(
        !contains(&bytes, b"/Redact"),
        "the planted annotation is not visible to a byte-grep"
    );
    // The parsed reader sees it: it resolves the annotation and its region.
    let document = Document::open_with_limits(bytes.clone(), Limits::DEFAULT).expect("opens");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let annots = document.get_key(&page.dict, "Annots");
    let has_redact = annots.as_array().is_some_and(|items| {
        items.iter().any(|item| {
            document
                .resolve(item)
                .as_dict()
                .and_then(|dict| document.get_key(dict, "Subtype").as_name().cloned())
                .is_some_and(|name| name.as_bytes() == b"Redact")
        })
    });
    assert!(
        has_redact,
        "the census resolves the object-stream-hidden /Redact"
    );

    let (report, out) = redact(&bytes);
    assert!(
        report.refused.is_empty(),
        "it applies: {:?}",
        report.refused
    );
    assert!(
        !contains(&out, b"SECRET"),
        "and the hidden redaction removes the content"
    );
}

/// A §7.5.7 file whose `/Redact` annotation lives in an object stream, so the annotation is
/// compressed out of a byte-grep's sight.
///
/// Built by writing a plain fixture and running it through this suite's own `optimize` verb with
/// [`ObjectStreams::DEFAULT`], which is §7.5.8's cross-reference stream and §7.5.7's object
/// streams — a real object-stream file rather than one this test hand-rolls.
fn object_stream_fixture() -> Vec<u8> {
    let content = "BT /F1 12 Tf 20 50 Td (SECRET) Tj ET";
    let plain = build(
        content,
        &["<< /Type /Annot /Subtype /Redact /Rect [10 40 130 66] \
           /QuadPoints [10 66 130 66 10 40 130 40] >>"],
    );
    let sinks = MemorySinks::new();
    apply(
        &Plan::Optimize(OptimizePlan {
            source: 0,
            names: "objstm.pdf".parse().expect("a pattern"),
            prune: true,
            object_streams: ObjectStreams::DEFAULT,
            streams: Streams::DEFAULT,
            linearize: false,
            images: None,
        }),
        &[Source::new(plain)],
        &sinks,
        &Policy::default(),
        &Budget::default(),
    )
    .expect("the object-stream rewrite applies");
    sinks.into_outputs().remove(0).1
}

/// The Isartor `6.5.2` witness — a `-fail-` PDF/A-1b fixture carrying a `/Redact` inside an
/// object stream — opens, its region resolves, and `quorra-transform`'s verb runs on it.
#[test]
fn the_isartor_witness_opens_and_its_region_resolves() {
    let path = support::committed(
        "veraPDF-corpus/Isartor test files/PDFA-1b/6.5 Annotations/6.5.2 Annotation \
         types/isartor-6-5-2-t01-fail-h.pdf",
    );
    let Ok(bytes) = std::fs::read(&path) else {
        // The corpus submodule is not checked out in this tree; the census's other half stands.
        return;
    };
    let document =
        Document::open_with_limits(bytes.clone(), Limits::DEFAULT).expect("the witness opens");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let annots = document.get_key(&page.dict, "Annots");
    let region_resolves = annots.as_array().is_some_and(|items| {
        items.iter().any(|item| {
            let resolved = document.resolve(item);
            let Some(dict) = resolved.as_dict() else {
                return false;
            };
            document
                .get_key(dict, "Subtype")
                .as_name()
                .is_some_and(|name| name.as_bytes() == b"Redact")
                && !matches!(document.get_key(dict, "Rect"), Object::Null)
        })
    });
    assert!(region_resolves, "the witness's /Redact region resolves");

    // End to end through `apply`: it either applies or refuses by name, never panics or leaks.
    let (report, _out) = redact(&bytes);
    assert!(
        report.outputs.len() == 1,
        "the verb wrote a document for the witness"
    );
}

/// Assembles a §7.5.4 cross-referenced file from byte objects, numbered from one — the binary
/// counterpart of [`assemble`], for a fixture whose image stream is not valid UTF-8.
fn assemble_bytes(objects: &[Vec<u8>]) -> Vec<u8> {
    let mut out = Vec::from(&b"%PDF-1.7\n"[..]);
    let mut offsets = Vec::new();
    for (index, object) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj ", index + 1).as_bytes());
        out.extend_from_slice(object);
        out.extend_from_slice(b" endobj\n");
    }
    let at = out.len();
    let size = objects.len() + 1;
    out.extend_from_slice(format!("xref\n0 {size}\n0000000000 65535 f \n").as_bytes());
    for offset in &offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!("trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{at}\n%%EOF\n").as_bytes(),
    );
    out
}

/// An 8×8 `DeviceGray` image whose sample `(col, row)` is `col*8 + row + 1` — every sample
/// distinct and non-zero, so a cleared sample (zero) is unmistakable and a mixed-up row would be
/// caught.
fn distinct_samples() -> Vec<u8> {
    let mut samples = Vec::with_capacity(64);
    for row in 0..8u8 {
        for col in 0..8u8 {
            samples.push(col * 8 + row + 1);
        }
    }
    samples
}

/// The one image `XObject` as a byte object, `/Filter` and data given.
fn image_object(filter: &str, data: &[u8]) -> Vec<u8> {
    let mut object = format!(
        "<< /Type /XObject /Subtype /Image /Width 8 /Height 8 /ColorSpace /DeviceGray \
         /BitsPerComponent 8 /Filter /{filter} /Length {} >>\nstream\n",
        data.len()
    )
    .into_bytes();
    object.extend_from_slice(data);
    object.extend_from_slice(b"\nendstream");
    object
}

/// The output's one image `XObject` decoded back to its packed samples.
fn read_back_samples(bytes: &[u8]) -> Vec<u8> {
    read_back_samples_on(bytes, 0).0
}

/// The same, on the given page, also answering which object the page's `/Im1` names — the second
/// half of what a shared image's copy has to prove.
fn read_back_samples_on(bytes: &[u8], index: usize) -> (Vec<u8>, Option<pdf_syntax::ObjectId>) {
    let document = Document::open_with_limits(bytes.to_vec(), Limits::DEFAULT).expect("it opens");
    let page = pdf_model::Pages::new(&document)
        .get(index)
        .expect("the page");
    let xobjects = document.get_key(&page.resources, "XObject");
    let entry = xobjects
        .as_dict()
        .and_then(|dict| dict.get("Im1"))
        .cloned()
        .expect("/Im1 in the resources");
    let image = document.resolve(&entry);
    let stream = image.as_stream().expect("the image is a stream");
    // Re-interpret the page too: the destroyed image must not stop it drawing (it renders).
    let _ = pdf_model::interpret(&document, &page);
    let samples = document
        .image_stream(stream)
        .expect("the image decodes to samples")
        .data
        .to_vec();
    (samples, entry.as_reference())
}

/// The calibration trap 13 asks for on the image case (§12.5.6.23, "that portion of the image
/// data shall be destroyed"): an 8×8 image is placed over the page's [50,150]² square, and a
/// `/QuadPoints` region covers its left half. After application the left four columns are zero in
/// the decoded image and unrecoverable, the right four columns are byte-identical, and the file
/// re-opens and its image decodes.
#[test]
fn image_samples_inside_a_quadpoints_region_are_destroyed_and_outside_intact() {
    let samples = distinct_samples();
    let encoded = flate_encode(&samples, 6).expect("the fixture image deflates");
    let objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << /XObject << /Im1 6 \
          0 R >> >> /Contents 4 0 R /Annots [5 0 R] >>"
            .to_vec(),
        b"<< /Length 33 >>\nstream\nq 100 0 0 100 50 50 cm /Im1 Do Q\nendstream".to_vec(),
        b"<< /Type /Annot /Subtype /Redact /Rect [50 50 100 150] \
          /QuadPoints [50 150 100 150 100 50 50 50] >>"
            .to_vec(),
        image_object("FlateDecode", &encoded),
    ];
    let bytes = assemble_bytes(&objects);

    let (report, out) = redact(&bytes);
    assert!(
        report.refused.is_empty(),
        "the image is cleared, not refused: {:?}",
        report.refused
    );
    // Principle 1: the original stream bytes are gone from the file, not left as an orphan the
    // new one sits beside — the destruction is a destruction.
    assert!(
        !contains(&out, &encoded),
        "the original image stream is not left in the file"
    );

    let out_samples = read_back_samples(&out);
    assert_eq!(out_samples.len(), 64, "the grid survives");
    for row in 0..8usize {
        for col in 0..8usize {
            let got = out_samples[row * 8 + col];
            if col < 4 {
                assert_eq!(
                    got, 0,
                    "col {col} row {row} is in the region: its sample is destroyed"
                );
            } else {
                let want = u8::try_from(col * 8 + row + 1).expect("small");
                assert_eq!(
                    got, want,
                    "col {col} row {row} is outside the region: its sample is byte-identical"
                );
            }
        }
    }

    let Some(Origin::Redacted { images, glyphs, .. }) =
        report.outputs.first().map(|output| output.origin.clone())
    else {
        panic!("the report states a redacted origin");
    };
    assert_eq!(images, 1, "one image had samples destroyed");
    assert_eq!(glyphs, 0, "no text was in this fixture");
}

/// An 8×8 one-component JPEG 2000 codestream, every sample [`JPX_SAMPLE`].
///
/// A bare codestream — SOC, SIZ, COD, QCD, SOT, SOD, EOC — with no JP2 boxes. Its `SIZ` states
/// one component of eight unsigned bits and its `COD` the reversible 5/3 wavelet, so it is
/// lossless and the value comes back exactly. The same bytes `pdf-model`'s image-mask tests
/// carry, generated rather than written because a JPEG 2000 codestream cannot be written by hand
/// legibly:
///
/// ```sh
/// python3 -c "import numpy as np; np.full(64, 200, np.uint8).tofile('gray.raw')"
/// opj_compress -i gray.raw -o gray.j2k -F 8,8,1,8,u -n 1 -r 1
/// ```
const JPX_ONE_COMPONENT: &[u8] = &[
    0xff, 0x4f, 0xff, 0x51, 0x00, 0x29, 0x00, 0x00, 0x00, 0x00, 0x00, 0x08, 0x00, 0x00, 0x00, 0x08,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x08, 0x00, 0x00, 0x00, 0x08,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x07, 0x01, 0x01, 0xff, 0x52, 0x00,
    0x0c, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x04, 0x04, 0x00, 0x01, 0xff, 0x5c, 0x00, 0x04, 0x40,
    0x40, 0xff, 0x90, 0x00, 0x0a, 0x00, 0x00, 0x00, 0x00, 0x00, 0x23, 0x00, 0x01, 0xff, 0x93, 0xcf,
    0xb4, 0x48, 0x14, 0x00, 0x5c, 0xa3, 0x65, 0x5d, 0xb0, 0x00, 0x03, 0x09, 0x08, 0xd5, 0x0a, 0x18,
    0x48, 0x4b, 0xff, 0x7f, 0xff, 0xd9,
];

/// The one sample value [`JPX_ONE_COMPONENT`] carries, in every pixel.
const JPX_SAMPLE: u8 = 200;

/// The page, the region and the image object the three `JPXDecode` fixtures share.
fn jpx_page(dictionary_extra: &str, data: &[u8]) -> Vec<u8> {
    let mut image = format!(
        "<< /Type /XObject /Subtype /Image /Width 8 /Height 8 /ColorSpace /DeviceGray \
         /Filter /JPXDecode {dictionary_extra} /Length {} >>\nstream\n",
        data.len()
    )
    .into_bytes();
    image.extend_from_slice(data);
    image.extend_from_slice(b"\nendstream");
    assemble_bytes(&[
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << /XObject << /Im1 6 \
          0 R >> >> /Contents 4 0 R /Annots [5 0 R] >>"
            .to_vec(),
        b"<< /Length 33 >>\nstream\nq 100 0 0 100 50 50 cm /Im1 Do Q\nendstream".to_vec(),
        b"<< /Type /Annot /Subtype /Redact /Rect [50 50 100 150] \
          /QuadPoints [50 150 100 150 100 50 50 50] >>"
            .to_vec(),
        image,
    ])
}

/// A `JPXDecode` image on its own grid is decoded, cleared and re-encoded as `FlateDecode`, its
/// own samples in its own colour space (ADR 1333).
///
/// §12.5.6.23 asks one thing of an image — "[i]f a portion of an image is contained in a
/// redaction region, that portion of the image data shall be destroyed; clipping or image masks
/// shall not be used to hide that data" — and states nothing about the encoding the rest of it
/// survives in. Decoding the codestream, zeroing the region's samples and writing the whole grid
/// back under `FlateDecode` is therefore the destruction the clause asks for: the removed samples
/// are in the output in no form at all, and the ones outside the region are the values a reader
/// decoded before, carried losslessly. The assertions are both halves of that — the left four
/// columns zero, the right four still [`JPX_SAMPLE`], and the original codestream gone from the
/// file so there is no orphan to recover it from.
#[test]
fn a_jpx_image_in_the_region_is_decoded_cleared_and_reencoded_as_flate() {
    // In-process decode: the same routine the confined worker runs, with no worker binary needed.
    pdf_sandbox::set_isolation(pdf_sandbox::Isolation::InProcess);
    let bytes = jpx_page("", JPX_ONE_COMPONENT);

    let (report, out) = redact(&bytes);
    assert!(
        report.refused.is_empty(),
        "an eight-bit codestream on its own grid is cleared, not refused: {:?}",
        report.refused
    );
    assert!(
        !contains(&out, JPX_ONE_COMPONENT),
        "the original codestream is not left in the file"
    );

    let (width, height, rgba, _) = read_back_codec_image(&out);
    assert_eq!((width, height), (8, 8), "the grid survives the re-encode");
    assert_eq!(
        image_entries(&out),
        ("FlateDecode".to_owned(), "DeviceGray".to_owned(), 8),
        "the samples are written as themselves: the stated space, eight bits, no codec"
    );
    let samples = read_back_samples(&out);
    for row in 0..8usize {
        for col in 0..8usize {
            let red = rgba[(row * 8 + col) * 4];
            let own = samples[row * 8 + col];
            if col < 4 {
                assert_eq!((red, own), (0, 0), "destroyed at row {row}, column {col}");
            } else {
                assert_eq!(
                    (red, own),
                    (JPX_SAMPLE, JPX_SAMPLE),
                    "intact at row {row}, column {col}"
                );
            }
        }
    }
}

/// The filter, the colour space's name and the depth the output's `/Im1` states.
fn image_entries(bytes: &[u8]) -> (String, String, i64) {
    let document = Document::open_with_limits(bytes.to_vec(), Limits::DEFAULT).expect("it opens");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let entry = document
        .get_key(&page.resources, "XObject")
        .as_dict()
        .and_then(|dict| dict.get("Im1"))
        .cloned()
        .expect("/Im1 in the resources");
    let image = document.resolve(&entry);
    let stream = image.as_stream().expect("the image is a stream");
    let name = |key: &str| {
        let value = document.get_key(&stream.dict, key);
        match &value {
            Object::Name(name) => String::from_utf8_lossy(name.as_bytes()).into_owned(),
            Object::Array(items) => items
                .first()
                .and_then(Object::as_name)
                .map_or_default(|name| String::from_utf8_lossy(name.as_bytes()).into_owned()),
            _ => String::new(),
        }
    };
    let bits = document
        .get_key(&stream.dict, "BitsPerComponent")
        .as_integer()
        .unwrap_or(0);
    (name("Filter"), name("ColorSpace"), bits)
}

/// The numbers of the output's `/Im1` entry `key`, or `None` where it is not an array of them.
fn image_numbers(bytes: &[u8], key: &str) -> Option<Vec<f64>> {
    let document = Document::open_with_limits(bytes.to_vec(), Limits::DEFAULT).expect("it opens");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let entry = document
        .get_key(&page.resources, "XObject")
        .as_dict()
        .and_then(|dict| dict.get("Im1"))
        .cloned()
        .expect("/Im1 in the resources");
    let image = document.resolve(&entry);
    let stream = image.as_stream().expect("the image is a stream");
    let value = document.get_key(&stream.dict, key);
    value.as_array().map(|items| {
        items
            .iter()
            .filter_map(|item| document.resolve(item).as_number())
            .collect()
    })
}

/// An 8×8 one-component JPEG 2000 codestream of **sixteen** unsigned bits, sample `(r, c)` equal
/// to [`sixteen_bit_sample`] — every one distinct, and each differing from its neighbours below
/// the eighth bit, so a re-encode that narrowed them to a byte could not keep them apart. Lossless
/// 5/3; the raw samples are big-endian, which is what `opj_compress` reads:
///
/// ```sh
/// python3 -c "import struct; open('g16.raw','wb').write(b''.join(struct.pack('>H', \
///   0x8000 + 2000*r + 13*c) for r in range(8) for c in range(8)))"
/// opj_compress -i g16.raw -o g16.j2k -F 8,8,1,16,u -n 1 -r 1
/// ```
const JPX_SIXTEEN_BIT_RAMP: &[u8] = &[
    0xff, 0x4f, 0xff, 0x51, 0x00, 0x29, 0x00, 0x00, 0x00, 0x00, 0x00, 0x08, 0x00, 0x00, 0x00, 0x08,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x08, 0x00, 0x00, 0x00, 0x08,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x0f, 0x01, 0x01, 0xff, 0x52, 0x00,
    0x0c, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x04, 0x04, 0x00, 0x01, 0xff, 0x5c, 0x00, 0x04, 0x40,
    0x80, 0xff, 0x64, 0x00, 0x25, 0x00, 0x01, 0x43, 0x72, 0x65, 0x61, 0x74, 0x65, 0x64, 0x20, 0x62,
    0x79, 0x20, 0x4f, 0x70, 0x65, 0x6e, 0x4a, 0x50, 0x45, 0x47, 0x20, 0x76, 0x65, 0x72, 0x73, 0x69,
    0x6f, 0x6e, 0x20, 0x32, 0x2e, 0x35, 0x2e, 0x34, 0xff, 0x90, 0x00, 0x0a, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x76, 0x00, 0x01, 0xff, 0x93, 0xc7, 0xfe, 0x0c, 0xc8, 0x3a, 0x62, 0x4b, 0x03, 0xf3, 0x01,
    0xbc, 0xc5, 0x89, 0xc7, 0x35, 0xbe, 0x4c, 0xdc, 0xb0, 0x20, 0x1d, 0x06, 0xfc, 0xd2, 0xd2, 0x37,
    0x92, 0xfb, 0xb0, 0xb3, 0xdc, 0x50, 0xfe, 0x4d, 0x93, 0x1c, 0x38, 0xb5, 0x76, 0xf7, 0xee, 0x71,
    0x5f, 0x0b, 0x8c, 0xa0, 0xee, 0x27, 0x71, 0xbe, 0x3b, 0xbf, 0xa8, 0x92, 0x75, 0x92, 0xd5, 0x1c,
    0x92, 0x2b, 0x54, 0x8d, 0x53, 0x4a, 0xd1, 0x97, 0xfc, 0xe2, 0xba, 0xed, 0x0b, 0x29, 0xaa, 0x67,
    0x50, 0x4a, 0x05, 0x60, 0x1b, 0x86, 0xf5, 0x63, 0x6d, 0x7b, 0x8b, 0x5c, 0x27, 0x5b, 0xeb, 0x69,
    0x75, 0x6d, 0x23, 0x59, 0x7f, 0x37, 0xcd, 0xf3, 0x7c, 0xdf, 0x37, 0xcd, 0xff, 0x7f, 0xff, 0xd9,
];

/// The sample [`JPX_SIXTEEN_BIT_RAMP`] carries at row `row`, column `col`.
fn sixteen_bit_sample(row: usize, col: usize) -> u16 {
    u16::try_from(0x8000 + 2000 * row + 13 * col).expect("under 65536")
}

/// The same recipe at **twelve** bits, sample `(r, c)` equal to [`twelve_bit_sample`]:
///
/// ```sh
/// python3 -c "import struct; open('g12.raw','wb').write(b''.join(struct.pack('>H', \
///   1000 + 37*r + 400*c) for r in range(8) for c in range(8)))"
/// opj_compress -i g12.raw -o g12.j2k -F 8,8,1,12,u -n 1 -r 1
/// ```
const JPX_TWELVE_BIT_RAMP: &[u8] = &[
    0xff, 0x4f, 0xff, 0x51, 0x00, 0x29, 0x00, 0x00, 0x00, 0x00, 0x00, 0x08, 0x00, 0x00, 0x00, 0x08,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x08, 0x00, 0x00, 0x00, 0x08,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x0b, 0x01, 0x01, 0xff, 0x52, 0x00,
    0x0c, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x04, 0x04, 0x00, 0x01, 0xff, 0x5c, 0x00, 0x04, 0x40,
    0x60, 0xff, 0x64, 0x00, 0x25, 0x00, 0x01, 0x43, 0x72, 0x65, 0x61, 0x74, 0x65, 0x64, 0x20, 0x62,
    0x79, 0x20, 0x4f, 0x70, 0x65, 0x6e, 0x4a, 0x50, 0x45, 0x47, 0x20, 0x76, 0x65, 0x72, 0x73, 0x69,
    0x6f, 0x6e, 0x20, 0x32, 0x2e, 0x35, 0x2e, 0x34, 0xff, 0x90, 0x00, 0x0a, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x6a, 0x00, 0x01, 0xff, 0x93, 0xcf, 0xe5, 0x64, 0x12, 0x0a, 0xbe, 0x4f, 0xb1, 0x27, 0x4b,
    0x45, 0xe1, 0xe7, 0x6f, 0x80, 0xd8, 0xe1, 0xc4, 0x37, 0x47, 0xd1, 0xbe, 0xc2, 0xb3, 0x4f, 0x72,
    0xcd, 0x90, 0xff, 0x75, 0xc8, 0x05, 0xba, 0xd7, 0xa7, 0x5a, 0x1f, 0x4b, 0x34, 0xd5, 0x5e, 0x50,
    0x17, 0xef, 0x6c, 0xcb, 0xa1, 0x0e, 0x32, 0xb4, 0x7a, 0x59, 0x0b, 0x6c, 0x2c, 0x7e, 0xed, 0x06,
    0xb4, 0xf7, 0x29, 0x3c, 0x62, 0x54, 0x41, 0x7d, 0x56, 0xa6, 0x76, 0x6f, 0x34, 0x4a, 0x7d, 0xe9,
    0x18, 0x08, 0x20, 0x4a, 0x77, 0x80, 0x46, 0x94, 0xcd, 0x53, 0x95, 0x50, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x03, 0xff, 0xd9,
];

/// The sample [`JPX_TWELVE_BIT_RAMP`] carries at row `row`, column `col`.
fn twelve_bit_sample(row: usize, col: usize) -> u16 {
    u16::try_from(1000 + 37 * row + 400 * col).expect("under 4096")
}

/// The output's `/Im1` samples as sixteen-bit big-endian integers.
fn read_back_wide_samples(bytes: &[u8]) -> Vec<u16> {
    read_back_samples(bytes)
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u16::from_be_bytes([pair[0], pair[1]]))
        .collect()
}

/// A sixteen-bit `JPXDecode` image is cleared at its own precision (ADR 1333).
///
/// Table 87 leaves the depth to the processor — "[t]he bit depth is determined by the PDF processor
/// in the process of decoding the JPEG 2000 image" — and the decoder determines the codestream's,
/// so the samples outside the region are written back as the sixteen-bit integers they are: the
/// annotation identified the left half, and an eight-bit re-encode would have coarsened the right
/// half as well. The assertions are the written integers themselves, against the fixture's recipe.
#[test]
fn a_sixteen_bit_jpx_image_is_cleared_at_its_own_precision() {
    pdf_sandbox::set_isolation(pdf_sandbox::Isolation::InProcess);
    let bytes = jpx_page("", JPX_SIXTEEN_BIT_RAMP);

    let (report, out) = redact(&bytes);
    assert!(
        report.refused.is_empty(),
        "a sixteen-bit codestream is cleared, not refused: {:?}",
        report.refused
    );
    assert!(
        !contains(&out, JPX_SIXTEEN_BIT_RAMP),
        "the codestream is gone"
    );
    assert_eq!(
        image_entries(&out),
        ("FlateDecode".to_owned(), "DeviceGray".to_owned(), 16)
    );
    assert_eq!(
        image_numbers(&out, "Decode"),
        Some(vec![0.0, 1.0]),
        "sixteen bits read and written at sixteen: the pair is the space's default"
    );
    let samples = read_back_wide_samples(&out);
    for row in 0..8usize {
        for col in 0..8usize {
            let want = if col < 4 {
                0
            } else {
                sixteen_bit_sample(row, col)
            };
            assert_eq!(samples[row * 8 + col], want, "row {row}, column {col}");
        }
    }
}

/// A twelve-bit `JPXDecode` image keeps its integers at sixteen bits, with its `/Decode` restated.
///
/// A `FlateDecode` stream takes 1, 2, 4, 8 or 16 bits a component, so twelve-bit integers are
/// written in sixteen-bit fields unchanged, and §8.9.5.2's map — `D min + x × (D max − D min) ÷
/// (2^n − 1)` — is kept by moving the pair's far end to `4095 ÷ 4095 × 65535 ÷ 4095`: every
/// integer then means what it meant at twelve bits. The page drawn from the output is compared
/// against the page drawn from the source outside the region, which is the claim.
#[test]
fn a_twelve_bit_jpx_image_keeps_its_integers_under_a_widened_decode() {
    pdf_sandbox::set_isolation(pdf_sandbox::Isolation::InProcess);
    let bytes = jpx_page("", JPX_TWELVE_BIT_RAMP);
    let original = decode_fixture_rgba(&bytes);

    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "cleared: {:?}", report.refused);
    assert_eq!(
        image_entries(&out),
        ("FlateDecode".to_owned(), "DeviceGray".to_owned(), 16)
    );
    let decode = image_numbers(&out, "Decode").expect("a /Decode is stated");
    assert_eq!(decode.len(), 2);
    assert!(
        decode[0] == 0.0 && (decode[1] - 65535.0 / 4095.0).abs() < 1e-4,
        "the far end carries twelve bits' map into sixteen: {decode:?}"
    );
    let samples = read_back_wide_samples(&out);
    let (_, _, rgba, _) = read_back_codec_image(&out);
    for row in 0..8usize {
        for col in 0..8usize {
            let at = row * 8 + col;
            if col < 4 {
                assert_eq!(samples[at], 0, "destroyed at row {row}, column {col}");
            } else {
                assert_eq!(
                    samples[at],
                    twelve_bit_sample(row, col),
                    "row {row}, column {col}"
                );
                assert_eq!(
                    &rgba[at * 4..at * 4 + 4],
                    &original[at * 4..at * 4 + 4],
                    "drawn as before at row {row}, column {col}"
                );
            }
        }
    }
}

/// A `JPXDecode` image whose dictionary states no colour space is written in the codestream's.
///
/// §7.4.9: where `/ColorSpace` is absent the codestream's own colour specification decides, and a
/// bare codestream that states none falls back on its channel count — one channel, `DeviceGray`. A
/// `FlateDecode` image has no codestream to ask, so the space the samples were read in is stated.
#[test]
fn a_jpx_image_stating_no_colour_space_is_written_in_the_codestreams_own() {
    pdf_sandbox::set_isolation(pdf_sandbox::Isolation::InProcess);
    let mut image = format!(
        "<< /Type /XObject /Subtype /Image /Width 8 /Height 8 /Filter /JPXDecode /Length {} \
         >>\nstream\n",
        JPX_SIXTEEN_BIT_RAMP.len()
    )
    .into_bytes();
    image.extend_from_slice(JPX_SIXTEEN_BIT_RAMP);
    image.extend_from_slice(b"\nendstream");
    let bytes = masked_page(image, b"null".to_vec());

    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "cleared: {:?}", report.refused);
    assert_eq!(
        image_entries(&out),
        ("FlateDecode".to_owned(), "DeviceGray".to_owned(), 16)
    );
    assert_eq!(read_back_wide_samples(&out)[7], sixteen_bit_sample(0, 7));
}

/// A `JPXDecode` image larger than the budget is refused by name rather than reduced (ADR 1333).
///
/// §7.4.9 NOTE 3 lets a viewer "select and decode only the data making up a lower-resolution
/// version" of a codestream too large for it, and this tree's viewer does. A redaction cannot:
/// it writes the grid back, and a reduced one would resample every sample outside the region. So
/// the decode is asked for at full resolution within a stated number of samples, and a codestream
/// over it is refused naming the budget and the flag that raises it — `--image-samples`, the
/// operator's, since the memory and time a larger decode costs are the machine's. The fixture's
/// grid is 64 samples: a budget of 63 refuses it and a budget of 64 clears it, which puts the line
/// exactly at the grid.
#[test]
fn a_jpx_image_over_the_operators_budget_is_refused_rather_than_reduced() {
    pdf_sandbox::set_isolation(pdf_sandbox::Isolation::InProcess);
    let bytes = jpx_page("", JPX_SIXTEEN_BIT_RAMP);

    let (report, out) = redact_within(&bytes, Some(63));
    let refused = report
        .refused
        .iter()
        .find(|declined| declined.page == Some(1))
        .expect("the page is refused");
    assert!(
        refused.detail.contains("§7.4.9")
            && refused.detail.contains("beyond the 63")
            && refused.detail.contains("--image-samples"),
        "the refusal names the clause, the budget and the flag: {}",
        refused.detail
    );
    assert!(
        contains(&out, JPX_SIXTEEN_BIT_RAMP),
        "the refused page keeps its image"
    );

    let (report, out) = redact_within(&bytes, Some(64));
    assert!(
        report.refused.is_empty(),
        "within the budget: {:?}",
        report.refused
    );
    assert_eq!(read_back_wide_samples(&out)[0], 0, "and cleared");
}

/// A `JPXDecode` image the decoder refuses for its data, inside the operator's budget, is refused
/// in the decoder's words and not in the budget's (ADR 7070): no larger budget would decode it, so
/// naming `--image-samples` would send the operator after the wrong cause.
///
/// The fixture is [`JPX_SIXTEEN_BIT_RAMP`] with its `COD` marker segment's wavelet transformation
/// byte set to 7, which ISO/IEC 15444-1 A.6.1 Table A-20 does not define (0 is the 9-7
/// irreversible filter, 1 the 5-3 reversible one), so the decoder refuses the `COD` marker. Its
/// grid of 64 samples is far within the budget the test states.
#[test]
fn a_jpx_image_the_decoder_refuses_within_the_budget_is_refused_in_the_decoders_words() {
    pdf_sandbox::set_isolation(pdf_sandbox::Isolation::InProcess);
    let mut data = JPX_SIXTEEN_BIT_RAMP.to_vec();
    let cod = data
        .windows(2)
        .position(|window| window == [0xFF, 0x52])
        .expect("the fixture's COD marker");
    // A.6.1: marker, `Lcod`, `Scod`, four bytes of `SGcod`, then `SPcod`'s decomposition levels,
    // code-block width and height and style, and the transformation last.
    data[cod + 13] = 7;
    let (report, out) = redact_within(&jpx_page("", &data), Some(1 << 20));
    let refused = report
        .refused
        .iter()
        .find(|declined| declined.page == Some(1))
        .expect("the page is refused");
    assert!(
        refused.detail.contains("the decoder said")
            && refused.detail.contains("COD marker")
            && !refused.detail.contains("--image-samples"),
        "the decoder's own cause, and no budget: {}",
        refused.detail
    );
    assert!(contains(&out, &data), "the refused page keeps its image");
}

/// A `JPXDecode` image whose samples are in a colour space no removal can write them back under
/// is refused in that sentence alone, and not in the budget's, which supposes a resolution limit
/// (ADRs 1333, 2293). The fixture states a `/ColorSpace` no clause defines, which reaches the same
/// refusal of `jpx_samples` that PIMA 7667's e-sRGB and e-sYCC do.
#[test]
fn a_jpx_image_in_a_space_no_removal_writes_back_is_refused_for_its_space_alone() {
    pdf_sandbox::set_isolation(pdf_sandbox::Isolation::InProcess);
    let bytes = jpx_page("", JPX_SIXTEEN_BIT_RAMP);
    let stated = b"/ColorSpace /DeviceGray";
    let at = bytes
        .windows(stated.len())
        .position(|window| window == stated)
        .expect("the fixture states its space");
    let mut bytes = bytes;
    // The same length, so the cross-reference table's offsets still hold.
    bytes[at..at + stated.len()].copy_from_slice(b"/ColorSpace /NoSuchSpac");

    let (report, out) = redact(&bytes);
    let refused = report
        .refused
        .iter()
        .find(|declined| declined.page == Some(1))
        .expect("the page is refused");
    assert!(
        refused
            .detail
            .contains("cannot write its samples back under")
            && refused.detail.contains("NoSuchSpac")
            && !refused.detail.contains("resolution"),
        "the refusal names the space and supposes no resolution limit: {}",
        refused.detail
    );
    assert!(
        contains(&out, JPX_SIXTEEN_BIT_RAMP),
        "the refused page keeps its image"
    );
}

/// A colour key on a `JPXDecode` image is carried, because its samples are (ADR 1333).
///
/// §8.9.6.4's integers are "colour values before decoding with the Decode array", and the samples
/// the output carries are the same integers in the same domain — so the ranges still pick out the
/// samples they were written against. The key names one twelve-bit sample on the right half,
/// which is masked before and after; a key the re-encode had carried into another domain would
/// mask something else or nothing.
#[test]
fn a_colour_key_on_a_jpx_image_is_carried_with_its_samples() {
    pdf_sandbox::set_isolation(pdf_sandbox::Isolation::InProcess);
    let keyed = twelve_bit_sample(2, 6);
    let bytes = jpx_page(&format!("/Mask [{keyed} {keyed}]"), JPX_TWELVE_BIT_RAMP);
    let original = decode_fixture_rgba(&bytes);
    let masked = (2 * 8 + 6) * 4 + 3;
    assert_eq!(original[masked], 0, "the fixture masks the sample it names");

    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "cleared: {:?}", report.refused);
    assert_eq!(
        image_numbers(&out, "Mask"),
        Some(vec![f64::from(keyed), f64::from(keyed)]),
        "the ranges are carried as the file wrote them"
    );
    let (_, _, rgba, _) = read_back_codec_image(&out);
    for row in 0..8usize {
        for col in 4..8usize {
            let at = (row * 8 + col) * 4 + 3;
            assert_eq!(
                rgba[at], original[at],
                "the key's answer at row {row}, column {col}"
            );
        }
    }
}

/// An 8×8 JP2 file with one grey component of 200 and an opacity channel (a `cdef` box names it)
/// whose sample at row `r`, column `c` is `40 + 25c + r` — every value distinct, so a cleared
/// sample is unmistakable. Lossless 5/3, so the values come back exactly:
///
/// ```sh
/// python3 - <<'EOF'
/// from PIL import Image
/// im = Image.new('LA', (8, 8))
/// for y in range(8):
///     for x in range(8):
///         im.putpixel((x, y), (200, 40 + x * 25 + y))
/// im.save('ga.png')
/// EOF
/// opj_compress -i ga.png -o ga.jp2 -n 1
/// ```
const JPX_GREY_WITH_OPACITY: &[u8] = &[
    0x00, 0x00, 0x00, 0x0c, 0x6a, 0x50, 0x20, 0x20, 0x0d, 0x0a, 0x87, 0x0a, 0x00, 0x00, 0x00, 0x14,
    0x66, 0x74, 0x79, 0x70, 0x6a, 0x70, 0x32, 0x20, 0x00, 0x00, 0x00, 0x00, 0x6a, 0x70, 0x32, 0x20,
    0x00, 0x00, 0x00, 0x43, 0x6a, 0x70, 0x32, 0x68, 0x00, 0x00, 0x00, 0x16, 0x69, 0x68, 0x64, 0x72,
    0x00, 0x00, 0x00, 0x08, 0x00, 0x00, 0x00, 0x08, 0x00, 0x02, 0x07, 0x07, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x0f, 0x63, 0x6f, 0x6c, 0x72, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x11, 0x00, 0x00, 0x00,
    0x16, 0x63, 0x64, 0x65, 0x66, 0x00, 0x02, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x01, 0x00,
    0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0xcc, 0x6a, 0x70, 0x32, 0x63, 0xff, 0x4f, 0xff, 0x51, 0x00,
    0x2c, 0x00, 0x00, 0x00, 0x00, 0x00, 0x08, 0x00, 0x00, 0x00, 0x08, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x08, 0x00, 0x00, 0x00, 0x08, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x02, 0x07, 0x01, 0x01, 0x07, 0x01, 0x01, 0xff, 0x52, 0x00, 0x0c, 0x00,
    0x00, 0x00, 0x01, 0x00, 0x00, 0x04, 0x04, 0x00, 0x01, 0xff, 0x5c, 0x00, 0x04, 0x40, 0x40, 0xff,
    0x64, 0x00, 0x25, 0x00, 0x01, 0x43, 0x72, 0x65, 0x61, 0x74, 0x65, 0x64, 0x20, 0x62, 0x79, 0x20,
    0x4f, 0x70, 0x65, 0x6e, 0x4a, 0x50, 0x45, 0x47, 0x20, 0x76, 0x65, 0x72, 0x73, 0x69, 0x6f, 0x6e,
    0x20, 0x32, 0x2e, 0x35, 0x2e, 0x34, 0xff, 0x90, 0x00, 0x0a, 0x00, 0x00, 0x00, 0x00, 0x00, 0x57,
    0x00, 0x01, 0xff, 0x93, 0xcf, 0xb4, 0x48, 0x14, 0x00, 0x5c, 0xa3, 0x65, 0x5d, 0xb0, 0x00, 0x03,
    0x09, 0x08, 0xd5, 0x0a, 0x18, 0x48, 0x4b, 0xff, 0x7f, 0xcf, 0xb4, 0xc4, 0x11, 0x64, 0xe3, 0x72,
    0x5c, 0x73, 0x0a, 0x36, 0x7d, 0xf5, 0x15, 0xaf, 0x90, 0x0f, 0x1e, 0x69, 0x46, 0x5a, 0x68, 0xf8,
    0x25, 0x20, 0x3b, 0xec, 0x40, 0x15, 0x6f, 0x13, 0xbd, 0x37, 0xfd, 0x3c, 0x3d, 0xbc, 0x6e, 0x4e,
    0xf3, 0xc1, 0x1c, 0x0e, 0xed, 0xb5, 0xda, 0xaa, 0xaa, 0xaa, 0xaa, 0xaa, 0xa7, 0xff, 0xd9,
];

/// The opacity sample [`JPX_GREY_WITH_OPACITY`] carries at `row`, `col`.
fn jpx_opacity(row: usize, col: usize) -> u8 {
    u8::try_from(40 + col * 25 + row).expect("under 256")
}

/// A `JPXDecode` image whose codestream carries its opacity has both cleared, the opacity written
/// as the soft-mask image Table 87 names.
///
/// Table 87's `/SMaskInData` 1: "[t]he image's data stream includes encoded soft -mask values. A
/// PDF processor shall create a soft-mask image from the information to be used as a source of
/// mask shape or mask opacity in the transparency imaging model." The opaque `FlateDecode`
/// re-encode has no channel for it, so the removal writes that soft-mask image as an image
/// dictionary's `/SMask` beside the re-encode — and because the opacity channel is image data,
/// §12.5.6.23's "that portion of the image data shall be destroyed" reaches it as well: the left
/// four columns are zero in both, the right four columns keep the grey and the opacity the
/// codestream carried. ADR 1277.
#[test]
fn a_jpx_image_whose_samples_carry_opacity_is_cleared_with_its_opacity_channel() {
    pdf_sandbox::set_isolation(pdf_sandbox::Isolation::InProcess);
    let bytes = jpx_page("/SMaskInData 1", JPX_GREY_WITH_OPACITY);

    let (report, out) = redact(&bytes);
    assert!(
        report.refused.is_empty(),
        "the opacity channel travels as a soft mask, so nothing is refused: {:?}",
        report.refused
    );
    assert!(
        !contains(&out, JPX_GREY_WITH_OPACITY),
        "the original codestream is not left in the file"
    );
    let (width, height, rgba, _) = read_back_codec_image(&out);
    assert_eq!((width, height), (8, 8), "the grid survives the re-encode");
    assert_eq!(
        image_entries(&out),
        ("FlateDecode".to_owned(), "DeviceGray".to_owned(), 8),
        "the picture's own grey samples under FlateDecode"
    );
    let mask = read_back_mask(&out, "SMask").expect("the picture names a soft mask");
    assert_eq!(
        mask.len(),
        64,
        "one opacity sample a pixel, on the picture's grid"
    );
    for row in 0..8usize {
        for col in 0..8usize {
            let at = (row * 8 + col) * 4;
            if col < 4 {
                assert_eq!(rgba[at], 0, "grey destroyed at row {row}, column {col}");
                assert_eq!(mask[row * 8 + col], 0, "opacity destroyed at {row}, {col}");
            } else {
                assert_eq!(
                    rgba[at], JPX_SAMPLE,
                    "grey intact at row {row}, column {col}"
                );
                assert_eq!(
                    mask[row * 8 + col],
                    jpx_opacity(row, col),
                    "opacity intact at row {row}, column {col}"
                );
                assert_eq!(
                    rgba[at + 3],
                    jpx_opacity(row, col),
                    "a reader sees it as alpha"
                );
            }
        }
    }
}

/// A `/SMaskInData` code Table 87 does not define refuses the page by name.
///
/// The table defines 0, 1 and 2 and nothing else, so what a third code says the samples carry is
/// not something this removal can read off the standard; it is refused rather than guessed.
#[test]
fn an_undefined_smaskindata_code_refuses_the_page() {
    pdf_sandbox::set_isolation(pdf_sandbox::Isolation::InProcess);
    let bytes = jpx_page("/SMaskInData 3", JPX_ONE_COMPONENT);

    let (report, _out) = redact(&bytes);
    let refused = report
        .refused
        .iter()
        .find(|declined| declined.page == Some(1))
        .expect("the page is refused");
    assert!(
        refused.detail.contains("/SMaskInData 3"),
        "the refusal names the code: {}",
        refused.detail
    );
}

/// Data that is not JPEG 2000 at all refuses the page rather than being re-encoded blind.
///
/// The precision gate reads the codestream's own statement, so data that states nothing is data
/// this removal cannot show its re-encode preserves. Trap 5: refused by name rather than cleared
/// on a guess.
#[test]
fn a_jpx_image_that_states_no_precision_refuses_the_page() {
    let bytes = jpx_page("", b"\x00\x00\x00\x0cjP  ");

    let (report, _out) = redact(&bytes);
    let refused = report
        .refused
        .iter()
        .find(|declined| declined.page == Some(1))
        .expect("the page is refused");
    assert!(
        refused.detail.contains("§7.4.9"),
        "the refusal names the clause the precision comes from: {}",
        refused.detail
    );
}

/// An image carrying §8.9.5.4 `/Alternates` loses the entry, and the variants with it.
///
/// §12.5.6.23 asks for every trace to go — "remove all traces of the specified content" — and
/// §8.9.5.4 makes an alternate "an array of alternate image dictionaries specifying variant
/// representations of the base image", reached from that entry and from nowhere else. So the
/// redacted page's copy of the image states no `/Alternates`, the variant is reached from
/// nothing, and the closure the writer copies never sees it: its bytes are not in the output at
/// all. The fixture gives the alternate samples of its own, so the assertion is about that
/// object rather than about the base's.
#[test]
fn an_image_carrying_alternates_loses_the_entry_and_its_variants() {
    let samples = distinct_samples();
    let encoded = flate_encode(&samples, 6).expect("the fixture image deflates");
    // A variant of the same picture, distinguishable byte for byte from the base.
    let variant: Vec<u8> = samples.iter().map(|sample| 255 - sample).collect();
    let variant = flate_encode(&variant, 6).expect("the fixture variant deflates");
    let mut base = image_object("FlateDecode", &encoded);
    // The `/Alternates` entry, spliced into the image dictionary before its `>>`.
    let at = base
        .windows(4)
        .position(|window| window == b">>\ns")
        .expect("the dictionary ends before the stream");
    base.splice(
        at..at,
        b"/Alternates [ << /Image 7 0 R >> ] ".iter().copied(),
    );
    let objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << /XObject << /Im1 6 \
          0 R >> >> /Contents 4 0 R /Annots [5 0 R] >>"
            .to_vec(),
        b"<< /Length 33 >>\nstream\nq 100 0 0 100 50 50 cm /Im1 Do Q\nendstream".to_vec(),
        b"<< /Type /Annot /Subtype /Redact /Rect [50 50 100 150] \
          /QuadPoints [50 150 100 150 100 50 50 50] >>"
            .to_vec(),
        base,
        image_object("FlateDecode", &variant),
    ];
    let bytes = assemble_bytes(&objects);

    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    assert!(
        !contains(&out, &variant),
        "the variant's samples are not in the output"
    );
    assert!(
        !contains(&out, b"/Alternates"),
        "and neither is the entry that reached them"
    );
    // The base is still the base, destroyed in the region: the left four columns are zero.
    let cleared = read_back_samples(&out);
    for row in 0..8usize {
        for col in 0..4usize {
            assert_eq!(
                cleared[row * 8 + col],
                0,
                "the region's samples are destroyed at row {row}, column {col}"
            );
        }
    }
}

/// The one image `XObject` as a byte object with a stated grid, colour space, bit depth, filter
/// and (optional) decode parameters — for the codec fixtures whose grid is not the 8×8 default.
fn codec_image_object(
    width: u32,
    height: u32,
    colour_space: &str,
    bits: u32,
    filter: &str,
    parms: &str,
    data: &[u8],
) -> Vec<u8> {
    let mut object = format!(
        "<< /Type /XObject /Subtype /Image /Width {width} /Height {height} /ColorSpace \
         /{colour_space} /BitsPerComponent {bits} /Filter /{filter}{parms} /Length {} >>\n\
         stream\n",
        data.len()
    )
    .into_bytes();
    object.extend_from_slice(data);
    object.extend_from_slice(b"\nendstream");
    object
}

/// The output's one image `XObject`, decoded to straight-alpha `RGBA8` the interpreter's own way,
/// with whether it is a `FlateDecode` `DeviceRGB` image (the codec re-encode's shape).
fn read_back_codec_image(bytes: &[u8]) -> (u32, u32, Vec<u8>, bool) {
    let document = Document::open_with_limits(bytes.to_vec(), Limits::DEFAULT).expect("it opens");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let entry = document
        .get_key(&page.resources, "XObject")
        .as_dict()
        .and_then(|dict| dict.get("Im1"))
        .cloned()
        .expect("/Im1 in the resources");
    let image = document.resolve(&entry);
    let stream = image.as_stream().expect("the image is a stream");
    let is_flate_rgb = {
        let filter = document.get_key(&stream.dict, "Filter");
        let space = document.get_key(&stream.dict, "ColorSpace");
        let flate = matches!(filter, Object::Name(name) if name.as_bytes() == b"FlateDecode");
        let rgb = matches!(space, Object::Name(name) if name.as_bytes() == b"DeviceRGB");
        flate && rgb
    };
    // The redacted page must still draw (its interpretation must not fault on the new image).
    let _ = pdf_model::interpret(&document, &page);
    let flattened = pdf_model::image::decode(
        &document,
        stream,
        &page.resources,
        Color::BLACK,
        &Conversion::device(),
    )
    .expect("the output image decodes");
    (
        flattened.image.width,
        flattened.image.height,
        flattened.image.rgba_samples().into_owned(),
        is_flate_rgb,
    )
}

/// The calibration trap 13 asks for on the codec case: a `DCTDecode` image (§7.4.8) over the
/// page's [50,150]² square, a `/QuadPoints` region on its left half. After application the region
/// pixels are the zero constant in the re-read image, the rest byte-identical to the original
/// decode, and the output is a `FlateDecode` `DeviceRGB` image — no codec, so the cleared region
/// cannot round-trip back through the lossy filter that would leak it.
#[test]
fn a_dct_image_in_the_region_is_decoded_cleared_and_reencoded_as_flate() {
    let objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << /XObject << /Im1 6 \
          0 R >> >> /Contents 4 0 R /Annots [5 0 R] >>"
            .to_vec(),
        b"<< /Length 33 >>\nstream\nq 100 0 0 100 50 50 cm /Im1 Do Q\nendstream".to_vec(),
        b"<< /Type /Annot /Subtype /Redact /Rect [50 50 100 150] \
          /QuadPoints [50 150 100 150 100 50 50 50] >>"
            .to_vec(),
        codec_image_object(16, 16, "DeviceRGB", 8, "DCTDecode", "", DCT_JPEG_16X16),
    ];
    let bytes = assemble_bytes(&objects);

    // The original image decoded the interpreter's way: what "the rest is intact" is measured
    // against. A JPEG decodes deterministically, so the output's untouched pixels are these.
    let original = decode_fixture_rgba(&bytes);

    let (report, out) = redact(&bytes);
    assert!(
        report.refused.is_empty(),
        "the codec image is cleared, not refused: {:?}",
        report.refused
    );
    // Principle 1: the original codec bytes are gone from the file — no orphan to recover.
    assert!(
        !contains(&out, DCT_JPEG_16X16),
        "the original DCT stream is not left in the file"
    );

    let (width, height, rgba, is_flate_rgb) = read_back_codec_image(&out);
    assert_eq!((width, height), (16, 16), "the grid survives the re-encode");
    assert!(
        is_flate_rgb,
        "the output image is a FlateDecode DeviceRGB stream, not a codec"
    );
    for row in 0..16usize {
        for col in 0..16usize {
            let at = (row * 16 + col) * 4;
            if col < 8 {
                assert_eq!(
                    &rgba[at..at + 3],
                    &[0, 0, 0],
                    "col {col} row {row} is in the region: its sample is the zero constant"
                );
            } else {
                assert_eq!(
                    &rgba[at..at + 3],
                    &original[at..at + 3],
                    "col {col} row {row} is outside the region: byte-identical to the decode"
                );
            }
        }
    }
    // The two halves of the original differ, so a preserved right half is not a cleared one.
    assert_ne!(
        &original[8 * 4..8 * 4 + 3],
        &original[0..3],
        "the fixture's halves differ, so 'intact' is a real assertion"
    );

    let Some(Origin::Redacted { images, .. }) =
        report.outputs.first().map(|output| output.origin.clone())
    else {
        panic!("the report states a redacted origin");
    };
    assert_eq!(images, 1, "one image had samples destroyed");
}

/// The same calibration for a `CCITTFaxDecode` image (§7.4.6). The filter runs through the codec
/// (in-process here, the confined worker in the program — principle 3), and the one-bit samples
/// Table 87 says it delivers are cleared and written under `FlateDecode` in the dictionary's own
/// `DeviceGray` at one bit (ADR 1371).
#[test]
fn a_ccitt_image_in_the_region_is_decoded_cleared_and_reencoded_as_flate() {
    // In-process decode: the same routine the confined worker runs, with no worker binary needed.
    pdf_sandbox::set_isolation(pdf_sandbox::Isolation::InProcess);
    let objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << /XObject << /Im1 6 \
          0 R >> >> /Contents 4 0 R /Annots [5 0 R] >>"
            .to_vec(),
        b"<< /Length 33 >>\nstream\nq 100 0 0 100 50 50 cm /Im1 Do Q\nendstream".to_vec(),
        b"<< /Type /Annot /Subtype /Redact /Rect [50 50 100 150] \
          /QuadPoints [50 150 100 150 100 50 50 50] >>"
            .to_vec(),
        codec_image_object(
            16,
            16,
            "DeviceGray",
            1,
            "CCITTFaxDecode",
            " /DecodeParms << /K -1 /Columns 16 /Rows 16 >>",
            CCITT_G4_16X16,
        ),
    ];
    let bytes = assemble_bytes(&objects);
    let original = decode_fixture_rgba(&bytes);

    let (report, out) = redact(&bytes);
    assert!(
        report.refused.is_empty(),
        "the CCITT image is cleared, not refused: {:?}",
        report.refused
    );
    assert!(
        !contains(&out, CCITT_G4_16X16),
        "the original CCITT stream is not left in the file"
    );

    let (width, height, rgba, is_flate_gray_1bit) = read_back_bilevel_image(&out);
    assert_eq!((width, height), (16, 16), "the grid survives the re-encode");
    assert!(
        is_flate_gray_1bit,
        "the output image is the filter's own one-bit DeviceGray samples under FlateDecode"
    );
    for row in 0..16usize {
        for col in 0..16usize {
            let at = (row * 16 + col) * 4;
            if col < 8 {
                assert_eq!(
                    &rgba[at..at + 3],
                    &[0, 0, 0],
                    "col {col} row {row} is in the region: the zero constant"
                );
            } else {
                assert_eq!(
                    &rgba[at..at + 3],
                    &original[at..at + 3],
                    "col {col} row {row} is outside the region: byte-identical to the decode"
                );
            }
        }
    }
    // Left half and right half of the fixture differ (black vs white), so the intact assertion
    // is real rather than vacuous.
    assert_ne!(
        &original[8 * 4..8 * 4 + 3],
        &original[0..3],
        "the fixture's halves differ, so 'intact' is a real assertion"
    );
}

/// The output's one image `XObject`, decoded to straight-alpha `RGBA8`, with whether it is a
/// bilevel filter's own shape: a `FlateDecode` 1-bit `DeviceGray` image (ADRs 1143, 1371).
fn read_back_bilevel_image(bytes: &[u8]) -> (u32, u32, Vec<u8>, bool) {
    let document = Document::open_with_limits(bytes.to_vec(), Limits::DEFAULT).expect("it opens");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let entry = document
        .get_key(&page.resources, "XObject")
        .as_dict()
        .and_then(|dict| dict.get("Im1"))
        .cloned()
        .expect("/Im1 in the resources");
    let image = document.resolve(&entry);
    let stream = image.as_stream().expect("the image is a stream");
    let is_flate_gray_1bit = {
        let filter = document.get_key(&stream.dict, "Filter");
        let space = document.get_key(&stream.dict, "ColorSpace");
        let bits = document.get_key(&stream.dict, "BitsPerComponent");
        let flate = matches!(filter, Object::Name(name) if name.as_bytes() == b"FlateDecode");
        let gray = matches!(space, Object::Name(name) if name.as_bytes() == b"DeviceGray");
        flate && gray && matches!(bits, Object::Integer(1))
    };
    // The redacted page must still draw: its interpretation must not fault on the new image.
    let _ = pdf_model::interpret(&document, &page);
    let flattened = pdf_model::image::decode(
        &document,
        stream,
        &page.resources,
        Color::BLACK,
        &Conversion::device(),
    )
    .expect("the output image decodes");
    (
        flattened.image.width,
        flattened.image.height,
        flattened.image.rgba_samples().into_owned(),
        is_flate_gray_1bit,
    )
}

/// The calibration trap 13 asks for on the bilevel-codec case: the ISO 32000-2 §7.4.7 worked
/// example (a 52×66 `JBIG2Decode` image, a letter C drawn twice) over the page's [50,150]² square,
/// a `/QuadPoints` region on its left half. The image is decoded through the codec (in-process
/// here, the confined worker in the program — principle 3), its region cleared, and the output
/// written as a `FlateDecode` **1-bit `DeviceGray`** raster (ADR 1143): a lossless, non-codec
/// filter at the bilevel image's own depth, so the cleared region is exactly the one-bit zero
/// constant and cannot round-trip back through the codec. The bytes are the specification's own,
/// never another implementation's output (principle 5).
#[test]
fn a_jbig2_image_in_the_region_is_decoded_cleared_and_reencoded_as_flate() {
    // In-process decode: the same routine the confined worker runs, with no worker binary needed.
    pdf_sandbox::set_isolation(pdf_sandbox::Isolation::InProcess);
    let mut image = format!(
        "<< /Type /XObject /Subtype /Image /Width 52 /Height 66 /ColorSpace /DeviceGray \
         /BitsPerComponent 1 /Filter /JBIG2Decode /DecodeParms << /JBIG2Globals 7 0 R >> \
         /Length {} >>\nstream\n",
        JBIG2_IMAGE.len()
    )
    .into_bytes();
    image.extend_from_slice(JBIG2_IMAGE);
    image.extend_from_slice(b"\nendstream");
    let mut globals = format!("<< /Length {} >>\nstream\n", JBIG2_GLOBALS.len()).into_bytes();
    globals.extend_from_slice(JBIG2_GLOBALS);
    globals.extend_from_slice(b"\nendstream");
    let objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << /XObject << /Im1 6 \
          0 R >> >> /Contents 4 0 R /Annots [5 0 R] >>"
            .to_vec(),
        b"<< /Length 33 >>\nstream\nq 100 0 0 100 50 50 cm /Im1 Do Q\nendstream".to_vec(),
        b"<< /Type /Annot /Subtype /Redact /Rect [50 50 100 150] \
          /QuadPoints [50 150 100 150 100 50 50 50] >>"
            .to_vec(),
        image,
        globals,
    ];
    let bytes = assemble_bytes(&objects);
    let original = decode_fixture_rgba(&bytes);

    let (report, out) = redact(&bytes);
    assert!(
        report.refused.is_empty(),
        "the JBIG2 image is cleared, not refused: {:?}",
        report.refused
    );
    // Principle 1: the original JBIG2 segments are gone from the file — no orphan to recover.
    assert!(
        !contains(&out, JBIG2_IMAGE),
        "the original JBIG2 image stream is not left in the file"
    );
    assert!(
        !contains(&out, JBIG2_GLOBALS),
        "the orphaned JBIG2 globals stream is not left in the file"
    );

    let (width, height, rgba, is_flate_gray_1bit) = read_back_bilevel_image(&out);
    assert_eq!((width, height), (52, 66), "the grid survives the re-encode");
    assert!(
        is_flate_gray_1bit,
        "the output image is a FlateDecode 1-bit DeviceGray stream, not a codec"
    );
    // The region is the left half of the placement: sample centres whose column maps into [50,100]
    // in user space, which is columns 0..26 of the 52-wide image (all rows).
    let (mut cleared_had_white, mut intact_had_white) = (false, false);
    for row in 0..66usize {
        for col in 0..52usize {
            let at = (row * 52 + col) * 4;
            if col < 26 {
                assert_eq!(
                    &rgba[at..at + 3],
                    &[0, 0, 0],
                    "col {col} row {row} is in the region: the one-bit zero constant (black)"
                );
                cleared_had_white |= original[at] >= 0x80;
            } else {
                assert_eq!(
                    &rgba[at..at + 3],
                    &original[at..at + 3],
                    "col {col} row {row} is outside the region: byte-identical to the decode"
                );
                intact_had_white |= original[at] >= 0x80;
            }
        }
    }
    // The cleared region held white (background) pixels the redaction turned black, so clearing
    // changed real content; the intact region held white pixels too, so 'byte-identical' is not a
    // vacuous statement about an all-black image (a bilevel page is mostly white).
    assert!(
        cleared_had_white,
        "the cleared region held white pixels the redaction destroyed"
    );
    assert!(
        intact_had_white,
        "the intact region held white pixels, so 'intact' is a real assertion"
    );

    let Some(Origin::Redacted { images, .. }) =
        report.outputs.first().map(|output| output.origin.clone())
    else {
        panic!("the report states a redacted origin");
    };
    assert_eq!(images, 1, "one image had samples destroyed");
}

/// Decodes the fixture's one image `XObject` to straight-alpha `RGBA8` from the input bytes,
/// giving the pixels the redaction's untouched region must still equal.
fn decode_fixture_rgba(bytes: &[u8]) -> Vec<u8> {
    let document = Document::open_with_limits(bytes.to_vec(), Limits::DEFAULT).expect("it opens");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let entry = document
        .get_key(&page.resources, "XObject")
        .as_dict()
        .and_then(|dict| dict.get("Im1"))
        .cloned()
        .expect("/Im1 in the resources");
    let image = document.resolve(&entry);
    let stream = image.as_stream().expect("the image is a stream");
    pdf_model::image::decode(
        &document,
        stream,
        &page.resources,
        Color::BLACK,
        &Conversion::device(),
    )
    .expect("the fixture image decodes")
    .image
    .rgba_samples()
    .into_owned()
}

/// 2324-D16: the original a page's copy was made from is still in the output for the page that
/// draws it, the region's content included, and the report names it on the redacted page.
fn assert_names_the_shared_original(report: &pdf_transform::Report, object: &str) {
    assert!(
        report.warnings.iter().any(|warning| warning.page == Some(1)
            && warning.detail.contains(object)
            && warning.detail.contains("written as the producer wrote it")),
        "{:?}",
        report.warnings
    );
}

/// A shared image is **copied** for the redacted page, not replaced: §12.5.6.23 asks for the
/// content the annotation identified to be removed, and the marks the *other* page's placement
/// draws are content it did not identify. So the redacted page gets its own image object with the
/// region's samples destroyed, and the original keeps the picture the unredacted page draws.
#[test]
fn a_shared_image_is_copied_for_the_redacted_page() {
    let samples = distinct_samples();
    let encoded = flate_encode(&samples, 6).expect("the fixture image deflates");
    let objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R 7 0 R] /Count 2 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << /XObject << /Im1 6 \
          0 R >> >> /Contents 4 0 R /Annots [5 0 R] >>"
            .to_vec(),
        b"<< /Length 33 >>\nstream\nq 100 0 0 100 50 50 cm /Im1 Do Q\nendstream".to_vec(),
        b"<< /Type /Annot /Subtype /Redact /Rect [50 50 100 150] \
          /QuadPoints [50 150 100 150 100 50 50 50] >>"
            .to_vec(),
        image_object("FlateDecode", &encoded),
        // A second page placing the very same image object 6.
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << /XObject << /Im1 6 \
          0 R >> >> /Contents 8 0 R >>"
            .to_vec(),
        b"<< /Length 33 >>\nstream\nq 100 0 0 100 50 50 cm /Im1 Do Q\nendstream".to_vec(),
    ];
    let bytes = assemble_bytes(&objects);

    let (report, out) = redact(&bytes);
    assert!(
        report.refused.is_empty(),
        "the shared image is copied, not refused: {:?}",
        report.refused
    );
    assert_names_the_shared_original(&report, "the image object 6");

    let (redacted, redacted_id) = read_back_samples_on(&out, 0);
    let (untouched, untouched_id) = read_back_samples_on(&out, 1);
    assert_ne!(
        redacted_id, untouched_id,
        "the two pages name two objects, so neither placement decides the other's picture"
    );
    assert_eq!(
        untouched,
        distinct_samples(),
        "the unredacted page's picture is exactly the producer's"
    );
    for row in 0..8 {
        for column in 0..8 {
            let at = row * 8 + column;
            if column < 4 {
                assert_eq!(redacted[at], 0, "sample {at} is inside the region");
            } else {
                assert_eq!(
                    redacted[at], untouched[at],
                    "sample {at} is outside the region"
                );
            }
        }
    }
}

/// A fixture whose pages each draw the one form `XObject`, which holds all of the text.
///
/// `pages` is how many pages name the form — one for a form the redacted page owns, two for a
/// form it shares. Page one carries the redaction; the form's own `/Resources` names the font, so
/// its names resolve in its own dictionary rather than the page's (§8.10.2 Table 93).
fn form_fixture(form_content: &str, pages: usize, annotation: &str) -> Vec<u8> {
    let mut objects: Vec<String> = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        String::new(), // the page tree, filled once the page numbers are known
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << /XObject << /Fm1 \
             5 0 R >> >> /Contents 4 0 R /Annots [6 0 R] >>"
            .to_string(),
        "<< /Length 12 >>\nstream\n/Fm1 Do\nendstream".to_owned(),
        format!(
            "<< /Type /XObject /Subtype /Form /BBox [0 0 200 200] /Resources << /Font << /F1 7 0 \
             R >> >> /Length {} >>\nstream\n{form_content}\nendstream",
            form_content.len() + 1
        ),
        annotation.to_owned(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
    ];
    let mut kids = String::from("3 0 R");
    if pages > 1 {
        let number = objects.len() + 1;
        let _ = write!(kids, " {number} 0 R");
        objects.push(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << /XObject << /Fm1 \
             5 0 R >> >> /Contents 4 0 R >>"
                .to_owned(),
        );
    }
    objects[1] = format!("<< /Type /Pages /Kids [{kids}] /Count {pages} >>");
    assemble(&objects)
}

/// The form object the given page's `/Fm1` names, and its decoded content.
fn form_of(bytes: &[u8], index: usize) -> (pdf_syntax::ObjectId, Vec<u8>) {
    let document = Document::open_with_limits(bytes.to_vec(), Limits::DEFAULT).expect("it opens");
    let page = pdf_model::Pages::new(&document)
        .get(index)
        .expect("the page");
    let xobjects = document.get_key(&page.resources, "XObject");
    let entry = xobjects
        .as_dict()
        .and_then(|dict| dict.get("Fm1"))
        .cloned()
        .expect("/Fm1 in the resources");
    let id = entry
        .as_reference()
        .expect("the form is an indirect object");
    let object = document.resolve(&entry);
    let stream = object.as_stream().expect("the form is a stream");
    let data = document
        .decoded_stream_data(stream)
        .expect("the form decodes");
    (id, data.to_vec())
}

/// A form `XObject` the redacted page owns is **entered**, and the marks it draws under the
/// region are removed from its own content stream — §8.10.1 makes a form "a self-contained
/// description of any sequence of graphics objects", so that is where those marks are described.
#[test]
fn a_form_the_page_owns_has_its_own_content_redacted() {
    let inner = "BT /F1 12 Tf 20 150 Td (KEEP) Tj ET\nBT /F1 12 Tf 20 50 Td (SECRET) Tj ET";
    let bytes = form_fixture(
        inner,
        1,
        "<< /Type /Annot /Subtype /Redact /Rect [10 40 130 66] \
         /QuadPoints [10 66 130 66 10 40 130 40] >>",
    );
    assert!(contains(&bytes, b"SECRET"), "the fixture holds the secret");

    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    assert!(
        !contains(&out, b"SECRET"),
        "the text the form drew under the region is gone from the file"
    );
    assert!(
        contains(&out, b"KEEP"),
        "the text the form drew outside it stayed"
    );
    assert_eq!(page_text(&out).trim(), "KEEP");
    no_mark_meets(&out, [10.0, 40.0, 130.0, 66.0]);
    let Some(Origin::Redacted { glyphs, .. }) =
        report.outputs.first().map(|output| output.origin.clone())
    else {
        panic!("a redacted origin");
    };
    assert_eq!(glyphs, 6, "the six codes of SECRET");
}

/// A form two pages draw is **copied** for the redacted page: the marks the other page's
/// placement draws are content the annotation did not identify, so the original keeps them.
#[test]
fn a_shared_form_is_copied_for_the_redacted_page() {
    let inner = "BT /F1 12 Tf 20 150 Td (KEEP) Tj ET\nBT /F1 12 Tf 20 50 Td (SECRET) Tj ET";
    let bytes = form_fixture(
        inner,
        2,
        "<< /Type /Annot /Subtype /Redact /Rect [10 40 130 66] \
         /QuadPoints [10 66 130 66 10 40 130 40] >>",
    );
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    assert_names_the_shared_original(&report, "the form object");

    let (redacted_id, redacted) = form_of(&out, 0);
    let (shared_id, shared) = form_of(&out, 1);
    assert_ne!(
        redacted_id, shared_id,
        "the redacted page names a form of its own"
    );
    assert!(
        !contains(&redacted, b"SECRET"),
        "the redacted page's form lost the marks under the region"
    );
    assert!(
        contains(&shared, b"SECRET"),
        "the other page's form is exactly the producer's"
    );
    assert_eq!(
        shared.strip_suffix(b"\n").unwrap_or(&shared),
        inner.as_bytes(),
        "byte for byte"
    );
    let document = Document::open_with_limits(out.clone(), Limits::DEFAULT).expect("it opens");
    let pages = pdf_model::Pages::new(&document);
    let second = pages.get(1).expect("page two");
    assert!(
        pdf_model::interpret(&document, &second)
            .text
            .contains("SECRET"),
        "and it still draws what it drew"
    );
}

/// A painted path inside a form is cut in the **form's** own space: §8.10.1's step b) puts the
/// form's `/Matrix` in front of the transform at the `Do`, so where the region falls in the
/// form's coordinates is decided by both.
#[test]
fn a_path_inside_a_form_is_cut_in_the_form_s_own_space() {
    // The form's matrix moves it 100 units right, so its bar at form x 0..100 lands on page x
    // 100..200; the region takes the page from x = 150, which is form x = 50.
    let inner = "0 0 0 rg 0 40 100 20 re f";
    let objects: Vec<String> = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << /XObject << /Fm1 5 0 \
         R >> >> /Contents 4 0 R /Annots [6 0 R] >>"
            .to_owned(),
        "<< /Length 12 >>\nstream\n/Fm1 Do\nendstream".to_owned(),
        format!(
            "<< /Type /XObject /Subtype /Form /BBox [0 0 200 200] /Matrix [1 0 0 1 100 0] \
             /Length {} >>\nstream\n{inner}\nendstream",
            inner.len() + 1
        ),
        "<< /Type /Annot /Subtype /Redact /Rect [150 30 200 80] >>".to_owned(),
    ];
    let bytes = assemble(&objects);
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    let Some(Origin::Redacted { paths, .. }) =
        report.outputs.first().map(|output| output.origin.clone())
    else {
        panic!("a redacted origin");
    };
    assert_eq!(paths, 1, "the form's path was cut");

    let (_id, content) = form_of(&out, 0);
    assert!(
        !contains(&content, b"0 40 100 20 re"),
        "the rectangle that described the removed marks is gone"
    );
    let text = String::from_utf8_lossy(&content);
    assert!(
        text.contains("49.99") || text.contains("50 "),
        "the cut is at the form's x = 50, not the page's: {text}"
    );
    no_mark_meets(&out, [150.0, 30.0, 200.0, 80.0]);
}

/// A form nested inside a **shared** form is copied too, and the outer copy names the inner one.
///
/// The inner form is referenced exactly once, so counting references alone would call it the
/// redacted page's and replace it — and the other page, which reaches it through the shared outer
/// form, would have lost content the annotation never identified. Reachability through a shared
/// form is what decides ownership, and every copy's slot is taken before any of them is built, so
/// the outer copy can name the inner one (ADR 1196).
#[test]
fn a_form_nested_in_a_shared_form_is_copied_with_it() {
    let inner = "BT /F1 12 Tf 20 150 Td (KEEP) Tj ET\nBT /F1 12 Tf 20 50 Td (SECRET) Tj ET";
    let objects: Vec<String> = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R 8 0 R] /Count 2 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << /XObject << /Fm1 5 0 \
         R >> >> /Contents 4 0 R /Annots [6 0 R] >>"
            .to_owned(),
        "<< /Length 12 >>\nstream\n/Fm1 Do\nendstream".to_owned(),
        // The outer form: shared by both pages, and drawing the inner one.
        "<< /Type /XObject /Subtype /Form /BBox [0 0 200 200] /Resources << /XObject << /Fm2 9 0 \
         R >> >> /Length 12 >>\nstream\n/Fm2 Do\nendstream"
            .to_owned(),
        "<< /Type /Annot /Subtype /Redact /Rect [10 40 130 66] \
         /QuadPoints [10 66 130 66 10 40 130 40] >>"
            .to_owned(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << /XObject << /Fm1 5 0 \
         R >> >> /Contents 4 0 R >>"
            .to_owned(),
        // The inner form: referenced once, from the outer form's resources.
        format!(
            "<< /Type /XObject /Subtype /Form /BBox [0 0 200 200] /Resources << /Font << /F1 7 0 \
             R >> >> /Length {} >>\nstream\n{inner}\nendstream",
            inner.len() + 1
        ),
    ];
    let bytes = assemble(&objects);
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);

    let document = Document::open_with_limits(out.clone(), Limits::DEFAULT).expect("it opens");
    let pages = pdf_model::Pages::new(&document);
    let first = pages.get(0).expect("page one");
    let second = pages.get(1).expect("page two");
    assert!(
        !pdf_model::interpret(&document, &first)
            .text
            .contains("SECRET"),
        "the redacted page draws nothing of the removed text"
    );
    assert!(
        pdf_model::interpret(&document, &second)
            .text
            .contains("SECRET"),
        "the other page, reaching the inner form through the shared outer one, is untouched"
    );
    assert_eq!(
        pdf_model::interpret(&document, &first).text.trim(),
        "KEEP",
        "and the redacted page still draws what the region did not cover"
    );
    let (outer_one, _) = form_of(&out, 0);
    let (outer_two, _) = form_of(&out, 1);
    assert_ne!(
        outer_one, outer_two,
        "the outer form was copied for the page"
    );
}

/// A page whose text lives inside a form the region does not reach is applied, not refused: the
/// interpreter runs a form's content inline, so a walk that did not enter the form would disagree
/// with the placed-code count that calibrates it.
#[test]
fn text_inside_a_form_clear_of_the_region_does_not_refuse_the_page() {
    let inner = "BT /F1 12 Tf 20 150 Td (KEEP) Tj ET";
    let bytes = form_fixture(
        inner,
        1,
        "<< /Type /Annot /Subtype /Redact /Rect [10 20 130 40] >>",
    );
    let (report, out) = redact(&bytes);
    assert!(
        report.refused.is_empty(),
        "the form's codes are counted: {:?}",
        report.refused
    );
    assert_eq!(page_text(&out).trim(), "KEEP");
    assert!(
        contains(&out, inner.as_bytes()),
        "the form's bytes are untouched"
    );
}

/// A form that draws itself is refused by name rather than walked for ever.
#[test]
fn a_form_that_draws_itself_is_refused_by_name() {
    let inner = "BT /F1 12 Tf 20 50 Td (SECRET) Tj ET\n/Fm1 Do";
    let mut objects: Vec<String> = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << /XObject << /Fm1 5 0 \
         R >> >> /Contents 4 0 R /Annots [6 0 R] >>"
            .to_owned(),
        "<< /Length 12 >>\nstream\n/Fm1 Do\nendstream".to_owned(),
        format!(
            "<< /Type /XObject /Subtype /Form /BBox [0 0 200 200] /Resources << /Font << /F1 7 0 \
             R >> /XObject << /Fm1 5 0 R >> >> /Length {} >>\nstream\n{inner}\nendstream",
            inner.len() + 1
        ),
        "<< /Type /Annot /Subtype /Redact /Rect [10 40 130 66] >>".to_owned(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
    ];
    objects.truncate(7);
    let bytes = assemble(&objects);
    let (report, out) = redact(&bytes);
    assert_eq!(refused_pages(&report).len(), 1, "{:?}", report.refused);
    assert!(
        report.refused[0].detail.contains("draws itself"),
        "the refusal names the recursion: {}",
        report.refused[0].detail
    );
    assert!(
        contains(&out, b"SECRET"),
        "a refused page keeps its content"
    );
}

/// Two pages, each with a `/Redact` annotation: page one's `SECRET1` the walk removes, and page
/// two's `SECRET2` sits in a form that draws itself, which the walk refuses by name.
fn one_redactable_page_and_one_refused() -> Vec<u8> {
    let first = "BT /F1 12 Tf 20 150 Td (KEEP) Tj ET\nBT /F1 12 Tf 20 50 Td (SECRET1) Tj ET";
    let inner = "BT /F1 12 Tf 20 50 Td (SECRET2) Tj ET\n/Fm1 Do";
    assemble(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R 8 0 R] /Count 2 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << /Font << /F1 7 0 R \
         >> >> /Contents 4 0 R /Annots [6 0 R] >>"
            .to_owned(),
        format!(
            "<< /Length {} >>\nstream\n{first}\nendstream",
            first.len() + 1
        ),
        format!(
            "<< /Type /XObject /Subtype /Form /BBox [0 0 200 200] /Resources << /Font << /F1 7 0 \
             R >> /XObject << /Fm1 5 0 R >> >> /Length {} >>\nstream\n{inner}\nendstream",
            inner.len() + 1
        ),
        "<< /Type /Annot /Subtype /Redact /Rect [10 40 130 66] >>".to_owned(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << /XObject << /Fm1 5 \
         0 R >> >> /Contents 9 0 R /Annots [10 0 R] >>"
            .to_owned(),
        "<< /Length 8 >>\nstream\n/Fm1 Do\nendstream".to_owned(),
        "<< /Type /Annot /Subtype /Redact /Rect [10 40 130 66] >>".to_owned(),
    ])
}

/// A1188 (2324-D02): a redaction with a refused page writes no file by default — a file holding
/// that page's content under an unapplied `/Redact` cover is not a redacted copy (§12.5.6.23
/// "shall remove all traces of the specified content", A834) — and the report names the refused
/// page, why, and the output that was not written.
#[test]
fn a_refused_page_writes_no_file_by_default() {
    let bytes = one_redactable_page_and_one_refused();
    let (report, outputs) = redact_asking(&bytes, None, OnRefusal::WriteNothing);
    assert!(
        outputs.is_empty(),
        "nothing reaches the sink: {} written",
        outputs.len()
    );
    assert!(report.outputs.is_empty(), "{:?}", report.outputs);
    assert_eq!(refused_pages(&report), [2]);
    assert!(
        report.refused[0].detail.contains("draws itself"),
        "{}",
        report.refused[0].detail
    );
    let last = report.refused.last().expect("a refusal");
    assert_eq!(last.page, None);
    assert!(
        last.detail.contains("no file was written") && last.detail.contains("page(s) 2"),
        "{}",
        last.detail
    );
    assert_eq!(report.exit(false, false), pdf_transform::Exit::Refused);
}

/// A1188's opt-in: a partial output asked for is written with the redactable pages redacted and
/// the refused page as the source had it, and both its name and its report say it is not a
/// redacted copy.
#[test]
fn a_partial_output_asked_for_is_named_and_reported_as_not_redacted() {
    let bytes = one_redactable_page_and_one_refused();
    let (report, mut outputs) = redact_asking(&bytes, None, OnRefusal::WritePartial);
    assert_eq!(outputs.len(), 1);
    let (name, out) = outputs.remove(0);
    assert_eq!(name, "out.NOT-FULLY-REDACTED.pdf");
    assert_eq!(report.outputs.len(), 1);
    assert_eq!(report.outputs[0].name, name);
    assert_eq!(refused_pages(&report), [2]);
    assert!(
        report
            .refused
            .iter()
            .all(|declined| declined.page.is_some()),
        "the output was written, so no refusal names it: {:?}",
        report.refused
    );
    assert!(
        report
            .warnings
            .iter()
            .any(|warning| warning.detail.contains("NOT a redacted copy")
                && warning.detail.contains("page(s) 2")
                && warning.detail.contains(&name)),
        "{:?}",
        report.warnings
    );
    assert_no_survivors(&bytes, &[2], &out);
    assert!(!contains(&out, b"SECRET1"), "page one is redacted");
    assert!(
        contains(&out, b"SECRET2"),
        "the refused page is as the source had it"
    );
}

/// The partial name's mark goes before the extension of the last path component.
#[test]
fn a_partial_name_is_marked_before_its_extension() {
    for (pattern, expected) in [
        ("out.pdf", "out.NOT-FULLY-REDACTED.pdf"),
        ("dir.d/out", "dir.d/out.NOT-FULLY-REDACTED"),
        ("a.b/c.d.pdf", "a.b/c.d.NOT-FULLY-REDACTED.pdf"),
    ] {
        let sinks = MemorySinks::new();
        apply(
            &Plan::Redact(RedactPlan {
                source: 0,
                names: pattern.parse().expect("a pattern"),
                image_samples: None,
                on_refusal: OnRefusal::WritePartial,
            }),
            &[Source::new(one_redactable_page_and_one_refused())],
            &sinks,
            &Policy::default(),
            &Budget::default(),
        )
        .expect("the redaction applies");
        let names: Vec<String> = sinks
            .into_outputs()
            .into_iter()
            .map(|(name, _)| name)
            .collect();
        assert_eq!(names, [expected]);
    }
}

/// A page showing `KEEP` in the standard Helvetica and `SECRET` in an embedded subset TrueType
/// font `/F2` inside the region, with `outside` shown in `/F2` as well where it is not empty.
/// `SECRET` is one code, `<41>`, as a subset may give a ligature: its `/ToUnicode` maps the code
/// to the six letters (§9.10.3 lets one code stand for several), its `/Differences` names the
/// glyph `/SECRET`, and its program holds that name, so each restates the removed text.
fn a_font_the_region_shows(outside: &str) -> Vec<u8> {
    a_font_the_region_shows_on(outside, None)
}

/// [`a_font_the_region_shows`], with a second page showing `second` in the same `/F2` where one
/// is given.
fn a_font_the_region_shows_on(outside: &str, second: Option<&str>) -> Vec<u8> {
    let mut content =
        "BT /F1 12 Tf 20 150 Td (KEEP) Tj ET\nBT /F2 12 Tf 20 50 Td <41> Tj ET".to_owned();
    if !outside.is_empty() {
        let _ = write!(content, "\nBT /F2 12 Tf 20 120 Td ({outside}) Tj ET");
    }
    let cmap = "/CIDInit /ProcSet findresource begin 12 dict begin begincmap\n1 \
                begincodespacerange <00> <FF> endcodespacerange\n1 beginbfchar\n<41> \
                <005300450043005200450054>\nendbfchar\nendcmap end end";
    let mut program = format!("<< /Length {} >>\nstream\n", FONT_PROGRAM.len()).into_bytes();
    program.extend_from_slice(FONT_PROGRAM);
    program.extend_from_slice(b"\nendstream");
    let kids = if second.is_some() {
        "<< /Type /Pages /Kids [3 0 R 11 0 R] /Count 2 >>"
    } else {
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>"
    }
    .to_owned();
    let mut objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        kids.into_bytes(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << /Font << /F1 5 0 R \
          /F2 6 0 R >> >> /Contents 4 0 R /Annots [10 0 R] >>"
            .to_vec(),
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len() + 1
        )
        .into_bytes(),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
        b"<< /Type /Font /Subtype /TrueType /BaseFont /ABCDEF+Secretive /FirstChar 65 /LastChar \
          65 /Widths [3000] /FontDescriptor 7 0 R /ToUnicode 9 0 R /Encoding << /Differences [65 \
          /SECRET] >> >>"
            .to_vec(),
        b"<< /Type /FontDescriptor /FontName /ABCDEF+Secretive /Flags 32 /FontBBox [0 -200 1000 \
          800] /ItalicAngle 0 /Ascent 800 /Descent -200 /CapHeight 700 /StemV 80 /CharSet \
          (/SECRET) /FontFile2 8 0 R >>"
            .to_vec(),
        program,
        format!(
            "<< /Length {} >>\nstream\n{cmap}\nendstream",
            cmap.len() + 1
        )
        .into_bytes(),
        b"<< /Type /Annot /Subtype /Redact /Rect [10 40 130 66] >>".to_vec(),
    ];
    if let Some(second) = second {
        objects.push(
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << /Font << /F2 6 0 \
              R >> >> /Contents 12 0 R >>"
                .to_vec(),
        );
        objects.push(
            format!(
                "<< /Length {} >>\nstream\n{second}\nendstream",
                second.len() + 1
            )
            .into_bytes(),
        );
    }
    assemble_bytes(&objects)
}

/// A small TrueType program, as an embedded subset would be.
const FONT_PROGRAM: &[u8] =
    include_bytes!("../../pdf-model/tests/fixtures/opentype-selection/glyf.ttf");

/// Whether `out` holds the embedded program's bytes.
fn holds_the_program(out: &[u8]) -> bool {
    contains(out, FONT_PROGRAM)
}

/// 2324-D11: a subset font only the region used leaves with the text — §12.5.6.23 "shall remove
/// all traces of the specified content", and its program, `/ToUnicode`, `/Differences` and
/// `/CharSet` each restate the removed text — while the font dictionary the content's `Tf` still
/// names stays, with the entries Table 109 requires.
#[test]
fn a_subset_font_only_the_region_used_is_written_without_its_program() {
    let bytes = a_font_the_region_shows("");
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    for (what, needle) in [
        ("the /ToUnicode", &b"005300450043005200450054"[..]),
        ("the /Differences", &b"/SECRET"[..]),
        ("the /CharSet", &b"(/SECRET)"[..]),
    ] {
        assert!(!contains(&out, needle), "{what} is not written");
    }
    assert!(!holds_the_program(&out), "the font program is not written");
    assert!(
        contains(&out, b"/ABCDEF+Secretive"),
        "the font dictionary stays"
    );
    assert!(
        report
            .departures
            .iter()
            .any(|departure| departure.detail.contains("without their embedded programs")),
        "{:?}",
        report.departures
    );
    assert_eq!(page_text(&out).trim(), "KEEP");
}

/// The same font also showing text outside the region draws that text, so it is written whole.
#[test]
fn a_font_that_also_shows_text_outside_the_region_is_kept_whole() {
    let bytes = a_font_the_region_shows("ABC");
    let sinks = MemorySinks::new();
    let report = apply(
        &Plan::Redact(RedactPlan {
            source: 0,
            names: "out.pdf".parse().expect("a pattern"),
            image_samples: None,
            on_refusal: OnRefusal::WriteNothing,
        }),
        &[Source::new(bytes)],
        &sinks,
        &Policy::default(),
        &Budget::default(),
    )
    .expect("the redaction applies");
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    let out = sinks.into_outputs().remove(0).1;
    assert!(holds_the_program(&out), "the program stays for ABC");
    assert!(
        !contains(&out, b"<41> Tj"),
        "the region's code is still removed"
    );
}

/// A font another page also names is drawn there, so it is written whole even where this page
/// showed only the region's text in it.
#[test]
fn a_font_another_page_names_is_kept_whole() {
    let sinks = MemorySinks::new();
    let report = apply(
        &Plan::Redact(RedactPlan {
            source: 0,
            names: "out.pdf".parse().expect("a pattern"),
            image_samples: None,
            on_refusal: OnRefusal::WriteNothing,
        }),
        &[Source::new(a_font_the_region_shows_on(
            "",
            Some("BT /F2 12 Tf 20 120 Td (A) Tj ET"),
        ))],
        &sinks,
        &Policy::default(),
        &Budget::default(),
    )
    .expect("the redaction applies");
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    let out = sinks.into_outputs().remove(0).1;
    assert!(holds_the_program(&out), "page two draws the font");
}

/// A page removing `SECRET`, whose catalog also holds it twice outside the region: an outline
/// item titled `Secret plans`, and an embedded file stream that states no `/Type`, which Table 44
/// allows ("if present, shall be `EmbeddedFile`").
fn secret_elsewhere() -> Vec<u8> {
    let content = "BT /F1 12 Tf 20 150 Td (KEEP) Tj ET\nBT /F1 12 Tf 20 50 Td (SECRET) Tj ET";
    let file = "the SECRET file";
    assemble(&[
        "<< /Type /Catalog /Pages 2 0 R /Outlines 7 0 R /Names << /EmbeddedFiles << /Names \
         [(a.txt) 9 0 R] >> >> >>"
            .to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << /Font << /F1 5 0 R \
         >> >> /Contents 4 0 R /Annots [6 0 R] >>"
            .to_owned(),
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len() + 1
        ),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
        "<< /Type /Annot /Subtype /Redact /Rect [10 40 130 66] >>".to_owned(),
        "<< /Type /Outlines /First 8 0 R /Last 8 0 R /Count 1 >>".to_owned(),
        "<< /Title (Secret plans) /Parent 7 0 R /Dest [3 0 R /Fit] >>".to_owned(),
        "<< /Type /Filespec /F (a.txt) /UF (a.txt) /EF << /F 10 0 R >> >>".to_owned(),
        format!(
            "<< /Length {} >>\nstream\n{file}\nendstream",
            file.len() + 1
        ),
    ])
}

/// 2324-D07 and D08: the search for the removed text elsewhere reads an embedded file stream that
/// states no `/Type`, and it does not compare letter case, so both copies are named.
#[test]
fn a_copy_elsewhere_is_found_without_a_type_and_in_any_case() {
    let (report, outputs) = redact_asking(&secret_elsewhere(), None, OnRefusal::WriteNothing);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    assert_eq!(outputs.len(), 1);
    let warned: Vec<&str> = report
        .warnings
        .iter()
        .map(|warning| warning.detail.as_str())
        .filter(|detail| detail.contains("also stands in"))
        .collect();
    assert!(
        warned.iter().any(|detail| detail.contains("/Outlines")),
        "the outline title in another case: {warned:?}"
    );
    assert!(
        warned
            .iter()
            .any(|detail| detail.contains("stream object") && detail.contains("/EF")),
        "the untyped embedded file: {warned:?}"
    );
}

/// 2324-D08: removed codes that read as no words leave the search for copies elsewhere with
/// nothing to look for, and the report says so rather than look like a clean search.
#[test]
fn removed_codes_that_read_as_no_words_are_said_to_be_unsearched() {
    let bytes = build(
        "BT /F1 12 Tf 20 150 Td (KEEP) Tj ET\nBT /F1 12 Tf 20 50 Td (!!!) Tj ET",
        &["<< /Type /Annot /Subtype /Redact /Rect [10 40 130 66] >>"],
    );
    let (report, _) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    assert!(
        report
            .warnings
            .iter()
            .any(|warning| warning.page == Some(1)
                && warning.detail.contains("could not be searched")),
        "{:?}",
        report.warnings
    );
}

/// 2324-D06: a thumbnail in the document's XMP may picture the page before the removal, and the
/// search elsewhere reads words, so the report names it.
#[test]
fn a_thumbnail_in_the_document_s_xmp_is_named() {
    let content = "BT /F1 12 Tf 20 50 Td (SECRET) Tj ET";
    let packet = "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\"><rdf:RDF xmlns:rdf=\"http://www.w3.org/\
                  1999/02/22-rdf-syntax-ns#\"><rdf:Description xmlns:xmp=\"http://ns.adobe.com/\
                  xap/1.0/\"><xmp:Thumbnails><rdf:Alt><rdf:li><xmpGImg:image>AAAA</xmpGImg:image>\
                  </rdf:li></rdf:Alt></xmp:Thumbnails></rdf:Description></rdf:RDF></x:xmpmeta>";
    let bytes = assemble(&[
        "<< /Type /Catalog /Pages 2 0 R /Metadata 7 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << /Font << /F1 5 0 R \
         >> >> /Contents 4 0 R /Annots [6 0 R] >>"
            .to_owned(),
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len() + 1
        ),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
        "<< /Type /Annot /Subtype /Redact /Rect [10 40 130 66] >>".to_owned(),
        format!(
            "<< /Type /Metadata /Subtype /XML /Length {} >>\nstream\n{packet}\nendstream",
            packet.len() + 1
        ),
    ]);
    let (report, _) = redact(&bytes);
    assert!(
        report
            .warnings
            .iter()
            .any(|warning| warning.detail.contains("xmp:Thumbnails")),
        "{:?}",
        report.warnings
    );
}

/// The first offset of `needle` in `haystack`, or `None`.
fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

/// A one-page fixture whose content places an 8×8 `DeviceGray` inline image over the page's
/// [50,150]² square, with the given filter/data spelling written between `ID` and `EI`. `prefix`
/// and `suffix` bracket the `BI`…`EI` run so a test can prove they cross the output byte for byte.
fn inline_fixture(image: &[u8], quadpoints: &str) -> Vec<u8> {
    let mut content = b"q 100 0 0 100 50 50 cm\n".to_vec();
    content.extend_from_slice(image);
    content.extend_from_slice(b"\nQ");

    let mut content_object = format!("<< /Length {} >>\nstream\n", content.len()).into_bytes();
    content_object.extend_from_slice(&content);
    content_object.extend_from_slice(b"\nendstream");

    let objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << >> /Contents 4 0 R \
          /Annots [5 0 R] >>"
            .to_vec(),
        content_object,
        format!(
            "<< /Type /Annot /Subtype /Redact /Rect [50 50 100 150] /QuadPoints [{quadpoints}] >>"
        )
        .into_bytes(),
    ];
    assemble_bytes(&objects)
}

/// The first-page content stream of `bytes`, the inline image's decoded samples, and the content
/// split around the `BI`\u{2026}`EI` run: everything before `BI` and everything after `EI`.
fn read_back_inline(bytes: &[u8]) -> (Vec<u8>, Vec<u8>, Vec<u8>, Vec<u8>) {
    let document = Document::open_with_limits(bytes.to_vec(), Limits::DEFAULT).expect("it opens");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let content = page.content(&document);
    // The spliced image must still draw: interpreting the page must not stumble on the new run.
    let _ = pdf_model::interpret(&document, &page);
    let bi = find(&content, b"BI").expect("a BI operator in the content");
    let scan = pdf_model::inline_image::scan(&document, &content, bi + 2, &page.resources, true);
    let stream = scan.image.expect("the inline image reads back");
    let samples = document
        .image_stream(&stream)
        .expect("the inline image decodes to samples")
        .data
        .to_vec();
    let before = content[..bi].to_vec();
    let after = content[scan.resume.min(content.len())..].to_vec();
    (content, samples, before, after)
}

/// The calibration trap 13 asks for on the inline-image case (§8.9.7, §12.5.6.23): an 8×8
/// unfiltered inline image is placed over the page's [50,150]² square and a `/QuadPoints` region
/// covers its left half. After application the left four columns are zero in the spliced image
/// and unrecoverable, the right four columns are byte-identical, every byte of the content stream
/// outside the `BI`…`EI` run is unchanged, and the file re-opens and the image decodes and draws.
#[test]
fn inline_image_samples_inside_a_quadpoints_region_are_destroyed_and_the_stream_is_spliced() {
    let samples = distinct_samples();
    let mut image = b"BI /W 8 /H 8 /BPC 8 /CS /G ID\n".to_vec();
    image.extend_from_slice(&samples);
    image.extend_from_slice(b"\nEI");
    let bytes = inline_fixture(&image, "50 150 100 150 100 50 50 50");

    let (report, out) = redact(&bytes);
    // The same fixture, read before redaction, gives the surrounding bytes to compare against.
    let (_before_content, in_samples, in_before, in_after) = read_back_inline(&bytes);
    assert_eq!(
        in_samples,
        distinct_samples(),
        "the input image reads back whole"
    );

    let (content, out_samples, out_before, out_after) = read_back_inline(&out);
    assert!(
        report.refused.is_empty(),
        "the inline image is spliced, not refused: {:?}",
        report.refused
    );
    assert_eq!(out_samples.len(), 64, "the grid survives the splice");
    for row in 0..8usize {
        for col in 0..8usize {
            let got = out_samples[row * 8 + col];
            if col < 4 {
                assert_eq!(got, 0, "col {col} row {row} is in the region: destroyed");
            } else {
                let want = u8::try_from(col * 8 + row + 1).expect("small");
                assert_eq!(got, want, "col {col} row {row} is outside: byte-identical");
            }
        }
    }

    // The surrounding stream is byte-identical: everything before BI, and everything after EI up
    // to the trailing white space the content reader appends afresh on each read (which a
    // redaction round-trip bakes into the stored stream, ADR 1124's apply-on-reader-output).
    assert_eq!(
        out_before, in_before,
        "the content before the run is byte-identical"
    );
    let trim = |b: &[u8]| {
        let end = b
            .iter()
            .rposition(|c| !c.is_ascii_whitespace())
            .map_or(0, |i| i + 1);
        b[..end].to_vec()
    };
    assert_eq!(
        trim(&out_after),
        trim(&in_after),
        "the content after the run is byte-identical but for reader trailing white space"
    );
    // Principle 1: the original sample block is gone from the decoded content, not covered \u2014 the
    // left columns are the constant and the block never appears whole again.
    assert!(
        find(&content, &samples).is_none(),
        "the original inline sample block is not left in the spliced content"
    );

    let Some(Origin::Redacted { images, glyphs, .. }) =
        report.outputs.first().map(|output| output.origin.clone())
    else {
        panic!("the report states a redacted origin");
    };
    assert_eq!(images, 1, "one inline image had its samples destroyed");
    assert_eq!(glyphs, 0, "no text was in this fixture");
}

/// An inline image behind a lossy codec (`DCTDecode`) meeting the region is refused by name, never
/// spliced — its samples are behind a codec this removal does not re-encode (trap 5, principle 1).
#[test]
fn an_inline_image_behind_a_codec_is_refused_by_name() {
    // The four bytes are never decoded: the codec is seen from `/F` before any decode is tried.
    let image = b"BI /W 8 /H 8 /BPC 8 /CS /G /F /DCT /L 4 ID\n\xff\xd8\xff\xd9\nEI".to_vec();
    let bytes = inline_fixture(&image, "50 150 100 150 100 50 50 50");

    let (report, _out) = redact(&bytes);
    let refused = report
        .refused
        .iter()
        .find(|declined| declined.page == Some(1))
        .expect("the page is refused");
    assert!(
        refused.detail.contains("DCTDecode") && refused.detail.contains("codec"),
        "the refusal names the codec: {}",
        refused.detail
    );
}

/// An inline image the redaction does not touch crosses the output byte for byte: the run is
/// skipped, never spliced, when its placement is nowhere near a region.
#[test]
fn an_inline_image_clear_of_the_region_is_left_untouched() {
    let samples = distinct_samples();
    let mut image = b"BI /W 8 /H 8 /BPC 8 /CS /G ID\n".to_vec();
    image.extend_from_slice(&samples);
    image.extend_from_slice(b"\nEI");
    // The region is the page's top-right corner [150,190]², clear of the image's [50,150]² square.
    let bytes = inline_fixture(&image, "150 190 190 190 190 150 150 150");

    let (report, out) = redact(&bytes);
    assert!(
        report.refused.is_empty(),
        "no page is refused: {:?}",
        report.refused
    );
    let (_content, out_samples, _before, _after) = read_back_inline(&out);
    assert_eq!(
        out_samples, samples,
        "the untouched inline image is byte-identical"
    );
    let Some(Origin::Redacted { images, .. }) =
        report.outputs.first().map(|output| output.origin.clone())
    else {
        panic!("the report states a redacted origin");
    };
    assert_eq!(images, 0, "no image was destroyed");
}

// --- Codec fixtures (generated with PIL; see doc/history/1136) ---
// There is no JPEG or CCITT encoder in the tree, so a valid codec stream cannot be built from
// pixels in-test; these are captured bytes. Each is decoded through the real codec, and the test
// asserts against that decode — never against a hand-predicted pixel — so what they encode is
// self-checking. Both are 16×16, left half distinct from the right so an intact right half is not
// a cleared one.

const DCT_JPEG_16X16: &[u8] = &[
    // 653 bytes  16x16 RGB baseline JPEG (left red, right blue), q90 4:4:4
    0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10, 0x4A, 0x46, 0x49, 0x46, 0x00, 0x01, 0x01, 0x00, 0x00, 0x01,
    0x00, 0x01, 0x00, 0x00, 0xFF, 0xDB, 0x00, 0x43, 0x00, 0x03, 0x02, 0x02, 0x03, 0x02, 0x02, 0x03,
    0x03, 0x03, 0x03, 0x04, 0x03, 0x03, 0x04, 0x05, 0x08, 0x05, 0x05, 0x04, 0x04, 0x05, 0x0A, 0x07,
    0x07, 0x06, 0x08, 0x0C, 0x0A, 0x0C, 0x0C, 0x0B, 0x0A, 0x0B, 0x0B, 0x0D, 0x0E, 0x12, 0x10, 0x0D,
    0x0E, 0x11, 0x0E, 0x0B, 0x0B, 0x10, 0x16, 0x10, 0x11, 0x13, 0x14, 0x15, 0x15, 0x15, 0x0C, 0x0F,
    0x17, 0x18, 0x16, 0x14, 0x18, 0x12, 0x14, 0x15, 0x14, 0xFF, 0xDB, 0x00, 0x43, 0x01, 0x03, 0x04,
    0x04, 0x05, 0x04, 0x05, 0x09, 0x05, 0x05, 0x09, 0x14, 0x0D, 0x0B, 0x0D, 0x14, 0x14, 0x14, 0x14,
    0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14,
    0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14,
    0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0x14, 0xFF, 0xC0,
    0x00, 0x11, 0x08, 0x00, 0x10, 0x00, 0x10, 0x03, 0x01, 0x11, 0x00, 0x02, 0x11, 0x01, 0x03, 0x11,
    0x01, 0xFF, 0xC4, 0x00, 0x1F, 0x00, 0x00, 0x01, 0x05, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09,
    0x0A, 0x0B, 0xFF, 0xC4, 0x00, 0xB5, 0x10, 0x00, 0x02, 0x01, 0x03, 0x03, 0x02, 0x04, 0x03, 0x05,
    0x05, 0x04, 0x04, 0x00, 0x00, 0x01, 0x7D, 0x01, 0x02, 0x03, 0x00, 0x04, 0x11, 0x05, 0x12, 0x21,
    0x31, 0x41, 0x06, 0x13, 0x51, 0x61, 0x07, 0x22, 0x71, 0x14, 0x32, 0x81, 0x91, 0xA1, 0x08, 0x23,
    0x42, 0xB1, 0xC1, 0x15, 0x52, 0xD1, 0xF0, 0x24, 0x33, 0x62, 0x72, 0x82, 0x09, 0x0A, 0x16, 0x17,
    0x18, 0x19, 0x1A, 0x25, 0x26, 0x27, 0x28, 0x29, 0x2A, 0x34, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3A,
    0x43, 0x44, 0x45, 0x46, 0x47, 0x48, 0x49, 0x4A, 0x53, 0x54, 0x55, 0x56, 0x57, 0x58, 0x59, 0x5A,
    0x63, 0x64, 0x65, 0x66, 0x67, 0x68, 0x69, 0x6A, 0x73, 0x74, 0x75, 0x76, 0x77, 0x78, 0x79, 0x7A,
    0x83, 0x84, 0x85, 0x86, 0x87, 0x88, 0x89, 0x8A, 0x92, 0x93, 0x94, 0x95, 0x96, 0x97, 0x98, 0x99,
    0x9A, 0xA2, 0xA3, 0xA4, 0xA5, 0xA6, 0xA7, 0xA8, 0xA9, 0xAA, 0xB2, 0xB3, 0xB4, 0xB5, 0xB6, 0xB7,
    0xB8, 0xB9, 0xBA, 0xC2, 0xC3, 0xC4, 0xC5, 0xC6, 0xC7, 0xC8, 0xC9, 0xCA, 0xD2, 0xD3, 0xD4, 0xD5,
    0xD6, 0xD7, 0xD8, 0xD9, 0xDA, 0xE1, 0xE2, 0xE3, 0xE4, 0xE5, 0xE6, 0xE7, 0xE8, 0xE9, 0xEA, 0xF1,
    0xF2, 0xF3, 0xF4, 0xF5, 0xF6, 0xF7, 0xF8, 0xF9, 0xFA, 0xFF, 0xC4, 0x00, 0x1F, 0x01, 0x00, 0x03,
    0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01,
    0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0A, 0x0B, 0xFF, 0xC4, 0x00, 0xB5, 0x11, 0x00,
    0x02, 0x01, 0x02, 0x04, 0x04, 0x03, 0x04, 0x07, 0x05, 0x04, 0x04, 0x00, 0x01, 0x02, 0x77, 0x00,
    0x01, 0x02, 0x03, 0x11, 0x04, 0x05, 0x21, 0x31, 0x06, 0x12, 0x41, 0x51, 0x07, 0x61, 0x71, 0x13,
    0x22, 0x32, 0x81, 0x08, 0x14, 0x42, 0x91, 0xA1, 0xB1, 0xC1, 0x09, 0x23, 0x33, 0x52, 0xF0, 0x15,
    0x62, 0x72, 0xD1, 0x0A, 0x16, 0x24, 0x34, 0xE1, 0x25, 0xF1, 0x17, 0x18, 0x19, 0x1A, 0x26, 0x27,
    0x28, 0x29, 0x2A, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3A, 0x43, 0x44, 0x45, 0x46, 0x47, 0x48, 0x49,
    0x4A, 0x53, 0x54, 0x55, 0x56, 0x57, 0x58, 0x59, 0x5A, 0x63, 0x64, 0x65, 0x66, 0x67, 0x68, 0x69,
    0x6A, 0x73, 0x74, 0x75, 0x76, 0x77, 0x78, 0x79, 0x7A, 0x82, 0x83, 0x84, 0x85, 0x86, 0x87, 0x88,
    0x89, 0x8A, 0x92, 0x93, 0x94, 0x95, 0x96, 0x97, 0x98, 0x99, 0x9A, 0xA2, 0xA3, 0xA4, 0xA5, 0xA6,
    0xA7, 0xA8, 0xA9, 0xAA, 0xB2, 0xB3, 0xB4, 0xB5, 0xB6, 0xB7, 0xB8, 0xB9, 0xBA, 0xC2, 0xC3, 0xC4,
    0xC5, 0xC6, 0xC7, 0xC8, 0xC9, 0xCA, 0xD2, 0xD3, 0xD4, 0xD5, 0xD6, 0xD7, 0xD8, 0xD9, 0xDA, 0xE2,
    0xE3, 0xE4, 0xE5, 0xE6, 0xE7, 0xE8, 0xE9, 0xEA, 0xF2, 0xF3, 0xF4, 0xF5, 0xF6, 0xF7, 0xF8, 0xF9,
    0xFA, 0xFF, 0xDA, 0x00, 0x0C, 0x03, 0x01, 0x00, 0x02, 0x11, 0x03, 0x11, 0x00, 0x3F, 0x00, 0xF0,
    0x2A, 0xFC, 0xC8, 0xFE, 0xE3, 0x3C, 0xA6, 0xBF, 0xD3, 0x03, 0xFC, 0xF7, 0x3D, 0x5A, 0xBF, 0xCC,
    0xF3, 0xFD, 0x08, 0x3C, 0xA6, 0xBF, 0xD3, 0x03, 0xFC, 0xF7, 0x3F, 0xFF, 0xD9,
];

const CCITT_G4_16X16: &[u8] = &[
    // 9 bytes  16x16 CCITT G4, photometric=1 (0=WhiteIsZero)
    0x33, 0x17, 0xFF, 0xFF, 0xFF, 0xF0, 0x01, 0x00, 0x10,
];

// --- JBIG2 fixture (ISO 32000-2 §7.4.7's worked example; see doc/history/1143) ---
// There is no JBIG2 encoder in the tree, so a valid embedded stream cannot be built from pixels
// in-test. These are the specification's own worked example, split exactly where §7.4.7 splits it:
// a 52×66 bilevel image — a letter C drawn twice, upper half and lower — whose symbol dictionary is
// the globals stream and whose page-information and text-region segments are the image stream.
// Nothing here was taken from another implementation's output (principle 5); it is the same
// bitstream `pdf-sandbox`'s own §7.4.7 test decodes. The test decodes it through the real codec and
// asserts against that decode, never a hand-predicted pixel, so what it encodes is self-checking.

/// The `/JBIG2Globals` stream: segment 0, a symbol dictionary (ISO 32000-2 §7.4.7, part (b)).
const JBIG2_GLOBALS: &[u8] = &[
    0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x32, 0x00, 0x00, 0x03, 0xFF, 0xFD,
    0xFF, 0x02, 0xFE, 0xFE, 0xFE, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x2A, 0xE2, 0x25,
    0xAE, 0xA9, 0xA5, 0xA5, 0x38, 0xB4, 0xD9, 0x99, 0x9C, 0x5C, 0x8E, 0x56, 0xEF, 0x0F, 0x87, 0x27,
    0xF2, 0xB5, 0x3D, 0x4E, 0x37, 0xEF, 0x79, 0x5C, 0xC5, 0x50, 0x6D, 0xFF, 0xAC,
];

/// The image stream: segment 1, page information, and segment 2, an immediate text region
/// (ISO 32000-2 §7.4.7, part (c)).
const JBIG2_IMAGE: &[u8] = &[
    0x00, 0x00, 0x00, 0x01, 0x30, 0x00, 0x01, 0x00, 0x00, 0x00, 0x13, 0x00, 0x00, 0x00, 0x34, 0x00,
    0x00, 0x00, 0x42, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x40, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x02, 0x06, 0x20, 0x00, 0x01, 0x00, 0x00, 0x00, 0x1E, 0x00, 0x00, 0x00, 0x34, 0x00, 0x00,
    0x00, 0x42, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x02, 0x00, 0x10, 0x00, 0x00, 0x00,
    0x02, 0x31, 0xDB, 0x51, 0xCE, 0x51, 0xFF, 0xAC,
];

/// Encrypts a plaintext fixture with this tree's own writer, so that the tests below have an
/// encrypted source that is not a corpus document.
///
/// §7.6.4's handler at `/V` 5 and `/R` 6, which `pdf_syntax::serialize_encrypted` writes and
/// `crates/pdf-syntax/tests/serialize_encrypted.rs` holds to the clause. Here it is only the
/// input: what these two tests are about is what `redact` does when handed one.
fn encrypt(bytes: &[u8], owner: &str) -> Vec<u8> {
    let source = Document::open_with_limits(bytes.to_vec(), Limits::DEFAULT).expect("it opens");
    let mut assembly = Assembly::new(vec![&source]);
    // The fixtures `build` makes are numbered from one with no gaps, and an object number past
    // the last is `§7.3.10`'s null rather than an error, so the loop stops where `get` does.
    for number in 1..=64 {
        let id = pdf_syntax::ObjectId::new(number, 0);
        if matches!(source.get(id), Object::Null) {
            break;
        }
        assembly.copy(0, id).expect("the assembly takes it");
    }
    assembly.set_root(pdf_syntax::ObjectId::new(1, 0));
    let mut out = Vec::new();
    pdf_syntax::serialize_encrypted(
        &assembly,
        pdf_syntax::Version { major: 1, minor: 7 },
        Options::new(Form::of(&source)),
        &pdf_syntax::Protection::owner_only(owner),
        &mut pdf_syntax::SystemEntropy,
        &mut out,
    )
    .expect("the fixture is encrypted");
    out
}

/// `redact`, with the output's own §7.6 protection supplied — or not.
fn redact_protected(
    bytes: &[u8],
    password: &str,
    protect: Option<&Protect>,
) -> Result<(pdf_transform::Report, Vec<u8>), Refusal> {
    let sinks = MemorySinks::new();
    let source = Source::with_password(
        pdf_syntax::FileBytes::from(bytes.to_vec()),
        Secret::from(password.to_owned()),
    );
    let report = apply_protected(
        &Plan::Redact(RedactPlan {
            source: 0,
            names: "out.pdf".parse().expect("a pattern"),
            image_samples: None,
            on_refusal: OnRefusal::WriteNothing,
        }),
        &[&source],
        &sinks,
        &Policy::default(),
        &Budget::default(),
        protect,
    )?;
    let mut outputs = sinks.into_outputs();
    assert_eq!(outputs.len(), 1, "one input, one output");
    Ok((report, outputs.remove(0).1))
}

/// The fixture both encryption tests redact: "KEEP" outside the region, "SECRET" inside it.
fn secret_page() -> Vec<u8> {
    build(
        "BT /F1 12 Tf 20 150 Td (KEEP) Tj ET\nBT /F1 12 Tf 20 50 Td (SECRET) Tj ET",
        &["<< /Type /Annot /Subtype /Redact /Rect [10 40 130 66] \
           /QuadPoints [10 66 130 66 10 40 130 40] >>"],
    )
}

/// An encrypted source with no protection stated for the output is refused, and the refusal
/// says why rather than naming a missing verb.
///
/// §12.5.6.23 asks a redaction to "remove all traces of the specified content"; a person who
/// put a password on a document asked for the rest of it not to be read either. Writing the
/// survivors in the clear would answer the first by breaking the second, so the operation stops
/// and says what would let it proceed. ADR 1162.
#[test]
fn an_encrypted_source_is_refused_where_the_caller_states_no_protection_for_the_output() {
    let encrypted = encrypt(&secret_page(), "keeper");
    let refused = redact_protected(&encrypted, "keeper", None);
    match refused {
        Err(Refusal::Assembly(detail)) => {
            assert!(
                detail.contains("§7.6") && detail.contains("no passwords were supplied"),
                "the refusal names the clause and what would lift it: {detail}"
            );
        }
        other => panic!("an encrypted source is refused: {other:?}"),
    }
}

/// With passwords supplied the redaction happens and its output is protected too.
///
/// The two halves that matter are both here: the removed text is gone from the file — and not
/// merely unreadable, because a reader with the password would read it — and the file that
/// holds the survivors is itself encrypted, so the redaction did not quietly trade one
/// protection for another.
#[test]
fn an_encrypted_source_is_redacted_and_the_redaction_is_encrypted_in_turn() {
    let encrypted = encrypt(&secret_page(), "keeper");
    let (report, out) = redact_protected(
        &encrypted,
        "keeper",
        Some(&Protect::owner_only(Secret::from("newkeeper".to_owned()))),
    )
    .expect("the redaction applies");
    assert!(
        report.refused.is_empty(),
        "nothing was refused: {:?}",
        report.refused
    );
    assert!(
        !contains(&out, b"SECRET"),
        "the removed text is gone from the file"
    );
    assert!(
        !contains(&out, b"(KEEP)"),
        "and the surviving operators are ciphertext, because the output is encrypted"
    );

    let opened = Document::open_with_password(out, Limits::DEFAULT, "newkeeper").expect("it opens");
    assert!(opened.is_encrypted(), "§7.6: the output states an /Encrypt");
    let page = pdf_model::Pages::new(&opened).get(0).expect("page one");
    let text = pdf_model::interpret(&opened, &page).text;
    assert!(text.contains("KEEP"), "the outside text survives: {text:?}");
    assert!(
        !text.contains("SECRET"),
        "and the removed text is unrecoverable even with the password: {text:?}"
    );
}

// --- A mask is image data: §8.9.6.3's explicit mask and §11.6.5.2's soft mask ---

/// The packed samples of the mask the output's `/Im1` names under `key` (`SMask` or `Mask`), read
/// through every filter — or `None` where the picture names none.
fn read_back_mask(bytes: &[u8], key: &str) -> Option<Vec<u8>> {
    let document = Document::open_with_limits(bytes.to_vec(), Limits::DEFAULT).expect("it opens");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let entry = document
        .get_key(&page.resources, "XObject")
        .as_dict()
        .and_then(|dict| dict.get("Im1"))
        .cloned()
        .expect("/Im1 in the resources");
    let image = document.resolve(&entry);
    let stream = image.as_stream().expect("the image is a stream");
    let mask = document.get_key(&stream.dict, key);
    let mask = mask.as_stream()?;
    let decoded = document.image_stream(mask).expect("the mask decodes");
    assert!(
        decoded.codec.is_none(),
        "the cleared mask is behind no codec"
    );
    Some(decoded.data.to_vec())
}

/// A 4×4 `DeviceGray` soft-mask image, eight bits a sample, every sample distinct and non-zero:
/// `101 + 4r + c` at row `r`, column `c`.
fn soft_mask_samples() -> Vec<u8> {
    (0..16u8).map(|index| 101 + index).collect()
}

/// A one-page fixture drawing `/Im1` (object 6) over [50,150]², its left half redacted, with
/// object 7 the mask the picture names.
fn masked_page(picture: Vec<u8>, mask: Vec<u8>) -> Vec<u8> {
    assemble_bytes(&[
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << /XObject << /Im1 6 \
          0 R >> >> /Contents 4 0 R /Annots [5 0 R] >>"
            .to_vec(),
        b"<< /Length 33 >>\nstream\nq 100 0 0 100 50 50 cm /Im1 Do Q\nendstream".to_vec(),
        b"<< /Type /Annot /Subtype /Redact /Rect [50 50 100 150] \
          /QuadPoints [50 150 100 150 100 50 50 50] >>"
            .to_vec(),
        picture,
        mask,
    ])
}

/// A stream object from a dictionary body and data.
fn stream_object(dictionary: &str, data: &[u8]) -> Vec<u8> {
    let mut object = format!("<< {dictionary} /Length {} >>\nstream\n", data.len()).into_bytes();
    object.extend_from_slice(data);
    object.extend_from_slice(b"\nendstream");
    object
}

/// The 4×4 soft mask's left two columns are zero and its right two what the file wrote.
fn assert_soft_mask_cleared(mask: &[u8]) {
    let original = soft_mask_samples();
    assert_eq!(mask.len(), 16, "the mask keeps its own 4×4 grid");
    for row in 0..4usize {
        for col in 0..4usize {
            let at = row * 4 + col;
            if col < 2 {
                assert_eq!(mask[at], 0, "mask row {row} column {col} is in the region");
            } else {
                assert_eq!(
                    mask[at], original[at],
                    "mask row {row} column {col} is intact"
                );
            }
        }
    }
}

/// A codec-free picture's soft mask is cleared on the mask's own grid, under the picture's region.
///
/// §12.5.6.23: "that portion of the image data shall be destroyed; clipping or image masks shall
/// not be used to hide that data". A §11.6.5.2 soft-mask image is image data of its own — it holds
/// the picture's shape sample by sample — and Table 143 puts it on the picture's unit square
/// "regardless of whether the samples coincide individually", so the picture's placement is the
/// mask's and the region's share of it is the columns whose centres fall in the region on the
/// mask's *own* 4×4 grid, not the picture's 8×8. The picture is cleared exactly as before, the
/// mask's original bytes are gone from the file, and the picture names the cleared mask.
#[test]
fn a_soft_mask_is_cleared_on_its_own_grid_with_its_picture() {
    let picture = flate_encode(&distinct_samples(), 6).expect("the picture deflates");
    let mask = flate_encode(&soft_mask_samples(), 6).expect("the mask deflates");
    let bytes = masked_page(
        stream_object(
            "/Type /XObject /Subtype /Image /Width 8 /Height 8 /ColorSpace /DeviceGray \
             /BitsPerComponent 8 /SMask 7 0 R /Filter /FlateDecode",
            &picture,
        ),
        stream_object(
            "/Type /XObject /Subtype /Image /Width 4 /Height 4 /ColorSpace /DeviceGray \
             /BitsPerComponent 8 /Filter /FlateDecode",
            &mask,
        ),
    );

    let (report, out) = redact(&bytes);
    assert!(
        report.refused.is_empty(),
        "nothing is refused: {:?}",
        report.refused
    );
    assert!(
        !contains(&out, &mask),
        "the original mask bytes are not left in the file"
    );
    let samples = read_back_samples(&out);
    for row in 0..8usize {
        for col in 0..8usize {
            let want = if col < 4 {
                0
            } else {
                u8::try_from(col * 8 + row + 1).expect("small")
            };
            assert_eq!(
                samples[row * 8 + col],
                want,
                "picture row {row} column {col}"
            );
        }
    }
    assert_soft_mask_cleared(&read_back_mask(&out, "SMask").expect("the soft mask is named"));
    let Some(Origin::Redacted { images, .. }) =
        report.outputs.first().map(|output| output.origin.clone())
    else {
        panic!("the report states a redacted origin");
    };
    assert_eq!(
        images, 1,
        "one picture is counted; its mask travels with it"
    );
}

/// A `DCTDecode` picture carrying a soft mask is cleared, and so is its mask, each on its own grid.
///
/// The picture is decoded **without** its mask — the mask is cleared as an image of its own, so
/// multiplying it into the picture's alpha would hide nothing and lose the mask's resolution — and
/// re-encoded as the opaque 8-bit `DeviceRGB` raster ADR 1133 writes for a colour codec, now naming
/// the cleared mask. The assertions are the picture's colour against its own decode, the mask's
/// samples against the file's, and the alpha a reader derives from the two: zero in the region.
#[test]
fn a_dct_image_carrying_a_soft_mask_is_cleared_with_its_mask() {
    let mask = flate_encode(&soft_mask_samples(), 6).expect("the mask deflates");
    let bytes = masked_page(
        codec_image_object(
            16,
            16,
            "DeviceRGB",
            8,
            "DCTDecode",
            " /SMask 7 0 R",
            DCT_JPEG_16X16,
        ),
        stream_object(
            "/Type /XObject /Subtype /Image /Width 4 /Height 4 /ColorSpace /DeviceGray \
             /BitsPerComponent 8 /Filter /FlateDecode",
            &mask,
        ),
    );
    let original = decode_fixture_rgba(&bytes);

    let (report, out) = redact(&bytes);
    assert!(
        report.refused.is_empty(),
        "nothing is refused: {:?}",
        report.refused
    );
    assert!(
        !contains(&out, DCT_JPEG_16X16),
        "the original DCT stream is gone"
    );
    assert!(!contains(&out, &mask), "the original mask bytes are gone");
    let (width, height, rgba, flate_rgb) = read_back_codec_image(&out);
    assert_eq!((width, height), (16, 16), "the grid survives the re-encode");
    assert!(flate_rgb, "the picture is a FlateDecode DeviceRGB stream");
    for row in 0..16usize {
        for col in 0..16usize {
            let at = (row * 16 + col) * 4;
            if col < 8 {
                assert_eq!(
                    &rgba[at..at + 4],
                    &[0, 0, 0, 0],
                    "row {row} column {col} is gone"
                );
            } else {
                assert_eq!(
                    &rgba[at..at + 4],
                    &original[at..at + 4],
                    "row {row} column {col}"
                );
            }
        }
    }
    assert_soft_mask_cleared(&read_back_mask(&out, "SMask").expect("the soft mask is named"));
}

/// An 8×8 explicit mask, one bit a sample: row `r` is the byte `0x5A ^ r`, so every row differs
/// and each has both painted and unpainted samples on both halves.
fn explicit_mask_rows() -> Vec<u8> {
    (0..8u8).map(|row| 0x5A ^ row).collect()
}

/// A `DCTDecode` picture carrying a §8.9.6.3 explicit mask is cleared, and so is the mask.
///
/// §8.9.6.3: "[t]he base image and the image mask need not have the same resolution ( Width and
/// Height values), but since all images shall be defined on the unit square in user space, their
/// boundaries on the page will coincide". The mask is a one-bit image of its own, so its region
/// bits are cleared to the sample domain's zero on its own 8×8 grid, under the picture's 16×16.
#[test]
fn a_dct_image_carrying_an_explicit_mask_is_cleared_with_its_mask() {
    let rows = explicit_mask_rows();
    let bytes = masked_page(
        codec_image_object(
            16,
            16,
            "DeviceRGB",
            8,
            "DCTDecode",
            " /Mask 7 0 R",
            DCT_JPEG_16X16,
        ),
        stream_object(
            "/Type /XObject /Subtype /Image /Width 8 /Height 8 /ImageMask true",
            &rows,
        ),
    );

    let (report, out) = redact(&bytes);
    assert!(
        report.refused.is_empty(),
        "nothing is refused: {:?}",
        report.refused
    );
    let (_width, _height, rgba, flate_rgb) = read_back_codec_image(&out);
    assert!(flate_rgb, "the picture is a FlateDecode DeviceRGB stream");
    assert_eq!(
        &rgba[0..3],
        &[0, 0, 0],
        "the picture's region is the zero constant"
    );
    let mask = read_back_mask(&out, "Mask").expect("the explicit mask is named");
    for (row, (got, source)) in mask.iter().zip(&rows).enumerate() {
        assert_eq!(
            got & 0xF0,
            0,
            "row {row}: the left four bits are in the region"
        );
        assert_eq!(
            got & 0x0F,
            source & 0x0F,
            "row {row}: the right four bits are intact"
        );
    }
}

/// A 16×16 baseline JPEG in four flat 8×8 quadrants — red over green on the left, blue over yellow
/// on the right — so a colour key that names one quadrant's colour masks part of each half and not
/// the rest. Generated with PIL (quality 95, no chroma subsampling), and every assertion is against
/// this tree's own decode of it rather than against the colours it was made from:
///
/// ```sh
/// python3 -c "from PIL import Image; im = Image.new('RGB', (16, 16)); px = im.load(); \
///   [px.__setitem__((x, y), [[(200,30,30),(30,160,40)],[(29,30,200),(220,200,40)]][x//8][y//8]) \
///    for x in range(16) for y in range(16)]; im.save('q.jpg', quality=95, subsampling=0)"
/// ```
const DCT_JPEG_QUADRANTS: &[u8] = &[
    0xff, 0xd8, 0xff, 0xe0, 0x00, 0x10, 0x4a, 0x46, 0x49, 0x46, 0x00, 0x01, 0x01, 0x00, 0x00, 0x01,
    0x00, 0x01, 0x00, 0x00, 0xff, 0xdb, 0x00, 0x43, 0x00, 0x02, 0x01, 0x01, 0x01, 0x01, 0x01, 0x02,
    0x01, 0x01, 0x01, 0x02, 0x02, 0x02, 0x02, 0x02, 0x04, 0x03, 0x02, 0x02, 0x02, 0x02, 0x05, 0x04,
    0x04, 0x03, 0x04, 0x06, 0x05, 0x06, 0x06, 0x06, 0x05, 0x06, 0x06, 0x06, 0x07, 0x09, 0x08, 0x06,
    0x07, 0x09, 0x07, 0x06, 0x06, 0x08, 0x0b, 0x08, 0x09, 0x0a, 0x0a, 0x0a, 0x0a, 0x0a, 0x06, 0x08,
    0x0b, 0x0c, 0x0b, 0x0a, 0x0c, 0x09, 0x0a, 0x0a, 0x0a, 0xff, 0xdb, 0x00, 0x43, 0x01, 0x02, 0x02,
    0x02, 0x02, 0x02, 0x02, 0x05, 0x03, 0x03, 0x05, 0x0a, 0x07, 0x06, 0x07, 0x0a, 0x0a, 0x0a, 0x0a,
    0x0a, 0x0a, 0x0a, 0x0a, 0x0a, 0x0a, 0x0a, 0x0a, 0x0a, 0x0a, 0x0a, 0x0a, 0x0a, 0x0a, 0x0a, 0x0a,
    0x0a, 0x0a, 0x0a, 0x0a, 0x0a, 0x0a, 0x0a, 0x0a, 0x0a, 0x0a, 0x0a, 0x0a, 0x0a, 0x0a, 0x0a, 0x0a,
    0x0a, 0x0a, 0x0a, 0x0a, 0x0a, 0x0a, 0x0a, 0x0a, 0x0a, 0x0a, 0x0a, 0x0a, 0x0a, 0x0a, 0xff, 0xc0,
    0x00, 0x11, 0x08, 0x00, 0x10, 0x00, 0x10, 0x03, 0x01, 0x11, 0x00, 0x02, 0x11, 0x01, 0x03, 0x11,
    0x01, 0xff, 0xc4, 0x00, 0x1f, 0x00, 0x00, 0x01, 0x05, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09,
    0x0a, 0x0b, 0xff, 0xc4, 0x00, 0xb5, 0x10, 0x00, 0x02, 0x01, 0x03, 0x03, 0x02, 0x04, 0x03, 0x05,
    0x05, 0x04, 0x04, 0x00, 0x00, 0x01, 0x7d, 0x01, 0x02, 0x03, 0x00, 0x04, 0x11, 0x05, 0x12, 0x21,
    0x31, 0x41, 0x06, 0x13, 0x51, 0x61, 0x07, 0x22, 0x71, 0x14, 0x32, 0x81, 0x91, 0xa1, 0x08, 0x23,
    0x42, 0xb1, 0xc1, 0x15, 0x52, 0xd1, 0xf0, 0x24, 0x33, 0x62, 0x72, 0x82, 0x09, 0x0a, 0x16, 0x17,
    0x18, 0x19, 0x1a, 0x25, 0x26, 0x27, 0x28, 0x29, 0x2a, 0x34, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3a,
    0x43, 0x44, 0x45, 0x46, 0x47, 0x48, 0x49, 0x4a, 0x53, 0x54, 0x55, 0x56, 0x57, 0x58, 0x59, 0x5a,
    0x63, 0x64, 0x65, 0x66, 0x67, 0x68, 0x69, 0x6a, 0x73, 0x74, 0x75, 0x76, 0x77, 0x78, 0x79, 0x7a,
    0x83, 0x84, 0x85, 0x86, 0x87, 0x88, 0x89, 0x8a, 0x92, 0x93, 0x94, 0x95, 0x96, 0x97, 0x98, 0x99,
    0x9a, 0xa2, 0xa3, 0xa4, 0xa5, 0xa6, 0xa7, 0xa8, 0xa9, 0xaa, 0xb2, 0xb3, 0xb4, 0xb5, 0xb6, 0xb7,
    0xb8, 0xb9, 0xba, 0xc2, 0xc3, 0xc4, 0xc5, 0xc6, 0xc7, 0xc8, 0xc9, 0xca, 0xd2, 0xd3, 0xd4, 0xd5,
    0xd6, 0xd7, 0xd8, 0xd9, 0xda, 0xe1, 0xe2, 0xe3, 0xe4, 0xe5, 0xe6, 0xe7, 0xe8, 0xe9, 0xea, 0xf1,
    0xf2, 0xf3, 0xf4, 0xf5, 0xf6, 0xf7, 0xf8, 0xf9, 0xfa, 0xff, 0xc4, 0x00, 0x1f, 0x01, 0x00, 0x03,
    0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01,
    0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b, 0xff, 0xc4, 0x00, 0xb5, 0x11, 0x00,
    0x02, 0x01, 0x02, 0x04, 0x04, 0x03, 0x04, 0x07, 0x05, 0x04, 0x04, 0x00, 0x01, 0x02, 0x77, 0x00,
    0x01, 0x02, 0x03, 0x11, 0x04, 0x05, 0x21, 0x31, 0x06, 0x12, 0x41, 0x51, 0x07, 0x61, 0x71, 0x13,
    0x22, 0x32, 0x81, 0x08, 0x14, 0x42, 0x91, 0xa1, 0xb1, 0xc1, 0x09, 0x23, 0x33, 0x52, 0xf0, 0x15,
    0x62, 0x72, 0xd1, 0x0a, 0x16, 0x24, 0x34, 0xe1, 0x25, 0xf1, 0x17, 0x18, 0x19, 0x1a, 0x26, 0x27,
    0x28, 0x29, 0x2a, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3a, 0x43, 0x44, 0x45, 0x46, 0x47, 0x48, 0x49,
    0x4a, 0x53, 0x54, 0x55, 0x56, 0x57, 0x58, 0x59, 0x5a, 0x63, 0x64, 0x65, 0x66, 0x67, 0x68, 0x69,
    0x6a, 0x73, 0x74, 0x75, 0x76, 0x77, 0x78, 0x79, 0x7a, 0x82, 0x83, 0x84, 0x85, 0x86, 0x87, 0x88,
    0x89, 0x8a, 0x92, 0x93, 0x94, 0x95, 0x96, 0x97, 0x98, 0x99, 0x9a, 0xa2, 0xa3, 0xa4, 0xa5, 0xa6,
    0xa7, 0xa8, 0xa9, 0xaa, 0xb2, 0xb3, 0xb4, 0xb5, 0xb6, 0xb7, 0xb8, 0xb9, 0xba, 0xc2, 0xc3, 0xc4,
    0xc5, 0xc6, 0xc7, 0xc8, 0xc9, 0xca, 0xd2, 0xd3, 0xd4, 0xd5, 0xd6, 0xd7, 0xd8, 0xd9, 0xda, 0xe2,
    0xe3, 0xe4, 0xe5, 0xe6, 0xe7, 0xe8, 0xe9, 0xea, 0xf2, 0xf3, 0xf4, 0xf5, 0xf6, 0xf7, 0xf8, 0xf9,
    0xfa, 0xff, 0xda, 0x00, 0x0c, 0x03, 0x01, 0x00, 0x02, 0x11, 0x03, 0x11, 0x00, 0x3f, 0x00, 0xf9,
    0x0e, 0xbf, 0x0b, 0x3f, 0xd5, 0x43, 0xe7, 0xfa, 0xff, 0x00, 0x72, 0x0f, 0xf1, 0xcc, 0xfb, 0xa2,
    0xbf, 0xc1, 0x33, 0xf9, 0x6c, 0xfd, 0x44, 0xaf, 0xe4, 0xb3, 0xfd, 0x38, 0x3f, 0xff, 0xd9,
];

/// A codec picture's colour key is carried with the samples it tests (ADR 1371).
///
/// §8.9.6.4 tests "colour values before decoding with the Decode array", and those are the
/// samples Table 87 says a `DCTDecode` filter delivers — "a RunLengthDecode or DCTDecode filter
/// shall always deliver 8-bit samples" — which the redaction writes back unchanged outside the
/// region. So the ranges still test the integers they were written against, and the output states
/// them as the file did: "[s]amples in the image that fall within this range shall not be painted"
/// holds sample for sample. The key is chosen from the filter's own output — a range around one
/// sample of the right half — so it masks some places there and paints others, and the assertion
/// is the drawn alpha against the source's own. [`DCT_JPEG_QUADRANTS`]'s right half is blue over
/// yellow, and the key is a range around a blue sample.
#[expect(
    clippy::doc_markdown,
    reason = "the comment quotes the standard verbatim, and a quotation is not marked up"
)]
#[test]
fn a_codec_image_with_a_colour_key_is_carried_with_its_samples() {
    let plain = masked_page(
        codec_image_object(16, 16, "DeviceRGB", 8, "DCTDecode", "", DCT_JPEG_QUADRANTS),
        b"null".to_vec(),
    );
    let colours = decode_fixture_rgba(&plain);
    let at = (3 * 16 + 12) * 4;
    let range = |channel: usize| {
        let value = i32::from(colours[at + channel]);
        ((value - 6).max(0), (value + 6).min(255))
    };
    let ranges = [range(0), range(1), range(2)];
    let key = format!(
        " /Mask [{} {} {} {} {} {}]",
        ranges[0].0, ranges[0].1, ranges[1].0, ranges[1].1, ranges[2].0, ranges[2].1
    );
    let bytes = masked_page(
        codec_image_object(
            16,
            16,
            "DeviceRGB",
            8,
            "DCTDecode",
            &key,
            DCT_JPEG_QUADRANTS,
        ),
        b"null".to_vec(),
    );
    let keyed = decode_fixture_rgba(&bytes);
    let right = |rgba: &[u8], alpha: u8| {
        (0..16usize)
            .flat_map(|row| (8..16usize).map(move |col| (row * 16 + col) * 4 + 3))
            .filter(|at| rgba[*at] == alpha)
            .count()
    };
    assert!(
        right(&keyed, 0) > 0 && right(&keyed, 255) > 0,
        "the key masks some of the right half and paints the rest, so carrying it is tested"
    );

    let (report, out) = redact(&bytes);
    assert!(
        report.refused.is_empty(),
        "the key is carried, so nothing is refused: {:?}",
        report.refused
    );
    let stated: Vec<f64> = ranges
        .iter()
        .flat_map(|(low, high)| [f64::from(*low), f64::from(*high)])
        .collect();
    assert_eq!(
        image_numbers(&out, "Mask"),
        Some(stated),
        "the ranges are carried as the file stated them"
    );
    let (_, _, rgba, flate_rgb) = read_back_codec_image(&out);
    assert!(
        flate_rgb,
        "the picture is its own DeviceRGB samples under FlateDecode"
    );
    for row in 0..16usize {
        for col in 0..16usize {
            let at = (row * 16 + col) * 4;
            if col < 8 {
                assert_eq!(
                    &rgba[at..at + 4],
                    &[0, 0, 0, 255],
                    "row {row} column {col}: the zero sample, which no range here includes"
                );
            } else {
                assert_eq!(
                    rgba[at + 3],
                    keyed[at + 3],
                    "row {row} column {col}: masked exactly where the key masked"
                );
                if keyed[at + 3] == 255 {
                    assert_eq!(
                        &rgba[at..at + 3],
                        &colours[at..at + 3],
                        "row {row} column {col}"
                    );
                }
            }
        }
    }
}

/// A 16×16 `DeviceGray` soft mask for a pre-blended picture: every sample distinct and non-zero.
fn matte_mask_samples() -> Vec<u8> {
    (0..=255u8).map(|index| index | 1).collect()
}

/// A picture pre-blended with its soft mask's `/Matte` is cleared to the matte (ADR 1333).
///
/// §11.6.5.2's pre-blending is `c′ = m + α × (c − m)`, and the cleared soft mask states α = 0 over
/// the region, where the formula gives `c′ = m` — so the picture's cleared samples are the matte
/// colour, and the region holds pre-blended data the formula could have produced rather than a
/// zero it could not. Table 143 puts a matted mask on its picture's grid ("[i]f a Matte entry …
/// is present, shall be the same as the Width value of the parent image"), so the two clears
/// cover the same samples. The `DCTDecode` picture is `DeviceRGB`, which its eight-bit re-encode
/// keeps component for component, so the matte `[0.2 0.6 1]` becomes the samples 51, 153, 255
/// by §8.9.5.2's default map and the mask carries its `/Matte` unchanged.
#[test]
fn a_codec_picture_pre_blended_with_a_matte_is_cleared_to_the_matte() {
    let mask = flate_encode(&matte_mask_samples(), 6).expect("the mask deflates");
    let bytes = masked_page(
        codec_image_object(
            16,
            16,
            "DeviceRGB",
            8,
            "DCTDecode",
            " /SMask 7 0 R",
            DCT_JPEG_16X16,
        ),
        stream_object(
            "/Type /XObject /Subtype /Image /Width 16 /Height 16 /ColorSpace /DeviceGray \
             /BitsPerComponent 8 /Matte [0.2 0.6 1] /Filter /FlateDecode",
            &mask,
        ),
    );
    let colours = decode_fixture_rgba(&masked_page(
        codec_image_object(16, 16, "DeviceRGB", 8, "DCTDecode", "", DCT_JPEG_16X16),
        b"null".to_vec(),
    ));

    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "cleared: {:?}", report.refused);
    let picture = read_back_samples(&out);
    for row in 0..16usize {
        for col in 0..16usize {
            let at = (row * 16 + col) * 3;
            let want: [u8; 3] = if col < 8 {
                [51, 153, 255]
            } else {
                let from = (row * 16 + col) * 4;
                [colours[from], colours[from + 1], colours[from + 2]]
            };
            assert_eq!(
                &picture[at..at + 3],
                &want,
                "picture row {row} column {col}"
            );
        }
    }
    let cleared = read_back_mask(&out, "SMask").expect("the soft mask is named");
    let source = matte_mask_samples();
    for row in 0..16usize {
        for col in 0..16usize {
            let want = if col < 8 { 0 } else { source[row * 16 + col] };
            assert_eq!(cleared[row * 16 + col], want, "mask row {row} column {col}");
        }
    }
    let document = Document::open_with_limits(out.clone(), Limits::DEFAULT).expect("it opens");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let picture = document.resolve(
        document
            .get_key(&page.resources, "XObject")
            .as_dict()
            .and_then(|dict| dict.get("Im1"))
            .expect("/Im1"),
    );
    let mask = document.get_key(&picture.as_stream().expect("a stream").dict, "SMask");
    let matte: Vec<f64> = document
        .get_key(&mask.as_stream().expect("a stream").dict, "Matte")
        .as_array()
        .expect("the matte is carried")
        .iter()
        .filter_map(Object::as_number)
        .collect();
    assert_eq!(
        matte,
        vec![0.2, 0.6, 1.0],
        "a DeviceRGB picture keeps its matte as stated"
    );
}

/// A `JPXDecode` picture pre-blended with a matte is cleared to the matte in its own samples.
///
/// The picture is written as its own grey samples ([`jpx_page`]'s `DeviceGray`), so the matte 0.5
/// is carried into them by §8.9.5.2's default map run backwards — 127.5, the nearest sample 128 —
/// and the mask's `/Matte` is carried unchanged, both images still in the picture's own space.
#[test]
fn a_jpx_picture_pre_blended_with_a_matte_is_cleared_to_the_matte() {
    pdf_sandbox::set_isolation(pdf_sandbox::Isolation::InProcess);
    let mask_samples: Vec<u8> = (1..=64u8).collect();
    let mask = flate_encode(&mask_samples, 6).expect("the mask deflates");
    let mut bytes_objects = Vec::new();
    let mut image = format!(
        "<< /Type /XObject /Subtype /Image /Width 8 /Height 8 /ColorSpace /DeviceGray \
         /Filter /JPXDecode /SMask 7 0 R /Length {} >>\nstream\n",
        JPX_ONE_COMPONENT.len()
    )
    .into_bytes();
    image.extend_from_slice(JPX_ONE_COMPONENT);
    image.extend_from_slice(b"\nendstream");
    bytes_objects.push(image);
    let bytes = masked_page(
        bytes_objects.remove(0),
        stream_object(
            "/Type /XObject /Subtype /Image /Width 8 /Height 8 /ColorSpace /DeviceGray \
             /BitsPerComponent 8 /Matte [0.5] /Filter /FlateDecode",
            &mask,
        ),
    );

    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "cleared: {:?}", report.refused);
    let picture = read_back_samples(&out);
    for row in 0..8usize {
        for col in 0..8usize {
            let want = if col < 4 { 128 } else { JPX_SAMPLE };
            assert_eq!(
                picture[row * 8 + col],
                want,
                "picture row {row} column {col}"
            );
        }
    }
    let cleared = read_back_mask(&out, "SMask").expect("the soft mask is named");
    for row in 0..8usize {
        for col in 0..8usize {
            let want = if col < 4 {
                0
            } else {
                mask_samples[row * 8 + col]
            };
            assert_eq!(cleared[row * 8 + col], want, "mask row {row} column {col}");
        }
    }
}

/// A 16×16 baseline `DCTDecode` frame of **one** component, left half 60 and right half 190,
/// generated with PIL (quality 95); every assertion is against this tree's own filter output of
/// it, never against the values it was made from:
///
/// ```sh
/// python3 -c "from PIL import Image; im = Image.new('L', (16, 16)); px = im.load(); \
///   [px.__setitem__((x, y), 60 if x < 8 else 190) for x in range(16) for y in range(16)]; \
///   im.save('g.jpg', quality=95)"
/// ```
const DCT_JPEG_GREY_16X16: &[u8] = &[
    0xff, 0xd8, 0xff, 0xe0, 0x00, 0x10, 0x4a, 0x46, 0x49, 0x46, 0x00, 0x01, 0x01, 0x00, 0x00, 0x01,
    0x00, 0x01, 0x00, 0x00, 0xff, 0xdb, 0x00, 0x43, 0x00, 0x02, 0x01, 0x01, 0x01, 0x01, 0x01, 0x02,
    0x01, 0x01, 0x01, 0x02, 0x02, 0x02, 0x02, 0x02, 0x04, 0x03, 0x02, 0x02, 0x02, 0x02, 0x05, 0x04,
    0x04, 0x03, 0x04, 0x06, 0x05, 0x06, 0x06, 0x06, 0x05, 0x06, 0x06, 0x06, 0x07, 0x09, 0x08, 0x06,
    0x07, 0x09, 0x07, 0x06, 0x06, 0x08, 0x0b, 0x08, 0x09, 0x0a, 0x0a, 0x0a, 0x0a, 0x0a, 0x06, 0x08,
    0x0b, 0x0c, 0x0b, 0x0a, 0x0c, 0x09, 0x0a, 0x0a, 0x0a, 0xff, 0xc0, 0x00, 0x0b, 0x08, 0x00, 0x10,
    0x00, 0x10, 0x01, 0x01, 0x11, 0x00, 0xff, 0xc4, 0x00, 0x1f, 0x00, 0x00, 0x01, 0x05, 0x01, 0x01,
    0x01, 0x01, 0x01, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x02, 0x03, 0x04,
    0x05, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b, 0xff, 0xc4, 0x00, 0xb5, 0x10, 0x00, 0x02, 0x01, 0x03,
    0x03, 0x02, 0x04, 0x03, 0x05, 0x05, 0x04, 0x04, 0x00, 0x00, 0x01, 0x7d, 0x01, 0x02, 0x03, 0x00,
    0x04, 0x11, 0x05, 0x12, 0x21, 0x31, 0x41, 0x06, 0x13, 0x51, 0x61, 0x07, 0x22, 0x71, 0x14, 0x32,
    0x81, 0x91, 0xa1, 0x08, 0x23, 0x42, 0xb1, 0xc1, 0x15, 0x52, 0xd1, 0xf0, 0x24, 0x33, 0x62, 0x72,
    0x82, 0x09, 0x0a, 0x16, 0x17, 0x18, 0x19, 0x1a, 0x25, 0x26, 0x27, 0x28, 0x29, 0x2a, 0x34, 0x35,
    0x36, 0x37, 0x38, 0x39, 0x3a, 0x43, 0x44, 0x45, 0x46, 0x47, 0x48, 0x49, 0x4a, 0x53, 0x54, 0x55,
    0x56, 0x57, 0x58, 0x59, 0x5a, 0x63, 0x64, 0x65, 0x66, 0x67, 0x68, 0x69, 0x6a, 0x73, 0x74, 0x75,
    0x76, 0x77, 0x78, 0x79, 0x7a, 0x83, 0x84, 0x85, 0x86, 0x87, 0x88, 0x89, 0x8a, 0x92, 0x93, 0x94,
    0x95, 0x96, 0x97, 0x98, 0x99, 0x9a, 0xa2, 0xa3, 0xa4, 0xa5, 0xa6, 0xa7, 0xa8, 0xa9, 0xaa, 0xb2,
    0xb3, 0xb4, 0xb5, 0xb6, 0xb7, 0xb8, 0xb9, 0xba, 0xc2, 0xc3, 0xc4, 0xc5, 0xc6, 0xc7, 0xc8, 0xc9,
    0xca, 0xd2, 0xd3, 0xd4, 0xd5, 0xd6, 0xd7, 0xd8, 0xd9, 0xda, 0xe1, 0xe2, 0xe3, 0xe4, 0xe5, 0xe6,
    0xe7, 0xe8, 0xe9, 0xea, 0xf1, 0xf2, 0xf3, 0xf4, 0xf5, 0xf6, 0xf7, 0xf8, 0xf9, 0xfa, 0xff, 0xda,
    0x00, 0x08, 0x01, 0x01, 0x00, 0x00, 0x3f, 0x00, 0xfc, 0xef, 0xaf, 0xe8, 0x22, 0xbf, 0x9f, 0x7a,
    0xfe, 0x82, 0x2b, 0xff, 0xd9,
];

/// A 16×16 baseline `DCTDecode` frame of **four** components, left half one CMYK colour and right
/// half another, generated the same way (`Image.new('CMYK', …)`, quality 95); PIL writes Adobe's
/// APP14 marker with transform 0, and the assertions are against this tree's filter output.
const DCT_JPEG_CMYK_16X16: &[u8] = &[
    0xff, 0xd8, 0xff, 0xee, 0x00, 0x0e, 0x41, 0x64, 0x6f, 0x62, 0x65, 0x00, 0x64, 0x00, 0x00, 0x00,
    0x00, 0x00, 0xff, 0xdb, 0x00, 0x43, 0x00, 0x02, 0x01, 0x01, 0x01, 0x01, 0x01, 0x02, 0x01, 0x01,
    0x01, 0x02, 0x02, 0x02, 0x02, 0x02, 0x04, 0x03, 0x02, 0x02, 0x02, 0x02, 0x05, 0x04, 0x04, 0x03,
    0x04, 0x06, 0x05, 0x06, 0x06, 0x06, 0x05, 0x06, 0x06, 0x06, 0x07, 0x09, 0x08, 0x06, 0x07, 0x09,
    0x07, 0x06, 0x06, 0x08, 0x0b, 0x08, 0x09, 0x0a, 0x0a, 0x0a, 0x0a, 0x0a, 0x06, 0x08, 0x0b, 0x0c,
    0x0b, 0x0a, 0x0c, 0x09, 0x0a, 0x0a, 0x0a, 0xff, 0xc0, 0x00, 0x14, 0x08, 0x00, 0x10, 0x00, 0x10,
    0x04, 0x43, 0x11, 0x00, 0x4d, 0x11, 0x00, 0x59, 0x11, 0x00, 0x4b, 0x11, 0x00, 0xff, 0xc4, 0x00,
    0x1f, 0x00, 0x00, 0x01, 0x05, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b, 0xff, 0xc4,
    0x00, 0xb5, 0x10, 0x00, 0x02, 0x01, 0x03, 0x03, 0x02, 0x04, 0x03, 0x05, 0x05, 0x04, 0x04, 0x00,
    0x00, 0x01, 0x7d, 0x01, 0x02, 0x03, 0x00, 0x04, 0x11, 0x05, 0x12, 0x21, 0x31, 0x41, 0x06, 0x13,
    0x51, 0x61, 0x07, 0x22, 0x71, 0x14, 0x32, 0x81, 0x91, 0xa1, 0x08, 0x23, 0x42, 0xb1, 0xc1, 0x15,
    0x52, 0xd1, 0xf0, 0x24, 0x33, 0x62, 0x72, 0x82, 0x09, 0x0a, 0x16, 0x17, 0x18, 0x19, 0x1a, 0x25,
    0x26, 0x27, 0x28, 0x29, 0x2a, 0x34, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3a, 0x43, 0x44, 0x45, 0x46,
    0x47, 0x48, 0x49, 0x4a, 0x53, 0x54, 0x55, 0x56, 0x57, 0x58, 0x59, 0x5a, 0x63, 0x64, 0x65, 0x66,
    0x67, 0x68, 0x69, 0x6a, 0x73, 0x74, 0x75, 0x76, 0x77, 0x78, 0x79, 0x7a, 0x83, 0x84, 0x85, 0x86,
    0x87, 0x88, 0x89, 0x8a, 0x92, 0x93, 0x94, 0x95, 0x96, 0x97, 0x98, 0x99, 0x9a, 0xa2, 0xa3, 0xa4,
    0xa5, 0xa6, 0xa7, 0xa8, 0xa9, 0xaa, 0xb2, 0xb3, 0xb4, 0xb5, 0xb6, 0xb7, 0xb8, 0xb9, 0xba, 0xc2,
    0xc3, 0xc4, 0xc5, 0xc6, 0xc7, 0xc8, 0xc9, 0xca, 0xd2, 0xd3, 0xd4, 0xd5, 0xd6, 0xd7, 0xd8, 0xd9,
    0xda, 0xe1, 0xe2, 0xe3, 0xe4, 0xe5, 0xe6, 0xe7, 0xe8, 0xe9, 0xea, 0xf1, 0xf2, 0xf3, 0xf4, 0xf5,
    0xf6, 0xf7, 0xf8, 0xf9, 0xfa, 0xff, 0xda, 0x00, 0x0e, 0x04, 0x43, 0x00, 0x4d, 0x00, 0x59, 0x00,
    0x4b, 0x00, 0x00, 0x3f, 0x00, 0xfc, 0xdb, 0xaf, 0xd8, 0x4a, 0xfa, 0x52, 0xbf, 0x75, 0x2b, 0xfa,
    0xd0, 0xaf, 0xe6, 0x9e, 0xbe, 0xc8, 0xaf, 0x83, 0xeb, 0xf9, 0x2f, 0xaf, 0xe9, 0x62, 0xbe, 0x37,
    0xaf, 0xbc, 0x2b, 0xfa, 0xd0, 0xaf, 0xe6, 0x9e, 0xbe, 0xc8, 0xaf, 0x83, 0xeb, 0xff, 0xd9,
];

/// A page drawing `picture` (object 6) over [50,150]², its left half redacted, pre-blended with a
/// 16×16 `DeviceGray` soft mask (object 7) stating `/Matte matte`; `extras` are numbered from 8.
fn matted_page(picture: Vec<u8>, matte: &str, extras: Vec<Vec<u8>>) -> Vec<u8> {
    matted_page_under(
        picture,
        matte,
        extras,
        b"<< /Type /Annot /Subtype /Redact /Rect [50 50 100 150] \
          /QuadPoints [50 150 100 150 100 50 50 50] >>",
    )
}

/// [`matted_page`] under the redaction annotation `annotation`.
fn matted_page_under(
    picture: Vec<u8>,
    matte: &str,
    extras: Vec<Vec<u8>>,
    annotation: &[u8],
) -> Vec<u8> {
    let mask = flate_encode(&matte_mask_samples(), 6).expect("the mask deflates");
    let mut objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << /XObject << /Im1 6 \
          0 R >> >> /Contents 4 0 R /Annots [5 0 R] >>"
            .to_vec(),
        b"<< /Length 33 >>\nstream\nq 100 0 0 100 50 50 cm /Im1 Do Q\nendstream".to_vec(),
        annotation.to_vec(),
        picture,
        stream_object(
            &format!(
                "/Type /XObject /Subtype /Image /Width 16 /Height 16 /ColorSpace /DeviceGray \
                 /BitsPerComponent 8 /Matte {matte} /Filter /FlateDecode"
            ),
            &mask,
        ),
    ];
    objects.extend(extras);
    assemble_bytes(&objects)
}

/// A `DCTDecode` picture in `space`, naming object 7 as its soft mask.
fn dct_picture(space: &str, jpeg: &[u8]) -> Vec<u8> {
    stream_object(
        &format!(
            "/Type /XObject /Subtype /Image /Width 16 /Height 16 /ColorSpace {space} \
             /BitsPerComponent 8 /Filter /DCTDecode /SMask 7 0 R"
        ),
        jpeg,
    )
}

/// The samples the source's `/Im1` filter delivers, which the redaction is to carry outside the
/// region: this tree's own reading of the fixture ([`pdf_model::image::filter_samples`]).
fn filter_output(bytes: &[u8]) -> Vec<u8> {
    pdf_sandbox::set_isolation(pdf_sandbox::Isolation::InProcess);
    let document = Document::open_with_limits(bytes.to_vec(), Limits::DEFAULT).expect("it opens");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let image = document.resolve(
        document
            .get_key(&page.resources, "XObject")
            .as_dict()
            .and_then(|dict| dict.get("Im1"))
            .expect("/Im1"),
    );
    pdf_model::image::filter_samples(&document, image.as_stream().expect("a stream"))
        .expect("the fixture's filter runs")
        .data
}

/// The `/Matte` the output's `/Im1` soft mask states.
fn stated_matte(out: &[u8]) -> Vec<f64> {
    let document = Document::open_with_limits(out.to_vec(), Limits::DEFAULT).expect("it opens");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let picture = document.resolve(
        document
            .get_key(&page.resources, "XObject")
            .as_dict()
            .and_then(|dict| dict.get("Im1"))
            .expect("/Im1"),
    );
    let mask = document.get_key(&picture.as_stream().expect("a stream").dict, "SMask");
    document
        .get_key(&mask.as_stream().expect("a stream").dict, "Matte")
        .as_array()
        .expect("the matte is carried")
        .iter()
        .filter_map(Object::as_number)
        .collect()
}

/// Redacts an eight-bit codec picture pre-blended with `matte` and asserts what Table 144 and
/// Table 87 together fix: the region's samples are the matte in the picture's own components,
/// `cleared`, every sample outside it is the filter's own, the output is the picture's own
/// colour space under `FlateDecode`, and the soft mask states the matte as the file did.
fn assert_cleared_to_the_matte(bytes: &[u8], space: &str, cleared: &[u8], matte: &[f64]) {
    let source = filter_output(bytes);
    let components = cleared.len();
    assert_eq!(
        source.len(),
        16 * 16 * components,
        "the fixture's filter output"
    );
    let (report, out) = redact(bytes);
    assert!(report.refused.is_empty(), "cleared: {:?}", report.refused);
    let (filter, written_space, bits) = image_entries(&out);
    assert_eq!(
        (filter.as_str(), written_space.as_str(), bits),
        ("FlateDecode", space, 8),
        "the picture is written in its own colour space at the filter's depth"
    );
    let picture = read_back_samples(&out);
    assert_eq!(
        picture.len(),
        source.len(),
        "the grid and components survive"
    );
    let mut outside_differs = false;
    for row in 0..16usize {
        for col in 0..16usize {
            let at = (row * 16 + col) * components;
            if col < 8 {
                assert_eq!(
                    &picture[at..at + components],
                    cleared,
                    "row {row} column {col}"
                );
                outside_differs |= source[at..at + components] != *cleared;
            } else {
                assert_eq!(
                    &picture[at..at + components],
                    &source[at..at + components],
                    "row {row} column {col} is the filter's own sample"
                );
            }
        }
    }
    assert!(
        outside_differs,
        "the region held samples other than the matte, so clearing changed them"
    );
    assert_eq!(stated_matte(&out), matte, "the matte is carried as stated");
}

/// A `CalRGB` picture pre-blended with a matte is cleared to the matte in its own space (ADR 1371).
///
/// Table 144: the `/Matte` array's numbers "shall be valid colour components in that colour space",
/// the colour space being the parent image's. The `DCTDecode` filter delivers the picture's own
/// `CalRGB` components (Table 87: "a RunLengthDecode or DCTDecode filter shall always deliver
/// 8-bit samples"), and they are what is written back, so §11.6.5.2's `c′ = m + α × (c − m)` at
/// the cleared mask's α = 0 is `m` in those components: `[0.2 0.6 1]` is 51, 153 and 255 by
/// §8.9.5.2's default map, and the matte is carried as the file stated it.
#[expect(
    clippy::doc_markdown,
    reason = "the comment quotes the standard verbatim, and a quotation is not marked up"
)]
#[test]
fn a_calrgb_picture_pre_blended_with_a_matte_is_cleared_to_it_in_its_own_space() {
    let bytes = matted_page(
        dct_picture(
            "[/CalRGB << /WhitePoint [0.9505 1 1.089] /Gamma [2.2 2.2 2.2] >>]",
            DCT_JPEG_16X16,
        ),
        "[0.2 0.6 1]",
        Vec::new(),
    );
    assert_cleared_to_the_matte(&bytes, "CalRGB", &[51, 153, 255], &[0.2, 0.6, 1.0]);
}

/// An `ICCBased` picture of three components keeps its matte the same way: the profile says what
/// the components mean, and nothing about the components changes (ADR 1371). The profile stream
/// here is a placeholder whose `/Alternate` a reader falls back to, because nothing in the removal
/// reads a profile — the components are carried, never converted.
#[test]
fn an_icc_based_picture_pre_blended_with_a_matte_is_cleared_to_it_in_its_own_space() {
    let bytes = matted_page(
        dct_picture("[/ICCBased 8 0 R]", DCT_JPEG_16X16),
        "[0.2 0.6 1]",
        vec![stream_object(
            "/N 3 /Alternate /DeviceRGB",
            b"not a profile",
        )],
    );
    assert_cleared_to_the_matte(&bytes, "ICCBased", &[51, 153, 255], &[0.2, 0.6, 1.0]);
}

/// A `DeviceCMYK` picture of four `DCTDecode` components is cleared to its four-component matte:
/// `[0.1 0.2 0.3 0.4]` is 26, 51, 77 and 102, the nearest samples §8.9.5.2's map run backwards
/// gives (ADR 1371).
#[test]
fn a_cmyk_picture_pre_blended_with_a_matte_is_cleared_to_it_in_its_own_space() {
    let bytes = matted_page(
        dct_picture("/DeviceCMYK", DCT_JPEG_CMYK_16X16),
        "[0.1 0.2 0.3 0.4]",
        Vec::new(),
    );
    assert_cleared_to_the_matte(
        &bytes,
        "DeviceCMYK",
        &[26, 51, 77, 102],
        &[0.1, 0.2, 0.3, 0.4],
    );
}

/// A `Separation` picture of one `DCTDecode` component is cleared to its one-component matte:
/// `[0.5]` is 127.5 by the map run backwards, and the nearest sample is 128 (ADR 1371).
#[test]
fn a_separation_picture_pre_blended_with_a_matte_is_cleared_to_it_in_its_own_space() {
    let bytes = matted_page(
        dct_picture(
            "[/Separation /Spot /DeviceGray << /FunctionType 2 /Domain [0 1] /C0 [1] /C1 [0] \
             /N 1 >>]",
            DCT_JPEG_GREY_16X16,
        ),
        "[0.5]",
        Vec::new(),
    );
    assert_cleared_to_the_matte(&bytes, "Separation", &[128], &[0.5]);
}

/// A bilevel picture's matte is one component at one bit (ADR 1371).
///
/// Table 87: "a CCITTFaxDecode or JBIG2Decode filter shall always deliver 1-bit samples", so the
/// picture is written back as those bits and its `DeviceGray` matte `[1]` is the sample 1 — white
/// — across the region, which here is the right half, where the source is black. The matte is
/// carried as stated.
#[expect(
    clippy::doc_markdown,
    reason = "the comment quotes the standard verbatim, and a quotation is not marked up"
)]
#[test]
fn a_bilevel_picture_pre_blended_with_a_matte_is_cleared_to_it_at_one_bit() {
    let bytes = matted_page_under(
        stream_object(
            "/Type /XObject /Subtype /Image /Width 16 /Height 16 /ColorSpace /DeviceGray \
             /BitsPerComponent 1 /Filter /CCITTFaxDecode \
             /DecodeParms << /K -1 /Columns 16 /Rows 16 >> /SMask 7 0 R",
            CCITT_G4_16X16,
        ),
        "[1]",
        Vec::new(),
        b"<< /Type /Annot /Subtype /Redact /Rect [100 50 150 150] \
          /QuadPoints [100 150 150 150 150 50 100 50] >>",
    );
    let source = filter_output(&bytes);
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "cleared: {:?}", report.refused);
    assert_eq!(
        image_entries(&out),
        ("FlateDecode".to_owned(), "DeviceGray".to_owned(), 1),
        "the picture is its own one-bit samples"
    );
    let picture = read_back_samples(&out);
    assert_eq!(picture.len(), 32, "two bytes a row, sixteen rows");
    for row in 0..16usize {
        assert_eq!(
            picture[row * 2 + 1],
            0xFF,
            "row {row}: the region is the matte's one bits"
        );
        assert_eq!(
            picture[row * 2],
            source[row * 2],
            "row {row}: the rest is intact"
        );
        assert_ne!(
            source[row * 2 + 1],
            0xFF,
            "row {row}: the source's right half was not white"
        );
    }
    assert_eq!(
        stated_matte(&out),
        vec![1.0],
        "the matte is carried as stated"
    );
}

/// A codec picture whose colour space takes another number of components than its filter
/// delivers refuses the page by name: §7.4.8 puts a JPEG's components in the encoded data and
/// Table 87's `/ColorSpace` is what interprets them, so a file where the two disagree states no
/// one image the removal could carry (ADR 1371).
#[test]
fn a_codec_picture_whose_space_disagrees_with_its_filter_refuses_the_page() {
    let bytes = masked_page(
        codec_image_object(16, 16, "DeviceGray", 8, "DCTDecode", "", DCT_JPEG_16X16),
        b"null".to_vec(),
    );
    let (report, _out) = redact(&bytes);
    let refused = report
        .refused
        .iter()
        .find(|declined| declined.page == Some(1))
        .expect("the page is refused");
    assert!(
        refused.detail.contains("§8.9.5.1") && refused.detail.contains("component"),
        "the refusal names the disagreement: {}",
        refused.detail
    );
}

/// An image mask behind `DCTDecode` refuses the page by name: Table 87 gives an image mask one
/// bit a sample and says a `DCTDecode` filter "shall always deliver 8-bit samples" (ADR 1371).
#[test]
fn an_image_mask_behind_dct_refuses_the_page() {
    let bytes = masked_page(
        stream_object(
            "/Type /XObject /Subtype /Image /Width 16 /Height 16 /ImageMask true \
             /Filter /DCTDecode",
            DCT_JPEG_GREY_16X16,
        ),
        b"null".to_vec(),
    );
    let (report, _out) = redact(&bytes);
    let refused = report
        .refused
        .iter()
        .find(|declined| declined.page == Some(1))
        .expect("the page is refused");
    assert!(
        refused.detail.contains("Table 87") && refused.detail.contains("image mask"),
        "the refusal names the clause: {}",
        refused.detail
    );
}

/// An 8×8 `JPXDecode` codestream of **one-bit** samples, `(r + c) mod 3 == 0` set, lossless:
///
/// ```sh
/// python3 -c "open('bits.raw','wb').write(bytes(int((r + c) % 3 == 0) \
///   for r in range(8) for c in range(8)))"
/// opj_compress -i bits.raw -o bits.j2k -F 8,8,1,1,u -n 1 -r 1
/// ```
const JPX_ONE_BIT_STENCIL: &[u8] = &[
    0xff, 0x4f, 0xff, 0x51, 0x00, 0x29, 0x00, 0x00, 0x00, 0x00, 0x00, 0x08, 0x00, 0x00, 0x00, 0x08,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x08, 0x00, 0x00, 0x00, 0x08,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x01, 0x01, 0xff, 0x52, 0x00,
    0x0c, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x04, 0x04, 0x00, 0x01, 0xff, 0x5c, 0x00, 0x04, 0x40,
    0x08, 0xff, 0x64, 0x00, 0x25, 0x00, 0x01, 0x43, 0x72, 0x65, 0x61, 0x74, 0x65, 0x64, 0x20, 0x62,
    0x79, 0x20, 0x4f, 0x70, 0x65, 0x6e, 0x4a, 0x50, 0x45, 0x47, 0x20, 0x76, 0x65, 0x72, 0x73, 0x69,
    0x6f, 0x6e, 0x20, 0x32, 0x2e, 0x35, 0x2e, 0x34, 0xff, 0x90, 0x00, 0x0a, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x1a, 0x00, 0x01, 0xff, 0x93, 0xd5, 0x40, 0x0b, 0x76, 0x0e, 0xa6, 0x12, 0xb5, 0xb3, 0xf4,
    0x5d, 0xdf, 0xff, 0xd9,
];

/// A `JPXDecode` image mask is cleared on its own one-bit samples (ADR 1371).
///
/// §7.4.9: "If ImageMask is true , the JPEG 2000 data shall provide a single colour channel with
/// 1-bit samples". Those are the stencil's samples, so they are packed as §8.9.5.2 lays out one-bit
/// samples, cleared, and written with the dictionary carried: still an image mask, one bit a
/// sample, every bit outside the region the codestream's own.
#[expect(
    clippy::doc_markdown,
    reason = "the comment quotes the standard verbatim, and a quotation is not marked up"
)]
#[test]
fn a_jpx_image_mask_is_cleared_on_its_own_one_bit_samples() {
    pdf_sandbox::set_isolation(pdf_sandbox::Isolation::InProcess);
    let bytes = masked_page(
        stream_object(
            "/Type /XObject /Subtype /Image /Width 8 /Height 8 /ImageMask true \
             /Filter /JPXDecode",
            JPX_ONE_BIT_STENCIL,
        ),
        b"null".to_vec(),
    );
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "cleared: {:?}", report.refused);
    assert!(
        !contains(&out, JPX_ONE_BIT_STENCIL),
        "the codestream is not left in the file"
    );
    let rows = read_back_samples(&out);
    assert_eq!(rows.len(), 8, "one byte a row of eight one-bit samples");
    for (row, byte) in rows.iter().enumerate() {
        let source = (0..8usize).fold(0u8, |bits, col| {
            if (row + col) % 3 == 0 {
                bits | (0x80 >> col)
            } else {
                bits
            }
        });
        assert_eq!(byte & 0xF0, 0, "row {row}: the left four bits are cleared");
        assert_eq!(
            byte & 0x0F,
            source & 0x0F,
            "row {row}: the right four are the codestream's"
        );
    }
    assert_eq!(
        image_entries(&out).2,
        1,
        "an image mask's samples are one bit (Table 87)"
    );
}

/// An 8×8 `JPXDecode` codestream of three components whose depths disagree: **12, 16 and 12**
/// bits. `opj_compress` writes one depth for every component, so it was encoded at twelve bits
/// with no multiple-component transform and the second component's `Ssiz` byte (offset 45) set
/// from 11 to 15 afterwards. A reversible single-level codestream's coefficients are the samples
/// less the DC level shift, `2^(p−1)`, so the patched component decodes to its twelve-bit samples
/// plus `2^15 − 2^11` = 30720 — the codestream a sixteen-bit encoder of those samples writes, as
/// `opj_decompress` reads it back:
///
/// ```sh
/// python3 -c "import struct; open('m.raw','wb').write(b''.join(struct.pack('>H', f(r, c)) \
///   for f in (lambda r, c: 100 + 200*r + 7*c, lambda r, c: 3000 - 150*r + 11*c, \
///   lambda r, c: 9*r + 50*c + 1) for r in range(8) for c in range(8)))"
/// opj_compress -i m.raw -o m.j2k -F 8,8,3,12,u -n 1 -r 1 -mct 0
/// python3 -c "d = bytearray(open('m.j2k','rb').read()); d[45] = 0x0f; \
///   open('m16.j2k','wb').write(d)"
/// ```
const JPX_TWELVE_SIXTEEN_TWELVE: &[u8] = &[
    0xff, 0x4f, 0xff, 0x51, 0x00, 0x2f, 0x00, 0x00, 0x00, 0x00, 0x00, 0x08, 0x00, 0x00, 0x00, 0x08,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x08, 0x00, 0x00, 0x00, 0x08,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x03, 0x0b, 0x01, 0x01, 0x0f, 0x01, 0x01,
    0x0b, 0x01, 0x01, 0xff, 0x52, 0x00, 0x0c, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x04, 0x04, 0x00,
    0x01, 0xff, 0x5c, 0x00, 0x04, 0x40, 0x60, 0xff, 0x64, 0x00, 0x25, 0x00, 0x01, 0x43, 0x72, 0x65,
    0x61, 0x74, 0x65, 0x64, 0x20, 0x62, 0x79, 0x20, 0x4f, 0x70, 0x65, 0x6e, 0x4a, 0x50, 0x45, 0x47,
    0x20, 0x76, 0x65, 0x72, 0x73, 0x69, 0x6f, 0x6e, 0x20, 0x32, 0x2e, 0x35, 0x2e, 0x34, 0xff, 0x90,
    0x00, 0x0a, 0x00, 0x00, 0x00, 0x00, 0x01, 0x0e, 0x00, 0x01, 0xff, 0x93, 0xcf, 0xe5, 0x5c, 0x11,
    0x50, 0x53, 0x82, 0xae, 0xab, 0xf5, 0x65, 0x7b, 0xd2, 0x94, 0x8b, 0x95, 0xb9, 0x03, 0xcf, 0x4b,
    0xa4, 0x83, 0x7c, 0xd1, 0xd0, 0x87, 0x0b, 0x39, 0xce, 0x73, 0x9c, 0xeb, 0xf9, 0xf7, 0x0c, 0x5c,
    0xc0, 0x00, 0x00, 0x0a, 0x08, 0xc3, 0x25, 0x7c, 0xc1, 0x1f, 0x07, 0x6f, 0xb0, 0x29, 0xc7, 0x13,
    0x4b, 0xa7, 0x0b, 0xdf, 0xcf, 0xe3, 0xb6, 0x9e, 0x6b, 0x4f, 0x35, 0xa7, 0x9b, 0x73, 0x4a, 0x3e,
    0x36, 0xad, 0x3f, 0x62, 0x4d, 0xe9, 0xff, 0x20, 0xf7, 0x49, 0xd6, 0xfa, 0xda, 0x5e, 0x1c, 0x36,
    0x1b, 0x0d, 0x86, 0xc3, 0x61, 0xb0, 0xcf, 0xe5, 0x40, 0x36, 0xd5, 0x0d, 0xb1, 0x80, 0x64, 0x5e,
    0x56, 0xf6, 0x7c, 0xf9, 0x83, 0xeb, 0xcb, 0x55, 0x4f, 0x02, 0x10, 0xdb, 0xb4, 0xc8, 0xce, 0x21,
    0xae, 0x5c, 0x67, 0xaa, 0x26, 0xbc, 0x0e, 0xf1, 0x8a, 0xcf, 0x52, 0x70, 0x62, 0x87, 0x22, 0x80,
    0x6d, 0xc9, 0x2d, 0xc1, 0xf2, 0x79, 0x00, 0xec, 0xca, 0xea, 0xc6, 0x49, 0x91, 0x84, 0xb0, 0xa6,
    0xf6, 0x0f, 0xc9, 0xb4, 0x90, 0x43, 0x82, 0x40, 0xa0, 0x9b, 0x4c, 0x4e, 0x9c, 0x28, 0xd8, 0x51,
    0x06, 0xdf, 0x37, 0xcd, 0xf3, 0x7c, 0xdf, 0x37, 0xcd, 0xcf, 0xe5, 0x40, 0x11, 0x50, 0x54, 0xaf,
    0x7a, 0x4c, 0x50, 0x0b, 0x77, 0x54, 0xa6, 0x04, 0x14, 0x61, 0x61, 0x32, 0x2d, 0x9f, 0x00, 0xb4,
    0x91, 0x10, 0xe8, 0x41, 0x53, 0x2d, 0x39, 0xa2, 0x24, 0x33, 0xa3, 0x93, 0xe9, 0x23, 0x8a, 0x72,
    0xd3, 0x61, 0x6e, 0x58, 0xf1, 0x5c, 0xa0, 0xf8, 0x31, 0x96, 0x29, 0xe4, 0x68, 0x80, 0xb3, 0x2a,
    0xa0, 0xaa, 0x08, 0x20, 0x17, 0x56, 0xd3, 0x44, 0xb3, 0x61, 0x3a, 0xe8, 0x24, 0x3f, 0x2f, 0x2f,
    0x2f, 0x2f, 0x2f, 0x27, 0xd6, 0x40, 0x00, 0x00, 0x00, 0x00, 0x00, 0x0f, 0xff, 0xd9,
];

/// The integer [`JPX_TWELVE_SIXTEEN_TWELVE`] carries in component `component` at row `row`,
/// column `col`.
fn mixed_depth_sample(component: usize, row: usize, col: usize) -> u16 {
    let value = match component {
        0 => 100 + 200 * row + 7 * col,
        1 => 3000 + 11 * col - 150 * row + 30720,
        _ => 9 * row + 50 * col + 1,
    };
    u16::try_from(value).expect("under 65536")
}

/// A `JPXDecode` image whose components disagree on a depth above eight keeps every integer
/// (ADR 1371).
///
/// §7.4.9: "The colour components in an image may have different numbers of bits per sample".
/// Table 87 has one depth for an image — "the number of bits shall be the same for all colour
/// components" — so the components are written in the field of the widest, sixteen bits, each
/// integer unchanged, and each component's `/Decode` pair widened from its **own** depth, so
/// §8.9.5.2's map gives every integer the value it had: a twelve-bit component's far end is
/// `65535 ÷ 4095`, the sixteen-bit one's stays 1. The assertions are the written integers against
/// the fixture's recipe, the `/Decode` against that arithmetic, and the drawn colour against the
/// source's within one step.
#[test]
fn a_jpx_image_whose_components_disagree_on_a_depth_keeps_every_integer() {
    pdf_sandbox::set_isolation(pdf_sandbox::Isolation::InProcess);
    let mut image = format!(
        "<< /Type /XObject /Subtype /Image /Width 8 /Height 8 /ColorSpace /DeviceRGB \
         /Filter /JPXDecode /Length {} >>\nstream\n",
        JPX_TWELVE_SIXTEEN_TWELVE.len()
    )
    .into_bytes();
    image.extend_from_slice(JPX_TWELVE_SIXTEEN_TWELVE);
    image.extend_from_slice(b"\nendstream");
    let bytes = masked_page(image, b"null".to_vec());
    let before = decode_fixture_rgba(&bytes);

    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "cleared: {:?}", report.refused);
    assert_eq!(
        image_entries(&out),
        ("FlateDecode".to_owned(), "DeviceRGB".to_owned(), 16),
        "the widest component's field"
    );
    let far = 65535.0 / 4095.0;
    let decode = image_numbers(&out, "Decode").expect("a /Decode is stated");
    for (got, want) in decode.iter().zip([0.0, far, 0.0, 1.0, 0.0, far]) {
        assert!(
            (got - want).abs() < 1e-4,
            "each pair widened from its own depth: {decode:?}"
        );
    }
    let samples = read_back_wide_samples(&out);
    for row in 0..8usize {
        for col in 0..8usize {
            for component in 0..3usize {
                let got = samples[(row * 8 + col) * 3 + component];
                let want = if col < 4 {
                    0
                } else {
                    mixed_depth_sample(component, row, col)
                };
                assert_eq!(got, want, "row {row} column {col} component {component}");
            }
        }
    }
    let after = decode_fixture_rgba(&out);
    for row in 0..8usize {
        for col in 4..8usize {
            for channel in 0..3usize {
                let at = (row * 8 + col) * 4 + channel;
                assert!(
                    before[at].abs_diff(after[at]) <= 1,
                    "row {row} column {col} channel {channel} draws as it did: {} and {}",
                    before[at],
                    after[at]
                );
            }
        }
    }
}

/// A 32-bit and a 38-bit `JPXDecode` component are read exactly, cleared, and written back as
/// JPEG 2000, and a 38-bit component's cleared samples are 1 (ADR 6165, the owner's
/// `doc/questions/A2246`).
///
/// §7.4.9 lets a component be "between 1 to 38 inclusive" bits, and Table 87 lets every other
/// filter's sample be at most sixteen: "[t]he value shall be 1 , 2 , 4 , 8 , or (from PDF 1.5)
/// 16". So the integers go back as JPEG 2000, read by the decoder's exact path past an `f32`'s 24
/// bits. ISO/IEC 15444-1 E-2 gives a coefficient at most 37 magnitude bits, and a 38-bit 0's
/// coefficient after G.1.2's shift is −2^37, which has no code: the region's 38-bit samples read
/// back as 1, 2^−38 of the range from 0, the report says so, and every other sample reads back as
/// the integer it was. The fixture's 38-bit plane holds no 0, because no codestream can.
#[test]
fn a_32_and_a_38_bit_jpx_component_are_cleared_exactly_and_written_back() {
    pdf_sandbox::set_isolation(pdf_sandbox::Isolation::InProcess);
    for (depth, cleared) in [(32u8, 0u64), (38, 1)] {
        let plane: Vec<u64> = deep_samples(depth, 64, u64::from(depth))
            .into_iter()
            .map(|value| value.max(cleared))
            .collect();
        let source = pdf_jpx_write::jp2(
            (8, 8),
            pdf_jpx_write::Colour::Greyscale,
            &[pdf_jpx_write::Plane {
                depth,
                samples: &plane,
            }],
            None,
        )
        .expect("the fixture's plane fits");
        let mut image = format!(
            "<< /Type /XObject /Subtype /Image /Width 8 /Height 8 /ColorSpace /DeviceGray \
             /Filter /JPXDecode /Length {} >>\nstream\n",
            source.len()
        )
        .into_bytes();
        image.extend_from_slice(&source);
        image.extend_from_slice(b"\nendstream");
        let bytes = masked_page(image, b"null".to_vec());

        let (report, out) = redact(&bytes);
        assert!(
            report.refused.is_empty(),
            "{depth} bits cleared: {:?}",
            report.refused
        );
        assert!(!contains(&out, &source), "the original codestream is gone");
        let raster = read_back_deep(&out);
        assert_eq!(raster.depth_of(0), depth, "the component keeps its depth");
        for row in 0..8usize {
            for col in 0..8usize {
                let want = if col < 4 {
                    cleared
                } else {
                    plane[row * 8 + col]
                };
                assert_eq!(
                    raster.sample(row * 8 + col),
                    Some(want),
                    "{depth} bits, row {row} column {col}"
                );
            }
        }
        let said = report
            .departures
            .iter()
            .any(|departure| departure.detail.contains("cleared to 1 rather than 0"));
        assert_eq!(
            said,
            depth == 38,
            "the report says a 38-bit region was cleared to 1, and only then: {:?}",
            report.departures
        );
    }
}

/// A 32-bit and a 38-bit `JPXDecode` component under the irreversible 9-7 filter are
/// reconstructed, cleared and written back as JPEG 2000 (ADR 7357, the owner's
/// `doc/questions/A2395`).
///
/// ISO/IEC 15444-1 E.1.1.2 states no integers for such a component: Formula E-6's reconstruction
/// parameter is the decoder's to choose, and F.3.8.2's lifting has no rounding. So the test the
/// written samples meet is the one a reader can: the reconstruction's own arithmetic adds less than
/// a sample's unit to what Formula E-6 admits. Past 2^24 the drawing decode's `f32` misses it, and
/// the decoder's `f64` path meets it; here, with no decomposition level, E-6 with `r` one half is
/// the whole reconstruction, so every sample outside the region reads back as E-6's integer
/// exactly ([`irreversible::reconstructed`]), the region's as 0 (1 at 38 bits, A2246), and the
/// producer's codestream is gone. §7.4.9 lets a component be "between 1 to 38 inclusive" bits.
#[test]
fn a_32_and_a_38_bit_9_7_jpx_component_are_reconstructed_cleared_and_written_back() {
    pdf_sandbox::set_isolation(pdf_sandbox::Isolation::InProcess);
    for (depth, cleared) in [(32u8, 0u64), (38, 1)] {
        // Coefficients within 2^29 of the midpoint, so E-6's step of three or more halves keeps
        // each reconstruction inside the depth's range rather than held at an end.
        let mid = 1u64 << (depth - 1);
        let plane: Vec<u64> = deep_samples(30, 64, u64::from(depth))
            .into_iter()
            .map(|value| mid - (1 << 29) + value)
            .collect();
        let (codestream, exponent) = irreversible::codestream(depth, 8, 8, &plane);
        let reconstructed = irreversible::reconstructed(&plane, depth, exponent);
        assert_ne!(reconstructed, plane, "E-6 scales what the 9-7 band codes");
        let source = pdf_jpx_write::around(&codestream, pdf_jpx_write::Colour::Greyscale)
            .expect("the codestream is wrapped");
        let mut image = format!(
            "<< /Type /XObject /Subtype /Image /Width 8 /Height 8 /ColorSpace /DeviceGray \
             /Filter /JPXDecode /Length {} >>\nstream\n",
            source.len()
        )
        .into_bytes();
        image.extend_from_slice(&source);
        image.extend_from_slice(b"\nendstream");
        let bytes = masked_page(image, b"null".to_vec());

        let (report, out) = redact(&bytes);
        assert!(
            report.refused.is_empty(),
            "{depth} bits cleared: {:?}",
            report.refused
        );
        assert!(!contains(&out, &source), "the original file is gone");
        assert!(
            !contains(&out, &codestream),
            "the original codestream is gone"
        );
        let raster = read_back_deep(&out);
        assert_eq!(raster.depth_of(0), depth, "the component keeps its depth");
        for row in 0..8usize {
            for col in 0..8usize {
                let want = if col < 4 {
                    cleared
                } else {
                    reconstructed[row * 8 + col]
                };
                assert_eq!(
                    raster.sample(row * 8 + col),
                    Some(want),
                    "{depth} bits, row {row} column {col}"
                );
            }
        }
    }
}

/// `count` integers below 2^`depth` from a fixed xorshift sequence, the two extremes first.
fn deep_samples(depth: u8, count: usize, seed: u64) -> Vec<u64> {
    let mask = (1u64 << depth) - 1;
    let mut state = seed | 1;
    (0..count)
        .map(|index| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            match index {
                0 => 0,
                1 => mask,
                _ => state & mask,
            }
        })
        .collect()
}

/// The output's `/Im1` stream data, decoded as a writer decodes it: each channel's own
/// integers, opacity last.
fn read_back_deep(bytes: &[u8]) -> pdf_sandbox::Raster {
    let document = Document::open_with_limits(bytes.to_vec(), Limits::DEFAULT).expect("it opens");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let entry = document
        .get_key(&page.resources, "XObject")
        .as_dict()
        .and_then(|dict| dict.get("Im1"))
        .cloned()
        .expect("/Im1 in the resources");
    let image = document.resolve(&entry);
    let stream = image.as_stream().expect("the image is a stream");
    let request = pdf_sandbox::Request::JpxWhole {
        data: &stream.data,
        indices: false,
        samples: 1 << 20,
    };
    let decoded =
        pdf_sandbox::decode_here(&request).expect("the written image decodes as JPEG 2000");
    let pdf_sandbox::Decoded::Raster(raster) = decoded else {
        unreachable!("a whole JPEG 2000 decode answers a raster")
    };
    raster
}

/// A `JPXDecode` image whose components are deeper than sixteen bits is cleared and written back
/// as JPEG 2000 at each component's own depth (ADR 2470).
///
/// §12.5.6.23: "that portion of the image data shall be destroyed". Table 87 gives every other
/// filter's sample at most sixteen bits, so the integers go back into a `JPXDecode` stream whose
/// components keep their own depths — twenty, eighteen and twenty-four here — with no
/// `/BitsPerComponent`, and with each component's `/Decode` pair at its own depth. The region's
/// samples (the left half) read back as zero and every other sample as the integer it was.
#[test]
fn a_jpx_image_deeper_than_sixteen_bits_is_written_back_as_jpeg_2000() {
    pdf_sandbox::set_isolation(pdf_sandbox::Isolation::InProcess);
    let depths = [20u8, 18, 24];
    let planes: Vec<Vec<u64>> = depths
        .iter()
        .zip(7u64..)
        .map(|(depth, seed)| deep_samples(*depth, 64, seed))
        .collect();
    let source = pdf_jpx_write::jp2(
        (8, 8),
        pdf_jpx_write::Colour::Srgb,
        &planes
            .iter()
            .zip(depths)
            .map(|(samples, depth)| pdf_jpx_write::Plane { depth, samples })
            .collect::<Vec<_>>(),
        None,
    )
    .expect("the fixture's planes fit");
    let mut image = format!(
        "<< /Type /XObject /Subtype /Image /Width 8 /Height 8 /ColorSpace /DeviceRGB \
         /Filter /JPXDecode /Length {} >>\nstream\n",
        source.len()
    )
    .into_bytes();
    image.extend_from_slice(&source);
    image.extend_from_slice(b"\nendstream");
    let bytes = masked_page(image, b"null".to_vec());
    let before = decode_fixture_rgba(&bytes);

    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "cleared: {:?}", report.refused);
    assert!(!contains(&out, &source), "the original codestream is gone");
    // Drawn, the right half is the picture it was and the left half the space's zero, black.
    let after = decode_fixture_rgba(&out);
    for at in 0..64usize {
        let pixel = &after[at * 4..at * 4 + 3];
        if at % 8 < 4 {
            assert_eq!(pixel, [0, 0, 0], "sample {at} is cleared to black");
        } else {
            assert_eq!(
                pixel,
                &before[at * 4..at * 4 + 3],
                "sample {at} draws as it did"
            );
        }
    }
    assert_eq!(
        image_entries(&out),
        ("JPXDecode".to_owned(), "DeviceRGB".to_owned(), 0),
        "JPEG 2000 again, the space carried, no /BitsPerComponent"
    );
    let decode = image_numbers(&out, "Decode").expect("a /Decode is stated");
    assert_eq!(
        decode,
        vec![0.0, 1.0, 0.0, 1.0, 0.0, 1.0],
        "each pair at its own depth"
    );
    let raster = read_back_deep(&out);
    for (channel, depth) in depths.iter().enumerate() {
        assert_eq!(
            raster.depth_of(channel),
            *depth,
            "channel {channel} keeps its depth"
        );
    }
    for row in 0..8usize {
        for col in 0..8usize {
            for (channel, plane) in planes.iter().enumerate() {
                let want = if col < 4 { 0 } else { plane[row * 8 + col] };
                assert_eq!(
                    raster.sample((row * 8 + col) * 3 + channel),
                    Some(want),
                    "row {row} column {col} channel {channel}"
                );
            }
        }
    }
}

/// A deep `JPXDecode` image's opacity channel is cleared with it and goes back inside the
/// codestream, where `/SMaskInData` still says how to read it (ADR 2470).
///
/// Table 87's `/SMaskInData` 1 says the codestream's opacity channel is the soft mask; §7.4.9
/// allows "only one opacity channel in the JPEG 2000 data and it shall apply to all colour
/// channels". Written back, the file keeps the entry and the channel, so no `/SMask` is created,
/// and the region's opacity reads zero as its colour does.
#[test]
fn a_deep_jpx_opacity_channel_is_cleared_inside_the_codestream() {
    pdf_sandbox::set_isolation(pdf_sandbox::Isolation::InProcess);
    let grey = deep_samples(21, 64, 3);
    let alpha = deep_samples(17, 64, 5);
    let source = pdf_jpx_write::jp2(
        (8, 8),
        pdf_jpx_write::Colour::Greyscale,
        &[pdf_jpx_write::Plane {
            depth: 21,
            samples: &grey,
        }],
        Some((
            pdf_jpx_write::Plane {
                depth: 17,
                samples: &alpha,
            },
            pdf_jpx_write::Opacity::Plain,
        )),
    )
    .expect("the fixture's planes fit");
    let mut image = format!(
        "<< /Type /XObject /Subtype /Image /Width 8 /Height 8 /ColorSpace /DeviceGray \
         /SMaskInData 1 /Filter /JPXDecode /Length {} >>\nstream\n",
        source.len()
    )
    .into_bytes();
    image.extend_from_slice(&source);
    image.extend_from_slice(b"\nendstream");
    let bytes = masked_page(image, b"null".to_vec());

    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "cleared: {:?}", report.refused);
    let document = Document::open_with_limits(out.clone(), Limits::DEFAULT).expect("it opens");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let entry = document
        .get_key(&page.resources, "XObject")
        .as_dict()
        .and_then(|dict| dict.get("Im1"))
        .cloned()
        .expect("/Im1");
    let written = document.resolve(&entry);
    let stream = written.as_stream().expect("a stream");
    assert_eq!(
        document.get_key(&stream.dict, "SMaskInData").as_integer(),
        Some(1),
        "the entry is carried"
    );
    assert!(
        matches!(document.get_key(&stream.dict, "SMask"), Object::Null),
        "no soft-mask image is created beside the channel"
    );
    let raster = read_back_deep(&out);
    assert!(
        raster.has_opacity,
        "the opacity channel is still in the codestream"
    );
    assert_eq!((raster.depth_of(0), raster.depth_of(1)), (21, 17));
    for row in 0..8usize {
        for col in 0..8usize {
            let at = row * 8 + col;
            let (want_grey, want_alpha) = if col < 4 {
                (0, 0)
            } else {
                (grey[at], alpha[at])
            };
            assert_eq!(
                raster.sample(at * 2),
                Some(want_grey),
                "row {row} column {col}"
            );
            assert_eq!(
                raster.sample(at * 2 + 1),
                Some(want_alpha),
                "row {row} column {col}"
            );
        }
    }
}

/// A §8.9.6.2 image mask behind `CCITTFaxDecode` is decoded, cleared and written as a one-bit
/// stencil under `FlateDecode`.
///
/// §8.9.6.2: "a sample value of 0 shall mark the page with the current colour, and a 1 shall leave
/// the previous contents unchanged". The decode gives the stencil as alpha — painted or not — and
/// the re-expression writes it back as those bits under the default `/Decode`, so outside the
/// region a reader paints exactly what it painted before, and inside it the bits are the sample
/// domain's zero, as every other cleared image's are (ADR 1126).
#[test]
fn a_ccitt_image_mask_in_the_region_is_cleared_as_a_stencil() {
    pdf_sandbox::set_isolation(pdf_sandbox::Isolation::InProcess);
    let bytes = masked_page(
        stream_object(
            "/Type /XObject /Subtype /Image /Width 16 /Height 16 /ImageMask true \
             /Filter /CCITTFaxDecode /DecodeParms << /K -1 /Columns 16 /Rows 16 >>",
            CCITT_G4_16X16,
        ),
        b"null".to_vec(),
    );
    let original = decode_fixture_rgba(&bytes);

    let (report, out) = redact(&bytes);
    assert!(
        report.refused.is_empty(),
        "nothing is refused: {:?}",
        report.refused
    );
    assert!(
        !contains(&out, CCITT_G4_16X16),
        "the original CCITT stream is gone"
    );
    let document = Document::open_with_limits(out.clone(), Limits::DEFAULT).expect("it opens");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let image = document.resolve(
        document
            .get_key(&page.resources, "XObject")
            .as_dict()
            .and_then(|dict| dict.get("Im1"))
            .expect("/Im1"),
    );
    let stream = image.as_stream().expect("a stream");
    assert!(
        matches!(
            document.get_key(&stream.dict, "ImageMask"),
            Object::Boolean(true)
        ),
        "the output is still an image mask"
    );
    let rgba = decode_fixture_rgba(&out);
    for row in 0..16usize {
        for col in 0..16usize {
            let alpha = rgba[(row * 16 + col) * 4 + 3];
            if col < 8 {
                assert_eq!(
                    alpha, 0xFF,
                    "row {row} column {col}: the region's zero bit paints"
                );
            } else {
                let before = original[(row * 16 + col) * 4 + 3];
                assert_eq!(alpha, before, "row {row} column {col} paints as it did");
            }
        }
    }
    // The fixture's halves are one painted and one unpainted, so both assertions above could
    // have failed: the region changed, and the intact half is not the region's constant.
    let left = original[3];
    let right = original[8 * 4 + 3];
    assert_eq!(
        (left, right),
        (0, 0xFF),
        "the source leaves its left half unpainted"
    );
}

/// An inline image behind `DCTDecode` is decoded, cleared and spliced back as an 8-bit
/// `DeviceRGB` inline image under `FlateDecode`.
///
/// §8.9.7 lets an inline image use `DCTDecode` — "JBIG2Decode , Crypt and JPXDecode are not listed
/// … because those filters shall not be used with inline images" leaves it in — so the codec is
/// decoded the interpreter's own way and re-expressed as ADR 1133 re-expresses an image `XObject`
/// behind it. The spliced image's left half is the zero constant and its right half the decode's.
#[test]
#[expect(
    clippy::doc_markdown,
    reason = "the comment quotes §8.9.7 verbatim, and a quotation is not marked up"
)]
fn an_inline_dct_image_is_decoded_cleared_and_spliced() {
    let mut image = format!(
        "BI /W 16 /H 16 /BPC 8 /CS /RGB /F /DCT /L {} ID\n",
        DCT_JPEG_16X16.len()
    )
    .into_bytes();
    image.extend_from_slice(DCT_JPEG_16X16);
    image.extend_from_slice(b"\nEI");
    let bytes = inline_fixture(&image, "50 150 100 150 100 50 50 50");
    let original = inline_rgba(&bytes);

    let (report, out) = redact(&bytes);
    assert!(
        report.refused.is_empty(),
        "nothing is refused: {:?}",
        report.refused
    );
    let (content, samples, _before, _after) = read_back_inline(&out);
    assert!(
        find(&content, DCT_JPEG_16X16).is_none(),
        "the DCT data is not left in the content"
    );
    assert!(
        find(&content, b"/DeviceRGB").is_some(),
        "re-expressed as DeviceRGB"
    );
    assert_eq!(
        samples.len(),
        16 * 16 * 3,
        "an 8-bit RGB raster on the image's grid"
    );
    for row in 0..16usize {
        for col in 0..16usize {
            let at = (row * 16 + col) * 3;
            if col < 8 {
                assert_eq!(
                    &samples[at..at + 3],
                    &[0, 0, 0],
                    "row {row} column {col} is gone"
                );
            } else {
                let from = (row * 16 + col) * 4;
                assert_eq!(
                    &samples[at..at + 3],
                    &original[from..from + 3],
                    "{row}, {col}"
                );
            }
        }
    }
}

/// The first page's inline image, decoded the interpreter's way to straight-alpha `RGBA8`.
fn inline_rgba(bytes: &[u8]) -> Vec<u8> {
    let document = Document::open_with_limits(bytes.to_vec(), Limits::DEFAULT).expect("it opens");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let content = page.content(&document);
    let bi = find(&content, b"BI").expect("a BI operator");
    let scan = pdf_model::inline_image::scan(&document, &content, bi + 2, &page.resources, true);
    let stream = scan.image.expect("the inline image reads");
    pdf_model::image::decode(
        &document,
        &stream,
        &page.resources,
        Color::BLACK,
        &Conversion::device(),
    )
    .expect("the inline image decodes")
    .image
    .data
    .to_vec()
}

/// An inline image whose colour space is a resource name is spliced under that name.
///
/// §8.9.7: "the value of the ColorSpace entry may also be the name of a colour space in the
/// ColorSpace subdictionary of the current resource dictionary". The name here resolves to a
/// `/Separation` whose tint transform is a §7.3.8 reference no content stream can hold, so the
/// splice writes the producer's *name* again — the resources in force are the same ones — and
/// the samples are cleared as a codec-free image's.
#[test]
#[expect(
    clippy::doc_markdown,
    reason = "the comment quotes §8.9.7 verbatim, and a quotation is not marked up"
)]
fn an_inline_image_naming_a_colour_space_resource_is_spliced_under_that_name() {
    let samples = distinct_samples();
    let mut image = b"BI /W 8 /H 8 /BPC 8 /CS /CS0 ID\n".to_vec();
    image.extend_from_slice(&samples);
    image.extend_from_slice(b"\nEI");
    let mut content = b"q 100 0 0 100 50 50 cm\n".to_vec();
    content.extend_from_slice(&image);
    content.extend_from_slice(b"\nQ");
    let bytes = assemble_bytes(&[
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << /ColorSpace << \
          /CS0 [/Separation /Spot /DeviceGray 6 0 R] >> >> /Contents 4 0 R /Annots [5 0 R] >>"
            .to_vec(),
        stream_object("", &content),
        b"<< /Type /Annot /Subtype /Redact /Rect [50 50 100 150] \
          /QuadPoints [50 150 100 150 100 50 50 50] >>"
            .to_vec(),
        b"<< /FunctionType 2 /Domain [0 1] /C0 [1] /C1 [0] /N 1 >>".to_vec(),
    ]);

    let (report, out) = redact(&bytes);
    assert!(
        report.refused.is_empty(),
        "nothing is refused: {:?}",
        report.refused
    );
    let (content, out_samples, _before, _after) = read_back_inline(&out);
    assert!(
        find(&content, b"/ColorSpace /CS0").is_some(),
        "the resource is named again: {}",
        String::from_utf8_lossy(&content)
    );
    for row in 0..8usize {
        for col in 0..8usize {
            let want = if col < 4 {
                0
            } else {
                u8::try_from(col * 8 + row + 1).expect("small")
            };
            assert_eq!(out_samples[row * 8 + col], want, "row {row} column {col}");
        }
    }
}

/// An inline image behind a filter §8.9.7 forbids inline refuses the page by name.
///
/// "JBIG2Decode , Crypt and JPXDecode are not listed … because those filters shall not be used with
/// inline images": such a run is not an inline image the clause describes, so it is refused rather
/// than decoded on the file's word.
#[test]
#[expect(
    clippy::doc_markdown,
    reason = "the comment quotes §8.9.7 verbatim, and a quotation is not marked up"
)]
fn an_inline_image_behind_a_forbidden_filter_refuses_the_page() {
    let image =
        b"BI /W 8 /H 8 /BPC 1 /CS /G /F /JBIG2Decode /L 4 ID\n\x00\x00\x00\x00\nEI".to_vec();
    let bytes = inline_fixture(&image, "50 150 100 150 100 50 50 50");

    let (report, _out) = redact(&bytes);
    let refused = report
        .refused
        .iter()
        .find(|declined| declined.page == Some(1))
        .expect("the page is refused");
    assert!(
        refused
            .detail
            .contains("shall not be used with inline images"),
        "the refusal names the clause: {}",
        refused.detail
    );
}

/// §8.9.7's EXAMPLE: a 17×17 inline image, eight bits a component in `DeviceRGB`, behind
/// `[/A85 /LZW]`, placed at (298, 388) and scaled to 17 units. The clause elides the example's
/// data, so the samples are this fixture's own — [`example_samples`], every one distinct and
/// non-zero — encoded the way the example states, under the example's dictionary and `cm`. The
/// encoder was a few lines of Python: §7.4.4's LZW with nine-bit codes, a clear code emitted
/// before the table reaches 512 entries so the width never changes, then §7.4.3's base-85 without
/// the `<~` prefix. The test reads the input back through the tree's own `ASCII85Decode` and
/// `LZWDecode` before it trusts anything, so the constant is checked against [`example_samples`]
/// rather than believed.
const EXAMPLE_INLINE_A85_LZW: &str = concat!(
    r#"J,hjMY]*8i)\<<E!n!+ZF?^o\ab95YA@Q&()GS7.Z0_OD6mGS9<75nWVc>7uMfn%`Lrj9d>0X9:1aEeF"#,
    r#"#K/rK@(^/5*Y:l\P&X0s>;-o=#1J.QoR0"Kd7Eo(>r\NU.TOY,ZL*%WA2;jJ<l9'u%giM.Je9]4>Vd</"#,
    r#"a947a1n[i#(JI;>;7u+:4s3[XP]B2DRnkH_$FPK9E4o[7=\SOQ?+Ad43^V2E*%YM.*lLWI6G-RF)E>c5"#,
    r#"dKEg70d]f@<`6p7]pUWl\"%>K>JN<^'i0SV&g\*a7k[c"FOS2p$WBVsPP(2PEH>Js=IOD7"-qC'Gs0*3"#,
    r#"iJkd(F=#bd(S`SSja]SRd?"Kg=YcRGWKh6&Rc/S.@^;E(-G+!+jE%pS01X(p<\PGP#G`Om.%X<eQODqC"#,
    r#"8[.2t4J.^KA6M8GQqjRoWhjIPDRs2[)!o8#;6o%t\XdX$S)=>P"cS2r_>+Y*9IQ0a-0#l1eo3X@&#]U\"#,
    r#".2n@BVN^:63jE/$>d'MGAm79mfPS,<Y(pf7lM:R6!ML[XpkD6aPR:uRl%$ok2OofjU\YQ4N(BcfMASCc"#,
    r#"'YB+*+q7YDMCe4TJ:QRnGYg.\OV;9%WBm+VFI++^.-[IDDQ'*XB<3Qb5).jf3b^6^?mH^*$O4NPHDsfH"#,
    r#"@BH$"a1D[&aHa*1X\/J*o&.X#[B@e:bJO#V^OuZ^T]h75-RTVO"g\5octtc`:Ik$i*>ji0-<#d:18S6^"#,
    r#">;"P:2FB?peSR6M:3TXMkk>)Y_*IL_>W<l>$:Vp3d<rlF2B0qsPMu`SM+8i>agD20:p!hO=%h*X*L+lb"#,
    r#"2;=--,Gj2cHN6<]ODmT=)\34n!jR:*\7%039uf&pm/Vc,,>nhIdWIsU<@cXYFlNX]a_*G6c*m5'd-Gp>"#,
    r#"?N;cF/0GZ9#=LmU:qU<t*Z3i`#\!EJMMWY=W^t"H2SP5-j=Q35Q;7"9!G.rRJ:;)](la:qiYeb@GFtQW"#,
    r#"8K'()OK54\.EktR8uUXJ].6[GkVBpkZ&,R"0u3F373rpjkNe9`lBo45DeglorrUE]5T;<<)k#:HH+j8d"#,
    r#"?s#Z@(_2?)U7l8ADE8l%#irj]"9~>"#,
);

/// The 17×17×3 samples [`EXAMPLE_INLINE_A85_LZW`] encodes: component `k` of row `r`, column `c` is
/// `(13c + 7r + 5k) mod 250 + 1`.
fn example_samples() -> Vec<u8> {
    let mut samples = Vec::with_capacity(17 * 17 * 3);
    for row in 0..17usize {
        for col in 0..17usize {
            for component in 0..3usize {
                samples.push(
                    u8::try_from((col * 13 + row * 7 + component * 5) % 250 + 1).expect("small"),
                );
            }
        }
    }
    samples
}

/// §8.9.7's EXAMPLE redacted: its left eight columns are destroyed and the rest survive.
///
/// The example's image sits at (298, 388), scaled to 17 units, so a column's centre is at
/// `298 + c + 0.5`; a region reaching x = 306 takes columns 0 to 7 and leaves column 8, whose
/// centre is 306.5. The spliced image is codec-free, so it keeps the example's grid and colour
/// space and only the encoding changes.
#[test]
fn the_inline_image_example_of_8_9_7_is_redacted() {
    let content = format!(
        concat!(
            "q\n17 0 0 17 298 388 cm\n",
            "BI /W 17 /H 17 /CS /RGB /BPC 8 /L {} /F [/A85 /LZW] ID\n{}\nEI\nQ"
        ),
        EXAMPLE_INLINE_A85_LZW.len(),
        EXAMPLE_INLINE_A85_LZW
    );
    let bytes = assemble_bytes(&[
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << >> /Contents 4 0 R \
          /Annots [5 0 R] >>"
            .to_vec(),
        stream_object("", content.as_bytes()),
        b"<< /Type /Annot /Subtype /Redact /Rect [298 388 306 405] \
          /QuadPoints [298 405 306 405 306 388 298 388] >>"
            .to_vec(),
    ]);
    let (_content, input, _before, _after) = read_back_inline(&bytes);
    assert_eq!(
        input,
        example_samples(),
        "the fixture decodes to the samples it states"
    );

    let (report, out) = redact(&bytes);
    assert!(
        report.refused.is_empty(),
        "nothing is refused: {:?}",
        report.refused
    );
    let (content, samples, _before, _after) = read_back_inline(&out);
    assert!(
        find(&content, EXAMPLE_INLINE_A85_LZW.as_bytes()).is_none(),
        "the example's encoded data is not left in the content"
    );
    let original = example_samples();
    for row in 0..17usize {
        for col in 0..17usize {
            let at = (row * 17 + col) * 3;
            if col < 8 {
                assert_eq!(
                    &samples[at..at + 3],
                    &[0, 0, 0],
                    "row {row} column {col} is gone"
                );
            } else {
                assert_eq!(
                    &samples[at..at + 3],
                    &original[at..at + 3],
                    "row {row} column {col}"
                );
            }
        }
    }
}

// --- Type 3 glyphs, composite codes, `sh`, soft-mask groups and stroke colours (ADRs 1351, 1352)

/// A one-page 200 × 200 PDF: catalog, pages, the page with `resources`, its `content`, the
/// `/Redact` annotation over `rect`, then `extras` numbered from 6.
fn page_with(resources: &str, content: &str, rect: [f32; 4], extras: &[Vec<u8>]) -> Vec<u8> {
    let mut objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources {resources} \
             /Contents 4 0 R /Annots [5 0 R] >>"
        )
        .into_bytes(),
        stream_object("", content.as_bytes()),
        format!(
            "<< /Type /Annot /Subtype /Redact /Rect [{} {} {} {}] >>",
            rect[0], rect[1], rect[2], rect[3]
        )
        .into_bytes(),
    ];
    objects.extend(extras.iter().cloned());
    assemble_bytes(&objects)
}

/// The rebuilt show operator in the output, for an assertion's message.
fn shown(out: &[u8]) -> String {
    let at = find(out, b"TJ").unwrap_or(0);
    let from = out[..at]
        .iter()
        .rposition(|byte| *byte == b'[')
        .unwrap_or(at);
    String::from_utf8_lossy(&out[from..(at + 2).min(out.len())]).into_owned()
}

/// The redaction's proof in pixels: inside `region` nothing is drawn, and outside `region` and
/// every box in `moved` the page is identical to the original — `moved` being where a removed
/// code's own marks reached past the region, which bounding-box removal takes whole.
///
/// A one-pixel band around each box is skipped, as in
/// [`the_cut_page_is_pixel_identical_outside_the_region_and_empty_inside_it`]; and the original
/// has to mark the region, so the comparison could have failed.
fn held_outside_and_blank_inside(
    before: &[u8],
    after: &[u8],
    region: [f32; 4],
    moved: &[[f32; 4]],
) {
    let before = pixels(before);
    let after = pixels(after);
    assert_eq!((before.width, before.height), (after.width, after.height));
    let scale = before.width as f32 / PAGE_POINTS as f32;
    let to_raster = |[x0, y0, x1, y1]: [f32; 4]| {
        [
            x0 * scale,
            (PAGE_POINTS as f32 - y1) * scale,
            x1 * scale,
            (PAGE_POINTS as f32 - y0) * scale,
        ]
    };
    let inside = |b: [f32; 4], x: f32, y: f32, pad: f32| {
        x > b[0] - pad && x < b[2] + pad && y > b[1] - pad && y < b[3] + pad
    };
    let region_px = to_raster(region);
    let moved_px: Vec<[f32; 4]> = moved.iter().copied().map(to_raster).collect();
    let stride = before.width as usize * 4;
    let mut marked = false;
    for y in 0..before.height {
        for x in 0..before.width {
            let at = y as usize * stride + x as usize * 4;
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            if inside(region_px, fx, fy, -1.0) {
                marked |= before.data[at..at + 3] != [0xFF, 0xFF, 0xFF];
                assert_eq!(
                    &after.data[at..at + 3],
                    &[0xFF, 0xFF, 0xFF],
                    "a pixel at ({x}, {y}) inside the region is still marked"
                );
            } else if !inside(region_px, fx, fy, 1.0)
                && !moved_px.iter().any(|b| inside(*b, fx, fy, 1.0))
            {
                assert_eq!(
                    &after.data[at..at + 4],
                    &before.data[at..at + 4],
                    "a pixel at ({x}, {y}) outside the region changed"
                );
            }
        }
    }
    assert!(
        marked,
        "the original marks the region, so the comparison can fail"
    );
}

/// The Type 3 font of §9.6.4's EXAMPLE, word for word: a `d1` square and a `d0` triangle.
fn example_type3_font() -> Vec<Vec<u8>> {
    vec![
        b"<< /Type /Font /Subtype /Type3 /FontBBox [-36 -36 786 786] \
          /FontMatrix [0.001 0 0 0.001 0 0] /CharProcs 8 0 R /Encoding 7 0 R \
          /FirstChar 97 /LastChar 98 /Widths [1000 1000] >>"
            .to_vec(),
        b"<< /Type /Encoding /Differences [97 /square /triangle] >>".to_vec(),
        b"<< /square 9 0 R /triangle 10 0 R >>".to_vec(),
        stream_object("", b"1000 0 -36 -36 786 786 d1 72 w 0 0 750 750 re B"),
        stream_object(
            "",
            b"1000 0 d0 72 w 0.2 0.6 0.8 rg 0.1 0.3 0.4 RG 0 0 m 375 750 l 750 0 l b",
        ),
    ]
}

/// §9.6.4's EXAMPLE redacted glyph by glyph: the third of four glyphs is removed, its advance
/// restored so the fourth stays where it was, and the glyph descriptions are left as the font's.
///
/// At 15 points a glyph advances 15 units and its declared box reaches from −0.54 to 11.79 past
/// its origin, so in `(abab)` set from x = 30 the third glyph is drawn over x = 59.46…71.79. The
/// region, x = 62…70, meets that glyph's box and no other one's.
#[test]
fn the_type3_example_of_9_6_4_is_redacted_glyph_by_glyph() {
    let content = "0.2 0.8 0.0 rg 0.1 0.4 0.0 RG BT /FT3 15 Tf 30 100 Td (abab) Tj ET";
    let region = [62.0, 90.0, 70.0, 120.0];
    let bytes = page_with(
        "<< /Font << /FT3 6 0 R >> >>",
        content,
        region,
        &example_type3_font(),
    );
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    let Some(Origin::Redacted { glyphs, .. }) =
        report.outputs.first().map(|output| output.origin.clone())
    else {
        panic!("a redacted origin");
    };
    assert_eq!(glyphs, 1, "exactly the third glyph went");
    assert!(
        contains(&out, b"[(ab) -1000(b)] TJ"),
        "the third code is gone and its 15-unit advance is a TJ adjustment of 1000 thousandths: {:?}",
        shown(&out)
    );
    assert!(
        contains(&out, b"0 0 750 750 re B"),
        "the glyph description is the font's and stays"
    );
    no_mark_meets(&out, region);
    held_outside_and_blank_inside(&bytes, &out, region, &[[59.0, 99.0, 72.5, 113.0]]);
}

/// A Type 3 glyph whose description marks far past its advance is removed where its **marks**
/// meet the region, although its advance box does not.
///
/// The glyph advances 15 units and declares with `d1` a box three ems wide; set at x = 30 its
/// marks run to x = 75, and the region at x = 68…74 is clear of every advance box on the line.
#[test]
fn a_type3_glyph_whose_marks_reach_the_region_past_its_advance_is_removed() {
    let font = vec![
        b"<< /Type /Font /Subtype /Type3 /FontBBox [0 0 3000 750] \
          /FontMatrix [0.001 0 0 0.001 0 0] /CharProcs 8 0 R /Encoding 7 0 R \
          /FirstChar 97 /LastChar 98 /Widths [1000 1000] >>"
            .to_vec(),
        b"<< /Type /Encoding /Differences [97 /long /square] >>".to_vec(),
        b"<< /long 9 0 R /square 10 0 R >>".to_vec(),
        stream_object("", b"1000 0 0 0 3000 750 d1 0 0 3000 750 re f"),
        stream_object("", b"1000 0 0 0 750 750 d1 0 0 750 750 re f"),
    ];
    let content = "0 0 0 rg BT /FT3 15 Tf 30 100 Td (ab) Tj ET";
    let region = [68.0, 95.0, 74.0, 120.0];
    let bytes = page_with("<< /Font << /FT3 6 0 R >> >>", content, region, &font);
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    assert!(
        contains(&out, b"[ -1000(b)] TJ"),
        "the long glyph went and the square stayed at its own origin: {:?}",
        shown(&out)
    );
    no_mark_meets(&out, region);
    held_outside_and_blank_inside(&bytes, &out, region, &[[30.0, 99.0, 75.5, 112.0]]);
}

/// A `d0` glyph in a font whose `/FontBBox` is all zero states its marks nowhere but in its own
/// description, so the description is run and its marks measured (§9.6.4, ADR 1363): the glyph
/// whose bar reaches the region past its advance is removed, and the one whose marks stay clear
/// of it is kept, although both advance boxes miss the region.
///
/// The bar glyph advances 15 units and paints `0 0 3000 750 re f`, so set at x = 30 at 15 points
/// its marks run to x = 75; the region at x = 68…74 is clear of every advance box on the line,
/// the second glyph's included (x = 45…60), and of the square's marks (x = 45…56.25).
#[test]
fn a_type3_d0_glyph_under_an_all_zero_font_box_is_measured_by_its_own_marks() {
    let font = vec![
        b"<< /Type /Font /Subtype /Type3 /FontBBox [0 0 0 0] \
          /FontMatrix [0.001 0 0 0.001 0 0] /CharProcs 8 0 R /Encoding 7 0 R \
          /FirstChar 97 /LastChar 98 /Widths [1000 1000] >>"
            .to_vec(),
        b"<< /Type /Encoding /Differences [97 /bar /square] >>".to_vec(),
        b"<< /bar 9 0 R /square 10 0 R >>".to_vec(),
        stream_object("", b"1000 0 d0 0 0 1 rg 0 0 3000 750 re f"),
        stream_object("", b"1000 0 d0 1 0 0 rg 0 0 750 750 re f"),
    ];
    let content = "BT /FT3 15 Tf 30 100 Td (ab) Tj ET";
    let region = [68.0, 95.0, 74.0, 120.0];
    let bytes = page_with("<< /Font << /FT3 6 0 R >> >>", content, region, &font);
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    assert!(
        contains(&out, b"[ -1000(b)] TJ"),
        "the bar went and the square stayed at its own origin: {:?}",
        shown(&out)
    );
    no_mark_meets(&out, region);
    held_outside_and_blank_inside(&bytes, &out, region, &[[30.0, 99.0, 75.5, 112.0]]);
}

/// A measured `d0` glyph whose description strokes inherits the line width in force at the
/// text-showing operator (§9.6.4), so the measure reaches as far as the stroke does: a vertical
/// hairline of glyph space stroked 8 units wide at the page's `w` meets a region 3 units beside it.
#[test]
fn a_measured_d0_glyph_inherits_the_line_width_of_its_invocation() {
    let font = vec![
        b"<< /Type /Font /Subtype /Type3 /FontBBox [0 0 0 0] \
          /FontMatrix [0.001 0 0 0.001 0 0] /CharProcs 8 0 R /Encoding 7 0 R \
          /FirstChar 97 /LastChar 97 /Widths [1000] >>"
            .to_vec(),
        b"<< /Type /Encoding /Differences [97 /stem] >>".to_vec(),
        b"<< /stem 9 0 R >>".to_vec(),
        // A stem at x = 2000 in glyph space: 30 + 2000 × 0.015 = 60 on the page.
        stream_object("", b"1000 0 d0 2000 0 m 2000 750 l S"),
    ];
    // 8 units of the page is 533.3 units of glyph space at 0.015 to the unit, so the stroke
    // reaches 4 units either side of x = 60, and the measure — a whole width, at a miter limit
    // of 1 — 8: into a region that starts at x = 63. At the initial width of 1 it would reach
    // 0.015 units and miss.
    let content = "0 0 1 RG 533.3333 w 1 M BT /FT3 15 Tf 30 100 Td (a) Tj ET";
    let region = [63.0, 95.0, 70.0, 120.0];
    let bytes = page_with("<< /Font << /FT3 6 0 R >> >>", content, region, &font);
    let (report, _) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    let Some(Origin::Redacted { glyphs, .. }) =
        report.outputs.first().map(|output| output.origin.clone())
    else {
        panic!("a redacted origin");
    };
    assert_eq!(
        glyphs, 1,
        "the stem's stroke reaches the region, so its code went"
    );
}

/// A composite font over an embedded `CMap` of the given codespace, with a `/ToUnicode` naming
/// every code the tests below show, and no program, so the text layer is placed from `/DW`.
fn composite_font(codespace: &str, mappings: &[(&str, &str)]) -> Vec<Vec<u8>> {
    let mut cids = String::new();
    let mut chars = String::new();
    for (index, (code, unicode)) in mappings.iter().enumerate() {
        let _ = writeln!(cids, "<{code}> <{code}> {}", index + 1);
        let _ = writeln!(chars, "<{code}> <{unicode}>");
    }
    let cmap = format!(
        "/CIDInit /ProcSet findresource begin 12 dict begin begincmap\n\
         /CMapName /Test def /CMapType 1 def /WMode 0 def\n\
         /CIDSystemInfo << /Registry (Test) /Ordering (Test) /Supplement 0 >> def\n\
         {codespace}\n{} begincidrange\n{cids}endcidrange\n\
         endcmap CMapName currentdict /CMap defineresource pop end end\n",
        mappings.len()
    );
    let unicode = format!(
        "/CIDInit /ProcSet findresource begin 12 dict begin begincmap\n\
         {codespace}\n{} beginbfchar\n{chars}endbfchar\n\
         endcmap CMapName currentdict /CMap defineresource pop end end\n",
        mappings.len()
    );
    vec![
        b"<< /Type /Font /Subtype /Type0 /BaseFont /Test /Encoding 7 0 R \
          /DescendantFonts [8 0 R] /ToUnicode 10 0 R >>"
            .to_vec(),
        stream_object(
            "/Type /CMap /CMapName /Test /WMode 0 \
             /CIDSystemInfo << /Registry (Test) /Ordering (Test) /Supplement 0 >>",
            cmap.as_bytes(),
        ),
        b"<< /Type /Font /Subtype /CIDFontType0 /BaseFont /Test \
          /CIDSystemInfo << /Registry (Test) /Ordering (Test) /Supplement 0 >> \
          /FontDescriptor 9 0 R /DW 1000 >>"
            .to_vec(),
        b"<< /Type /FontDescriptor /FontName /Test /Flags 4 /ItalicAngle 0 /Ascent 800 \
          /Descent -200 /CapHeight 700 /StemV 80 /FontBBox [0 -200 1000 800] >>"
            .to_vec(),
        stream_object("", unicode.as_bytes()),
    ]
}

/// A composite font whose `CMap` is two bytes wide but not `Identity-H`: the removed code takes
/// its own two bytes and no neighbour's (§9.7.6.2).
///
/// Each code advances one em, 10 units at 10 points, so `<1000 1001 1002>` set from x = 20 puts
/// the second code over x = 30…40; the region at x = 32…38 takes that code alone.
#[test]
fn a_two_byte_cmap_s_code_is_removed_with_its_own_two_bytes() {
    let font = composite_font(
        "1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange",
        &[("1000", "0041"), ("1001", "0042"), ("1002", "0043")],
    );
    let region = [32.0, 95.0, 38.0, 115.0];
    let bytes = page_with(
        "<< /Font << /F0 6 0 R >> >>",
        "BT /F0 10 Tf 20 100 Td <100010011002> Tj ET",
        region,
        &font,
    );
    assert_eq!(page_text(&bytes).trim(), "ABC", "the fixture reads back");
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    let text = page_text(&out);
    assert!(
        text.contains('A') && text.contains('C') && !text.contains('B'),
        "the middle code went and its neighbours stayed: {text:?}"
    );
    assert!(
        contains(&out, br"[(\020\000) -1000(\020\002)] TJ"),
        "two bytes went, and the gap is one em: {:?}",
        shown(&out)
    );
}

/// A mixed-length `CMap` — one-byte codes `<00>…<7F>` beside two-byte codes `<8000>…<FFFF>` — is
/// split where its codespace ranges say (§9.7.6.2): removing the two-byte code between two
/// one-byte ones takes exactly its two bytes.
#[test]
fn a_mixed_length_cmap_s_code_is_removed_with_exactly_its_own_bytes() {
    let font = composite_font(
        "2 begincodespacerange\n<00> <7F>\n<8000> <FFFF>\nendcodespacerange",
        &[
            ("41", "0041"),
            ("8142", "0042"),
            ("43", "0043"),
            ("8144", "0044"),
        ],
    );
    // A (x 20…30), B (30…40), C (40…50), D (50…60): the region takes B alone.
    let region = [32.0, 95.0, 38.0, 115.0];
    let bytes = page_with(
        "<< /Font << /F0 6 0 R >> >>",
        "BT /F0 10 Tf 20 100 Td <41814243 8144> Tj ET",
        region,
        &font,
    );
    assert_eq!(page_text(&bytes).trim(), "ABCD", "the fixture reads back");
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    let Some(Origin::Redacted { glyphs, .. }) =
        report.outputs.first().map(|output| output.origin.clone())
    else {
        panic!("a redacted origin");
    };
    assert_eq!(glyphs, 1, "one code went");
    let text = page_text(&out);
    assert!(
        text.contains('A') && text.contains("CD") && !text.contains('B'),
        "the two-byte code went, the one-byte codes either side stayed: {text:?}"
    );
    assert!(
        contains(&out, br"[(A) -1000(C\201D)] TJ"),
        "the bytes kept are exactly the three codes that were not removed: {:?}",
        shown(&out)
    );
}

/// An axial shading's exponential function, red to blue across the page.
const AXIAL_SHADING: &[u8] = b"<< /ShadingType 2 /ColorSpace /DeviceRGB /Coords [20 0 180 0] \
    /Function << /FunctionType 2 /Domain [0 1] /C0 [1 0 0] /C1 [0 0 1] /N 1 >> \
    /Extend [true true] >>";

/// `sh` paints the current clip, so its marks within the region are removed by cutting the clip:
/// the shading is painted through the clip intersected with the region's complement, and the
/// page is identical outside the region and blank inside it (§8.7.4.2, ADR 1351).
#[test]
fn a_shading_painted_with_sh_is_cut_by_its_clip() {
    let region = [60.0, 60.0, 100.0, 100.0];
    let bytes = page_with(
        "<< /Shading << /Sh0 6 0 R >> >>",
        "q 20 20 160 160 re W n /Sh0 sh Q",
        region,
        &[AXIAL_SHADING.to_vec()],
    );
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    assert!(
        contains(&out, b"W n\n/Sh0 sh\nQ"),
        "the shading is painted through a new clip"
    );
    held_outside_and_blank_inside(&bytes, &out, region, &[]);
}

/// A shading whose clip keeps it clear of the region crosses the output byte for byte.
#[test]
fn a_shading_clipped_clear_of_the_region_is_left_alone() {
    let content = "q 20 120 60 60 re W n /Sh0 sh Q";
    let bytes = page_with(
        "<< /Shading << /Sh0 6 0 R >> >>",
        content,
        [100.0, 20.0, 180.0, 80.0],
        &[AXIAL_SHADING.to_vec()],
    );
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    assert!(
        contains(&out, content.as_bytes()),
        "the content is the producer's"
    );
}

/// An axial shading's colour at a parameter lies along a line that "extends indefinitely
/// perpendicular to that axis" (§8.7.4.5.3), so none of its values is located in the region alone
/// — a sampled function's included — and the shading is cut by its clip with its dictionary and
/// its function the producer's (ADR 1363).
#[test]
fn a_shading_through_a_sampled_function_is_cut_by_its_clip() {
    let shading = b"<< /ShadingType 2 /ColorSpace /DeviceGray /Coords [20 0 180 0] \
        /Function 7 0 R /Extend [true true] >>"
        .to_vec();
    let function = stream_object(
        "/FunctionType 0 /Domain [0 1] /Range [0 1] /Size [4] /BitsPerSample 8",
        &[0, 255, 0, 255],
    );
    let region = [60.0, 60.0, 100.0, 100.0];
    let bytes = page_with(
        "<< /Shading << /Sh0 6 0 R >> >>",
        "q 20 20 160 160 re W n /Sh0 sh Q",
        region,
        &[shading, function],
    );
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    assert!(
        contains(&out, &[0, 255, 0, 255]),
        "the function's samples are the producer's"
    );
    held_outside_and_blank_inside(&bytes, &out, region, &[]);
}

/// A soft mask's group is content: text drawn into a `/Luminosity` group is legible through the
/// marks the mask applies to, so it is removed from the group's own stream where the region
/// meets it, and the page is identical outside the region (§12.5.6.23, ADR 1352).
#[test]
fn text_inside_a_soft_mask_group_is_removed() {
    let group = stream_object(
        "/Type /XObject /Subtype /Form /BBox [0 0 200 200] \
         /Group << /S /Transparency /CS /DeviceGray >> /Resources << /Font << /F1 6 0 R >> >>",
        b"1 g 0 0 200 200 re f BT /F1 24 Tf 0 g 60 70 Td (SECRET) Tj ET",
    );
    let region = [55.0, 55.0, 160.0, 100.0];
    let bytes = page_with(
        "<< /ExtGState << /GS0 << /SMask << /Type /Mask /S /Luminosity /G 7 0 R >> >> >> >>",
        "q /GS0 gs 0 0 1 rg 20 20 160 160 re f Q",
        region,
        &[
            b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
            group,
        ],
    );
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    assert!(contains(&bytes, b"SECRET"), "the fixture holds the secret");
    assert!(
        !contains(&out, b"SECRET"),
        "the mask's text is gone from the file"
    );
    held_outside_and_blank_inside(&bytes, &out, region, &[]);
}

/// A stroke no stroking colour operator has set is painted in Table 51's initial black, and is
/// cut like any other: the surviving outline is filled with `0 g`.
#[test]
fn a_stroke_in_the_initial_colour_is_cut() {
    let region = [80.0, 80.0, 120.0, 120.0];
    let bytes = page_with("<< >>", "2 J 10 w 20 100 m 180 100 l S", region, &[]);
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    assert!(
        contains(&out, b"0 g\n"),
        "the initial colour is stated for the fill"
    );
    held_outside_and_blank_inside(&bytes, &out, region, &[]);
}

/// `SC` with no `CS` before it sets a colour in the stroking space's initial `DeviceGray`,
/// whatever the non-stroking space has become, so the fill that restates it names that space.
#[test]
fn a_stroking_colour_set_in_the_initial_space_is_restated_in_it() {
    let region = [80.0, 80.0, 120.0, 120.0];
    let bytes = page_with(
        "<< >>",
        "1 0 0 rg 0.5 SC 2 J 10 w 20 100 m 180 100 l S 20 150 40 20 re f",
        region,
        &[],
    );
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    assert!(
        contains(&out, b"/DeviceGray cs\n0.5 sc\n"),
        "the space is restated before the colour"
    );
    held_outside_and_blank_inside(&bytes, &out, region, &[]);
}

/// A stroke whose `/CA` differs from the fill's `/ca` is cut, and the surviving outline is filled
/// under a graphics state stating the stroke's alpha as the fill's (§11.6.4.4), so it composites
/// exactly as the stroke did: identical outside the region, blank inside.
#[test]
fn a_stroke_whose_alpha_differs_from_the_fill_s_is_cut_at_its_own_alpha() {
    let region = [80.0, 80.0, 120.0, 120.0];
    let bytes = page_with(
        "<< /ExtGState << /GS0 << /CA 0.4 /ca 1 >> >> >>",
        "/GS0 gs 1 0 0 RG 2 J 10 w 20 100 m 180 100 l S 0 0 1 rg 20 150 40 20 re f",
        region,
        &[],
    );
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    assert!(
        contains(&out, b"/RedactStroke1 gs\n"),
        "the outline is filled under the restated alpha"
    );
    let document = Document::open_with_limits(out.clone(), Limits::DEFAULT).expect("it opens");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let states = document.get_key(&page.resources, "ExtGState");
    let state = states
        .as_dict()
        .and_then(|dict| dict.get("RedactStroke1"))
        .map(|state| document.resolve(state))
        .expect("the page's resources gain the state");
    let alpha = state
        .as_dict()
        .and_then(|dict| dict.get("ca"))
        .and_then(Object::as_number)
        .expect("a fill alpha");
    assert!(
        (alpha - 0.4).abs() < 1e-6,
        "the stroke's own alpha: {alpha}"
    );
    assert!(
        states
            .as_dict()
            .is_some_and(|dict| dict.get("GS0").is_some()),
        "the producer's own states are kept"
    );
    held_outside_and_blank_inside(&bytes, &out, region, &[]);
}

/// A stroke drawn inside a form under an overprint the fill does not share is restated in the
/// form's own resources — its content names the new state, so the form states it.
#[test]
fn a_stroke_whose_overprint_differs_is_restated_in_the_form_s_resources() {
    let form = stream_object(
        "/Type /XObject /Subtype /Form /BBox [0 0 200 200] \
         /Resources << /ExtGState << /GS0 << /OP true /op false >> >> >>",
        b"/GS0 gs 0 0 0 1 K 2 J 10 w 20 100 m 180 100 l S",
    );
    let region = [80.0, 80.0, 120.0, 120.0];
    let bytes = page_with(
        "<< /XObject << /Fm0 6 0 R >> >>",
        "/Fm0 Do",
        region,
        &[form],
    );
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    assert!(
        contains(&out, b"/RedactStroke1 gs\n"),
        "the outline is filled under /op true"
    );
    held_outside_and_blank_inside(&bytes, &out, region, &[]);
}

/// A path filled with a shading pattern whose shading is a gradient law is cut like any fill, and
/// the pattern carried with it holds nothing of the region's own.
#[test]
fn a_path_filled_with_an_axial_shading_pattern_is_cut() {
    let region = [60.0, 60.0, 100.0, 100.0];
    let mut pattern = b"<< /PatternType 2 /Shading ".to_vec();
    pattern.extend_from_slice(AXIAL_SHADING);
    pattern.extend_from_slice(b" >>");
    let bytes = page_with(
        "<< /Pattern << /P0 6 0 R >> >>",
        "/Pattern cs /P0 scn 20 20 160 160 re f",
        region,
        &[pattern],
    );
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    held_outside_and_blank_inside(&bytes, &out, region, &[]);
}

/// A path filled with a shading pattern whose radial shading's inner circles lie inside the
/// region is cut, and the pattern it carries past the cut is written afresh for the page with those
/// circles' samples destroyed (§8.7.3.1's pattern matrix places them, ADR 1363).
#[test]
fn a_path_filled_with_a_sampled_shading_pattern_loses_the_region_s_samples() {
    let mut objects = sampled_radial("false false");
    let shading = objects.remove(0);
    let mut pattern = b"<< /PatternType 2 /Shading ".to_vec();
    pattern.extend_from_slice(&shading);
    pattern.extend_from_slice(b" >>");
    let region = [80.0, 80.0, 120.0, 120.0];
    let bytes = page_with(
        "<< /Pattern << /P0 6 0 R >> >>",
        "/Pattern cs /P0 scn 20 20 160 160 re f",
        region,
        &[pattern, objects.remove(0)],
    );
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    let original: Vec<u8> = (0..17u8).map(|k| 40 + k * 12).collect();
    assert!(contains(&bytes, &original), "the fixture holds the table");
    assert!(
        !contains(&out, &original),
        "the table with the inner circles' samples is gone from the file"
    );
    held_outside_and_blank_inside(&bytes, &out, region, &[]);
}

// --- A vertical CMap, a d0 glyph's own marks, located shading data and a form met twice (ADR 1363)

/// The placed quadrilaterals of the first page, in the order the interpreter placed its codes.
fn placed_quads(bytes: &[u8]) -> Vec<[f32; 8]> {
    let document = Document::open_with_limits(bytes.to_vec(), Limits::DEFAULT).expect("it opens");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    pdf_model::interpret(&document, &page)
        .text_layer
        .iter()
        .map(|placed| placed.quad)
        .collect()
}

/// A composite font writing vertically through an embedded `CMap` of `/WMode 1`, mapping the
/// codes `<0078>`…`<007A>` to CIDs 120…122, whose descendant states §9.7.4.3's EXAMPLE 3 for CID
/// 120 — `/W2 [120 [-1000 250 772]]` — and a longer displacement for CIDs 121 and 122, with no
/// program, so the text layer is placed from the metrics and read back through `/ToUnicode`.
fn vertical_font() -> Vec<Vec<u8>> {
    let codespace = "1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange";
    let cmap = format!(
        "/CIDInit /ProcSet findresource begin 12 dict begin begincmap\n\
         /CMapName /TestV def /CMapType 1 def /WMode 1 def\n\
         /CIDSystemInfo << /Registry (Test) /Ordering (Test) /Supplement 0 >> def\n\
         {codespace}\n1 begincidrange\n<0078> <007A> 120\nendcidrange\n\
         endcmap CMapName currentdict /CMap defineresource pop end end\n"
    );
    let unicode = format!(
        "/CIDInit /ProcSet findresource begin 12 dict begin begincmap\n\
         {codespace}\n1 beginbfrange\n<0078> <007A> <0058>\nendbfrange\n\
         endcmap CMapName currentdict /CMap defineresource pop end end\n"
    );
    vec![
        b"<< /Type /Font /Subtype /Type0 /BaseFont /Test /Encoding 7 0 R \
          /DescendantFonts [8 0 R] /ToUnicode 10 0 R >>"
            .to_vec(),
        stream_object(
            "/Type /CMap /CMapName /TestV /WMode 1 \
             /CIDSystemInfo << /Registry (Test) /Ordering (Test) /Supplement 0 >>",
            cmap.as_bytes(),
        ),
        b"<< /Type /Font /Subtype /CIDFontType0 /BaseFont /Test \
          /CIDSystemInfo << /Registry (Test) /Ordering (Test) /Supplement 0 >> \
          /FontDescriptor 9 0 R /DW 1000 /DW2 [880 -1000] \
          /W2 [120 [-1000 250 772] 121 122 -1500 250 772] >>"
            .to_vec(),
        b"<< /Type /FontDescriptor /FontName /Test /Flags 4 /ItalicAngle 0 /Ascent 800 \
          /Descent -200 /CapHeight 700 /StemV 80 /FontBBox [0 -200 1000 800] >>"
            .to_vec(),
        stream_object("", unicode.as_bytes()),
    ]
}

/// In writing mode 1 the gap a removed code leaves is §9.4.4's `ty`, from the glyph's own `w1`
/// (§9.7.4.3): CID 121 moves the pen 15 units down at 10 points, so its removal is restored by a
/// `TJ` number of 1500 thousandths — not the 1000 of `/DW2`, and not a horizontal width — and the
/// code after it is placed exactly where it was.
#[test]
fn a_vertical_cmap_s_removed_code_restores_its_own_vertical_displacement() {
    // CID 120 from y = 150 (box 140.28…150.28), CID 121 from 140 (130.28…140.28), CID 122 from
    // 125: the region at y = 131…139 meets the middle code alone.
    let region = [95.0, 131.0, 110.0, 139.0];
    let bytes = page_with(
        "<< /Font << /F0 6 0 R >> >>",
        "BT /F0 10 Tf 100 150 Td <00780079007A> Tj ET",
        region,
        &vertical_font(),
    );
    let before = placed_quads(&bytes);
    assert_eq!(before.len(), 3, "the fixture places its three codes");
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    assert!(
        contains(&out, br"[(\000x) 1500(\000z)] TJ"),
        "the middle code's two bytes went and its 15-unit fall is restored: {:?}",
        shown(&out)
    );
    let text = page_text(&out);
    assert!(
        text.contains('X') && text.contains('Z') && !text.contains('Y'),
        "the middle code is gone from the text: {text:?}"
    );
    let after = placed_quads(&out);
    assert_eq!(after.len(), 2);
    for (moved, stayed) in after[0].iter().zip(before[0]) {
        assert!(
            (moved - stayed).abs() < 1e-6,
            "the first code is where it was"
        );
    }
    for (moved, stayed) in after[1].iter().zip(before[2]) {
        assert!(
            (moved - stayed).abs() < 1e-3,
            "the third code is where it was: {:?} against {:?}",
            after[1],
            before[2]
        );
    }
}

/// A one-page 200 × 200 PDF like [`page_with`], whose `/Redact` annotation is given whole.
fn page_with_annotation(
    resources: &str,
    content: &str,
    annotation: &str,
    extras: &[Vec<u8>],
) -> Vec<u8> {
    let mut objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources {resources} \
             /Contents 4 0 R /Annots [5 0 R] >>"
        )
        .into_bytes(),
        stream_object("", content.as_bytes()),
        annotation.as_bytes().to_vec(),
    ];
    objects.extend(extras.iter().cloned());
    assemble_bytes(&objects)
}

/// A blue square form, 40 units on a side, drawn twice.
fn square_form() -> Vec<u8> {
    stream_object(
        "/Type /XObject /Subtype /Form /BBox [0 0 40 40]",
        b"0 0 1 rg 0 0 40 40 re f",
    )
}

/// A form drawn twice that the region meets at one placement only: the placement it missed keeps
/// drawing the producer's form, and the one it met draws a copy of its own with the region's marks
/// cut out, named in the page's resources (§8.10.1, ADR 1363).
#[test]
fn a_form_drawn_twice_and_met_once_is_copied_for_the_placement_met() {
    let region = [140.0, 110.0, 170.0, 170.0];
    let bytes = page_with(
        "<< /XObject << /Fm0 6 0 R >> >>",
        "q 1 0 0 1 20 20 cm /Fm0 Do Q q 1 0 0 1 120 120 cm /Fm0 Do Q",
        region,
        &[square_form()],
    );
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    assert!(
        contains(
            &out,
            b"q 1 0 0 1 20 20 cm /Fm0 Do Q q 1 0 0 1 120 120 cm /RedactForm1 Do Q"
        ),
        "the placement met draws its own copy, the other the producer's form"
    );
    assert!(
        contains(&out, b"0 0 1 rg 0 0 40 40 re f"),
        "the producer's form is still drawn where the region missed it"
    );
    held_outside_and_blank_inside(&bytes, &out, region, &[]);
}

/// A form drawn twice that two regions meet differently: the first placement's edit takes the
/// form's own place and the second's is a copy, so the producer's uncut square is gone from the
/// file and each placement is cut by its own region alone.
#[test]
fn a_form_drawn_twice_and_met_differently_is_cut_each_way() {
    let first = [30.0, 10.0, 50.0, 70.0];
    let second = [110.0, 130.0, 170.0, 150.0];
    let annotation = "<< /Type /Annot /Subtype /Redact /Rect [30 10 170 150] \
        /QuadPoints [30 70 50 70 30 10 50 10 110 150 170 150 110 130 170 130] >>";
    let bytes = page_with_annotation(
        "<< /XObject << /Fm0 6 0 R >> >>",
        "q 1 0 0 1 20 20 cm /Fm0 Do Q q 1 0 0 1 120 120 cm /Fm0 Do Q",
        annotation,
        &[square_form()],
    );
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    assert!(
        contains(&out, b"/Fm0 Do Q q 1 0 0 1 120 120 cm /RedactForm1 Do Q"),
        "the second placement draws a copy of its own"
    );
    assert!(
        !contains(&out, b"0 0 40 40 re f"),
        "the uncut square is in the file nowhere"
    );
    held_outside_and_blank_inside(&bytes, &out, first, &[second]);
    held_outside_and_blank_inside(&bytes, &out, second, &[first]);
}

/// A form drawn twice that two regions meet differently is written as two streams, and each
/// leaves out the form's §14.5 `/PieceInfo` and `/LastModified` (ADR 3717); the report names the
/// form once, as the one object whose entries they are, not once per stream (ADR 1363).
#[test]
fn a_form_written_as_two_streams_is_reported_once() {
    let annotation = "<< /Type /Annot /Subtype /Redact /Rect [30 10 170 150] \
        /QuadPoints [30 70 50 70 30 10 50 10 110 150 170 150 110 130 170 130] >>";
    let form = stream_object(
        "/Type /XObject /Subtype /Form /BBox [0 0 40 40] /LastModified (D:20240101000000Z) \
         /PieceInfo << /Example << /LastModified (D:20240101000000Z) /Private 1 >> >>",
        b"0 0 1 rg 0 0 40 40 re f",
    );
    let bytes = page_with_annotation(
        "<< /XObject << /Fm0 6 0 R >> >>",
        "q 1 0 0 1 20 20 cm /Fm0 Do Q q 1 0 0 1 120 120 cm /Fm0 Do Q",
        annotation,
        &[form],
    );
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    assert!(contains(&out, b"/RedactForm1 Do"), "the form is split");
    let named = report
        .departures
        .iter()
        .map(|departure| departure.detail.matches("form XObject 6's").count())
        .sum::<usize>();
    assert_eq!(named, 1, "{:#?}", report.departures);
    assert!(
        !contains(&out, b"/PieceInfo"),
        "neither stream carries the private data"
    );
}

/// A tagged form drawn twice, one placement partly under the region: that placement is written
/// as a copy of its own (ADR 1363), and the element marking the form's sequence, which names the
/// form by `/Stm`, is given a second reference naming the copy by the copy's number — the copy's
/// sequence still shows part of what it marks, and no other reference reaches it (§14.7.5.2, ADR
/// 3811). The form's own stream is still drawn whole at the placement missed, so the element is
/// not said to have lost all of its content.
#[test]
fn a_placement_copy_is_named_to_the_structure_tree_by_its_own_number() {
    let objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 8 0 R /MarkInfo << /Marked true >> >>"
            .to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << /XObject << /Fm0 \
          6 0 R >> >> /Contents 4 0 R /Annots [5 0 R] >>"
            .to_vec(),
        stream_object(
            "",
            b"q 1 0 0 1 20 20 cm /Fm0 Do Q q 1 0 0 1 20 120 cm /Fm0 Do Q",
        ),
        b"<< /Type /Annot /Subtype /Redact /Rect [15 125 60 150] >>".to_vec(),
        stream_object(
            "/Type /XObject /Subtype /Form /BBox [0 0 150 30] /Resources << /Font << /F1 7 0 R \
             >> >>",
            b"/Span <</MCID 0>> BDC BT /F1 12 Tf 0 10 Td (AAAA) Tj 60 0 Td (BBBB) Tj ET EMC",
        ),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
        b"<< /Type /StructTreeRoot /K [9 0 R] >>".to_vec(),
        b"<< /Type /StructElem /S /Span /P 8 0 R /Pg 3 0 R /K << /Type /MCR /Stm 6 0 R /MCID 0 \
          >> /ActualText (AAAA BBBB) >>"
            .to_vec(),
    ];
    let (report, out) = redact(&assemble_bytes(&objects));
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    let document = Document::open_with_limits(out, Limits::DEFAULT).expect("it opens");
    let catalog = document.catalog().expect("a catalog");
    let root = document.get_key(&catalog, "StructTreeRoot");
    let Object::Array(top) = document.get_key(root.as_dict().expect("a root"), "K") else {
        panic!("the root's /K is an array");
    };
    let element = document.resolve(&top[0]);
    let element = element.as_dict().expect("the element");
    assert!(
        element.get("ActualText").is_none(),
        "the replacement is carried"
    );
    let Object::Array(items) = document.get_key(element, "K") else {
        panic!("the element's /K is not a list of two references: {element:?}");
    };
    let shown: Vec<String> = items
        .iter()
        .map(|item| {
            let item = document.resolve(item);
            let stream = document.get_key(item.as_dict().expect("a reference"), "Stm");
            let data = document
                .decoded_stream_data(stream.as_stream().expect("a form"))
                .expect("it decodes");
            String::from_utf8_lossy(&data).into_owned()
        })
        .collect();
    assert_eq!(shown.len(), 2, "{shown:#?}");
    assert!(
        shown[0].contains("AAAA") && shown[0].contains("BBBB"),
        "the first names the producer's form, drawn where the region missed it: {shown:#?}"
    );
    assert!(
        !shown[1].contains("AAAA") && shown[1].contains("BBBB"),
        "the second names the copy, which keeps what the region left: {shown:#?}"
    );
    let details: Vec<&str> = report
        .departures
        .iter()
        .map(|departure| departure.detail.as_str())
        .collect();
    assert!(
        details
            .iter()
            .any(|detail| detail.contains("structure element 9") && detail.contains("part of")),
        "{details:#?}"
    );
}

/// A tagged form two pages inherit (§7.7.3.4) and only the redacted page draws, its one sequence
/// partly under the region: the page's copy takes the original's place (ADR 3861), so the sequence
/// the region left is in the original's own stream, where the producer's marked-content reference
/// already names it, and the element is given no second reference to the same stream and
/// identifier (§14.7.5.2's one reference per content item; 2391-Y14).
#[test]
fn an_adopted_tagged_form_is_named_once_by_its_own_reference() {
    let objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 9 0 R /MarkInfo << /Marked true >> >>"
            .to_vec(),
        b"<< /Type /Pages /Kids [3 0 R 7 0 R] /Count 2 /Resources << /XObject << /Fm1 6 0 R >> \
          >> >>"
            .to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R /Annots [5 0 R] >>"
            .to_vec(),
        stream_object("", b"q 1 0 0 1 20 120 cm /Fm1 Do Q"),
        b"<< /Type /Annot /Subtype /Redact /Rect [15 125 60 150] >>".to_vec(),
        stream_object(
            "/Type /XObject /Subtype /Form /BBox [0 0 150 30] /StructParents 1 /Resources << \
             /Font << /F1 8 0 R >> >>",
            b"/Span <</MCID 0>> BDC BT /F1 12 Tf 0 10 Td (AAAA) Tj 60 0 Td (BBBB) Tj ET EMC",
        ),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 10 0 R >>".to_vec(),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
        b"<< /Type /StructTreeRoot /K [11 0 R] /ParentTree 12 0 R /ParentTreeNextKey 2 >>".to_vec(),
        stream_object("", b"0 0 1 rg 20 20 50 50 re f"),
        b"<< /Type /StructElem /S /Span /P 9 0 R /Pg 3 0 R /K << /Type /MCR /Stm 6 0 R /MCID 0 \
          >> >>"
            .to_vec(),
        b"<< /Nums [1 [11 0 R]] >>".to_vec(),
    ];
    let bytes = assemble_bytes(&objects);
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    assert!(
        !any_stream_holds(&out, b"AAAA"),
        "the form took the edit in its place"
    );
    let document = Document::open_with_limits(out, Limits::DEFAULT).expect("it opens");
    let catalog = document.catalog().expect("a catalog");
    let root = document.get_key(&catalog, "StructTreeRoot");
    let Object::Array(top) = document.get_key(root.as_dict().expect("a root"), "K") else {
        panic!("the root's /K is an array");
    };
    let element = document.resolve(&top[0]);
    let element = element.as_dict().expect("the element");
    let named = streams_named(&document, element);
    assert_eq!(
        named.len(),
        1,
        "one reference to the one sequence: {element:?}"
    );
}

/// A page drawing a tagged form of two sequences twice, the second placement's first sequence
/// under a redaction; the form states `/StructParents 1`, the page 0, and the parent tree's root
/// holds `/Nums` with `/ParentTreeNextKey 2`.
fn a_tagged_form_of_two_sequences_drawn_twice() -> Vec<u8> {
    let objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 8 0 R /MarkInfo << /Marked true >> >>"
            .to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << /XObject << /Fm0 \
          6 0 R >> >> /Contents 4 0 R /Annots [5 0 R] /StructParents 0 >>"
            .to_vec(),
        stream_object(
            "",
            b"q 1 0 0 1 20 20 cm /Fm0 Do Q q 1 0 0 1 20 120 cm /Fm0 Do Q",
        ),
        b"<< /Type /Annot /Subtype /Redact /Rect [15 125 60 150] >>".to_vec(),
        stream_object(
            "/Type /XObject /Subtype /Form /BBox [0 0 150 30] /StructParents 1 /Resources << \
             /Font << /F1 7 0 R >> >>",
            b"/Span <</MCID 0>> BDC BT /F1 12 Tf 0 10 Td (AAAA) Tj ET EMC /Span <</MCID 1>> BDC \
              BT /F1 12 Tf 60 10 Td (BBBB) Tj ET EMC",
        ),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
        b"<< /Type /StructTreeRoot /K [9 0 R 10 0 R] /ParentTree 11 0 R /ParentTreeNextKey 2 >>"
            .to_vec(),
        b"<< /Type /StructElem /S /Span /P 8 0 R /Pg 3 0 R /K << /Type /MCR /Stm 6 0 R /MCID 0 \
          >> /ActualText (AAAA) >>"
            .to_vec(),
        b"<< /Type /StructElem /S /Span /P 8 0 R /Pg 3 0 R /K << /Type /MCR /Stm 6 0 R /MCID 1 \
          >> >>"
            .to_vec(),
        b"<< /Nums [0 [] 1 [9 0 R 10 0 R]] >>".to_vec(),
    ];
    assemble_bytes(&objects)
}

/// The `/Stm` of each marked-content reference in `element`'s `/K`.
fn streams_named(
    document: &Document,
    element: &pdf_syntax::object::Dictionary,
) -> Vec<Option<pdf_syntax::ObjectId>> {
    let stream = |item: &Object| {
        let item = document.resolve(item);
        item.as_dict()
            .and_then(|item| item.get("Stm")?.as_reference())
    };
    match document.get_key(element, "K") {
        Object::Array(items) => items.iter().map(stream).collect(),
        other => vec![stream(&other)],
    }
}

/// A tagged form drawn twice, the region taking one of its two sequences whole at one placement:
/// that placement's copy is given a parent-tree key and entry of its own (§14.7.5.4, Table 359,
/// ADR 3846) from `/ParentTreeNextKey`, its entry the form's with a null for the sequence it no
/// longer holds. The form's own key and entry, which the placement the region missed still
/// finds its elements by, are as the producer wrote them, and the element of the sequence the
/// copy kept names the copy as one content item more.
#[test]
fn a_placement_copy_is_given_a_parent_tree_entry_of_its_own() {
    let (report, out) = redact(&a_tagged_form_of_two_sequences_drawn_twice());
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    let document = Document::open_with_limits(out, Limits::DEFAULT).expect("it opens");
    let catalog = document.catalog().expect("a catalog");
    let root = document.get_key(&catalog, "StructTreeRoot");
    let root = root.as_dict().expect("a root");
    let Object::Array(top) = document.get_key(root, "K") else {
        panic!("the root's /K is an array");
    };
    let (kept, cut) = (document.resolve(&top[1]), document.resolve(&top[0]));
    let (kept, cut) = (kept.as_dict().expect("kept"), cut.as_dict().expect("cut"));
    // The two streams, told apart by what they show.
    let streams: Vec<(pdf_syntax::ObjectId, String, Option<i64>)> = (1..64)
        .filter_map(|number| {
            let id = pdf_syntax::ObjectId {
                number,
                generation: 0,
            };
            let object = document.get(id);
            let stream = object.as_stream()?;
            let data = document.decoded_stream_data(stream)?;
            let text = String::from_utf8_lossy(&data).into_owned();
            text.contains("BBBB").then(|| {
                let key = document.get_key(&stream.dict, "StructParents").as_integer();
                (id, text, key)
            })
        })
        .collect();
    assert_eq!(streams.len(), 2, "the form and one copy: {streams:#?}");
    let form = streams.iter().find(|(_, text, _)| text.contains("AAAA"));
    let copy = streams.iter().find(|(_, text, _)| !text.contains("AAAA"));
    let (Some(form), Some(copy)) = (form, copy) else {
        panic!("the form keeps both sequences and the copy only the second: {streams:#?}");
    };
    assert_eq!(form.2, Some(1), "the form keeps the producer's key");
    assert_eq!(copy.2, Some(2), "the copy takes /ParentTreeNextKey");
    assert_eq!(
        document.get_key(root, "ParentTreeNextKey").as_integer(),
        Some(3)
    );
    let tree = document.get_key(root, "ParentTree");
    let Object::Array(nums) = document.get_key(tree.as_dict().expect("a parent tree"), "Nums")
    else {
        panic!("the parent tree's root holds /Nums");
    };
    let entry = |key: i64| -> Vec<Object> {
        let at = nums
            .iter()
            .position(|item| item.as_integer() == Some(key))
            .expect("the key is in the tree");
        document
            .resolve(&nums[at + 1])
            .as_array()
            .expect("an array")
            .to_vec()
    };
    let element = |object: &Object| object.as_reference();
    let (kept_id, cut_id) = (top[1].as_reference(), top[0].as_reference());
    let producer = entry(1);
    assert_eq!(
        producer.iter().map(element).collect::<Vec<_>>(),
        vec![cut_id, kept_id],
        "the form's entry is as the producer wrote it"
    );
    let own = entry(2);
    assert_eq!(own.len(), 2, "{own:?}");
    assert_eq!(
        own[0],
        Object::Null,
        "the sequence the copy lost is found nowhere"
    );
    assert_eq!(
        element(&own[1]),
        kept_id,
        "the sequence it kept finds its element"
    );
    // The element of the kept sequence names the copy. The other names the form alone, which
    // the placement the region missed still draws whole, so its description still describes what
    // that placement shows: the copy holds none of its content (ADR 3925).
    assert_eq!(
        streams_named(&document, kept),
        vec![Some(form.0), Some(copy.0)]
    );
    assert_eq!(streams_named(&document, cut), vec![Some(form.0)]);
    assert!(
        cut.get("ActualText").is_some(),
        "the replacement of what the form shows is kept"
    );
}

/// Each stream of `document` whose decoded data holds `marker`, with its data and its
/// `/StructParents`.
fn streams_holding(
    document: &Document,
    marker: &str,
) -> Vec<(pdf_syntax::ObjectId, String, Option<i64>)> {
    (1..64)
        .filter_map(|number| {
            let id = pdf_syntax::ObjectId {
                number,
                generation: 0,
            };
            let object = document.get(id);
            let stream = object.as_stream()?;
            let data = document.decoded_stream_data(stream)?;
            let text = String::from_utf8_lossy(&data).into_owned();
            text.contains(marker).then(|| {
                let key = document.get_key(&stream.dict, "StructParents").as_integer();
                (id, text, key)
            })
        })
        .collect()
}

/// The value under `key` in the `/Nums` of `node`, read as an array.
fn entry_in(document: &Document, node: &pdf_syntax::object::Dictionary, key: i64) -> Vec<Object> {
    let nums = document.get_key(node, "Nums");
    let nums = nums.as_array().expect("the node holds /Nums");
    let at = nums
        .iter()
        .position(|item| item.as_integer() == Some(key))
        .expect("the key is in the node");
    document
        .resolve(&nums[at + 1])
        .as_array()
        .expect("an array")
        .to_vec()
}

/// Two pages drawing one tagged form of two sequences, the first page's first sequence under a
/// redaction; the form states `/StructParents 2`, and the element of its second sequence names
/// the second page as its `/Pg`.
fn a_tagged_form_shared_by_two_pages() -> Vec<u8> {
    let objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 9 0 R /MarkInfo << /Marked true >> >>"
            .to_vec(),
        b"<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << /XObject << /Fm0 \
          7 0 R >> >> /Contents 5 0 R /Annots [6 0 R] /StructParents 0 >>"
            .to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << /XObject << /Fm0 \
          7 0 R >> >> /Contents 13 0 R /StructParents 1 >>"
            .to_vec(),
        stream_object("", b"q 1 0 0 1 20 120 cm /Fm0 Do Q"),
        b"<< /Type /Annot /Subtype /Redact /Rect [15 125 60 150] >>".to_vec(),
        stream_object(
            "/Type /XObject /Subtype /Form /BBox [0 0 150 30] /StructParents 2 /Resources << \
             /Font << /F1 8 0 R >> >>",
            b"/Span <</MCID 0>> BDC BT /F1 12 Tf 0 10 Td (AAAA) Tj ET EMC /Span <</MCID 1>> BDC \
              BT /F1 12 Tf 60 10 Td (BBBB) Tj ET EMC",
        ),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
        b"<< /Type /StructTreeRoot /K [10 0 R 11 0 R] /ParentTree 12 0 R /ParentTreeNextKey 3 >>"
            .to_vec(),
        b"<< /Type /StructElem /S /Span /P 9 0 R /Pg 3 0 R /K << /Type /MCR /Stm 7 0 R /MCID 0 \
          >> /ActualText (AAAA) >>"
            .to_vec(),
        b"<< /Type /StructElem /S /Span /P 9 0 R /Pg 4 0 R /K << /Type /MCR /Stm 7 0 R /MCID 1 \
          >> >>"
            .to_vec(),
        b"<< /Nums [0 [] 1 [] 2 [10 0 R 11 0 R]] >>".to_vec(),
        stream_object("", b"q 1 0 0 1 20 120 cm /Fm0 Do Q"),
    ];
    assemble_bytes(&objects)
}

/// A tagged form two pages draw, redacted on one: the page's copy of the form (ADR 1196) is given
/// a parent-tree key and entry of its own (§14.7.5.4, Table 359, ADR 3849), its entry the form's
/// with a null for the sequence the copy no longer holds. The form, which the other page still
/// draws, keeps the producer's key, entry and elements: the redaction on one page leaves the
/// other page's structure as the producer wrote it, and the element of the sequence the copy
/// kept names the copy, whatever page its reference to the form states.
#[test]
fn a_shared_form_copied_for_one_page_is_given_a_parent_tree_entry_of_its_own() {
    let (report, out) = redact(&a_tagged_form_shared_by_two_pages());
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    let document = Document::open_with_limits(out, Limits::DEFAULT).expect("it opens");
    let catalog = document.catalog().expect("a catalog");
    let root = document.get_key(&catalog, "StructTreeRoot");
    let root = root.as_dict().expect("a root");
    let Object::Array(top) = document.get_key(root, "K") else {
        panic!("the root's /K is an array");
    };
    let (cut, kept) = (document.resolve(&top[0]), document.resolve(&top[1]));
    let (cut, kept) = (cut.as_dict().expect("cut"), kept.as_dict().expect("kept"));
    let streams = streams_holding(&document, "BBBB");
    assert_eq!(streams.len(), 2, "the form and one copy: {streams:#?}");
    let form = streams.iter().find(|(_, text, _)| text.contains("AAAA"));
    let copy = streams.iter().find(|(_, text, _)| !text.contains("AAAA"));
    let (Some(form), Some(copy)) = (form, copy) else {
        panic!("the form keeps both sequences and the copy only the second: {streams:#?}");
    };
    assert_eq!(form.2, Some(2), "the form keeps the producer's key");
    assert_eq!(copy.2, Some(3), "the copy takes /ParentTreeNextKey");
    assert_eq!(
        document.get_key(root, "ParentTreeNextKey").as_integer(),
        Some(4)
    );
    // The second page still draws the producer's form.
    let pages = pdf_model::Pages::new(&document);
    let second = pages.get(1).expect("page two");
    let resources = document.get_key(&second.dict, "Resources");
    let xobjects = document.get_key(resources.as_dict().expect("resources"), "XObject");
    assert_eq!(
        xobjects
            .as_dict()
            .expect("xobjects")
            .get("Fm0")
            .and_then(Object::as_reference),
        Some(form.0),
        "the other page draws the form"
    );
    let tree = document.get_key(root, "ParentTree");
    let tree = tree.as_dict().expect("a parent tree");
    let element = |object: &Object| object.as_reference();
    let (cut_id, kept_id) = (top[0].as_reference(), top[1].as_reference());
    assert_eq!(
        entry_in(&document, tree, 2)
            .iter()
            .map(element)
            .collect::<Vec<_>>(),
        vec![cut_id, kept_id],
        "the form's entry is as the producer wrote it"
    );
    let own = entry_in(&document, tree, 3);
    assert_eq!(own.len(), 2, "{own:?}");
    assert_eq!(
        own[0],
        Object::Null,
        "the sequence the copy lost is found nowhere"
    );
    assert_eq!(
        element(&own[1]),
        kept_id,
        "the sequence it kept finds its element"
    );
    // The other page's sequence keeps its element, which names the form and nothing else; the
    // kept sequence's element names the form and the copy.
    assert_eq!(streams_named(&document, cut), vec![Some(form.0)]);
    assert_eq!(
        streams_named(&document, kept),
        vec![Some(form.0), Some(copy.0)]
    );
}

/// [`a_tagged_form_of_two_sequences_drawn_twice`] with the parent tree written directly inside
/// the structure tree root, its one leaf an object under the root's `/Kids`.
fn a_tagged_form_drawn_twice_under_a_parent_tree_of_kids_held_in_the_root() -> Vec<u8> {
    let objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 8 0 R /MarkInfo << /Marked true >> >>"
            .to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << /XObject << /Fm0 \
          6 0 R >> >> /Contents 4 0 R /Annots [5 0 R] /StructParents 0 >>"
            .to_vec(),
        stream_object(
            "",
            b"q 1 0 0 1 20 20 cm /Fm0 Do Q q 1 0 0 1 20 120 cm /Fm0 Do Q",
        ),
        b"<< /Type /Annot /Subtype /Redact /Rect [15 125 60 150] >>".to_vec(),
        stream_object(
            "/Type /XObject /Subtype /Form /BBox [0 0 150 30] /StructParents 1 /Resources << \
             /Font << /F1 7 0 R >> >>",
            b"/Span <</MCID 0>> BDC BT /F1 12 Tf 0 10 Td (AAAA) Tj ET EMC /Span <</MCID 1>> BDC \
              BT /F1 12 Tf 60 10 Td (BBBB) Tj ET EMC",
        ),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
        b"<< /Type /StructTreeRoot /K [9 0 R 10 0 R] /ParentTree << /Kids [11 0 R] >> \
          /ParentTreeNextKey 2 >>"
            .to_vec(),
        b"<< /Type /StructElem /S /Span /P 8 0 R /Pg 3 0 R /K << /Type /MCR /Stm 6 0 R /MCID 0 \
          >> >>"
            .to_vec(),
        b"<< /Type /StructElem /S /Span /P 8 0 R /Pg 3 0 R /K << /Type /MCR /Stm 6 0 R /MCID 1 \
          >> >>"
            .to_vec(),
        b"<< /Limits [0 1] /Nums [0 [] 1 [9 0 R 10 0 R]] >>".to_vec(),
    ];
    assemble_bytes(&objects)
}

/// A parent tree the structure tree root holds directly, with `/Kids`: the placement copy's new
/// entry goes into one new leaf with `/Limits`, an object whose reference is added after the
/// producer's kids in the root's own `/ParentTree` (Table 37 asks `/Kids` to hold indirect
/// references and `/Limits` of every leaf; ADR 3850). The producer's leaf is not rewritten.
#[test]
fn a_parent_tree_of_kids_held_in_the_root_takes_the_copy_s_entry_in_a_new_leaf() {
    let (report, out) =
        redact(&a_tagged_form_drawn_twice_under_a_parent_tree_of_kids_held_in_the_root());
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    let document = Document::open_with_limits(out, Limits::DEFAULT).expect("it opens");
    let catalog = document.catalog().expect("a catalog");
    let root = document.get_key(&catalog, "StructTreeRoot");
    let root = root.as_dict().expect("a root");
    let streams = streams_holding(&document, "BBBB");
    let copy = streams.iter().find(|(_, text, _)| !text.contains("AAAA"));
    let Some(copy) = copy else {
        panic!("one copy holds only the second sequence: {streams:#?}");
    };
    assert_eq!(copy.2, Some(2), "the copy takes /ParentTreeNextKey");
    assert_eq!(
        document.get_key(root, "ParentTreeNextKey").as_integer(),
        Some(3)
    );
    let Some(Object::Dictionary(tree)) = root.get("ParentTree") else {
        panic!("the tree is still written in the root");
    };
    let Some(Object::Array(kids)) = tree.get("Kids") else {
        panic!("the tree keeps its /Kids");
    };
    assert_eq!(kids.len(), 2, "the producer's leaf and one more: {kids:?}");
    assert!(
        kids.iter().all(|kid| kid.as_reference().is_some()),
        "every kid is an indirect reference"
    );
    let producer = document.resolve(&kids[0]);
    let producer = producer.as_dict().expect("the producer's leaf");
    assert_eq!(
        document
            .get_key(producer, "Limits")
            .as_array()
            .map(<[Object]>::to_vec),
        Some(vec![Object::Integer(0), Object::Integer(1)]),
        "the producer's leaf is as written"
    );
    let added = document.resolve(&kids[1]);
    let added = added.as_dict().expect("the new leaf");
    assert_eq!(
        document
            .get_key(added, "Limits")
            .as_array()
            .map(<[Object]>::to_vec),
        Some(vec![Object::Integer(2), Object::Integer(2)])
    );
    let Object::Array(top) = document.get_key(root, "K") else {
        panic!("the root's /K is an array");
    };
    let own = entry_in(&document, added, 2);
    assert_eq!(own, vec![Object::Null, top[1].clone()]);
}

/// A form drawn twice from inside another form is split in that form's own stream: the copy is
/// named in the enclosing form's resources, which the enclosing form's edited stream states.
#[test]
fn a_form_drawn_twice_inside_a_form_is_copied_in_that_form_s_resources() {
    let region = [140.0, 110.0, 170.0, 170.0];
    let outer = stream_object(
        "/Type /XObject /Subtype /Form /BBox [0 0 200 200] \
         /Resources << /XObject << /Fm0 7 0 R >> >>",
        b"q 1 0 0 1 20 20 cm /Fm0 Do Q q 1 0 0 1 120 120 cm /Fm0 Do Q",
    );
    let bytes = page_with(
        "<< /XObject << /Outer 6 0 R >> >>",
        "/Outer Do",
        region,
        &[outer, square_form()],
    );
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    assert!(
        contains(&out, b"/RedactForm1 Do"),
        "the placement met draws a copy"
    );
    held_outside_and_blank_inside(&bytes, &out, region, &[]);
}

/// [`held_outside_and_blank_inside`] for a mesh: inside the region nothing is drawn, and outside
/// it every pixel is within `levels` of the original's.
///
/// A renderer interpolates a mesh's colours by its own subdivision, within §8.7.4.4's allowance —
/// "PDF processors are free to use this strategy as long as the interpolated colour values
/// approximate those defined by the shading to within the smoothness tolerance" — and a cut mesh
/// is subdivided from different vertices than the whole one, so the same colour law can round a
/// level differently at a pixel.
fn held_outside_within(before: &[u8], after: &[u8], region: [f32; 4], levels: u8) {
    let before = pixels(before);
    let after = pixels(after);
    assert_eq!((before.width, before.height), (after.width, after.height));
    let scale = before.width as f32 / PAGE_POINTS as f32;
    let (x0, x1) = (region[0] * scale, region[2] * scale);
    let (y0, y1) = (
        (PAGE_POINTS as f32 - region[3]) * scale,
        (PAGE_POINTS as f32 - region[1]) * scale,
    );
    let mut marked = false;
    for y in 0..before.height {
        for x in 0..before.width {
            let at = (y * before.width + x) as usize * 4;
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            if fx > x0 + 1.0 && fx < x1 - 1.0 && fy > y0 + 1.0 && fy < y1 - 1.0 {
                marked |= before.data[at..at + 3] != [0xFF, 0xFF, 0xFF];
                assert_eq!(
                    &after.data[at..at + 3],
                    &[0xFF, 0xFF, 0xFF],
                    "({x}, {y}) inside"
                );
            } else if fx < x0 - 1.0 || fx > x1 + 1.0 || fy < y0 - 1.0 || fy > y1 + 1.0 {
                for channel in 0..4 {
                    let moved = before.data[at + channel].abs_diff(after.data[at + channel]);
                    assert!(moved <= levels, "({x}, {y}) outside moved by {moved}");
                }
            }
        }
    }
    assert!(marked, "the original marks the region");
}

/// A coordinate on a 16-bit grid over `/Decode [0 200]`.
fn grid16(value: f64) -> [u8; 2] {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a fixture coordinate between 0 and 200, on a grid of 65 535"
    )]
    let q = (value / 200.0 * 65535.0).round() as u16;
    q.to_be_bytes()
}

/// A free-form Gouraud mesh (§8.7.4.5.5) of two triangles over x, y = 20…180: red, green and blue
/// at three corners and white at the fourth, the second triangle joined by edge flag 1.
fn gouraud_mesh() -> Vec<u8> {
    let vertex = |flag: u8, x: f64, y: f64, rgb: [u8; 3]| {
        let mut out = vec![flag];
        out.extend_from_slice(&grid16(x));
        out.extend_from_slice(&grid16(y));
        out.extend_from_slice(&rgb);
        out
    };
    let mut data = Vec::new();
    data.extend(vertex(0, 20.0, 20.0, [255, 0, 0]));
    data.extend(vertex(0, 180.0, 20.0, [0, 255, 0]));
    data.extend(vertex(0, 20.0, 180.0, [0, 0, 255]));
    data.extend(vertex(1, 180.0, 180.0, [255, 255, 255]));
    stream_object(
        "/ShadingType 4 /ColorSpace /DeviceRGB /BitsPerCoordinate 16 /BitsPerComponent 8 \
         /BitsPerFlag 8 /Decode [0 200 0 200 0 1 0 1 0 1]",
        &data,
    )
}

/// The vertices of a type 4 mesh the output names as `/Sh0`, decoded as the reader decodes them.
fn output_mesh_vertices(out: &[u8]) -> (i64, Vec<(f64, f64)>) {
    let document = Document::open_with_limits(out.to_vec(), Limits::DEFAULT).expect("it opens");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let shadings = document.get_key(&page.resources, "Shading");
    let entry = shadings
        .as_dict()
        .and_then(|dict| dict.get("Sh0"))
        .cloned()
        .expect("the page names /Sh0");
    let object = document.resolve(&entry);
    let stream = object.as_stream().expect("a mesh is a stream");
    let kind = document
        .get_key(&stream.dict, "ShadingType")
        .as_integer()
        .expect("a type");
    let bits = document
        .get_key(&stream.dict, "BitsPerCoordinate")
        .as_integer()
        .expect("a width");
    assert_eq!(bits, 32, "the survivors are written on a 32-bit grid");
    let data = document.decoded_stream_data(stream).expect("it decodes");
    let components = 3usize;
    let stride = 1 + 8 + 2 * components;
    let points = data
        .chunks_exact(stride)
        .map(|vertex| {
            let x = u32::from_be_bytes(vertex[1..5].try_into().expect("four bytes"));
            let y = u32::from_be_bytes(vertex[5..9].try_into().expect("four bytes"));
            (
                f64::from(x) / f64::from(u32::MAX) * 200.0,
                f64::from(y) / f64::from(u32::MAX) * 200.0,
            )
        })
        .collect();
    (kind, points)
}

/// A free-form Gouraud mesh painted with `sh` under a region is cut exactly: no vertex of the
/// written mesh lies inside the region, the mesh is still a stream of triangles, and the page is
/// identical outside the region and blank inside it (§8.7.4.5.5, ADR 1363).
#[test]
fn a_gouraud_mesh_is_cut_where_its_colours_are_located() {
    let region = [80.0, 80.0, 120.0, 120.0];
    let bytes = page_with(
        "<< /Shading << /Sh0 6 0 R >> >>",
        "/Sh0 sh",
        region,
        &[gouraud_mesh()],
    );
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    let (kind, points) = output_mesh_vertices(&out);
    assert_eq!(kind, 4, "still a free-form mesh");
    assert!(
        points.len() > 6,
        "the two triangles became pieces: {}",
        points.len()
    );
    for (x, y) in &points {
        // The display list flips y on this page, so the region is the same box either way up.
        assert!(
            !(*x > 80.0 && *x < 120.0 && *y > 80.0 && *y < 120.0),
            "a vertex ({x}, {y}) lies inside the region"
        );
    }
    held_outside_within(&bytes, &out, region, 2);
}

/// A Coons patch (§8.7.4.5.7) over x, y = 20…180 with straight edges, its twelve boundary points
/// on a 16-bit grid and its four corners red, green, blue and white.
fn coons_patch() -> Vec<u8> {
    let third = |from: f64, to: f64, k: f64| from + (to - from) * k / 3.0;
    let points = [
        (20.0, 20.0),
        (20.0, third(20.0, 180.0, 1.0)),
        (20.0, third(20.0, 180.0, 2.0)),
        (20.0, 180.0),
        (third(20.0, 180.0, 1.0), 180.0),
        (third(20.0, 180.0, 2.0), 180.0),
        (180.0, 180.0),
        (180.0, third(20.0, 180.0, 2.0)),
        (180.0, third(20.0, 180.0, 1.0)),
        (180.0, 20.0),
        (third(20.0, 180.0, 2.0), 20.0),
        (third(20.0, 180.0, 1.0), 20.0),
    ];
    let mut data = vec![0u8];
    for (x, y) in points {
        data.extend_from_slice(&grid16(x));
        data.extend_from_slice(&grid16(y));
    }
    for rgb in [[255u8, 0, 0], [0, 255, 0], [0, 0, 255], [255, 255, 255]] {
        data.extend_from_slice(&rgb);
    }
    stream_object(
        "/ShadingType 6 /ColorSpace /DeviceRGB /BitsPerCoordinate 16 /BitsPerComponent 8 \
         /BitsPerFlag 8 /Decode [0 200 0 200 0 1 0 1 0 1]",
        &data,
    )
}

/// A Coons patch under a region loses the sub-patches that meet it and is written back as a
/// tensor-product mesh (§8.7.4.5.8) of the ones that do not; the page is blank inside the region
/// and identical outside it but for the one leaf's width the removal may reach past its edge.
#[test]
fn a_coons_patch_is_removed_a_sub_patch_at_a_time() {
    let region = [80.0, 80.0, 120.0, 120.0];
    let bytes = page_with(
        "<< /Shading << /Sh0 6 0 R >> >>",
        "/Sh0 sh",
        region,
        &[coons_patch()],
    );
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    let document = Document::open_with_limits(out.clone(), Limits::DEFAULT).expect("it opens");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let shadings = document.get_key(&page.resources, "Shading");
    let object = document.resolve(
        shadings
            .as_dict()
            .and_then(|dict| dict.get("Sh0"))
            .expect("the page names /Sh0"),
    );
    let stream = object.as_stream().expect("a mesh is a stream");
    assert_eq!(
        document.get_key(&stream.dict, "ShadingType").as_integer(),
        Some(7),
        "a Coons patch's sub-patches are tensor patches"
    );
    let source = coons_patch();
    let data = &source[find(&source, b"stream\n").expect("a stream") + 7..source.len() - 10];
    assert!(contains(&bytes, data), "the fixture holds the patch's data");
    assert!(
        !contains(&out, data),
        "the producer's patch data are gone from the file"
    );
    held_outside_within(&bytes, &out, region, 2);
}

/// A sampled function (§7.10.2) of 17 grey levels behind a radial shading of concentric circles
/// about (100, 100), radius 0 to 80.
fn sampled_radial(extend: &str) -> Vec<Vec<u8>> {
    let samples: Vec<u8> = (0..17u8).map(|k| 40 + k * 12).collect();
    vec![
        format!(
            "<< /ShadingType 3 /ColorSpace /DeviceGray /Coords [100 100 0 100 100 80] \
             /Function 7 0 R /Extend [{extend}] >>"
        )
        .into_bytes(),
        stream_object(
            "/FunctionType 0 /Domain [0 1] /Range [0 1] /Size [17] /BitsPerSample 8",
            &samples,
        ),
    ]
}

/// The first sample table the output's page reaches through `/Sh0`'s function.
fn output_function_samples(out: &[u8]) -> Vec<u8> {
    let document = Document::open_with_limits(out.to_vec(), Limits::DEFAULT).expect("it opens");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let shadings = document.get_key(&page.resources, "Shading");
    let shading = document.resolve(
        shadings
            .as_dict()
            .and_then(|dict| dict.get("Sh0"))
            .expect("the page names /Sh0"),
    );
    let function = document.get_key(shading.as_dict().expect("a dictionary"), "Function");
    let stream = function
        .as_stream()
        .expect("a sampled function is a stream");
    document
        .decoded_stream_data(stream)
        .expect("it decodes")
        .to_vec()
}

/// A radial shading's circles that lie wholly inside the region carry the only values located
/// there, so the samples interpolated across those circles alone are cleared and every other is
/// the producer's (§8.7.4.5.4, ADR 1363): the region reaches radius 20 of 80, a quarter of the
/// parameter, and samples 0, 1 and 2 of 17 are interpolated across nothing beyond it.
#[test]
fn a_sampled_radial_shading_loses_the_samples_only_its_inner_circles_carry() {
    let region = [80.0, 80.0, 120.0, 120.0];
    let bytes = page_with(
        "<< /Shading << /Sh0 6 0 R >> >>",
        "/Sh0 sh",
        region,
        &sampled_radial("false false"),
    );
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    let samples = output_function_samples(&out);
    let original: Vec<u8> = (0..17u8).map(|k| 40 + k * 12).collect();
    assert_eq!(
        &samples[..3],
        &[0, 0, 0],
        "the inner circles' samples are destroyed"
    );
    assert_eq!(
        &samples[3..17],
        &original[3..],
        "every other sample is the producer's"
    );
    held_outside_and_blank_inside(&bytes, &out, region, &[]);
}

/// An `/Extend` past the smaller circle adds circles that shrink to a point inside the region, so
/// the first value is still the region's alone; past the larger one it adds circles that leave the
/// region, which the last value colours, and that value is kept.
#[test]
fn an_extended_radial_shading_keeps_the_value_its_extension_carries_outside() {
    let region = [80.0, 80.0, 120.0, 120.0];
    let bytes = page_with(
        "<< /Shading << /Sh0 6 0 R >> >>",
        "/Sh0 sh",
        region,
        &sampled_radial("true true"),
    );
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    let samples = output_function_samples(&out);
    assert_eq!(
        &samples[..3],
        &[0, 0, 0],
        "the inner circles' samples are destroyed"
    );
    assert_eq!(
        samples[16],
        40 + 16 * 12,
        "the last value colours the extension"
    );
    held_outside_and_blank_inside(&bytes, &out, region, &[]);
}

/// The function the output page's `/Sh0` names, parsed as the viewer parses it.
fn output_function(bytes: &[u8]) -> (Document, pdf_model::function::Function) {
    let document = Document::open_with_limits(bytes.to_vec(), Limits::DEFAULT).expect("it opens");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let shadings = document.get_key(&page.resources, "Shading");
    let shading = document.resolve(
        shadings
            .as_dict()
            .and_then(|dict| dict.get("Sh0"))
            .expect("the page names /Sh0"),
    );
    let function = shading
        .as_dict()
        .and_then(|dict| dict.get("Function"))
        .expect("the shading names a function")
        .clone();
    let parsed = pdf_model::function::Function::parse(&document, &function).expect("it parses");
    (document, parsed)
}

/// The one-input value of a parsed function at `t`.
fn at(function: &pdf_model::function::Function, t: f32) -> Vec<f32> {
    function.eval(&[t])
}

/// A radial shading of concentric circles about (100, 100), radius 0 to 80, whose colours a
/// calculator function states; `program` is its text and `domain` its `/Domain`.
fn calculator_radial(program: &str, domain: &str) -> Vec<Vec<u8>> {
    vec![
        b"<< /ShadingType 3 /ColorSpace /DeviceGray /Coords [100 100 0 100 100 80] \
          /Function 7 0 R >>"
            .to_vec(),
        stream_object(
            &format!("/FunctionType 4 /Domain [{domain}] /Range [0 1]"),
            program.as_bytes(),
        ),
    ]
}

/// §7.10.5 and §7.10.4, ADR 2528: a calculator function serving parameters only the region's
/// circles carry is served by a stitching function — the constant for the region's parameters
/// (ADR 1124), the producer's program, byte for byte, for every other. The region reaches radius
/// 20 of 80, so parameters 0 up to a quarter are the region's alone. The pixels outside the region
/// are within a level of the original's: §7.10.4's interpolation of the input is the reader's, in
/// single precision, and hands the program an input one rounding from the one it was handed.
#[test]
fn a_calculator_function_is_stitched_around_the_values_only_the_region_carries() {
    let region = [80.0, 80.0, 120.0, 120.0];
    let program = "{ 1 exch sub }";
    let bytes = page_with(
        "<< /Shading << /Sh0 6 0 R >> >>",
        "/Sh0 sh",
        region,
        &calculator_radial(program, "0 1"),
    );
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    let (document, function) = output_function(&out);
    for t in [0.0, 0.1, 0.2, 0.249] {
        assert_eq!(
            at(&function, t),
            [0.0],
            "the region's parameter {t} is destroyed"
        );
    }
    for t in [0.25, 0.3, 0.5, 0.9, 1.0] {
        let want = 1.0 - t;
        let got = at(&function, t)[0];
        assert!(
            (got - want).abs() < 1e-6,
            "the producer's program serves {t}: {got} against {want}"
        );
    }
    // The program is the producer's object, not a rewrite of it.
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let shadings = document.get_key(&page.resources, "Shading");
    let shading = document.resolve(shadings.as_dict().and_then(|d| d.get("Sh0")).expect("Sh0"));
    let stitching = document.get_key(shading.as_dict().expect("a dictionary"), "Function");
    let pieces = document.get_key(
        stitching.as_dict().expect("a stitching dictionary"),
        "Functions",
    );
    let program_stream = document.resolve(&pieces.as_array().expect("an array")[1]);
    let stream = program_stream.as_stream().expect("the program is a stream");
    assert_eq!(
        &*document.decoded_stream_data(stream).expect("it decodes"),
        program.as_bytes()
    );
    assert!(
        contains(&out, b"/FunctionType 4"),
        "the producer's dictionary stays"
    );
    held_outside_within(&bytes, &out, region, 1);
}

/// A calculator function that is one piece of a stitching function with a reversed `/Encode`
/// is cut in its own parameter: the outer parameters 0 to a quarter reach the program as 1 down
/// to a half, and every other outer parameter is the producer's.
#[test]
fn a_calculator_function_under_a_reversed_encode_is_cut_in_its_own_parameter() {
    let region = [80.0, 80.0, 120.0, 120.0];
    let shading = b"<< /ShadingType 3 /ColorSpace /DeviceGray /Coords [100 100 0 100 100 80] \
        /Function 7 0 R >>"
        .to_vec();
    let outer = b"<< /FunctionType 3 /Domain [0 1] /Functions [8 0 R 9 0 R] /Bounds [0.5] \
        /Encode [1 0 0 1] >>"
        .to_vec();
    let program = stream_object("/FunctionType 4 /Domain [0 1] /Range [0 1]", b"{ dup mul }");
    let line = b"<< /FunctionType 2 /Domain [0 1] /C0 [0.2] /C1 [0.8] /N 1 >>".to_vec();
    let extras = [shading, outer, program, line];
    let bytes = page_with(
        "<< /Shading << /Sh0 6 0 R >> >>",
        "/Sh0 sh",
        region,
        &extras,
    );
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    let (_, after) = output_function(&out);
    let (_, before) = output_function(&bytes);
    for t in [0.0, 0.05, 0.2, 0.24] {
        assert_eq!(
            at(&after, t),
            [0.0],
            "the region's parameter {t} is destroyed"
        );
    }
    for t in [0.26, 0.3, 0.45, 0.5, 0.7, 1.0] {
        assert_eq!(
            at(&after, t),
            at(&before, t),
            "parameter {t} is the producer's"
        );
    }
    held_outside_within(&bytes, &out, region, 1);
}

/// Two regions over a radial shading of one moving circle whose radius shrinks: the parameters
/// each region alone carries are both cleared, and the span between them stays the producer's.
#[test]
fn a_calculator_function_is_cut_at_each_span_the_regions_carry_alone() {
    let annotation = "<< /Type /Annot /Subtype /Redact /Rect [10 85 190 115] \
        /QuadPoints [10 115 50 115 10 85 50 85 150 115 190 115 150 85 190 85] >>";
    let shading = b"<< /ShadingType 3 /ColorSpace /DeviceGray /Coords [30 100 15 170 100 0] \
        /Function 7 0 R >>"
        .to_vec();
    let program = stream_object(
        "/FunctionType 4 /Domain [0 1] /Range [0 1]",
        b"{ 1 exch sub }",
    );
    let bytes = page_with_annotation(
        "<< /Shading << /Sh0 6 0 R >> >>",
        "/Sh0 sh",
        annotation,
        &[shading, program],
    );
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    let (_, after) = output_function(&out);
    for t in [0.0, 0.02, 0.03, 0.9, 0.95, 1.0] {
        assert_eq!(
            at(&after, t),
            [0.0],
            "the first or last span's parameter {t} is destroyed"
        );
    }
    for t in [0.06, 0.2, 0.5, 0.8, 0.86] {
        let got = at(&after, t)[0];
        assert!(
            (got - (1.0 - t)).abs() < 1e-6,
            "parameter {t} between the spans is the producer's"
        );
    }
}

/// An axial shading's parameters each lie along a line past the region (§8.7.4.5.3), so no value
/// is the region's alone and the calculator function is not touched.
#[test]
fn a_calculator_function_under_an_axial_shading_is_left_alone() {
    let region = [80.0, 80.0, 120.0, 120.0];
    let shading = b"<< /ShadingType 2 /ColorSpace /DeviceGray /Coords [20 0 180 0] \
        /Function 7 0 R >>"
        .to_vec();
    let program = stream_object("/FunctionType 4 /Domain [0 1] /Range [0 1]", b"{ }");
    let bytes = page_with(
        "<< /Shading << /Sh0 6 0 R >> >>",
        "/Sh0 sh",
        region,
        &[shading, program],
    );
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    let (_, function) = output_function(&out);
    assert!(
        at(&function, 0.1)[0] > 0.0,
        "the producer's program serves 0.1"
    );
}

/// The written function of a function-based shading sampled over its unit domain on a 41 × 41
/// grid: each point the shading's `/Matrix` places inside one of `regions` (by more than a
/// hundredth of a unit) is served 0, and each it places outside every one of them by as much is
/// served `producer`'s value. Answers how many points fell inside and outside.
fn guarded_grid(
    out: &[u8],
    matrix: [f64; 6],
    regions: &[[f64; 4]],
    producer: impl Fn(f32, f32) -> f32,
) -> (usize, usize) {
    let (_, function) = output_function(out);
    let [sx, ky, kx, sy, tx, ty] = matrix;
    let (mut inside, mut outside) = (0, 0);
    for row in 0..=40u8 {
        for col in 0..=40u8 {
            let (xf, yf) = (f32::from(col) / 40.0, f32::from(row) / 40.0);
            let (x, y) = (f64::from(xf), f64::from(yf));
            let (px, py) = (sx * x + kx * y + tx, ky * x + sy * y + ty);
            let within = |margin: f64| {
                regions.iter().any(|[x0, y0, x1, y1]| {
                    px > x0 - margin && px < x1 + margin && py > y0 - margin && py < y1 + margin
                })
            };
            let got = function.eval(&[xf, yf]);
            if within(-0.01) {
                inside += 1;
                assert_eq!(got, vec![0.0], "({x}, {y}) is the region's: the constant");
            } else if !within(0.01) {
                outside += 1;
                let want = producer(xf, yf);
                assert!(
                    got.len() == 1 && (got[0] - want).abs() < 1e-6,
                    "({x}, {y}) is outside: the producer's {want}, got {got:?}"
                );
            }
        }
    }
    (inside, outside)
}

/// The output's `/Sh0` function's decoded program.
fn output_program(out: &[u8]) -> Vec<u8> {
    let document = Document::open_with_limits(out.to_vec(), Limits::DEFAULT).expect("it opens");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let shadings = document.get_key(&page.resources, "Shading");
    let shading = document.resolve(
        shadings
            .as_dict()
            .and_then(|dict| dict.get("Sh0"))
            .expect("the page names /Sh0"),
    );
    let function = document.get_key(shading.as_dict().expect("a dictionary"), "Function");
    let stream = function
        .as_stream()
        .expect("a calculator function is a stream");
    document
        .decoded_stream_data(stream)
        .expect("it decodes")
        .to_vec()
}

/// A calculator function of two inputs under a function-based shading the region meets is
/// written afresh behind a guard in its own input space (ADR 7358, the owner's
/// `doc/questions/A2395`).
///
/// §8.7.4.5.2: the colour "at each point within this domain rectangle" is the function's, and the
/// `/Matrix` "maps the domain rectangle into a corresponding rectangle or parallelogram in the
/// target coordinate space"; §7.10.4's stitching function has one input, so nothing divides a
/// function of two. The written program tests its input against the region mapped back into its
/// `(x, y)` and serves ADR 1124's constant there; everywhere else it runs the producer's program,
/// whose text it carries byte for byte. Sampled by the processor's evaluator, which the processor
/// draws through, on a grid either side of the region; and the device is handed the same program,
/// so the graphics lane draws the guard rather than the producer's values under it.
#[test]
fn a_two_input_calculator_function_under_the_region_is_guarded_in_its_own_input_space() {
    let shading = b"<< /ShadingType 1 /ColorSpace /DeviceGray /Domain [0 1 0 1] \
        /Matrix [160 0 0 160 20 20] /Function 7 0 R >>"
        .to_vec();
    let function = stream_object(
        "/FunctionType 4 /Domain [0 1 0 1] /Range [0 1]",
        b"{ add 2 div }",
    );
    let region = [75.0, 75.0, 125.0, 125.0];
    let bytes = page_with(
        "<< /Shading << /Sh0 6 0 R >> >>",
        "/Sh0 sh",
        region,
        &[shading, function],
    );
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    let (inside, outside) = guarded_grid(
        &out,
        [160.0, 0.0, 0.0, 160.0, 20.0, 20.0],
        &[region.map(f64::from)],
        f32::midpoint,
    );
    assert!(
        inside > 0 && outside > 0,
        "{inside} inside, {outside} outside"
    );
    let program = output_program(&out);
    assert!(
        contains(&program, b"{ add 2 div \n}"),
        "the producer's body, byte for byte: {}",
        String::from_utf8_lossy(&program)
    );
    let (_, parsed) = output_function(&out);
    assert!(
        parsed.device_program([0.0, 1.0, 0.0, 1.0]).is_some(),
        "the device is handed the guarded program"
    );
}

/// The guard holds under a rotated `/Matrix` and a region of two quadrilaterals (Table 195's
/// `/QuadPoints`), each a parallelogram in the function's input space, and around a producer's
/// program whose comment holds a brace (§7.2.4: a comment runs to the end of its line).
#[test]
fn a_rotated_two_input_calculator_function_is_guarded_from_each_quadrilateral() {
    let (cos, sin) = (
        120.0 * 30f64.to_radians().cos(),
        120.0 * 30f64.to_radians().sin(),
    );
    let matrix = [cos, sin, -sin, cos, 80.0, 20.0];
    let shading = format!(
        "<< /ShadingType 1 /ColorSpace /DeviceGray /Domain [0 1 0 1] /Matrix [{} {} {} {} {} {}] \
         /Function 7 0 R >>",
        matrix[0], matrix[1], matrix[2], matrix[3], matrix[4], matrix[5]
    )
    .into_bytes();
    let body = b" % the producer's note }\n 2 copy gt { exch } if pop ";
    let mut text = b"{".to_vec();
    text.extend_from_slice(body);
    text.push(b'}');
    let function = stream_object("/FunctionType 4 /Domain [0 1 0 1] /Range [0 1]", &text);
    let annotation = "<< /Type /Annot /Subtype /Redact /Rect [40 40 150 160] /QuadPoints [40 60 \
         70 60 70 40 40 40 110 160 150 160 150 120 110 120] >>";
    let bytes = page_with_annotation(
        "<< /Shading << /Sh0 6 0 R >> >>",
        "/Sh0 sh",
        annotation,
        &[shading, function],
    );
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    let regions = [[40.0, 40.0, 70.0, 60.0], [110.0, 120.0, 150.0, 160.0]];
    let (inside, outside) = guarded_grid(&out, matrix, &regions, f32::min);
    assert!(
        inside > 0 && outside > 0,
        "{inside} inside, {outside} outside"
    );
    let program = output_program(&out);
    assert!(
        contains(&program, body),
        "the producer's body, comment and all: {}",
        String::from_utf8_lossy(&program)
    );
}

/// A two-input calculator function the guard cannot be written for is refused by name: one with no
/// `/Range` has no constant to serve the region (Table 38 requires the entry of a Type 4 function),
/// and one whose stream is not one braced procedure has no body to carry (§7.10.5.1).
#[test]
fn a_two_input_calculator_function_with_no_guard_is_refused_by_name() {
    for (dictionary, program) in [
        ("/FunctionType 4 /Domain [0 1 0 1]", &b"{ add 2 div }"[..]),
        (
            "/FunctionType 4 /Domain [0 1 0 1] /Range [0 1]",
            b"{ add } 2 div",
        ),
    ] {
        let shading = b"<< /ShadingType 1 /ColorSpace /DeviceGray /Domain [0 1 0 1] \
            /Matrix [160 0 0 160 20 20] /Function 7 0 R >>"
            .to_vec();
        let bytes = page_with(
            "<< /Shading << /Sh0 6 0 R >> >>",
            "/Sh0 sh",
            [75.0, 75.0, 125.0, 125.0],
            &[shading, stream_object(dictionary, program)],
        );
        let (report, _) = redact(&bytes);
        let refused = report.refused.first().expect("the page is refused");
        assert!(
            refused.detail.contains("guarded out of it"),
            "{dictionary}: {}",
            refused.detail
        );
    }
}

/// A calculator function that states no `/Range` (Table 38 requires it for Type 4 functions), or
/// more outputs than the viewer's function reader builds (`MAX_VALUES`, sixty-four), or no two
/// increasing `/Domain` numbers, has no constant to be written for its cleared span: refused by
/// name.
#[test]
fn a_calculator_function_with_no_usable_range_is_refused_by_name() {
    let region = [80.0, 80.0, 120.0, 120.0];
    let too_many = (0..65).map(|_| "0 1").collect::<Vec<_>>().join(" ");
    for dictionary in [
        "/FunctionType 4 /Domain [0 1]".to_owned(),
        format!("/FunctionType 4 /Domain [0 1] /Range [{too_many}]"),
        "/FunctionType 4 /Domain [1 0] /Range [0 1]".to_owned(),
    ] {
        let shading = b"<< /ShadingType 3 /ColorSpace /DeviceGray \
            /Coords [100 100 0 100 100 80] /Function 7 0 R >>"
            .to_vec();
        let bytes = page_with(
            "<< /Shading << /Sh0 6 0 R >> >>",
            "/Sh0 sh",
            region,
            &[shading, stream_object(&dictionary, b"{ }")],
        );
        let (report, _) = redact(&bytes);
        let refused = report.refused.first().expect("the page is refused");
        assert!(
            refused.detail.contains("stitching function"),
            "{dictionary}: {}",
            refused.detail
        );
    }
}

/// Sixty-four outputs is the most a calculator's constant is written for.
#[test]
fn a_calculator_function_of_sixty_four_outputs_is_stitched() {
    let region = [80.0, 80.0, 120.0, 120.0];
    let range = (0..64).map(|_| "0 1").collect::<Vec<_>>().join(" ");
    let program = format!("{{ {} }}", "dup ".repeat(63));
    let shading = b"<< /ShadingType 3 /ColorSpace /DeviceGray \
        /Coords [100 100 0 100 100 80] /Function 7 0 R >>"
        .to_vec();
    let bytes = page_with(
        "<< /Shading << /Sh0 6 0 R >> >>",
        "/Sh0 sh",
        region,
        &[
            shading,
            stream_object(
                &format!("/FunctionType 4 /Domain [0 1] /Range [{range}]"),
                program.as_bytes(),
            ),
        ],
    );
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    let (_, function) = output_function(&out);
    assert_eq!(at(&function, 0.1), vec![0.0; 64]);
    assert_eq!(at(&function, 0.5), vec![0.5; 64]);
}

/// A region of many quadrilaterals clears one span of a shading's parameter at each: the stitching
/// function written holds at most 1024 pieces, and a page that would need more is refused by name
/// rather than rewritten at a size a hostile page chooses. The most outputs a constant is written
/// for make the largest rewrite.
#[test]
fn the_stitching_function_written_for_a_calculator_has_a_bound_on_its_pieces() {
    // A circle of radius 0.05 moves from x = 10 to x = 190 over the parameter; the i-th quad, 0.2
    // wide about x = 100 + 0.15 i, holds the circle wholly about the parameter 0.5 + i / 1200 alone.
    let shading = b"<< /ShadingType 3 /ColorSpace /DeviceGray /Coords [10 100 0.05 190 100 0.05] \
        /Function 7 0 R >>"
        .to_vec();
    let range = (0..64).map(|_| "0 1").collect::<Vec<_>>().join(" ");
    let program = stream_object(
        &format!("/FunctionType 4 /Domain [0 1] /Range [{range}]"),
        format!("{{ {} }}", "dup ".repeat(63)).as_bytes(),
    );
    // N cleared spans, none at either end of the domain, make 2N + 1 pieces.
    for (spans, accepted) in [(511, true), (512, false)] {
        // One more holds all that is painted, so that no clip is cut into as many pieces.
        let mut quads = String::from("29 41 41 41 29 29 41 29 ");
        for i in 0..spans {
            let (left, right) = (99.9 + 0.15 * f64::from(i), 100.1 + 0.15 * f64::from(i));
            let _ = write!(
                quads,
                "{left} 100.1 {right} 100.1 {left} 99.9 {right} 99.9 "
            );
        }
        let bytes = page_with_annotation(
            "<< /Shading << /Sh0 6 0 R >> >>",
            "30 30 10 10 re W n /Sh0 sh",
            &format!(
                "<< /Type /Annot /Subtype /Redact /Rect [29 29 190 101] /QuadPoints [{quads}] >>"
            ),
            &[shading.clone(), program.clone()],
        );
        let (report, out) = redact(&bytes);
        if accepted {
            assert!(report.refused.is_empty(), "{spans}: {:?}", report.refused);
            let (_, function) = output_function(&out);
            assert!(
                at(&function, 0.4)
                    .iter()
                    .all(|value| (value - 0.4).abs() < 1e-6),
                "the producer's program serves the parameters before the first span"
            );
            assert_eq!(
                at(&function, 0.5),
                vec![0.0; 64],
                "the first span is destroyed"
            );
        } else {
            let refused = report.refused.first().expect("the page is refused");
            assert!(
                refused.detail.contains("stitching function"),
                "{}",
                refused.detail
            );
        }
    }
}

/// An outer stitching function (§7.10.4) of `pieces` pieces that all name one calculator function,
/// under a radial shading the region holds whole: each piece is a function of its own to the
/// viewer's reader, and each is stitched on its own, so the written tree is `1 + 2 * pieces`
/// functions against the reader's budget of `MAX_FUNCTIONS` (ADR 2528).
fn outer_stitching_of_one_calculator(pieces: usize) -> (Vec<u8>, [f32; 4]) {
    let outputs = 64;
    let range = (0..outputs).map(|_| "0 1").collect::<Vec<_>>().join(" ");
    let bounds: Vec<String> = (1..pieces)
        .map(|i| format!("{}", i as f64 / pieces as f64))
        .collect();
    let outer = format!(
        "<< /FunctionType 3 /Domain [0 1] /Functions [{}] /Bounds [{}] /Encode [{}] >>",
        vec!["8 0 R"; pieces].join(" "),
        bounds.join(" "),
        vec!["0 1"; pieces].join(" ")
    )
    .into_bytes();
    let shading = b"<< /ShadingType 3 /ColorSpace /DeviceGray /Coords [100 100 0 100 100 80] \
        /Function 7 0 R >>"
        .to_vec();
    let program = stream_object(
        &format!("/FunctionType 4 /Domain [0 1] /Range [{range}]"),
        format!("{{ {} }}", "dup ".repeat(outputs - 1)).as_bytes(),
    );
    let region = [10.0, 10.0, 190.0, 190.0];
    let bytes = page_with(
        "<< /Shading << /Sh0 6 0 R >> >>",
        "/Sh0 sh",
        region,
        &[shading, outer, program],
    );
    (bytes, region)
}

/// The tree written over a calculator is counted against the budget of the viewer's own function
/// reader, repeated references included: 2047 pieces make 4095 functions and are read back whole
/// by that reader, destroyed inside the region; 2048 would make 4097, which the reader refuses
/// for the whole shading, so the page is refused by name instead of reported as redacted and left
/// undrawable outside the region as well.
#[test]
fn the_function_tree_written_over_calculators_is_held_to_the_readers_budget() {
    let (bytes, _) = outer_stitching_of_one_calculator(2047);
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    let (_, function) = output_function(&out);
    assert_eq!(
        at(&function, 0.3),
        vec![0.0; 64],
        "the region's parameters are destroyed"
    );

    let (bytes, _) = outer_stitching_of_one_calculator(2048);
    let (report, _) = redact(&bytes);
    let refused = report.refused.first().expect("the page is refused");
    assert!(
        refused.detail.contains("function reader"),
        "{}",
        refused.detail
    );
}

/// §8.7.4.5.4's EXAMPLE 1, the leaf's radial shading — concentric circles, a stitching of two
/// exponential functions, extended both ways — painted as EXAMPLE 2 paints it, under a region
/// over part of the leaf. Every piece of the function serves circles outside the region too, so
/// nothing of the dictionary is destroyed and the marks inside the region are cut by the clip.
#[test]
fn the_radial_example_of_8_7_4_5_4_is_redacted() {
    let shading = b"<< /ShadingType 3 /ColorSpace /DeviceCMYK /Coords [0.0 0.0 0.096 0.0 0.0 1.0] \
        /Function 7 0 R /Extend [true true] >>"
        .to_vec();
    let stitching = b"<< /FunctionType 3 /Domain [0.0 1.0] /Functions [8 0 R 9 0 R] \
        /Bounds [0.708] /Encode [1.0 0.0 0.0 1.0] >>"
        .to_vec();
    let first = b"<< /FunctionType 2 /Domain [0.0 1.0] /C0 [0.929 0.357 1.0 0.298] \
        /C1 [0.631 0.278 1.0 0.027] /N 1.048 >>"
        .to_vec();
    let second = b"<< /FunctionType 2 /Domain [0.0 1.0] /C0 [0.929 0.357 1.0 0.298] \
        /C1 [0.941 0.400 1.0 0.102] /N 1.374 >>"
        .to_vec();
    // EXAMPLE 2's leaf, moved onto this 200-unit page by subtracting (210, 40).
    let content = "106.789 100.311 m 93.222 106.388 72.966 96.518 69.122 81.983 c 67.322 80.182 l \
        75.125 82.688 81.441 81.716 88.156 79.386 c 126.448 79.386 l \
        121.072 88.643 113.346 97.376 106.789 100.311 c W n \
        q 27.7843 0.00 0.00 -27.7843 100.2461 81.1521 cm /Sh1 sh Q";
    let region = [95.0, 78.0, 110.0, 90.0];
    let bytes = page_with(
        "<< /Shading << /Sh1 6 0 R >> >>",
        content,
        region,
        &[shading, stitching, first, second],
    );
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    assert!(
        contains(&out, b"/C1 [0.631 0.278 1 0.027]"),
        "the functions are the producer's, as the writer spells their numbers"
    );
    held_outside_within(&bytes, &out, region, CURVE_STEPS);
}

/// A function-based shading (§8.7.4.5.2) over x, y = 20…180 whose 2-in sampled function is a 9 by
/// 9 grid of grey levels: the samples whose cells lie wholly inside the region are cleared and the
/// rest are the producer's.
#[test]
fn a_function_based_shading_loses_the_samples_located_in_the_region() {
    let samples: Vec<u8> = (0..81u8).map(|k| 40 + k * 2).collect();
    let shading = b"<< /ShadingType 1 /ColorSpace /DeviceGray /Domain [0 1 0 1] \
        /Matrix [160 0 0 160 20 20] /Function 7 0 R >>"
        .to_vec();
    let function = stream_object(
        "/FunctionType 0 /Domain [0 1 0 1] /Range [0 1] /Size [9 9] /BitsPerSample 8",
        &samples,
    );
    // Samples sit every 20 units from 20; sample (4, 4) is at (100, 100) and is interpolated over
    // 80…120 each way, which the region takes whole.
    let region = [75.0, 75.0, 125.0, 125.0];
    let bytes = page_with(
        "<< /Shading << /Sh0 6 0 R >> >>",
        "/Sh0 sh",
        region,
        &[shading, function],
    );
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    let cleared = output_function_samples(&out);
    for (index, (after, before)) in cleared.iter().zip(&samples).enumerate() {
        let (i, j) = (index % 9, index / 9);
        if (i, j) == (4, 4) {
            assert_eq!(*after, 0, "the sample located in the region is destroyed");
        } else {
            assert_eq!(after, before, "sample ({i}, {j}) is the producer's");
        }
    }
    held_outside_and_blank_inside(&bytes, &out, region, &[]);
}

/// A form drawn with `Do` and also evaluated as a soft mask's group (§11.6.5.1), which the region
/// meets differently at the two: the `Do` takes the form's own place and the mask's placement is
/// given a copy of its own, named by a fresh graphics state restating the producer's with the
/// copy as its `/G`.
#[test]
fn a_form_that_is_also_a_soft_mask_s_group_is_copied_for_the_mask() {
    let form = stream_object(
        "/Type /XObject /Subtype /Form /BBox [0 0 200 200] \
         /Group << /S /Transparency /CS /DeviceGray >>",
        b"1 g 0 0 200 200 re f 0 g 20 20 40 40 re f",
    );
    let region = [130.0, 110.0, 150.0, 170.0];
    let bytes = page_with(
        "<< /ExtGState << /GS0 << /SMask << /Type /Mask /S /Luminosity /G 6 0 R >> >> >> \
         /XObject << /Fm0 6 0 R >> >>",
        "q 1 0 0 1 100 0 cm /Fm0 Do Q q /GS0 gs 0 0 1 rg 20 100 160 80 re f Q",
        region,
        &[form],
    );
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    assert!(
        contains(&out, b"/RedactMask1 gs"),
        "the mask's placement names a graphics state of its own"
    );
    held_outside_and_blank_inside(&bytes, &out, region, &[]);
}

/// ISO 32000-2 §7.7.3.2's Table 30: a node whose `/Kids` is no array, `poppler-937-0-fuzzed.pdf`'s
/// shape, and one whose `/Count` names a stream, `poppler-91414-0-53.pdf`'s, are each refused by
/// name, because this verb carries the page tree as it stands (ADR 2457).
#[test]
fn a_page_tree_node_no_reader_can_walk_or_count_is_refused_by_name() {
    let page = "<< /Type /Page /Parent 2 0 R /MediaBox [ 0 0 200 200 ] >>".to_owned();
    for (node, entry) in [
        ("<< /Type /Pages /Kids 3 0 R /Count 1 >>", "/Kids"),
        ("<< /Type /Pages /Kids [ 3 0 R ] /Count 4 0 R >>", "/Count"),
    ] {
        let bytes = assemble(&[
            "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
            node.to_owned(),
            page.clone(),
            "<< /Length 1 >> stream\n1\nendstream".to_owned(),
        ]);
        let refusal = apply(
            &Plan::Redact(RedactPlan {
                source: 0,
                names: "out.pdf".parse().expect("a pattern"),
                image_samples: None,
                on_refusal: OnRefusal::WriteNothing,
            }),
            &[Source::new(bytes)],
            &MemorySinks::new(),
            &Policy::default(),
            &Budget::default(),
        )
        .expect_err("the node is not carried");
        assert!(matches!(refusal, Refusal::Reconstructed(_)), "{refusal}");
        assert!(
            refusal.to_string().contains("7.7.3.2") && refusal.to_string().contains(entry),
            "{refusal}"
        );
    }
}

/// The output's `/Im1` stream data, which `read_back_deep` decodes, as its own bytes.
fn written_image_data(bytes: &[u8]) -> Vec<u8> {
    let document = Document::open_with_limits(bytes.to_vec(), Limits::DEFAULT).expect("it opens");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let entry = document
        .get_key(&page.resources, "XObject")
        .as_dict()
        .and_then(|dict| dict.get("Im1"))
        .cloned()
        .expect("/Im1 in the resources");
    let image = document.resolve(&entry);
    image
        .as_stream()
        .expect("the image is a stream")
        .data
        .to_vec()
}

/// The output's `/Im1` as the tree's image reader delivers its samples, which reads a file's
/// colour and channel boxes where the sandbox's decoder alone does not.
fn read_through_image_reader(bytes: &[u8]) -> pdf_model::image::JpxSamples {
    let document = Document::open_with_limits(bytes.to_vec(), Limits::DEFAULT).expect("it opens");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let entry = document
        .get_key(&page.resources, "XObject")
        .as_dict()
        .and_then(|dict| dict.get("Im1"))
        .cloned()
        .expect("/Im1 in the resources");
    let image = document.resolve(&entry);
    let stream = image.as_stream().expect("the image is a stream");
    pdf_model::image::jpx_samples(
        &document,
        &stream.dict,
        &page.resources,
        (&stream.data, 1 << 20),
    )
    .expect("the image reader reads the written image")
}

/// A page whose `/Im1` is `source`, an 8 × 8 `JPXDecode` image in `space`, cleared on its left
/// half by [`masked_page`]'s region.
fn jpx_masked_page(source: &[u8], space: &str) -> Vec<u8> {
    let mut image = format!(
        "<< /Type /XObject /Subtype /Image /Width 8 /Height 8 /ColorSpace /{space} \
         /Filter /JPXDecode /Length {} >>\nstream\n",
        source.len()
    )
    .into_bytes();
    image.extend_from_slice(source);
    image.extend_from_slice(b"\nendstream");
    masked_page(image, b"null".to_vec())
}

/// Every integer of `raster` against `planes` (interleaved channels), the left four columns
/// being the cleared region and so zero.
fn assert_region_cleared_and_rest_kept(raster: &pdf_sandbox::Raster, planes: &[Vec<u64>]) {
    for row in 0..8usize {
        for col in 0..8usize {
            for (channel, plane) in planes.iter().enumerate() {
                let want = if col < 4 { 0 } else { plane[row * 8 + col] };
                assert_eq!(
                    raster.sample((row * 8 + col) * planes.len() + channel),
                    Some(want),
                    "row {row} column {col} channel {channel}"
                );
            }
        }
    }
}

/// A deep `JPXDecode` image of four colour components is cleared and written back as a JPX file
/// with its Reader Requirements box, every sample read back exactly (ADR 2480).
///
/// ISO/IEC 15444-1 I.5.3.3 enumerates two colour spaces for a JP2 file, so four colour
/// components cannot go back as JP2; T.801 M.11.1 makes the Reader Requirements box mandatory in
/// the JPX file that holds them, and T.801 Table M.25 enumerates 12 for CMYK. The region reads zero
/// and every other integer is the one the source held, at its own depth.
#[test]
fn a_four_component_deep_jpx_image_is_written_back_as_a_jpx_file() {
    pdf_sandbox::set_isolation(pdf_sandbox::Isolation::InProcess);
    let depths = [18u8, 20, 16, 24];
    let planes: Vec<Vec<u64>> = depths
        .iter()
        .zip(31u64..)
        .map(|(depth, seed)| deep_samples(*depth, 64, seed))
        .collect();
    let source = pdf_jpx_write::file(
        (8, 8),
        pdf_jpx_write::Space::Cmyk,
        &planes
            .iter()
            .zip(depths)
            .map(|(samples, depth)| pdf_jpx_write::Plane { depth, samples })
            .collect::<Vec<_>>(),
        None,
        &[],
    )
    .expect("the fixture's planes fit");
    let bytes = jpx_masked_page(&source, "DeviceCMYK");

    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "cleared: {:?}", report.refused);
    assert!(!contains(&out, &source), "the original codestream is gone");
    assert_eq!(
        image_entries(&out),
        ("JPXDecode".to_owned(), "DeviceCMYK".to_owned(), 0),
        "JPEG 2000 again, the space carried, no /BitsPerComponent"
    );
    let written = written_image_data(&out);
    let headers = pdf_model::jpeg2000::Headers::parse(&written).expect("a JPEG 2000 file");
    assert_eq!(
        headers.file_type.expect("an ftyp box").brand,
        *b"jpx ",
        "a JPX file"
    );
    assert_eq!(headers.colour.len(), 1);
    assert_eq!(
        headers.colour[0].enumerated,
        Some(12),
        "T.801 Table M.25's CMYK"
    );
    assert!(
        headers.top_level.contains(b"rreq") || headers.jp2_header_contents.contains(b"rreq"),
        "the Reader Requirements box T.801 M.11.1 makes mandatory"
    );
    let samples = read_through_image_reader(&out);
    assert_eq!(
        (samples.components, samples.depths.clone()),
        (4, depths.to_vec()),
        "the image reader reads four colour components at their own depths"
    );
    let raster = read_back_deep(&out);
    assert_eq!(raster.components, 4);
    for (channel, depth) in depths.iter().enumerate() {
        assert_eq!(raster.depth_of(channel), *depth, "channel {channel}");
    }
    assert_region_cleared_and_rest_kept(&raster, &planes);
}

/// A signed `JPXDecode` component keeps its sign statement through a redaction, at twelve bits
/// in grey and at twenty in RGB (ADR 2481).
///
/// ISO/IEC 15444-1 Table A-11 gives `Ssiz` a sign bit, and §8.9.5.2 of ISO 32000-2 defines the
/// samples as "integers in the domain 0 to 2 n -1" without a map from a signed value, so the
/// output stays JPEG 2000 and states the sign again: the twelve-bit image, which every other
/// filter could hold, is the case that would otherwise lose it. Each integer outside the region
/// reads back as it was and the region reads zero.
#[test]
fn a_signed_jpx_component_keeps_its_sign_statement_through_a_redaction() {
    pdf_sandbox::set_isolation(pdf_sandbox::Isolation::InProcess);
    let sign_bits = |out: &[u8]| -> Vec<bool> {
        pdf_model::jpeg2000::Headers::parse(&written_image_data(out))
            .expect("a JPEG 2000 file")
            .codestream
            .expect("a codestream")
            .depths
            .iter()
            .map(|depth| depth.signed)
            .collect()
    };

    let grey = vec![deep_samples(12, 64, 41)];
    let source = pdf_jpx_write::file(
        (8, 8),
        pdf_jpx_write::Space::Greyscale,
        &[pdf_jpx_write::Plane {
            depth: 12,
            samples: &grey[0],
        }],
        None,
        &[true],
    )
    .expect("the fixture's plane fits");
    let (report, out) = redact(&jpx_masked_page(&source, "DeviceGray"));
    assert!(report.refused.is_empty(), "cleared: {:?}", report.refused);
    assert_eq!(
        image_entries(&out).0,
        "JPXDecode",
        "a signed component is not written under FlateDecode, which cannot state its sign"
    );
    assert_eq!(sign_bits(&out), [true], "the twelve-bit sign is kept");
    assert_region_cleared_and_rest_kept(&read_back_deep(&out), &grey);

    let depths = [20u8, 20, 20];
    let planes: Vec<Vec<u64>> = depths
        .iter()
        .zip(43u64..)
        .map(|(depth, seed)| deep_samples(*depth, 64, seed))
        .collect();
    let source = pdf_jpx_write::file(
        (8, 8),
        pdf_jpx_write::Space::Srgb,
        &planes
            .iter()
            .zip(depths)
            .map(|(samples, depth)| pdf_jpx_write::Plane { depth, samples })
            .collect::<Vec<_>>(),
        None,
        &[true, false, true],
    )
    .expect("the fixture's planes fit");
    let (report, out) = redact(&jpx_masked_page(&source, "DeviceRGB"));
    assert!(report.refused.is_empty(), "cleared: {:?}", report.refused);
    assert_eq!(
        sign_bits(&out),
        [true, false, true],
        "each component's own sign is kept"
    );
    assert_eq!(read_through_image_reader(&out).components, 3);
    assert_region_cleared_and_rest_kept(&read_back_deep(&out), &planes);
}

/// A deep image whose `/SMaskInData` is 2 is written back so that the tree's image reader, not
/// only the sandbox's decoder, still reads its opacity channel and its premultiplication (ADR
/// 2480).
///
/// Table 87's `/SMaskInData` 2 says the colour channels were multiplied by the opacity; that
/// entry is carried, and the channel is typed plain in the file because the tree's decoder reads
/// no other channel type as opacity. Read through `pdf_model::image::jpx_samples`, the output
/// states an opacity channel, premultiplied, and every integer outside the region as it was.
#[test]
fn a_premultiplied_deep_jpx_image_reads_back_through_the_image_reader() {
    pdf_sandbox::set_isolation(pdf_sandbox::Isolation::InProcess);
    let grey = deep_samples(20, 64, 51);
    let alpha = deep_samples(18, 64, 53);
    let source = pdf_jpx_write::jp2(
        (8, 8),
        pdf_jpx_write::Colour::Greyscale,
        &[pdf_jpx_write::Plane {
            depth: 20,
            samples: &grey,
        }],
        Some((
            pdf_jpx_write::Plane {
                depth: 18,
                samples: &alpha,
            },
            pdf_jpx_write::Opacity::Plain,
        )),
    )
    .expect("the fixture's planes fit");
    let mut image = format!(
        "<< /Type /XObject /Subtype /Image /Width 8 /Height 8 /ColorSpace /DeviceGray \
         /SMaskInData 2 /Filter /JPXDecode /Length {} >>\nstream\n",
        source.len()
    )
    .into_bytes();
    image.extend_from_slice(&source);
    image.extend_from_slice(b"\nendstream");
    let (report, out) = redact(&masked_page(image, b"null".to_vec()));
    assert!(report.refused.is_empty(), "cleared: {:?}", report.refused);

    let document = Document::open_with_limits(out.clone(), Limits::DEFAULT).expect("it opens");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let entry = document
        .get_key(&page.resources, "XObject")
        .as_dict()
        .and_then(|dict| dict.get("Im1"))
        .cloned()
        .expect("/Im1");
    let written = document.resolve(&entry);
    let stream = written.as_stream().expect("a stream");
    let samples = pdf_model::image::jpx_samples(
        &document,
        &stream.dict,
        &page.resources,
        (&stream.data, 1 << 20),
    )
    .expect("the image reader reads the written image");
    assert!(samples.premultiplied, "/SMaskInData 2 still governs");
    let channel = samples.opacity.expect("the opacity channel is read");
    assert_eq!((samples.depths[0], samples.opacity_depth), (20, 18));
    let field = usize::from(samples.precision).div_ceil(8);
    let integer = |data: &[u8], at: usize| {
        data[at * field..(at + 1) * field]
            .iter()
            .fold(0u64, |value, byte| (value << 8) | u64::from(*byte))
    };
    for at in 0..64usize {
        let (want_grey, want_alpha) = if at % 8 < 4 {
            (0, 0)
        } else {
            (grey[at], alpha[at])
        };
        assert_eq!(integer(&samples.colour, at), want_grey, "pixel {at} colour");
        assert_eq!(integer(&channel, at), want_alpha, "pixel {at} opacity");
    }
}

/// A shallow `JPXDecode` image of two colour components in a raw codestream is cleared under
/// `FlateDecode`, which needs no colour specification box (ADRs 1371, 2480).
///
/// §7.4.9 has the dictionary's `/ColorSpace` govern the codestream's, and Table 87 gives every
/// other filter's samples up to sixteen bits, so an eight-bit image goes back as it did before
/// the JPX writer: only a component past sixteen bits, or one stating a sign, needs the file a
/// colour box belongs to. The space here is a `DeviceN` of two colorants with a Type 4 tint.
#[test]
fn a_shallow_two_component_raw_codestream_is_cleared_under_flate() {
    pdf_sandbox::set_isolation(pdf_sandbox::Isolation::InProcess);
    let planes: Vec<Vec<u64>> = (0..2).map(|seed| deep_samples(8, 64, 61 + seed)).collect();
    let codestream = pdf_jpx_write::codestream(
        8,
        8,
        &planes
            .iter()
            .map(|samples| pdf_jpx_write::Plane { depth: 8, samples })
            .collect::<Vec<_>>(),
    )
    .expect("the fixture's planes fit");
    let image = stream_object(
        "/Type /XObject /Subtype /Image /Width 8 /Height 8 /ColorSpace [/DeviceN [/A /B] \
         /DeviceGray 7 0 R] /Filter /JPXDecode",
        &codestream,
    );
    let function = stream_object(
        "/FunctionType 4 /Domain [0 1 0 1] /Range [0 1]",
        b"{ add 2 div }",
    );
    let (report, out) = redact(&masked_page(image, function));
    assert!(report.refused.is_empty(), "cleared: {:?}", report.refused);
    assert_eq!(
        image_entries(&out),
        ("FlateDecode".to_owned(), "DeviceN".to_owned(), 8),
        "the shallow image goes back under Flate, as before the JPX writer"
    );
}

/// A deep `JPXDecode` image of two colour components in a raw codestream is cleared and written
/// back as a raw codestream, as it came (`doc/questions/A2308`, ADR 7053).
///
/// The source is the tree's own lossless writer's raw codestream (`pdf_jpx_write::codestream`):
/// one tile, the reversible 5-3 filter at zero levels, so its decode is the planes exactly, at
/// twenty and eighteen bits, which Table 87 gives no other filter's sample. §7.4.9 admits no
/// colour specification of two channels, so the output departs from "a full JPX file
/// structure" exactly as the source did: a codestream starting `SOC`, `SIZ`, the `/DeviceN`
/// carried, and the report saying so on the page. Every integer outside the region reads back as
/// it was and the region reads zero.
#[test]
fn a_deep_two_component_raw_codestream_is_written_back_raw() {
    pdf_sandbox::set_isolation(pdf_sandbox::Isolation::InProcess);
    let depths = [20u8, 18];
    let planes: Vec<Vec<u64>> = depths
        .iter()
        .zip(71u64..)
        .map(|(depth, seed)| deep_samples(*depth, 64, seed))
        .collect();
    let codestream = pdf_jpx_write::codestream(
        8,
        8,
        &planes
            .iter()
            .zip(depths)
            .map(|(samples, depth)| pdf_jpx_write::Plane { depth, samples })
            .collect::<Vec<_>>(),
    )
    .expect("the fixture's planes fit");
    let image = stream_object(
        "/Type /XObject /Subtype /Image /Width 8 /Height 8 /ColorSpace [/DeviceN [/A /B] \
         /DeviceGray 7 0 R] /Filter /JPXDecode",
        &codestream,
    );
    let function = stream_object(
        "/FunctionType 4 /Domain [0 1 0 1] /Range [0 1]",
        b"{ add 2 div }",
    );
    let (report, out) = redact(&masked_page(image, function));
    assert!(report.refused.is_empty(), "cleared: {:?}", report.refused);
    assert!(
        !contains(&out, &codestream),
        "the original codestream is gone"
    );
    assert_eq!(
        image_entries(&out),
        ("JPXDecode".to_owned(), "DeviceN".to_owned(), 0),
        "JPEG 2000 again, the space carried, no /BitsPerComponent"
    );
    let written = written_image_data(&out);
    assert!(
        pdf_jpx_write::is_bare_codestream(&written),
        "a raw codestream, as the source was"
    );
    let raw: Vec<&Departure> = report
        .departures
        .iter()
        .filter(|departure| departure.detail.contains("raw JPEG 2000 codestream"))
        .collect();
    assert_eq!(raw.len(), 1, "{:#?}", report.departures);
    assert_eq!(raw[0].page, Some(1));
    assert!(
        raw[0].detail.contains("2 colour components"),
        "{}",
        raw[0].detail
    );
    // The decoder takes a bare codestream of two components for grey and an opacity channel,
    // as it took the source; the image reader reads them back as the `/DeviceN`'s two.
    let samples = read_through_image_reader(&out);
    assert_eq!((samples.components, samples.depths), (2, depths.to_vec()));
    let raster = read_back_deep(&out);
    assert_eq!(raster.channels(), 2);
    for (channel, depth) in depths.iter().enumerate() {
        assert_eq!(raster.depth_of(channel), *depth, "channel {channel}");
    }
    assert_region_cleared_and_rest_kept(&raster, &planes);
}

/// A deep `JPXDecode` image of five colour components in a raw codestream is cleared and written
/// back as a raw codestream, as it came (`doc/questions/A2308`, ADRs 7053 and 7069).
///
/// The source is `pdf_jpx_write::signed_codestream`'s five planes of 17 to 32 bits, the third
/// signed. A bare codestream says nothing of its space, and §7.4.9 gives the dictionary's
/// `/ColorSpace` precedence over anything the data says, so the confined decoder reads the five
/// components as five and leaves their meaning to the `/DeviceN`. The output is a codestream
/// starting `SOC`, `SIZ` again, stating each component's depth and sign as the source did, the
/// `/DeviceN` carried, one departure saying so on the page; the region reads zero and every
/// other integer reads back as it was.
#[test]
fn a_deep_five_component_raw_codestream_is_written_back_raw() {
    pdf_sandbox::set_isolation(pdf_sandbox::Isolation::InProcess);
    let depths = [17u8, 24, 20, 32, 19];
    let signs = [false, false, true, false, false];
    let planes: Vec<Vec<u64>> = depths
        .iter()
        .zip(81u64..)
        .map(|(depth, seed)| deep_samples(*depth, 64, seed))
        .collect();
    let codestream = pdf_jpx_write::signed_codestream(
        8,
        8,
        &planes
            .iter()
            .zip(depths)
            .map(|(samples, depth)| pdf_jpx_write::Plane { depth, samples })
            .collect::<Vec<_>>(),
        &signs,
    )
    .expect("the fixture's planes fit");
    let image = stream_object(
        "/Type /XObject /Subtype /Image /Width 8 /Height 8 /ColorSpace [/DeviceN \
         [/A /B /C /D /E] /DeviceGray 7 0 R] /Filter /JPXDecode",
        &codestream,
    );
    let function = stream_object(
        "/FunctionType 4 /Domain [0 1 0 1 0 1 0 1 0 1] /Range [0 1]",
        b"{ add add add add 5 div }",
    );
    let (report, out) = redact(&masked_page(image, function));
    assert!(report.refused.is_empty(), "cleared: {:?}", report.refused);
    assert!(
        !contains(&out, &codestream),
        "the original codestream is gone"
    );
    assert_eq!(
        image_entries(&out),
        ("JPXDecode".to_owned(), "DeviceN".to_owned(), 0),
        "JPEG 2000 again, the space carried, no /BitsPerComponent"
    );
    let written = written_image_data(&out);
    assert!(
        pdf_jpx_write::is_bare_codestream(&written),
        "a raw codestream, as the source was"
    );
    let stated: Vec<(u8, bool)> = pdf_model::jpeg2000::Headers::parse(&written)
        .expect("the written codestream parses")
        .codestream
        .expect("a SIZ marker")
        .depths
        .iter()
        .map(|depth| (depth.bits, depth.signed))
        .collect();
    assert_eq!(
        stated,
        depths.iter().copied().zip(signs).collect::<Vec<_>>(),
        "each component's depth and sign as the source stated them"
    );
    let raw: Vec<&Departure> = report
        .departures
        .iter()
        .filter(|departure| departure.detail.contains("raw JPEG 2000 codestream"))
        .collect();
    assert_eq!(raw.len(), 1, "{:#?}", report.departures);
    assert_eq!(raw[0].page, Some(1));
    assert!(
        raw[0].detail.contains("5 colour components"),
        "{}",
        raw[0].detail
    );
    let samples = read_through_image_reader(&out);
    assert_eq!((samples.components, samples.depths), (5, depths.to_vec()));
    let raster = read_back_deep(&out);
    assert_eq!(raster.channels(), 5);
    for (channel, depth) in depths.iter().enumerate() {
        assert_eq!(raster.depth_of(channel), *depth, "channel {channel}");
    }
    assert_region_cleared_and_rest_kept(&raster, &planes);
}

/// A tagged form one page draws once, its first sequence under a redaction. The structure tree's
/// marked-content references name the form (§14.7.5.2's `/Stm`) and draw nothing, so the page
/// owns the form and its own stream is edited (ADR 1196, ADR 3849): no stream of the output holds
/// the covered text, and the form keeps the producer's key.
#[test]
fn a_tagged_form_one_page_draws_is_edited_in_its_own_place() {
    let mut bytes = a_tagged_form_of_two_sequences_drawn_twice();
    let from = b"q 1 0 0 1 20 20 cm /Fm0 Do Q q 1 0 0 1 20 120 cm /Fm0 Do Q";
    // The second placement alone, padded so that the cross-reference offsets still hold.
    let mut to = b"q 1 0 0 1 20 120 cm /Fm0 Do Q".to_vec();
    to.resize(from.len(), b' ');
    let at = bytes
        .windows(from.len())
        .position(|window| window == from)
        .expect("the page's content");
    bytes[at..at + from.len()].copy_from_slice(&to);
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    let document = Document::open_with_limits(out, Limits::DEFAULT).expect("it opens");
    assert!(
        streams_holding(&document, "AAAA").is_empty(),
        "the covered text is in no stream of the output"
    );
    let streams = streams_holding(&document, "BBBB");
    assert_eq!(streams.len(), 1, "{streams:#?}");
    assert_eq!(streams[0].2, Some(1), "the form keeps the producer's key");
}

/// A two-page file whose `/Pages` node holds the resources both pages inherit (ISO 32000-2
/// §7.7.3.4, Table 31's `/Resources` "inheritable"): one form `/Fm1` drawing `KEEP` above and
/// `SECRET` below, and one image `/Im1` of [`distinct_samples`]. Page one draws what
/// `first_content` names under a redaction over the lower half; page two draws `second_content`.
fn inherited_fixture(first_content: &str, second_content: &str, shared_by: &str) -> Vec<u8> {
    inherited_fixture_with(first_content, second_content, shared_by, ("", &[]))
}

/// [`inherited_fixture`] with entries added to page two's dictionary and objects numbered from
/// twelve.
fn inherited_fixture_with(
    first_content: &str,
    second_content: &str,
    shared_by: &str,
    (second_extra, extra): (&str, &[&str]),
) -> Vec<u8> {
    inherited_fixture_written(
        first_content,
        ("", second_content.as_bytes()),
        shared_by,
        (second_extra, extra),
    )
}

/// [`inherited_fixture_with`] with page two's content stream written as `second_bytes` under
/// the stream dictionary entries `second_filter`.
fn inherited_fixture_written(
    first_content: &str,
    (second_filter, second_bytes): (&str, &[u8]),
    shared_by: &str,
    (second_extra, extra): (&str, &[&str]),
) -> Vec<u8> {
    let form = "BT /F1 12 Tf 20 150 Td (KEEP) Tj ET\nBT /F1 12 Tf 20 50 Td (SECRET) Tj ET";
    let resources = "<< /XObject << /Fm1 5 0 R /Im1 9 0 R >> /Font << /F1 7 0 R >> >>";
    let (tree_resources, page_resources) = match shared_by {
        "inherited" => (format!(" /Resources {resources}"), String::new()),
        _ => (String::new(), " /Resources 10 0 R".to_owned()),
    };
    let samples = distinct_samples();
    let mut second = format!(
        "<< /Length {}{second_filter} >>\nstream\n",
        second_bytes.len() + 1
    )
    .into_bytes();
    second.extend_from_slice(second_bytes);
    second.extend_from_slice(b"\nendstream");
    let objects: Vec<Vec<u8>> = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        format!("<< /Type /Pages /Kids [3 0 R 8 0 R] /Count 2{tree_resources} >>").into_bytes(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200]{page_resources} /Contents 4 0 \
             R /Annots [6 0 R] >>"
        )
        .into_bytes(),
        format!(
            "<< /Length {} >>\nstream\n{first_content}\nendstream",
            first_content.len() + 1
        )
        .into_bytes(),
        format!(
            "<< /Type /XObject /Subtype /Form /BBox [0 0 200 200] /Length {} >>\nstream\n{form}\n\
             endstream",
            form.len() + 1
        )
        .into_bytes(),
        b"<< /Type /Annot /Subtype /Redact /Rect [0 0 200 100] /QuadPoints [0 100 200 100 0 0 \
          200 0] >>"
            .to_vec(),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200]{page_resources} /Contents 11 \
             0 R{second_extra} >>"
        )
        .into_bytes(),
        {
            let mut image = b"<< /Type /XObject /Subtype /Image /Width 8 /Height 8 /ColorSpace \
                              /DeviceGray /BitsPerComponent 8 /Length 64 >>\nstream\n"
                .to_vec();
            image.extend_from_slice(&samples);
            image.extend_from_slice(b"\nendstream");
            image
        },
        resources.as_bytes().to_vec(),
        second,
    ];
    let mut objects = objects;
    objects.extend(extra.iter().map(|object| object.as_bytes().to_vec()));
    assemble_bytes(&objects)
}

/// Whether any stream of the output, decoded, holds `needle` — every object number the file
/// defines, so an object no page names is searched too.
fn any_stream_holds(bytes: &[u8], needle: &[u8]) -> bool {
    let document = Document::open_with_limits(bytes.to_vec(), Limits::DEFAULT).expect("it opens");
    document.xref().object_numbers().any(|number| {
        let object = document.get(document.defined_id(number));
        object.as_stream().is_some_and(|stream| {
            document
                .decoded_stream_data(stream)
                .is_some_and(|data| contains(&data, needle))
        })
    })
}

/// The page the redaction is not on draws exactly what it drew: its pixels through the
/// correctness oracle, before and after, compared whole.
fn second_page_unchanged(before: &[u8], after: &[u8]) {
    let before = support::oracle(before, 1);
    let after = support::oracle(after, 1);
    assert_eq!((before.width, before.height), (after.width, after.height));
    assert!(
        before.data == after.data,
        "the page without the redaction draws what it drew"
    );
}

/// A form both pages inherit from `/Pages` (§7.7.3.4) that only the redacted page draws: the
/// page's resources are shared by construction, so the form cannot be proved the page's by its
/// references — but nothing else draws it, so the producer's stream left in the file would be the
/// covered text kept where no page shows it. The form takes the edit in its own place, and the
/// other page, which inherits the name and never draws it, draws what it drew (§12.5.6.23,
/// ADR 3861).
#[test]
fn a_form_inherited_by_a_page_that_never_draws_it_keeps_no_covered_marks() {
    let bytes = inherited_fixture("/Fm1 Do", "0 0 1 rg 20 20 50 50 re f", "inherited");
    assert!(any_stream_holds(&bytes, b"SECRET"), "the fixture holds it");
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    assert!(
        !any_stream_holds(&out, b"SECRET"),
        "no stream of the output holds the covered text"
    );
    assert!(any_stream_holds(&out, b"KEEP"), "the uncovered text stays");
    assert_eq!(page_text(&out).trim(), "KEEP");
    second_page_unchanged(&bytes, &out);
}

/// The same shape where the two pages name one indirect `/Resources` dictionary (§7.7.3.3)
/// rather than inheriting it: the other page reaches the form and never draws it.
#[test]
fn a_form_in_resources_another_page_names_and_never_draws_keeps_no_covered_marks() {
    let bytes = inherited_fixture("/Fm1 Do", "0 0 1 rg 20 20 50 50 re f", "named");
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    assert!(!any_stream_holds(&out, b"SECRET"));
    assert_eq!(page_text(&out).trim(), "KEEP");
    second_page_unchanged(&bytes, &out);
}

/// Where the other page does draw the inherited form, its placement's marks are content the
/// annotation did not identify, and the original is kept for it whole (ADR 1196 §2).
#[test]
fn an_inherited_form_the_other_page_draws_is_kept_for_it() {
    let bytes = inherited_fixture("/Fm1 Do", "/Fm1 Do", "inherited");
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    assert_eq!(page_text(&out).trim(), "KEEP");
    let document = Document::open_with_limits(out.clone(), Limits::DEFAULT).expect("it opens");
    let second = pdf_model::Pages::new(&document).get(1).expect("page two");
    assert!(
        pdf_model::interpret(&document, &second)
            .text
            .contains("SECRET")
    );
    second_page_unchanged(&bytes, &out);
}

/// A page whose content does not decode whole cannot be read as never drawing the form it
/// inherits (2391-Y13): page two's `/Contents` is a Flate stream cut short after a fill and before
/// its `/Fm1 Do`, or a stream under a filter no part of ISO 32000-2 §7.4 defines. A reader that
/// recovers more of it may draw the form, so the original stays whole for that page and the
/// redacted page draws its own copy (ADR 3861's search errs toward drawn).
#[test]
fn a_page_whose_content_does_not_decode_keeps_the_form_it_inherits() {
    let drawn = b"0 0 1 rg 20 20 50 50 re f\n/Fm1 Do\n";
    let encoded = flate_encode(drawn, 6).expect("the fixture's content compresses");
    let cut = &encoded[..encoded.len().saturating_sub(8)];
    let refused: &[u8] = b"/Fm1 Do";
    for (filter, bytes) in [
        (" /Filter /FlateDecode", cut),
        (" /Filter /NoSuchDecode", refused),
    ] {
        let bytes = inherited_fixture_written("/Fm1 Do", (filter, bytes), "inherited", ("", &[]));
        // Not [`redact`], whose check reads page two as this reader draws it and so finds
        // `SECRET` drawn by no page: keeping it for the page this reader cannot read whole is
        // the behaviour under test.
        let (report, mut outputs) = redact_asking(&bytes, None, OnRefusal::WriteNothing);
        assert!(report.refused.is_empty(), "{filter}: {:?}", report.refused);
        assert_eq!(outputs.len(), 1, "{filter}: one input, one output");
        let out = outputs.remove(0).1;
        assert_eq!(page_text(&out).trim(), "KEEP", "{filter}");
        assert!(
            any_stream_holds(&out, b"SECRET"),
            "{filter}: the original is kept whole for the page that may draw it"
        );
    }
}

/// The same for a form whose content does not decode whole (ADR 4112): page two draws a
/// form `/Fw` that states no `/Resources`, so it is read against page two's (Table 93), and whose
/// Flate stream is cut short after a fill and before its `/Fm1 Do`. The decode keeps the prefix
/// it had (ADR 0343), which names no form; a reader recovering more of the stream may draw
/// `/Fm1`, so the original stays whole for page two and the redacted page draws its own copy.
/// `ASCIIHexDecode` carries the cut Flate bytes in a fixture written as text (§7.4.2, §7.4.4).
#[test]
fn a_form_whose_content_does_not_decode_whole_keeps_the_form_it_may_draw() {
    let drawn = b"0 0 1 rg 20 20 50 50 re f\n/Fm1 Do\n";
    let encoded = flate_encode(drawn, 6).expect("the fixture's content compresses");
    let cut = &encoded[..encoded.len().saturating_sub(8)];
    let mut hex = String::new();
    for byte in cut {
        write!(hex, "{byte:02x}").expect("a string takes the write");
    }
    hex.push('>');
    let wrapper = format!(
        "<< /Type /XObject /Subtype /Form /BBox [0 0 200 200] /Filter [/ASCIIHexDecode \
         /FlateDecode] /Length {} >>\nstream\n{hex}\nendstream",
        hex.len() + 1
    );
    let bytes = inherited_fixture_with(
        "/Fm1 Do",
        "/Fw Do",
        "inherited",
        (
            " /Resources << /XObject << /Fm1 5 0 R /Fw 12 0 R >> /Font << /F1 7 0 R >> >>",
            &[&wrapper],
        ),
    );
    let (report, mut outputs) = redact_asking(&bytes, None, OnRefusal::WriteNothing);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    assert_eq!(outputs.len(), 1, "one input, one output");
    let out = outputs.remove(0).1;
    assert_eq!(page_text(&out).trim(), "KEEP");
    assert!(
        any_stream_holds(&out, b"SECRET"),
        "the original is kept whole for the page whose form may draw it"
    );
}

/// An image both pages inherit that only the redacted page draws: its samples under the region
/// are destroyed in the image's own place, so no copy of the producer's samples is left in the
/// file for a page that never draws them (§12.5.6.23's "that portion of the image data shall be
/// destroyed", ADR 3861).
#[test]
fn an_image_inherited_by_a_page_that_never_draws_it_keeps_no_covered_samples() {
    let bytes = inherited_fixture(
        "q 200 0 0 200 0 0 cm /Im1 Do Q",
        "0 0 1 rg 20 20 50 50 re f",
        "inherited",
    );
    let samples = distinct_samples();
    assert!(any_stream_holds(&bytes, &samples));
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    assert!(
        !any_stream_holds(&out, &samples[32..]),
        "no stream holds the rows the region covered (the image's lower half, §8.9.5's rows \
         from the top)"
    );
    second_page_unchanged(&bytes, &out);
}

/// A form `/Fm1` holding a nested form `/Fm2` that draws `KEEP` above and `SECRET` below; page
/// one draws `/Fm1`, which also draws `HIDDEN` low on the page itself, under a redaction over the
/// lower half; page two draws `/Fm2` directly. With
/// `inherited`, both forms are in resources the pages inherit from `/Pages`; without it, page one
/// states resources naming `/Fm1` alone and page two resources naming `/Fm2` alone.
fn nested_fixture(inherited: bool) -> Vec<u8> {
    let form = "BT /F1 12 Tf 20 150 Td (KEEP) Tj ET\nBT /F1 12 Tf 20 50 Td (SECRET) Tj ET";
    let outer = "BT /F1 12 Tf 20 30 Td (HIDDEN) Tj ET\n/Fm2 Do";
    let (pages_resources, first, second) = if inherited {
        (
            " /Resources << /XObject << /Fm1 5 0 R /Fm2 9 0 R >> /Font << /F1 7 0 R >> >>",
            String::new(),
            String::new(),
        )
    } else {
        (
            "",
            " /Resources << /XObject << /Fm1 5 0 R >> >>".to_owned(),
            " /Resources << /XObject << /Fm2 9 0 R >> >>".to_owned(),
        )
    };
    let objects: Vec<String> = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        format!("<< /Type /Pages /Kids [3 0 R 8 0 R] /Count 2{pages_resources} >>"),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200]{first} /Contents 4 0 R \
             /Annots [6 0 R] >>"
        ),
        "<< /Length 8 >>\nstream\n/Fm1 Do\nendstream".to_owned(),
        format!(
            "<< /Type /XObject /Subtype /Form /BBox [0 0 200 200] /Resources << /XObject << /Fm2 \
             9 0 R >> /Font << /F1 7 0 R >> >> /Length {} >>\nstream\n{outer}\nendstream",
            outer.len() + 1
        ),
        "<< /Type /Annot /Subtype /Redact /Rect [0 0 200 100] /QuadPoints [0 100 200 100 0 0 200 \
         0] >>"
            .to_owned(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200]{second} /Contents 10 0 R >>"),
        format!(
            "<< /Type /XObject /Subtype /Form /BBox [0 0 200 200] /Resources << /Font << /F1 7 0 \
             R >> >> /Length {} >>\nstream\n{form}\nendstream",
            form.len() + 1
        ),
        "<< /Length 8 >>\nstream\n/Fm2 Do\nendstream".to_owned(),
    ];
    assemble(&objects)
}

/// The one stream of the output holding `SECRET` is the producer's `/Fm2`, which page two draws,
/// and none holds the outer form's `HIDDEN`; page one draws `KEEP` alone and page two what it
/// drew.
fn only_the_drawn_original_holds_the_secret(bytes: &[u8], out: &[u8]) {
    let document = Document::open_with_limits(out.to_vec(), Limits::DEFAULT).expect("it opens");
    let holding: Vec<u32> = document
        .xref()
        .object_numbers()
        .filter(|number| {
            let object = document.get(document.defined_id(*number));
            object.as_stream().is_some_and(|stream| {
                document
                    .decoded_stream_data(stream)
                    .is_some_and(|data| contains(&data, b"SECRET"))
            })
        })
        .collect();
    assert_eq!(holding.len(), 1, "one stream holds the secret: {holding:?}");
    assert!(
        !any_stream_holds(out, b"HIDDEN"),
        "no stream holds what the outer form drew under the region"
    );
    assert_eq!(page_text(out).trim(), "KEEP");
    let second = pdf_model::Pages::new(&document).get(1).expect("page two");
    assert!(
        pdf_model::interpret(&document, &second)
            .text
            .contains("SECRET")
    );
    second_page_unchanged(bytes, out);
}

/// An inherited form only the redacted page draws, holding a form the other page draws itself:
/// the outer form takes its edit in its own place and names the inner form's copy, and the inner
/// form is kept whole for the page that draws it (ADR 1196 §3, ADR 3861).
#[test]
fn an_inherited_form_holding_a_form_the_other_page_draws_is_edited_in_place() {
    let bytes = nested_fixture(true);
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    only_the_drawn_original_holds_the_secret(&bytes, &out);
}

/// A form the redacted page owns outright holding a form another page draws: the page's own
/// resources name the owned form's slot, and are not rebuilt from the producer's form because it
/// reaches the inner form's copy (ADR 3861).
#[test]
fn an_owned_form_holding_a_form_another_page_draws_is_not_rebuilt_from_the_producer_s() {
    let bytes = nested_fixture(false);
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    only_the_drawn_original_holds_the_secret(&bytes, &out);
}

/// The other page draws the inherited form only from an annotation's appearance, a form that
/// states no `/Resources` and so resolves `/Fm1` in the page's (ADR 0255): that is a placement,
/// and the original is kept for it whole (ADR 1196 §2, ADR 3861).
#[test]
fn an_inherited_form_an_appearance_on_the_other_page_draws_is_kept_for_it() {
    let bytes = inherited_fixture_with(
        "/Fm1 Do",
        "",
        "inherited",
        (
            " /Annots [12 0 R]",
            &[
                "<< /Type /Annot /Subtype /Square /Rect [0 0 200 200] /AP << /N 13 0 R >> >>",
                "<< /Type /XObject /Subtype /Form /BBox [0 0 200 200] /Length 8 >>\nstream\n\
                 /Fm1 Do\nendstream",
            ],
        ),
    );
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    assert_eq!(page_text(&out).trim(), "KEEP");
    assert!(any_stream_holds(&out, b"SECRET"), "the original is kept");
    second_page_unchanged(&bytes, &out);
}

/// [`page_with`]'s page as the first of two that inherit `resources` from `/Pages` (§7.7.3.4);
/// the second, numbered after `extras`, draws `second` and carries no redaction.
fn two_pages_inheriting(
    resources: &str,
    (first, second): (&str, &str),
    rect: [f32; 4],
    extras: &[Vec<u8>],
) -> Vec<u8> {
    let second_page = 6 + extras.len();
    let mut objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        format!(
            "<< /Type /Pages /Kids [3 0 R {second_page} 0 R] /Count 2 /Resources {resources} >>"
        )
        .into_bytes(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R /Annots [5 0 R] >>"
            .to_vec(),
        stream_object("", first.as_bytes()),
        format!(
            "<< /Type /Annot /Subtype /Redact /Rect [{} {} {} {}] >>",
            rect[0], rect[1], rect[2], rect[3]
        )
        .into_bytes(),
    ];
    objects.extend(extras.iter().cloned());
    objects.push(
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents {} 0 R >>",
            second_page + 1
        )
        .into_bytes(),
    );
    objects.push(stream_object("", second.as_bytes()));
    assemble_bytes(&objects)
}

/// A soft mask's group under a graphics state both pages inherit, set only on the redacted page:
/// the group's covered text is removed and no stream of the output holds it, and the other page
/// draws what it drew (§11.6.5.1, §12.5.6.23, ADR 3861).
#[test]
fn an_inherited_soft_mask_group_only_the_redacted_page_sets_keeps_no_covered_text() {
    let group = stream_object(
        "/Type /XObject /Subtype /Form /BBox [0 0 200 200] \
         /Group << /S /Transparency /CS /DeviceGray >> /Resources << /Font << /F1 6 0 R >> >>",
        b"1 g 0 0 200 200 re f BT /F1 24 Tf 0 g 60 70 Td (SECRET) Tj ET",
    );
    let region = [55.0, 55.0, 160.0, 100.0];
    let bytes = two_pages_inheriting(
        "<< /ExtGState << /GS0 << /SMask << /Type /Mask /S /Luminosity /G 7 0 R >> >> >> >>",
        (
            "q /GS0 gs 0 0 1 rg 20 20 160 160 re f Q",
            "0 0 1 rg 20 20 50 50 re f",
        ),
        region,
        &[
            b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
            group,
        ],
    );
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    assert!(
        !any_stream_holds(&out, b"SECRET"),
        "no stream holds the mask's text"
    );
    held_outside_and_blank_inside(&bytes, &out, region, &[]);
    second_page_unchanged(&bytes, &out);
}

/// A sampled shading pattern both pages inherit, painted only on the redacted page: the samples
/// only the region's circles carry are destroyed and no stream of the output holds the
/// producer's table, and the other page draws what it drew (§8.7.4.5.4, §12.5.6.23, ADR 3861).
#[test]
fn an_inherited_shading_pattern_only_the_redacted_page_paints_keeps_no_covered_samples() {
    let mut objects = sampled_radial("false false");
    let shading = objects.remove(0);
    let mut pattern = b"<< /PatternType 2 /Shading ".to_vec();
    pattern.extend_from_slice(&shading);
    pattern.extend_from_slice(b" >>");
    let region = [80.0, 80.0, 120.0, 120.0];
    let bytes = two_pages_inheriting(
        "<< /Pattern << /P0 6 0 R >> >>",
        (
            "/Pattern cs /P0 scn 20 20 160 160 re f",
            "0 0 1 rg 20 20 50 50 re f",
        ),
        region,
        &[pattern, objects.remove(0)],
    );
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    let original: Vec<u8> = (0..17u8).map(|k| 40 + k * 12).collect();
    assert!(
        any_stream_holds(&bytes, &original),
        "the fixture holds the table"
    );
    assert!(
        !any_stream_holds(&out, &original),
        "no stream holds the table with the inner circles' samples"
    );
    held_outside_and_blank_inside(&bytes, &out, region, &[]);
    second_page_unchanged(&bytes, &out);
}

/// [`two_pages_inheriting`]'s fixture whose inherited resources state `entry` **directly**, its
/// sampled function (object 7) the only object it references; object 6 is a font no stream uses.
fn two_pages_inheriting_directly(entry: &str, (first, second): (&str, &str)) -> Vec<u8> {
    let mut objects = sampled_radial("false false");
    let shading = String::from_utf8(objects.remove(0)).expect("the fixture is ASCII");
    two_pages_inheriting(
        &entry.replace("SHADING", &shading),
        (first, second),
        [80.0, 80.0, 120.0, 120.0],
        &[
            b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
            objects.remove(0),
        ],
    )
}

/// A shading pattern written directly in the resources both pages inherit, painted only on the
/// redacted page: there is no object to take the edit in place, so the inherited dictionary is
/// restated with the edited entry, no stream of the output holds the producer's table, and the
/// other page draws what it drew (§7.7.3.4, §8.7.4.5.4, §12.5.6.23, ADR 3869).
#[test]
fn a_direct_shading_pattern_only_the_redacted_page_paints_keeps_no_covered_samples() {
    let bytes = two_pages_inheriting_directly(
        "<< /Pattern << /P0 << /PatternType 2 /Shading SHADING >> >> >>",
        (
            "/Pattern cs /P0 scn 20 20 160 160 re f",
            "0 0 1 rg 20 20 50 50 re f",
        ),
    );
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    let original: Vec<u8> = (0..17u8).map(|k| 40 + k * 12).collect();
    assert!(
        any_stream_holds(&bytes, &original),
        "the fixture holds the table"
    );
    assert!(
        !any_stream_holds(&out, &original),
        "no stream holds the table with the inner circles' samples"
    );
    held_outside_and_blank_inside(&bytes, &out, [80.0, 80.0, 120.0, 120.0], &[]);
    second_page_unchanged(&bytes, &out);
}

/// A shading written directly in the resources both pages inherit, painted by `sh` only on the
/// redacted page: the same restatement (§7.7.3.4, §8.7.4.5.4, §12.5.6.23, ADR 3869).
#[test]
fn a_direct_shading_only_the_redacted_page_paints_keeps_no_covered_samples() {
    let bytes = two_pages_inheriting_directly(
        "<< /Shading << /Sh0 SHADING >> >>",
        (
            "q 20 20 160 160 re W n /Sh0 sh Q",
            "0 0 1 rg 20 20 50 50 re f",
        ),
    );
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    let original: Vec<u8> = (0..17u8).map(|k| 40 + k * 12).collect();
    assert!(
        !any_stream_holds(&out, &original),
        "no stream holds the table with the inner circles' samples"
    );
    held_outside_and_blank_inside(&bytes, &out, [80.0, 80.0, 120.0, 120.0], &[]);
    second_page_unchanged(&bytes, &out);
}

/// A shading written directly in inherited resources that the other page paints too is that
/// page's drawing, and is kept for it: the producer's table stays and the other page draws what
/// it drew (§7.7.3.4, §12.5.6.23, ADR 3869).
#[test]
fn a_direct_shading_the_other_page_paints_is_kept_for_it() {
    let bytes = two_pages_inheriting_directly(
        "<< /Shading << /Sh0 SHADING >> >>",
        (
            "q 20 20 160 160 re W n /Sh0 sh Q",
            "q 0 0 60 60 re W n /Sh0 sh Q",
        ),
    );
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    let original: Vec<u8> = (0..17u8).map(|k| 40 + k * 12).collect();
    assert!(
        any_stream_holds(&out, &original),
        "the other page's table is kept"
    );
    held_outside_and_blank_inside(&bytes, &out, [80.0, 80.0, 120.0, 120.0], &[]);
    second_page_unchanged(&bytes, &out);
}

/// A shading written directly in a category table the inherited resources name by reference, from
/// a resource dictionary the `/Pages` node names by reference: the table is the object restated,
/// and the other page still resolves every name it had (§7.7.3.4, §12.5.6.23, ADR 3869).
#[test]
fn a_direct_shading_in_a_table_named_by_reference_is_restated_in_the_table() {
    let mut objects = sampled_radial("false false");
    let shading = String::from_utf8(objects.remove(0)).expect("the fixture is ASCII");
    let bytes = two_pages_inheriting(
        "6 0 R",
        ("q 20 20 160 160 re W n /Sh0 sh Q", "0 0 1 rg 20 20 50 50 re f"),
        [80.0, 80.0, 120.0, 120.0],
        &[
            b"<< /Shading 8 0 R /ProcSet [/PDF] >>".to_vec(),
            objects.remove(0),
            format!("<< /Sh0 {shading} /Sh1 << /ShadingType 2 /ColorSpace /DeviceGray /Coords [0 0 1 0] /Function << /FunctionType 2 /Domain [0 1] /N 1 >> >> >>").into_bytes(),
        ],
    );
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    let original: Vec<u8> = (0..17u8).map(|k| 40 + k * 12).collect();
    assert!(
        !any_stream_holds(&out, &original),
        "no stream holds the table with the inner circles' samples"
    );
    let document = Document::open_with_limits(out.clone(), Limits::DEFAULT).expect("it opens");
    let second = pdf_model::Pages::new(&document).get(1).expect("page two");
    let shadings = document.get_key(&second.resources, "Shading");
    let shadings = shadings.as_dict().expect("the table");
    assert!(
        shadings.get("Sh0").is_some() && shadings.get("Sh1").is_some(),
        "the other page resolves both names: {shadings:?}"
    );
    held_outside_and_blank_inside(&bytes, &out, [80.0, 80.0, 120.0, 120.0], &[]);
    second_page_unchanged(&bytes, &out);
}
/// An element whose only sequence a page's copy of a shared form lost whole, while the other page
/// still draws the form whole, is kept as the producer wrote it: the copy holds none of its
/// content and its parent-tree entry names no element there, so nothing the redacted page shows
/// reaches the element's `/ActualText`, which still describes what the other page draws
/// (§14.7.5.4, §14.9.4, ADR 3925).
#[test]
fn an_element_a_copy_lost_whole_is_kept_where_another_page_draws_the_form_whole() {
    let (report, out) = redact(&a_tagged_form_shared_by_two_pages());
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    let document = Document::open_with_limits(out, Limits::DEFAULT).expect("it opens");
    let catalog = document.catalog().expect("a catalog");
    let root = document.get_key(&catalog, "StructTreeRoot");
    let root = root.as_dict().expect("a root");
    let Object::Array(top) = document.get_key(root, "K") else {
        panic!("the root's /K is an array");
    };
    assert_eq!(top.len(), 2, "no element is added: {top:?}");
    let cut = document.resolve(&top[0]);
    let cut = cut.as_dict().expect("cut");
    assert_eq!(
        document
            .get_key(cut, "ActualText")
            .as_string()
            .map(<[u8]>::to_vec),
        Some(b"AAAA".to_vec()),
        "{cut:?}"
    );
    let reference = document.get_key(cut, "K");
    let reference = reference.as_dict().expect("the producer's one reference");
    let form = reference.get("Stm").and_then(Object::as_reference);
    let shown = streams_holding(&document, "AAAA");
    assert_eq!(shown.len(), 1, "{shown:#?}");
    assert_eq!(form, Some(shown[0].0), "it names the producer's form alone");
    let second = pdf_model::Pages::new(&document).get(1).expect("page two");
    assert!(
        pdf_model::interpret(&document, &second)
            .text
            .contains("AAAA"),
        "the other page draws the form whole"
    );
}

/// Two pages that each name their resources themselves (§7.7.3.3) — the first `first.0`, the
/// second `second.0` — under one `/Pages` node that states none; the first draws `first.1` under
/// the region (80, 80)–(120, 120), the second, numbered after `extras`, draws `second.1`.
fn two_pages_naming(first: (&str, &str), second: (&str, &str), extras: &[Vec<u8>]) -> Vec<u8> {
    let second_page = 6 + extras.len();
    let mut objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        format!("<< /Type /Pages /Kids [3 0 R {second_page} 0 R] /Count 2 >>").into_bytes(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources {} \
             /Contents 4 0 R /Annots [5 0 R] >>",
            first.0
        )
        .into_bytes(),
        stream_object("", first.1.as_bytes()),
        b"<< /Type /Annot /Subtype /Redact /Rect [80 80 120 120] >>".to_vec(),
    ];
    objects.extend(extras.iter().cloned());
    objects.push(
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources {} /Contents {} 0 R >>",
            second.0,
            second_page + 1
        )
        .into_bytes(),
    );
    objects.push(stream_object("", second.1.as_bytes()));
    assemble_bytes(&objects)
}

/// [`two_pages_naming`] with object 6 the resource dictionary `holder` both pages name, in which
/// `SHADING` stands for [`sampled_radial`]'s shading written directly; object 7 is its function.
fn two_pages_naming_directly(holder: &str, (first, second): (&str, &str)) -> Vec<u8> {
    let mut objects = sampled_radial("false false");
    let shading = String::from_utf8(objects.remove(0)).expect("the fixture is ASCII");
    two_pages_naming(
        ("6 0 R", first),
        ("6 0 R", second),
        &[
            holder.replace("SHADING", &shading).into_bytes(),
            objects.remove(0),
        ],
    )
}

/// The producer's sample table, which every fixture here holds and the region covers part of.
fn the_sample_table() -> Vec<u8> {
    (0..17u8).map(|k| 40 + k * 12).collect()
}

/// A shading written directly in the one `/Resources` object both pages name (§7.7.3.3), painted
/// only on the redacted page: the shared object is restated with the edited entry, no stream of
/// the output holds the producer's table, and the other page draws what it drew (§12.5.6.23,
/// ADR 3873).
#[test]
fn a_direct_shading_in_resources_both_pages_name_keeps_no_covered_samples() {
    let bytes = two_pages_naming_directly(
        "<< /Shading << /Sh0 SHADING >> >>",
        (
            "q 20 20 160 160 re W n /Sh0 sh Q",
            "0 0 1 rg 20 20 50 50 re f",
        ),
    );
    assert!(any_stream_holds(&bytes, &the_sample_table()));
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    assert!(
        !any_stream_holds(&out, &the_sample_table()),
        "no stream holds the table with the inner circles' samples"
    );
    held_outside_and_blank_inside(&bytes, &out, [80.0, 80.0, 120.0, 120.0], &[]);
    second_page_unchanged(&bytes, &out);
}

/// The same with a shading pattern written directly in the shared object (§8.7.4.5.4, ADR 3873).
#[test]
fn a_direct_shading_pattern_in_resources_both_pages_name_keeps_no_covered_samples() {
    let bytes = two_pages_naming_directly(
        "<< /Pattern << /P0 << /PatternType 2 /Shading SHADING >> >> >>",
        (
            "/Pattern cs /P0 scn 20 20 160 160 re f",
            "0 0 1 rg 20 20 50 50 re f",
        ),
    );
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    assert!(!any_stream_holds(&out, &the_sample_table()));
    held_outside_and_blank_inside(&bytes, &out, [80.0, 80.0, 120.0, 120.0], &[]);
    second_page_unchanged(&bytes, &out);
}

/// Where the other page paints the shared entry too, it is that page's drawing and is kept for it
/// (§12.5.6.23, ADR 3873).
#[test]
fn a_direct_shading_in_resources_both_pages_name_and_paint_is_kept_for_the_other() {
    let bytes = two_pages_naming_directly(
        "<< /Shading << /Sh0 SHADING >> >>",
        (
            "q 20 20 160 160 re W n /Sh0 sh Q",
            "q 0 0 60 60 re W n /Sh0 sh Q",
        ),
    );
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    assert!(
        any_stream_holds(&out, &the_sample_table()),
        "the other page's table is kept"
    );
    held_outside_and_blank_inside(&bytes, &out, [80.0, 80.0, 120.0, 120.0], &[]);
    second_page_unchanged(&bytes, &out);
}

/// A shading written directly in a `/Shading` table both pages' own resource dictionaries name by
/// reference: the table is the object restated, and the other page still resolves every name it
/// had (§7.7.3.3, §12.5.6.23, ADR 3873).
#[test]
fn a_direct_shading_in_a_table_both_pages_name_is_restated_in_the_table() {
    let mut objects = sampled_radial("false false");
    let shading = String::from_utf8(objects.remove(0)).expect("the fixture is ASCII");
    let bytes = two_pages_naming(
        ("<< /Shading 6 0 R >>", "q 20 20 160 160 re W n /Sh0 sh Q"),
        ("<< /Shading 6 0 R >>", "0 0 1 rg 20 20 50 50 re f"),
        &[
            format!("<< /Sh0 {shading} /Sh1 << /ShadingType 2 /ColorSpace /DeviceGray /Coords [0 0 1 0] /Function << /FunctionType 2 /Domain [0 1] /N 1 >> >> >>").into_bytes(),
            objects.remove(0),
        ],
    );
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    assert!(!any_stream_holds(&out, &the_sample_table()));
    let document = Document::open_with_limits(out.clone(), Limits::DEFAULT).expect("it opens");
    let second = pdf_model::Pages::new(&document).get(1).expect("page two");
    let shadings = document.get_key(&second.resources, "Shading");
    let shadings = shadings.as_dict().expect("the table");
    assert!(
        shadings.get("Sh0").is_some() && shadings.get("Sh1").is_some(),
        "the other page resolves both names: {shadings:?}"
    );
    held_outside_and_blank_inside(&bytes, &out, [80.0, 80.0, 120.0, 120.0], &[]);
    second_page_unchanged(&bytes, &out);
}

/// A form only the redacted page draws, whose `/Resources` is an object the other page names as
/// its own, holding the shading directly: the form's edit names the replacement, and the shared
/// object is restated with it too, so the other page, which never paints it, keeps no covered
/// sample for nothing (§7.8.3, §12.5.6.23, ADR 3873).
#[test]
fn a_direct_shading_in_a_form_s_resources_another_page_names_keeps_no_covered_samples() {
    let mut objects = sampled_radial("false false");
    let shading = String::from_utf8(objects.remove(0)).expect("the fixture is ASCII");
    let bytes = two_pages_naming(
        ("<< /XObject << /Fm1 8 0 R >> >>", "/Fm1 Do"),
        ("6 0 R", "0 0 1 rg 20 20 50 50 re f"),
        &[
            format!("<< /Shading << /Sh0 {shading} >> >>").into_bytes(),
            objects.remove(0),
            stream_object(
                "/Type /XObject /Subtype /Form /BBox [0 0 200 200] /Resources 6 0 R",
                b"q 20 20 160 160 re W n /Sh0 sh Q",
            ),
        ],
    );
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    assert!(!any_stream_holds(&out, &the_sample_table()));
    held_outside_and_blank_inside(&bytes, &out, [80.0, 80.0, 120.0, 120.0], &[]);
    second_page_unchanged(&bytes, &out);
}

/// A form drawn without resources of its own falls back on the page's (§7.8.3); a shading written
/// directly in the page's own dictionary and painted only inside the form is the form's edit, and
/// the page's dictionary, which is written with the page, names the replacement too (ADR 3873).
#[test]
fn a_direct_shading_a_form_without_resources_paints_from_the_page_keeps_no_covered_samples() {
    let mut objects = sampled_radial("false false");
    let shading = String::from_utf8(objects.remove(0)).expect("the fixture is ASCII");
    let bytes = two_pages_naming(
        (
            &format!("<< /XObject << /Fm1 8 0 R >> /Shading << /Sh0 {shading} >> >>"),
            "/Fm1 Do",
        ),
        ("<< >>", "0 0 1 rg 20 20 50 50 re f"),
        &[
            b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
            objects.remove(0),
            stream_object(
                "/Type /XObject /Subtype /Form /BBox [0 0 200 200]",
                b"q 20 20 160 160 re W n /Sh0 sh Q",
            ),
        ],
    );
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    assert!(!any_stream_holds(&out, &the_sample_table()));
    held_outside_and_blank_inside(&bytes, &out, [80.0, 80.0, 120.0, 120.0], &[]);
    second_page_unchanged(&bytes, &out);
}

/// The region (75, 135)–(115, 150) on a page that draws [`a_tagged_form_on_pages`]'s form at
/// (20, 120): it covers `BBBB` of the form's first sequence and nothing of `AAAA` beside it or of
/// the second sequence's `CCCC` below.
const PART_OF_A_SEQUENCE: [f32; 4] = [75.0, 135.0, 115.0, 150.0];

/// A tagged form drawn once on each page, `redacted[i]` saying whether page `i` carries a
/// redaction over [`PART_OF_A_SEQUENCE`]. The form (object 3, `/StructParents 0`) holds two
/// sequences: `/MCID 0` shows `AAAA` and `BBBB` on one line, `/MCID 1` shows `CCCC` below. Object
/// 5 is the structure tree root, its `/K` `root_k`; object 6 the parent tree, `/Nums [0 entry]`;
/// objects from 7 are `elements`, in which `PG1` stands for the first page's reference.
fn a_tagged_form_on_pages(
    elements: &[&str],
    (root_k, entry): (&str, &str),
    redacted: &[bool],
) -> Vec<u8> {
    let first_page = 7 + elements.len();
    let mut numbers = Vec::new();
    let mut next = first_page;
    for redacts in redacted {
        numbers.push(next);
        next += if *redacts { 3 } else { 2 };
    }
    let kids = numbers.iter().fold(String::new(), |mut kids, n| {
        let _ = write!(kids, "{n} 0 R ");
        kids
    });
    let mut objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 5 0 R /MarkInfo << /Marked true >> >>"
            .to_vec(),
        format!(
            "<< /Type /Pages /Kids [{kids}] /Count {} >>",
            redacted.len()
        )
        .into_bytes(),
        stream_object(
            "/Type /XObject /Subtype /Form /BBox [0 0 150 30] /StructParents 0 /Resources << \
             /Font << /F1 4 0 R >> >>",
            b"/Span <</MCID 0>> BDC BT /F1 12 Tf 0 18 Td (AAAA) Tj 60 0 Td (BBBB) Tj ET EMC \
              /Span <</MCID 1>> BDC BT /F1 12 Tf 0 2 Td (CCCC) Tj ET EMC",
        ),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
        format!("<< /Type /StructTreeRoot /K {root_k} /ParentTree 6 0 R /ParentTreeNextKey 1 >>")
            .into_bytes(),
        format!("<< /Nums [0 {entry}] >>").into_bytes(),
    ];
    let first = format!("{first_page} 0 R");
    objects.extend(
        elements
            .iter()
            .map(|element| element.replace("PG1", &first).into_bytes()),
    );
    for (number, redacts) in numbers.iter().zip(redacted) {
        let annots = if *redacts {
            format!("/Annots [{} 0 R]", number + 2)
        } else {
            String::new()
        };
        objects.push(
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << /XObject << \
                 /Fm0 3 0 R >> >> /Contents {} 0 R {annots} >>",
                number + 1
            )
            .into_bytes(),
        );
        objects.push(stream_object("", b"q 1 0 0 1 20 120 cm /Fm0 Do Q"));
        if *redacts {
            let [x0, y0, x1, y1] = PART_OF_A_SEQUENCE;
            objects.push(
                format!("<< /Type /Annot /Subtype /Redact /Rect [{x0} {y0} {x1} {y1}] >>")
                    .into_bytes(),
            );
        }
    }
    assemble_bytes(&objects)
}

/// The element the first sequence's element is split from, as the fixtures write it: `/Alt`,
/// `/ActualText`, `/E` and `/T` describing `AAAA BBBB`.
const DESCRIBED: &str = "/S /Span /Pg PG1 /Alt (alt AAAA BBBB) /ActualText (AAAA BBBB) /E (expansion \
                         BBBB) /T (title BBBB) /ID (span-one)";

/// What a split leaves, read from the output: the structure tree root, the parent tree, and each
/// stream holding `CCCC` (the form and every copy of it) with its `/StructParents`.
struct SplitOutput {
    document: Document,
    root: pdf_syntax::object::Dictionary,
    tree: pdf_syntax::object::Dictionary,
    form: (pdf_syntax::ObjectId, i64),
    copies: Vec<(pdf_syntax::ObjectId, i64)>,
}

/// Redacts `bytes`, refusing nothing, and reads [`SplitOutput`] from what it wrote.
fn split_output(bytes: &[u8]) -> SplitOutput {
    let (report, out) = redact(bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    held_outside_and_blank_inside(bytes, &out, PART_OF_A_SEQUENCE, &[]);
    let document = Document::open_with_limits(out, Limits::DEFAULT).expect("it opens");
    let first = pdf_model::Pages::new(&document).get(0).expect("page one");
    let shown = pdf_model::interpret(&document, &first).text;
    assert!(
        shown.contains("AAAA") && !shown.contains("BBBB"),
        "the redacted page shows what the region left: {shown}"
    );
    let catalog = document.catalog().expect("a catalog");
    let root = document.get_key(&catalog, "StructTreeRoot");
    let root = root.as_dict().expect("a root").clone();
    let tree = document.get_key(&root, "ParentTree");
    let tree = tree.as_dict().expect("a parent tree").clone();
    let streams = streams_holding(&document, "CCCC");
    let keyed = |(id, _, key): &(pdf_syntax::ObjectId, String, Option<i64>)| {
        (
            *id,
            key.expect("every stream holding the form's sequences is keyed"),
        )
    };
    let form = streams
        .iter()
        .find(|(_, text, _)| text.contains("BBBB"))
        .map(keyed)
        .expect("the producer's form is kept for the page that draws it");
    let copies = streams
        .iter()
        .filter(|(_, text, _)| !text.contains("BBBB"))
        .map(keyed)
        .collect();
    SplitOutput {
        document,
        root,
        tree,
        form,
        copies,
    }
}

impl SplitOutput {
    /// The element `reference` names, as a dictionary.
    fn element(&self, reference: &Object) -> pdf_syntax::object::Dictionary {
        self.document
            .resolve(reference)
            .as_dict()
            .expect("an element")
            .clone()
    }

    /// The kids of `dict`'s `/K`, as written there: a single kid named by reference stays one.
    fn kids(dict: &pdf_syntax::object::Dictionary) -> Vec<Object> {
        match dict.get("K") {
            Some(Object::Array(items)) => items.to_vec(),
            Some(other) => vec![other.clone()],
            None => Vec::new(),
        }
    }

    /// Asserts that `element` is the producer's element of the first sequence: every description
    /// as written, and its one content item the producer's form's `/MCID 0`.
    fn is_the_producers(&self, element: &pdf_syntax::object::Dictionary) {
        let text = |key: &str| {
            self.document
                .get_key(element, key)
                .as_string()
                .map(<[u8]>::to_vec)
        };
        assert_eq!(text("Alt").as_deref(), Some(&b"alt AAAA BBBB"[..]));
        assert_eq!(text("ActualText").as_deref(), Some(&b"AAAA BBBB"[..]));
        assert_eq!(text("E").as_deref(), Some(&b"expansion BBBB"[..]));
        assert_eq!(text("T").as_deref(), Some(&b"title BBBB"[..]));
        assert_eq!(text("ID").as_deref(), Some(&b"span-one"[..]));
        let references: Vec<_> = Self::kids(element)
            .iter()
            .map(|kid| self.document.resolve(kid))
            .filter(|kid| kid.as_dict().is_some_and(|kid| kid.get("MCID").is_some()))
            .collect();
        assert_eq!(references.len(), 1, "{references:?}");
        let reference = references[0].as_dict().expect("a reference");
        assert_eq!(
            reference.get("Stm").and_then(Object::as_reference),
            Some(self.form.0),
            "it names the producer's form"
        );
        assert_eq!(
            self.document.get_key(reference, "MCID").as_integer(),
            Some(0)
        );
    }

    /// Asserts that `sibling` is the split's new element: no description, no `/ID` or `/T`, and
    /// one marked-content reference per copy, the copy's `/MCID 0`.
    fn is_the_copies(&self, sibling: &pdf_syntax::object::Dictionary) {
        for key in ["Alt", "ActualText", "E", "T", "ID"] {
            assert!(sibling.get(key).is_none(), "{key}: {sibling:?}");
        }
        assert_eq!(
            self.document
                .get_key(sibling, "S")
                .as_name()
                .map(|name| name.as_bytes().to_vec()),
            Some(b"Span".to_vec())
        );
        let mut named: Vec<_> = Self::kids(sibling)
            .iter()
            .filter_map(|kid| {
                let Object::Dictionary(kid) = kid else {
                    return None;
                };
                assert_eq!(self.document.get_key(kid, "MCID").as_integer(), Some(0));
                kid.get("Stm").and_then(Object::as_reference)
            })
            .collect();
        named.sort_by_key(|id| id.number);
        let mut copies: Vec<_> = self.copies.iter().map(|(id, _)| *id).collect();
        copies.sort_by_key(|id| id.number);
        assert_eq!(
            named, copies,
            "the sibling names every copy and nothing else"
        );
    }

    /// The parent-tree entry under `key`, each element as its reference.
    fn entry(&self, key: i64) -> Vec<Option<pdf_syntax::ObjectId>> {
        entry_in(&self.document, &self.tree, key)
            .iter()
            .map(Object::as_reference)
            .collect()
    }
}

/// A tagged form two pages draw, a redaction on one taking part of a described sequence: the
/// producer's element keeps its `/Alt`, `/ActualText`, `/E` and `/T` and names only the form the
/// other page draws; a new sibling after it, without them, names the page's copy; and the copy's
/// own parent-tree entry names the sibling (ISO 32000-2 §14.7.2, §14.7.5.4, §14.9.3, §14.9.4,
/// §12.5.6.23; `doc/questions/A1111`).
#[test]
fn an_element_a_copy_partly_lost_is_split_from_the_producers() {
    let bytes = a_tagged_form_on_pages(
        &[
            &format!(
                "<< /Type /StructElem {DESCRIBED} /P 5 0 R /K << /Type /MCR /Stm 3 0 R /MCID 0 >> >>"
            ),
            "<< /Type /StructElem /S /Span /P 5 0 R /Pg PG1 /K << /Type /MCR /Stm 3 0 R /MCID 1 >> >>",
        ],
        ("[7 0 R 8 0 R]", "[7 0 R 8 0 R]"),
        &[true, false],
    );
    let out = split_output(&bytes);
    let top = SplitOutput::kids(&out.root);
    assert_eq!(
        top.len(),
        3,
        "the producer's two elements and the sibling: {top:?}"
    );
    out.is_the_producers(&out.element(&top[0]));
    let sibling = out.element(&top[1]);
    out.is_the_copies(&sibling);
    assert_eq!(
        sibling.get("P").and_then(Object::as_reference),
        out.document
            .catalog()
            .ok()
            .and_then(|catalog| catalog.get("StructTreeRoot").and_then(Object::as_reference))
    );
    assert_eq!(out.copies.len(), 1);
    let (form, copy) = (out.form.1, out.copies[0].1);
    assert_eq!(form, 0, "the form keeps the producer's key");
    assert_eq!(
        out.entry(form),
        vec![top[0].as_reference(), top[2].as_reference()],
        "as written"
    );
    assert_eq!(
        out.entry(copy),
        vec![top[1].as_reference(), top[2].as_reference()]
    );
    second_page_unchanged(&bytes, &redact(&bytes).1);
}

/// The same with the elements below a paragraph that states an `/Alt` of its own: the sibling is
/// written after the producer's element in the paragraph's `/K`, and the paragraph, whose content
/// now holds the sibling's, is written without its description (§14.9.3, ADR 3725) — the
/// producer's element below it keeps its own.
#[test]
fn a_nested_element_a_copy_partly_lost_is_split_in_its_parent() {
    let bytes = a_tagged_form_on_pages(
        &[
            "<< /Type /StructElem /S /P /P 5 0 R /Pg PG1 /Alt (paragraph BBBB) /K [8 0 R 9 0 R] >>",
            &format!(
                "<< /Type /StructElem {DESCRIBED} /P 7 0 R /K << /Type /MCR /Stm 3 0 R /MCID 0 >> >>"
            ),
            "<< /Type /StructElem /S /Span /P 7 0 R /Pg PG1 /K << /Type /MCR /Stm 3 0 R /MCID 1 >> >>",
        ],
        ("7 0 R", "[8 0 R 9 0 R]"),
        &[true, false],
    );
    let out = split_output(&bytes);
    let top = SplitOutput::kids(&out.root);
    assert_eq!(top.len(), 1);
    let paragraph = out.element(&top[0]);
    assert!(paragraph.get("Alt").is_none(), "{paragraph:?}");
    let kids = SplitOutput::kids(&paragraph);
    assert_eq!(kids.len(), 3, "{kids:?}");
    out.is_the_producers(&out.element(&kids[0]));
    let sibling = out.element(&kids[1]);
    out.is_the_copies(&sibling);
    assert_eq!(
        sibling.get("P").and_then(Object::as_reference),
        top[0].as_reference()
    );
    let copy = out.copies[0].1;
    assert_eq!(
        out.entry(out.form.1),
        vec![kids[0].as_reference(), kids[2].as_reference()]
    );
    assert_eq!(
        out.entry(copy),
        vec![kids[1].as_reference(), kids[2].as_reference()]
    );
}

/// The same with the described element written directly in the paragraph's `/K` (§14.7.2 Table
/// 355): it stays there as written, and the sibling, an object of its own, follows it.
#[test]
fn a_direct_element_a_copy_partly_lost_is_split_in_its_holder() {
    let bytes = a_tagged_form_on_pages(
        &[
            &format!(
                "<< /Type /StructElem /S /P /P 5 0 R /Pg PG1 /K [<< /Type /StructElem {DESCRIBED} \
                 /K << /Type /MCR /Stm 3 0 R /MCID 0 >> >> 8 0 R] >>"
            ),
            "<< /Type /StructElem /S /Span /P 7 0 R /Pg PG1 /K << /Type /MCR /Stm 3 0 R /MCID 1 >> >>",
        ],
        ("7 0 R", "[null 8 0 R]"),
        &[true, false],
    );
    let out = split_output(&bytes);
    let top = SplitOutput::kids(&out.root);
    let paragraph = out.element(&top[0]);
    let kids = SplitOutput::kids(&paragraph);
    assert_eq!(kids.len(), 3, "{kids:?}");
    assert!(
        matches!(kids[0], Object::Dictionary(_)),
        "the producer's stays direct"
    );
    out.is_the_producers(&out.element(&kids[0]));
    let sibling = out.element(&kids[1]);
    out.is_the_copies(&sibling);
    assert_eq!(
        out.entry(out.copies[0].1),
        vec![kids[1].as_reference(), kids[2].as_reference()]
    );
}

/// The same with the described element's `/K` holding a child element beside its own sequence:
/// the producer's element keeps both, the child included. The child's sequence in the copy, found
/// under the producer's element, would reach its `/ActualText`, so the sibling holds a new child
/// of its own after the copy's sequence, in the producer's order, naming the child's sequence in
/// the copy; the region reached nothing of it, so it keeps the child's own description.
#[test]
fn an_element_with_children_a_copy_partly_lost_is_split_without_them() {
    let bytes = a_tagged_form_on_pages(
        &[
            &format!(
                "<< /Type /StructElem {DESCRIBED} /P 5 0 R /K [<< /Type /MCR /Stm 3 0 R /MCID 0 >> \
                 8 0 R] >>"
            ),
            "<< /Type /StructElem /S /Span /P 7 0 R /Pg PG1 /Alt (child CCCC) /ID (child) /K << \
             /Type /MCR /Stm 3 0 R /MCID 1 >> >>",
        ],
        ("[7 0 R]", "[7 0 R 8 0 R]"),
        &[true, false],
    );
    let out = split_output(&bytes);
    let top = SplitOutput::kids(&out.root);
    assert_eq!(top.len(), 2, "{top:?}");
    let producers = out.element(&top[0]);
    out.is_the_producers(&producers);
    let child = SplitOutput::kids(&producers)[1].as_reference();
    assert!(child.is_some(), "the child is kept");
    let sibling = out.element(&top[1]);
    out.is_the_copies(&sibling);
    let kids = SplitOutput::kids(&sibling);
    assert_eq!(kids.len(), 2, "{kids:?}");
    assert!(
        matches!(kids[0], Object::Dictionary(_)),
        "the copy's sequence first: {kids:?}"
    );
    let mirrored = out.element(&kids[1]);
    assert_ne!(
        kids[1].as_reference(),
        child,
        "a child of the sibling's own"
    );
    assert_eq!(
        mirrored.get("P").and_then(Object::as_reference),
        top[1].as_reference()
    );
    assert!(mirrored.get("ID").is_none(), "{mirrored:?}");
    assert_eq!(
        out.document.get_key(&mirrored, "Alt").as_string(),
        Some(&b"child CCCC"[..]),
        "the region reached nothing of it"
    );
    let reference = out.document.get_key(&mirrored, "K");
    let reference = reference
        .as_array()
        .and_then(|items| items.first())
        .cloned();
    let reference = reference
        .and_then(|item| item.as_dict().cloned())
        .expect("one reference");
    assert_eq!(
        reference.get("Stm").and_then(Object::as_reference),
        Some(out.copies[0].0)
    );
    assert_eq!(
        out.document.get_key(&reference, "MCID").as_integer(),
        Some(1)
    );
    assert_eq!(out.entry(out.form.1), vec![top[0].as_reference(), child]);
    assert_eq!(
        out.entry(out.copies[0].1),
        vec![top[1].as_reference(), kids[1].as_reference()]
    );
    let shown = pdf_model::interpret(
        &out.document,
        &pdf_model::Pages::new(&out.document)
            .get(0)
            .expect("page one"),
    )
    .text;
    assert!(!shown.contains("BBBB"), "{shown}");
}

/// A form three pages draw, two of them redacted: one sibling names both pages' copies, each
/// copy's entry names it, and the third page draws the producer's form under the producer's
/// element as before.
#[test]
fn an_element_two_copies_partly_lost_is_split_once() {
    let bytes = a_tagged_form_on_pages(
        &[
            &format!(
                "<< /Type /StructElem {DESCRIBED} /P 5 0 R /K << /Type /MCR /Stm 3 0 R /MCID 0 >> >>"
            ),
            "<< /Type /StructElem /S /Span /P 5 0 R /Pg PG1 /K << /Type /MCR /Stm 3 0 R /MCID 1 >> >>",
        ],
        ("[7 0 R 8 0 R]", "[7 0 R 8 0 R]"),
        &[true, true, false],
    );
    let out = split_output(&bytes);
    let top = SplitOutput::kids(&out.root);
    assert_eq!(top.len(), 3, "{top:?}");
    out.is_the_producers(&out.element(&top[0]));
    out.is_the_copies(&out.element(&top[1]));
    assert_eq!(out.copies.len(), 2);
    assert_eq!(
        out.entry(out.form.1),
        vec![top[0].as_reference(), top[2].as_reference()]
    );
    for (_, key) in &out.copies {
        assert_eq!(
            out.entry(*key),
            vec![top[1].as_reference(), top[2].as_reference()]
        );
    }
    let after = redact(&bytes).1;
    let third = |bytes: &[u8]| support::oracle(bytes, 2).data;
    assert!(
        third(&bytes) == third(&after),
        "the third page draws what it drew"
    );
}

/// An element restated for content the removal reached loses `/Phoneme` with `/ActualText`:
/// Table 355 makes it "an exact replacement for content enclosed by the structure element and its
/// children", the removed words spelt as they sound (§14.9.6, ADR 3926). The form is drawn by
/// one page only, so it is edited in its own place and nothing is split.
#[test]
fn an_element_whose_content_was_reached_loses_its_phoneme() {
    let bytes = a_tagged_form_on_pages(
        &[
            &format!(
                "<< /Type /StructElem {DESCRIBED} /Phoneme (eI eI eI eI bi: bi: bi: bi:) \
                 /PhoneticAlphabet /ipa /P 5 0 R /K << /Type /MCR /Stm 3 0 R /MCID 0 >> >>"
            ),
            "<< /Type /StructElem /S /Span /P 5 0 R /Pg PG1 /K << /Type /MCR /Stm 3 0 R /MCID 1 >> >>",
        ],
        ("[7 0 R 8 0 R]", "[7 0 R 8 0 R]"),
        &[true],
    );
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    let document = Document::open_with_limits(out, Limits::DEFAULT).expect("it opens");
    let catalog = document.catalog().expect("a catalog");
    let root = document.get_key(&catalog, "StructTreeRoot");
    let top = document.get_key(root.as_dict().expect("a root"), "K");
    let top = top.as_array().expect("the root's /K");
    assert_eq!(top.len(), 2, "nothing is split: {top:?}");
    let element = document.resolve(&top[0]);
    let element = element.as_dict().expect("an element");
    for key in ["Phoneme", "ActualText", "Alt", "E", "T"] {
        assert!(element.get(key).is_none(), "{key}: {element:?}");
    }
    assert!(
        element.get("PhoneticAlphabet").is_some(),
        "the alphabet names no content and is kept"
    );
}

/// A page whose one mark is a rectangle filled with a §8.7.3 tiling pattern, and a second page
/// showing `KEEP`. The pattern's cell is the whole page, repeated every `step` points (400 puts
/// the next tile past the page, so the cell is drawn once), and draws the 8×8 distinct-sample image over \[50, 150]², with `cell_extra`
/// appended to the cell's content; the region covers the image's middle, \[80, 120]².
fn tiling_fixture(cell_extra: &str, step: u32) -> Vec<u8> {
    tiling_fixture_painting(cell_extra, step, "/Pattern cs /P1 scn 0 0 200 200 re f")
}

/// [`tiling_fixture`] with page one's content `page_content`, which may show text in `/F1`.
fn tiling_fixture_painting(cell_extra: &str, step: u32, page_content: &str) -> Vec<u8> {
    let cell = format!("q 100 0 0 100 50 50 cm /Im1 Do Q\n{cell_extra}");
    let mut pattern = format!(
        "<< /Type /Pattern /PatternType 1 /PaintType 1 /TilingType 1 /BBox [0 0 200 200] \
         /XStep {step} /YStep {step} /Resources << /XObject << /Im1 7 0 R >> /Font << /F1 9 0 R \
         >> >> /Length {} >>\nstream\n",
        cell.len()
    )
    .into_bytes();
    pattern.extend_from_slice(cell.as_bytes());
    pattern.extend_from_slice(b"\nendstream");
    let keep = "BT /F1 12 Tf 20 100 Td (KEEP) Tj ET";
    assemble_bytes(&[
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R 10 0 R] /Count 2 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << /Pattern << /P1 6 \
          0 R >> /Font << /F1 9 0 R >> >> /Contents 4 0 R /Annots [5 0 R] >>"
            .to_vec(),
        format!(
            "<< /Length {} >>\nstream\n{page_content}\nendstream",
            page_content.len() + 1
        )
        .into_bytes(),
        b"<< /Type /Annot /Subtype /Redact /Rect [80 80 120 120] >>".to_vec(),
        pattern,
        image_object("ASCIIHexDecode", hex(&distinct_samples()).as_bytes()),
        b"<< >>".to_vec(),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << /Font << /F1 9 0 R \
          >> >> /Contents 11 0 R >>"
            .to_vec(),
        format!(
            "<< /Length {} >>\nstream\n{keep}\nendstream",
            keep.len() + 1
        )
        .into_bytes(),
    ])
}

fn hex(bytes: &[u8]) -> String {
    let mut out = String::new();
    for byte in bytes {
        let _ = write!(out, "{byte:02x}");
    }
    out.push('>');
    out
}

/// The output's image `XObject`s, decoded to their samples.
fn every_image(bytes: &[u8]) -> Vec<Vec<u8>> {
    let document = Document::open_with_limits(bytes.to_vec(), Limits::DEFAULT).expect("it opens");
    let size = document
        .trailer()
        .get("Size")
        .and_then(Object::as_integer)
        .and_then(|size| u32::try_from(size).ok())
        .unwrap_or(0);
    (1..size)
        .filter_map(|number| {
            let object = document.get(pdf_syntax::ObjectId {
                number,
                generation: 0,
            });
            let stream = object.as_stream()?;
            let is_image = stream
                .dict
                .get("Subtype")
                .and_then(Object::as_name)
                .is_some_and(|name| name.as_bytes() == b"Image");
            is_image.then(|| {
                document
                    .image_stream(stream)
                    .expect("the image decodes")
                    .data
                    .to_vec()
            })
        })
        .collect()
}

/// Asserts, by place on the page, that a tiling fixture's image holds nothing under \[80, 120]² and
/// the source's values beside it.
///
/// The image is placed over \[50, 150]² as an 8×8 grid of 12.5-point samples, and the region ends
/// inside samples of it. So the picture is written on a finer grid, each source sample as several of
/// its value (ADR 10680), and a sample of that grid is destroyed where the region covers any of it
/// (ADR 10634).
fn the_cells_image_is_clear_of_the_region(image: &[u8]) {
    let source = distinct_samples();
    let side = image.len().isqrt();
    assert_eq!(
        side * side,
        image.len(),
        "the grid is as wide as it is high"
    );
    assert_eq!(side % 8, 0, "each source sample is whole samples");
    // §8.9.5.2's rows run from the top of the unit square; the region is as far from the top as from
    // the foot, so one test serves both directions. In units of 1/side of a point, the image's 100
    // points are 100 * side, and one sample of it is 100 wide.
    let covered = |at: usize| (at + 1) * 100 > 30 * side && at * 100 < 70 * side;
    // A sample taken reaches no further than two points past the region.
    assert!(100 <= 2 * side, "the samples are at most two points wide");
    for row in 0..side {
        for col in 0..side {
            let value = image[row * side + col];
            if covered(row) && covered(col) {
                assert_eq!(value, 0, "sample ({col}, {row}) of {side} is destroyed");
            } else {
                let from = row * 8 / side * 8 + col * 8 / side;
                assert_eq!(
                    value, source[from],
                    "sample ({col}, {row}) of {side} is kept"
                );
            }
        }
    }
}

/// 2324-D01: a tiling pattern's cell drawn once under the region has its image's samples there
/// destroyed, not left in the cell behind the cut path. §12.5.6.23: "If a portion of an image is
/// contained in a redaction region, that portion of the image data shall be destroyed; clipping
/// or image masks shall not be used to hide that data." What is outside the region is the source's
/// ([`the_cells_image_is_clear_of_the_region`]), and the second page shows what it showed.
#[test]
fn a_tiling_pattern_cell_drawn_once_has_its_image_cleared_under_the_region() {
    let bytes = tiling_fixture("", 400);
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    let images = every_image(&out);
    assert_eq!(images.len(), 1, "the cell's one image is written once");
    the_cells_image_is_clear_of_the_region(&images[0]);
    let document = Document::open_with_limits(out.clone(), Limits::DEFAULT).expect("it opens");
    let second = pdf_model::Pages::new(&document).get(1).expect("page two");
    assert_eq!(pdf_model::interpret(&document, &second).text.trim(), "KEEP");
}

/// A glyph filled with a tiling pattern shows the cell's marks over its own area, so a removed
/// glyph's cell is entered as a painted path's is (ADR 3963, ADR 3946): the cell drawn once has
/// its image's samples under the region destroyed, \[80, 120]² being inside the two glyphs' box
/// (Helvetica's `W` at 60 points from (70, 85) spans about \[70, 183] × \[73, 128]), and the
/// samples are the ones [`the_cells_image_is_clear_of_the_region`] names.
#[test]
fn a_glyph_filled_with_a_tiling_pattern_has_its_cell_entered() {
    let bytes = tiling_fixture_painting(
        "",
        400,
        "/Pattern cs /P1 scn BT /F1 60 Tf 70 85 Td (WW) Tj ET",
    );
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    let images = every_image(&out);
    assert_eq!(images.len(), 1, "the cell's one image is written once");
    the_cells_image_is_clear_of_the_region(&images[0]);
    assert!(!contains(&out, b"(WW)"), "the glyphs are removed");
}

/// A glyph in a tiling pattern whose cell repeats across the glyphs' box refuses the page by name,
/// as a path in it does.
#[test]
fn a_glyph_in_a_repeated_tiling_cell_whose_image_meets_the_region_refuses_the_page() {
    let bytes = tiling_fixture_painting(
        "",
        100,
        "/Pattern cs /P1 scn BT /F1 60 Tf 70 85 Td (WW) Tj ET",
    );
    let (report, _) = redact(&bytes);
    assert_eq!(refused_pages(&report), [1], "{:?}", report.refused);
    assert!(
        report.refused[0]
            .detail
            .contains("marks painted in the tiling pattern /P1")
            && report.refused[0].detail.contains("more than one tile"),
        "{}",
        report.refused[0].detail
    );
}

/// 2324-D01's other half: a cell that also shows text under the region is not one this removal
/// edits (the walk is held to the interpreter's placed codes, which a cell's are not among), so
/// the page is refused by name rather than written with the cell's marks hidden by the cut.
#[test]
fn a_tiling_pattern_cell_showing_text_under_the_region_refuses_the_page() {
    let bytes = tiling_fixture("BT /F1 12 Tf 85 100 Td (SECRETX) Tj ET", 400);
    let (report, _) = redact(&bytes);
    assert_eq!(refused_pages(&report).len(), 1, "{:?}", report.refused);
    let refused = &report.refused[0];
    assert_eq!(refused.page, Some(1));
    assert!(
        refused.detail.contains("tiling pattern /P1") && refused.detail.contains("text"),
        "{}",
        refused.detail
    );
}

/// A cell drawn in more than one tile of the painted area cannot have its image destroyed under
/// the region and kept in the tiles outside it, so the page is refused by name.
#[test]
fn a_repeated_tiling_cell_whose_image_meets_the_region_refuses_the_page() {
    let bytes = tiling_fixture("", 100);
    let (report, _) = redact(&bytes);
    assert_eq!(refused_pages(&report).len(), 1, "{:?}", report.refused);
    assert!(
        report.refused[0].detail.contains("more than one tile"),
        "{}",
        report.refused[0].detail
    );
}

/// A one-page document with an interactive form: field 6 (`field` gives its entries) has two
/// widgets, 7 inside the region \[10, 30, 130, 70] and 8 outside it at the top of the page, each
/// with `widget` added and an `/AP /N` stream showing `SECRETX`.
fn field_fixture(field: &str, widget: &str) -> Vec<u8> {
    let appearance = "BT /F1 12 Tf 2 5 Td (SECRETX) Tj ET";
    let ap = format!(
        "<< /Type /XObject /Subtype /Form /BBox [0 0 100 20] /Resources << /Font << /F1 5 0 R >> \
         >> /Length {} >>\nstream\n{appearance}\nendstream",
        appearance.len() + 1
    );
    let content = "BT /F1 12 Tf 20 100 Td (KEEP) Tj ET";
    let objects = vec![
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [6 0 R] >> >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << /Font << /F1 5 0 R \
         >> >> /Contents 4 0 R /Annots [7 0 R 8 0 R 9 0 R] >>"
            .to_owned(),
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len() + 1
        ),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
        format!("<< /T (f) {field} /Kids [7 0 R 8 0 R] >>"),
        format!(
            "<< /Type /Annot /Subtype /Widget /Parent 6 0 R /Rect [20 40 120 60] /P 3 0 R \
             {widget} /AP << /N 10 0 R >> >>"
        ),
        format!(
            "<< /Type /Annot /Subtype /Widget /Parent 6 0 R /Rect [20 160 120 180] /P 3 0 R \
             {widget} /AP << /N 11 0 R >> >>"
        ),
        "<< /Type /Annot /Subtype /Redact /Rect [10 30 130 70] >>".to_owned(),
        ap.clone(),
        ap,
    ];
    assemble(&objects)
}

/// The output's object `number`, as a dictionary.
fn object_dict(bytes: &[u8], number: u32) -> pdf_syntax::object::Dictionary {
    let document = Document::open_with_limits(bytes.to_vec(), Limits::DEFAULT).expect("it opens");
    let fields = document.get_key(
        document
            .get_key(
                document
                    .get(
                        document
                            .trailer()
                            .get("Root")
                            .and_then(Object::as_reference)
                            .expect("a root"),
                    )
                    .as_dict()
                    .expect("a catalog"),
                "AcroForm",
            )
            .as_dict()
            .expect("an AcroForm"),
        "Fields",
    );
    let field = fields
        .as_array()
        .and_then(|items| items.first())
        .map(|item| document.resolve(item))
        .expect("the field");
    let field = field.as_dict().expect("a field dictionary").clone();
    if number == 6 {
        return field;
    }
    let kids = document.get_key(&field, "Kids");
    kids.as_array()
        .into_iter()
        .flatten()
        .map(|kid| document.resolve(kid))
        .filter_map(|kid| kid.as_dict().cloned())
        .find(|kid| {
            let top = document
                .get_key(kid, "Rect")
                .as_array()
                .and_then(|rect| rect.get(1).and_then(Object::as_number));
            top.is_some_and(|y| (number == 8) == (y > 100.0))
        })
        .expect("the widget")
}

/// 2324-D03: a list box whose widget the region took loses its `/I` with its `/V` — Table 230's
/// `/I` holds "the zero-based indices in the Opt array of the currently selected option items",
/// so with `/Opt` kept it states the removed value exactly.
#[test]
fn a_choice_field_loses_its_selected_indices_with_its_value() {
    let bytes = field_fixture("/FT /Ch /Opt [(SECRETX) (other)] /V (SECRETX) /I [0]", "");
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    let field = object_dict(&out, 6);
    assert!(field.get("V").is_none(), "the value is not written");
    assert!(
        field.get("I").is_none(),
        "the selected indices are not written"
    );
    assert!(
        page_text(&out).starts_with("KEEP"),
        "the page's own text draws as before"
    );
}

/// 2324-D03: a check box's other widget, outside the region, showed the removed value by its
/// `/AS`; §12.7.5.2.3 ties a check box's appearance state to its value, and the value is gone, so
/// the kept widget is written in the off state.
#[test]
fn a_check_box_s_other_widget_is_written_off() {
    let bytes = field_fixture("/FT /Btn /V /Yes", "/AS /Yes");
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    assert!(
        object_dict(&out, 6).get("V").is_none(),
        "the value is not written"
    );
    let kept = object_dict(&out, 8);
    assert_eq!(
        kept.get("AS")
            .and_then(Object::as_name)
            .map(|name| name.as_bytes().to_vec()),
        Some(b"Off".to_vec()),
        "the kept widget no longer shows the removed state"
    );
}

/// 2324-D04: a text field's other widget, outside the region, still draws the removed value in
/// its appearance stream, which Table 166 makes the widget keep; the output names it.
#[test]
fn a_text_field_s_other_widget_drawing_the_value_is_named() {
    let bytes = field_fixture("/FT /Tx /V (SECRETX)", "");
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    assert!(
        object_dict(&out, 6).get("V").is_none(),
        "the value is not written"
    );
    assert!(
        report
            .warnings
            .iter()
            .any(|warning| warning.detail.contains("widget 8 of field 6")),
        "{:#?}",
        report.warnings
    );
}

/// 2324-D05: a cleared image is written without its `/Metadata` packet and its `/OPI` link, each
/// of which describes the samples before the removal — an XMP packet may carry a thumbnail of the
/// whole picture (here `xmpGImg:image`, and words naming it) and a proxy's `/OPI` names the
/// original it stands for — and the report names both as a departure.
#[test]
fn a_cleared_image_loses_its_metadata_and_its_opi_link() {
    let samples = distinct_samples();
    let mut base = image_object("ASCIIHexDecode", hex(&samples).as_bytes());
    let at = base
        .windows(4)
        .position(|window| window == b">>\ns")
        .expect("the dictionary ends before the stream");
    base.splice(
        at..at,
        b"/Metadata 7 0 R /OPI << /2.0 << /Type /OPI /Version 2.0 /F (SECRETX.tif) /Size [8 8] \
          /CropRect [0 0 8 8] >> >> "
            .iter()
            .copied(),
    );
    let packet = "<x:xmpmeta xmlns:x='adobe:ns:meta/'><rdf:RDF xmlns:rdf='http://www.w3.org/1999/\
                  02/22-rdf-syntax-ns#'><rdf:Description xmlns:xmpGImg='http://ns.adobe.com/xap/\
                  1.0/g/img/' xmlns:dc='http://purl.org/dc/elements/1.1/' xmpGImg:image='U0VDUkVU\
                  WA==' dc:description='SECRETX'/></rdf:RDF></x:xmpmeta>";
    let objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << /XObject << /Im1 6 \
          0 R >> >> /Contents 4 0 R /Annots [5 0 R] >>"
            .to_vec(),
        b"<< /Length 33 >>\nstream\nq 100 0 0 100 50 50 cm /Im1 Do Q\nendstream".to_vec(),
        b"<< /Type /Annot /Subtype /Redact /Rect [50 50 100 150] >>".to_vec(),
        base,
        format!(
            "<< /Type /Metadata /Subtype /XML /Length {} >>\nstream\n{packet}\nendstream",
            packet.len() + 1
        )
        .into_bytes(),
    ];
    let bytes = assemble_bytes(&objects);
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    assert!(
        !contains(&out, b"SECRETX"),
        "neither the packet nor the link is written"
    );
    assert!(!contains(&out, b"/OPI"), "the image states no /OPI");
    assert!(
        report.departures.iter().any(|departure| departure
            .detail
            .contains("image XObject 6's /Metadata and /OPI not written")),
        "{:#?}",
        report.departures
    );
}

/// 2387-Y01: a page written as a direct dictionary in `/Kids` has no object number for the
/// redaction to replace. Its `/Redact` is either applied or the page is refused by name; it is
/// never passed over, which would write the covered text under the name of a redacted copy
/// (§12.5.6.23, A834, A1188, ADR 4035).
#[test]
fn a_page_written_directly_in_kids_is_refused_by_name_rather_than_passed_over() {
    let content = "BT /F1 12 Tf 20 50 Td (SECRETX) Tj ET";
    let objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] \
         /Resources << /Font << /F1 5 0 R >> >> /Contents 3 0 R /Annots [4 0 R] >>] /Count 1 >>"
            .to_owned(),
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len() + 1
        ),
        "<< /Type /Annot /Subtype /Redact /Rect [10 40 150 66] >>".to_owned(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
    ];
    let bytes = assemble(&objects);
    let (report, _) = redact(&bytes);
    assert_eq!(refused_pages(&report), vec![1], "{:#?}", report.refused);
    assert!(
        report
            .refused
            .iter()
            .any(|declined| declined.page == Some(1) && declined.detail.contains("direct object")),
        "the refusal says why: {:#?}",
        report.refused
    );
}

/// A file of these object bodies, numbered from one, whose trailer states
/// `/ID [<AAAAAAAA> <BBBBBBBB>]`.
fn identified(objects: &[String]) -> Vec<u8> {
    let bytes = assemble(objects);
    let text = String::from_utf8(bytes).expect("the fixture is ASCII");
    text.replace(
        "/Root 1 0 R >>",
        "/Root 1 0 R /ID [<AAAAAAAA> <BBBBBBBB>] >>",
    )
    .into_bytes()
}

/// Two pages: the first carries a signed signature field merged with its widget, the second the
/// text a `/Redact` covers; the catalog states `/SigFlags 3` and a §12.8.2.2 certification through
/// `/Perms`.
///
/// Objects: 1 catalog, 2 pages, 3 and 4 the pages, 5 the empty content, 6 the field, 7 the
/// signature, 8 the covered content, 9 the font, 10 the `/Redact`.
fn signed_with_a_region() -> Vec<u8> {
    let content = "BT /F1 12 Tf 20 50 Td (SECRETX) Tj ET";
    identified(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [6 0 R] /SigFlags 3 >> \
         /Perms << /DocMDP 7 0 R >> >>"
            .to_owned(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << >> \
         /Contents 5 0 R /Annots [6 0 R] >>"
            .to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << /Font << /F1 9 0 R \
         >> >> /Contents 8 0 R /Annots [10 0 R] >>"
            .to_owned(),
        "<< /Length 0 >>\nstream\n\nendstream".to_owned(),
        "<< /FT /Sig /T (Approval) /V 7 0 R /Type /Annot /Subtype /Widget \
         /Rect [0 0 0 0] /F 132 /P 3 0 R >>"
            .to_owned(),
        "<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached \
         /ByteRange [0 10 20 10] /Contents <00112233> /Reference [<< /Type /SigRef \
         /TransformMethod /DocMDP /TransformParams << /Type /TransformParams /P 2 /V /1.2 >> >>] \
         >>"
        .to_owned(),
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len() + 1
        ),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
        "<< /Type /Annot /Subtype /Redact /Rect [10 40 150 66] >>".to_owned(),
    ])
}

/// 2387-Y19: a redaction writes a whole file, so it removes every signature it cannot keep as
/// `split`, `merge`, `pages` and `optimize` do (§12.8.1, ADR 3969): the field crosses without its
/// `/V`, the catalog without `/Perms`, Table 225's bit 2 is cleared, and the field is named.
#[test]
fn a_redacted_file_states_no_signature_and_says_so() {
    let (report, out) = redact(&signed_with_a_region());
    let document = Document::open_with_limits(out, Limits::DEFAULT).expect("it opens");
    let catalog = document.catalog().expect("a catalog");
    let form = document.get_key(&catalog, "AcroForm");
    let form = form.as_dict().expect("the form crosses");
    let fields = document.get_key(form, "Fields");
    let field = document.resolve(&fields.as_array().expect("its fields")[0]);
    let field = field.as_dict().expect("a field");
    assert!(
        field.get("V").is_none(),
        "§12.8.1: no output states a signature computed over another file's bytes"
    );
    assert_eq!(
        document.get_key(form, "SigFlags").as_integer(),
        Some(1),
        "Table 225: bit 1 stays (the field crosses) and bit 2 goes (no signature does)"
    );
    assert!(
        catalog.get("Perms").is_none(),
        "§12.8.2.2's certification does not cross"
    );
    assert!(
        report.warnings.iter().any(
            |warning| warning.detail.contains("§12.8.1") && warning.detail.contains("Approval")
        ),
        "the removal is named: {:#?}",
        report.warnings
    );
    assert!(
        report
            .warnings
            .iter()
            .any(|warning| warning.detail.contains("/Perms")),
        "the certification's removal is named: {:#?}",
        report.warnings
    );
}

/// 2387-Y20: a redaction rewrites one document, so it keeps that document's permanent identifier
/// and states a new changing one (§14.4, ADR 3971).
#[test]
fn a_redacted_file_keeps_its_permanent_identifier() {
    let (_, out) = redact(&signed_with_a_region());
    let document = Document::open_with_limits(out, Limits::DEFAULT).expect("it opens");
    let id = document.trailer().get("ID").cloned().expect("an /ID");
    let id = id.as_array().expect("an array of two strings");
    assert_eq!(
        id[0].as_string(),
        Some(&[0xAA_u8, 0xAA, 0xAA, 0xAA][..]),
        "§14.4: the permanent identifier is the source's"
    );
    assert_ne!(
        id[1].as_string(),
        Some(&[0xBB_u8, 0xBB, 0xBB, 0xBB][..]),
        "§14.4: the changing identifier is new"
    );
}

/// 2391-Y04: [`a_tagged_form_shared_by_two_pages`] with both elements under one parent whose
/// `/ActualText` states the words of both. The page's copy of the form loses the first element's
/// sequence whole, so the producer's elements are kept for the other page, and the parent, which
/// the copy's kept sequence still reaches through its element's `/P`, still described the removed
/// words. An ancestor's description goes wherever the removal reached a descendant (§14.9.4,
/// ADR 3925).
#[test]
fn an_ancestor_of_an_element_a_copy_lost_whole_loses_its_description() {
    let bytes = String::from_utf8(a_tagged_form_shared_by_two_pages())
        .expect("the fixture is ASCII")
        .replace(
            "/K [10 0 R 11 0 R] /ParentTree 12 0 R /ParentTreeNextKey 3",
            "/K [14 0 R] /ParentTree 12 0 R /ParentTreeNextKey 3",
        )
        .replace("/S /Span /P 9 0 R", "/S /Span /P 14 0 R");
    let at = bytes.find("xref\n").expect("a table");
    let mut objects_text = bytes[..at].to_owned();
    let _ = writeln!(
        objects_text,
        "14 0 obj << /Type /StructElem /S /P /P 9 0 R /K [10 0 R 11 0 R] /ActualText (AAAA BBBB) \
         /Alt (AAAA BBBB) >> endobj"
    );
    let mut offsets = Vec::new();
    let mut from = 0;
    while let Some(found) = objects_text[from..].find(" 0 obj ") {
        let start = objects_text[..from + found]
            .rfind('\n')
            .map_or(0, |newline| newline + 1);
        offsets.push(start);
        from = from + found + 7;
    }
    let xref_at = objects_text.len();
    let size = offsets.len() + 1;
    let _ = write!(objects_text, "xref\n0 {size}\n0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(objects_text, "{offset:010} 00000 n ");
    }
    let _ = write!(
        objects_text,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    let (report, out) = redact(objects_text.as_bytes());
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    let document = Document::open_with_limits(out, Limits::DEFAULT).expect("it opens");
    let catalog = document.catalog().expect("a catalog");
    let root = document.get_key(&catalog, "StructTreeRoot");
    let root = root.as_dict().expect("a root");
    let top = document.get_key(root, "K");
    let parent = match &top {
        Object::Array(items) => document.resolve(&items[0]),
        other => document.resolve(other),
    };
    let parent = parent.as_dict().expect("the parent");
    assert!(
        parent.get("ActualText").is_none() && parent.get("Alt").is_none(),
        "§14.9.4: the parent's description named the removed words: {parent:?}"
    );
}

/// 2391-Y05: [`a_direct_shading_a_form_without_resources_paints_from_the_page_keeps_no_covered_samples`]
/// with the page's own content drawing the same entry too, a quarter the size and clear of the
/// region. The form's copy names the replacement in resources of its own, and the page's
/// dictionary keeps the producer's entry for the page's own draw, whose circles the region never
/// met: no mark outside the region changes (§7.8.3, §12.5.6.23, ADR 4038).
#[test]
fn a_direct_shading_the_page_also_draws_clear_of_the_region_keeps_the_producers_for_the_page() {
    let mut objects = sampled_radial("false false");
    let shading = String::from_utf8(objects.remove(0)).expect("the fixture is ASCII");
    let bytes = two_pages_naming(
        (
            &format!("<< /XObject << /Fm1 8 0 R >> /Shading << /Sh0 {shading} >> >>"),
            "q 0.25 0 0 0.25 0 0 cm 0 0 200 200 re W n /Sh0 sh Q /Fm1 Do",
        ),
        ("<< >>", "0 0 1 rg 20 20 50 50 re f"),
        &[
            b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
            objects.remove(0),
            stream_object(
                "/Type /XObject /Subtype /Form /BBox [0 0 200 200]",
                b"q 60 60 80 80 re W n /Sh0 sh Q",
            ),
        ],
    );
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    assert_eq!(
        output_function_samples(&out),
        the_sample_table(),
        "the page's own /Sh0 is the producer's, for the page's own draw"
    );
    held_outside_and_blank_inside(&bytes, &out, [80.0, 80.0, 120.0, 120.0], &[]);
    second_page_unchanged(&bytes, &out);
}

/// The objects of [`an_overlay_naming_the_edited_form_draws_the_page_s_copy`]: a page drawing
/// `/Fm0`, whose `SECRETX` a `/Redact` covers, with a `/RO` form drawing `/Fm0` again; and, where
/// `shared`, a second page drawing `/Fm0` too, so the producer's form is kept for it.
fn overlay_over_an_edited_form(shared: bool) -> Vec<u8> {
    let kids = if shared { "[3 0 R 9 0 R]" } else { "[3 0 R]" };
    let mut objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        format!(
            "<< /Type /Pages /Kids {kids} /Count {} >>",
            1 + usize::from(shared)
        )
        .into_bytes(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << /XObject << /Fm0 \
          6 0 R >> >> /Contents 4 0 R /Annots [5 0 R] >>"
            .to_vec(),
        stream_object("", b"/Fm0 Do"),
        b"<< /Type /Annot /Subtype /Redact /Rect [10 40 150 66] /RO 8 0 R >>".to_vec(),
        stream_object(
            "/Type /XObject /Subtype /Form /BBox [0 0 200 200] /Resources << /Font << /F1 7 0 R \
             >> >>",
            b"BT /F1 12 Tf 20 50 Td (SECRETX) Tj ET",
        ),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
        stream_object(
            "/Type /XObject /Subtype /Form /BBox [0 0 140 26] /Resources << /XObject << /Fm0 6 0 \
             R >> >>",
            b"q 1 0 0 1 -10 -40 cm /Fm0 Do Q",
        ),
    ];
    if shared {
        objects.push(
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << /XObject << \
              /Fm0 6 0 R >> >> /Contents 4 0 R >>"
                .to_vec(),
        );
    }
    assemble_bytes(&objects)
}

/// 2387-Y13: a `/RO` form whose resources name the form the removal edited is drawn through the
/// page's copy of that form, so it places no covered word over the region. Where nothing else
/// draws the producer's form, the copy takes its place, and the report does not say the original
/// was kept: the `/Redact` annotation, which the output does not carry, draws nothing an original
/// is kept for (§12.5.6.23, Table 195, ADR 3861, ADR 4038).
#[test]
fn an_overlay_naming_the_edited_form_draws_the_page_s_copy() {
    let (report, out) = redact(&overlay_over_an_edited_form(false));
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    assert!(report.departures.is_empty(), "{:#?}", report.departures);
    assert!(
        !report
            .warnings
            .iter()
            .any(|warning| warning.detail.contains("still in this file")),
        "no original is kept, so none is reported kept: {:#?}",
        report.warnings
    );
    assert!(contains(&out, b"/OverlayRO1 Do"), "the overlay is drawn");
    // With a second page drawing the form, the producer's form is kept for it, and the overlay
    // still draws the copy.
    let (report, mut outputs) = redact_asking(
        &overlay_over_an_edited_form(true),
        None,
        OnRefusal::WriteNothing,
    );
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    let document =
        Document::open_with_limits(outputs.remove(0).1, Limits::DEFAULT).expect("it opens");
    let first = pdf_model::Pages::new(&document).get(0).expect("page one");
    let text = pdf_model::interpret(&document, &first).text;
    assert!(
        !text.contains("SECRETX"),
        "the redacted page places no covered word: {text:?}"
    );
}

/// 2387-Y14: a font only the region used, held in a `/Resources` object both pages name, cannot be
/// written without its `/Encoding` from this page alone — the other page may draw it — so it is
/// named in a warning rather than passed as clean (§12.5.6.23, ADR 4037).
#[test]
fn a_font_only_the_region_used_in_shared_resources_is_named() {
    let bytes = two_pages_naming(
        ("6 0 R", "BT /F1 12 Tf 85 95 Td (X) Tj ET"),
        ("6 0 R", "0 0 1 rg 20 20 50 50 re f"),
        &[
            b"<< /Font << /F1 7 0 R >> >>".to_vec(),
            b"<< /Type /Font /Subtype /Type1 /BaseFont /ABCDEF+Helvetica /Encoding << \
              /Differences [88 /X] >> >>"
                .to_vec(),
        ],
    );
    // The font crosses with its `/Differences`, which is what the warning names, so the
    // whole-file scan `redact` runs would find the removed word in it by design.
    let (report, _) = redact_asking(&bytes, None, OnRefusal::WriteNothing);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    assert!(
        report.warnings.iter().any(|warning| warning.page == Some(1)
            && warning.detail.contains("object 7")
            && warning.detail.contains("drew only inside the region")),
        "{:#?}",
        report.warnings
    );
}

/// 2387-Y15: the search for copies of the removed text elsewhere reads every object the catalog
/// reaches, however long the chain to it. Seventy outline items in one `/Next` chain, the fortieth
/// titled with the covered text, put it some eighty references from the catalog; it is named
/// (§12.3.3, §12.5.6.23, ADR 4037).
#[test]
fn a_removed_word_in_a_late_outline_title_is_named() {
    let content = "BT /F1 12 Tf 20 50 Td (SECRETX) Tj ET";
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R /Outlines 7 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << /Font << /F1 6 0 R \
         >> >> /Contents 4 0 R /Annots [5 0 R] >>"
            .to_owned(),
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len() + 1
        ),
        "<< /Type /Annot /Subtype /Redact /Rect [10 40 150 66] >>".to_owned(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
        "<< /Type /Outlines /First 8 0 R /Last 77 0 R /Count 70 >>".to_owned(),
    ];
    for item in 0..70 {
        let number = 8 + item;
        let title = if item == 39 {
            "SECRETX".to_owned()
        } else {
            format!("Item {item}")
        };
        let prev = if item == 0 {
            String::new()
        } else {
            format!(" /Prev {} 0 R", number - 1)
        };
        let next = if item == 69 {
            String::new()
        } else {
            format!(" /Next {} 0 R", number + 1)
        };
        objects.push(format!("<< /Title ({title}) /Parent 7 0 R{prev}{next} >>"));
    }
    // The title crosses as the producer wrote it, which is what the warning names.
    let (report, _) = redact_asking(&assemble(&objects), None, OnRefusal::WriteNothing);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    assert!(
        report
            .warnings
            .iter()
            .any(|warning| warning.detail.contains("object 47 at")),
        "{:#?}",
        report.warnings
    );
}

/// 2387-Y16: a cell of paths is kept as the pattern itself only where a tile outside the region
/// shows the same marks. A fill the region covers whole shows no tile elsewhere, so the cell's
/// paths under the region are the region's own marks, which this removal does not rewrite in a
/// cell: the page is refused by name (§8.7.3.1, §12.5.6.23, ADR 3946).
#[test]
fn a_repeated_cell_every_tile_of_which_meets_the_region_refuses_the_page() {
    let cell = "0 g 0 0 m 20 0 l 10 20 l h f";
    let objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << /Pattern << /P1 6 0 \
         R >> >> /Contents 4 0 R /Annots [5 0 R] >>"
            .to_owned(),
        "<< /Length 37 >>\nstream\n/Pattern cs /P1 scn 81 81 38 38 re f\nendstream".to_owned(),
        "<< /Type /Annot /Subtype /Redact /Rect [80 80 120 120] >>".to_owned(),
        format!(
            "<< /Type /Pattern /PatternType 1 /PaintType 1 /TilingType 1 /BBox [0 0 20 20] \
             /XStep 20 /YStep 20 /Resources << >> /Length {} >>\nstream\n{cell}\nendstream",
            cell.len() + 1
        ),
    ];
    let (report, _) = redact(&assemble(&objects));
    assert_eq!(refused_pages(&report), vec![1], "{:#?}", report.refused);
    assert!(
        report.refused[0].detail.contains("tiling pattern /P1"),
        "{}",
        report.refused[0].detail
    );
}

/// 2387-Y18: a cleared image is written without Table 87's `/PtData`, whose §12.10.5 point data
/// may describe the picture under the region, and keeps its `/Measure`, whose scale and units the
/// removal does not change; the departure names what was left out (§12.5.6.23, ADR 3948).
#[test]
fn a_cleared_image_loses_its_point_data_and_keeps_its_measure() {
    let samples = distinct_samples();
    let mut base = image_object("ASCIIHexDecode", hex(&samples).as_bytes());
    let at = base
        .windows(4)
        .position(|window| window == b">>\ns")
        .expect("the dictionary ends before the stream");
    base.splice(
        at..at,
        b"/Measure << /Type /Measure /Subtype /GEO /Bounds [0 0 0 1 1 1 1 0] /GCS << /Type \
          /GEOGCS /EPSG 4326 >> /GPTS [0 0 0 1 1 1 1 0] >> /PtData << /Type /PtData /Subtype \
          /Cloud /Names [/LAT /LON /SECRETX] /XPTS [[1 2 3]] >> "
            .iter()
            .copied(),
    );
    let objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << /XObject << /Im1 6 \
          0 R >> >> /Contents 4 0 R /Annots [5 0 R] >>"
            .to_vec(),
        b"<< /Length 33 >>\nstream\nq 100 0 0 100 50 50 cm /Im1 Do Q\nendstream".to_vec(),
        b"<< /Type /Annot /Subtype /Redact /Rect [50 50 100 150] >>".to_vec(),
        base,
    ];
    let (report, out) = redact(&assemble_bytes(&objects));
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    assert!(!contains(&out, b"/PtData"), "the image states no /PtData");
    assert!(contains(&out, b"/Measure"), "the image keeps its /Measure");
    assert!(
        report.departures.iter().any(|departure| departure
            .detail
            .contains("image XObject 6's /PtData not written")),
        "{:#?}",
        report.departures
    );
}

/// The fixture of review 2324-D14: a form `XObject` holding `(SECRETX)` inside the region, hidden
/// either by its own `/OC` naming a group the default configuration turns off, or by being invoked
/// inside a marked-content sequence that group hides.
fn hidden_form_fixture(form_oc: &str, invocation: &str) -> Vec<u8> {
    let content = format!(
        "BT /F1 12 Tf 20 150 Td (KEEP) Tj ET\n{invocation}\nBT /F1 12 Tf 20 100 Td (AFTER) Tj ET"
    );
    let form = "BT /F1 12 Tf 20 50 Td (SECRETX) Tj ET";
    assemble(&[
        "<< /Type /Catalog /Pages 2 0 R /OCProperties << /OCGs [6 0 R] /D << /OFF [6 0 R] >> \
         >> >>"
            .to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << /Font << /F1 5 0 R \
         >> /Properties << /Hidden 6 0 R >> /XObject << /Fm 8 0 R >> >> /Contents 4 0 R \
         /Annots [7 0 R] >>"
            .to_owned(),
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len() + 1
        ),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
        "<< /Type /OCG /Name (hidden) >>".to_owned(),
        "<< /Type /Annot /Subtype /Redact /Rect [10 40 130 66] >>".to_owned(),
        format!(
            "<< /Type /XObject /Subtype /Form /BBox [0 0 200 200]{form_oc} /Resources << /Font \
             << /F1 5 0 R >> >> /Length {} >>\nstream\n{form}\nendstream",
            form.len() + 1
        ),
    ])
}

/// What both hidden-form tests require: nothing refused, the codes gone from the form, the
/// text on either side kept, and the seven glyphs counted as removed.
fn assert_hidden_form_cut(bytes: &[u8]) {
    assert!(contains(bytes, b"SECRETX"), "the fixture holds the secret");
    let (report, out) = redact(bytes);
    assert!(
        report.refused.is_empty(),
        "nothing was refused: {:?}",
        report.refused
    );
    assert!(
        !contains(&out, b"SECRETX"),
        "the hidden form's text is gone from the file"
    );
    let text = page_text(&out);
    assert!(
        text.contains("KEEP") && text.contains("AFTER"),
        "the text on either side of the hidden form survives: {text:?}"
    );
    let glyphs = report
        .outputs
        .first()
        .and_then(|output| match &output.origin {
            Origin::Redacted { glyphs, .. } => Some(*glyphs),
            _ => None,
        });
    assert_eq!(
        glyphs,
        Some(7),
        "a redacted origin states the seven glyphs of SECRETX removed"
    );
}

/// §8.11.3.3: a form whose `/OC` is off is not drawn, and its codes are still in the file, so the
/// removal takes them as it takes a hidden section's (review 2324-D14). The interpreter skips such
/// a form; the redaction asks it to enter the form hidden instead, so that the count of codes the
/// walk is held to includes the form's.
#[test]
fn a_form_on_a_layer_that_is_off_is_cut_rather_than_refused() {
    assert_hidden_form_cut(&hidden_form_fixture(" /OC 6 0 R", "/Fm Do"));
}

/// The same form invoked inside a marked-content sequence its group hides (§8.11.3.2).
#[test]
fn a_form_invoked_inside_a_hidden_section_is_cut_rather_than_refused() {
    assert_hidden_form_cut(&hidden_form_fixture("", "/OC /Hidden BDC /Fm Do EMC"));
}

/// §9.3.6: "If no glyphs are shown or if the only glyphs shown have no outlines [...], no
/// clipping shall occur." `(SECRETX)` shown in mode 7 inside the region is the whole clipping
/// path its `ET` sets, and the square painted after it is drawn only through the glyphs; removing
/// the codes would leave no clip, and the square would be drawn whole. The page is refused by
/// name rather than draw what the clip hid (review 2324-D17).
#[test]
fn text_in_a_clipping_mode_under_the_region_refuses_the_page() {
    let bytes = build(
        "BT /F1 12 Tf 20 150 Td (KEEP) Tj ET\n\
         q BT 7 Tr /F1 12 Tf 20 50 Td (SECRETX) Tj ET 0 0 200 200 re f Q",
        &["<< /Type /Annot /Subtype /Redact /Rect [10 40 130 66] >>"],
    );
    let (report, out) = redact(&bytes);
    let refused = report.refused.first().expect("the page is refused");
    assert!(
        refused.detail.contains("clipping mode"),
        "the refusal names the clipping mode: {}",
        refused.detail
    );
    assert!(
        contains(&out, b"7 Tr"),
        "a refused page keeps its content as the file wrote it"
    );
}

/// The control: the same text in mode 0, which adds nothing to the clip, is cut.
#[test]
fn text_in_a_filling_mode_under_the_region_is_cut() {
    let bytes = build(
        "BT /F1 12 Tf 20 150 Td (KEEP) Tj ET\n\
         q BT 0 Tr /F1 12 Tf 20 50 Td (SECRETX) Tj ET Q",
        &["<< /Type /Annot /Subtype /Redact /Rect [10 40 130 66] >>"],
    );
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    assert!(!contains(&out, b"SECRETX"), "the text is gone");
}

/// A shading whose `/Function` is a graph and no tree: a stitching function (§7.10.4) that names
/// itself among its pieces, one whose pieces branch past the 4096 functions the viewer's reader
/// builds, and an array of functions that names itself. Each ends, and each page is refused by
/// name, because the function's values serve parameters inside the region and are not destroyed.
#[test]
fn a_function_that_leads_back_to_itself_ends_and_is_refused() {
    let stitching = |pieces: &str| {
        format!(
            "<< /FunctionType 3 /Domain [0 1] /Functions [{pieces}] /Bounds [0.5] \
             /Encode [0 1 0 1] >>"
        )
        .into_bytes()
    };
    let shading = b"<< /ShadingType 3 /ColorSpace /DeviceGray /Coords [100 100 0 100 100 80] \
        /Function 7 0 R >>"
        .to_vec();
    let refusal = |functions: Vec<Vec<u8>>| {
        let mut extras = vec![shading.clone()];
        extras.extend(functions);
        let bytes = page_with(
            "<< /Shading << /Sh0 6 0 R >> >>",
            "/Sh0 sh",
            [10.0, 10.0, 190.0, 190.0],
            &extras,
        );
        let (report, _) = redact(&bytes);
        report
            .refused
            .first()
            .expect("the page is refused")
            .detail
            .clone()
    };
    let itself = refusal(vec![stitching("7 0 R 7 0 R")]);
    assert!(itself.contains("deeper"), "{itself}");
    let wide = vec!["8 0 R"; 4097].join(" ");
    let many = refusal(vec![
        format!("[{wide}]").into_bytes(),
        b"<< /FunctionType 2 /Domain [0 1] /N 1 >>".to_vec(),
    ]);
    assert!(many.contains("more than 4096"), "{many}");
    let array = refusal(vec![b"[7 0 R]".to_vec()]);
    assert!(array.contains("array"), "{array}");
}

/// Table 170 makes an appearance entry a stream or a dictionary of streams. One naming itself
/// twice is read once: the search of what the second page draws ends, and still finds the form
/// the other entry's stream draws, which is kept for that page.
#[test]
fn an_appearance_dictionary_that_names_itself_ends_the_search() {
    let bytes = inherited_fixture_with(
        "/Fm1 Do",
        "",
        "inherited",
        (
            " /Annots [12 0 R]",
            &[
                "<< /Type /Annot /Subtype /Square /Rect [0 0 200 200] /AP 14 0 R >>",
                "<< /Type /XObject /Subtype /Form /BBox [0 0 200 200] /Length 8 >>\nstream\n\
                 /Fm1 Do\nendstream",
                "<< /D 14 0 R /N 13 0 R /R 14 0 R >>",
            ],
        ),
    );
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    assert_eq!(page_text(&out).trim(), "KEEP");
    assert!(any_stream_holds(&out, b"SECRET"), "the original is kept");
}

/// §14.7.2's Table 355 gives an element one parent, and `/K` may be an array written as an object.
/// Elements written directly in such an array, each naming that array as its own `/K`, have no
/// last one, so the redaction refuses by name rather than write a tree whose descriptions it has
/// not read; a chain of arrays each naming the next twice is past the bound on them the same way.
#[test]
fn elements_an_array_of_their_own_holds_end_and_are_refused() {
    let page = |arrays: &[String]| {
        let mut objects = vec![
            b"<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 6 0 R >>".to_vec(),
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R /Annots \
              [5 0 R] >>"
                .to_vec(),
            stream_object("", b"10 10 20 20 re f"),
            b"<< /Type /Annot /Subtype /Redact /Rect [0 0 50 50] >>".to_vec(),
            b"<< /Type /StructTreeRoot /K 7 0 R >>".to_vec(),
        ];
        objects.extend(arrays.iter().map(|array| array.clone().into_bytes()));
        assemble_bytes(&objects)
    };
    let twice = |at: usize| format!("[<< /S /P /K {at} 0 R >> << /S /P /K {at} 0 R >>]");
    let chain: Vec<String> = (8..38).map(twice).chain(["[]".to_owned()]).collect();
    for arrays in [
        vec![twice(7)],
        vec!["[<< /S /P /K 7 0 R >>]".to_owned()],
        chain,
    ] {
        let refused = apply(
            &Plan::Redact(RedactPlan {
                source: 0,
                names: "out.pdf".parse().expect("a pattern"),
                image_samples: None,
                on_refusal: OnRefusal::WriteNothing,
            }),
            &[Source::new(page(&arrays))],
            &MemorySinks::new(),
            &Policy::default(),
            &Budget::default(),
        )
        .expect_err("the tree is refused");
        assert!(refused.to_string().contains("structure tree"), "{refused}");
    }
}

/// A page 200 units square whose `/Page` states `entries`, redacted over `region`, and the
/// annotation `annotation` as object 6, after which `more` objects follow. The page draws nothing,
/// and lists both annotations unless `entries` states an `/Annots` of its own.
fn annotated(
    entries: &str,
    region: &str,
    annotation: &str,
    catalog: &str,
    more: &[&str],
) -> Vec<u8> {
    let annots = if entries.contains("/Annots") {
        ""
    } else {
        "/Annots [5 0 R 6 0 R]"
    };
    let mut objects = vec![
        format!("<< /Type /Catalog /Pages 2 0 R {catalog} >>"),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] {entries} /Contents 4 0 R \
             {annots} >>"
        ),
        "<< /Length 1 >>\nstream\n\nendstream".to_owned(),
        format!("<< /Type /Annot /Subtype /Redact /Rect [{region}] >>"),
        annotation.to_owned(),
    ];
    objects.extend(more.iter().map(|object| (*object).to_owned()));
    assemble(&objects)
}

/// How many annotations page one of the output lists.
fn listed(out: &[u8]) -> usize {
    let document = Document::open_with_limits(out.to_vec(), Limits::DEFAULT).expect("it opens");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    document
        .get_key(&page.dict, "Annots")
        .as_array()
        .map_or(0, <[Object]>::len)
}

/// ISO 32000-2 §12.5.3's Table 167 keeps "\[t]he upper-left corner of the annotation rectangle" in
/// place and does not turn the annotation with the page, and §12.5.6.4 has every note behave so.
/// Under `/Rotate 90` a note at `[100 100 120 120]` is drawn over `[100 120 120 140]`: what a
/// region there removes is the note, which its `/Rect` does not say. The other subtypes state
/// their marks in default user space, whatever their `/Rect`.
#[test]
fn an_annotation_goes_where_it_is_drawn_in_the_region() {
    let note = "<< /Type /Annot /Subtype /Text /Rect [100 100 120 120] /Contents (SECRETX) >>";
    let ink = "<< /Type /Annot /Subtype /Ink /Rect [10 10 30 30] /C [0] \
               /InkList [[20 20 150 150]] /Contents (SECRETX) >>";
    let line = "<< /Type /Annot /Subtype /Line /Rect [10 10 30 30] /C [0] /L [20 130 180 130] \
                /Contents (SECRETX) >>";
    let marked = "<< /Type /Annot /Subtype /Highlight /Rect [10 10 30 30] /C [1 1 0] \
                  /QuadPoints [100 140 120 140 100 120 120 120] /Contents (SECRETX) >>";
    let over = "102 122 118 138";
    for (entries, annotation, goes) in [
        ("/Rotate 90", note, true),
        ("", note, false),
        ("", ink, true),
        ("", line, true),
        ("", marked, true),
        // The region it is drawn clear of, and its rectangle too.
        (
            "",
            "<< /Type /Annot /Subtype /Line /Rect [10 10 30 30] /C [0] /L [20 20 180 20] \
              /Contents (SECRETX) >>",
            false,
        ),
    ] {
        let (report, out) = redact(&annotated(entries, over, annotation, "", &[]));
        assert!(report.refused.is_empty(), "{:?}", report.refused);
        assert_eq!(listed(&out), usize::from(!goes), "{entries} {annotation}");
    }
    // Written directly in `/Annots`, which Table 31 does not allow, it is judged as any other is.
    let direct = annotated(
        &format!("/Rotate 90 /Annots [5 0 R {note}]"),
        over,
        "null",
        "",
        &[],
    );
    let (report, out) = redact(&direct);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    assert_eq!(listed(&out), 0, "the direct note stays");
}

/// **What the reader could not draw was not judged, and the report says so** (§12.5.6.23's "all
/// content that can exist in a PDF document"). A stamp with `NoRotate` on a page turned by 90 is
/// drawn beside its `/Rect`: a square clear of the region, and an image over it. Where the image
/// does not decode it has no place in the list, and another reader may show it.
#[test]
fn an_annotation_drawn_in_part_does_not_stay_unsaid() {
    let stamp = "<< /Type /Annot /Subtype /Stamp /F 16 /Rect [100 100 120 120] \
                 /AP << /N 7 0 R >> >>";
    let square = "0 0 4 4 re f ";
    let appearance = |marks: &str| {
        let drawn = format!("{square}{marks}");
        format!(
            "<< /Type /XObject /Subtype /Form /BBox [0 0 20 20] \
             /Resources << /XObject << /I 8 0 R >> >> /Length {} >>\nstream\n{drawn}\nendstream",
            drawn.len()
        )
    };
    let image = |filter: &str, data: &str| {
        format!(
            "<< /Type /XObject /Subtype /Image /Width 1 /Height 1 /BitsPerComponent 8 \
             /ColorSpace /DeviceGray /Filter /{filter} /Length {} >>\nstream\n{data}\nendstream",
            data.len()
        )
    };
    let whole = image("ASCIIHexDecode", "00>");
    let broken = image("JPXDecode", "no codestream");
    // A form in the image's place that does not decode, which leaves as much out.
    let broken_form = "<< /Type /XObject /Subtype /Form /BBox [0 0 1 1] /Filter /JPXDecode \
                       /Length 13 >>\nstream\nno codestream\nendstream";
    let paints = "q 6 0 0 6 13 13 cm /I Do Q";
    // Turned about the upper-left corner of its `/Rect`, the stamp covers `[100 120 120 140]`: the
    // square is in one corner of that and the image in the opposite one.
    let corners = [
        "101 121 102 122",
        "101 138 102 139",
        "118 121 119 122",
        "118 138 119 139",
    ];
    let redacted = |over: &str, marks: &str, image: &str| {
        let form = appearance(marks);
        let (report, out) = redact(&annotated("/Rotate 90", over, stamp, "", &[&form, image]));
        assert!(report.refused.is_empty(), "{:?}", report.refused);
        let is_named = report
            .warnings
            .iter()
            .any(|warning| warning.detail.contains("could not be drawn whole"));
        (listed(&out) == 1, is_named)
    };
    let mut over_the_image = 0;
    for over in corners {
        let (stays, is_named) = redacted(over, paints, &whole);
        assert!(!is_named, "{over}: every mark was judged");
        let (stays_without, _) = redacted(over, "", &whole);
        if !stays && stays_without {
            over_the_image += 1;
            for broken in [&broken, broken_form] {
                assert_eq!(
                    redacted(over, paints, broken),
                    (true, true),
                    "{over}: a mark is there and nobody knows where: {broken}"
                );
            }
        }
        // A keyword no table defines leaves nothing out.
        let (stays, is_named) = redacted(over, "nonsense", &whole);
        assert_eq!((stays, is_named), (stays_without, false), "{over}");
    }
    assert_eq!(over_the_image, 1, "one corner is the image's");
}

/// **An annotation nobody is shown is in the file all the same** (§12.5.6.23, "all content that can
/// exist in a PDF document"). Its layer is off (§8.11.3.3), or a flag hides it (Table 167), and
/// whoever turns either sees the marks in the region again.
#[test]
fn an_annotation_that_is_hidden_goes_as_a_shown_one_does() {
    let layers = "/OCProperties << /OCGs [7 0 R] /D << /OFF [7 0 R] >> >>";
    let group = "<< /Type /OCG /Name (Draft) >>";
    for hides in ["/OC 7 0 R", "/F 2", "/F 36", "/OC 7 0 R /F 34"] {
        for (y, goes) in [(130, true), (20, false)] {
            let line = format!(
                "<< /Type /Annot /Subtype /Line /Rect [10 10 30 30] /C [0] /L [20 {y} 180 {y}] \
                 {hides} /Contents (SECRETX) >>"
            );
            let (report, out) = redact(&annotated("", "102 122 118 138", &line, layers, &[group]));
            assert!(report.refused.is_empty(), "{:?}", report.refused);
            assert_eq!(listed(&out), usize::from(!goes), "{hides} at {y}");
        }
    }
    // Its own appearance draws in the layer, which its `/OC` does not name.
    let stamp = "<< /Type /Annot /Subtype /Stamp /Rect [100 120 120 140] /AP << /N 8 0 R >> >>";
    let drawn = "<< /Type /XObject /Subtype /Form /BBox [0 0 9 9] /OC 7 0 R /Length 11 >>\nstream\n\
                 0 0 9 9 re f\nendstream";
    let (_, out) = redact(&annotated(
        "",
        "102 122 118 138",
        stamp,
        layers,
        &[group, drawn],
    ));
    assert_eq!(listed(&out), 0, "a stamp whose drawing is in a layer");
}

/// **What an annotation does not show now is judged as what it shows is** (§12.5.6.23, "they shall
/// remove all traces of the specified content"). §12.5.5 gives one an appearance for each state,
/// one for the pointer over it and one for a button held down, and §8.11.2.2's Table 97 lets a
/// membership show what it names where a layer is off. Turned about the upper-left corner of its
/// `/Rect`, the stamp covers `[100 120 120 140]`: 7 marks one corner of that and 8 the opposite.
#[test]
fn a_state_an_annotation_does_not_show_is_judged() {
    let form = |entries: &str, marks: &str| {
        format!(
            "<< /Type /XObject /Subtype /Form /BBox [0 0 20 20] {entries} /Length {} >>\nstream\n\
             {marks}\nendstream",
            marks.len()
        )
    };
    let layers = "/OCProperties << /OCGs [9 0 R] /D << >> >>";
    let group = "<< /Type /OCG /Name (Draft) >>";
    let while_off = "/OC << /Type /OCMD /OCGs 9 0 R /P /AllOff >>";
    let corners = [
        "101 121 102 122",
        "101 138 102 139",
        "118 121 119 122",
        "118 138 119 139",
    ];
    for (kind, appearances, eighth) in [
        ("Stamp", "/N << /a 7 0 R /b 8 0 R >>", ""),
        ("Stamp", "/N 7 0 R /R 8 0 R", ""),
        ("Stamp", "/N 7 0 R /D << /a 7 0 R /b 8 0 R >>", ""),
        ("Widget /FT /Btn", "/N << /a 7 0 R /b 8 0 R >>", ""),
        ("Stamp", "/N 8 0 R", while_off),
    ] {
        let annotation = format!(
            "<< /Type /Annot /Subtype /{kind} /F 16 /Rect [100 100 120 120] /AS /a \
             /AP << {appearances} >> >>"
        );
        let shown = form("", "0 0 4 4 re f");
        let other = form(eighth, "16 16 4 4 re f");
        let blank = form("", "");
        let goes = |other: &str| {
            corners.map(|over| {
                let more = [shown.as_str(), other, group];
                let source = annotated("/Rotate 90", over, &annotation, layers, &more);
                let (report, out) = redact(&source);
                assert!(report.refused.is_empty(), "{:?}", report.refused);
                listed(&out) == 0
            })
        };
        let (with, without) = (goes(&other), goes(&blank));
        let gained = with.iter().zip(&without).filter(|(a, b)| a != b).count();
        assert_eq!(gained, 1, "{kind} {appearances}: {with:?} {without:?}");
        assert!(with.contains(&false), "{kind} {appearances}: clear of both");
    }
}

/// §12.5.6.23's "all traces": what the removal writes again with an entry less is read for the
/// removed words as what it copies is. A list box keeps its `/Opt`, a field its `/TU`.
#[test]
fn what_a_restated_object_still_states_is_named() {
    let named = |report: &pdf_transform::Report, entry: &str| {
        report.warnings.iter().any(|warning| {
            warning.detail.contains(&format!("the {entry} of object 6"))
                && warning.detail.contains("/AcroForm")
        })
    };
    for (field, entry) in [
        (
            "/FT /Ch /Opt [(SECRETX) (other)] /V (SECRETX) /I [0]",
            "/Opt",
        ),
        ("/FT /Tx /TU (Not SECRETX) /V (SECRETX)", "/TU"),
        // The page showed the option's text, and `/V` holds its export value.
        (
            "/FT /Ch /Opt [[(x9) (SECRETX)] [(y) (other)]] /V (x9)",
            "/Opt",
        ),
    ] {
        let (report, _) = redact(&field_fixture(field, ""));
        assert!(report.refused.is_empty(), "{:?}", report.refused);
        assert!(named(&report, entry), "{field}: {:#?}", report.warnings);
    }
    let (report, _) = redact(&field_fixture("/FT /Tx /TU (Name) /V (SECRETX)", ""));
    assert!(!named(&report, "/TU"), "{:#?}", report.warnings);
}

/// The words of an annotation the removal took are looked for elsewhere as the page's own are.
#[test]
fn the_words_of_a_removed_annotation_are_looked_for() {
    let outline = "/Outlines 7 0 R";
    let items = [
        "<< /Type /Outlines /First 8 0 R /Last 8 0 R /Count 1 >>",
        "<< /Title (See SECRETX) /Parent 7 0 R /Dest [3 0 R /Fit] >>",
    ];
    for annotation in [
        "<< /Type /Annot /Subtype /FreeText /Rect [100 100 180 120] /DA (/Helv 12 Tf 0 g) \
         /Contents (SECRETX) >>",
        "<< /Type /Annot /Subtype /Square /Rect [100 100 180 120] /Contents (other) \
         /RC (<body><p>SECRE&#84;X</p></body>) >>",
    ] {
        let source = annotated("", "90 90 190 130", annotation, outline, &items);
        let (report, _) = redact(&source);
        assert!(report.refused.is_empty(), "{:?}", report.refused);
        assert!(
            report
                .warnings
                .iter()
                .any(|warning| warning.detail.contains("object 8")),
            "{annotation}: {:#?}",
            report.warnings
        );
    }
}

/// ISO 32000-2 §8.7.4.5.5 has `/Decode` state a pair for each colour value and the colour space say
/// how many there are. The reader counts by the colour space, so a mesh whose `/Decode` is longer
/// is refused rather than cut at vertices the page does not have.
#[test]
fn a_mesh_whose_decode_disagrees_with_its_colour_space_is_refused() {
    for (space, decode, is_refused) in [
        ("/DeviceRGB", "0 1 0 1 0 1", false),
        ("/DeviceRGB", "0 1 0 1 0 1 0 1", true),
        ("/DeviceGray", "0 1 0 1 0 1", true),
        (
            "/DeviceRGB /Function << /FunctionType 2 /Domain [0 1] /N 1 /C0 [0 0 0] /C1 [1 1 1] >>",
            "0 1 0 1 0 1",
            true,
        ),
    ] {
        let stated = gouraud_mesh();
        let split = stated
            .windows(6)
            .position(|held| held == b"stream")
            .expect("a stream");
        let header = String::from_utf8(stated[..split].to_vec()).expect("text");
        let header = header
            .replace("/DeviceRGB", space)
            .replace("0 200 0 200 0 1 0 1 0 1", &format!("0 200 0 200 {decode}"));
        let mut object = header.into_bytes();
        object.extend_from_slice(&stated[split..]);
        let source = page_with(
            "<< /Shading << /Sh0 6 0 R >> >>",
            "/Sh0 sh",
            [80.0, 80.0, 120.0, 120.0],
            &[object],
        );
        let (report, _) = redact(&source);
        assert_eq!(
            report
                .refused
                .iter()
                .any(|refused| refused.detail.contains("/Decode")),
            is_refused,
            "{space} {decode}: {:?}",
            report.refused
        );
    }
}

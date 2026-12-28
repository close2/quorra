//! The redaction and the page read one array one way (review 3398's C09, ADR 9988, ADR 10451).
//!
//! `pdf-transform` reads the arrays that place a mark with code of its own beside the page's reader
//! in `pdf-model` and `pdf-colour`. An array with an element that is no number is where two readers
//! part: one closes the gap, the other keeps the place or drops the array. Each test here redacts one
//! half of a mark such an array places and holds the other half to what the page draws, so a change
//! of either reader alone is seen.

#![expect(
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "test code: a fixture that cannot be read must fail loudly, and every index is into a \
              list the fixture itself states"
)]

use std::fmt::Write as _;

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

/// Redacts the left half of the square from 20 to 180 and asserts that its right half is drawn as
/// in the source, a point clear of the cut, and that the source draws something there.
fn right_half_stands(case: &str, source: &[u8]) {
    let (_, out) = redacted(source);
    let (was, is) = (support::oracle(source, 0), support::oracle(&out, 0));
    let at = |raster: &pdf_render::Raster, x: u32, y: u32| {
        let column = x * raster.width / 200;
        let row = raster.height - 1 - y * raster.height / 200;
        let at = usize::try_from((row * raster.width + column) * 4).expect("an index");
        [raster.data[at], raster.data[at + 1], raster.data[at + 2]]
    };
    let mut marked = 0;
    for y in 0..200 {
        for x in 102..200 {
            let (before, after) = (at(&was, x, y), at(&is, x, y));
            assert!(
                before.iter().zip(after).all(|(a, b)| a.abs_diff(b) <= 1),
                "{case}: ({x}, {y}) was {before:?} and is {after:?}"
            );
            marked += usize::from(before != [255; 3]);
        }
    }
    assert!(marked > 0, "{case}: the page draws nothing to hold");
}

/// Redacts what the page draws nothing of for its malformed array: the removal is refused by name or
/// leaves the page as it was, and never draws the object by another reading.
fn stands_or_is_refused(case: &str, source: &[u8]) {
    let (report, out) = redact(source);
    let Some(out) = out else {
        assert!(
            !report.refused.is_empty(),
            "{case}: nothing is written or said"
        );
        return;
    };
    let (was, is) = (support::oracle(source, 0), support::oracle(&out, 0));
    assert!(was.data == is.data, "{case}: the page changed");
}

/// The left half of the page's square.
const LEFT: &str = "10 10 100 190";

/// §8.9.5.2's `/Decode` of a picture, whose cleared samples and the ones that stay go through it.
#[test]
fn a_pictures_decode() {
    let cases = [
        ("[1 0]", true),
        ("[.25 .5]", true),
        ("[1 /x 0]", false),
        ("[1 0 (x)]", false),
        ("[/x 1 0]", false),
        ("[1 /x]", false),
        ("[1]", false),
    ];
    for (decode, is_read) in cases {
        // A ramp, so that a map read another way is another picture.
        let image = stream(
            &format!(
                "/Type /XObject /Subtype /Image /Width 4 /Height 1 /BitsPerComponent 8 \
                 /ColorSpace /DeviceGray /Decode {decode}"
            ),
            " @`~",
        );
        let source = page(
            "q 160 0 0 160 20 20 cm /Im Do Q",
            "/XObject << /Im 6 0 R >>",
            LEFT,
            &[&image],
        );
        // §8.9.5.1 makes a base image's inconsistent entries an error: the page draws none of it.
        if is_read {
            right_half_stands(decode, &source);
        } else {
            stands_or_is_refused(decode, &source);
        }
    }
}

/// Table 81's `/Decode` of a mesh, which places every vertex.
#[test]
fn a_meshs_decode() {
    // A free-form mesh (type 4) of two triangles over the unit square: a flag, x, y and a grey.
    let vertices = "00000040 00FF0080 0000FFC0 00FF0080 00FFFF40 0000FFC0>";
    for (decode, is_read) in [("[0 1 0 1 0 1]", true), ("[0 1 /x 0 1 0 1]", false)] {
        let mesh = stream(
            &format!(
                "/ShadingType 4 /ColorSpace /DeviceGray /BitsPerCoordinate 8 \
                 /BitsPerComponent 8 /BitsPerFlag 8 /Decode {decode} /Filter /ASCIIHexDecode"
            ),
            vertices,
        );
        let source = page(
            "q 160 0 0 160 20 20 cm /Sh sh Q",
            "/Shading << /Sh 6 0 R >>",
            LEFT,
            &[&mesh],
        );
        if is_read {
            right_half_stands(decode, &source);
            continue;
        }
        stands_or_is_refused(decode, &source);
    }
}

/// Table 77's `/BBox` of a shading, "a temporary clipping boundary when the shading is painted".
#[test]
fn a_shadings_bbox() {
    for bbox in ["[0 0 /x 1 1]", "[0 0 1 1]", "[0 0 1 1 9]", "[.25 .25 .75]"] {
        let shading = format!(
            "<< /ShadingType 2 /ColorSpace /DeviceGray /Coords [0 0 1 0] /BBox {bbox} \
             /Extend [true true] \
             /Function << /FunctionType 2 /Domain [0 1] /C0 [.2] /C1 [.7] /N 1 >> >>"
        );
        let source = page(
            "q 160 0 0 160 20 20 cm /Sh sh Q",
            "/Shading << /Sh 6 0 R >>",
            LEFT,
            &[&shading],
        );
        right_half_stands(bbox, &source);
    }
}

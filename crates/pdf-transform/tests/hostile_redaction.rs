//! §12.5.6.23's redaction over a stranger's file (review 2500's W04, W05 and W06).
//!
//! The redaction reads a page's shadings, enters its forms and carries its resources, and each of
//! those is sized by what the file states. The suite holds that each is bounded by what the file
//! holds, or refused by name, whatever the file says. Each test runs alone in a child under a
//! processor-time and a counted memory bound (review 2498's harness C8, ADR 4325).

#![expect(
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    reason = "test code: a fixture that cannot be built must fail loudly, and its object numbers \
              are small"
)]

#[path = "../../../tools/conformance/test-support/counting_allocator.rs"]
mod counting_allocator;
#[path = "../../../tools/conformance/test-support/hostile_shapes.rs"]
mod hostile_shapes;

use std::collections::HashSet;
use std::time::Duration;

use pdf_syntax::object::ObjectId;
use pdf_syntax::{Document, Limits, Object};
use pdf_transform::redact::{OnRefusal, RedactPlan};
use pdf_transform::{Budget, MemorySinks, Plan, Policy, Source, apply};

/// One redaction, its partial output asked for so that a refused page still writes: the report
/// and the bytes written.
fn redact(bytes: &[u8]) -> (pdf_transform::Report, Vec<u8>) {
    redact_under(bytes, &Budget::default())
}

/// [`redact`] under `budget`.
fn redact_under(bytes: &[u8], budget: &Budget) -> (pdf_transform::Report, Vec<u8>) {
    let sinks = MemorySinks::new();
    let report = apply(
        &Plan::Redact(RedactPlan {
            source: 0,
            names: "out.pdf".parse().expect("a pattern"),
            image_samples: None,
            on_refusal: OnRefusal::WritePartial,
        }),
        &[Source::new(bytes.to_vec())],
        &sinks,
        &Policy::default(),
        budget,
    )
    .expect("the redaction applies");
    let out = sinks
        .into_outputs()
        .into_iter()
        .next()
        .map_or_else(Vec::new, |(_, bytes)| bytes);
    (report, out)
}

/// A file whose page 1 (object 3) has `resources`, draws `content` (object 4) and carries a
/// `/Redact` annotation (object 5) over the whole 200 × 200 page; `extras` are objects 6 onwards,
/// and `second` a page 2 that draws `content` over the same resources without one.
fn page_with(resources: &str, content: &str, extras: &[Vec<u8>], second: bool) -> Vec<u8> {
    let second_page = 6 + extras.len();
    let kids = if second {
        format!("3 0 R {second_page} 0 R")
    } else {
        "3 0 R".to_owned()
    };
    let count = if second { 2 } else { 1 };
    let mut objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        format!("<< /Type /Pages /Kids [{kids}] /Count {count} >>").into_bytes(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources {resources} \
             /Contents 4 0 R /Annots [5 0 R] >>"
        )
        .into_bytes(),
        hostile_shapes::stream("", content.as_bytes()),
        b"<< /Type /Annot /Subtype /Redact /Rect [0 0 200 200] >>".to_vec(),
    ];
    objects.extend(extras.iter().cloned());
    if second {
        objects.push(
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources {resources} \
                 /Contents 4 0 R >>"
            )
            .into_bytes(),
        );
    }
    hostile_shapes::file(&objects, 1, "")
}

/// A form `XObject` over the page drawing `content` in `resources`.
fn form(resources: &str, content: &str) -> Vec<u8> {
    hostile_shapes::stream(
        &format!("/Type /XObject /Subtype /Form /BBox [0 0 200 200] /Resources {resources}"),
        content.as_bytes(),
    )
}

/// The bounds every test here runs under: thirty seconds of processor time, and `bytes` counted.
fn bounds(bytes: usize) -> hostile_shapes::Bounds {
    hostile_shapes::Bounds::new(Duration::from_secs(30), bytes).counted_by(
        counting_allocator::count_from_here,
        counting_allocator::peak,
    )
}

/// W04: a type 5 lattice whose `/VerticesPerRow` is 2^62 over twelve bytes of data. A row was
/// sized from the dictionary before a vertex was read, which overflows the capacity; the row is
/// now refused by name where the data cannot hold it, inside 64 MiB.
#[test]
fn a_lattice_row_longer_than_its_data_is_refused_by_name() {
    let shading = hostile_shapes::stream(
        "/ShadingType 5 /ColorSpace /DeviceRGB /BitsPerCoordinate 16 /BitsPerComponent 8 \
         /VerticesPerRow 4611686018427387904 /Decode [0 200 0 200 0 1 0 1 0 1]",
        &[0x80; 12],
    );
    let bytes = page_with(
        "<< /Shading << /Sh0 6 0 R >> >>",
        "/Sh0 sh",
        &[shading],
        false,
    );
    let outcome = hostile_shapes::in_a_child(bounds(64 << 20), move || {
        let (report, _) = redact(&bytes);
        assert!(
            report
                .refused
                .iter()
                .any(|declined| declined.page == Some(1)
                    && declined
                        .detail
                        .contains("/VerticesPerRow states a row longer")),
            "the page is refused by name: {:?}",
            report.refused
        );
    });
    println!(
        "W04: peak {:?} bytes, {:?}",
        outcome.peak, outcome.processor
    );
    outcome.assert_within_bounds();
}

/// W05: forms F1 to F17, each drawing the next twice, the last a path it never paints — 2^17
/// placements from seventeen streams, under the region, twice the entries the walk's allowance admits.
/// The walk charges every stream it enters and refuses the page by that bound's name; before, it
/// walked every placement whatever their number.
///
/// Seventeen rather than forty because the interpreter whose placements the walk is held to runs
/// first and enters each placement too, which pdf-model leaves bounded by what it keeps (ADR 1809)
/// and is not this walk's to bound.
#[test]
fn a_form_drawn_twice_seventeen_deep_is_refused_by_the_walk_s_bound() {
    const LEVELS: usize = 17;
    let forms: Vec<Vec<u8>> = (0..LEVELS)
        .map(|level| {
            if level + 1 == LEVELS {
                // A path begun and never painted: the chain marks nothing, so the interpreter
                // need not enter it (ADR 4075), and only the walk's own bound stands.
                form("<< >>", "0 0 m 200 200 l")
            } else {
                // Form `level` is object 6 + level; it draws object 7 + level.
                form(
                    &format!("<< /XObject << /N {} 0 R >> >>", 7 + level),
                    "/N Do /N Do",
                )
            }
        })
        .collect();
    let bytes = page_with("<< /XObject << /F 6 0 R >> >>", "/F Do", &forms, false);
    let outcome = hostile_shapes::in_a_child(bounds(256 << 20), move || {
        let (report, _) = redact(&bytes);
        assert!(
            report
                .refused
                .iter()
                .any(|declined| declined.page == Some(1)
                    && declined.detail.contains("redact/walked-content")),
            "the page is refused by the walk's bound: {:?}",
            report.refused
        );
    });
    println!(
        "W05: peak {:?} bytes, {:?}",
        outcome.peak, outcome.processor
    );
    outcome.assert_within_bounds();
}

/// W06: a form under the region shared with page 2, so page 1 is given a private copy, and page
/// 1's `/Resources` naming `/Junk`, twenty-eight arrays each naming the next twice, the last the
/// form — 2^28 paths to the form over twenty-eight objects. What reaches the form is found by
/// entering each object once, where a search along every path is past the processor bound; and
/// each object that reaches it is copied once, so the output is a few kilobytes.
#[test]
fn a_graph_whose_paths_multiply_is_copied_once_an_object() {
    const LEVELS: usize = 28;
    // The form is object 6, drawing object 7, which paints; the arrays are objects 8 to 35, each
    // naming the next, the last the form.
    let mut extras = vec![
        form("<< /XObject << /G 7 0 R >> >>", "/G Do"),
        form("<< >>", "0 0 200 200 re f"),
    ];
    for level in 0..LEVELS {
        let next = if level + 1 == LEVELS { 6 } else { 9 + level };
        extras.push(format!("[{next} 0 R {next} 0 R]").into_bytes());
    }
    let bytes = page_with(
        "<< /XObject << /F 6 0 R >> /Junk 8 0 R >>",
        "/F Do",
        &extras,
        true,
    );
    let outcome = hostile_shapes::in_a_child(bounds(256 << 20), move || {
        let (report, out) = redact(&bytes);
        assert!(report.refused.is_empty(), "{:?}", report.refused);
        assert!(!out.is_empty(), "the redaction writes");
        assert!(
            out.len() < 64 << 10,
            "{} bytes written for a file of some forty objects",
            out.len()
        );
    });
    println!(
        "W06 paths: peak {:?} bytes, {:?}",
        outcome.peak, outcome.processor
    );
    outcome.assert_within_bounds();
}

/// The objects reachable from `value` in `document`, each once.
fn closure(document: &Document, value: &Object, seen: &mut HashSet<ObjectId>) {
    match value {
        Object::Reference(id) => {
            if seen.insert(*id) {
                closure(document, &document.get(*id), seen);
            }
        }
        Object::Array(items) => {
            for item in items.iter() {
                closure(document, item, seen);
            }
        }
        Object::Dictionary(dict) => {
            for (_, entry) in dict.iter() {
                closure(document, entry, seen);
            }
        }
        Object::Stream(stream) => {
            for (_, entry) in stream.dict.iter() {
                closure(document, entry, seen);
            }
        }
        _ => {}
    }
}

/// W06: a chain of twenty forms nested through `/Resources /XObject`, shared with page 2, the
/// innermost painting under the region. The search for what reaches the replaced form has no
/// depth at which it answers "nothing", so page 1's closure in the output holds no object with
/// the innermost form's original content.
#[test]
fn a_deep_shared_chain_carries_no_original_into_the_redacted_page() {
    const LEVELS: usize = 20;
    const ORIGINAL: &str = "13.25 17.75 171.5 163.5 re f";
    let forms: Vec<Vec<u8>> = (0..LEVELS)
        .map(|level| {
            if level + 1 == LEVELS {
                form("<< >>", ORIGINAL)
            } else {
                form(
                    &format!("<< /XObject << /N {} 0 R >> >>", 7 + level),
                    "/N Do",
                )
            }
        })
        .collect();
    let bytes = page_with("<< /XObject << /F 6 0 R >> >>", "/F Do", &forms, true);
    let (report, out) = redact(&bytes);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    let document = Document::open_with_limits(out, Limits::DEFAULT).expect("the output opens");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let mut seen = HashSet::new();
    closure(
        &document,
        &Object::Dictionary((*page.resources).clone()),
        &mut seen,
    );
    for id in seen {
        if let Some(stream) = document.get(id).as_stream() {
            let data = document.decoded_stream_data(stream).expect("it decodes");
            assert!(
                !data
                    .windows(ORIGINAL.len())
                    .any(|window| window == ORIGINAL.as_bytes()),
                "object {id:?} on page 1 holds the innermost form's original content"
            );
        }
    }
}

/// Forty forms each drawing the next twice, the last setting a colour, under the region: 2^40 - 1
/// placements, and ADR 4075 does not admit `cs`, so the interpreter the walk reads the page
/// through would enter every one of them and keep nothing (ADR 6109). Forms F1 to F40 are objects
/// 6 to 45.
fn forty_forms_that_set_a_colour() -> Vec<u8> {
    const LEVELS: usize = 40;
    let forms: Vec<Vec<u8>> = (0..LEVELS)
        .map(|level| {
            if level + 1 == LEVELS {
                form("<< >>", "/DeviceGray cs")
            } else {
                form(
                    &format!("<< /XObject << /N {} 0 R >> >>", 7 + level),
                    "/N Do /N Do",
                )
            }
        })
        .collect();
    page_with("<< /XObject << /F 6 0 R >> >>", "/F Do", &forms, false)
}

/// A budget whose allowance of nested content streams is `allowance`, the rest the default.
fn allowing(allowance: u64) -> Budget {
    Budget {
        form_entries: Some(allowance),
        ..Budget::default()
    }
}

/// The owner's A2239: a redaction has no person to stop it, so a page past the budget's allowance
/// of nested content streams is refused by name — the allowance and the entry past it in the
/// report — instead of running for the 34 days forty levels cost (ADR 6709).
#[test]
fn forty_forms_that_set_a_colour_are_refused_past_the_redactions_allowance() {
    let bytes = forty_forms_that_set_a_colour();
    let outcome = hostile_shapes::in_a_child(bounds(64 << 20), move || {
        let (report, _) = redact_under(&bytes, &allowing(1_000));
        let refusal = pdf_model::FormEntryRefusal {
            allowance: 1_000,
            entries: 1_001,
        }
        .to_string();
        assert!(
            report
                .refused
                .iter()
                .any(|declined| declined.page == Some(1) && declined.detail.contains(&refusal)),
            "the page is refused by the allowance's name: {:?}",
            report.refused
        );
    });
    println!(
        "allowance, redaction: peak {:?} bytes, {:?}",
        outcome.peak, outcome.processor
    );
    outcome.assert_within_bounds();
}

/// The same file rendered: `render` has no person to stop it either, and the page is declined by
/// the allowance's name rather than drawn short of the refused placement (ADR 6709).
#[test]
fn forty_forms_that_set_a_colour_are_refused_past_the_renders_allowance() {
    use pdf_transform::render::{ImageFormat, RenderPlan, Sizing};

    let bytes = forty_forms_that_set_a_colour();
    let outcome = hostile_shapes::in_a_child(bounds(64 << 20), move || {
        let sinks = MemorySinks::new();
        let report = apply(
            &Plan::Render(RenderPlan {
                source: 0,
                pages: "1".parse().expect("one page"),
                size: Sizing::Dpi(72.0),
                format: ImageFormat::Png,
                page_box: None,
                annotations: true,
                names: "page-%d.png".parse().expect("a pattern"),
                strips: Some(1),
            }),
            &[Source::new(bytes)],
            &sinks,
            &Policy::default(),
            &allowing(1_000),
        )
        .expect("the render applies");
        let refusal = pdf_model::FormEntryRefusal {
            allowance: 1_000,
            entries: 1_001,
        }
        .to_string();
        assert!(
            report
                .refused
                .iter()
                .any(|declined| declined.page == Some(1) && declined.detail == refusal),
            "the page is declined by the allowance's name: {:?}",
            report.refused
        );
        assert!(
            sinks.into_outputs().is_empty(),
            "no raster of a refused page is written"
        );
    });
    println!(
        "allowance, render: peak {:?} bytes, {:?}",
        outcome.peak, outcome.processor
    );
    outcome.assert_within_bounds();
}

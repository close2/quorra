//! A mount has no person to stop a page that fans out, so the budget's allowance of nested content
//! streams is asked of every page it reads (the owner's `doc/questions/A2239`, ADR 6709).
//!
//! Forty forms each placing the next twice, the last setting a colour, are 2^40 - 1 placements
//! that keep nothing; ADR 4075 does not admit `0 g`, so every one would be read. Under an allowance
//! the page's text and its raster are each refused by the allowance's name.

#![expect(
    clippy::arithmetic_side_effects,
    reason = "test code: a fixture's object numbers are small sums"
)]

#[path = "../../../tools/conformance/test-support/counting_allocator.rs"]
mod counting_allocator;
#[path = "../../../tools/conformance/test-support/hostile_shapes.rs"]
mod hostile_shapes;

use std::time::Duration;

use pdf_vfs::worker::{InProcess, Query, Worker, WorkerError};

/// The file: page 1 places form 5, and forms 5 to 44 each place the next twice but the last.
fn forty_forms_that_set_a_colour() -> Vec<u8> {
    const LEVELS: usize = 40;
    let mut objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] \
           /Resources << /XObject << /F 5 0 R >> >> /Contents 4 0 R >>"
            .to_vec(),
        hostile_shapes::stream("", b"/F Do"),
    ];
    for level in 0..LEVELS {
        let (resources, content) = if level + 1 == LEVELS {
            ("<< >>".to_owned(), "/DeviceGray cs")
        } else {
            (
                format!("<< /XObject << /N {} 0 R >> >>", 6 + level),
                "/N Do /N Do",
            )
        };
        objects.push(hostile_shapes::stream(
            &format!("/Type /XObject /Subtype /Form /BBox [0 0 200 200] /Resources {resources}"),
            content.as_bytes(),
        ));
    }
    hostile_shapes::file(&objects, 1, "")
}

/// Thirty seconds of processor time and 64 MiB counted: a thousand placements take milliseconds.
fn bounds() -> hostile_shapes::Bounds {
    hostile_shapes::Bounds::new(Duration::from_secs(30), 64 << 20).counted_by(
        counting_allocator::count_from_here,
        counting_allocator::peak,
    )
}

#[test]
fn a_page_past_the_allowance_is_refused_by_name_for_its_text_and_its_raster() {
    let bytes = forty_forms_that_set_a_colour();
    let outcome = hostile_shapes::in_a_child(bounds(), move || {
        let worker = InProcess::new(
            pdf_transform::Source::new(bytes),
            pdf_transform::Policy::default(),
            pdf_transform::Budget {
                form_entries: Some(1_000),
                ..pdf_transform::Budget::default()
            },
            Some(1),
        );
        let refusal = pdf_model::FormEntryRefusal {
            allowance: 1_000,
            entries: 1_001,
        }
        .to_string();
        for question in [
            Query::PageText { page: 1 },
            Query::RenderPage { page: 1, dpi: 72 },
        ] {
            match worker.ask(&question) {
                Err(WorkerError::Declined { detail, .. }) => assert!(
                    detail.contains(&refusal),
                    "{question:?} is refused by the allowance's name: {detail}"
                ),
                other => panic!("{question:?} is refused by the allowance: {other:?}"),
            }
        }
    });
    println!(
        "allowance, mount: peak {:?} bytes, {:?}",
        outcome.peak, outcome.processor
    );
    outcome.assert_within_bounds();
}

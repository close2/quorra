//! A predicted stream's output is held once (review 2493's Y08, ADR 9128).
//!
//! `apply_predictor` built its rows in a `Vec` and handed the stream on as an `Arc<[u8]>`, and an
//! `Arc` keeps its counts in front of its bytes, so it cannot adopt a `Vec`'s allocation: the
//! conversion copied, and a stream at the chain's budget peaked at twice its decoded length. Each
//! test runs the predictor in a child under a counted memory bound of 1.25 times the output, which
//! the copy exceeds and the output alone does not.

#[path = "../../../tools/conformance/test-support/counting_allocator.rs"]
mod counting_allocator;
#[path = "../../../tools/conformance/test-support/hostile_shapes.rs"]
mod hostile_shapes;

use std::time::Duration;

use hostile_shapes::Bounds;

/// The row of one sample a pixel at eight bits: 4 095 bytes, so a PNG row and its tag are 4 KiB.
const COLUMNS: usize = 4095;
/// Rows enough for 64 MiB of predicted data.
const ROWS: usize = 1 << 14;

/// `output` bytes and a quarter more live at once, counted from the call, in ten seconds.
fn bounds(output: usize) -> Bounds {
    Bounds::new(Duration::from_secs(10), output.saturating_add(output / 4)).counted_by(
        counting_allocator::count_from_here,
        counting_allocator::peak,
    )
}

/// Runs `apply_predictor` over `data` in a child under [`bounds`] of `output`.
fn predicted_in_a_child(data: Vec<u8>, predictor: i64, output: usize) {
    let outcome = hostile_shapes::in_a_child(bounds(output), move || {
        let predicted = pdf_syntax::filter::apply_predictor(&data, predictor, 1, 8, COLUMNS);
        assert_eq!(predicted.map(|bytes| bytes.len()), Some(output));
    });
    println!(
        "predictor {predictor}: peak {:?} bytes of a {output}-byte output",
        outcome.peak
    );
    outcome.assert_within_bounds();
}

/// §7.4.4.4's PNG rows, each tagged `None`: 64 MiB out, held once.
#[test]
fn a_png_predicted_stream_is_held_once() {
    let data = vec![0u8; ROWS * (COLUMNS + 1)];
    predicted_in_a_child(data, 10, ROWS * COLUMNS);
}

/// §7.4.4.4's TIFF predictor 2 over the same rows untagged: 64 MiB out, held once.
#[test]
fn a_tiff_predicted_stream_is_held_once() {
    let data = vec![1u8; ROWS * COLUMNS];
    predicted_in_a_child(data, 2, ROWS * COLUMNS);
}

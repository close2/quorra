//! The hostile-shape harness of `tools/conformance/test-support/hostile_shapes.rs`, tested on what
//! it exists to catch: a planted stack overflow, a planted allocation, an allocation past its
//! ceiling, a body past its processor time and a panic — and the builders' four shapes, whose
//! small instances are the fuzz seeds `crates/pdf-syntax/tests/hostile/shape-*.pdf` (ADR 4325).
//!
//! An instrument whose clean answer has never been seen to turn is a sentence about the
//! instrument (trap 13), so each bound here is crossed on purpose and the harness must name it.
//!
//! **The seeds are held to the builders.** `fuzz/seeds.sh` copies every file of that directory
//! into the `document` target's corpus, so a builder that changes shape would leave the fuzzer on
//! the old one with nothing failing. `the_committed_seeds_are_the_builders_output` fails instead,
//! and `HOSTILE_SHAPES_WRITE_SEEDS=1 cargo test -p conformance --test hostile_shapes` rewrites
//! them.

#[path = "../test-support/counting_allocator.rs"]
mod counting_allocator;
#[path = "../test-support/hostile_shapes.rs"]
mod hostile_shapes;

use std::hint::black_box;
use std::path::{Path, PathBuf};
use std::time::Duration;

use hostile_shapes::{Bounds, Ended};

/// Bounds generous enough for every body here that is meant to pass, counted.
fn counted(memory: usize) -> Bounds {
    Bounds::new(Duration::from_secs(10), memory).counted_by(
        counting_allocator::count_from_here,
        counting_allocator::peak,
    )
}

/// Recurses `depth` times with a kilobyte of frame each, which the optimiser cannot fold away.
fn recurse(depth: u32) -> u64 {
    let frame = black_box([u8::try_from(depth % 251).unwrap_or(0); 1024]);
    if depth == 0 {
        return u64::from(frame[0]);
    }
    recurse(black_box(depth.saturating_sub(1))).wrapping_add(u64::from(frame[1023]))
}

/// A stack overflow kills the child, not the test binary, and the report says it was the stack.
#[test]
fn a_planted_stack_overflow_fails_its_test_alone() {
    let outcome = hostile_shapes::in_a_child(counted(1 << 30).with_stack(256 << 10), || {
        black_box(recurse(black_box(1_000_000)));
    });
    assert!(
        matches!(outcome.ended, Ended::Died(_)),
        "a million kilobyte frames on a 256 KiB stack must end the child: {outcome:?}"
    );
    assert!(
        outcome.stderr.contains("overflowed its stack"),
        "the child's standard error names the stack: {}",
        outcome.stderr
    );
    assert!(outcome.within_bounds().is_err());
}

/// …and the same recursion, shallow enough for the stack, returns within its bounds: the control.
#[test]
fn a_recursion_the_stack_holds_returns() {
    let outcome = hostile_shapes::in_a_child(counted(1 << 30).with_stack(256 << 10), || {
        black_box(recurse(black_box(16)));
    });
    outcome.assert_within_bounds();
}

/// A planted allocation of 64 MiB is in the peak, and a bound below it is reported as passed.
#[test]
fn a_planted_allocation_is_counted() {
    const PLANTED: usize = 64 << 20;
    let outcome = hostile_shapes::in_a_child(counted(1 << 30), || {
        let held = black_box(vec![1_u8; PLANTED]);
        drop(held);
    });
    outcome.assert_within_bounds();
    let peak = outcome.peak.expect("the binary counts");
    assert!(
        (PLANTED..PLANTED + (4 << 20)).contains(&peak),
        "the peak is the planted allocation and little else: {peak}"
    );

    let mut under = outcome.clone();
    under.bounds.memory = PLANTED / 2;
    let why = under
        .within_bounds()
        .expect_err("a peak past the bound fails");
    assert!(why.contains("bytes at once"), "{why}");
}

/// An allocation past the ceiling is refused in the child, which ends it, rather than reaching
/// the machine.
#[test]
fn an_allocation_past_the_ceiling_ends_the_child() {
    let outcome = hostile_shapes::in_a_child(counted(16 << 20), || {
        black_box(vec![1_u8; 64 << 20]);
    });
    assert!(
        matches!(outcome.ended, Ended::Died(_)),
        "64 MiB under a 16 MiB ceiling: {outcome:?}"
    );
    assert!(
        outcome.stderr.contains("memory allocation of"),
        "the child's standard error names the refused allocation: {}",
        outcome.stderr
    );
}

/// A body that spends more processor time than its bound is reported as having passed it.
#[test]
fn a_body_past_its_processor_time_is_named() {
    let bounds = Bounds::new(Duration::from_millis(50), 1 << 30).counted_by(
        counting_allocator::count_from_here,
        counting_allocator::peak,
    );
    // The body spins on the clock the harness measures, until it has spent five times the bound:
    // a wall-clock spin is scheduled less than its length on a loaded machine and can end under
    // the bound. Where the platform gives no processor time the harness reports none, the
    // assertion below is not reached, and the body returns at once.
    let outcome = hostile_shapes::in_a_child(bounds, || {
        let Some(started) = hostile_shapes::processor_time() else {
            return;
        };
        let mut spin = 0_u64;
        while hostile_shapes::processor_time()
            .is_some_and(|now| now.saturating_sub(started) < Duration::from_millis(250))
        {
            for _ in 0..10_000 {
                spin = black_box(spin.wrapping_add(1));
            }
        }
    });
    assert_eq!(outcome.ended, Ended::Returned);
    if outcome.processor.is_some() {
        let why = outcome
            .within_bounds()
            .expect_err("250 ms of processor time is past 50 ms");
        assert!(why.contains("processor time"), "{why}");
    }
}

/// A panic is the body's own, reported with its message.
#[test]
fn a_panic_is_reported_with_its_message() {
    let outcome = hostile_shapes::in_a_child(counted(1 << 30), || {
        std::panic::panic_any("planted, on purpose".to_owned());
    });
    assert_eq!(
        outcome.ended,
        Ended::Panicked("planted, on purpose".to_owned())
    );
}

/// The chain names each next object and stops; the graph's levels each name the whole level below.
#[test]
fn the_shapes_are_the_shapes_they_say() {
    let chain = hostile_shapes::chain(5, 3, |number, next| {
        format!("{number}->{next:?}").into_bytes()
    });
    assert_eq!(
        chain,
        [&b"5->Some(6)"[..], b"6->Some(7)", b"7->None"].map(<[u8]>::to_vec)
    );

    let dag = hostile_shapes::wide_dag(1, 3, 2, |number, next| {
        format!("{number}:{next:?}").into_bytes()
    });
    assert_eq!(
        dag,
        [
            &b"1:[3, 4]"[..],
            b"2:[3, 4]",
            b"3:[5, 6]",
            b"4:[5, 6]",
            b"5:[]",
            b"6:[]"
        ]
        .map(<[u8]>::to_vec)
    );

    assert_eq!(hostile_shapes::references(9, 3), "9 0 R 9 0 R 9 0 R");
    let declared = hostile_shapes::declared_without_data("/Type /ObjStm", "N", 1 << 40, b"0 0");
    assert_eq!(
        declared,
        b"<< /Type /ObjStm /N 1099511627776 /Length 3 >>\nstream\n0 0\nendstream"
    );
}

/// Every offset the cross-reference table states is its object's header.
#[test]
fn a_built_file_has_an_exact_table() {
    for (name, bytes) in seeds() {
        let text = String::from_utf8_lossy(&bytes);
        let xref = text.rfind("\nxref\n").expect("a table") + 1;
        let entries = text[xref..]
            .lines()
            .skip(3)
            .take_while(|line| line.ends_with(" n "));
        for (number, entry) in (1_usize..).zip(entries) {
            let offset: usize = entry[..10].parse().expect("ten digits");
            assert!(
                text[offset..].starts_with(&format!("{number} 0 obj\n")),
                "{name}: object {number}'s entry is not its header"
            );
        }
    }
}

/// The fuzz seeds on disk are what the builders write today.
#[test]
fn the_committed_seeds_are_the_builders_output() {
    let directory = seed_directory();
    let write = std::env::var_os("HOSTILE_SHAPES_WRITE_SEEDS").is_some();
    for (name, bytes) in seeds() {
        let path = directory.join(name);
        if write {
            std::fs::write(&path, &bytes).expect("the seed is written");
        }
        let held = std::fs::read(&path).unwrap_or_default();
        assert!(
            held == bytes,
            "{} is not the builders' output; rewrite it with HOSTILE_SHAPES_WRITE_SEEDS=1",
            path.display()
        );
        assert!(
            bytes.len() <= 4096,
            "{name} is longer than the `document` target's -max_len in CI"
        );
    }
}

/// Where the seeds live: beside the hostile files `fuzz/seeds.sh` copies into the `document`
/// target's corpus.
fn seed_directory() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../crates/pdf-syntax/tests/hostile")
}

/// One small instance of each shape, as a whole file, named.
fn seeds() -> Vec<(&'static str, Vec<u8>)> {
    let catalog = |extra: &str| format!("<< /Type /Catalog /Pages 2 0 R {extra} >>").into_bytes();
    let pages = b"<< /Type /Pages /Kids [] /Count 0 >>".to_vec();

    // Shape one: review 2490-N01's, each stream's `/Length` naming the next stream, which loading
    // it has to load first; the last names an integer.
    let mut chained = vec![catalog("/Chain 3 0 R"), pages.clone()];
    chained.extend(hostile_shapes::chain(3, 40, |_, next| match next {
        Some(next) => format!("<< /Length {next} 0 R >>\nstream\nab\nendstream").into_bytes(),
        None => b"2".to_vec(),
    }));

    // Shape two: a page tree four wide and four deep whose every node names the whole level below.
    let mut dag = vec![catalog("")];
    dag.push(b"<< /Type /Pages /Kids [3 0 R 4 0 R 5 0 R 6 0 R] /Count 256 >>".to_vec());
    dag.extend(hostile_shapes::wide_dag(3, 4, 4, |_, next| {
        if next.is_empty() {
            b"<< /Type /Page /MediaBox [0 0 1 1] >>".to_vec()
        } else {
            let kids: Vec<String> = next.iter().map(|kid| format!("{kid} 0 R")).collect();
            format!("<< /Type /Pages /Kids [{}] >>", kids.join(" ")).into_bytes()
        }
    }));

    // Shape three: one dictionary named three hundred times from one array.
    let named = vec![
        catalog(&format!("/Many [{}]", hostile_shapes::references(3, 300))),
        pages.clone(),
        b"<< /Shared (one value) >>".to_vec(),
    ];

    // Shape four: an object stream stating a hundred million objects over six bytes.
    let declared = vec![
        catalog("/Declared 3 0 R"),
        pages,
        hostile_shapes::declared_without_data("/Type /ObjStm /First 4", "N", 100_000_000, b"3 0 1"),
    ];

    vec![
        (
            "shape-chain-of-lengths.pdf",
            hostile_shapes::file(&chained, 1, ""),
        ),
        ("shape-wide-page-dag.pdf", hostile_shapes::file(&dag, 1, "")),
        (
            "shape-one-value-named-many-times.pdf",
            hostile_shapes::file(&named, 1, ""),
        ),
        (
            "shape-declared-count-without-data.pdf",
            hostile_shapes::file(&declared, 1, ""),
        ),
    ]
}

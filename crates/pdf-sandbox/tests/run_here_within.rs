//! [`pdf_sandbox::run_here_within`]: a caller's own decoder held to the in-process budget.
//!
//! One test, and a binary of its own, for `in_process_deadline.rs`'s reason: abandoned work is
//! counted process-wide, and the order inside the test is the argument (ADR 3289).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use pdf_sandbox::{SandboxError, in_process, run_here_within};

/// The budget of work that ends by itself: a guard against a run that never answers, which no load
/// reaches, so that the claim is the answer and not the time it came in (ADRs 5021, 7477).
const HANG_GUARD: Duration = Duration::from_mins(1);

#[test]
fn work_run_here_answers_spends_its_budget_or_says_it_ended_without_answering() {
    // Work that finishes answers with its value.
    assert_eq!(run_here_within(HANG_GUARD, None, || 41 + 1).ok(), Some(42));

    // Work that waits answers when what it waits on comes, and the caller's other work is asked for
    // while it waits. It waits on the caller's first look for other work, so the ask comes before
    // the answer by construction rather than because a sleep outlasted it (ADR 7477).
    let (release, released) = mpsc::channel::<()>();
    let mut asked = 0_u32;
    let mut meanwhile = || {
        asked = asked.saturating_add(1);
        let _ = release.send(());
        false
    };
    let waited = run_here_within(
        HANG_GUARD,
        Some(&mut meanwhile as &mut dyn FnMut() -> bool),
        move || released.recv().is_ok(),
    );
    assert_eq!(waited.ok(), Some(true));
    assert!(
        asked >= 1,
        "the waiting caller was asked for its other work"
    );

    // Work that spins spends its budget and is abandoned: the image's refusal, or under a load
    // that starves its thread the ceiling's, the machine's (ADR 3150).
    let stop = Arc::new(AtomicBool::new(false));
    let spinning = Arc::clone(&stop);
    let refused = run_here_within(Duration::from_millis(100), None, move || {
        let mut turns = 0_u64;
        while !spinning.load(Ordering::Relaxed) {
            turns = std::hint::black_box(turns.wrapping_add(1));
        }
        turns
    });
    assert!(
        matches!(
            refused,
            Err(SandboxError::Exhausted { .. } | SandboxError::Overran { .. })
        ),
        "{refused:?}"
    );
    assert_eq!(
        in_process::overran_still_running(),
        1,
        "abandoned, and counted"
    );
    stop.store(true, Ordering::Relaxed);
    let began = Instant::now();
    while in_process::overran_still_running() > 0 {
        assert!(
            began.elapsed() < Duration::from_secs(60),
            "the abandoned work returned its slot"
        );
        std::thread::sleep(Duration::from_millis(5));
    }

    // Work that panics ends its thread without an answer, and says so.
    let panicked = run_here_within(HANG_GUARD, None, || -> u8 { panic!("a decoder's defect") });
    assert!(
        matches!(panicked, Err(SandboxError::Malformed { .. })),
        "{panicked:?}"
    );
}

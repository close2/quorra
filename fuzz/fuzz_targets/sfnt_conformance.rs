//! Fuzzes `pdf_font::sfnt_conformance::judge`, the reader that holds a TrueType or OpenType program
//! to the sfnt format as the TrueType Reference Manual and the OpenType specification lay it out
//! (ADR 7429).
//!
//! The program is a stream in the document, so its bytes are as untrusted as any others, and the
//! reader follows every offset and count its directory, `loca`, `glyf` and `cmap` state. Beyond
//! never panicking — overflow checks stay on in this profile — four properties are under test,
//! under a budget of a hundred thousand units of work so an input stays fast:
//!
//! - **The verdict is a function of the bytes**: judged twice, the same departures come back.
//! - **The bound holds**: no more departures are listed than `MOST_DEPARTURES`, and the count is
//!   the list and the ones past it.
//! - **A departure is somewhere in the program**: every departure's byte is inside the program or
//!   at its end, where a structure the program runs out before is located.
//! - **A judgement past the budget says so**, and one that says so spent more than the budget.

#![no_main]

use libfuzzer_sys::fuzz_target;
use pdf_font::sfnt_conformance::{MOST_DEPARTURES, Reach, judge_within};

/// The budget here: a hundred thousand units keeps an input fast while still reaching `glyf`.
const FUZZ_BUDGET: u64 = 100_000;

fuzz_target!(|data: &[u8]| {
    let judged = judge_within(data, FUZZ_BUDGET);
    assert_eq!(judged, judge_within(data, FUZZ_BUDGET));
    assert!(judged.departures.len() <= MOST_DEPARTURES);
    assert_eq!(
        Some(judged.count()),
        judged.departures.len().checked_add(judged.beyond),
        "the count is the list and the ones past it"
    );
    assert!(
        judged
            .departures
            .iter()
            .all(|departure| departure.at <= data.len())
    );
    assert_eq!(judged.reach == Reach::PastBudget, judged.work > FUZZ_BUDGET);
    if let Some(cff) = &judged.cff {
        assert!(cff.end <= data.len());
    }
});

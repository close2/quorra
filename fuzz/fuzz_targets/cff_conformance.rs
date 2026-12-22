//! Fuzzes `pdf_font::cff::conformance::judge`, the reader that holds a bare CFF program to the
//! layout Adobe Technical Note #5176 gives it and to ISO 32000-2 §9.9's one font (ADR 7173).
//!
//! The program is a stream in the document, so its bytes are as untrusted as any others, and the
//! reader follows every offset the program states — INDEXes, DICTs, the charset, the encoding,
//! `FDSelect`, each Private DICT and its Local Subr INDEX. The first three bytes are
//! `cff_write.rs`'s request, which this target skips so the two share one seeder; the rest is the
//! program. Beyond never panicking — overflow checks stay on in this profile — three properties
//! are under test:
//!
//! - **The verdict is a function of the bytes**: judged twice, the same departures come back.
//! - **The bound holds**: no more departures are listed than `MOST_DEPARTURES`, and the count
//!   is the list and the ones past it.
//! - **A departure is somewhere in the program**: every departure's byte is inside the program or
//!   at its end, where a structure the program runs out before is located.
//!
//! The same program's Type 2 charstrings are then run under Technical Note #5177 (ADR 7317),
//! which follows every subroutine call a glyph makes, so a few bytes can ask for a great deal of
//! work. Under a budget of a hundred thousand numbers and operators, so an input stays fast, the
//! same three properties hold, and one more: **the work stays inside the budget**, and a judgement
//! that stopped short says so.

#![no_main]

use libfuzzer_sys::fuzz_target;
use pdf_font::cff::conformance::charstrings::{Reach, judge_within};
use pdf_font::cff::conformance::{MOST_DEPARTURES, judge, judge_within as layout_within};

/// The charstring run's budget here: enough for any small font, small enough to keep an input
/// fast.
const FUZZ_BUDGET: u64 = 100_000;

fuzz_target!(|data: &[u8]| {
    let Some(program) = data.get(3..) else {
        return;
    };
    let judged = judge(program);
    assert_eq!(
        judged,
        judge(program),
        "the verdict is a function of the bytes"
    );
    assert!(judged.departures.len() <= MOST_DEPARTURES);
    assert_eq!(
        Some(judged.count()),
        judged.departures.len().checked_add(judged.beyond),
        "the count is the list and the ones past it"
    );
    let within = layout_within(program, FUZZ_BUDGET);
    if within.past_budget {
        assert!(
            !within.conforms(),
            "what was not read is not known to conform"
        );
        assert!(
            within.count() <= judged.count() || judged.past_budget,
            "a reading stopped short finds no departure the whole one does not"
        );
    } else {
        assert_eq!(within.departures, judged.departures);
    }
    if judged.beyond > 0 {
        assert_eq!(judged.departures.len(), MOST_DEPARTURES);
    }
    for departure in &judged.departures {
        assert!(
            departure.at <= program.len(),
            "{departure} is past the program's {} bytes",
            program.len()
        );
    }

    let charstrings = judge_within(program, FUZZ_BUDGET);
    assert_eq!(
        charstrings,
        judge_within(program, FUZZ_BUDGET),
        "the charstrings' verdict is a function of the bytes"
    );
    assert!(charstrings.departures.len() <= MOST_DEPARTURES);
    assert!(
        charstrings.work <= FUZZ_BUDGET,
        "the work stays inside the budget"
    );
    if let Reach::PastBudget { judged, glyphs } = charstrings.reach {
        if glyphs == 0 {
            // Finding the charstrings passed the layout's own budget, before any was run.
            assert_eq!((judged, charstrings.work), (0, 0));
        } else {
            assert_eq!(charstrings.work, FUZZ_BUDGET);
            assert!(judged < glyphs, "a judgement past the budget stopped short");
        }
    }
    for departure in &charstrings.departures {
        assert!(
            departure.at <= program.len(),
            "{departure} is past the program's {} bytes",
            program.len()
        );
    }
});

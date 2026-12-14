//! Fuzzes `pdf_font::type1::conformance::judge`, the reader that holds a Type 1 program to the
//! structure the Adobe Type 1 Font Format gives it (ADR 7237).
//!
//! The program is a stream in the document, so its bytes are as untrusted as any others, and the
//! reader decrypts its encrypted portion, tokenises the decrypted text and follows every count a
//! charstring states. The first two bytes are `type1_write.rs`'s request, which this target reads
//! instead as the division: the first byte's low bit says whether the fixed-content portion is
//! included, and the second moves the end of the clear text from where its `eexec` puts it, so a
//! division the program does not agree with is fuzzed too. Beyond never panicking — overflow
//! checks stay on in this profile — three properties are under test:
//!
//! - **The verdict is a function of the bytes**: judged twice, the same departures come back.
//! - **The bound holds**: no more departures are listed than `MOST_DEPARTURES`, and the count is
//!   the list and the ones past it.
//! - **A departure is somewhere in the program**: every departure's byte is inside the program or
//!   at its end, where a portion the program runs out before is located.

#![no_main]

use libfuzzer_sys::fuzz_target;
use pdf_font::type1::conformance::{MOST_DEPARTURES, Portions, judge};

/// Where the clear text ends: after `eexec` and the white space after it, where the program names
/// one, as `/Length1` divides it.
fn clear_end(program: &[u8]) -> usize {
    let Some(at) = program.windows(5).position(|window| window == b"eexec") else {
        return program.len();
    };
    let at = at.saturating_add(5);
    let white = program
        .get(at..)
        .unwrap_or_default()
        .iter()
        .take_while(|byte| matches!(byte, b' ' | b'\t' | b'\r' | b'\n'))
        .count();
    at.saturating_add(white)
}

fuzz_target!(|data: &[u8]| {
    let [included, shift, program @ ..] = data else {
        return;
    };
    let clear = clear_end(program)
        .saturating_add(usize::from(*shift % 16))
        .saturating_sub(8)
        .min(program.len());
    // The fixed-content portion begins at the last run of zeros before the last `cleartomark`.
    let fixed = program
        .windows(11)
        .rposition(|window| window == b"cleartomark")
        .map_or(0, |mark| {
            let zeros = program
                .get(clear.min(mark)..mark)
                .unwrap_or_default()
                .iter()
                .rev()
                .take_while(|byte| matches!(byte, b'0' | b' ' | b'\t' | b'\r' | b'\n'))
                .count();
            program.len().saturating_sub(mark.saturating_sub(zeros))
        });
    let portions = Portions {
        clear,
        encrypted: program.len().saturating_sub(clear).saturating_sub(fixed),
        fixed_included: included & 1 == 1,
    };
    let judged = judge(program, portions);
    assert_eq!(
        judged,
        judge(program, portions),
        "the verdict is a function of the bytes"
    );
    assert!(judged.departures.len() <= MOST_DEPARTURES);
    assert_eq!(
        judged.count(),
        judged.departures.len() + judged.beyond,
        "the count is the list and the ones past it"
    );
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
});

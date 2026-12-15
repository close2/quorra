//! Fuzzes object parsing.
//!
//! Checks that parsing terminates and respects its resource bounds on arbitrary input.
//! Deeply nested and self-referential structures are the interesting cases: `[[[[...` must
//! hit the depth limit rather than the stack, and a truncated dictionary must be an error
//! rather than a hang.

#![no_main]

use libfuzzer_sys::fuzz_target;
use pdf_syntax::{Limits, Parser};

fuzz_target!(|data: &[u8]| {
    // `Limits::DEFAULT`, the limits every window opens with: a fuzzed configuration the product
    // never ships fuzzes neither the nesting nor the sizes it does (review 2366, Z05; ADR 7774).
    let limits = Limits::DEFAULT;

    let mut parser = Parser::with_limits(data, limits);
    let mut last = parser.position();

    // Parse repeatedly: a single object exercises only the first construct in the input.
    for _ in 0..64 {
        match parser.parse_object() {
            Ok(_) => {}
            Err(_) => break,
        }
        let now = parser.position();
        assert!(now > last, "the parser failed to advance at byte {last}");
        last = now;
    }
});

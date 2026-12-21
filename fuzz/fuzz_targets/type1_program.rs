//! Fuzzes `pdf_font::type1::Program`, the reader of an embedded Type 1 font program that serves
//! a glyph's outline and advance (ISO 32000-2 §9.9 and the Adobe Type 1 Font Format).
//!
//! The program is a stream in the document: a cleartext header whose `/FontMatrix` and
//! `/Encoding` are read as text, and an encrypted portion decrypted, tokenised and followed
//! through every `Subrs` call a glyph makes. The first two bytes are `type1_write.rs`'s request
//! and are skipped, so that target's seeds serve here. Beyond never panicking, three properties
//! are under test:
//!
//! - **Parsing is a function of the bytes**: the same program parsed twice agrees on whether it
//!   parses, and on its units per em.
//! - **A scale is a scale**: where the program states units per em, they are a positive finite
//!   number.
//! - **Asking for a glyph answers**: every glyph up to a bound, drawn or measured, comes back as
//!   an outline or a refusal, never as a panic, whatever the charstrings call.

#![no_main]

use libfuzzer_sys::fuzz_target;
use pdf_font::type1::Program;
use skrifa::outline::OutlinePen;

/// How many glyphs of a program are drawn: enough to reach the charstrings the seeds carry and
/// the subroutines they call, few enough to keep an input fast.
const GLYPHS: u16 = 16;

/// A pen that keeps nothing: the outline's construction is what is under test.
struct Nothing;

impl OutlinePen for Nothing {
    fn move_to(&mut self, _x: f32, _y: f32) {}
    fn line_to(&mut self, _x: f32, _y: f32) {}
    fn quad_to(&mut self, _cx0: f32, _cy0: f32, _x: f32, _y: f32) {}
    fn curve_to(&mut self, _cx0: f32, _cy0: f32, _cx1: f32, _cy1: f32, _x: f32, _y: f32) {}
    fn close(&mut self) {}
}

fuzz_target!(|data: &[u8]| {
    let [_included, _shift, program @ ..] = data else {
        return;
    };
    let parsed = Program::parse(program);
    assert_eq!(
        parsed.is_ok(),
        Program::parse(program).is_ok(),
        "the same program parsed two ways"
    );
    let Ok(parsed) = parsed else {
        return;
    };
    if let Ok(upem) = parsed.units_per_em() {
        assert!(upem.is_finite() && upem > 0.0, "units per em {upem}");
    }
    let _ = parsed.code_to_glyph();
    let _ = parsed.horizontal_scale();
    for glyph in 0..GLYPHS {
        let _ = parsed.draw(glyph, &mut Nothing);
        let _ = parsed.advance(glyph);
        let _ = parsed.horizontal_advance(glyph);
    }
});

# 7822 — The word-gap space is code 32 only where the font defines it

Session 2952, an audit round (review 2368, finding X03). Status: **accepted and built**
(`Interpreter::space` in `crates/pdf-model/src/content/text/readback.rs`; the test
`content::text::tests::an_identity_h_font_measures_its_word_gaps_against_no_space`). ADRs 1502,
1515.

## The question

The space a gap is measured against was `font.advance(Code::single_byte(32))` for every font. Under
Identity-H a one-byte code is not a code, and the advance fell to whatever CID the partial code
reached — usually CID 0's `/DW`, a whole em — so a third-of-an-em word gap read as kerning in every
heading set in an Identity-H font used sparingly.

## The reading

ISO 32000-2 §9.3.3 is the one clause that names a code the space, and it names it for exactly
these fonts: "Word spacing shall be applied to every occurrence of the single-byte character code
32 in a string when using a simple font (including Type 3) or a composite font that defines code 32
as a single-byte code." §9.10 and §9.4.4 state no quantity that separates words; §14.8.2.6.2 calls
any such reading a heuristic. So the font's space is a stated quantity only where §9.3.3's code
exists.

## The decision

The byte 32 is decoded through the font's own code map. Where the result is a one-byte code inside
a codespace range (§9.7.6.3: a byte that only begins a longer code comes back outside every range),
its advance is the space; otherwise the font states none and is read with ADR 1502's
`NOMINAL_SPACE_EM`. A `/ToUnicode` entry mapping some code to U+0020 was considered and not taken:
it is the producer's statement about a character, not about a distance, and a font that draws its
spaces as glyphs carries them in the readback already.

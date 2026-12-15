# 7757 — A CFF charstring of no bytes is written as a lone `endchar`

Session 2944. Status: **accepted**, built in `crates/pdf-font/src/cff_charstrings_followed.rs`
(`with_empty_charstrings_ended`, run first by `pdf_font::cff::with_charstrings_followed`), answered at
the converter by `crates/pdf-archive-convert/src/compact_layout.rs` under the rewrite
`compact-font-layout-followed`. Context: ADR 7317 (the judge), ADR 7726 (the restatements this
joins). Clauses: ISO 32000-2 §9.9 (Table 124); ISO 19005-2 section 6.2.11.2; ISO 19005-4 section
6.2.10.2. Adobe Technical Notes #5176 and #5177, whose notices grant no copying: paraphrased under
their section numbers (`doc/third-party-data.md`).

## The question

pdf.js `issue9278` embeds two CID-keyed CFF programs (`NotoSerifCJKjp-Regular` and `-Bold`), each of
65 535 glyphs, and most of their charstrings are zero bytes long: the producer's subsetter dropped
a glyph by emptying its `CharStrings` entry. The judge reports each as `ends without endchar`
(#5177 sections 3.1 and 4.2), and the converter refused the file at
`fonts/compact-font-programs-follow-their-format`. What does the note admit for such a glyph?

## What the notes say

- #5176 section 14: the `CharStrings` INDEX holds one charstring per glyph, read under the format
  `CharstringType` names (Type 2 here); the layout itself is not at fault, and its judge (ADR 7173)
  finds nothing.
- #5177 section 3.1 orders a charstring's parts and ends every one with `endchar`; section 4.2 says
  `endchar` must be its last operator, that a glyph with no path may be `endchar` preceded only by a
  width, that the width may be left to the Private DICT's `defaultWidthX`, and so that the smallest
  charstring the note admits is a single `endchar`.

A charstring of no bytes therefore departs, and what it states is exactly what the smallest legal
charstring states: no width operand, so `defaultWidthX`; no hint; no path.

## Decision

**Every charstring of no bytes is written as the one byte `endchar` (14).** Nothing a reader draws
changes: no segment, and the advance is the same `defaultWidthX` read from the same Private DICT
(`with_charstrings_followed`'s proof draws every glyph and reads every advance of both programs and
compares them). It invents no mark: the glyph stays a glyph with no path, now stated in the one form
the note gives it. No loss is recorded.

**It runs as one sweep before the judge, not as an answer to the judge's departures.** The judge
lists 64 departures a pass and the restatement makes at most 64 passes (ADR 7726), about 4 000
departures; `issue9278` has about 65 000 in each program. And the judge places an empty charstring's departure at
its end, which is the next glyph's first byte, so locating it by the byte would name the wrong
glyph. The sweep reads the INDEX's own ranges, so each empty glyph is found by its index.

## Considered and not taken

- **Refusing by name.** The note's own smallest charstring states the same glyph; refusing would
  keep a conforming answer out of the archive for a byte that adds no meaning.
- **Writing `endchar` only for the glyphs a page shows.** The row holds the whole program to the
  note, and a glyph left empty would still fail it.

## Consequences

`issue9278` converts to every profile, and its output passes veraPDF (PDF/A-2b, 0 failed rules).
The converter judges every program it writes, wherever it writes it (ADR 7725), so the sweep
reaches a program a font route writes again as well as the source's.

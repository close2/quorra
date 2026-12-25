# 10023 — A TrueType glyph that cannot be read is said not to be drawn

Status: accepted, 2026-12-24. Context: ISO 32000-2 §9.6.3; ISO/IEC 14496-22's `glyf` table; ADRs 2586 and 10003; finding 3279-L03.
Code: `crates/pdf-font/src/loading/drawing.rs`. Tests: `crates/pdf-font/src/sfnt_conformance_tests.rs`
(`a_composite_that_names_itself_is_refused_by_name`).

A glyph whose charstring cannot be evaluated draws nothing, and the page says so (ADR 2586). A TrueType glyph whose description
cannot be read, a composite that contains itself for one, drew nothing too. The page said so only where every code of the font drew
nothing (ADR 1411), and `LoadedFont::outline_refusal` never did: the outline reader answers both "no such glyph" and "not readable"
with nothing. A converted file could then lose a letter without a word.

**Decision.** Where the program holds `glyf` and `loca` and counts the glyph in `maxp`, no outline is a refusal, with its reason. It is
reported on the page, naming the composite that contains itself where that is the reason, and a font written from its outlines counts the glyph among those not drawn, at the loss
`unreadable-program` (ADR 10003). A glyph index past the program's count stays what it was, a code that reaches no glyph, and an
empty description stays an empty glyph.

# 10391 — A count is no word about a code the file says nothing of

Status: accepted, 2026-12-26. ISO 32000-2 §9.10.3. Code: `gathered` in `crates/pdf-archive-convert/src/to_unicode/by_code.rs`, `stands` in
`crates/pdf-archive-convert/src/redrawn/written.rs`. Test:
`archive/redrawn.rs::a_count_that_reaches_a_code_the_file_says_nothing_of_leaves_the_font_to_be_redrawn`. Amends ADR 10302; mends `3365-C03`.

## Context

A range of a `/ToUnicode` defines codes to the end of one byte, and this reader counts on past it where nothing else answers. For a code it shows by a name
it assumes, the count is not what it reads, and the file says nothing of the code. The map of a redrawn font was asked to keep the counts for such codes
too. The font then read as a character the source does not give it, the proof failed, and the font was left as it was: refused.

## Decision

A map gathered again keeps a count for the codes that are read by it, and for no other. Where a kept count still reaches a code the file says nothing of,
that code is U+FFFD, and the proof takes U+FFFD and no entry for the same answer.

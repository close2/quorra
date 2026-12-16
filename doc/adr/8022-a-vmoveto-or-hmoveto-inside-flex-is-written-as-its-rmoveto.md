# 8022 — A `vmoveto` or `hmoveto` inside a Flex sequence is written as the `rmoveto` it moves as

Session 2977. Status: **accepted and built** in `crates/pdf-font/src/type1_hints_restated.rs` (`Wanted::flex_moves`,
`HintsRestated::flex_moves`) and `crates/pdf-font/src/type1_followed.rs` (`wanted`), reached through
`pdf_font::type1::with_format_followed` and answered at the converter by `crates/pdf-archive-convert/src/type1_format.rs`
under the rewrite `type1-font-format-followed`. Context: ADRs 7325, 7445, 7837, 7910, 7973. Clauses: ISO 19005-2
section 6.2.11.2; ISO 19005-4 section 6.2.10.2; ISO 32000-2 §9.9 (Table 124); Adobe Type 1 Font Format (1990), sections
6.4, 8.3 and 8.4, cited by page and paraphrased (`doc/third-party-data.md`).

## The question

pdf.js's `issue2462` is refused on `fonts/type1-programs-follow-their-format` at `/Euro.taboldstyle`, which "runs
vmoveto inside a Flex sequence". Its runs read `1 callsubr 24 vmoveto 2 callsubr -1 -13 rmoveto 2 callsubr …`. Is the
departure a value of the producer's, or a form?

## What the text says

- Section 8.3 (pages 75 to 77) gives a Flex sequence as `Subrs` 1, then seven points each stated by an `rmoveto`
  followed by a call of `Subrs` 2, then `Subrs` 0 with the height control and the end point. The `OtherSubrs`
  procedures collect the current point after each move; what they read is the point, not the command that set it.
- Section 6.4 defines `dy vmoveto` as a relative move by `0 dy`, and `dx hmoveto` by `dx 0`: each is the short form
  of an `rmoveto`, which section 6.4 gives as the general relative move.
- Section 8.4 fixes `Subrs` 0 to 2 for a font using Flex, so a glyph's call of entry 1 opens the sequence and its call
  of entry 0 closes it.

## Decision

**Inside a Flex sequence a glyph's charstring states — from its literal call of `Subrs` 1 to its literal call of
`Subrs` 0 — each `dy vmoveto` is written `0 dy rmoveto` and each `dx hmoveto` `dx 0 rmoveto`.** The point each move
reaches is the one it reached; no operand changes and none is chosen; the command is the form the sequence is given in.
Each charstring keeps its `lenIV` random bytes, and only its own bytes and the count before `RD` change (section 2.4).
The program is judged again whole (structure and charstrings: the Flex curve's level ends, its extreme joining point,
its height against 20 units and `BlueShift`), and every glyph's name, advance and outline is drawn from both through
`pdf_font::type1::Program` at the program's own points (ADR 7837); any difference refuses.

Not restated, refused by name as before: such a move inside a `Subrs` entry (the sequence's bounds are a glyph's),
one not standing on one literal number, and every other command inside a sequence.

## Consequences

`issue2462` is restated on this row and judged again; what it stops on next is the record's.

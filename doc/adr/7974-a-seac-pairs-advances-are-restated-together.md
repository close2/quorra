# 7974 — A `seac` pair's advances are restated together

Session 2971. Status: **accepted and built** in `crates/pdf-font/src/type1_widths.rs` (`seac_bases`) and
`crates/pdf-archive-convert/src/fonts.rs` (`with_seac_partners`), on the metrics route of ADR 2685. Context: ADRs 2640,
2685, 7325, 7910. Clauses: ISO 19005-2 sections 6.2.11.2 and 6.2.11.5; ISO 19005-4 sections 6.2.10.2 and 6.2.10.5;
ISO 32000-2 §9.2.4 and §9.9; Adobe Type 1 Font Format (1990), section 6.4, cited by page and paraphrased.

## The question

Round 2963 left `bug1157493` stopping on `fonts/type1-programs-follow-their-format` at `/eacute`, "seac after an hsbw
or sbw other than its base glyph's". The source program states `74 600 hsbw` for both `/eacute` and `/e`: the departure
is not the producer's. Whose is it?

## What happens

Two Courier fonts share one program and each states `/Widths [600]` at code 0 alone, so every other code they show is
laid at the missing width. The metrics route restates the advances of the glyphs each font shows to the widths its
dictionary states, in a copy of its own where another font draws the program (ADR 2640). One font shows `/eacute` and
not `/e`: its copy writes `/eacute`'s advance and keeps `/e`'s, and section 6.4 (page 51) has the `hsbw` or `sbw`
beginning an accented glyph be the same as the one beginning its base glyph. The conversion wrote the departure.

## Decision

**Where the metrics route restates the advance of one glyph of a `seac` pair, the other glyph is given the same
advance when its font shows no code of it.** The other glyph's advance moves no mark of that font: §9.2.4 places every
shown glyph by the dictionary's width, the outline starts from the sidebearing, which is kept, and the font shows no code
of it. The pairs are read from the program by `pdf_font::type1::seac_bases`: a charstring that is its `hsbw` (or `sbw`)
and a `seac` alone, its `bchar` a `StandardEncoding` code naming a glyph the program holds.

Not restated: a pair whose two glyphs the font shows at different widths (the dictionary asks for two advances section
6.4 holds equal), a `seac` reached through a subroutine, or a font whose shown glyphs are read through twin codes. Each
keeps the departure, named by the row as before.

## Consequences

`bug1157493` passes the Type 1 row. It converts at both parts under the profiles that authorise
`model/restore-with-nothing-saved` (§8.4.2), and veraPDF passes both outputs; elsewhere it stops on
`conformance/adheres-to-the-base-standard`, which is not this row's.

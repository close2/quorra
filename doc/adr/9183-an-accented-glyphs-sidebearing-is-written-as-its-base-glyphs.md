# 9183 — An accented glyph's sidebearing is written as its base glyph's, the accent kept where it lands

Status: accepted and built. Session 3123. Context: ADRs 7445, 7974, 8023. Built in
`crates/pdf-font/src/type1_hints_restated.rs` (`seacs_restated`, `HintsRestated::seac_sidebearings`) and asked for by
`type1_followed.rs`'s `wanted`. Clauses: ISO 19005-2 section 6.2.11.2, ISO 19005-4 section 6.2.10.2, ISO 32000-2
§9.9, Adobe Type 1 Font Format (1990) section 6.4, pages 50 and 51, cited and paraphrased.

## Context

Section 6.4 has the `hsbw` (or `sbw`) that begins a glyph built by `seac` be the same as its base glyph's.
`issue845r.pdf`'s Helvetica-like program states `/Igrave` as `18 278 hsbw … seac` over `/I`'s `75 278 hsbw`, and
three more `I` and four `i` glyphs likewise: the judge names `Fault::SeacWidth`.

## Decision

**Where an accented glyph's charstring is its `hsbw` and its `seac` alone, its base glyph opens with `hsbw`, and the two
widths agree, the glyph's sidebearing is written as the base glyph's and `adx` raised by the difference.** The value
written is the one section 6.4 fixes. A reader places the base glyph by the base glyph's own `hsbw`, and the accent at
`adx` plus the accented glyph's sidebearing (`read-fonts` and FreeType alike): the sum is kept, so every point lands
where it landed, which the drawing of both programs proves.

**A width other than the base glyph's stays refused.** It is the glyph's own advance; writing either advance moves
one glyph's (ADR 7974 restates one only where the font shows no code of the other, on the metrics route).
`issue845r`'s `/fi` and `/fl` are built by `seac` from `/f` (333) on an advance of 574, and the file is refused there
by name.

## Consequences

No loss is named. `issue845r` stops at `/fi` instead of `/Igrave`.

# 8064 — A refused Type 3 font still advances by its widths

Session 2982. Status: **accepted**. Context: ADR 1094 (a refused outline font advances by its widths),
ADR 3019 (an uninvertible `/FontMatrix` refuses the font), review 2386 finding J02. Ledger: §9.4.4.

## What was wrong

A Type 3 font refused for `NoCharProcs` or `NoEncoding` left the text state's font `None`, so
`show_text` returned before the glyph loop and the text matrix did not move: every later show in the
text object, in any font, was drawn at the refused string's start. An outline font refused the same
way already advanced through `advance_through_a_refused_font`; Type 3 had no route there.

## The rule

§9.4.4: "After the glyph is painted, the text matrix shall be updated according to the glyph
displacement and any spacing parameters that apply", and Table 110's `/Widths` state the displacement
— "These widths shall be interpreted in glyph space as specified by FontMatrix". Neither needs a glyph
description or an encoding. `Type3Font::metrics_only` keeps the matrix and the widths with no
`/CharProcs` and no encoding; `Font::is_metrics_only` answers true for it, so `show_text` takes the
refused-font advance and the font's refusal is still reported, once, as before.

## The choice

A font with no `/FontMatrix`, or one with no inverse, keeps no advance: no glyph space is stated for
the widths to be read in, and guessing the common `0.001` is what `Type3Error::NoFontMatrix` declines.
Tests: `tests/type3_refused_advance.rs`.

# 8830 — The redaction's walk reads each font's codes once

Session 3079. Status: **accepted**, built in `crates/pdf-transform/src/redact/text.rs` (`remembered_font_codes`,
`FontKey`) and `Walk::fonts_read` and `Walk::scope` in `redact.rs` and `redact/frames.rs`. Answers review 2500's W15,
first half. Test: `redact::font_reading_tests`.

## Context

At every `Tf`, `font_codes` resolved the font and built its `Codes`. For a composite font that is
`pdf_font::composite_cmap`, which decodes and parses an embedded `CMap` (§9.7.5.2, §9.7.6.2). A Type 3 font goes through
`Type3Font::read`. A content stream that selects one font 20 000 times read it 20 000 times. The walk runs again for a
split form, and again in `verify`.

## Decision

A walk keeps a map from a font's identity to its `Codes`. A font written as a reference is identified by its object,
because §7.3.10 makes every reference to the object the same font. A font written directly in a resource dictionary is
the same font only while that dictionary is in force, so it is identified by the frame's resource scope: 0 for the page,
and a fresh number at each frame entered, put back when the frame is left. The name the content used is in both keys,
because the refusals and the Type 3 reading say it. A refusal is not remembered, because it refuses the page.

Counted by `Walk::font_readings`, for 20 000 selections: before 20 000 for a Type 1 font by reference, a Type 0 font with
an embedded `CMap`, and a font written in the resource dictionary; after 1 each. The redaction's output over the 947
pdf.js corpus files under 1 MiB is byte-identical before and after.

## Not done

The finding's second half: a Type 3 glyph with a zero `/FontBBox` still has its procedure interpreted at each occurrence
(`type3::measured_marks`). Seen while counting, and not measured further: the fixture whose font is written directly
in the resource dictionary takes 7 s where the one by reference takes 0.08 s. The walk read that font once either way,
so the time is spent outside it, probably in the interpretation the walk is checked against.

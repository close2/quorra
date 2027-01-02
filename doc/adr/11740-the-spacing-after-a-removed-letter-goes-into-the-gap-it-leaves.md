# 11740 — The spacing after a removed letter goes into the gap it leaves

Status: accepted and built. Session 3565. Clauses: ISO 32000-2 §9.4.4, §9.4.3, §9.3.2, §9.3.3, §12.5.6.23. Code: `crates/pdf-transform/src/redact/text.rs`.

## Context

A removal writes a number into a `TJ` array where letters stood, so that the next letter keeps its place. Where character or word spacing was in force it refused the page
instead. Producers justify lines with `Tc` and `Tw`: of a first look over forty documents of a web crawl, each marked in up to a dozen places, about half were
refused for this alone, and a person who marks a name in such a letter gets no file.

## Decision

§9.4.4 moves the pen by `((w0 − Tj/1000) × Tfs + Tc + Tw) × Th` after a letter, and by the number alone after a number. So the spacing that followed the removed letters is
known, and goes into the number: divided by `Tfs`, for the number is in thousandths of it, and without `Th`, which scales both alike. In a horizontal line the places the
interpreter gave the letters already hold the spacing between them, so what is added is the spacing after the last; in a vertical one the displacements are summed and every
spacing with them. `Tw` counts after a code 32 of one byte only (§9.3.3), by the font's own reading of its codes.

`"` is written out as the operators Table 107 makes it of: `Tw`, `Tc`, `T*` and a `TJ`. Both spacings stay in force after it, as they did.

## Consequences

The number has three decimal places, as before: a line of twelve-point type keeps its place to a hundred-thousandth of a point. The refusals that stay are those of ADR 9424,
text that clips, and of text at no size.

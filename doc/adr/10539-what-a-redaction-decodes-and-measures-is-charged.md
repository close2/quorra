# 10539 — What a redaction decodes and measures is charged to its bound

Status: accepted. Session 3399. Review 3398's C07 and C08. Clauses: ISO 32000-2 §8.9.5, §9.6.4, §12.5.6.23. Extends ADR 6056 and ADR 10454.
Code: `redact.rs`, `redact/images.rs`, `redact/placements.rs`.

## Context

`MAX_WALKED` bounds the content bytes that a removal walks. A short content stream could ask for much more: one picture decoded, cleared and
hashed at each of thousands of placements, or one long glyph measured at a new line width before each occurrence.

## Decision

1. **Reading a picture, testing its samples against the regions, and measuring a glyph are charged to the same bound**, sixteen samples to a
   byte, and for a glyph twice its description and 64 KiB.
2. **Placements that ask a picture to lose the same are cut once, and a picture is decoded once in a walk.**
3. **A page past the bound is refused by the bound's name, and nothing is written.**

## What it costs

The rates are reasoned from what the work is and were not measured. Ten 600 dpi A4 pictures under eight regions each are inside the bound.

# 10539 — What a redaction decodes and measures is charged to its bound

Status: accepted. Sessions 3399 and 3406. Review 3398's C07 and C08, review 3403's C05 and C07.
Clauses: ISO 32000-2 §8.9.5, §9.6.4, §12.5.6.23. Extends ADR 6056 and ADR 10454.
Code: `redact.rs`, `redact/images.rs`, `redact/inline.rs`, `redact/placements.rs`.

## Context

`MAX_WALKED` bounds the content bytes that a removal walks. A short content stream could ask for much more: one picture decoded, cleared and
hashed at each of thousands of placements, or one long glyph measured at a new line width before each occurrence.

## Decision

1. **Reading a picture, testing its samples against the regions, and measuring a glyph are charged to the same bound**, sixteen samples to a
   byte, and for a glyph twice its description and 64 KiB. An inline picture is charged as any other.
2. **Each region is tested against its own block of samples**, and not against the block that holds all of them. Two marks in opposite
   corners of a scan cost two marks.
3. **Placements that ask a picture to lose the same are cut once, and a picture is decoded once in a walk.**
4. **A page past the bound is refused by the bound's name, and nothing is written.**

## What a page may mark

The bound is 256 MiB, which is 4 Gi samples. So a page is limited by the area marked and not by the number of marks.

| scan at 600 dpi | samples | one reading of a grey scan | the marks may cover it |
|---|---|---|---|
| A4, 4961 by 7016 | 35 million | 2 MiB | 100 times over |
| A0, 19866 by 28087 | 558 million | 33 MiB | 6 times over |

A word at that resolution is about 600 by 120 samples. Three hundred of them are 22 million tests, less than 2 MiB.

## What it costs

The rates are reasoned from what the work is and were not measured. An A0 scan in colour has 1.6 GiB of samples and meets the ceiling on a
decoded stream before this one.

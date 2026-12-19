# 8741 — A writer's pass reads `glyf` at most once

Session 3068. Status: **accepted** and **built**. Context: ISO 32000-2 §9.9 Table 124 (`/FontFile2`),
§9.9.2 (subsets); ISO/IEC 14496-22's `loca` and `glyf` tables; review 2492 finding U11.
Code: `crates/pdf-font/src/embed.rs` (`GlyfReads`, `Face::closure`, `Face::rebuilt`,
`with_glyphs_emptied`).
Tests: `pdf-font` `embed::tests::a_subset_through_overlapping_loca_ranges_reads_glyf_once`,
`embed::tests::emptying_glyphs_through_overlapping_loca_ranges_reads_glyf_once`, and the control
`embed::tests::a_conforming_subset_reads_each_kept_glyph_once_a_pass`.

## Question

`Face::outline` hands back whatever range `loca` states, and the three passes of the TrueType writers
(the subset's closure, its rebuild, and `with_glyphs_emptied`) read one per glyph. A face whose every
other `loca` entry spans the whole `glyf` had each pass copy the table once per glyph it kept: 32 767
glyphs over a 64 KiB table is 2.1 GB, until the long `loca` offset fails at 4 GiB.

## Decision

ISO/IEC 14496-22 states `loca`'s offsets in ascending order and a glyph's data as running from its own
offset to the next glyph's. The glyphs of a conforming face therefore occupy disjoint ranges, and any
set of them reads at most `glyf`'s length. Each pass reads its outlines through a `GlyfReads` that starts
at that length and is charged with each entry. A pass that would read past the length must have read some
bytes twice, so it is refused as `Refusal::Malformed("loca")`. The bound is derived from the format
rather than chosen. A face whose ranges overlap but whose kept glyphs read no more than the table holds
is still written, as it was: the bound refuses the amplification, not the overlap.

Counts, on the review's shape (65 534 glyphs, a 64 KiB `glyf`, the even glyphs kept): 2.1 GB computed
before, 65 536 bytes counted after, refused. On the test's 2^9 glyphs over 4 KiB: the subset came back
`Ok` as a 1 050 932-byte program before, and reads 4 096 bytes and is refused after.

## Not done

Refusing every non-ascending `loca` in `Face::read`. That would also refuse a face whose descending
pair lies only in glyphs the subset does not keep, which the writers write today.

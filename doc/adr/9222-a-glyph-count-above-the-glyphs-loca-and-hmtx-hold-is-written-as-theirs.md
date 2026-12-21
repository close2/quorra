# 9222 — A glyph count above the glyphs `loca` and `hmtx` both hold is written as theirs

Status: accepted. Session 3128. Context: ADRs 7557, 7677, 8078. Clauses: ISO 19005-2 section 6.2.11.2, ISO 19005-4
section 6.2.10.2, ISO 32000-2 §9.9's Table 124; the `maxp`, `loca` and `hmtx` pages of the TrueType Reference
Manual's chapter 6 and of the OpenType specification, cited and paraphrased.

## The question

`bug868745.pdf` embeds an ArialMT subset whose `maxp` states 77 glyphs, while `loca` holds 68 entries — 67 glyphs —
and `hmtx` holds 67 pairs under a `numberOfHMetrics` of 67. The judge names `loca` short of the 78 entries the count
asks (both `loca` pages: one entry more than the glyph count). Is there a restatement that chooses nothing?

## The answer

The program states its glyph count three times. Both `loca` pages size the table from it; both `hmtx` pages size the
table from it and `numberOfHMetrics`. Here the two tables that hold the glyphs agree on 67, and `loca`'s last entry
is `glyf`'s length, so every byte of `glyf` lies in a glyph `loca` places: no table holds an outline, an advance or a
bearing for glyphs 67 to 76. Only `maxp` counts them. `numGlyphs` is written as 67, every other byte of the program
kept; the directory's checksums are summed again by ADR 7557's restatement, which runs on the counted program.

The condition is all of it, and each part is a reason:

- `loca` whole entries, the last `glyf`'s length — a `loca` stopping short of `glyf`'s end leaves bytes no entry
  places, which may be the glyphs `maxp` counts (`issue14618.pdf`: 1 082 glyphs placed in 129 220 of `glyf`'s
  129 512 bytes, and `hmtx` holding 4 451 metrics). That stays refused by the judge's departure.
- `hmtx` exactly as long as the lower count asks — an `hmtx` with metrics for more glyphs states them too.

## The proof

The counted program is compared with the source table by table, `maxp` byte for byte but for `numGlyphs`, which must
be lower; then every glyph of the source's count is drawn through `skrifa` from both, point for point. A glyph past
`loca`'s entries draws nothing from the source (`read-fonts` finds no range for it) and nothing from the counted
program (it is past the count), so the comparison covers them. The converted `bug868745` renders byte-equal to its
source at 150 dpi; veraPDF passes it at 2b and 4.

Code: `pdf-font`'s `sfnt_followed.rs` (`count_held`, `count_proved`, `NotFollowed::CountDraws`) and `as_read.rs`
(`sfnt_draws_alike_counted_down`); three tests in `sfnt_followed_tests.rs`.

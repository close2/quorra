# 2967 — XFA's rule leader drawn, and UAX #14 beyond Latin with combining marks

2026-12-16, `pdf-viewer-lane7`, branch `round-2967` on `main` `ca50e3993`. ADRs 7941 and 7942;
ADRs 7943 to 7948 and Q2468 are unused.

- **The rule leader** (pages 63–65, ADR 7941): `TextRun` gains `rule: Option<LeaderRule>`
  (`style`, `thickness` in points or `None`, `from_margin`). The room before the stop is one run
  holding no text, from where the text ends across the room on the line's baseline, in the font's
  colour ("the current text color"), so pagination and moves carry it as any run. `none` draws
  nothing, `double`, `groove` and `ridge` are solid. `pdf_model::xfa::generated` draws it as bars
  by ADR 1660's choices for the same leader in a field's rich text: centred on the baseline, an
  underline's thickness where none is stated, whole dash and dot cycles on the margin's grid.
  Both declines (plain and rich) are gone. No census document or chapter example states a rule:
  the fixtures are Example 2.17 with each `rule(…)` in place of `dots()`, and the host's bars.
- **UAX #14 beyond Latin** (page 56, ADR 7942): `text::classes` holds `LineBreak.txt` 18.0.0's
  classes and `EastAsianWidth.txt` 18.0.0's wide forms for Greek, Cyrillic, the combining marks'
  blocks, the CJK blocks and the South-East Asian scripts — 317 and 24 ranges, generated from the
  files and checked against them (162 632 code points, 0 disagreements). `LB1`: `SA` is `CM` for
  `Mn`/`Mc` and `AL` otherwise, `CJ` is `NS`. Taken: `LB9`, `LB10` (in classification; the
  emergency break keeps a mark on its base), `LB16`, `LB21`'s `× NS`, `LB23a`, and `LB19a`/`LB30`
  over the East Asian table. Tests are the annex's own examples, one per rule.
- **Census** (before on `main`, after on this branch): before equals 2965's final census, neither
  holds a UAX #14 or rule-leader line, and after equals before (the binary's path aside): no
  document's decision changed (generated: 3 in the corpora, before and after).
- **Not done**: the soft hyphen's displayed hyphen (UAX #14 section 5.4, XFA page 66's hyphenation
  mark); Hangul, Hebrew, Brahmic, emoji, `ZW`/`ZWJ`/`WJ`; the page-aligned leader.
  Ledger: no ISO 32000-2 clause touched, no row moved.

**Gates.** `final.sh` (`-p` xfa-form and its 32 reverse dependencies; fuzz; pdf-model's walks;
the census), one run: fmt 0, clippy 0, bins 0, Windows lint 0, nextest 0 (9621 of 9621; audit-diff:
0 failed, 0 expected), doc 101, conf 100, fuzz 0, corpus 0, raster_golden 0, drawn_while_read 0,
audit_diff 0, census 0; stamps equal. doc failed on an intra-doc link in a quote (`"[i]n"`,
`text.rs`), which also left the reverse dependencies undocumented; escaped (`\[i]`), the stages
a doc comment reaches were rerun on the final source: fmt 0, clippy (xfa-form) 0, doc (all 33) 0,
stamps equal. conf's one failure was this paragraph's placeholder; written, conf rerun: conf 0.

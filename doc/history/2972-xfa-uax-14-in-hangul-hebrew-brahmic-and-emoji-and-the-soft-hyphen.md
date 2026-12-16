# 2972 — XFA's lines broken by UAX #14 in Hangul, Hebrew, the Brahmic scripts and emoji, and the soft hyphen

2026-12-16, `pdf-viewer-lane7`, branch `round-2972` on `main` `ec768babf`. ADR 7981; ADRs 7982 to
7988 and Q2473 are unused.

- **The table** (ADR 7981): `text::classes` grows by the same script outside the tree to 99
  blocks — Hebrew and Alphabetic Presentation Forms, the Brahmic blocks (every block holding an
  `AK`, `AP`, `AS`, `VI` or `VF`, and Devanagari to Sinhala and Tibetan), Hangul, and the emoji
  blocks with the variation selectors and tags — 940 class ranges, 106 East Asian, 25 unassigned
  pictographic; checked against `LineBreak.txt`, `EastAsianWidth.txt` and `emoji-data.txt` 18.0.0:
  180 412 code points, 0 disagreements. The Hangul syllables are classed by their arithmetic,
  checked one by one. U+00AD, U+200B to U+200D, U+2060, U+FEFF and U+25CC are read by the match.
- **The rules**: `LB7`'s `× ZW`, `LB8`, `LB8a`, `LB9`/`LB10` with `ZWJ`, `LB11`, `HL` throughout,
  `LB21a`, `LB21b`, `LB23a`'s `EB`/`EM`, `LB26`, `LB27`, `LB28a`, `LB30a`, `LB30b`; only `LB20`
  (`CB`) is left. Tests are one per rule, by the annex's formulas.
- **The soft hyphen** is `HH` in 18.0.0 (the brief's `BA` is revision 56's). `text::shown` drops it
  from what is drawn and measured, and shows U+002D where the line breaks right after it (UAX #14
  section 5.4, XFA page 66's hyphenation mark; the character is a choice). Plain, tabbed and rich
  text; the rich mark is set in the soft hyphen's own run.
- **The page-aligned leader** (page 65) is left: it needs the node's page position, known after
  `layout::absolute`, and a carrier for the leader's pattern that `TextRun` and `Node` lack (ADR
  7981 says what). Its decline now cites page 65.
- **Census** (before: round 2967's final census, whose crates equal `main`'s; after: this branch):
  after equals before (the binary's path aside; 128 and 1 898 lines): neither holds a UAX #14 line,
  and no document's decision changed (generated: 3 in the corpora, before and after).
- Ledger: no ISO 32000-2 clause touched, no row moved. Owner audit files: none edited.

**Gates.** `final.sh` (`-p` xfa-form and its 32 reverse dependencies; fuzz; pdf-model's walks;
the census), one run: fmt 0, clippy 0, bins 0, Windows lint 0, nextest 0 (9636 of 9636; audit-diff:
0 failed, 0 expected), doc 0, conf 100, fuzz 0, corpus 0, raster_golden 0, drawn_while_read 0,
audit_diff 0, census 126; stamps equal. census could not execute its copied script (made
executable); conf's failures were this paragraph's placeholder and ADR 3477's census of a silent
default (`unwrap_or(false)` in `LB8a`, now a comparison with none). `rerun.sh` on the final source
reran the stages that line reaches: fmt 0, clippy (xfa-form) 0, Windows lint 0, nextest (xfa-form,
pdf-model: 4015 of 4015) 0, doc (xfa-form) 0, census 0 (equal to before), stamps equal; its conf
failed on this placeholder alone. Written, conf rerun: conf 0.

# 3123 — A Type 1 program's `lenIV`, `seac` sidebearing and nested zone restated; `Subrs` completed by `put` held

2026-12-21, `pdf-viewer-lane4`, `round-3123` off `round-3121` (b5294223e, on `main` 6d0ed4587), stacked. ADRs 9182 to
9186 (9187 to 9189 unused); no question.

- **The eight** `fonts/type1-programs-follow-their-format` refused under every profile, each judged whole and each
  restatement judged again (ADR 9186). Restated: `issue7769`'s `lenIV -1` written as section 5.12's 4, every charstring
  behind four zero bytes under section 7.3's encryption, its commands byte for byte (ADR 9182); `issue1905`'s
  `/BlueValues [0 0]` inside `/OtherBlues [-216 0]`, a zone aligning nothing the outer one does not align to the same
  flat edge, taken out (ADR 9184), after which ADR 8805's `BlueScale` asks `content-as-drawn`.
- **A judge correction** (ADR 9185): `issue18548_reduced`, a hybrid font (section 9.2), completes its `Subrs` with
  `noaccess put`, which section 2.4's `dup /Private … dict dup begin` makes a definition in the Private dictionary; the
  judge held no `Subrs` and named a call of entry 5 as unheld. The validator reads the same judge.
- **`seac`** (ADR 9183): an accented glyph's `hsbw` written with its base glyph's sidebearing, the value section 6.4
  fixes, and `adx` raised by the difference, so the accent lands where `read-fonts` and FreeType put it.
  `issue845r` passes `/Igrave` and its kin and stops at `/fi` and `/fl`, whose advance is not `/f`'s: refused.
- **Refused by name**: `issue2176` (a real `BlueShift`), `issue1453` (behind its `dotsection`, a Flex taller than
  `BlueShift`), `issue3207r` (Flex off its extreme), `issue14462_reduced` (charstrings with no `ND`, `Subrs` re-encoded
  as UTF-8, a PFB segment that holds none of its 532 bytes), `issue845r` (above).
- **Proof.** Each restatement draws every glyph's name, advance and outline from both programs. The converted
  `issue7769` and `issue18548_reduced` render byte-equal to their sources at 150 dpi; `issue1905` converts with an output
  intent that moves colours by a unit, so a copy of the source carrying only the restated programs was drawn: equal at
  150 and 300 dpi. veraPDF 2b passes the six outputs (two profiles each).
- **Corpus** (`archive_corpus` against round 3121's run on its base): pdf.js's Type 1 row 8 → 5 under every profile;
  converted +3 at each part of `as-if-printed`, `as-shown` and `state-every-loss` (921→924 and 934→937, 892→895 and
  905→908, 875→878 and 902→905), +2 under `no-data-loss`, where `issue1905` now asks `content-as-drawn` beside
  `issue17540`; `doc/corpora` and every other line unchanged.
- Code: `pdf-font`'s `type1_followed.rs`, `type1_hints_restated.rs`, `type1_conformance.rs`, `type1_glyphs_given.rs`
  (`Blob::name`); five tests in `type1_followed_tests.rs`. `pdf-archive-convert`'s `type1_format.rs` and `rewrite.rs`
  name the answers. `doc/pdfa-remedies.md` gains the row's entry, `doc/todo/66` a line. Ledger §9.9: five tests,
  implemented → implemented. Audit files: none. Teaching: the PDF/A walk's Stage 3 and The whole walk re-read whole
  (`rewrite.rs`'s sentence changed), nothing to correct; both stamped.
- Left: the sfnt (3) and CFF (2) sites, not started; `issue2176`'s and `issue1453`'s hint values, if the owner wants a
  hint threshold or an unpaired `dotsection` taken at a loss.

**Gates.** `final.sh` over `pdf-font` and its 32 reverse dependencies on `round-3121` (stacked, not brought to the moved
main), both stamps `bd56f21873424b47`: fmt, clippy, bins, windows 0; nextest 0 (10 443 of 10 443, 85 skipped); audit-diff
0 (failed 0, expected 0); doc, conformance (records left out), fuzz, gates bins 0; `pdf-model`'s corpus, raster_golden,
drawn_while_read 0; the validator's corpus 0; archive_corpus 0, its lines sorted equal to the walk above. Two `pdf-font`
module comments corrected after the run: fmt, clippy and rustdoc of `pdf-font` 0; `records` and the repair census alone: 0.

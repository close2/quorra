# 2905 — A Type 1 program's three-stem hints written as the zones they declare

Lane 4, `round-2905` from `main` at `c0f3a43f0`: the converter's answer for `fonts/type1-programs-follow-their-format`'s
charstring findings (round 2896's *Left* (1)). ADR 7445; ADRs 7446 to 7452 and Q2406 unused.

**The answer, class by class (ADR 7445).** `hstem3`/`vstem3` against section 6.4's restrictions (uneven
centres or widths, or beside the one-stem form): every such command of that direction in the program, `Subrs`
included, is written as the three `hstem`/`vstem` zones it declares by the producer's bytes, where the zones do
not overlap (page 54). Section 6.4 files them under *Hint Commands*, apart from path construction, so no
outline moves; what goes is the three-stem form's request that "the counters between them will all be
controlled": the new loss `counter-control-hint` (presentation; this viewer draws Type 1 unhinted, so the window
is unchanged). `as-shown` and `as-if-printed` take it as `discard`, `state-every-loss` as `append-statement` then
`discard` (the `cid-to-gid-map-present` precedent). Bytes after a glyph's `endchar` or `seac` (page 51) are
removed at no loss. Every other class (a `Subrs` entry ending in `endchar`, Flex without `OtherSubrs` or with
`hmoveto`, an odd `dotsection`, a `seac` `asb`, a feature taller than `BlueShift`, a missing `Subrs` entry) is
refused by name as `NotFollowed::Runs`, cause `the Type 1 program's format`, where before the program was
written unchanged and refused at the output's recheck. The restated program is judged again on both halves and
every glyph drawn from both programs; ADR 7373's judge is unchanged.

**Code.** `pdf-font`: `type1_hints_restated.rs` (new, `HintsRestated`), `with_format_followed`'s charstring half, `blobs`.
`pdf-archive-convert`: `Loss::CounterControlHint`, the row's decision, `CONDITIONAL`; the three profiles; remedies section 5; §9.9.

**Evidence.** The 36 files whose Type 1 charstrings depart under a conforming structure (round 2896's census),
`--to 2b` and `--to 4`, before (main's binary) and after: refused by this row, as-shown 34 and 35 → 15 and 15
(20 and 21 now convert), as-if-printed 34/35 → 15/15, state-every-loss 22/24 → 15/15 (9 convert; 12 stop on
other rows), refuse-any-loss 36/36 refused up front. Of the 15: `seac` `asb` 4, `endchar` in a `Subrs` entry
3, Flex without `OtherSubrs` 2, Flex too tall 1, Flex `vmoveto` 1, `dotsection` 1, `BlueScale` (structure) 2,
and `issue11477_reduced`, restated clean by `pdf-font` and still refused at the recheck (see *Left*). veraPDF
was not run on the outputs.

**Teaching and ledger.** Re-read whole and stamped: the PDF/A walk (Stages 1, 2) and the glyph walk (Stage 2). §9.9 stays `implemented`.

**Gates.** On the final source (stamp equal at start and end): fmt 1 (main's own
`crates/pdf-archive/src/table/fonts.rs:1241`), clippy 0, bins 0, Windows lint 0, nextest 0 (9776 passed, 85 skipped;
audit-diff failed 0, expected 0), doc 0, fuzz 0, pdf-archive corpus 0, archive_corpus 0, pdf-model corpus 0, raster_golden
0, drawn_while_read 0, conformance 100 (the placeholder); conformance alone rerun on the filled record: 0.

**Left, in order.** (1) `issue11477_reduced`: another font route rewrites its program after the restatement and writes it
unrestated, so the recheck refuses it; the route is to be found. (2) The CFF row's six pdf.js files (round 2889's *Left*),
the same treatment, not started. (3) The refused classes above, if the owner wants any taken at a loss.

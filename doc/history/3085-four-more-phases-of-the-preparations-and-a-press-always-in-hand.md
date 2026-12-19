# 3085 — Four more phases of the preparations, and a press always in hand

2026-12-19, `pdf-viewer-lane3`, branch `round-3085` on `main` `e1088cbbd` (3084's merge). ADRs 8878
and 8879 (8880 to 8885 unused); no question. Lane 3.

- **`prepare.rs::of`, the four cuts todo 74 section 16 named** (ADR 8879), each a phase on the one
  `Reads`, which is now built once the survey is out of `Surveyed`: `FormReads` (the reference
  XObjects, `/NeedAppearances`, `/XFA`), `HistoryReads` (the history cut, the information rows, the
  parent tree), `FontRestatements` (the identity `CIDToGIDMap`, the font maps) and `LastReads` (the
  structure fence, the actions, the external data, the actual texts). No preparation that takes a
  number from `Spare` moves; two reads that take none each move past one that does (the reference
  XObjects past the transcodes, the actual texts ahead of the boundaries). `Prepared::of` goes from
  1 030 lines to 900 and keeps its `too_many_lines` expectation; section 16 now says what is left and
  why a further cut is a different argument.
- **`cmyk_by_supply`** (ADR 8878): dead, not meant. The term asked whether a press was in hand, which
  could be false until ADR 4065 made the stand-in unconditional at both parts; since then
  `assumed_press` is always `Some`. The term, the `Option`, `supplied_cmyk::prepare`'s `(None, None)`
  arm and its unreachable `NO_PRESS_SUPPLIED` sentence are removed, and two comments that still
  described the old condition are corrected. No test can fail before: no input tells the two apart.
- **Proved**: `quorra-transform archive` from `main`'s `prepare.rs` and `supplied_cmyk.rs` and from
  the change, each arm in its own directory with its own `quorra-transform-worker` (the two differ),
  over the 38 pdf.js files to 2b and 4 and the veraPDF `PDF_A-2b` (986) and `PDF_A-4` (487)
  directories: 1 549 conversions, 1 165 written and 384 refused with exit 4 in each arm; 2 714
  outputs and messages identical once dates and identifiers are masked, the 74 raw differences the
  same 74 as two runs of the change's build. Callgrind of `convert` in process, five runs an arm
  interleaved: median 654 489 535 to 654 445 439 (−0.007%, spreads 0.010% and 0.022%).
- **Ledger**: no row moves; the 12 rows naming `prepare.rs` and the one naming `supplied_cmyk.rs`
  cite the files. **Teaching**: the PDF/A walk's whole walk and stages 2, 3 and 5 re-read whole;
  stage 2's step 3 names the four phases and ADR 8879, stage 3's supplied press says the stand-in
  holds at both parts (ADRs 4065, 2747, 8878); the whole walk and stage 5 unchanged; all stamped.
- The `archive_corpus` walk (tier 3) was not run: the merge runs it, and the conversions above cover
  the same veraPDF directories through the binary.

**Gates.** `final.sh` on the final source over `pdf-archive-convert` and its 14 reverse dependencies:
fmt 0, clippy 0, bins 0, Windows lint 0, nextest 0 (3 751 of 3 751; audit-diff failed 0, expected 0),
rustdoc 0, conformance 0 without `records` (560 of 560), fuzz 0; the two stamps are equal. Then
`records` alone, on this paragraph: exit 0.

# 3131 — A show's readback helpers are inlined again, and Type 3 inside Type 3 did not slow down

2026-12-21, `pdf-viewer-lane7`, branch `round-3131` on `main` `04b25a283`. ADR 9246 (9247 to 9253
unused); no question. Lane 7, the perf lane.

- **The three counted rows** (`frame_kinstructions` of `PDF20_AN001-BPC`, `xfa_filled_imm1344e`,
  `opt_demo`): the gate logs held them in band through round 3044's merge check (`be54f9c13`) and
  out of it by round 3105's. Release builds of both ends, first frames counted by the walk's own
  callgrind command and diffed by function: every row's +33 to +40 thousand is five helpers of
  `show_text` (`place_in_text_layer`, `read_back`, `separate_text`, `space`, `append_reversed`) no
  longer folded into it. `88afcb2e6` (round 3064, ADR 8709) gave each a second caller, the refused
  font's readback. Fixed, not banded: `#[inline(always)]` on the five, each under an `expect` with
  the measured reason, as ADRs 1317 and 1861 did for the same cause. Counted on main with the fix:
  9951.9, 3259.3, 2913.2 against ceilings of 9962, 3260 and 2918 (ADR 9246 has the table and what
  remains). No band moves; no Q2631.
- **Type 3 inside Type 3** (`ContentStreamNoCycleType3insideType3` page 1): five alternations of
  one walk child each of `6d0ed4587` and `6c8c7b458`, release, unpinned as the walk starts them on
  this machine, under the walk lock, load 52 to 280. `turn` medians 4090 and 3651 ms (fastest 3323
  and 3286), `step` 1259 and 1179 (1013 and 1048), `seventh` 4274 and 3569; whole-process
  instructions 1091 to 1093 billion in both arms. Ninety-seven parts in a hundred of each turn are the
  scene's encoding, which none of 3105 to 3107 touches. Train E's 4063 against 3262 ms was the load:
  main is not slower, nothing is bisected and nothing changed.
- **Teaching**: re-read whole the glyph walk's whole walk and stages 1, 3 and 4, the text walk's
  whole walk and stages 1 and 2, and the page walk's stage 3, after `show.rs` and `readback.rs`
  gained the attribute and a paragraph of documentation; none names inlining, every name stands,
  nothing changed; all eight stamped on the tree brought to `main`.
- **Ledger**: no clause changed; no row moved.

**Gates.** `final.sh` on the final source, brought to `main` `04b25a283`, over `pdf-model` and the
32 crates above it: fmt 0, clippy 0, bins 0, Windows lint 0, nextest 0 (10 173 of 10 173; audit-diff
failed 0, expected 0), rustdoc 0, conformance 0 without `records`, and `pdf-model`'s corpus 0,
raster_golden 0 and drawn_while_read 0 under `--profile gates`; programs 0. The launch walk 101: the
three rows above read 9952.9, 3259.3 and 2913.1, in band, and ISO 32000-2's row failed
`open_kinstructions` 19038.3 above 18878 and two allocation floors (`peak_anon_mib` 13.45,
`open_heap_mib` 1.58). That is `main`'s: its open counted 18701.7 at `6c8c7b458` without this change
and 18701.8 with it, and the move lies in `6c8c7b458..04b25a283`, unbisected. The turn walk 101,
NOT JUDGED: no child of any row was fit at a load of 74 to 128. The two stamps share the commit and
differ by this record, whose Type 3 paragraph was written during the run; then `records` alone,
exit 0.

# 3084 — The merge scripts read a here-string, and two more phases of the preparations stand where they did

2026-12-19, `pdf-viewer-lane3`, branch `round-3084` on `main` `4ef484e07` (3081's merge). ADRs 8870
and 8871 (8872 to 8877 unused); no question. Lane 3.

- **The pipefail sites** (ADR 8870, ADR 8846's "found, not changed"): all four changed to
  `grep -q … <<< "$value"` — `tools/batch.sh`'s zero-test check and slow-entry check in `run`, its
  check for a staged scratch path, and `tools/state.sh`'s `section_hosts` event lookup. None could be
  argued safe: `strace` shows bash's `printf '%s\n'` writing a line a call even for a three-line
  value, so a match before the last line can meet SIGPIPE under load, whatever the length.
  `state.sh`'s `head -1 … | grep -q` (one write) is left, and said why. Reproduction per site, the
  old line against the new over 200 000 bytes matched on the first line: 20 of 20 misjudged by the
  pipe at each, 0 of 20 by the here-string. `tools/state.sh hosts` byte-identical before and after;
  `batch.sh` has no self-test of these lines.
- **`prepare.rs::of`, two more phases** (ADR 8871), where they stood, so no preparation moves:
  `NamedLosses` (the history entries named before the packet, with `transfers`, `undecodable`,
  `ascii_data`) and `SettledRepairs` (the damaged-data answer, the reals walked and settled against
  the other repairs' streams, the answer settled), both borrowing one `Reads`. Nothing that takes a
  number from `Spare` is touched. `Prepared::of` goes from 1 158 lines to 1 030 and keeps its
  `too_many_lines` expectation. Todo 74 section 16 names the next cuts.
- **Proved**: `quorra-transform archive` from `main`'s `prepare.rs` and from the change, each arm
  copied into its own directory with its own `quorra-transform-worker` (the two differ), over the 38
  pdf.js files to 2b and 4 and the veraPDF `PDF_A-2b` (986) and `PDF_A-4` (487) directories: 1 549
  conversions, 1 165 written and 384 refused with exit 4 in each arm; 2 714 outputs and messages
  identical once dates and identifiers are masked, the 74 raw differences the same 74 as two runs
  of the change's build. Callgrind of `convert` in process, five runs an arm interleaved: median
  651 487 851 to 651 479 642 (−0.001%, spreads 0.027% and 0.012%).
- **Ledger**: no row moves; the 14 rows naming `prepare.rs` cite the file. **Teaching**: the PDF/A
  walk's whole walk and stages 2, 3 and 5 re-read whole; stage 2's step 3 names the two phases and
  its note ADR 8871; the rest unchanged; stamped.
- The `archive_corpus` walk (tier 3) was not run: the merge runs it, and the conversions above cover
  the same veraPDF directories through the binary.

**Gates.** `final.sh` on the final source over `pdf-archive-convert` and its 14 reverse dependencies:
fmt 0, clippy 0, bins 0, Windows lint 0, nextest 0 (3 751 of 3 751; audit-diff failed 0, expected 0),
rustdoc 0, fuzz 0, conformance 100 (this paragraph's placeholder, and `evidence` reading a scratch
prefix in backticks as a path outside the tree, reworded here and in ADR 8870; 561 of 563); the two
stamps are equal. Then conformance alone, rerun on the reworded record: exit 0 (563 of 563).

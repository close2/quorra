# 3081 — The annotations are read together, a self-test reads a here-string, and two Miri tests shrink

2026-12-19, `pdf-viewer-lane3`, branch `round-3081` on `main` `94fd617fc` (3078's merge). ADRs 8846
to 8848 (8849 to 8853 unused); no question. Lane 3.

- **`prepare.rs::of`, a ninth phase** (ADR 8847): `AnnotationReads` — the forbidden, hidden and
  flagless annotations, the extra appearance and automatic states, the embedded files (with
  `as_pages`), the relocation by default and the held clips — none takes a `Spare` number, so all
  eight are prepared straight after `PacketEdits`, ahead of the shipped CMaps and the transcodes.
  `Prepared::of` goes from 1 208 lines to 1 157. Todo 74 section 16 names the phase.
- **Proved**: `quorra-transform archive` from `main`'s `prepare.rs` and from the change, each arm in
  its own directory with its own worker, over 38 pdf.js files to 2b and 4 and veraPDF's `PDF_A-2b`
  and `PDF_A-4`: 1 549 conversions, 1 165 written, 384 exit 4 in each arm; all 2 714 outputs and
  messages identical once masked, the 74 raw differences the same 74 as two runs of one build.
  Callgrind in process, five runs an arm: median 651 348 822 to 651 372 012 (+0.004%, spread 0.016%).
- **`the_waiters_self_test_holds`** (ADR 8846): `check` piped `printf` into `grep -q` under
  `pipefail`; `printf` writes a line a call, `grep -q` leaves at its first match, and the writer's
  next line took SIGPIPE (141). Reproduced 2 in 400 with the writer on a core under a hundred busy
  loops; deterministically, 20 in 20 with an output past a pipe's buffer. A here-string: 0 in 20.
  The same construction is in `tools/batch.sh` (three) and `tools/state.sh` (one): found, not
  changed, outside this round's files.
- **Two Miri tests** (ADR 8848), each held to mutants of the code it tests, every one failing it at
  the new figure: the uniform run draws a colour that holds, lengths below 12 at 100 draws (was 40
  at 200; four mutants, the non-finite channel caught 14 times in 8 000 before), Miri 15 min in CI
  to 55 s here; the column sums on 47 by 41 by two, three and fifteen by twenty (was 151 by 129;
  three mutants), 9.5 min in CI to 67 s here. The divided test's Miri paragraph, attached above
  the column-sums test's comment, is its own again. No ceiling raised, no test ignored.
- **Ledger**: no row moves; the 14 rows naming `prepare.rs` cite the file. **Teaching**: the PDF/A
  walk's whole walk and stages 2, 3 and 5 re-read whole; stage 2's step 3 names `AnnotationReads`
  and its note ADR 8847; the rest unchanged; stamped.

**Gates.** `final.sh` on the final source over `pdf-render`, `pdf-archive-convert` and their 41 other
reverse dependencies: fmt 0, clippy 0, bins 0, Windows lint 0, nextest 0 (12 791 of 12 791; audit-diff
0, failed 0, expected 0), rustdoc 0, conformance 100 (this paragraph's placeholder alone; 562 of 563);
the two stamps are equal. Then conformance alone, rerun on this paragraph: exit 0 (563 of 563).

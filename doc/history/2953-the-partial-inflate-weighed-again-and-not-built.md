# 2953 — The partial inflate of a cross-reference stream is weighed again, and not built

2026-12-16, `pdf-viewer-lane3`, branch `round-2953` on `main` `97a648919`. ADR 7829, with an amendment line at
the top of ADR 7702, which is otherwise unchanged (7830 to 7836 unused); no Q. A perf round: `doc/todo/42` item 1.

- **Re-derived** (`callgrind_open`, release with line tables, one open on disk, all 50 documents in `doc/` and
  the launch set's three pdf.js rows; page one's furthest record from a probe on `entry`, removed). The launch
  set: ISO 32000-2 16.19 M, its stream 15.59 M, page one at record 109 150 of 110 219; WTPDF 1.04 / 0.53 M,
  2 973 of 2 985; AN001-BPC 0.59 / 0.08 M, 184 of 185; `bug1815476` 0.75 / 0.06 M; `xfa_filled_imm1344e`
  and `opt_demo` decode no stream. Early records only in ITU-T H.264 (72.00 / 42.89 M, record 5 of 114 669,
  a Word hybrid's `/XRefStm`), X.690 (2.90 / 0.61 M, 5 of 3 605) and ISO TS 32004, 32001, 32003 (0.13 to
  0.34 M); the other 28 stream documents at 96 % or more.
- **Not built** (ADR 7829): at most 0.15 M on the launch set, up to 42.9 M on H.264, whose classic table is
  still read whole at open. A decode stopped at page one's records cannot know the stream passes
  `Limits::max_stream_len`, which refuses the section today, so the bound could not be kept exact; the
  damage, `lost`, `unread` and retained-bytes answers would leave the open too. `doc/todo/42` says so.
- **Held `turn_path` rows by symbol: not read, because the held pair no longer applies.** `round-2834-2841-held`
  (`0b5cd5024`, `7679b8109`) conflicts with `main` in `raster-gpu`'s `pipeline.rs` (`git merge-tree`; a patch
  of the pair rejected 7 of 7 hunks there and one each in `function.rs`, `tests.rs`, `warm.rs`), against
  `bd7a39062`'s lazy pipelines compiled after page one. Its counts can only be read after a rebase that decides
  how the slots meet that compile, and a read at the pair's old base would not decide a merge onto this `main`.
  `main`'s child on both rows printed its `measured` line (it needs `PDFVIEWER_TURN_CALIBRATION`).
- **Launch walk** (`final.sh`, clocks on, this source): 6 documents, 49 figures banded, 0 outside, 0 not judged.
- **Ledger**: §7.5.8 and §7.5.8.4 `implemented` before and after; no code changed, no stage re-read or stamped.
- **Left**: the held pair rebased onto `bd7a39062` by its rounds' lane, then ISO p101 and `issue19802` read by
  symbol (callgrind of the turn child, `main` against the rebase); the partial inflate, on ADR 7829's trigger.

**Gates.** `final.sh` over `-p pdf-syntax` (no crate changed; it is the crate this round owns), one run, start and end
stamps equal: fmt 0, clippy 0, worker bins 0, Windows lint 0, nextest 0 (556 passed, 1 skipped; audit-diff 0 failed,
0 expected), rustdoc 0, programs 0, launch_path 0. turn_path **101**: 36 figures banded, 9 judged, 3 outside, all
`ContentStreamNoCycleType3insideType3.pdf` p1 (turn 3835.17, seventh 3333.12, step 1638.85 ms, against 2967.60, 3039.50,
1083.90), judged in the one child under the load ceiling (31.40 of 32) with the device at 300 MHz for 84 % of its readings,
on a source whose code is `main`'s: no band moved. conformance 100, on this record's placeholder Gates paragraph only;
rerun alone on the record as it stands: 0.

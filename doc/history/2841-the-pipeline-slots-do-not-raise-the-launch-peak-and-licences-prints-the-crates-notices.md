# 2841 — The pipeline slots do not raise the launch peak, and `--licences` prints the crates' notices

2026-12-12, `pdf-viewer-lane7`, branch `round-2841` on `round-2834` (`54daa0cdb`). ADRs 6933 and
6934. ADRs 6935 to 6940 and Q2342 are unused.

- **Round 2834's launch miss** (ADR 6933). Its proposed cure was built: one driver compile at a time,
  a lock around each `create_render_pipeline` that lookups, layouts and built pipelines never take,
  with its test changed so the third ask waits. Three release builds of `launch_path` were made,
  differing only in the four pipeline files: base, 2834, and the cure. The gate's own children ran
  straight from each build on `PDF20_AN001-BPC.pdf`, six blocks with the arm order rotated, nine memory
  and nine first-page children per arm per block. That is 54 of each per arm, under `walk.lock`, at
  loads of 24 to 75. Median `peak_anon_mib`: base 6.027, 2834 6.006, cure 6.229. Block medians of nine:
  5.48 to 6.16, 5.73 to 6.41, and 5.74 to 6.73. Median first page: 156.0, 154.0 and 140.3 ms. No pair
  of arms separates, at P 0.44 to 0.64 that a child of one reads above a child of the other.
- **Kept**: round 2834's slots as they are. The cure did not lower the peak, and it would make a frame's
  own compile wait for the warm-up thread's compile (principle 2), so it is not in the tree; ADR
  6933 describes it. No band moves, because base's readings stayed under 6.5 (ADR 6766). Round 2834
  can merge.
- **`quorra --licences`** (ADR 6934, review 2364 D06's first test). It prints `NOTICE`, then the
  `THIRD-PARTY-NOTICES` file beside the executable, verbatim. Without that file it fails, names the
  path on standard error, and says how to write it. The file is read at run time rather than compiled
  in, because `tools/third-party-notices.py` writes it per target when an archive is packaged, after the
  build. `crates/viewer-ui/tests/notices.rs` hard-links the built program into a directory of its own,
  once with a planted file and once without.
- **Left**: the generated-shader maps' per-key slots (round 2834's item 3), and a quiet retake of this
  row's band.

**Gates.** One run of `final.sh` (stamps `057d92caf3450a39` before, `f9e70f14d01767ea` after, the
difference being this record, ADR 6933 and the stamp alone): fmt 0, clippy 0, bins 0, windows 0,
nextest 0 (5092 of 5092), audit-diff 0 (0 failures against 0 expected), doc 0, fuzz 0, launch_path 0
(`PDF20_AN001-BPC.pdf` `peak_anon_mib` 6.297), corpus 0, raster_golden 0, drawn_while_read 0, notices
0. conf 100 on three tests, re-run after the fixes as 0: this unfilled paragraph, two scratch paths
named in ADR 6933 and here, and Stage 7 of `how-a-page-lands-on-the-screen.md` unstamped after
`quorra.rs` changed (re-read; it holds, and it is stamped). turn_path 101 at a load near 100: ISO page
101's turn 42.92 and step 7.50, and `issue19802.pdf`'s step 4.96. No drawing code changed here, and
page 101's step is ADR 6766's miss at load.

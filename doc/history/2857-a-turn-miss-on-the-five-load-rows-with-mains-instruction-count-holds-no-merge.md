# 2857 — A turn miss on the five load rows, with `main`'s instruction count, holds no merge

2026-12-12, `pdf-viewer-lane6`, branch `round-2857`: rounds 2834 (`68c5a03ee`) and 2841 (`8170bc076`), held on old `main`
`b2a03db82`, rebased onto `main` `c77eaffe7` with no conflict and again onto `7e03e0248` at the end, and this round's work on top. ADR 7061. ADRs 7062 to 7068 are unused; Q2358 is filed.

- **The standing ADR** (ADR 7061, the owner's rule of 2026-12-12). A `turn_path` miss on Type 3 tiling's three rows, ISO p101's
  step, `issue19802`'s step or Plans, read at a load over ten, does not hold a merge when the gate's child's user instructions
  equal `main`'s: least and median of at least six children an arm within 3 % (Type 3: 0.5 %), `commands` and `step_bytes` equal.
  The tolerance is the noise of two trees with identical sources, 0.3 to 2.1 % on medians, against children that spread by 30 %
  on the short rows. A miss on any other figure, and a quiet-machine miss, still holds. `doc/HANDOVER.md`, `doc/todo/02`,
  `doc/verify.md` and habit 197 state it.
- **ISO p101 turn, `main` against the branch.** The two trees differ in `viewer-ui` only, which no part of the turn test links.
  Twelve children an arm, the order flipped each pair, under the walk lock at loads 30 to 46: user instructions 9.505 /
  10.595 / 12.376 thousand million (least / median / greatest) on `main`, 9.624 / 10.821 / 11.978 on the branch, ratios of
  1.013 and 1.021. Turn read 32.2 to 82.2 ms on `main` and 34.6 to 77.6 on the branch; step 5.04 to 8.15 and 4.93 to 6.96.
  `commands` 3007 and `step_bytes` 7 969 904 in all 24. Equal counts: the miss is the machine's, and round 2857 can merge.
- **The other four rows**, in ADR 7061's table: `issue19802` 0.974 / 1.003, Plans 0.984 / 0.994, Type 3 1.0002 (two pairs, 1091.5 to 1092.3 thousand million, loads 46 to 127).
- **Bands not retaken.** `tools/bands.sh retake` needs a load under ten (ADR 6766). The children's loads were 30 to 127 in the
  first day, 15 to 20 in the gate's own run, and the retake started at load 5.75 on the second day was at 180 within five
  minutes, other rounds' builds; it was stopped by PID and `doc/checks/` is untouched. The `issue12841_reduced` and Type 3 bands stand.
- **A row the rule does not name.** The gate's run read `issue14415` p1's turn and seventh above their bands (43.4 and 44.1 ms
  against 41.0 and 37.9). Six children an arm: user instructions 18.934 median on `main`, 19.049 on the branch (1.006),
  `commands` 959 and `step_bytes` equal; the row is not on the list, so Q2358 asks whether it joins, and whether a figure below its
  band (`issue12841_reduced`'s three) holds anything.
- **`final.sh.template`**, which lives outside the tree: it gains the `programs` stage (the `launch_heap` example and
  `pdf-script-worker`'s `script_first_run` built with the other release programs before either walk, ADR 7013 section 3) and the
  two walks' lines. The orchestrator installs the changed template from the round's scratch directory, and the round's report carries its diff.
- **Method trap met.** `git archive` of a commit leaves the submodule directories empty: the copied tree's `doc/specs`,
  `doc/pdf.js` and `doc/arlington-pdf-model` are replaced by the main tree's links before the child is run, or the child
  panics "is readable: No such file or directory" and `perf stat` counts 275 M instructions of a child that measured nothing.
- **Left**: the owner's word on Q2358; a quiet retake of `issue12841_reduced`'s three bands and Type 3's step when the machine's load is under ten.

**Gates.** On the source rebased onto `7e03e0248` (`viewer-ui`'s set): fmt 0, clippy `-D warnings --all-targets` 0, the worker binaries 0, the
Windows lint 0, nextest 185 passed and 2 skipped (exit 0, the audit difference against the manifest 0 failed and 0 expected), rustdoc
`-D warnings --document-private-items` 0, `fuzz` `cargo check --bins` 0, the notices check 0. On `c77eaffe7`'s base, before the second rebase: the release
programs 0, `launch_path` 0, `corpus` 0, `raster_golden` 0, `drawn_while_read` 0, and `turn_path` **101** with eight figures outside: Type 3's three
(a listed row), `issue12841_reduced`'s three below their band and `issue14415`'s two above, the last five under Q2358. Conformance
ran last on the final record and source: 544 passed, exit 0 (the record changed after the walks and the quick stages, so conformance alone was rerun on it).

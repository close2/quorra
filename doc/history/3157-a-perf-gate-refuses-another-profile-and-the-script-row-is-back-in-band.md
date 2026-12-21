# 3157 — A perf gate refuses another profile, and the script row is back in band

2026-12-21, `pdf-viewer-lane7`, branch `round-3157` on `main` `81b06b9bf`. ADRs 9455 and 9456 (9457
to 9462 unused); no question. Lane 7, the perf lane.

- **The profile.** Both check files state `release`, and every runner builds it: `tools/batch.sh
  gates`, `final.sh`'s template, `tools/state.sh`, `tools/bands.sh`, `doc/verify.md`. Round 3152's
  launch walk was `release` too ("this run is `release`"); only its hand-run `turn_path` was `test`.
  Nothing stopped the wrong one: `launch_path` judged its counted rows under any profile, and
  `turn_path` judged its witnesses under any. Each now fails before it measures when its binary's
  profile directory is not the check file's, naming the command (ADR 9455). Seen: the `debug` build
  of `turn_path` refuses; the `release` launch walk below ran.
- **Why the readings differed.** The five witnesses: the sandbox's worker, not the optimiser. The
  `test` binary, run as the gate's child, drew 2 and 70 commands on `issue12841_reduced` and
  `22060_A1_01_Plans` with a worker from its own tree (the `release` witnesses) and 1 and 54 copied
  where no worker sits beside it (round 3152's readings). The three `frame_kinstructions` rows: ADR
  9246's fix landed after round 3152's base `635ee64c8`; both readings were `release`.
- **The rows on main under `release`**, counted: `frame_kinstructions` in band (9952.9, 87818.0,
  3258.9, 2912.8); out, `ISO_32000-2_sponsored_EC3` `open_kinstructions` 19038.4 and `open_heap_mib`
  1.583 (Q2644's, left) and `opt_demo` `script_first_run_kinstructions` 1474.291.
- **The script row, bisected** in release, counted the walk's way: 1452.693 at `552df04f5`,
  `d20a1501d`, `a15b2412a` and `3ef8c4ec5` (round 3115's walk read 1452.7 at `6d0ed4587`); 1474.291
  at `b38a5b068` (round 3127, ADR 9218) and after. Diffed by function: a `JsString` made a `String`
  for each of the forty-odd guards though `nests` reads it for three. Fixed, not banded: the text is
  made behind the measure; main with it reads 1459.674 three times (ADR 9456). No band moves.
- **Ledger**: no clause changed; no row moved. No owner audit file edited; no teaching stage names
  the changed files (the stamp check passes unchanged).

**Gates.** `final.sh` on `81b06b9bf` plus this tree, over `pdf-script`, the nine crates above it,
and `render-raster`; stamps equal: fmt 0, clippy 0, bins 0, Windows lint 0, nextest 0 (1913 of
1913; audit-diff failed 0, expected 0), rustdoc 0, conformance 0 without `records`, programs 0, fuzz
0. `launch_path` 101, `release`: `opt_demo` `script_first_run_kinstructions` 1459.674, in band; out,
the ISO row's `open_kinstructions` 19038.4, `open_heap_mib` 1.583 and `peak_anon_mib` 13.473 under
its 13.5 floor (13.680 in the walk before the fix; round 3131 read 13.45 on main) — Q2644's row. The
turn walk 101: twelve witnesses held; one clock, `22060_A1_01_Plans` turn 218.41 ms over 216.30, at a
load of 61 to 66. `records` alone, after this paragraph: 0.

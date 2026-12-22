# 3221 — A clip, a mask or a worker's answer cannot end the window

2026-12-22, `pdf-viewer-lane3`, branch `round-3221` on `ef678c556`. ADRs 9733 to 9740; no question. Review 3208's B01 to B04,
B16 to B19, B21 and B22. The round started from a draft written without a compiler. Each new test failed with its fix taken
back out of the finished tree, except the tests of code that is itself new and the Windows ones.

- **B17** (ADR 9734): a clip's length past what a `Duration` holds is held to it, and no share of it is multiplied unchecked.
- **B16** (ADR 9733): a soft mask names only the masks before it, and a chain is sixteen deep at most, asked where the list is
  read, where it is written and before any backend draws. The strip planner recursed over the same chain with no bound, and once
  for every path through shared masks; it now walks each mask once.
- **B04** (ADR 9735): the reader of a script worker's answer asks each number what the realm asked of it.
- **B02, B03, B19** (ADR 9736): `LastWords` is `pdf-sandbox`'s, and both starters of workers use it. A request is written under
  its allowance, a worker whose output or input closes is killed and then waited for, and the Windows channel holds four chunks.
- **Found on the way**: a decoder that closed its input ended a host whose `main` is C's with `SIGPIPE`, because the send that
  carries a frame's region did not ask for the error instead. `confined-transport` had the same send. And a worker that died
  while it was written to was reported as a broken pipe, because its status was sampled before it was there.
- **B01** (ADR 9737): `tgkill` is admitted for the worker's own thread group alone. The set of calls does not change.
- **B22** (ADR 9738): a series of resets is one, names are found by binary search, and a script's edits are held to the
  sequence budget. An XFA form's calculated values are applied whole: a clock on a busy machine would have split one state.
- **B18, B21** (ADRs 9739, 9740): a Windows worker is its job's only process and has no console; a program that may outlive a
  worker is started while no worker's pipe can be inherited. **Both, and B19's Windows half, were linted for the target and never
  run**: CI's Windows job is their first run. If a worker fails to start there, `DETACHED_PROCESS` is the first thing to look at.
- **B20 is open**: a container kept for good has a folder its worker may write. The remedy needs a timing on Windows first.
- **Read and left**: `viewer-host`'s `start_program`, `pdf-projfs`'s and `print-windows`' installers (ADR 9740 says why).
- **Teaching**: `how-a-page-lands-on-the-screen` Stages 4 and 6 re-read whole and stamped; Stage 6 names the bound on masks. The
  other stages the stamp check names were owed before this round, and the merge re-reads them.

**Gates.** On the final source: fmt, clippy, bins, Windows lint, nextest (13916 passed), rustdoc, `corpus`, `raster_golden`,
`drawn_while_read`, `turn_path` and the fuzz check 0; no expected audit failure exists and none was met. The fuzz check wrote
`fuzz/Cargo.lock`'s two new edges to `windows-sandbox`, the one change after the run. Conformance 100: 576 of 577, the teaching
stamps alone. `launch_path` 101 on `peak_anon_mib`: `opt_demo` 6.027 MiB, and rerun alone 6.172, with `xfa_filled_imm1344e` at
2.547 and then 3.750. The base reads the same rows at 4.539 and 3.098, then at 6.113 and 3.602, and the live heaps are equal to
0.1 %: the row moves by itself. The counted `turn_path` rows are the base's, `launch_path`'s instruction rows within 0.1 %, and
both XFA censuses over 4485 files print the base's bytes.

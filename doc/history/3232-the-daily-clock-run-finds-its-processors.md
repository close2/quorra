# 3232 — The daily clock run finds its processors, and four answered gate questions are carried out

2026-12-22, `pdf-viewer-lane6`, branch `round-3232` off land-O `727b54134`. ADRs 9805 to 9809; no question.
The owner's A2684, A2636, A2644, A2643 and A2650 of the same day.

- **A2684, ADR 9805.** `tools/daily-clocks.sh` walks under `taskset` on the processors no other `user-<uid>.slice`
  cpuset reaches (0-15 today, read at each `quiet`), waits on this account's builds anywhere and on those
  processors being over a quarter busy across ten seconds of `/proc/stat`, and hands both to the walks
  (`own_processors.rs`), whose load and ceiling are then the same reading. With none, or a cpuset unread, it
  judges the whole machine as before and says why. The record names the processors and what stays shared. The
  walks' own pinning now chooses only among the CPUs the walk may run on. **Not run**: the clock walks are the
  orchestrator's, and whether the bands hold on sixteen processors is that run's to say. No clock band moved.
- **A2636, ADR 9807.** `miri (pdf-syntax)` 30 to 50 minutes. Round 3165 had changed the other job's tests only.
- **A2644, ADR 9808.** ISO 32000-2's row, by the file's rule: `open_kinstructions` 18503 .. 18878 to 18181 .. 18549
  (read 18365.0), `open_heap_mib` 1.99 .. 2.44 to 1.42 .. 1.75 (1.583), and, because it read 13.492 under its
  floor, `peak_anon_mib` 13.5 .. 17.5 to 12.0 .. 15.5 (13.469 to 13.828 over five runs).
- **A2643, ADR 9806.** The quotation gate asks the PDF first, `doc/md/` second, under a ceiling of 28 (31 measured,
  less the folded fraction slash and the two corrected minus signs). The 13 exempt equations are checked and
  hold. The pages are read on every thread, 3 to 5 s, so nothing is cached. `conformance` gains `pdf-model` and
  `pdf-syntax` as dev-dependencies, so its tests now build them first. That made the crate's own examples of
  retired paths resolvable, and the names check asked for seven of them to be reworded.
- **A2650, ADR 9809.** `LICENSE-ESRI`, `NOTICE` section 9, the generated header. **Found**: no release archive carried
  `LICENSE-EPSG`, which IOGP's terms oblige; both licences now go into the snapshot archives and the WinUI folder.
- **Tests, each red first.** `daily_clocks`: two accounts, no processors of its own, both walks read the
  variables; `third_party_notices`: the two licences travel; the old quotation gate refuses both corrections, by
  site; `quote`: a fraction slash; `own_processors`: the reading.
- **Also.** `content_classes.rs` had one clippy error on the base; fixed.
- **The base's `launch_path` was not walked.** The build took 60 minutes, and an edit of mine to `Cargo.lock` during
  it made the walk rebuild inside the lock, so I stopped it. The base figures are round 3216's callgrind counts of
  the same commit. The open there is 18 365.2 thousand.
- **Left.** Teaching stages stale on the base (the stamps check names them); `filter.rs`'s comment adds itself to
  Stage 1 of how-a-page-lands. None restamped. `CLAUDE.md` principle 2 still says the machine is this project's alone.

**Gates.** Run at stamp `727b54134` + `5191f7e5`, ending at `d73c1251`; the difference is A2644's third band and its
prose. fmt, clippy, bins, Windows lint, nextest (15365 passed), rustdoc, fuzz 0; audit difference failed 0, expected 0.
Conformance 100: 576 of 577, the teaching stamps red. `launch_path` 101 before that band: ISO `peak_anon_mib`, since
retaken, and three figures the base also reads outside or that no change here reaches: `xfa_filled_imm1344e`'s open
and frame, `opt_demo`'s open. After it, only the untimed `launch_path` tests ran (15 passed), not the walk. `corpus`,
`raster_golden`, `drawn_while_read` not run: `pdf-model` and `pdf-syntax` change by comments and one test fixture.

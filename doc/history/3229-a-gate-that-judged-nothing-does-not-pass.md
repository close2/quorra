# 3229 — A gate that judged nothing does not pass, and a hostile-input fix has a test that needs it

2026-12-22, `pdf-viewer-lane4`, branch `round-3229` on `land-Q` `25d464ff4`. ADRs 9781 to 9786; Q2730. Review 3213's E01 to E15
and E24 (its groups G1 to G4 and one of G7). The round started from a draft written without a compiler; it compiled at the first
build, and each of its tests failed with its fix taken out again.

- **The daily clock run could not have judged anything** (ADR 9782). It starts each walk under `taskset`, and the fingerprint that
  finds a machine's bands counted the processors of that mask. The base's `turn_path`, started so, reads `processors=16` and stops
  with no bands. The script now states the account's count, and every walk reads its bands on processors 0 to 15.
- **E01, E02, E07** (ADR 9782): the day walks Qt's, GTK's and `quorra`'s window launches as well, a run that judged nothing fails,
  and a merge leaves the three out and says it judged no clock. The ceiling is within the processors a run may use.
- **E03, E04, E06** (ADR 9783): `turn_path` requires the decoder worker, an absent document fails by its path, and a check reads
  both walks for the calls that refuse another profile and require the worker.
- **E05, E08** (ADR 9784): the closing check reads any four-digit round number; a merge runs the script engine's tests, in CI's
  profile (48 s to build, against 31 min 41 s in `gates`, which the draft had). Its first run found a test ADR 9650 had left stale
  and one that failed on a 100 ms bound under load; both are mended in `xfa_javascript.rs`.
- **E12, E13** (ADR 9785): 43 reservations came into view, 37 in `pdf-colour`; each was read and is bounded. The ratchet computes
  a limit written as arithmetic. It then named one move on this stack: `divide.rs`'s `MAX_DEPTH` went from a digit to the reader's
  constant of the same value, and now cites ADR 9725. A value set on the line after its name is read too.
- **E09, E10, E11** (ADR 9786): the archives' `README` and the release notes say what confines a worker on each system. The two
  `end_to_end` suites, never run on Windows, pass on the notebook: 9 and 22. `dumpbin` given a text file fails the step's lines now.
- **E14, E15, E24** (ADR 9781): a cost is counted by the step the slow form could not avoid, with a lower bound beside the upper.
- **Walked both ways** (final source): `turn_path`'s 12 counts are the same on 16 processors and on 32, and on the base. Of
  `launch_path`'s 49 figures 48 are inside on 16. `bug1815476.pdf`'s `peak_anon_mib` (floor 22.0) read 21.04, 21.56, 21.88 and 22.05
  there, and 22.20 to 22.79 on 32; the base reads 22.57. No band moved: the row is the owner's, and a day's run can be red for it.
- **The three window launches**, started as the day starts them, read this machine's bands and fail as `NOT JUDGED` under load.
- **Changed from the draft**: the ratchet's next-line value, one shared wording of a window run's verdict (`Load::whether_judged`),
  clippy's four errors, and the ADRs' measured figures. Nothing drafted was dropped.
- **Siblings**: the counters of `pdf-signature`'s `lookup` and `xfa-form`'s `look_up` count calls and not steps: 3229-S01, S02, open.
- **Left**: no clock row was judged, which is the day's run. The teaching stages that name this round's files were stale on the base
  for other files, were not re-read here, and are the merge's.

**Gates.** One run of `final.sh`: fmt, clippy, conformance clippy, bins, Windows lint, nextest (15614 passed, 0 failed; the audit
difference is failed 0, expected 0), rustdoc, programs, `turn_path` (12 counted, 0 outside), `launch_path` (49 banded, 0 outside),
fuzz, corpus, `raster_golden` and `drawn_while_read` 0. Two stages were red. Conformance was 100, its one red the teaching stamps
(590 of 591). `script_engine` was 101, on the stale test above. Changed after their stages: that test file, `tools/batch.sh`'s
profile, ADRs 9782 and 9784, this record. Rerun on the result: the engine's tests in CI's profile 0, clippy with `engine` 0, fmt 0,
conformance 100 on the same one red. `records` alone 0.

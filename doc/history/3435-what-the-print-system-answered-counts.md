# 3435 — What the print system answered counts, and a worker is not believed over it

2026-12-27, `pdf-viewer-audit3435`, `round-3435` at `b1117e518`. A reading-and-fixing round over review 3433, groups G1 to G4.

- **First, main on Windows.** CI run 52155219261, the first with round 3415's work, started no worker in a container: the system reads
  `LOCALAPPDATA` while it makes one, and ADR 10614 had left it out. It is given now, to a contained worker only (ADR 10690).
- **C01, C02, C04.** The broker keeps what the print system answered to the spool, a refusal too, and that is the job's result. A report that
  states another is not taken. A delivered or stopped job asks its worker nothing more.
- **C03.** A question with a yes is not put again, and one that waits holds the job. The job's name is held too.
- **C05, C06.** Tests for two mends that had none. `DEVMODE`'s names are ended in one function that every system tests.
- **C07, C08.** `--install` goes on past a worker it cannot grant and is then no success. The Windows window's README gives the command
  that grants its worker.
- **Decisions.** ADRs 10687 to 10690.
- **Question.** None. Q2928 was not used.
- **Not covered.** C09's C header, which is round 3416's; the object of the JSON report has its `"incomplete"` now. All that only a Windows
  machine can show.

**Gates.** On Linux, by the shared compile slot. Red on the base with the tests alone: seven tests of `workflow_platforms`, `confined_worker`,
`the_job_in_a_worker` and `unsafe_position`; the page-size test and the dialog test red with their mend taken out. Green with the change:
`print-windows` 69 and 22 and 16 in its programs, `confined_worker` 10, `quorra_print` 28, `the_job_as_a_library` 11, `the_job_in_a_worker` 10,
`unsafe_position` 8; `pdf-sandbox`'s library 104; the conformance tests of workflows, names, records and round numbers. Clippy exits 0 for
Linux and for `x86_64-pc-windows-gnu`. ADR 10690's part alone ran on Windows as round 3439, CI run
52167832902, whose print-windows job is green. The rest is compiled for Windows and has not run there.

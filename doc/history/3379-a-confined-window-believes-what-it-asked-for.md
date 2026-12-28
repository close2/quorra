# 3379 — A confined window believes its worker only as far as the person asked

2026-12-26, `pdf-viewer-lane7`, `round-3379` at `3d0924513`. ADRs 10442 to 10448; Q2875 was not used.

- **Unasked answers (3208-B05, ADR 10442).** An event that acts outside the window is believed once, in the answer to its command. The whole
  list of events is tabled. The rule is in `viewer-confined`; the saves each window counted by itself (`saving::Owed`) are gone.
- **Lists of the wire (3208-B06, ADR 10444).** All lists of one message share a gibibyte, and the accessibility elements have the core's own
  bounds in number and depth. The format does not move.
- **One question at a time (3208-B09, ADR 10445)** in the confined GTK window, with a queue of 16.
- **Lines to a terminal (3208-B07, ADR 10443).** The windows print through two macros that escape the whole line, and a test reads the sources
  for one that does not. Titles, tab labels and two sentences go the same way. The command line programs are ADR 10413's.
- **A worker's standard error, and a script worker stopped at the deadline (3208-B08, 3271-N4, ADR 10446).**
- **The page that ended a worker (3367-C05, ADR 10447)** is remembered by `quorra-confined`. The doubt about the view put back is answered: it
  waits behind the edits made again.
- **Escape and what a close counts (3367-C04, C06, ADR 10448).**
- **Tests that could not be red on the base**, because what they call is new: those of `asked`, `terminal` and the question queue. They
  fail with the rule taken out only by reading; no mutation was run.
- **Mended for the join.** Seven places in `pdf-syntax` and `pdf-model` had a default with no class beside it, one quotation in a
  `pdf-signature` test stood before its clause, and one public comment linked a private constant. All are comments, as is one link in `pdf-transform`.
- **Fuzzing.** `sandbox_response` failed in its first minute: the target still held a reduced bilevel answer to the packed grid's length,
  which ADR 6669 changed. The parser is right and the target is corrected.
- **3379-N1, filed, not mended.** `confined_wire` has no seeds: its seeder read the message kinds from one file, and they stand in the
  modules under it. It reads them now and names twelve questions it has no entry for, so it still writes none.
- **Left.** Lints the base fails: two long functions and an expectation in `pdf-model`, one long function in `pdf-transform`, two in
  `viewer-core`'s `notes.rs`; other rounds hold those files. `policy.rs`, `policy/media.rs` and `trace.rs` of `viewer-host` are round
  3373's. Three developer's traces of `pdf-model` still print a font's name raw (ADR 10443). Teaching stages that this round's files
  and the join's made stale together are not stamped; the one sentence this round made untrue is corrected.

**Gates.** On the tree at `3d0924513` with this round's changes.
Green: fmt; the confined suites, the windows' device tests and every other test of 19 crates, 6080 of 6081; the script engine's tests;
`tools/dotnet-check.sh`; `fuzz` type-checked; `launch_path`. The one failure was this round's own test of an unasking worker, which waited
for ever on a shell's second process. It was mended, and `viewer-confined` and `viewer-core` ran again whole, 1330 of 1330.
rustdoc failed on one link of `pdf-transform`, mended, and passed when run again.
`turn_path` fails on one row, `find_page` at 15.70 against 15.93 to 16.37: fewer instructions, the row Q2821 asks the owner about.
clippy is red for `pdf-transform` and `viewer-core`'s `notes.rs`, and the whole Windows lint stops at `pdf-model`: the base's lints named above.
The ten crates this round touches that build for Windows pass that lint by themselves.
Fuzzed a minute each, no finding left: `confined_wire` (unseeded), `confined_stream`, `script_wire`, `script_request`, `sandbox_response`.
Conformance: 606 of 607, the stale teaching stages failing. No clock row was run and no band moved.

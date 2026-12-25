# 3302 — A dead worker is told, saves are judged again, and a file reads one way

2026-12-25, `pdf-viewer-lane4`, `round-3302` at `a08f73cf5`, a snapshot of rounds not yet landed.

- **A closed pipe is a dead worker** (ADR 10114). `confined_transport::Host::explain` ends the worker and waits for its status before it answers.
  Both new tests were red with "Broken pipe". The same reading elsewhere: script, media, file-tree and transform workers go through this one; the sound
  output waits two seconds; the Windows print worker waited without a bound for one that closed its pipes and stayed, mended with a test
  that was not seen red. `the_signatures_report_is_said_once` had no race of its own that fails; its last assertion could pass
  too early, and waits for the new worker's page now.
- **`save_round_trip`** (ADR 10116, Q2805). 88 saves are refused: 23 in the list, and 65 whose newest section states `/Root` past `/Size`, which ADR 5933
  ignores by Table 15. The 65 are held by that cause. No floor moved. A field with `/MaxLen 0` was the one the gate filled in
  `bug1782564.pdf`; the next is filled. `issue9418.pdf` was our fault: a save wrote a form into an object that is no catalog (ADR 10115). A missing
  package is one sentence and a failure. The lists are those of mupdf 1.28.0.
- **Round 3299's draft** was read whole and applied, with review 3304. Seen red and mended: C01 (what was read before the key), C02 (a chain of
  references, no `/AS`, the page's resources), C03 (a look-ahead taken back), C04 (a form that does not decode), C07 (a widget nobody saw), C08 (a test of
  the second opening, which opens by the file's key now). Of the older model's code nothing is left in the draft.
- **Its records** (ADRs 10090 to 10094, ten ledger notes, four amend lines) were written by the older model and checked against the code and the
  clauses. Wrong and corrected: 10091 had the condition of the second opening the wrong way round; 10093 and two notes had an appearance whose
  own `/OC` moved undecided, where it is changed; 10092 named the wrong count and a bound for readers that have none; 10094 had the drawn marks unjudged, and a
  sentence of ADR 9975 that says the opposite; 10090 lacked the lengths of §7.3.8.2 and the role of §7.5.8.3, and put a cost on no evidence. The cost of
  10092's pass was measured: twice the file in the median, and one damaged file stopped by the bound.
- **Open.** 3304-C05: states and layers an annotation does not show now. 3304-C06: no bound on what the walk of the signed revision and the ranking parse.
  3295-C05. The signed, encrypted file of 3304-C01 has no test of its own; what it rests on has one. The role of an
  object stream in §7.5.8.3 has no test either.

**Gates.** One chain over the finished code, the same tree at its start and its end. Exit 0: fmt, clippy, bins, the Windows check, nextest
(13938 passed), .NET, fuzz check, raster_golden, drawn_while_read, corpus, save_round_trip, writer_corpus, turn_path, launch_path. The script engine
suite ended 101: `the_first_read_leaves_the_binding_an_eager_definition_would_have_left` missed a wall bound of 100 ms under load, and `matrix2d` alone
passed, exit 0. `cargo doc` ended 101 on three links from public to private items in `pdf-syntax`; mended in comments, and doc, fmt and
clippy over the two crates touched ended 0. Conformance after the records ended 100 with one red of 598, the teaching stamps; every stale stage is
stale through files of other rounds too, and none was stamped.

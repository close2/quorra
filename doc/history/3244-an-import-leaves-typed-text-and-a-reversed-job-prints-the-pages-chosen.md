# 3244 — An import leaves typed text alone, and a reversed job prints the pages chosen

2026-12-23, `pdf-viewer-lane3`, branch `round-3244` on `cf81d7da1`. ADRs 9861 to 9868; no owner question (Q2745 unused).
Review 3243's findings C01 to C08 and queue line 3205-S02, each confirmed. A draft written without a compiler was applied: no
file conflicted, and it had one compile error, the join with round 3209 its author had named.

- **C01** What a person typed, a script set, a reset set or an earlier FDF gave a field stands against a later value of a field
  above it, and the import says so (ADR 9861).
- **C02, C03** A copy out of an FDF file is charged element by element, and all lists of fields of one import share one price
  (ADRs 9862, 9863).
- **C04, C07** One function, `spooled`, makes a job's spool from the pages, their set, the sides and the order (ADR 9864).
- **C05** A reply is threaded only into a window the page has (ADR 9866). **C06** A printer that always scales is said to, and
  is asked for the pages' own paper (ADR 9865). **C08** One function answers the stream an annotation shows (ADR 9867).
- **3205-S02** An upload is waited for by its size and its progress, and a stop ends it (ADR 9868).

**Changed from the draft.** Its upload had a limit by size alone, and a stop waited for a stuck write: the connection to a
printer is now this program's (`print_submission::wire`), with a limit on standing still. Its tests of that used clocks and a
guessed 32 MiB; they now have a clock of their own, or a length read from this machine's buffer limits. It asked a printer that
always scales for no paper, which prints the worse page. `Patience` made an enum too uneven for clippy, and is a reference.

**Found here.** Qt's CUPS engine keeps the option list it is handed back, tried against the installed Qt. Qt's dialogue puts odd,
even and "Pages" out of reach for a file and leaves an earlier choice standing, and the file had every page: it now has the pages
shown, and the last word says which. A side Qt is asked for and given nothing to paint is a page with no marks, tried by a file.
An import kept under typed text no longer makes a saved document count as unsaved.

**Red first.** Every new test failed with its fix taken out, in place, but four: the dialogue's file and the blank side in
`print_system_options`, which try Qt and not a fix; `a_file_with_some_of_the_pages_is_said_to_have_those_alone`, whose words are
new; and `a_stop_ends_an_upload_that_stands_still`, which without the fix ends at the five minutes
(`a_recall_ends_an_upload_that_stands_still` tells the two apart).

**Left.** 3205-S01 and S03 to S06. A stop during the connection waits for that step, a minute at most. The cases the ADRs name
and leave: a value inherited through a save is written into the field and not its parent (9861); a derived button without `/AS`
stays without (9867). `launch_path` was not run: nothing drafted or added is on the path that opens a document.

**Gates.** `final.sh` over 37 packages (the changed crates and every reverse dependency), its stamp equal at start and end: fmt 0,
clippy 0, bins 0, Windows lint 0, nextest 0 (13 162 passed; audit failures 0, expected 0), engine 0, rustdoc 0, fuzz 0,
`raster_golden` 0, `corpus` 0, `drawn_while_read` 0. Conformance without `records` 100: the teaching stamps alone, and every stage
they name is stale through files this round did not touch. `records` alone: 0.

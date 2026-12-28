# Review 3400 — What a window believes

2026-12-27. A read-only audit of round 3379 (`f3579fce3`; ADRs 10442 to 10448) and of `f760cc9b0`: what a confined window lets its
worker do, the bound on a message's lists, one question at a time, the pages that ended a worker, and what is said and shown. It was
worked in the worktree `pdf-viewer-audit3400` at `f760cc9b0`. The adversary is a worker that was taken over and answers anything in
valid frames. Nothing was built and no test was run: the findings rest on the code read, and each names the test a fix round writes first.

Findings: [findings.json](3400-what-a-window-believes-audit/findings.json). **0 high, 4 medium, 4 low.**

| id | severity | what | group |
|---|---|---|---|
| 3400-C01 | medium | Two lists, field-name links and a frame's pages, are read past ADR 10444's bound | G1 |
| 3400-C02 | medium | A script's dialogue and the password prompt stand outside the one queue | G3 |
| 3400-C03 | medium | A fragment's `Open` may be answered by 1024 documents, each with a claim of its own | G2 |
| 3400-C04 | medium | The *ask* question shows the worker's words unescaped and unbounded | G3 |
| 3400-C05 | low | Claims outlive the document they were made in | G2 |
| 3400-C06 | low | The long wait's title does not name held keys as a loss | G4 |
| 3400-C07 | low | The source reading stops at `mod tests;` and skips the files it is for | G5 |
| 3400-C08 | low | An unasked `Searched` makes the GTK window send commands | G3 |

**The patch may be gated as it stands.** No finding is a regression: each is a place the new rule does not reach yet. C01 to C04 go to a
fix round soon, and ADRs 10444 and 10445 claim more than the code does until C01 and C02 are mended.

## The findings that matter most

**3400-C01.** `Reader::list` counts well, but `decode_name_links` and the frame answer loop over a count of the worker's without it. By
the sizes of the fields, one message can ask for about 15 GB by the first and about 9 GB by the second.

**3400-C02.** The queue holds the questions of links, files, prints and operations apart. A script's dialogue and the password prompt do
not ask it, so two dialogues can stand, and the worker chooses when the upper one goes.

**3400-C03.** The claim of a fragment has the count meant for related files. Annex O opens one file. It needs the level `open` or `warn`.
3185-K10, still open, is the honest half of it.

**3400-C04.** The words above "Go ahead" are the worker's, as they came and at any length.

## Tried and held

- **Later answers of an honest worker.** Copy, save, print, archive and extract are raised only from their own command or from an answer.
  The three questions of a print keep its claim. A fragment through a password or through a question keeps its claim.
- **Batches.** The claims are held per command, not per batch, and the events of a read-ahead are held to nothing asked.
- **Counts a window loops over.** Page counts, accessibility nodes and depth, and widgets are bounded, and the wire's bounds meet the core's.
- **A long chain of field names** is dropped by a loop, so it does not end the stack.
- **A new worker.** Neither a copy nor a save is made again. The order is edits, view, gestures. A gesture is not made again when a page
  was being read for it. Read-ahead that ends workers is remembered by page.
- **Escape** ends a wait only while one stands.
- **Titles and lines.** The titles of the windows and tabs read are escaped, and no path or address acted on goes through the escape.
- **`f760cc9b0`.** The only window whose title named signatures for every wait was `quorra`. The confined windows take the word from the
  sentence that says so. The change is right.

## The draft's doubts

- *The view put back could undo a scroll*: it does not; gestures follow the view.
- *The tests may not be red on the base*: by reading, those of `asked`, the queue and the terminal's line would be. Not run.
- *The wire's fuzz seeds* (3379-N1): known, not filed again.
- *The joins with 3373, 3377 and 3381*: nothing lost in the functions read; they were not compared function by function.

## Gaps in the tests

Nothing tests the second password prompt or the second script question. The window-level tests of an unasked save and an unasked
extraction were removed, and the crate's process-level test sends only `Copied`. The list bound is tested for strings alone.

## Read, and not read

Read whole: `asked.rs` and its tests, `confined/asking.rs`, `confined/scripts.rs`, `question_queue.rs` (its tests in part), `terminal.rs`,
`every_line_is_escaped.rs`, ADRs 10442 to 10448, the round's history, `f760cc9b0`. Read in the parts the change touches: `viewer-confined`'s
`lib.rs`, `memory.rs`, `resume.rs` and `protocol/`; the confined GTK window's files, media, printing and tabs; `quorra-confined`'s
exchange, input, typing, worker, window, events and printing; `viewer-core`'s questions, printing, editing, media, authorizing, opening,
scripts and accessibility, where they raise events.

Not read: `quorra` and Qt beyond their changed lines; `pdf-script-worker/src/client.rs`, `kept_edits.rs` and `asker.rs` whole; the C
interface and the Windows host; the readers of `display_list.rs`; the drawing of `quorra-confined`'s card; `confined/heard.rs`,
`courier.rs` and `filling.rs`; the tests of `viewer-accessibility`; the changed ledger rows, teaching stages and fuzz files beyond a
glance at their diff, whose ledger lines were cut short.

# Review 3419 — No save forgets another

2026-12-27. A read-only audit of round 3401 (`8d5ec8925`, 92 files, ADRs 10546 to 10550) by a reader who did not write it: two saves in
flight, the editors a person types into, the C interface, names, and the joins. It was worked in the worktree `pdf-viewer-audit3419` at
that commit. Nothing was built and no test was run: the findings rest on the code read, and each names the test a fix round writes first.

Findings: [findings.json](3419-no-save-forgets-another-audit/findings.json). **0 high, 2 medium, 6 low.**

| id | severity | what | group |
|---|---|---|---|
| 3419-C01 | medium | GTK confined: after a restart the note editor shows the file's old words, and the next key writes them over what was typed | G1 |
| 3419-C02 | medium | A dead worker's `Written` reaches the new worker, whose first save has the same number | G1 |
| 3419-C03 | low | Qt: one key turns a value's U+2028 into a line break | G2 |
| 3419-C04 | low | The waiting test leaves out what a print job holds back | G1 |
| 3419-C05 | low | C: U+0000 is kept only for a field on a page shown | G3 |
| 3419-C06 | low | A mask's name may be 259 bytes | G4 |
| 3419-C07 | low | The refused copy's test can no longer fail | G5 |
| 3419-C08 | low | Comments and the C header cite the wrong ADR | G5 |

**Mend C01 and C02 before the patch is gated.** Both are new with it, and both can cost a person's work, though each needs a worker
to die at the wrong moment. The mends are small and fit the pass that gives the save's number a variable length. The rest can follow.

## The findings that matter most

**3419-C01.** The patch lets an answer write over the note's editor unless a change to that note is still waiting. After a restart the
changes wait in the kept list, which that test does not ask. The first answer of the new worker is the file's own text, so the editor
goes back to it, and a key pressed in that moment is sent as the old text with one letter more. It is medium and not high because the
moment is one exchange long, the note must be open by the file's own word, and an undo brings the text back.

**3419-C02.** ADR 10548 says that a dead worker's saves are not spoken of to the new one. The window's list of saves is cleared, but a
`Written` already in the queue is not. Numbers begin again at 1, so it can name a save whose bytes are not on disk. Work is lost only
if that save's write also fails.

## The brief's doubts

1. **Two saves in flight.** Held in the core for each order: first fails and second succeeds, the reverse, both fail, an edit between
   them, an undo past the saved point, a copy beside a save, a close while both wait, and another document in the same place. Where it
   errs, it asks once too often. "Unsaved" is wrongly false in C02 only, by an honest worker. It is never true for ever: the next save
   that is written clears it.
2. **The editors.** Undo, redo and a script's change are shown and not written back. C01, C03 and C04 are the exceptions. A half-made
   text of an input method is in neither toolkit's document text by reading; that was not run.
3. **The C interface.** Null beside 0, NaN, the array bounds and the `unsafe` blocks touched hold. The version stays at 2, which is
   right: two functions and one constant were added and no layout changed. .NET declares all three. C05 and C08 remain.
4. **Names.** Cuts fall on a character and keep the ending and the ordinal. `create_new` settles a race for a free name, and one run
   refuses to write one name twice, so two titles cut alike do not replace each other. C06 is the exception.
5. **The joins.** One magic, `PDFVCF41`, in the code, the ADR and `doc/ui-boundary.md`; one interface version. Nothing was found lost in
   the functions this patch touches. The other rounds' sides were not compared line by line.
6. **The untrusted worker.** Made-up, repeated and withheld save numbers leave the mark on. A worker taken over can still say "not
   dirty", and closing then does not ask, because `KeptEdits::mark` is its word alone. This is known and not filed. The mend is at hand:
   the window keeps its own list of edits, so closing can also ask where that list holds an edit made after the last save on disk that
   no undo took back.
7. **The save number's eight bytes**: known, not filed.
8. **Tests.** Those of the core, the kept edits and the C interface would fail without their fixes, by reading. C07 can no longer fail.
   No test types during a restart, gives a new worker a dead one's `Written`, or holds U+2028.

## Read and not read

Read whole: `saves.rs`, `work.rs`, `c_text.rs`, `pattern.rs`'s change, ADRs 10546 to 10550, and the diffs of viewer-core, viewer-confined,
viewer-host, viewer-ffi with `quorra.h`, viewer-gtk, viewer-qt, viewer-ui and .NET. Read in part: `kept_edits.rs` 1-1900, GTK's `confined.rs`
930-1175 and 1649-1835, `confined/filling.rs` 100-475, `window.cpp` 4720-4990, `in_order.rs` 1-640, `saving.rs` 160-460, `asked.rs` 1-420.

Not read: the managed C# code that calls the new functions and its tests, the four ledger rows' notes to their end, `every_edit_is_saved.rs`
and `headless.rs` beyond the diff, and rounds 3388, 3402, 3397 and 3406 outside the files this patch touches.

## Fix groups

No two share a file.

- **G1, a new worker and what waits**: crates/viewer-gtk/src/confined.rs, crates/viewer-gtk/src/confined/filling.rs, crates/viewer-host/src/open_file.rs, crates/viewer-host/src/kept_edits.rs, crates/viewer-host/src/native_window.rs, crates/viewer-host/src/in_order.rs, crates/viewer-host/src/loading.rs, crates/viewer-gtk/src/confined/tests/losing.rs.
- **G2, the Qt editor's line breaks**: crates/viewer-qt/cpp/window.cpp, crates/viewer-qt/src/host/tests/window_checks.rs.
- **G3, the C interface**: crates/viewer-ffi/src/session.rs, crates/viewer-ffi/src/session/editing.rs, crates/viewer-ffi/src/events.rs, crates/viewer-ffi/src/abi/{edits,event_stream,queries,shared}.rs, crates/viewer-ffi/include/quorra.h, crates/viewer-ffi/tests/{saves_and_empty_files,unsafe_position}.rs.
- **G4, a mask's name**: crates/pdf-transform/src/pattern.rs, crates/pdf-transform/src/images.rs, crates/quorra-transform/tests/verbs.rs.
- **G5, the core's comments and one test**: crates/viewer-core/src/{saves,command,event}.rs, crates/viewer-core/src/open/edits.rs, crates/viewer-core/src/viewer/{editing,layout}.rs, crates/viewer-core/tests/{fresh_copy,unsaved_mark}.rs, crates/viewer-confined/src/protocol/event.rs.

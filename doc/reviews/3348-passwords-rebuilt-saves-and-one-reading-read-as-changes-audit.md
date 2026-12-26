# Review 3348 — Passwords, rebuilt saves and one reading, read as changes

2026-12-26. A read-only audit of rounds 3334 (ADRs 10238 and 10241), 3339 (ADRs 10270 to 10274), 3342 (ADRs 10286 to 10289) and 3333 in its
final form (ADRs 10226 to 10232), read at `05e27d686`. It was worked in the worktree `pdf-viewer-audit3348`. Nothing was built or run: every
finding rests on the code read, and each names the test a fix round writes first. A test named here has not been seen red.

Findings: [findings.json](3348-passwords-rebuilt-saves-and-one-reading-read-as-changes-audit/findings.json). **1 high, 0 medium, 2 low.**

| id | severity | what | group |
|---|---|---|---|
| 3348-C01 | high | The whole copy offered for a rebuilt file can hold none of the pages shown and none of the person's edits, with nothing said | F1 |
| 3348-C02 | low | An undo takes the focus off an annotation the person added, and leaves it on a field whose page went | F2 |
| 3348-C03 | low | A save that ends in the offer of a copy fires the form's `preSave` and not its `postSave` | F3 |

## Whether the train may carry it

Not before C01 is mended. It needs a damaged file whose catalog leads to no page. There the window shows the pages found by searching, the
person edits them, takes the copy, and the unsaved mark comes off. The original is untouched, but the edits are in no file and the window closes
without asking. C02 and C03 can follow.

## C01, how it comes about

- `Pages::new` searches the file for page objects where the page tree yields none.
- `fresh_copy` walks from the catalog and `/Info`. Nothing there names those pages, so they are left out.
- The person's edits are written onto the page's object. `place_edits` gives no place to an object the walk did not reach, and says nothing.
- `save_round_trip` compares the pages of each copy with those of the file. None of the five corpus files whose pages are found by searching is
  among the files it copies, so it does not meet the case.
- The archive tools already refuse such a document by name (`refuse_a_page_tree_reaching_none_of_the_pages_drawn`).

## What was attacked and held

- **The whole copy, otherwise.** Encryption carried or made anew, a new `/ID`, linearised files, object streams and generations. Signatures are
  removed and said. A rebuilt file is held whole in memory, so a change on the disk cannot mix in. The original is never written over, and the
  offer stays with the document it named. Every window and the C interface pass it on.
- **The list of passwords.** Its bounds, its order, the preparation at each revision, and that no password reaches a report, the JSON, an error or a
  debug line. The broker answers for the one path named, and the list cannot be overwritten by the output.
- **One reading in every order.** The needs of an object stream, cycles, the reading of one alone, a reading per thread, and what is kept of a row
  given up. The seam of the map beside an encoding is 3344-C02 and is not filed again.
- **Dates and pictures.** §7.9.4's grammar with its offsets and bad days, XMP dates with fractions and zones, one sentence in the history, the report and
  the JSON, and a missing picture explained only where none was asked for.
- **An added page.** Its number, its object, the tab order, events, submission, a script's list of fields, words and page turns, and the index a
  script keeps, which is forgotten when pages move. A save puts it in the tree or counts it as not written.
- **What an import may write.** Each object of a second file is charged as it is filed, each template for every page made of it, and each value
  for every widget and copy. `written_length` counts no less than the writer writes.
- **The report beside the document.** Closed or opened anew: the answer is dropped. Another trust policy or other fetched material: dropped and asked
  for again. Behind another document: it waits. A thread lost: made in place. Edited: the report is of the file as opened. The confined
  process finishes it in the next exchange and cannot wait for a thread that will not answer.
- **What 3333 and 3334 both changed.** They meet in `editing.rs`, `command.rs` and `event.rs`, in different functions. A copy of a rebuilt file with an added
  page holds that page where the tree can take one; where it cannot, the page is counted as not written.

## Doubts not filed

- ADR 10238 says an empty line of the list is not tried. The code tries the empty password again for it, with the same result.
- An import that lands while the report is being made gives the document a new handle, so the report is dropped and made again, though nothing
  signed has changed. It costs a second digest and no wrong answer.
- `/WS` runs once for the save that was refused and once for the copy. Table 200 has it run before a save, and both are saves asked for.
- Revocation material fetched for signatures is not in a whole copy. The copy holds no signature it could serve.

## Fix groups

No two share a source file.

- **F1, a copy that holds what is shown** (C01): `crates/pdf-syntax/src/write.rs`, `crates/pdf-syntax/src/serialize/closure.rs`,
  `crates/pdf-model/src/view.rs`, `crates/pdf-model/src/view/writing.rs`.
- **F2, the focus after an undo** (C02): `crates/viewer-core/src/viewer/navigation.rs`.
- **F3, the cleanup of a save not written** (C03): `crates/viewer-core/src/viewer/editing.rs`.

## What was read, and what was not

Read: the source changes of rounds 3334, 3339 and 3342; of round 3333 those in `pdf-model`, `pdf-syntax`, `pdf-signature`, `viewer-core`, `viewer-host`,
`viewer-confined` and the C interface, and the windows' handling of the report; the functions they rest on in the writer, the closure, the page tree,
the reader of object streams and the save; ADRs 10227, 10232, 10238 and 10241; review 3332.

Not read: round 3333's changes to the script engine beside its wire, and its tests beyond their names; the drawing of the GTK and Qt windows beyond the
report, the list box and the early zoom; the changes to the ledger and the teaching walks; the C# side. Rounds 3338, 3343, 3345 and 3346 build beside this one and
their trees were not read.

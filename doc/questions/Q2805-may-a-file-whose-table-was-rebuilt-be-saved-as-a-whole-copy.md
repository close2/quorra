# Q2805 — May a file whose cross-reference table was rebuilt be saved as a whole copy?

Source: round 3302, 2026-12-24, from `crates/pdf-model/tests/save_round_trip.rs`; ADRs 5933, 4172, 4219, 10116; A2196.
Status: **open** — answered when `A2805-may-a-file-whose-table-was-rebuilt-be-saved-as-a-whole-copy.md` exists beside this file. No
merge waits for it.

## The situation

A save here appends the changes to the file and leaves the producer's bytes as they were. That needs a cross-reference table to append to.
Where the file's own table does not work, this program reads the file by searching it for objects, and then cannot append. A person
who fills in a field or adds a note to such a file is told that the save is refused, and the work cannot be kept.

There are 88 such files among the 974 of the pdf.js test set. In 23 of them the table is missing or points to the wrong places. The other
65 have a table with correct offsets and one wrong number: `/Size` is smaller than the object numbers they use. You answered
on 2026-12-10 (A2196) that the standard's sentence on `/Size` is obeyed, and that sentence makes their catalog a missing object. Until
that day the 65 could be saved. Nobody said at the time that saving them would end, and that is why it is said here.

This program can already write a whole new copy of a file, with a correct table. It offers that today in one case only: an encrypted file
that states no identifier (ADR 4219).

## The ask

1. **Offer the copy** (recommended). Where a save is refused because the table was rebuilt, the window asks whether to write a whole copy with the
   changes in it, as it does for the encrypted file. The original stays as it is. The question says that the copy holds what this program
   found by searching, and that signatures do not cross.
2. **Keep the refusal.** Such a file can be read and printed and not changed.
3. **Obey `/Size` for reading, and append to these 65 all the same**, as before 2026-12-10. Not recommended: another reader that obeys
   the sentence finds no document in the result.

## What the tree does meanwhile

It refuses, and says why. The 65 are held by name in the test, apart from the 23, so that nothing else can join them unseen.

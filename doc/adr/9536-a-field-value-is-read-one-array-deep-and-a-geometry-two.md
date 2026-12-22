# 9536 — A field's value is read one array deep and an annotation's geometry two

Session 3176. Status: **accepted** and **built**. Context: ISO 32000-2 §12.7.5.4, Tables 178 to 185;
review 3170's C04, C12 and C14; ADR 4395. Code: `crates/pdf-model/src/variable_text.rs`
(`value_text`), `submission.rs` (`resolved`, `stated_value`), `view/comments.rs` (`placed_geometry`),
`repair.rs` (`MOVED_COORDINATES`). Tests: `pdf-model`'s `tests/hostile_values.rs`.

## Context

Three readers followed an array's items by calling themselves on each: the text of a field's value, the
copy of a value a submission sends, and the geometry of a moved annotation. `5 0 obj [5 0 R] endobj`
ended the process in each — the first while a page is drawn, so by opening the file.

## Decision

**None of the three recurses, because no clause asks them to.** §12.7.5.4 makes a choice field's value a
text string or an array of them: one level. Table 185's `/InkList` is "An array of n arrays, each
representing a stroked path", and Table 181's `/Path` has the same shape: two. Each reader now reads the
levels its clause states, and what lies below is not followed:

- `value_text` passes over an item that is itself an array;
- `resolved` leaves such an item out of the submission and says how many on `Submission::owed`;
- a move carries what stands below the second level as the file states it.

**Two levels still multiply**: a list naming one stroke of a thousand points two thousand times is four
million coordinates from a few kilobytes, and a save writes them out. One move is allowed 2^20 coordinates
over all its entries (`model/moved-coordinates`); the entry that would pass it is carried unmoved and the
cut is on the document's channel. An entry is moved whole or not at all, so a drawing is never half moved.

## Rejected

- **`pdf_syntax::walk::Walk` for the three.** It is the construction for a walk whose depth the file
  chooses. Here the clause fixes the depth, and a function that cannot call itself needs no guard.
- **A depth constant.** Eight levels of an array naming the next a thousand times are 10^24 visits.

# 9969 — The signed state and the current one are read by one reader

Status: accepted. Session 3273. Review 3272 findings C01 to C04. Clauses: ISO 32000-2 §7.3.8.2, §7.5.4, §7.5.6, §7.5.7, §7.5.8, §12.8.2.2.2.
Completes ADRs 9949 and 9961.

## Context

What an update changed was found by comparing the two cross-reference tables: an object whose entry stood where it stood was
unchanged. The entry is not what a reader reads. An object keeps its entry and reads otherwise where the object stream it is
packed in was replaced under the same number, where the stream's `/Length` is a reference and the referred number changed,
where the generation differs, where a stream's `/Extends`, a hybrid file's `/XRefStm` or a `/Prev` leads elsewhere, or
where a table declares an object without a readable entry and the reader finds it by its header. In each case the page showed
something else and the comparison said that nothing had changed.

## Decision

1. **After the tables are compared, every object whose entry did not move is read in both states by the reader the program
   shows the document with, `Document::get`, and compared by its generation and its value.** One that reads otherwise is a
   change like any other, a redefinition, and is ranked by what it is.
2. **An object neither table places, that a header places**, is compared in the same way.
3. **Where the signed bytes alone lead to no page**, nothing is compared: a reader recovers such a state by scanning, and
   what the signer saw is then not a function of what was signed. The answer is that the signed state is not comparable.
4. A cross-reference stream a hybrid section's `/XRefStm` names is one of the file's own tables, so it is bookkeeping as the
   others are.
5. Nothing of this runs where no byte follows the signed ones.

## Not chosen

A condition for each of the ways above: four were found by one review and three more while they were being closed, and each
new form of storage would need one more. Reading through one door closes the forms nobody has thought of, because a
reader who shows the change is the reader who finds it.

Comparing the bytes at each offset: the same bytes read otherwise where another object changed.

## Consequences

Judging a signature with an update after it reads the whole of the current file once more, beside the signed state, which it
read already. The readers are opened again every 64 MiB of objects, so what they keep is bounded. A signature that covers
the whole file costs what it cost.

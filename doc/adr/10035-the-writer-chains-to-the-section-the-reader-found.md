# 10035 — The writer chains to the section the reader found

Status: accepted. Session 3286. Review 3285 finding C02. Clauses: ISO 32000-2 §7.5.5, §7.5.6. Extends ADR 0379.

## Context

§7.5.5 puts `startxref` two lines from the end of the file. ADR 0379 has the reader look through the whole file where its last
two kilobytes hold none. The writer had a search of its own that stopped at those two kilobytes. A file with more than that
after its `%%EOF` therefore opened by its own table, took a person's edits, and was refused at the save as stating no
`startxref`. `scan-bad.pdf` is one, and two lists of refusals recorded that reason as a property of the file.

## Decision

The writer asks the reader's `xref::find_startxref`. The section an update's `/Prev` names is then the section the document was
opened by, always.

The answer is not kept from the opening. The search costs one read of two kilobytes for a file that obeys the clause. Any other
file costs one backward pass over bytes the update is about to copy whole. The writer therefore holds the file first,
which also names a file too large to hold as that and not as one without the keyword.

## Consequences

The bytes after the old `%%EOF` stay where they are, under the update, as §7.5.6 has every byte of the original stay.
`NoStartxref` is left for a document whose bytes state none and whose opening was still not a recovery, which no route is known
to reach.

# 10091 — A comparison in doubt reads its document again

Status: accepted. 2026-12-25. Review 3295, as audited by review 3304 (finding C08). Clauses:
ISO 32000-2 §12.8.2.2.2, §12.8.2.4 (and §7.3.10, §7.5.7 by way of ADR 10090).

## Context

ADR 9959 decision 1 says that where a reader of either state met a reference cycle or a bound of its
own, the two states are not comparable. ADR 10090 has since given an object stream that needs itself
one answer, so the cycle is no longer the thing to name; what is left is an object stream that needs
itself, which another program may read another way, and a reader past one of its own bounds, which
reads null from there on.

There was also a second mistake. The document at hand — the current file the viewer already holds —
may have met what no reader has one answer to because a *window* or an *earlier comparison* asked it
for something, and not because of anything this comparison rests on. Refusing on that counts the
reader's own spent allowance as the file's doing.

## Decision

1. **Both documents are asked, at the end, whether what they answered is the one answer any reader
   gives.** `reading::has_one_answer(document)` is true where the document met no object stream that
   needs itself and no row of them past the reader's depth
   (`has_circular_object_streams`) and has not spent its allowance for refused streams
   (`refuses_to_decode`). It is asked of both the signed and the current document a change is ranked
   from, not only of the pairs that put the unmoved objects beside each other: where an update
   restates every member of such a stream, no pair reads it.

2. **Where the comparison ended in `NotReadOneWay` and the current document at hand has no one
   answer, the file is read again.** That doubt may be what a window left there. `Comparison::of` runs
   the comparison once (`through`); on that refusal, and only where `has_one_answer(current)` does not
   hold, it opens the file afresh through `current.open_revision`
   and compares against the new document, whose answer is final: a doubt that is the file's is met again. `open_revision` opens with the file's own key, so a file
   under a password is opened again too. The reopen is counted (`steps::open`).

3. **The walk marks its own doubt.** `reach::ways` reads the signed revision through readers of its
   own and sets `is_doubtful` where one of them has no one answer; that ends the comparison as the two
   documents' does. Where no reader opens, the walk reads the signed document, which point 1 asks.

Where nothing was appended there is one state whatever it says (`is_one_state`), and the comparison
does not ask the question at all.

## Consequences

The comments in `reading.rs` now describe the reader as it is — an object that needs itself has a
value here another program need not give it — rather than the old reader, which read null from
wherever a cycle was entered. Tests: `what_reads_otherwise.rs` —
`an_object_stream_that_holds_its_own_parameters_is_not_compared`,
`a_stream_that_holds_its_own_parameters_is_not_ranked_from_either`,
`what_was_read_before_decides_nothing`, and `a_spent_allowance_is_not_the_files_doing`, which is the
test review 3304 found missing for the reopen.

Amends ADR 9959 decision 1.

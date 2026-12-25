# 10160 — The walk of the signed revision and the ranking are bounded at the files

Status: accepted. 2026-12-25. Review 3304 (finding C06). Clauses: ISO 32000-2 §7.3.4.2,
§7.3.8.2, §12.8.2.2.2. Amends ADR 10092, and ADR 9969's reading of a file held for its password.

## Context

ADR 10092 bounds two of the readings a comparison opens at four times the file: the pass that finds how far
each object reaches, and the pairs that put the unmoved objects beside each other. So a file whose
objects lie inside one another, as forty strings that no parenthesis closes do, is not read its number of
objects times over.

It left two readers without a bound, and said so. The walk of the signed revision (`reach::ways`) parses
every object the trailer leads to, to decide what each changed object is. The ranking (`classify`, and
`reach::still_reached` under it) parses the changed objects in both states. An update that writes every one of those
strings again leaves the pairs nothing to read, so the file decided whether the bound was met.

A third was found while this was checked. A pair was opened without the key, so a file held for its
password had none: its unmoved objects were read from the two documents at hand, which nobody counted.

## Decision

1. **One predicate, `reading::has_read_too_much(document, since)`**: whether a document has parsed more
   than four times its file since `Document::bytes_parsed` answered `since`. A document opened for
   one step starts at zero. The document at hand may have drawn pages for an hour, so what a step adds is
   what is asked of it.

2. **The walk has no answer where it is cut.** `reach::ways` answers `None` past that bound, or once the
   streams it entered come to `WAYS_THROUGH`, eight, times the file. The second count is for
   what `bytes_parsed` leaves out: the data of a stream whose `/Length` says how far to go is
   passed over and not parsed, and each 64 MiB of it costs the walk another opening of the file.
   A stream is entered once for each of the eight ways at the most, so streams that do not overlap stay within it.

3. **`reach::still_reached` answers `None` past the bound too.** `Evidence::of` and `classify` pass either
   `None` on, and the comparison ends with `NotComparable::NotReadOneWay`. Nothing is ranked from a walk
   that stopped, and there is no partial set to rank from.

4. **The changed objects are read once in both states before they are ranked**
   (`reading::are_read_within_the_files`), each document held to the predicate and the data of their streams to four
   times both files. A document keeps what it has read, so the ranking parses none of them again. Four
   times and not once, because a stream stated too long that runs into the next is a change the ranking
   names.

5. **A pair is opened by the key the document at hand was opened by** (`Document::open_revision`, ADR 10043),
   so a file held for its password is read, counted and bounded as any other.

6. **The document at hand is not the last word.** Where it read past the bound during a comparison that
   ended so, another thread drawing a page may have been part of it. `Comparison::of` opens the file again and compares
   afresh, as ADR 10091 has it do for a document with no one answer.

## Not chosen

**A cut walk marked `is_doubtful`, beside what it had found.** `Comparison::through` does not ask that of a file
nothing was appended to, so there a partial answer would have been used.

**One count for the whole comparison.** Its steps open documents of their own, and each is held to its
own file.

## Consequences

An honest file is compared as before. Its objects lie apart, so each is parsed about once in each
document. Over the 353 signatures of 306 signed documents in `doc/corpora`, `doc/pdf.js`, this tree's
fixtures and part of the crawled cache, 72 of them with an update behind them and each opened from
disk, no comparison ended with `NotReadOneWay`, and the most any step read was 1.98 times its file.

A comparison that ends so reaches a person as the refusals before it do: the report on the signature
gives the reason, and a request to see the document as it was signed is refused with it.

`still_reached`'s own bound is seldom the one that ends a comparison: the changed objects are read by then, and the
others were counted by the pass or the pairs. It stands because a comparison may open 64 pairs, each
with a count of its own.

Tests, all in `what_reads_otherwise`: `objects_that_run_over_one_another_are_not_compared` drives the walk,
the ranking and `still_reached` apart, `nor_are_they_under_a_password` the pairs of a locked file, and
`a_large_file_changed_in_many_places_is_compared` and `a_stream_reached_in_every_way_is_walked` are the honest
files.

## Still open

What is read before the two states are compared has no bound of its own: the signed revision's page tree as far
as its first page, and its form as far as the signature. The caller has read the same form in the document at hand to
find the signature.

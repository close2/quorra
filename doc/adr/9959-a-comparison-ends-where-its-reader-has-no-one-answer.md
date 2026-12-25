# 9959 — A comparison ends where its reader has no one answer

> **Amended by ADR 10091**: decision 1 no longer turns on a reference cycle — ADR 10090 gives an
> object stream that needs itself one answer — but on a stream that needs itself or a bound spent;
> both documents a change is ranked from are now asked at the end whether they read one way, and the
> current document is read again where its own doubt, not the file's, refused the comparison.

> **Amended by ADR 10090**: the "Not chosen" section — making an object stream answer one way
> whichever of its members is asked for first — is now built; a stream that needs itself, or a row
> of them past the reader's depth, reads null for everything named in an object stream.

> **Amended by ADR 10093**: decision 5 reaches a locked field's appearance: one whose own `/OC` names a
> group that moved is changed, and one that only draws with such a group, or that is shown under a
> widget its own layer hides, is undecided.

Status: accepted. Session 3269. Review 3284 findings C01, C02, C03, C06, C07 and C08.
Clauses: ISO 32000-2 §7.3.10, §7.5.7, §7.7.3.2, §8.11.4.3, §9.6.4, §12.8.2.2.2, §12.8.2.4. Completes ADR 9969.

## Context

ADR 9969 has both states read by the reader that shows the document. That holds where one question has one answer. The
review found three places where it has not:

- **The answer depends on what was asked before.** An object stream whose `/DecodeParms` is one of its own members is a cycle
  when it is reached through that member and none when it is reached through another. A reader that has spent its allowance
  for refused streams answers null from there on.
- **The page tree is asked by another rule than the comparison's.** A node without `/Kids` was a page for one and none for
  the other, which then scans the file.
- **There is a second reader.** Where a Type 3 font's `/CharProcs` does not parse, its entries come from the last header in the
  file that names the number, whatever the tables say.

## Decision

1. **Where a reader of either state met a reference cycle or a bound of its own, the two states are not comparable**, and the
   answer says so by name.
2. **A node that calls itself `/Pages` and has no `/Kids` is no page**, and the walk ends at the page reader's own bounds.
3. **A damaged object header an update appends counts as a change nobody can rank**, listed or not, where the object reads as
   null.
4. **What the streams hold between them is bounded by the two states' size.** Streams that do not lie inside one another
   cannot hold more. Past it the states are not comparable. The object streams a reader has expanded count towards
   what a pair of readers may hold, and a comparison opens 64 pairs at most.
5. **A locked field whose page left the page tree is changed, and so is one whose layer the default configuration now shows
   otherwise.** Where the lists alone do not decide it (a membership, `/AS`, `/Intent`), it is undecided.

## Not chosen

Making the object stream answer one way whichever member is asked first. It would make the window's answer one answer too, and
is worth doing for that; the comparison does not wait for it, since the same class has the exhausted allowance in it.

## Consequences

No line of the census of 1345 signed files moved. The search for damaged headers reads the whole file once for all its
signatures: 97 million instructions for the 8.6 MB of DSS-1523-2, whose comparison took 24 million before it.

Which text a page shows is asked by the reader of the page and by this comparison in two places. A third reader that scans
must be entered here too: `Document::damaged_dictionaries` is where to look for its callers.

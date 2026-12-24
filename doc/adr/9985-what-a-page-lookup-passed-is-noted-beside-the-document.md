# 9985 — What a page lookup passed is noted beside the document

Status: accepted. Session 3275. Answers ADR 9944's open question and moves its band. Clauses: ISO 32000-2 §7.7.3.1, §7.7.3.2, §7.7.3.4.
Code: `crates/pdf-model/src/page/passed.rs`, `crates/pdf-model/src/page.rs` (`Lookup`), `doc/checks/turn-path.toml`.

## Context

A lookup passes a subtree by its `/Count` and has to read each leaf, because only reading an entry says that it is a page. In a flat tree
of 4000 pages, finding the last one executed 6.37 million instructions, at every turn. A turn looks its page up at least five times: for
the page's events, its annotations, and the page itself.

## Decision

**A lookup notes, for each `/Kids` entry it passed, the pages it took off the countdown and the visits it was charged.** The next lookup
steps over the noted entries by a binary search in their running sums and reads on from there. The notes stand in `Document::derived`, as
every other reading made beside an immutable document does. Nothing is noted at the opening: page one reads the root and one entry.

**Only what a later page cannot change is noted**: a page, a subtree its `/Count` was believed for, an entry that is no node. A subtree
that was walked without holding the page has an effect that depends on the page asked for (the walk's bound and its cycles), so it is
marked and walked again.

**A node is noted by its place in the tree, not by its object number.** One object under two parents can close a cycle at one place and
none at the other.

**The notes hold 8 MiB at most** (`MOST_KEPT`), and past that a lookup walks.

Not chosen: an array of every page, built at the first turn. It costs the whole walk before the second page of a long document, and it
would have to say again what a wrong `/Count` means. Not chosen: remembering the last page found. It serves the next page and nothing else.

## What shows it

`tests/page_lookup.rs` counts nodes read: at most three for the last of a flat tree beside a page already found, and no more than three a page
for 300 pages in turn. The base read each earlier sibling.

The old and the new code were asked for every index of every document of `doc/`, three past the end included, ascending and then descending:
4572 documents and 33 872 pages, and 3622 documents and 28 975 pages of the cached corpora. The answers are the same in all of them.
Two of these hold a cycle, seven a page count that is no use, and twenty have their pages found by the scan.

## The band

`find_page_kinstructions` was 6303 .. 6432 over readings of 6367.38 to 6367.51. Six pairs of children now read 16.094, 16.098, 16.123, 16.123,
16.148 and 16.202 thousand instructions. The band is that range widened by one per cent and rounded outwards, 15.93 .. 16.37. The
spread is the hash seeds', which a smaller figure shows more of. No other band moves.

## What still walks

`Pages::index_of`, which turns an object into a page number, walks to it. It is asked when a link or a bead is followed, not at a turn; the
outline's and the destinations' page numbers are built once a document. Page labels do not touch the tree, and thumbnails use the lookup.

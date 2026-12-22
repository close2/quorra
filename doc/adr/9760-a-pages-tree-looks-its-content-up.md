# 9760 — A page's tree looks its content up instead of reading the page through

Status: accepted. Answers review 3215's A11.

## Context

A structure element names content items, and the tree needs of each item the sequences that carry its
identifier, the character codes in its range, the substitutions over it, the bytes optional content hid
and the language of each character. Each of these was found by reading the page's whole list. With *n*
elements of one item each on a page of *n* codes, that is *n* × *n* readings of every list, several times
over: once for whether the item is hidden, once for its name, once for its lines, once for its shapes,
and again for each element above it. The hidden bytes were worked out anew for every line request, and
an untagged page asked for its lines with one range per code. ISO 32000-2 sets no bound that keeps *n*
small; a page of a timetable has thousands of cells.

## Decision

The lists are put in the order of their keys once a tree, in `viewer_core::page_index::PageIndex`:

| Question | Before | After |
|---|---|---|
| the sequences an identifier names | every sequence | a search of the sorted keys (`ContentIndex`) |
| the codes of a range | every code | an interval tree (`Intervals`) |
| the substitutions over a range | every substitution | the same |
| the hidden bytes of a range | rebuilt from every code | built once, searched |
| the language of a byte | every substitution | one list of changes, searched |
| the skipped forms carrying an identifier | every skipped form | counted once |

A question then costs the logarithm of its list and what it finds. The answers are the ones the
searches gave, in the same order; the two indexes' tests compare them with the search itself.

The interval tree is there because sorted starts do not bound a search by themselves: one `/Lang` around
the page reaches over every code, and every code of a replacement text reads back as the whole of it.

A drag still reads the text layer through: it asks about one range, sixty times a second, and an index
built for one question costs more than the question.

Counted under callgrind over the tree's own function, on one page of cells that hold one letter each:

| cells | before | after |
|---|---|---|
| 480 | 64 M | 34 M |
| 960 | 199 M | 72 M |
| 1 920 | 688 M | 160 M |
| 3 840 | 2 538 M | 389 M |

Twice the cells cost up to 3.7 times the work before, and cost 2.1 to 2.4 times it now.

## What stays large

What an answer itself holds. An element's shapes are its descendants' too, so a glyph under *d* elements
is answered *d* times, and *d* is bounded by the depth of the walk. Many elements that all name one
identifier which many sequences repeat are each owed all of those sequences.

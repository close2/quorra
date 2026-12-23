# 9839 — Content below a cell off the page is looked for, and an uncounted table is one table

Status: accepted. Session 3238. Review 3237 findings C04 and C06. Clauses: ISO 32000-2 §14.7.5.4, §14.8.4.8.3, §14.8.5.7.
Amends ADR 9761, decisions 1, 2 and 4.

## Context

ADR 9761 counts the elements a continued table has off the page and promises that one holding content of the page after all is
still found. It looked among an element's own items and never below a cell. A cell that holds a paragraph which holds the
marked content is as ordinary as one that holds the content itself, and where the parent tree left the paragraph out it was
gone from the answer, which said it was whole.

It also remembered that the count had run out for the page and not for the table it ran out in. A table that begins and ends
on the page then stated no rows or columns, though its places need no other page, and its headers lost the axis §14.8.5.7
assumes.

## Decision

1. Below a cell off the page the elements are searched for content of the page and nothing else: no grid, no type read. One
   that has it joins the page's elements and the page is read again, as before.
2. The search has a bound of its own, as large as the count's. Sharing one would have taken the row numbers from tables of
   half the length, for elements that move no cell. Past it the page says that some of its structure may not have been found
   (`StructureCut::page_route`).
3. An element found this way is one of the page's from then on. If its `/P` does not lead back to where it was found, that is
   the disagreement the whole-tree walk answers, and it is said.
4. The tables whose elements went uncounted are kept by name, and only their cells state no place.

Treating a `null` in the parent tree's array as the disagreement was the shorter road, and was not taken: a producer writes
`null` for every marked-content identifier that is no structural content item, and each such page would be read from the whole
tree.

## Consequences

A page of a continued table whose cells hold elements reads those too, at every page of it. A cell's children were parsed
already to read its `/K`, so what is added is the reading of theirs. Counted over ADR 9761's own table, eight cells a row and
the last page of two asked for, in instructions of the whole run (the file opened, the page read, its tree answered):

| rows | cells holding | before | after |
|---|---|---|---|
| 1 200 | their text | 241.6 M | 241.8 M |
| 1 200 | a paragraph each | 381.1 M | 396.7 M |
| 6 000 | their text | 1 190.8 M | 1 191.6 M |
| 6 000 | a paragraph each | 1 884.0 M | 1 966.9 M |

A table whose cells hold their text pays nothing to speak of, and one whose cells hold a paragraph some four parts in a hundred more.

# 9761 — A table's rows on other pages are counted and not kept

Status: accepted. Answers review 3215's A10.

## Context

A page's tree is read from the elements §14.7.5.4's parent tree names for the page and what stands above
them (ADR 0325). Inside a table that pruning stopped, because ISO 32000-2 §14.8.5.7 assumes a header
cell's axis from its place in the grid, and a cell's place depends on every row before it. Every element
of every earlier page's rows was built as a node, dropped at the end, and counted against the 8192 nodes
a page may hold. A price list of a thousand rows of eight cells spent the bound before its last page, and
that page's rows and whatever followed the table were not in the tree. The listener was told that the
tree was cut, not that what was missing was in front of them.

## Decision

1. Inside a table an element off the page is **counted**: it takes its place in the grid
   (`TableStack::pass`), and no node is made of it. A cell off the page is not descended into, because
   nothing inside it moves a cell of its table.
2. An element counted that names a content item of the page after all is one the page's own route left
   out. The page is then read once more with it among the page's elements. It was found before because
   nothing was pruned there, and a file with an incomplete parent tree is still read.
3. A cell passed is a gap to the search for headers. Its headers are not looked for, and it is nobody's:
   a header on another page was already dropped from the answer. The search steps over the gap whole.
4. 65 536 elements are counted at most, a table of seven thousand rows of eight cells. Past it, cells
   state no row and no column, and the page says so (`StructureCut::table_rows`): a wrong row number is
   worse to be told than none.

## Consequences

The nodes of a page are the page's, so `MAX_NODES` is spent on nothing else. The time is still that of
every row of the table, at every page of it: reading one element without keeping it. Counted under
callgrind over the tree's own function, eight cells a row and forty rows a page:

| rows | page | before | after |
|---|---|---|---|
| 1 200 | first | 706 M | 183 M |
| 1 200 | last | 689 M, and none of its rows | 181 M |
| 6 000 | last | 768 M, and none of its rows | 850 M |
| 28 000 | first, with no bound in the way | | 4 020 M |

The bound is set where a turn costs what the most expensive one did before. Four thousand million
instructions, a second and more of waiting at every turn, would buy a table of twenty-eight thousand
rows its row numbers.

A header cell and a data cell of another page between it and a second header would have ended the search
at the first. With the data cell passed, the search goes on. It takes rows of one page around a row of
another, which no reading order gives.

Past the count nothing is looked at, so an element there that holds content of the page and that the
parent tree leaves out is not found.

An element with no identity of its own (a direct dictionary in its parent's `/K`) cannot be named by the
parent tree. It is read with its parent, as before, and does count against the page's nodes. So does
everything on a page that states no `/StructParents`.

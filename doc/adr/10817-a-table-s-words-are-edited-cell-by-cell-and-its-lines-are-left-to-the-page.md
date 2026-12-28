# 10817 — A table's words are edited cell by cell, and its lines are left to the page

Status: proposed, with `doc/questions/Q2948`: outside the smaller plan `A2948` took, so it waits for the look after stage 2. Session 3459. Clauses: ISO 32000-2 §14.8.4, §14.8.5. Stands on 10800, 10803, 10810.

## Context

**Elsewhere.** No manual read offers a new row in a table on a page. PDFelement recognises a table in order to take it out [W-guide]. Asked for a cell
or a row, users are told to change the Word file and to replace the page, which keeps links and fields [U-table1] [U-table2].

**How it goes wrong.** A figure that got longer pushes over the next column, since the program took the row for one line, or the column for one
paragraph.

**Better in a specialised tool.** A spreadsheet or Word. A person who has a table to *rework* wants it there; one who has a *figure to change* wants
to stay.

**Ours.** In tagged files cells are known with their rows and columns, and a cell's rectangle was worked out for the selection (ADR 1073). In others,
nothing.

## Decision

1. **A cell is the edge.** Where a line of 10800 lies in a cell, the cell is its frame: figures keep to the side they were set to (right, or the
   decimal sign), words wrap inside. Tab goes to the next cell, Shift+Tab back. That alone serves most wishes.
2. **Cells come from tags**; otherwise from ruled lines round the words; otherwise from columns of equal edges in at least three rows, and then the
   bar says *guessed*.
3. **The row grows** only if a person asks: *Make the row taller* moves what is below down, lines included, by 10810, as long as the page has room,
   and shows it first.
4. **A new row** is a copy of the row above with its lines, words empty, put below in the same way. **A new column** is not offered: everything would
   become narrower, and that is setting a table.
5. **For more**: *Take the table out…* gives CSV or the clipboard, as cells. The page can then be replaced (10826), and links and fields stay.
6. In a tagged file the new row gets its `TR` and `TD`.

**Systems.** The clipboard's kinds for cells on each system.

**Beneath.** Recognising cells is shared with extraction (rounds 3461 and 3462 name it as well). **Size:** 2 rounds for the first point on tags, 5 for
the rest.

**Scope.** 1 and 2 as 10800; 4 as 10803.

**Left to the owner.** Whether 3 and 4 are worth it. We would build 1, 2 and 5.

## Not chosen

*A table editor.* No manual read has one that works on a finished page, and the makers' own forums say why.

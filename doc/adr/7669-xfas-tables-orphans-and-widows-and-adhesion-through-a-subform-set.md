# 7669 — XFA's tables, a paragraph's orphans and widows, and adhesion through a subform set

Session 2933. Status: **accepted**. Context: ADRs 7605 (flowed layout), 7613 (pagination: the galley
and its cuts) and 7637 (leaders and trailers), `doc/todo/78` section 4b's tables slice. It reads XFA
3.3 pages 67, 290–292, 327–332, 357–358, 606, 681, 729, 800–803 and 844, and moves no ISO 32000-2
ledger row (Annex K's rows stay `implemented`; the layout is in none of them).

## What is built

- **The template** reads `colSpan` (pages 330, 606, 681, 729, 844; a positive integer or `-1`, zero
  forbidden), `columnWidths` (page 844; a measurement or `-1` a token) and `para`'s `orphans` and
  `widows` (pages 801 and 803; zero, the default, means one).
- **Tables** (`xfa_form::layout::table`, pages 327–332). Page 329's order is kept: the table is laid
  out at its cells' natural sizes, measured into a plan — a column's width is its stated width or,
  for `-1` and a column the list does not reach, its widest single-column cell; a row is as tall as
  its tallest displayed cell — that layout taken back, and the table laid out again with each cell
  allotted its columns' width and its row's height. A cell spans `colSpan` columns, `-1` the rest,
  and a cell after a `-1` is not displayed (page 330). `rl-row` puts the first cell in the
  rightmost column. A row is as wide as every column together, so a short row leaves its empty
  region on its right (page 329). A table member that is not a row lies where a row would and is not
  adjusted (page 332). A table nests in a cell; its plan is kept by its Form DOM node, so it is
  measured once however often the outer table is laid out.
- **Pagination** (pages 291 and 332): a row is kept in one content area unless its `keep` says
  otherwise; a table is cut between its rows as a `tb` flow is, and adhesion holds between rows. A
  table's overflow leader or trailer that is a row is laid against the table's columns, which is
  how a header row repeats (page 332: "A table subform may employ a row subform as a leader or
  trailer").
- **Orphans and widows** (pages 67, 291, 801, 803): a cut through a paragraph that leaves fewer than
  `orphans` of its lines above moves above the paragraph; one that carries fewer than `widows` below
  moves up a line at a time (page 1193's example: the third of four lines deferred). The XFA
  processor's override (pages 1192–1193: no more than one content area left empty) is ADR 7613's
  override of an object that will not fit two areas running, which already searches for the lowest
  cut that makes progress.
- **Adhesion through a subform set** (pages 357–358, Example 9.18): a subform set has no layout node
  (page 851), so its subforms are siblings of those beside it in the galley and ADR 7613's adhesion
  reaches through it unchanged. A test holds it.
- **A leader's own content** is laid out: `lay_members` read a container's members from the Form
  DOM only, so a leader or trailer instance — numbered after the Form DOM — was laid down without
  its draws and subforms. It now reads the instance as `lay_container` does.

## The choices, each a choice

1. **A cell's allotment is its fixed `w` and `h`.** Page 329 expands the cells and says "the visible
   representation of the object may extend beyond the allotted region"; the cell's content is laid
   out within the allotment as any fixed-size object's (page 275), so a multi-line field wraps at its
   column. Row heights are measured before the widths are allotted, page 329's order, so text that
   wraps taller in a narrower column extends past its row rather than growing it.
2. **A column only spanning cells reach** is "not well-defined and the resulting layout is up to the
   implementation" (page 331): it is as wide as its widest single-column cell — zero where it has
   none — and the table is named in `warned`.
3. **Page 332's splitting tolerance** for cells ("allowed some tolerance") is a permission with no
   amount; a split row's cells meet ADR 7613's consensus exactly, which the permission allows.
4. **A header row's `-1` columns are the table's**: the leader is not one of the table's rows, so
   its cells do not widen a column; they take the table's widths.
5. **A row outside a table** — page 327 lets none exist — is declined by name and its cells placed
   left to right at their natural sizes, unless it is a table's overflow leader or trailer.
6. **A row's own `hAlign`** in its table is the `tb` alignment of page 282; with every row as wide as
   the table it moves nothing unless the table is wider than its columns.

## What is not done

A header row laid by a break rather than an overflow takes no table's columns, and a leader
instance two tables share is laid once, against the first table's columns. Rows spanning rows are
not a construction: page 331 says "XFA does not provide support for cells spanning more than one
row".

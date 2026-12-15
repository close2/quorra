# 7613 — XFA's pagination: content areas, pages, breaks and `keep`

Session 2926. Status: **accepted**. Context: ADR 4278 (the positioned layout), ADR 7581 (`para`),
ADR 7605 (flowed layout), `doc/todo/78` section 4b's pagination slice. It reads XFA 3.3 pages
269–270, 288–332 (tables at 327 excepted), 360–363 and 632–636, and moves no ISO 32000-2 ledger row
(Annex K's rows stay `implemented`; the layout is in none of them).

## What is built

`xfa_form::layout::paginate` pours a flowing root subform into its first page set's content areas,
and `template::pagination` reads what that needs (`keep`, `breakBefore`, `breakAfter`, the
deprecated `break`, a page set's `relation`, a page area's `pagePosition`, `oddOrEven` and
`blankOrNotBlank`, and each `id`):

- **Overflow** (pages 290–295): the next content area of the page in document order, then a new
  page; text split below a line (page 291), a barcode, figure, image, widget or rotated text never
  split, no split within a top or bottom margin, a container split only where all its members agree
  (page 294's consensus); an object that cannot split moved whole; one too tall for the empty
  content area and the next overrides the boundary (page 295).
- **Pages** (pages 296–310): `orderedOccurrence` by each page area's and the page set's `occur`, a
  pure-boilerplate page area laid down as reached and limited to one where unlimited (page 298),
  minimums met with empty pages (page 301), exhaustion warned and the pages kept (page 300);
  `simplexPaginated` and `duplexPaginated` by `pagePosition` `first`, `rest` and `any`, `oddOrEven`
  and `blankOrNotBlank`, and termination's `last` and `only` (pages 306–308).
- **Breaks** (pages 269–270, 296, 305 and 360–362): `contentArea`, `pageArea`, `pageEven` and
  `pageOdd`, a `#` target, `startNew`, a filler page between pages of the wrong parity, and the
  start taken from the root's or its first subform child's before break.
- **`keep`**: `intact` with page 292's defaults (a draw kept, a subform in a positioned container
  kept, a field and a flowed subform free), and `next` and `previous` (pages 311–314).

## The choices, each a choice

- **A galley and its cuts.** The root subform is laid out once, as tall as its content, and cut.
  Page 280 abuts each flowed member to the one before, so moving what follows a cut to the next
  content area moves everything after it by one distance: deferral is the cut at the deferred
  object's top, and the cut found by page 294's creeping consensus is the same split page 290
  describes. A later content area of another width does not reflow what was laid out, because a
  content area's width bounds nothing a flowing container's width is read from (ADR 7605).
- **A fragment keeps the margin on its own side.** Pages 290–291 forbid a split within a margin;
  the first fragment keeps its top margin and ends at the cut, the last starts at the cut and keeps
  its bottom margin, as page 293's figure draws subform D.
- **The split is at the line above's descender.** Page 291 splits "below any line, at the
  position of the lowest descender"; a cut that would cross a line moves to the bottom of the line
  above it, or to the line's top where none is above.
- **The root subform is not kept intact.** Page 292 keeps a subform whose container is
  positioned; the root's container is the content area, and pages 292–296 pour a flowing root
  across content areas, so the default does not reach it.
- **The start's break is satisfied by the start.** Page 296 starts on the page the root's (else
  its first subform child's) before break names; Example 9.22 (pages 361–362) shows a blank first
  page for the same template. Page 296's rule is the later one ("added in XFA 2.5") and is followed.
- **`startNew`.** A targetless break to a content area or page always moves (pages 270 and 632); a
  break with a target, or to an odd or even page, is satisfied where the layout already is unless
  `startNew` is 1 (page 634, and page 306's Example 8.27).
- **An ordered break backwards begins a new instance of the page set.** Page 360's "shortest
  route" gives no way back to an earlier page area of the same instance.
- **`only` that does not fit falls to `last`.** Page 308 ranks `only` above the others and says
  nothing of a failed `only`; the page is then the last page, and page 306's processing applies.
- **The overriding cut is the lowest that makes progress**, found by halving, since the cut is
  monotonic in the height it may reach; page 295 forces the object down and nothing more.
- **A run of three page areas of no content area** ends a qualified page set: its state (first or
  not, odd or even) has then repeated, and page 304 leaves the outcome a fatal error.

## What it does not decide

Declined by name: overflow, bookend and break leaders and trailers (pages 314–326), a nested page set
(page 309), a break inside a positioned or tiled container or on a subform set, a target named by a
SOM expression, and a break decided by a script. Not read: `orphans` and `widows` (page 291),
adhesion through a subform set (page 357), sibling page sets chosen by `relevant` (page 308), and
the border's `break` (page 294), which is drawing's. Tables and rows (page 327) are their own slice.

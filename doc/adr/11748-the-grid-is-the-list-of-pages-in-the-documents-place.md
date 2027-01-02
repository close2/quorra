# 11748 — The grid is the list of pages in the document's place

Status: accepted. Builds item 1 of ADR 10822, whose choosing is ADR 11705. Clause: ISO 32000-2 §12.3.4.

## Context

Pages are put in order where many are seen at once. ADR 10822 wants one thing in two sizes: no second view with habits of its own.

## Decision

*All Pages* in the *View* menu, or a double click on the edge between the panel and the page, moves the list itself into the page's place. In GTK
and Qt it is the same widget under another parent. What is chosen, the page the keyboard is on, the keys and the line beneath are the same because
nothing was made twice. `viewer_host::page_grid` has the rules.

- **The window's tools and its line stay**, so that what a deletion says and its *Undo* are seen in the grid as well.
- **Escape goes back to the page that was being read; Enter or a double click goes to read that page.** With several pages chosen the first Escape
  takes the choice back, as in the list.
- **Larger and smaller** by the slider beneath the grid, from 96 to 640 logical pixels for a page's longer side, by Ctrl and the wheel, by two fingers,
  and by the keys and commands that make the page larger: what they are about is what is in the page's place. The size is the window's and lasts as long
  as it does.
- **A page stands in a place of one size**, whatever its own shape, in its middle. A landscape page among others does not move its neighbours.
- **Another document, another panel, or a presentation** ends the grid of this one. A document opens to be read.
- The second press of a double click is for the page of the first, though the first may have scrolled the list beneath the pointer.

### 5,000 pages

Opened by the command in a document of 5,000 pages, and of 42, under software drawing, from the key to the last change on the screen, the first time
and the times after: `quorra` 0.88 s and 0.17 to 0.20 s (0.56 s and 0.10 s), `quorra-gtk` 0.80 s and 0.33 to 0.40 s (0.65 s and 0.13 to 0.23 s), `quorra-qt`
0.85 s and 0.08 s (0.85 s and 0.08 s). The first time is the drawing of a dozen to twenty pages and not their number. GTK took two seconds until the grid
was told how many columns there is room for: it makes thirty rows of cells of as many columns as it may have, seen or not.

## Consequences

A narrow window has one or two pages beside one another, and no page is wider than the window. Over the C interface a caller moves its own list:
`QUORRA_ACT_ALL_PAGES` says what is asked, `quorra_window_grid_give` answers. The Windows window has no grid yet and shows its panel for the
command. `quorra`'s own window has no node for its slider on the accessibility bus; the keys size the grid there.

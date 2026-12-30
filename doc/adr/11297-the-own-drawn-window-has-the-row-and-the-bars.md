# 11297 — The own-drawn window has the row and the bars

Status: accepted, 2026-12-29. Builds ADRs 10752, 10757 and 11296 for `quorra`. Amends ADR 11127 (this window has the small form alone) and ADR 6189 (it now has a tool
bar to hide). Clauses: ISO 32000-2 §12.2 (`/HideToolbar`). Context: `doc/questions/A2948`. Code: `crates/viewer-ui/src/chrome/tools.rs`,
`crates/viewer-ui/src/bin/quorra/tools.rs`.

## The question

This window draws its own controls and had no row: page, size, task and tool stood in its title or nowhere. What of the toolkits' row does it take, and what must it make itself?

## Decision

1. **The same description.** Places, lamps, reasons and both fields come from `viewer_host::tools`; this window measures and paints. It has the plain form alone: a ribbon drawn by hand is a
   toolkit written by hand.
2. **The row runs over the whole width**, 38 logical pixels high. The page, the panel and the find bar begin beneath it from the first frame, so nothing is laid out twice for it. That
   frame has the row's ground alone; the tools come in the next one, since page one waits for no button.
3. **What a toolkit gives and this window makes**: a tip after half a second of rest, beside the control and for the keyboard too; a double click within 400 milliseconds, which keeps the
   tool; the lists of the task and the sizes in the window's own list; a field that takes letters, arrows, Home, End and Backspace.
4. **F6 goes round**: page, row, bar, line, page. Within a row the arrows move and Enter presses. A screen reader is told each control's name, role and state.
5. ***More* in the row opens *Find a Command…***, which has every command and needs no menu bar. *More* in a bar lists the rest of that bar.
6. **It is hidden** by *Tool Bar*, by a full screen, and by a document's `/HideToolbar`.

## What it costs

38 pixels of the page's height in every window. In a window 420 pixels wide the task, *Highlight* and *Text Box* are behind *more*, by ADR 10757 point 6. Drawn
with the first frame, the tools made its scene about two milliseconds dearer on a loaded machine, and `launch_path` counts no control of a window: hence point 2.

## Not chosen

*The whole row in the first frame*: no frame would pass between the page and its tools, and the page would come later for it. *A menu bar as well*: `quorra` has the search, the list on
the right button and the row, and a fourth place would hold nothing of its own.

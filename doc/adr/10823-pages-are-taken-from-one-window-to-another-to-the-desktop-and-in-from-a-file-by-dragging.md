# 10823 — Pages are taken from one window to another, to the desktop, and in from a file, by dragging

Status: proposed, with `doc/questions/Q2948` for the owner's word on the plan. Session 3459. Clauses: ISO 32000-2 §7.7.3, §7.5.6, §12.7.4.2, §7.6.4.2. Stands on 10822.

## Context

**Elsewhere.** Acrobat: tile the two windows, drag [A-between]; insert from a file, the clipboard, a scanner, a web page, an empty page; extract to
one file or one for each, with *delete afterwards*, without bookmarks [A-extract]. Preview: drag to the other window, or **to the desktop: a new
file** [O-preview]. Tungsten shows several documents in one view and moves pages between them [T-assembly]. Splitting by count, size, bookmarks
[A-split] [X-split], or where a text at a place changes [O-visual].

**How it goes wrong.** Two forms with a field *Name* become one field, and one value fills both. A dragged page loses its bookmarks. A person extracts
and wonders if the page is still in the first.

**Better in a specialised tool.** Preview's desktop: no command, no dialogue, no name to think of.

**Ours.** Insert, delete and replace pages in place by an update (`crates/pdf-transform/src/update.rs:179`), merge and split with links, labels,
fields and layers carried (`merge.rs:258`, `split.rs`). A file system face that shows a document's pages as files does it from the outside already. No
window does.

## Decision

1. **Drag from the grid or the Pages panel** to another tab, window or grid: **copies**, with Shift **moves**; the pointer says which. (In Acrobat the
   drag moves and copying is a menu [A-between].) In a tab strip a tab opens when one waits over it.
2. **Drag to the desktop or file manager: a new PDF**, named *report, pages 3 to 5.pdf*. One page, or several as one; with Alt one file for each.
3. **Drag a PDF or a picture from the file manager into the grid**: its pages land at the line. *Insert…* in the menu does the same, and has *empty
   page, the size of this one*.
4. **The clipboard** carries pages between our windows (10841).
5. ***Split…*** shows the grid with cuts between pages as scissors: *every 10*, *at each first-level bookmark*, *at most 10 MB*, or by a click in
   between, and *where this text changes* by marking the text on one page. What comes out is listed with names one can change. Then it writes.
6. **What crosses with a page** is what `merge.rs` carries. **Fields of the same name** are told: *“Name” is in both*, with *keep apart* (the default:
   the incoming get a new parent name) or *one field*.
7. The reader's levels for *assemble* and *extract* are asked of the document the page comes **from** and the one it goes **to**.
8. A new file is written by the same clean writer the batch tool has.

**Systems.** Dragging files out: a promise of a file on macOS and Windows, written when it lands; on Linux by the file list of the desktop, written
beforehand to a directory of ours.

**Beneath.** 10822's order holding pages of another document. A confined window hands the pages' bytes, not a path. **Size:** 5 rounds.

**Scope.** In scope as assembling.

**Left to the owner.** Nothing.

## Not chosen

*Moving as the default*: one finds out too late that the first file has lost them. *Pages from the web or a scanner*: other subjects.

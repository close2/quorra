# 11749 — Pages move where they are let go, by the arrows and through the clipboard

Status: accepted. Builds item 3 of ADR 10822 on the deeds of ADR 11675 and the choosing of ADR 11705. Clauses: ISO 32000-2 §7.7.3.2, §12.3.4.

## Context

Pages could be moved by commands, one place at a time. A person who puts a document in order takes hold of pages and puts them somewhere, and one
who works without a mouse has to have the same.

## Decision

`viewer_host::page_choice` has the rules for the list and for its grid. A window says where the pointer is and draws what it is told.

- **A drag carries the pages that are chosen.** A line stands where they would land, and their number beside the pointer. The place is the nearest
  page, before it or behind it by the half the pointer is in: from side to side where pages stand beside one another, else from top to bottom. Past the
  side of the list they land nowhere. Near its upper or lower edge the list scrolls on, faster the nearer. Escape calls the drag off and keeps the
  choice.
- **What changes nothing is not done.** Pages let go where they stand make no step to undo.
- **Keys, while the keyboard is in the list**: Alt with an arrow moves the chosen pages by one place or by a row; `R` turns them to the right and
  Shift+`R` to the left; Delete deletes them; Ctrl+X, Ctrl+C and Ctrl+V cut, copy and paste. Over the page each of these keys means what it did.
- **Cut pages stay where they are, paler, until they are pasted.** Nothing is lost by a cut that is forgotten, and Escape ends it. A paste goes behind
  the last chosen page. A cut is pasted once and a copy as often as is wanted. The line beneath the list says what is cut or copied, which a screen
  reader has too. What is carried follows its pages through other changes, and is this document's only: another document's pages are a later step.
- **A copy put in its place is one deed**, `PageDeed::CopyBefore`, and one step to undo: a duplicate, and then a move of it.
- **Every one of these goes to the pages chosen and says so in the command** (`WhichPages::These`), so that what is done is what was marked.

### What led there

A deletion that breaks links or takes bookmarks with it says so once on the line above the page: *4 links and 1 bookmark led there.*, with *Show* and
*Undo*. *Show* goes to the first page with such a link and closes the grid, since a link is looked at on its page; where only bookmarks went there is
nothing to show. The next change of the pages takes the line away, as its numbers are about pages that stand elsewhere then, and an undo does because
it is no longer true. `Event::PagesRearranged` carries the numbers and the pages, so that each window makes the line from one sentence.

## Consequences

Over the C interface: `quorra_window_pages_drag`, `quorra_pages_edge_scroll`, `quorra_window_page_key_alt`, `quorra_window_page_is_cut` and
`QUORRA_KEY_X`. The line above the page lies over the first row of the grid as it lies over a page, until it is closed.

GTK's theme puts twelve pixels round every box in a grid, which was forty-eight beside a page on its side and took a column away when one was turned.
The rows leave them out, and the list in the panel shows more pages for it.

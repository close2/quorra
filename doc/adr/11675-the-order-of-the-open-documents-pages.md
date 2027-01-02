# 11675 — The order of an open document's pages is part of the view state, and a page has a name that is not its number

Status: accepted. Builds the part of ADR 10822 called *Beneath*. Clauses: ISO 32000-2 §7.7.3.2, §7.7.3.3, §7.7.3.4, §7.5.6, §12.3.2.2,
§12.3.3, §12.4.2, §14.12.2.

## Context

A person deletes, moves, turns and duplicates pages of the document they have open, and every one of these can be taken back. The file does not
change until it is saved. `Document` is immutable, `interpret` is a function of the file, the view state and what the person did, and everything
in this program that speaks of a page says a number.

Until now one number served two questions: *which page of the file* and *which page of what is open*. Pages that form data adds come behind the
file's, so both had the same answer for every page of the file. With an order they differ.

## Decision

### Where it lives

In `ViewState`, as one value with the pages an import added (`view/added_pages.rs`), because the two answer one question: what pages are open.
`ViewState::pages_of` stays the one way to ask for them (ADR 10227), so what asks that way has the order without a change. What a save writes
(`Work`) and what an interpretation reads (`Drawn`) hold that value already.

**No order is no cost.** The value is `None` until somebody changes the order, and `Pages` then does what it did, by one test.

### Two numbers, two types, and a name

| | type | who says it |
|---|---|---|
| the page's place in what is open | `usize` | every command, event, query, window, the C library, the confined protocol |
| the page's place in the file's tree | `page_order::PageOfFile` | the file's page labels, the writer of the tree |
| the page itself, wherever it stands | `page_order::PageSource` | the edit log, and everything that follows a page when the order changes |

The view's number stays a bare `usize`. It is what hundreds of places hold already, and all of them mean what is open; a type around it would
change every one of them and the wire, and find nothing. The file's number is the rare one, and it is the one with a type: it is made in
`page_order.rs` alone, its number is not public, and only an order turns one into the other. `Pages::new` answers for the file, and a test
writes down each place that asks it and why.

`PageSource` is `File(PageOfFile)` or `Added(n)`. An added page is an object of the document's `Supplement` (ADR 10082), which can come from
another file. So an order can hold the pages of another document with no further kind of page: 10823 and 10967 add pages and place them.

### The four deeds

Each is one entry of the one log and names its pages by `PageSource`, so a replay does the same whatever number a page has had since.

- **Delete** takes places out of the order. The page stays in the document's memory. The last page cannot be deleted: Table 30 wants at
  least one entry in `/Kids`.
- **Move** takes pages out and puts them, in the order they stood in, before one other page or at the end.
- **Turn** adds quarter turns to the place. Table 31's `/Rotate` is the sum.
- **Duplicate** makes a page object and a copy of each annotation on it, as the page stands with what a person did on it, in the supplement,
  and puts it behind the original. Streams and resources stay the original's, by reference. `/StructParents` and `/B` are left out, as an
  import leaves them out. **A page with a form's fields is not duplicated, with a sentence**: §12.7.4.2 makes two fields of one name one
  field, and which the person wants is a question (ADR 11058).

A document divided into parts (§14.12) is turned only. §14.12.2 has each page in the range of exactly one part, and a range is a first and a
last page; what a move means for it is not for this program to guess.

### What each place that speaks of a page says

- **Page turn, thumbnails, printing, presentation, accessibility, annotations, fields, the list of comments, finds, signature marks, words
  for scripts, the C library, the confined protocol**: the view's number, through `pages_of`. What was read under an old number is thrown
  away when the order changes. That is a page read again, not a document opened again.
- **The page in front, the way back and forward, the selection**: they follow their page. Where the page in front is deleted, the one that
  took its place comes in front, or the last. Undo puts the deleted page back where it stood and leaves in front what is in front: the
  window does not jump.
- **Destinations, links, bookmarks**: they name a page object, so they find it where it stands. One to a deleted page goes nowhere, as
  §7.3.10's null does.
- **What a deletion breaks is told once**: links on the pages that stay and bookmarks that led there are counted. Links stay, as the file has
  them. Bookmarks to the page go with it; one with others under it stays, as a heading that leads nowhere.
- **Labels (§12.4.2)**: where the file states none, or one range of decimal numbers without a prefix, labels only count, and count on. In every other
  case a page keeps its label, and a duplicate has its original's.
- **The place kept for next time** is the view's number. After a save it is the file's as well; without one the file never had the
  order, and the nearest page there is comes up.

### What a window is told, and the commands

A window hears `Event::PagesRearranged` once the order is another, by a deed, by Undo or by Redo, and asks again for every list that
speaks of a page by its number. The commands are entries of the one table of `viewer-host`: *Rotate Pages* with *Quarter Left*, *Quarter
Right* and *Half Way Round*, *Delete Pages* (Ctrl+Shift+D), *Duplicate Page*, *Move Page Up* and *Move Page Down*. Each window reads that
table, Windows through `quorra_window_menu_choose`, so the C interface gets one more event and no new call. *Quarter Left* and not *Left*:
no name stands twice in the table, and *Rotate View*, which turns nothing in the file, has *Left*.

The commands are for the page in front. `Edit::Pages` takes a set of pages already, which the grid hands it.

### Saving

By §7.5.6's update. `page_tree_edit::arrange` reads the tree, keeps the longest run of pages that stand in the right order already where they are,
and moves the others behind their new neighbour. So a page moved in a document of a thousand rewrites that page and two nodes with those above
them. A page that gets a new parent gets Table 31's four inheritable entries from where it stood. A node left without children goes. A
deleted page's object is freed. `/PageLabels` and the chain of bookmarks are written only where they change. A tree whose counts are wrong is not
taken apart: all pages are then put directly under the root.

**The producer's bytes stay in the file, and with them a deleted page's.** An update cannot take them out; the clean copy does, since
it holds only what the catalog leads to.

### Restrictions

`restriction::Operation::Assemble` (Table 22, bit 11), asked where every edit is asked. A certification that allows no such change is asked beside
it (ADR 11520). A signature that is broken by any change says so as for any other.

## What it costs

- Every page shown is read again after a change of order. Undo of a deletion in a large document is the time of the pages on the screen.
- Counting what a deletion breaks reads the annotations of every page once, at the deletion.
- A list of structure elements (§14.7) keeps those of a deleted page; they say nothing then. A claim of ISO 14289 is withdrawn by the save,
  with the reason. The batch tool takes them out (ADR 7469), and bringing that half here is work left.
- **What was done to the marks of a page goes with the page.** A save asks that every edit is held (ADR 10338), and does not ask it of a page
  taken out.
- The side panel is filled anew after a change of order, and its list of pages begins at its top again.
- A field whose every widget was on a deleted page stays in the form with its value, as with the batch tool.

## Not chosen

*An order in `viewer-core` beside the view state.* Then `pages_of` would answer another thing than what is open, and every reader below that
crate, the writer first, would need it handed in.

*A type for the view's number.* See above: it would be the common one that has the name, and the rare one would be bare.

*A snapshot of the order in the log.* An entry taken out from the middle (ADR 11257) would put back an order that later entries do not fit.

*Every page directly under the root at each save.* Shorter to write, and it rewrites a thousand pages because one moved.

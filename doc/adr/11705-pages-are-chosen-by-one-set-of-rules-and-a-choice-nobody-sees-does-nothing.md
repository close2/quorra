# 11705 — Pages are chosen by one set of rules, and a choice nobody sees does nothing

Status: accepted. Builds the choosing of ADR 10822 in the list of pages; its grid and its dragging are not built. Clauses: ISO 32000-2
§7.7.3.3, §12.4.2.

## Context

`Edit::Pages` (ADR 11675) takes a set of pages, and every window sent it one: the page in front. A person who wants to delete twelve pages has to
say which twelve. Three toolkits have lists in which several rows can be chosen, each with rules of its own for Shift, Ctrl and a drag, and
quorra's own window has none. The list of pages was also built again after every change, and began at its top.

## Decision

### The rules are in one place

`viewer_host::page_choice::PageChoice` holds which pages are chosen, where a choice made with Shift begins, and the page the keyboard is on. A
window says what was pressed and shows what the choice answers. The toolkits' own ways of choosing are switched off: GTK's list keeps a selection
only as a picture of this one, and Qt's has none. A rule is tested once and a page chosen with Shift in one window is the page chosen with Shift in
every other, and over the C interface.

The rules are those of the file managers people know: a press chooses one and shows it, Ctrl takes one in or out, Shift goes up to there, both
together add a stretch; a press on one of several chosen waits for the release, since it may be the beginning of a drag. A drag that begins beside
a page goes round pages and chooses what it touches.

### One page chosen by going to it is the page in front

It goes with the person as they read on, so that *Delete Page* is always about the page they see. Any other choice stays as it was made.

### A choice nobody sees does nothing

With the list put away, or another list in front, the commands are for the page in front. Twelve pages chosen an hour ago would otherwise be
deleted by someone who sees one. The choice itself is kept, and is there when the list is.

### The commands say how many

*Delete 3 Pages*, in the menu, the ribbon's tip and the search of commands, where a number typed among the words finds the command as well. A line
under the list says *3 of 42 pages chosen*, and a screen reader has the same words.

### After a change the list stays, and something in it is chosen

`Event::PagesRearranged` says where each page went, and the choice goes with the pages. A deletion takes all that was chosen; then the page that
stands at that place is chosen, whichever is in front. The alternative was to fall back to the page in front. It would have sent the list to another
place, and a second press of the key would have deleted a page that is out of sight. Pages that come back with an undo are chosen, as they were when
they went, where the list is on the screen.

A list in a window gains or loses rows at its end and fills the others again, so the toolkit has no reason to move.

### *Choose Pages*

*Every Page*, *Odd Pages*, *Even Pages*, *Pages of the Same Size*, *Empty Pages*, *Page Range…* and *The Other Pages*.

- *Odd* and *even* are by where a page stands, not by its name: they are for sheets printed on both sides.
- *The same size* is `/CropBox` turned by `/Rotate` and multiplied by `/UserUnit`, as a person sees it, to within one unit: programs write one size of
  paper in inches, in millimetres and in whole points.
- *Empty* means that nothing is drawn: no letter, no line, no picture, no annotation. A scan of an empty sheet is a picture and is not empty. Calling
  it so would be a guess, and the command beside it deletes.
- A *range* is read by the names the document gives its pages, which is what stands in the list, and by number after them.

The sizes and the empty pages are read on a thread of their own (`viewer_core::PagesReader`) and chosen together when all are known. Nothing of this
runs before a person asks, so a document nobody rearranges pays nothing.

## Consequences

- The confined protocol carries one event more, and its number is one higher.
- The C interface has eight calls for it. The Windows window makes them as well (ADR 11755).
- A rectangle in Qt's list chooses only rows it touches, and a row without a picture is as wide as its name.

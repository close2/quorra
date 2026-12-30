# 10752 — A tool for each task, and no mode that replaces the window

Status: accepted, built by ADRs 11164, 11296 and 11297 (`doc/questions/A2948`), in the smaller plan. Session 3458. Follows ADR 10750.

## Context

**Elsewhere.** New Acrobat: a list of tools at the left, each with its own bar, and *All tools* to go back. PDFelement and Nitro: one tab for each
task. Papers, the plainest of them, has a switch *edit* in its header bar, and a bar with that task's tools appears. Preview and the browsers: one row
of marks, no state at all. ([`menus-compared.md`](../products/menus-compared.md).)

**How it goes wrong.** Where a task is a state, a click means something else than a minute ago, and one must know how to get out. In Acrobat a bar
floats over the page and can be neither hidden nor made small. A person there writes that the key D gives a speech bubble and never the pen.

**Better in a specialised tool.** Not found among the programs read.

**Ours.** No tasks. A tool is armed by a letter (T, M, E) and nothing on the screen shows which is armed but the pointer and a note.

## Decision

1. **The task is a choice in the row: Read, Comment, Edit, Pages, Form, Sign, Document.** It changes one thing: which bar stands beneath the row. In the
   ribbon the same seven are the tabs (11127), and all below holds for them too. *Document* has the work on the whole file: combine, split, make smaller,
   recognise, archive, check. The contents
   of each bar are in the maps.
2. **It locks nothing.** Marked words can be copied and highlighted, links followed, fields filled whatever bar is up. The one task that shows
   something else in place of the page is *Pages*, the grid (10822), and Enter on a page goes back to it.
3. **One tool is in the hand at a time**, and the bar and the pointer show it. A tool used once puts itself down; on a double click it stays. The last
   colour, width and stamp come back with it (10831).
4. **Esc goes back one step at a time**: the thing being made, the tool, the bar. It never leaves a document or loses work.
5. **A tool chosen from the menu, by a letter or by the search brings its bar with it**, so all ways end at the same screen.
6. **Nothing of ours lies over the page unasked.** The bar at marked words (10829) appears after marking with the mouse, beside the words, and goes
   with the next move; one switch turns it off.

**Systems.** macOS: the bars are rows of the toolbar. GNOME: the task is a button in the header bar with a menu of seven. In a narrow window the bar
shows its first tools and *more*.

**Beneath.** A state in `viewer-host`, neither in the document nor in `viewer-core`. **Size:** 1 round for the row and the bars of Read and Comment;
each other bar comes with its first tool.

**Scope.** None.

**Left to the owner.** Nothing.

## Not chosen

*Tabs of a ribbon as the only form*: a reader pays for them with a tenth of the page; they are offered beside the row (11127). *An edit mode* that changes what a click on the page means for everything else: point 2 is
there to prevent it. *No bars, menu only*: twenty kinds of drawing want to be seen.

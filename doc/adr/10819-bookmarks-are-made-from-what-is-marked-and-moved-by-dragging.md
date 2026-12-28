# 10819 — Bookmarks are made from what is marked, and moved by dragging

Status: proposed, with `doc/questions/Q2948`: outside the smaller plan `A2948` took, so it waits for the look after stage 2. Session 3459. Clauses: ISO 32000-2 §12.3.3, §12.3.2.3, §14.8.4.

## Context

**Elsewhere.** A button in the bookmark pane makes one of the present view, named by the marked words if there are some [X-bookmarks]. From headings
by font, size or pattern [X-autobook] [N-book]; from a text file; a contents page from them [X-toc]; find and replace in the names, and a check for
dead ones [X-thumbs].

**How it goes wrong.** Many files of three hundred pages have none, and the automatic ones ask a person for font names and sizes. A bookmark remembers
the zoom one happened to have.

**Better in a specialised tool.** SumatraPDF makes them in one entry of its *Edit* menu [O-sumatra]. Word processors make the outline from the
headings and nobody thinks of it.

**Ours.** The Contents panel shows them and goes there. Split and merge write them (`crates/pdf-transform/src/merge.rs`, `split.rs`); no window
changes one.

## Decision

1. **Mark a heading, Ctrl+B** (*Add to contents*), and it stands in the panel at the right place by page and height, under the heading above it. With
   nothing marked it takes the first line at the top of the view and opens the name for typing.
2. **In the panel**: double click or F2 renames, drag moves and nests with a line that shows where, Delete takes it out with what is below it after
   saying how many. Undo for each.
3. **The target is the place, not the zoom**: the page and the top edge, zoom left as the reader has it. Older ones are left as they are. *Lead here
   instead* is in the menu.
4. ***Make contents from the headings…*** proposes in 10802's list. In a tagged file it takes the headings the producer named. Otherwise it takes the
   three sizes larger than the running text and shows a line of each as *First level, second, third*, to be ticked. No font names.
5. Targets in tagged files are written as structure destinations as well (§12.3.2.3), so they last when text is set again.
6. **A contents page** is not offered.

**Systems.** Cmd+Alt+B on macOS, where Cmd+B is bold.

**Beneath.** A writer of the outline as an edit; its reader is `crates/pdf-model/src/outline.rs`. **Size:** 2 rounds, 1 for the headings.

**Scope.** Not marks on a page. The sentence on what a user does would name *a bookmark*, or it is read as covered: ask once, with 10827 and 10837.

**Left to the owner.** That reading.

## Not chosen

*A page of contents*: composing a page. *Import from a text file*: for the batch tool, if anybody asks.

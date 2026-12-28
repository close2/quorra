# 10822 — Pages are laid out as a grid in the document's own place, and every move can be taken back

Status: proposed, with `doc/questions/Q2948` for the owner's word on the plan. Session 3459. Clauses: ISO 32000-2 §7.7.3.2, §7.7.3.4, §7.5.6, §12.4.2, §12.3.2.

## Context

**Elsewhere.** Acrobat: *Organize pages* gives the whole document area to thumbnails; Ctrl and click, drag, a blue line where they will land; turn and
delete stand on each picture [A-move] [A-delete]. Preview: thumbnails at the side or a contact sheet, drag, Delete [O-preview]. PDF Arranger: only
that, with odd, even, reverse and *same size* as ways to choose, and undo [O-arranger].

**How it goes wrong.** Deleting cannot be undone in Foxit and Tungsten [F-manual] [T-pages]. Links into a deleted page lead nowhere and nobody says
so. Page numbers in running heads no longer count.

**Better in a specialised tool.** PDF Arranger, for choosing. It is a program apart, so one saves, closes, opens there, and comes back.

**Ours.** `quorra-transform` deletes, moves, copies and turns (`crates/pdf-transform/src/pages.rs:183`); a shared writer changes the page tree in an
update (`crates/pdf-model/src/page_tree_edit.rs:365`). The windows' Pages panel shows and goes there. No window changes a page.

## Decision

1. **The Pages panel learns to choose and to drag**, and widens into a grid: *All pages* in the View heading or a double click on its edge gives it
   the document's place; Escape or a double click on a page goes back to reading. One thing in two sizes, not two.
2. **Choosing**: click, Shift, Ctrl, a drag round; *Choose…* has odd, even, *same size as this*, *empty pages*, a range, the other way round.
3. **Doing**: drag with a line where they land, a small number at the pointer how many; Delete; `R` and Shift+`R` turn; *Duplicate*; cut, copy, paste,
   also with the keyboard alone (arrows with Alt move a page).
4. **All of it goes into the session's one log**, and Undo takes back a deletion like anything else. The page stays in memory's document; only the
   order over it changes.
5. **What a deletion breaks is said once, after it**: *4 links and 1 bookmark led there. Show · Undo*. Links are left and marked in 10818's list,
   bookmarks to the page go with it.
6. **Labels** (10827) stay with their pages unless they simply count; then they count on.
7. The size of pictures is a slider; a page without its own miniature is drawn when it is seen, as the panel does now.

**Systems.** GTK, Qt and Windows have lists that drag and choose; the plain window draws its own. Cmd for Ctrl on macOS, and the touchpad's pinch
sizes the grid.

**Beneath.** An order of pages in the view state between file and interpreter; the page numbers of all queries go through it. That is the real work.
**Size:** 7 rounds with all windows.

**Scope.** `CLAUDE.md`: "**Assembling documents from existing documents is in scope**". No change needed.

**Left to the owner.** Nothing. **Of all in this study this is the most asked for that needs no word of the owner.**

**In charge.** This ADR for the grid and the order of the open document's pages. On the same grid stand 10823 (dragging, taking out), 10967 (combine)
and 11057 (split); none of them draws another.

## Not chosen

*A separate program*, or a mode with its own save: other makers' missing undo comes from there. *Asking before every deletion*: undo is the better
question.

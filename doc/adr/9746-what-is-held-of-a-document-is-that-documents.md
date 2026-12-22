# 9746 — What is held of a document is that document's

Session 3222. Status: **accepted**, built in `crates/viewer-ui/src/bin/quorra/{app,dispatch,window}.rs` and
`crates/viewer-host/src/annotating.rs`. Context: an audit of the windows; ADRs 1264, 3992, 8389 and 9603.

`e` holds an annotation, and what is held is an object number. The GTK, Qt and C ABI windows keep it in the state that is swapped
with the tab. `quorra` kept it on the window: hold a square in one tab, change the tab, press Delete, and `Edit::Delete` went to
the document now in front. A document and its edited copy share every object number, so the other one's square was deleted.

**`quorra`'s `Showing` holds everything that names a part of one document**: the annotation held, the free text box being drawn,
the line a file is attached or removed by, and how far Shift with `o` has gone through the signed revisions. The first two and
the last wait with their tab, as they do in the other windows. The file line has the keyboard, so it goes with the turn in front,
as a field's typing does, and so does the count the find bar shows. It is parked too, because a document opening *behind* takes
the front for a moment and gives it back.

A document that takes another's place in the same tab holds nothing of the one before it.

**Delete deletes only what is outlined.** `Annotating::outline` answers none for an annotation on a page no longer placed, so
after a page turn no window shows that anything is held, and Delete still took the annotation away with its popup and its replies.
`delete_held` asks the same question: such an annotation is let go of, and the window says that nothing is held. The other reading,
turning back to the page and deleting there, would answer a key with two acts.

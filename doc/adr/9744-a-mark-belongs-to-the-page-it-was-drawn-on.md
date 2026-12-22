# 9744 — A mark belongs to the page it was drawn on

Session 3222. Status: **accepted**, built in `crates/viewer-core/src/viewer/editing.rs` and `crates/viewer-core/src/open/edits.rs`.
Context: an audit of the windows; ISO 32000-2 Table 29's `/PageLayout`, §12.5.2, §12.5.6.6.

Table 29's column and two-page arrangements put pages on the screen beside the current one, and a document can open in one by
itself. A note, a file and a move were already placed on the page under the pointer. A free text box was mapped through the page
under each corner and then written on the *current* page, at the other page's coordinates: the window found nothing at the box's
middle and said none was made, and the next save wrote one on a page the person may not have been looking at.

**`Viewer::mapped` answers a drag with its page**, and `Open::resolve` files the box there. The type carries the page beside the
two ends, so a reader of a drag cannot have one without the other.

**A drag whose ends are on two pages is refused, and said.** Its ends are in two user spaces, so there is no rectangle and no
displacement between them, and an annotation belongs to one page (§12.5.2). The three edits that name a drag, a box, a move and a
resize, share the test, and each says what was not done; a move or a resize refused this way used to say nothing.

A point on no page stays unsaid: the window that offers the gesture sees the pointer leave the page.

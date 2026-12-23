# 9766 — The files list follows the page in view

Session 3227. Status: **accepted**, built in `crates/viewer-core/src/viewer/{navigation,answers,editing}.rs`. Context: an audit of
the windows; ISO 32000-2 §12.5.6.15 and §14.13.4; ADR 0814.

`Query::Attachments` and `Query::ExternalFiles` answer the document's files *and* those of the page in view: a file attachment
annotation's, and the ones the page's `/AF` names. `Event::AttachmentsChanged` was sent for an edit alone. A window therefore kept
the list of the page it opened on. The file on page two was never offered; and where both pages carry a `notes.txt`, the row made
from page one's took page two's bytes.

**The core says when its answer moved**, once for each command, after the view has settled. The alternative, a rule in each window
that a page turn refreshes the files, would repeat in four places what only the core can tell: which pages carry files.

**A turn says so only where the page left or the page arrived at carries a file.** Building the panel is a query and a tree of
widgets, and nearly every page carries none. The cost is one reading of the `/Annots` and `/AF` of the page arrived at. The
answer is kept with the page's index, so a scroll within a page reads nothing, and the first turn also reads the page left.

**An annotation deleted moves the list where it carries a file**, as `Edit::Detach` does.

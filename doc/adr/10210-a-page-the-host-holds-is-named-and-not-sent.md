# 10210 — A page the host holds is named and not sent

Status: accepted. Session 3327. Builds half of 3303-P08 of [review 3303](../reviews/3303-performance-evaluated.md).
Code: `crates/viewer-confined/src/protocol/last_sent.rs`; `protocol/{answer,query,payload,marks,windowed}.rs`;
`Confined::frame` in `crates/viewer-confined/src/lib.rs`; the wire is `PDFVCF39`.

## What was counted

A confined window asks for the frame after every command, and the answer carried each page whole. A page of 800 by
1000 pixels is 3 200 000 bytes at each notch of a wheel, for the picture already on the screen.

## Decision

**A page that is what the last answer carried is named.** Beside a page's whole pixels, its marks and a window of it,
an answer may say that the page is the one last sent. Its target follows, because marks are drawn for a new target
without being sent again.

**The worker decides, by identity.** It compares the serial of the pixels, which every write moves, or the
allocation of the display list, which nothing writes once it is shared. An edit, an undo, a layer switched off, a
redaction or another magnification makes other pixels or another list. So no change has to remember to say it
happened.

**The host says what it holds.** The query carries the number of the last frame answer the host took whole. A worker
names a page only against that answer. Where a reply was lost, or was another kind of answer, the host says it holds
none and is sent everything.

**The host checks.** The worker is not trusted. A page named that the host does not hold, or holds in another form,
is a protocol error with a sentence, and no picture. What a lying worker gains is a page it had sent already.

**Nothing outlives the worker.** Both sides start with no answer, so a worker started again sends its pages whole.

## Rejected

- **A digest of the pixels.** It costs a read of every byte the change exists to leave alone, and the serial is exact.
- **The host asking page by page.** The host does not know what changed, and would have to be told.

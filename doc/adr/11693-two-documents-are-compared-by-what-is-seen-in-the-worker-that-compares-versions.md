# 11693 — Two documents are compared by what is seen, in the worker that compares versions

Status: accepted and built. Session 3559. Carries out point 2 and *Beneath* of ADR 11054.
Code: `crates/pdf-difference/src/beside.rs`, `crates/pdf-difference-worker/src/two.rs`, `crates/viewer-host/src/before_and_after.rs`.

## Decision

**It lives in `pdf-difference` and its worker.** That worker already holds the two versions of a signed document, draws pages of both on the processor, has bounds of
time and memory, and ends with a kill. Two documents are one more question to it. A second crate would have been the same fences and the same drawing once more.

**What is asked is what is seen, and not what was changed.** Where a whole document is written anew every object is another one, so the marks and words that ADR 11394
compares say nothing here. Each page is drawn twice as a window shows it, with comments and fields, at 144 dots to an inch.

**What counts as a difference is the rule of ADR 11397, and nothing more.** A place is different where the mean of a square of a point and a half moves by an eighth of
the way from black to white, or that of a square of three points by as much in its colour. That is a dot of ink half a point across, the full stop of six-point type. A
picture stored again with loss stays under it. A page of another size or turned is different. There is no share in per cent: it says nothing about the one line that is
wrong (ADR 11054).

**A page that could not be drawn, or not in time, is not known.** It is never counted among those that look the same.

**Nothing waits for it.** The pages are compared in order in the worker, and each answer comes by itself. A page that a person wants to look at is drawn first. Stopping
ends the comparing and leaves the pages that are found to be looked at.

**Every task uses the same half in the window.** `BeforeAndAfter` takes two documents and a rule that says which pages were announced. *Make an Archive Copy…* is the
first; *Make Smaller…* and black-out take the same.

## Not chosen

- *Any point that differs*, as ADR 11054 has it in words: a font that is embedded anew moves edges by a part of a dot, and every page would be in the list.
- *The screen's own scale*: the list would change with the window, and the command line has no window.

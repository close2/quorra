# 10959 — A review goes round as small files and needs no server

Status: proposed, with `doc/questions/Q2948`: outside the smaller plan `A2948` took, so it waits for the look after stage 2. Session 3461. Clauses: ISO 32000-2 §12.7.8; ISO 19444-1. Keys in square brackets are rows of
`doc/products/selling-features-sources.md`.

## Context

**In the products.** Acrobat's cloud holds the file; people comment in a browser by a link, with or without a password, and the owner sees who has
looked [A-share, A-track]. Foxit also takes a folder on the office network, asks it every few minutes and shows a tracker with a date by which answers
are due [F-manual p. 288]. Power PDF works across a local network [T-home]. It goes wrong when copies travel by mail and somebody must merge them;
Nitro has a command for that [N-comments].

**In ours.** Comments in FDF and XFDF are read (`crates/pdf-model/src/xfdf.rs:133`), form data are written (`crates/pdf-model/src/submission.rs`).
Writing comments out as XFDF, and an entry in a menu for either, are missing.

## Decision

A part of it: the exchange, not the service.

1. **Save my comments…** writes a small XFDF file, a format with a standard of its own.
2. **Add comments from files…** takes several, shows whose they are and how many are new, and puts them in as one step of Undo. A comment that is
   already there is not put in twice; one that changed on both sides is shown as two.
3. Later, **Review folder**: while a document is open, comments of others in a folder the person chose are read when they change, and ours are written
   there as our own file. The folder may be a network share or one that a cloud program keeps in step: we need not know which.
4. The document itself is never written by the review, so nobody overwrites anybody.

A file sent back with comments in it is merged the same way, if its pages are the same.

**By system.** Watching a folder is each system's own; asking every few seconds is the fallback on network shares.

**Beneath the window.** Names of comments (`/NM`) decide what is the same one. The folder is read by the host and never by the renderer.

**Scope.** None of `CLAUDE.md` needs to change.

**Size.** Exchange two rounds, folder two more.

**Left to the owner.** Whether the folder part is wanted at all.

**In charge.** This ADR for comments that travel. XFDF is written; FDF, which §12.7.8.3 defines, is read as well.

## Not chosen

- A service of ours, accounts, links by mail: a business of its own, and a document that leaves the machine.
- Comments at the same time as in a shared text: a review is not typing together.

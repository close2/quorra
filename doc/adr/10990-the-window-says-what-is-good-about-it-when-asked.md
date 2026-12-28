# 10990 — The window says what is good about it when asked

Status: proposed, with `doc/questions/Q2948`: outside the smaller plan `A2948` took, so it waits for the look after stage 2. Session 3461. Keys in square brackets are rows of `doc/products/selling-features-sources.md`.

## Context

**In the products.** Acrobat shows a yellow bar on files from elsewhere, with a button that leaves the safe mode [A-protected]; Foxit has a safe
reading mode [F-manual p. 59]. Nobody shows how fast a file opened, or lists what was not drawn. Xodo and Stirling PDF sell that nothing leaves the
machine [O-xodo, O-stirling].

**In ours.** More than is visible: locked workers (`crates/pdf-sandbox/src/lockdown.rs:54`), levels for restrictions (`menu.rs:231`), notices on what
was not drawn (`menu.rs:232`, `crates/viewer-host/src/status.rs:12`), refusals with a reason in redaction and archiving. A person who does not look
into the menu learns nothing of them.

## Decision

Yes, quietly. A program that praises itself in front of the page has lost the strength it praises.

1. ***About this document***, the second page of *File > Details…*, one page of sentences: opened in how many milliseconds; read in a locked process that has no network and no
   files, or, where this window does not, that it does not; what this file wanted, **run a script: no; send something: asked; forbid printing:
   ignored, by your setting**; what was not drawn as stated, with places; fonts that stood in for others.
2. Each sentence leads to where it can be changed.
3. The bar speaks only when something is wrong or was withheld: one sign with a number, never a colour that says safe.
4. The same page can be copied as text, which is what somebody needs to report a fault.
5. On our own page on the web: the same file opened by others and by us, with the measure and the way to repeat it.

**By system.** The four windows differ in what is locked away; the sentence must be true for each
(`doc/questions/Q2871-how-does-every-window-come-to-read-every-file-in-the-sandbox.md`).

**Beneath the window.** A query that gathers what the viewer already knows; the time from the launch path's own marks.

**Scope.** None of `CLAUDE.md` needs to change.

**Size.** Two rounds.

## Not chosen

- A shield or a lock in the title: it says safe where nobody can promise it.
- A button that leaves the locked process: ours has none, and that is the point.
- A welcome tour.

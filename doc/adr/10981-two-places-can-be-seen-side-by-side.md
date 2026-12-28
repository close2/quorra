# 10981 — Two places can be seen side by side

Status: proposed, with `doc/questions/Q2948`: outside the smaller plan `A2948` took, so it waits for the look after stage 2. Session 3461. Keys in square brackets are rows of `doc/products/selling-features-sources.md`.

## Context

**In the products.** Split the window for two places of one document, or two tabs beside each other, scrolling together if wanted [F-manual, W-read,
S-new]. It goes wrong when keys act on the other half.

**In special tools.** sioyek shows where a reference leads in a small frame without leaving the line, even without a link in the file, and a portal
keeps a figure beside its text [Z-sioyek].

**In ours.** Tabs, one shown at a time (`crates/viewer-host/src/documents.rs:91`), and back and forward. The core can hold several documents; one
viewport is drawn.

## Decision

Yes: it carries comparing (10950) and saves turning back and forth.

1. **View > Split** gives this document twice; dropping a tab on the left or right half puts two documents there. The half that keys go to has a
   coloured edge.
2. **Scroll together** is a button between the halves.
3. **Peek**: the pointer resting on a link shows its target in a frame, with a press to pin it there. This gives most of the use at a tenth of the
   size and comes first.

**Beneath the window.** `viewer-core` needs a second view of an open document: page, place and size belong to the view, edits to the document.

**Scope.** None of `CLAUDE.md` needs to change.

**Size.** Peek one, split four.

## Not chosen

- More than two halves.
- Guessing what Figure 2.19 means where the file has no link: later, if peek is liked.

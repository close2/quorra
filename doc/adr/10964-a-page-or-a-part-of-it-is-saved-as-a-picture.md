# 10964 — A page or a part of it is saved as a picture

Status: proposed, with `doc/questions/Q2948`: outside the smaller plan `A2948` took, so it waits for the look after stage 2. Session 3461. Clauses: ISO 32000-2 §8.9. Keys in square brackets are rows of `doc/products/selling-features-sources.md`.

## Context

**In the products.** Export to pictures asks for format, resolution and pages; another command takes out the pictures inside [A-plans, W-convert].
Okular draws a frame and offers copy or save [K-book]; Skim keeps the frame as a small window beside the page [Z-skim]. It goes wrong when a page is
saved at the resolution of the screen.

**In ours.** Both by command line, with resolution, page box, and the stored bytes of a picture untouched (`crates/pdf-transform/src/render.rs:110`,
`crates/pdf-transform/src/images.rs`). The window has neither.

## Decision

Yes; it is nearly free.

1. **Copy as a picture** for a frame drawn with a key held: the drawing is made again at 300 dots an inch rather than taken from the screen.
2. **Save pages as pictures…**: which pages, dots per inch, PNG or JPEG, with the size in pixels shown beside.
3. On a picture in the page, the context menu has **Save this picture…**, as the producer stored it where that is a format others can open, and says
   so where it has to be converted. ***Save All Pictures…*** does the same for the whole document, as `images` does by command, and lists what it could not write.

**By system.** The clipboard takes a picture on each system in its own way; the hosts copy text only today (`crates/viewer-host/src/copying.rs:126`).

**Beneath the window.** The transform suite's plans, called by the window as archiving is (`crates/viewer-host/src/archiving.rs:71`).

**Scope.** None of `CLAUDE.md` needs to change.

**Size.** Two rounds.

## Not chosen

- PowerPoint slides made of page pictures: a picture on a slide is no conversion.
- A fixed window that keeps a figure, Skim's snapshot: the split view does it (ADR 10981).

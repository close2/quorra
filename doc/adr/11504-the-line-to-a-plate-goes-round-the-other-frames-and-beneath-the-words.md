# 11504 — The line to a plate goes round the other frames, and beneath the words behind it

Status: accepted, 2026-12-31. Adds to [11102](11102-what-was-changed-stands-on-the-page-in-a-layer-of-the-window.md), point 2.
Code: `crates/viewer-host/src/signature_strip/leader.rs`.

## The question

Two signatures stand side by side on most agreements. The straight line from the left one runs through the right one's box and its words, and
seems to belong to both. The line from a changed word runs through the middle of the words behind it, and reads as if they were struck out.

## Decision

- **A line passes beside every frame it would run through**: above one whose plate stands lower than its own, below one whose plate stands higher.
  So the lines of two neighbours do not cross.
- **From a frame no higher than a line or two of text it runs beneath that line**, and goes up to its plate only just before the strip.
- **What lies over the own frame is no obstacle**: a whole page that was added, or the box round a changed date in it.

## Not chosen

- *The line ends at its own box.* The plate would stand beside the page with nothing that says which of two boxes it is of.
- *A way that avoids words, too.* The window would have to know every word of the page to draw two lines, and a detour is harder to follow than a line over
  a caption.

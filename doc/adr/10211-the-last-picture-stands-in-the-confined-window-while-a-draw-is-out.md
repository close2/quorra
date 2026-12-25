# 10211 — The last picture stands in the confined window while a draw is out

Status: accepted. Session 3327. Builds the other half of 3303-P08 of
[review 3303](../reviews/3303-performance-evaluated.md). Carries ADR 1843 to `quorra-gtk --confined`.
Code: `Slot`, `Before` and `present` in `crates/viewer-gtk/src/confined.rs`; `kept` in
`crates/viewer-host/src/stand_in.rs`.

## Decision

A page whose draw is out is shown as the last picture of it, scaled to the extent the page has now. The page was
blank before. The picture is placed by the function every other window places its stand-in with.

**When the old picture may stand is what the other windows do**, and depends on why there is no new one:

- **drawing**: the last picture stands, whatever was changed. It is what the reader was looking at, and the frame that
  replaces it is on its way. An edit, an undo or a layer switched off is shown so in every window;
- **stopped by the reader**: it stands only where it is a picture of the same marks, told by the identity of the
  display list. No frame is coming, so a picture of other marks would stay as if it were the page. A page redacted, or
  with a layer switched off, has other marks;
- **refused**: nothing stands, and the reason is shown.

A document opened in place of another, or read again from its first byte, takes every picture with it.

**A draw that lands for a scale nobody wants any more** is a frame like any other: it is replaced by the draw that is
out for the newer scale, and until then it is a nearer picture than the one before.

## What this window does not do

- It does not wait one refresh before it scales (ADR 2510). The other windows hold the old frame at its old geometry
  for that long because a quick draw then needs no stand-in. Here the exchange with the worker already does that:
  nothing is presented until the worker's answer or its bound.
- It keeps no picture of a page that left the screen. The other windows keep some and tell by the page's ink whether
  they still hold (`Retained`). The ink does not cross this wire. Such a page is blank until it is drawn, as a page never
  shown is.

`quorra-confined` needs neither: it presents nothing until its frame is settled, so the frame before stays. There is no
confined Qt window.

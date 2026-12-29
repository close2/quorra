# 11199 — A letter crosses as the pixels it changed

Status: accepted. Session 3480. Closes 3377-N04.
Code: `crates/viewer-confined/src/protocol/changes.rs`; `Sent::changed` and `keep` in `protocol/last_sent.rs`; `HeldLists::pixels_changed` in
`protocol/payload.rs`; `message_budget` in `worker.rs`.

## What was counted

Where a page's marks are larger than its pixels, the worker draws it and the pixels cross (ADR 0607). Every letter typed into a field of such a
page draws it again and sent all of it: 2767 KiB a letter on `bug1815476.pdf`, where the boxes are 5.5.

## Decision

**The worker keeps the pixels it sent and sends the boxes that are others.** They are the viewer's own, shared until either is written
(`viewer_core::PagePixels`), so keeping them costs nothing while the page stands. The page is compared in bands of sixteen rows; a band that
differs is one box, cut to the rows and columns that do. Where the boxes come to half the page or more, or the page has another extent, it crosses whole.
The same holds for a window of a page that stays where it was. A page drawn again to the same picture is named and not sent.

**The host writes the boxes over a copy of the pixels it holds.** It checks each: inside the page, not empty, its bytes the extent's, no more boxes than bands. A claim
that fails is a protocol error and no picture. The pixels held stay whole.

## What it costs

- The picture before an edit is held until the one after it has been answered, 32 MiB at most for all pages together; past that a page crosses whole each time. The
  worker's budget for one message counts it. A copy made at every answer instead held 2.6 MiB more on `bug1815476.pdf` from its first frame on.
- One comparison of memory a draw.
- The page is still drawn whole by the worker's processor, and the host's device still takes a whole texture.

## Rejected

- **A digest a band instead of the pixels.** Two pictures of one digest would be a wrong page that nobody can tell.
- **The page's image samples lent once, so that the marks cross** (the finding's own proposal). It takes the drawing off the worker as well, and is the larger change:
  the format of a list, its price against the pixels, and a store of samples on both sides. The bytes were the fault named here, and this ends them.

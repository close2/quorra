# 10404 — A page is read ahead for the size it will be reached at

Status: accepted. Session 3368. Finding 3367-C08, on the owner's `doc/questions/A2806`. Amends ADR 10246's *What the command
did is looked at afterwards*, whose "same magnification" is replaced by the rule below. ADR 10405 is what is kept of a page.

Code: `Open::magnification_at` and `magnification_of` (`crates/viewer-core/src/open/magnification.rs`), `layout::current_when_reached`
(`crates/viewer-core/src/layout.rs`), `tell_the_size` (`src/viewer/layout.rs`), `still_wanted` and `reached_at`
(`src/viewer/read_ahead.rs`).

## Context

Every page on the screen is drawn at one magnification, which the page in front decides. Fitted to the window, a turn from a
portrait page to a landscape one changes it, and so does a scroll in a column that crosses into a page of another size. The read
ahead was made for the magnification of the page in front and cancelled where that moved, so the turn that brought the page on
threw its read away and began it again.

A few pages do depend on the magnification: those with an annotation §12.5.3's `NoZoom` keeps at one size, and those with a tiling
whose spacing §8.7.3.1 has adjusted to the device's pixels.

## Decision

**The read is made for the magnification the page will have when the view reaches it.** The function that decides how large the
page in front is drawn decides it, asked for the page that will be in front then. For a turn that is the first page of the row
turned to. In a column a page comes on below while a page above it is still the one in front, and `current_when_reached` says which,
by the rule `settle_scroll` moves the view with.

**A zoom or a resize cancels it, and nothing else about sizes does.** What is compared is the size the page would have by itself in
this window: a turn and a scroll leave that alone.

**A page that has arrived is not cancelled for its size.** Its read is what the screen waits for. `Viewer::anticipated` already
places the marks again, or has the page read again, where they were made for another size.

**A command whose reads are left to the host ends at the size it came to.** The pages are laid out before a scroll is known to
have crossed into a page of another size, so the page that size uncovers came on only at the next `settle`, which reads in place and
ends the read ahead that was running for it. `handle_unread` now lays the pages out once more where the size changed under it
(`Viewer::came_to_another_size`), so the host is told of that page while its read can still be taken over.

**A page whose size switches a layer is not read ahead.** §8.11.4.5 has a layer's `/Zoom` applied at the new size, which
supersedes what was read before it.

`/Rotate` and `/UserUnit` are in the page's size already, and a presentation turns pages by the same rule, so neither needed one.

## What it costs

- A scroll that crosses into a page of another size lays the pages out twice before the reads, which the `settle` after them did anyway.
- A document that ties a layer to the magnification between the sizes of two neighbouring pages has the second read when it is reached.
- In a column of pages of several sizes, a tiled page is read for the size it comes on at. When it becomes the page in front the size
  changes under it, and it is read again, as a zoom has it.

# 11634 — The C interface hands over what a screen reader is told, when it is asked

Status: accepted, 2027-01-01. Follows [11633](11633-what-a-screen-reader-is-told-is-one-list.md).
Code: `viewer_ffi::window::accessible`, `viewer_ffi::abi::accessible_calls`, `quorra.h`'s `quorra_accessible`.

## Decision

`quorra_window_accessible_read` gives a caller an owned `quorra_accessible`, everything there is to tell now. Eight more functions read it: how many elements there are and which has the keyboard, one element as numbers, one of its texts, the characters and the units of its page's text, whether it still holds, a press or a *bring this into view*, and freeing it.

**Nothing is owed and nothing is announced.** The window does not know whether anybody listens; the caller does. A record owed after each change would have the structure read for everybody. Instead the caller asks `quorra_window_accessible_stands` after what may have changed something, and only where somebody listens. That is a comparison of the file, the place of the page and a count of commands. The count is what a window nobody listens to pays: one addition for each command that can change what is told.

**An act is done to what the person meant.** The page can have moved between the reading and the press. Where it has, the element is looked for again in the pages as they are, as the same annotation or as the same place in the structure with the same words; where it is not there, nothing is done and `QUORRA_NO_ANSWER` says so.

## What this costs

`viewer-ffi` depends on `viewer-accessibility`, which on Linux brings AccessKit's AT-SPI adapter and the bus library under it into the C library, though nothing here starts either. Splitting the crate in two would take them out again; it was not done, since a C caller on Linux has no smaller build to lose and the crate's two halves are read together.

`quorra_structure_read` and `quorra_structure_unreached` stay. They hand over what the document states; this hands over what a person is told of it.

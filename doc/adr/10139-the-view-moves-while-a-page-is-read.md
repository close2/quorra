# 10139 — The view moves while a page is read

Status: accepted. Session 3307. Review 3303's P04, its first half. Amends ADRs 2344, 2360 and 8365. What becomes
of a page that loses its reading beside a read is ADR 10155, and of a document changed beside one ADR 10181.
`doc/questions/Q2806`, whether a scroll may read its next page ahead, stays open and nothing here answers
it.

Code: `crates/viewer-core/src/viewer/anticipation.rs`, `crates/viewer-core/src/viewer/layout.rs`,
`crates/viewer-host/src/loading.rs` (`waits`, `read_on`), `crates/viewer-host/src/native_window.rs`,
`crates/viewer-ui/src/bin/quorra/dispatch.rs` and `surface.rs`,
`crates/viewer-accessibility/src/reading.rs`.

## Context

A scroll that uncovers an unread page hands its read to a thread (ADR 8365), and every command that may
turn a page waited behind it, because a second read on the same cores makes both late (ADR 2344). A
scroll, a zoom and a resize are such commands. So a scroll stopped dead at each page boundary for the
length of one page's read, and `quorra` drew no frame meanwhile (ADR 2360).

## Decision

**While a page is read, a command that only moves the view is handled at once, and it reads nothing.**
The arrangement leaves out the pages the read holds and every page that has never been read; a page of
the arrangement already read is drawn where the view now puts it. When the read lands, its page is
installed where the view has got to, and what the view now shows unread is asked for next, one read at a
time.

**Which commands wait is asked in one place**, `viewer_host::loading::waits`, by every window: a command
waits where another is already waiting, so that the order is what the person made (but for an edit, ADR
10181), and where it may turn the page. A scroll, a zoom or a resize does not wait while `Viewer::view_moves_beside_the_read` says the
view may move. It may not where the document read is not the one in front, nor where a view or a
selection the document asked for waits on that page: a destination on an unread page is not a place yet,
and a scroll handled before it would be undone by it.

**A command that changes the document and turns no page is carried out at once**: an edit, a layer switched,
a field typed into. So the ink can change beside a read; what then becomes of the page read is ADR 10181.

**A read is dropped only with its document.** A magnification changes nothing about a page read, but for one
whose own marks depend on it (§8.7.3.1's tiling, a layer §8.11.4.5 shows by zoom), which is ADR 10181's
again. The annotations §12.5.3's NoZoom flag places by it are placed again over the same marks before the
page is shown.
A page that has left the screen by the time it lands is kept as a page just left is (ADR 10138): it was
read, and a scroll back wants it.

**A page not yet read shows as the window's ground.** The page is not shown as empty paper: the event for
it comes when it is read. A turn still withholds its frame until its page is read (ADR 2360): there the
page the person leaves is the better picture, where in a scroll the pages beside the unread one are.

The tree an assistive technology is given is published again when a page on the screen becomes read, so
that a page first published empty does not stay so.

## The sequences walked

- *A scroll, a zoom, a resize while a read is out*: handled, over the pages read.
- *A turn, a link, a search*: waits, and what follows waits behind it.
- *An edit*: carried out at once; the sequences around it are walked in ADR 10181.
- *A command that waited and turned no page* (a tick, a search without a match): the pages the view
  uncovered meanwhile are handed out, and none is read in place.
- *A zoom that costs a page beside the read its reading*: the page is ground until it is read again.
- *A close*: the read lands in no document and is dropped.
- *A jump with a place on the unread page*: the scroll after it waits until the place is taken.
- *A read that fails*: the page is installed as a failed read installs it, and the next is asked for.
- *The page in front being the one unread*: the view moves over ground until it lands.

## What it costs

A frame per step of a gesture that before drew nothing, over pages already read; no read that was not
made before, and never two at once. While the read out is of a document no longer in front, the view
waits as it did.

## What shows it

`crates/viewer-host/tests/moving_beside_a_read.rs` drives a window's own loop by hand with the read held
back: of ten scroll ticks sent while a read is out, ten move the view where none did; the other tests are
the sequences above. `viewer-accessibility`'s `a_page_read_after_it_was_shown_is_published_again` holds
the tree.

# 10295 — A panel builds the rows on the screen

Session 3343. Status: **accepted, built**. Finding 3303-P15. Context: ADRs 0711, 1251.
Code: `crates/viewer-ui/src/chrome/listing.rs`, `chrome.rs` (`Sidebar::list`, `units_shown`).
Test: `crates/viewer-ui/tests/panel_rows_counted.rs`.

## The measurement

The side panel made a row, with its label's string, for every page of the document at each draw, each scroll and each move of the pointer,
and drew the dozen on the screen. The most bytes held at once by one gesture on the Pages tab, in a window 1 200 pixels high:

| | 10 000 pages | 20 000 pages |
|---|---|---|
| draw, before | 2 729 960 | 5 451 400 |
| scroll, before | 2 721 440 | 5 442 880 |
| pointer moved, before | 2 721 440 | 5 442 880 |
| draw, after | 16 920 | 16 920 |
| scroll, after | 0 | 0 |
| pointer moved, after | 714 | 714 |

An outline of as many open items holds the same at both lengths too: 135 046 bytes for a draw, most of it the letters drawn.

## The decision

A list is walked with the part that is wanted, in row heights. Every row is offered as a closure and only one in that part is
built. The pages, which are all one height, are offered as a run, and the ones off the screen are not visited at all. A scroll asks
only for the list's height, and a point for the one row height it is in.

- **An outline's items are still visited**, without building anything: which are open is the reader's own choice, item by item, and
  no count of them is kept.
- **The other tabs push rows already built.** A document's layers, files and threads are few, and a collection's rows come from
  `viewer_host::panel` whole.
- **A row's place is its row heights times one height**, where it was a running sum. The two differ by rounding, and the running sum was the
  one that drifted on a long list.

**What it costs**: rows are offered as closures where they were pushed as values, and drawing, scrolling and pointing go through a
small type of their own.

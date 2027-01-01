# 11595 — A page ahead and a page for paper through the seat

Status: accepted. Session 3544. Builds on [ADR 4244](4244-the-confined-worker-reads-ahead-when-its-host-rests.md), [ADR 4797](4797-a-dialogue-print-counts-its-losses-after-the-dialogue-and-asks-before-the-first-page.md), [ADR 11568](11568-the-seats-confined-side-waits-on-a-thread-of-its-own.md).

Code: `Seat::read_ahead`, `Seat::print_losses`, `viewer_core::PrintPage::from_elsewhere`; `crates/viewer-seat/src/confined/one.rs` (`rests`, `print_losses`), `crates/viewer-seat/src/confined/held.rs` (`MOST_SHEETS`);
`viewer_host::printing::Answering::print_losses`; `crates/viewer-seat/tests/ahead_and_earlier.rs`, `both_sides.rs`.

## Decision

**A window goes on calling `read_ahead` when it rests.** Of a viewer in its process it gets the read to run on a thread. Of one in a worker it gets nothing, and the worker reads the page beside the one it shows, on a thread
of its own there. It is asked once for each time the viewer was heard, so a window that rests does not go on asking. The turn that follows is one round trip and the page is in it. Nobody waits for the read ahead: `waits` does not count it.

**A page for paper is an answer as any other.** `Query::PrintPage` comes with its marks, its pictures and what it could not draw, and a print is held to the other side page by page: everything the sheet is made from and every pixel
drawn from it.

- **At most two sheets are held**, the newest. Each is a page's whole marks and pictures at the printer's resolution, and a printer takes one at a time. The bound on what a print keeps is ADR 4797's.
- **What a page leaves out is asked by itself**, `Seat::print_losses`, so the sentences before a print do not keep the marks of every page on this side. It is known once the page was read for paper and stays known after its marks are gone.
- **A scroll does not make a sheet old.** An edit does.

**One thing does not cross**: what a PostScript function of a page reports while the page is drawn, after it was read. Here it is watched where it runs. Across, the worker has read the page and the window
draws it, where nothing watches. The page is drawn the same; the sentence is missing.

## Not chosen

- *Printing in the worker, and crossing the finished rows.* A printer's driver takes the window's marks where it can, which is smaller and sharper, and the worker reaches no driver.

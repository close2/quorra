# 10447 — `quorra-confined` remembers which page ended a worker, and does the lost gesture again behind the edits

Status: accepted. Session 3379. Finding 3367-C05, whose other half is ADR 10406.

Code: `crates/viewer-ui/src/bin/quorra-confined.rs` (`start_worker`), `quorra-confined/worker.rs` (`reopen`).

## Context

ADR 10406 gave a host the memory of the pages that end a worker, and no window used it. It left a doubt: while the person's edits are
made again in the new worker, the view put back at the end might undo the scroll that was just made again.

## Decision

**Every worker the window starts is given the memory before its first command**, and `reopen` sends what the person did since the last frame
after the view.

**The doubt is answered by the order.** The view and those gestures are commands like any other, and wait behind the edits being made
again. So the edits come first, then the view the last frame showed, then the scroll. A test ends a real worker with an edit made, the page
enlarged and page two being read ahead, and finds all three afterwards, and page two not read ahead again.

The gestures are taken in any case, and sent only where the new worker holds the same document and no other view was asked for.
In another document they are owed to nobody.

## What it costs

Nothing beyond ADR 10406's own prices.

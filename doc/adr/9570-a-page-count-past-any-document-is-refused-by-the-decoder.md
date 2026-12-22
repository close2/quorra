# 9570 — A page count past any document's is refused where it is decoded

Session 3180. Status: **accepted**, built in `crates/viewer-confined/src/protocol/wire.rs` (`Reader::pages`),
`protocol/error.rs` (`ProtocolError::Impossible`) and `crates/pdf-model/src/page.rs` (`MOST_PAGES`). Answers review
3174's H06.

## Context

`Event::Printing` carries a page count from the confined worker, and the window reserved a list of that length. A
compromised worker that says `usize::MAX` panics the window, which under `panic = "abort"` takes every tab and its
edits. The sibling counts had the same path: `Event::Opened` and the answers that state a document's pages drive loops.

## Decision

The page walk visits at most `MOST_PAGES` nodes, so no honest worker counts more. The decoder refuses a larger count
with the field's name, and the worker is ended as it is for any message it cannot have meant. The bound is stated once,
beside the walk that makes it true, and read by every message that carries a page count. The GTK print job also grows its
list as the sizes arrive.

## Rejected

- *A bound at the reservation*: right for one site, and the next reader of the count has to know to repeat it.
- *A count bounded by the message's length*: the count states something the message does not contain.

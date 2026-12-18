# 8285 — A look at a processor draw makes its own pair, measured rather than pooled

Session 3010. Status: **accepted**. Finding 2479-K12. Context: ADR 1831 (looks at a processor draw), ADR 1855 (looks at
page one while it is read), `crates/viewer-device/src/renderer.rs` (`Pair`), `renderer/processor.rs`, `renderer/as_read.rs`.

## What was said

`Pair`'s documentation argues that a window's two textures travel between the threads so that no frame allocates them
twice, while every look — four a second at a processor draw, and every look at page one while it is read — makes a
fresh pair. The finding asked for the measurement before any change.

## Measurement

`Pair::new` timed forty times after one warm-up, on the real render thread's renderer (a probe test, not kept):

| adapter | 1280×1600 mean | 3840×2160 mean | worst |
|---|---|---|---|
| AMD RX 580 (RADV POLARIS10) | 80.7 µs | 84.1 µs | 123 µs |
| llvmpipe (LLVM 19.1.7) | 197.7 µs | 265.2 µs | 1.87 ms |

At four looks a second that is 0.34 ms a second on the card, about 0.03 % of the processor frame it shows.

## Decision

No pool. A pool needs a channel back from the window for the look's pair, and it would not lower the peak, which is the
pair on the window and the one on its way. `Pair`'s documentation now states the exception and the figure. What the
finding also noted — a frame job asked during the open queues behind looks already sent — is the looks' upload, not their
allocation, and is left to a measurement of page one's first frame through `launch_path`.

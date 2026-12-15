# 7494 — The burst after the first frame, measured on WARP and on llvmpipe

Session 2911, a measurement. Status: **accepted**. Context: ADR 7493 (what was built), ADR 7462's
"the measure a build must take", ADR 7463 (the probe and the notebook), ADR 7461 (before). The
instrument is now in the tree: `crates/render-raster/examples/turn_sequence.rs`.

## Method

One device per process; page one is `kinds.pdf` page 1, text only, and the next argument is a turn
to a page holding one image (p2), two stroked lines (p9), an axial shading (p5) or a soft mask
(p10), each over the same line of text — round 2907's thirteen-page file, a page per kind (ADR
7463). `PROBE_GAP_MS` is the time a reader
looks at page one before turning; `PROBE_WINDOW=1` is `window_options()` (the burst on), its
absence is `options()` (as before ADR 7493, every kind compiled by the turn needing it). Release
builds, the page-turn lane, 1600 x 900, three runs, medians (the session worked in
`~/scratch/agent/r2911/`, where the ranges are). The notebook: i7-3540M, two cores, WARP
(`Microsoft Basic Render Driver (Cpu, Dx12)`), FXC, one job at a time, unpinned. Linux: llvmpipe
on Vulkan (`lvp`), load 7 to 24, unpinned (this VM has no frequency classes).

## The first turn of each kind, wall time of the frame (ms)

| turn after page one | WARP, before | WARP, after | llvmpipe, before | llvmpipe, after |
|---|---|---|---|---|
| image, at once | 622 | 643 | 41 | 47 |
| image, 1.5 s later (llvmpipe 1 s) | 590 | **124** | 46 | **20** |
| image, 5 s later | 599 | **104** | | |
| line, at once | 1449 | 1652 | 71 | 77 |
| line, 1.5 s later (llvmpipe 1 s) | 1368 | 595 | 72 | **18** |
| line, 5 s later | 1351 | **240** | | |
| shading, at once | 1350 | 1583 | 36 | 37 |
| shading, 1.5 s later (llvmpipe 1 s) | 1300 | 1408 | 36 | **20** |
| shading, 5 s later | 1294 | **72** | | |
| soft mask, at once | 1439 | 1667 | 58 | 59 |
| soft mask, 1.5 s later (llvmpipe 1 s) | 1375 | 1529 | 57 | 43 |
| soft mask, 5 s later | 1401 | **139** | | |

Page one itself does not move: 82.5 against 84.5 ms on WARP, 54.7 against 57.2 on llvmpipe.

## What the numbers say

**Once the burst is over the lag is gone, to a tenth or a fifth of what it was.** On WARP the burst
takes about 3 s after page one (0.5 + 1.1 + 1.2 + 0.03, ADR 7461's table); a reader who looks at
page one longer than that turns to an image page in 104 ms rather than 599, to a ruled page in 240
rather than 1351. What remains is WARP's own build of the pipeline on its first draw (the content
pass), which no compile ahead removes. On llvmpipe the burst is about 0.13 s, so every turn a
person makes finds the kinds built.

**A turn made during the burst that needs a kind the burst has not reached yet is slower, not
faster: by 3 to 17 % on the notebook.** Its frame compiles that kind itself, on a two-core machine
where the burst is compiling another: the line at once costs 1652 against 1449, the shading 1.5 s
later 1408 against 1300. That is ADR 7462's "a burst that adds to a turn what it saves", and it is
the price, stated: a person who turns within three seconds of page one to a page whose kind is
third in the queue pays about a fifth more, once; every person who turns later pays a tenth.

**Turns that need only built pipelines, made while the burst runs, are 2 to 7 ms slower each on
WARP** (`overlap` sequence: eleven back-to-back turns of text, rectangles and a group in the first
0.7 s, 44 against 38 ms and 20 against 18) **and not measurably slower on llvmpipe** (within the
runs' spread). No such turn waited for a compile: that is what the slots in ADR 7493 buy. The same
sequence's image, line and shading turns, made back to back at 0.7, 1.0 and 2.4 s, cost 363, 1281
and 1085 ms against 619, 1361 and 1296: the burst had done part of the work.

**Closing the window during the burst waits for the compile in flight**: dropping the device took
0.7 to 1.0 s on WARP (medians; 13 ms otherwise) and up to 66 ms on llvmpipe; after the burst, 18 ms.

## What this does not decide

Whether the burst should yield to a turn in flight (it cannot stop a compile it has begun; it could
wait before beginning the next), or put a kind first because the document's next page needs it
(ADR 7462 option 2). Both would shave the "at once" rows and neither touches the rows after 3 s.
`dxcompiler.dll` on top of this is ADR 7495.

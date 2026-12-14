# 7461 — A first-use pipeline costs half a second to over a second on Direct3D 12 WARP

Session 2907, a measure round. Status: **accepted as a measurement and a diagnosis; the remedy is
ADR 7462, proposed**. Rows: none changed. Context: the owner's report of 2026-12-14 that a page turn
lags in some documents and only on Windows; `crates/raster-gpu`'s `pipeline.rs` header (ADRs 0011,
0013); ADRs 1928 and 1929; `examples/frame_budget`; ADR 7463 for what was and was not measured.

## What was measured

The notebook's one adapter is `Microsoft Basic Render Driver (Cpu, Dx12)`, which is WARP, the
software rasteriser. Release builds, a headless device on the page-turn lane (`Coverage::Cpu`, the
lane `lane_for` gives a turn), 1600 x 900, a fresh process per sequence, three repeats (two where
the figure says so). `raster_gpu::Timings::phases` already names the cost, as `pipeline compile
(first use)`, and `QuorraRasterizer::last_phases` already publishes it; nothing new was added to
the tree.

The cost of one `create_render_pipeline`, per kind, read inside `PipelineStore::compile` with a
scratch timer (two runs; the timer is not in the tree):

| kind | what draws with it | WARP, DX12 (FXC) | llvmpipe, Vulkan |
|---|---|---|---|
| `RectOver`, `CoverOver` | rectangles, glyph coverage | 22 to 39 ms | 3 to 7 ms |
| `Blit` | root layer to target | 5 ms | 1 ms |
| `Composite` | a group under a blend mode | 204 to 283 ms | 14 ms |
| `Reduce` | a soft mask's reduction | 23 ms | below 4 ms |
| `ImageOver` | every image quad | **485 to 492 ms** | 18 to 42 ms |
| `LineOver` | a one-segment stroke: a rule, a table border | **1131 to 1148 ms** | 51 ms |
| `ShadedOver` | a shading or mesh quad | **1213 to 1214 ms** | 13 to 29 ms |

`RectOver`, `CoverOver`, `Composite` and `Blit` are the warm set. The other kinds compile on the
first frame that needs them, once per device and target format. On the RX 580 (RADV) none of
these exceeds the 2 ms the probe prints: the figures there were 4 to 8 ms the first time, under a
load of 130, and nothing once Mesa's cache held them.

## What a person turns to

First visit to a page that needs the kind, on a device that has drawn a text page, wall time of the
frame (medians of three; the same page's repeat is 20 to 40 ms):

| the page holds | frame | of which compile |
|---|---|---|
| text only (the device's first frame) | 284 to 291 ms | the warm set |
| an image, first of the device | 606 to 614 ms | 496 to 502 ms |
| a stroked line, first of the device | 1384 to 1433 ms | 1140 to 1186 ms |
| an axial shading, first of the device | 1301 to 1323 ms | 1228 to 1251 ms |
| a soft mask whose group holds a shading | 1405 ms | 1266 ms |
| a second image page, or a second image of one page | 20 to 24 ms | none |
| a radial shading after an axial one | 41 ms | none |
| alpha, Multiply, a transparency group, an image under `ca` | 36 to 43 ms | none (`Composite` is warm) |

A second image page does not pay again: the kind is compiled per device and target format, not per
image, per image format or per page. In the corpus's real files the first image page of a document
is the one that lags: ISO 32000-2 p2, the "me450f12" report p9 and p120, "mattgib_1" p21, the IOGP
document p20 each cost 488 to 520 ms in compile, and the pages after them in the same document do not.
`examples/frame_budget`'s 505 ms `elsewhere` on ISO p2 and me450 p120 is this one pipeline. Its
ordinary pages read 32 to 60 ms only because its warm-up page (`PDF20_AN001-BPC` p1) draws a line
and so compiles `LineOver` before the clock starts: **a window's first stroked line pays the
1.1 s the table gives, and no existing gate times it.**

The same pages on the RX 580 at a load under 32: 16 to 42 ms (`fb-linux2.txt`); ISO p2 24 ms against
the notebook's 612. The compile is a factor of 12 to 90 above llvmpipe, so it is not "software
rasterisation" that costs, but WARP's route: naga writes HLSL, FXC compiles it, WARP builds the
pipeline.

## Is the shader compiler the cost?

wgpu 30 takes `Dx12Compiler::Auto`, which uses a `dxcompiler.dll` on the `PATH` when there is one
and FXC otherwise (ADR 1928 names FXC). With the notebook's own Edge `dxcompiler.dll` (1.10.2611) on
`PATH` and no code change, `create_render_pipeline` falls to `LineOver` 252 to 264 ms, `ImageOver`
138 to 142 ms, `ShadedOver` 152 to 162 ms and `Composite` 93 to 116 ms, but the first draw then pays
WARP's own build: the content pass of those frames reads 470, 115 and 256 ms against 14, 14 and 62.
The frames: a first line 740 to 756 ms, a first image 269 to 272, a first shading 430 to 442,
against 1384 to 1433, 606 to 614 and 1301 to 1323. FXC is therefore most of the compile, and WARP's
own build, which moves to the first draw, is a large share of what is left: the frame falls by a
half to two thirds and does not vanish. No image was compared with FXC's; `dxil.dll` was not beside
the compiler; the figures say what a compiler change buys, not that it is safe.

## What is not known

Whether the owner's Windows machine has a hardware adapter, and what a vendor driver charges for
the same compile; the notebook had no interactive desktop, so no window was timed (ADR 7463). The
mechanism is shown on this adapter; that it is the owner's lag on theirs is Q2408's first ask.

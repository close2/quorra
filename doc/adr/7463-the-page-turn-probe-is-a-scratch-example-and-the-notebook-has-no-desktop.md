# 7463 — The page-turn probe is a scratch example, and the notebook has no desktop

Session 2907, a measure round. Status: **accepted**. Rows: none. Context: ADR 7461; the owner's
words of 2026-12-14; `crates/render-raster/tests/support/frame_cost.rs`; `examples/frame_budget`.

## The notebook cannot show a window

The one Windows machine this project drives is a 2-core, 4-thread i7-3540M with an Intel HD 4000
whose only adapter, to `wgpu`, is WARP (`Microsoft Basic Render Driver (Cpu, Dx12)`);
`WGPU_BACKEND=vulkan` finds none. Nobody is logged in: session 1 holds only `LogonUI` and `winlogon`.
`quorra.exe` started over ssh runs in session 0, where the swapchain refuses (`Surface::configure`,
DXGI 0x887A0022); with `--cpu` it opens a window and never draws a frame; SYSTEM scheduled tasks
that would put it on the console desktop hang at process start. **A windowed page turn, key to
landing, was therefore not timed on Windows**, nor was the WinUI 3 host. What was timed is the
frame: interpretation, scene, encode, upload and the device's passes, which is the part a window
adds nothing to but present and the toolkit's own wait. Q2408 asks for a logged-in session.

## The probe

`frame_budget` times a page against a device already warmed by a text page, and the warm-up page
draws a line, so a kind that is compiled on first use never appears in it. The probe draws a
**sequence** of pages on one device and prints each frame's wall time with
`QuorraRasterizer::last_phases()` beside it, where `pipeline compile (first use)` is already
named; `PROBE_NOWARM` starts the sequence on a device that has drawn nothing. It is 78 lines, uses
only `frame_cost`'s method (the page-turn lane, a 1600 x 900 target, the page read against its
predecessor's font cache) and public API, and it is **kept out of the tree**: an instrument added is
a deliberate change, and this round's product is a diagnosis. The session worked in
`~/scratch/agent/r2907/`, where the example and the script that writes the PDF holding one page for
each pipeline kind are kept; ADR 7462's build brings the example in with its row.
A scratch timer inside `PipelineStore::compile` (two `eprintln!`s, reverted) gave ADR 7461's per-kind
column.

## Disciplines kept and not kept

Release builds; a fresh process per sequence; three repeats, median and range shown. The Linux
figures were taken at a one-minute load under 32 (23 to 30 at the runs), unpinned: this VM has no
frequency classes (`the_performance_cores` returns none), so `turn_path`'s pinning does not apply.
The notebook has two cores and one measuring job was run at a time. The notebook's runs were not
pinned either.

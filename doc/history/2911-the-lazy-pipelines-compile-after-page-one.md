# 2911 — The page lane's lazy pipelines compile after page one, and DXC is not shipped on top

2026-12-14, `pdf-viewer-lane7`, branch `round-2911` on `main` `e945ffe4d`. ADRs 7493 to 7495 (7496 to 7500 unused); no Q. The
owner's A2408: "yes" to ADR 7462 option 1, and "yes" to shipping `dxcompiler.dll` + `dxil.dll`, to be re-evaluated after option 1
is built and measured.

- **Built (ADR 7493).** `raster-gpu`'s warm-up thread, after the existing `LaneCue::FrameCompleted` cue, compiles `PAGE_KINDS`:
  `ImageOver`, `LineOver`, `ShadedOver` in `Rgba8Unorm` and `Reduce` in `R8Unorm`, then the compute lane where asked. Asked by
  `Options::warm_page_kinds` (off by default), set by `render_raster::window_options` only. No new thread; the cue's machine gained
  one transition (the device going after a frame), checked between compiles so a closing window waits for one compile at most.
- **`PipelineStore::get` no longer compiles under the store's lock.** One slot per pipeline in flight; the lock is held to look up,
  take a slot and record. Without it a text turn during the burst would have queued behind a 1.2 s `ShadedOver` it did not need.
  Layouts and modules are shared by `Arc`. Three tests decide it by construction (a slot the test holds), not by a race.
- **Measured (ADR 7494)** with `examples/turn_sequence` (round 2907's probe, now in the tree). WARP on the notebook (FXC): the first
  image / line / shading / soft-mask turn 5 s after page one 599 / 1351 / 1294 / 1401 ms before, 104 / 240 / 72 / 139 after. A turn
  made during the ~3 s burst that needs a kind not yet built is 3 to 17 % slower (two compiles on two cores); turns needing only
  built pipelines, 11 of them in the burst's first 0.7 s, +2 to 7 ms each. llvmpipe: 41 / 72 / 36 / 57 to 20 / 18 / 20 / 43 a
  second later; overlapped turns unchanged within the spread. Page one unchanged (84.5 vs 82.5 ms WARP, 57 vs 55 llvmpipe).
- **DXC declined (ADR 7495).** v1.10.2611's two DLLs beside the executable: after the burst every kind is slower than FXC (image
  127 vs 104, line 486 vs 240, shading 275 vs 72, soft mask 329 vs 139), because WARP defers its build of a DXC pipeline to the
  first draw; DXC wins only within ~3 s of page one and costs page one 9 ms. Nothing wired; the packaging path is CI's `Package` step.
- **ADR 7462** amended to accepted (option 1), by A2408, built by 7493.
- **Teaching walks re-read and stamped**, unchanged: `how-a-page-lands-on-the-screen.md` Stage 5 and The whole walk,
  `how-a-glyph-reaches-the-screen.md` The whole walk (they name `render-raster/src/lib.rs` and `raster-gpu/src/startup.rs`).
- **Notebook.** Worktree `C:\Users\user1\pdf-viewer-r2911` (main `662c479a7` plus this round's files copied, nothing pushed), the
  DXC release unpacked at `C:\Users\user1\dxc-1.10.2611`; the DLLs copied beside the probe were removed after the run.
- **Left:** a `turn_path` row for a turn from a device that drew only text (its band is the RX 580's, where these compiles cost
  under 8 ms); a burst that waits for a turn in flight before its next compile, or orders by the next page (ADR 7462 option 2);
  a windowed turn on a logged-in Windows session.

**Gates.** `final.sh` (stamps equal at start and end; `-p` raster-gpu, raster, render-raster, quorra-draw, viewer-device, viewer-gtk,
viewer-qt, viewer-ui): fmt 0, clippy 0, bins 0, Windows lint 0, nextest 0 (1557 passed, 16 skipped; audit difference: failed 0,
expected 0), rustdoc **101** (an intra-doc link to the test-only `break_pipeline`), conf **100** (this record's Gates paragraph, not
yet written), programs 0, launch walk 0, example 0, fuzz 0. After it, the link made plain text: fmt 0, rustdoc 0 over the whole
set, clippy of raster-gpu 0; conformance rerun alone on this finished record 0 (540 passed). The notebook's release build of the probe 0.

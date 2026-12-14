# 2907 — A first-use pipeline is the Windows page-turn lag, on the one adapter the notebook has

2026-12-14, `pdf-viewer-lane7`, branch `round-2907` on `main` `c0f3a43f0`. ADRs 7461 to 7463 (7464 to 7468 unused); Q2408. The
owner: "a noticeable lag for some documents, but I have only noticed it in Windows." No crate is touched; the round's product is
the measurement and the diagnosis. A previous session of this round handed over after the headless stages and the Linux window run.

- **Adapters.** Notebook: `Microsoft Basic Render Driver (Cpu, Dx12)` = WARP (i7-3540M, 2 cores, Intel HD 4000 not offered to wgpu);
  `WGPU_BACKEND=vulkan` finds nothing. Linux headless: RX 580 / RADV / Vulkan; Linux window (Xvfb): llvmpipe / Vulkan.
- **No windowed Windows turn was timed** (ADR 7463): nobody is logged in on the notebook; `quorra.exe` over ssh dies at the
  swapchain or, with `--cpu`, never draws. The WinUI 3 host was not built. Q2408 asks which machine saw the lag.
- **Cause (ADR 7461).** The first frame needing `ImageOver`, `LineOver` or `ShadedOver` compiles it inside itself: 0.49, 1.14 and
  1.21 s per `create_render_pipeline` on WARP (`Reduce` 23 ms, `Composite` 200 to 280 ms). Once per device and format: a second
  image page costs 20 to 24 ms. `frame_budget`'s 505 ms `elsewhere` on ISO p2 and me450 p120 is `ImageOver`. Its warm-up page draws
  a line, so no gate times `LineOver`'s 1.1 s. llvmpipe pays 12 to 90 times less; RADV under 2 ms.
- **Windows vs Linux, frame_budget** (min of 3, 1600x900; Linux at load 23 to 26): ISO p2 turn 612 vs 24.5 ms, me450 p120 612 vs
  19.2; ordinary text pages 32 to 60 vs 14 to 37 (the notebook's CPU, about 2x, not a lag); revisit (`warm`) 14 to 21 vs 1 to 1.6.
- **Linux window, key to landing** (Xvfb, llvmpipe, load 11 to 32, 6 to 12 runs a document): first visit medians 28 to 177 ms,
  revisit 22 to 197, held key 26 to 275 (ISO p1 `held` landed 4 of 10); `tools/` holds no script for the aggregation, which read the `--trace` lines.
- **Compiler (ADR 7461).** A `dxcompiler.dll` on `PATH` (wgpu's `Auto`) cuts the first-use frame by a half to two thirds
  (line 1400 to 750 ms, image 610 to 270, shading 1310 to 436); WARP's build then falls on the first draw. Not verified for output.
- **Proposed, not built (ADR 7462):** compile the page lane's lazy kinds on the warm thread after the first frame, as the compute
  lane already does (`LaneCue`); gate with a probe from a device that has drawn only text. Q2408 asks the owner three things.
- **Instrument.** `pipeline_probe.rs` (78 lines, public API only) is not in the tree (the session worked in `~/scratch/agent/r2907/`); a scratch
  timer in `PipelineStore::compile` was reverted. Disclosed: one `pkill -u quorra -x Xvfb` (a kill by name pattern) in the
  previous session, to clean up its own display.
- **Left:** a windowed turn on a logged-in Windows session and on the owner's adapter; ADR 7462's build and its row.

**Gates.** `final.sh` on the source (stamps equal at its start and end; docs only, so clippy, bins, nextest, rustdoc, fuzz and
the walks have no crate to run over and were not run): fmt **1**, on `crates/pdf-archive/src/table/fonts.rs:1241`, which is `main`'s own
text (`git diff HEAD` of the crate is empty) and is lane 4's file, so it is not touched here; Windows lint 0; conf **100** on this
round's own documents (the Gates paragraph missing, and two paths outside the tree named for what they hold), rerun alone on the
corrected documents as 0.

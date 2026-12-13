# 2864 — A paint texture held to the adapter's side, and every device wait bounded

Lane 6 (audit), in `pdf-viewer-lane6`, branch `round-2864` from `main` at `a107c2696`. Two medium findings of the
owner's second audit's queue, Q022 and Q024.

**2313-S01 (ADR 7117).** `construct.rs` reads `max_texture_dimension_2d` into `Limits::max_target_size`, used for
targets, the atlas and read-back and never for an image or mesh: the finding stood. The check is at the frame, not the
upload, because the texture an image becomes is the frame's choice (its reduction's grid when drawn shrunk, full size
when sampled at one pixel or more). `Device::refuse_oversized_paint_textures` runs in `submit_encoded` beside
`price_internal_textures`, before anything is acquired, and answers `RenderError::PaintTextureTooLarge { resource,
width, height, limit }`; `viewer-device`'s `remembered` keeps it as a fact about the frame, and the window draws that
frame on the processor, said aloud. Tests: `tests/a_texture_past_the_adapter_limit_is_refused.rs` (a 1 x (limit+1)
image and mesh on lavapipe, 64 KiB each; the same image drawn reduced and an image at the limit draw), the unit test
`texture_limit_tests` with the limit lowered to eight, and a `remembered` case. Planted (the call commented out),
both integration tests panic in wgpu's default handler with `Validation Error`.

**2317-C04 (ADR 7118).** One bound, `raster_gpu::device::DEVICE_WAIT` = 60 s, `render-gpu`'s figure for the same
device and software rasteriser. `readback::wait_for` holds it for the frame wait and the compute lane's flag read; the
test readbacks of `winding.rs` and `present/pass.rs` call it; `render-raster`'s two video polls name it. A timeout is
`RenderError::DeviceLost` (wgpu leaves the work running and the buffers mid-map, so the device is not drawn on again);
the video conversion keeps its `VideoDevice` string and drops its size's resources. Tests: `readback::tests::
a_wait_past_the_bound_is_the_device_lost`, and `tests/every_device_wait_is_bounded.rs` in both crates.

**Queue.** 2313-S01 FIXED r2864 (ADR 7117; tests a_texture_past_the_adapter_limit_is_refused::{an_image_sampled_at_
full_size_past_the_limit_is_refused_and_its_reduction_draws, a_mesh_past_the_limit_is_refused}, device::resident::
texture_limit_tests). 2317-C04 FIXED r2864 (ADR 7118; tests readback::tests::a_wait_past_the_bound_is_the_device_lost,
every_device_wait_is_bounded in raster-gpu and render-raster).

**Teaching and ledger.** `how-a-page-lands-on-the-screen.md` Stage 5 re-read whole against `lanes.rs` and
`device/render.rs`: nothing it says changed; stamped. No clause row touched (device limits and waits are no ISO 32000
clause). No owner audit file edited; `expected-failures-current.json` unchanged (empty).

**Gates.** `final.sh` over `raster-gpu` and its seven reverse dependencies, GPU tests on lavapipe, one run, stamps
equal: fmt 0, clippy 0, bins 0, windows 0, nextest 0 (1542 of 1542), audit-diff 0 (failed 0, expected 0), doc 0,
conformance 100, fuzz 0. Conformance failed only on this paragraph's placeholder. Reruns on this record: 540 of 540;
two earlier reruns failed `hostile_shapes::a_body_past_its_processor_time_is_named` alone (a 50 ms processor-time
bound under four lanes' load), which passed in the gate run and three of three alone.

**Left, in order.** (1) Tiling an over-limit image texture to keep such a frame on the device, if a case is measured.
(2) `VideoPass::read_kept` (oracle path, `&self`) cannot drop its buffers on a timeout.

# 7118 — Every device wait is bounded, and a timeout is the device lost

Session 2864. Status: **accepted**, built in `raster/crates/raster-gpu/src/device.rs` (`DEVICE_WAIT`),
`readback.rs` (`wait_for`, `poll_answer`), `compute.rs` (`read_flag_and_total`), the test readbacks of `winding.rs`
and `present/pass.rs`, and `crates/render-raster/src/video.rs`. Context: review 2317 finding C04; ADR 2675 (the
shared RX 580 is known to hang); `render-gpu`'s `GPU_WAIT_TIMEOUT_SECS`.

## The question

`raster-gpu`'s frame wait, the compute lane's flag read, two test readbacks and `render-raster`'s video conversion
polled the device with no timeout. These waits run on the device's render thread and the video thread, which the
window's thread joins at drop: a wedged device froze the window at close, and kept its last frame with nothing said.

## The bound

`raster_gpu::device::DEVICE_WAIT`, sixty seconds, one constant every wait names. It is `render-gpu`'s figure for the
same device and the same software rasteriser: what lavapipe was measured to need, with room, for a large page at high
resolution in CI. No frame `raster-gpu` draws asks more of a device than that page, because a target is held to
`max_texture_dimension_2d` a side and a frame to its byte budget. A hardware device that has not finished in a minute
has wedged; an interactive bound would be far shorter, but a bound shorter than a software device's worst page would
turn a slow CI run into a lost device, which is the failure `render-gpu`'s slice comment records.

## What a timeout becomes

wgpu's contract (`PollType::Wait`, `PollError::Timeout`): the wait returns, the device is not lost, and the work keeps
running. The buffers that work writes stay mid-map, so a later frame that copied into them or mapped them again would
meet a validation error — a panic on a headless device. So a timeout is `RenderError::DeviceLost`, saying the bound:
every caller already stops drawing on a lost device (`viewer-device` keeps it as `Kept::Device` and the processor
draws every later frame, said aloud), which is the only answer that never touches those buffers again. The compute
lane's flag read met any poll error as `ReadbackFailed` (asked again); a timeout there is now the device lost, for the
same reason. The video conversion's error stays the `VideoDevice` string its callers handle, and a timed-out
conversion drops its size's resources so the next picture builds fresh ones.

## Tests and gate

`readback::tests::a_wait_past_the_bound_is_the_device_lost` (the mapping; a submission that never completes is not
constructible on a real device), and `tests/every_device_wait_is_bounded.rs` in both crates: no
`wait_indefinitely` or `timeout: None` remains in either crate's source, test modules included.

## Not done

`VideoPass::read_kept`, the oracle comparison's read of a kept picture and never a window's path, takes `&self` and
cannot drop its buffers on a timeout; it returns the error and the comparison stops there.

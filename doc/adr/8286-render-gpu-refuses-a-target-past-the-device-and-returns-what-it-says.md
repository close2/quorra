# 8286 — render-gpu refuses a target past the device, and returns what the device says

Session 3010. Status: **accepted**. Finding 2479-K07. Context: CLAUDE.md principle 1, ADR 2665 (a test that dies
mid-device on the shared card), `crates/render-gpu/src/lib.rs` (`fits_the_device`, `captured`, `GpuContext`).

## What was wrong

render-gpu installed no uncaptured-error handler and opened no error scope, and wgpu's default handler panics. A target
past `max_texture_dimension_2d` — which the suites' budget of 2^30 pixels admits — panicked inside `create_texture`: in
the comparison's scripted run on the RX 580, a process dying with its device open.

## Decision

- **Refused by name, before the device is asked**: `render_to_texture` compares the target with
  `max_texture_dimension_2d` (the band strip is no wider), and `read_pixels` the staging buffer with `max_buffer_size`;
  either refusal is `GpuRasterError::PastTheDevice { width, height, limit, allowed }`. `Device::limits` is a copy, so
  no wait on the device is added.
- **Every render and readback runs in three error scopes** (validation, out-of-memory, internal), popped innermost first
  and driven by the existing `drive`; what one caught is `GpuRasterError::Device(words)`, and it wins over the work's own
  result, because it names the cause.
- **An uncaptured-error handler records instead of panicking**; `rasterize` returns what it heard during the frame as
  `Device`, and `GpuContext::take_uncaptured` hands it to any other caller. Installing it stores a closure: bring-up
  waits on nothing new (CLAUDE.md principle 2's rule), and render-gpu is the comparison backend, off the launch path.

The adapter's limits are still requested whole (Vello's compute pipeline needs them); the check is per target.

## Tests

`headless_gpu::a_target_past_the_adapter_s_side_is_refused_by_name` (side + 1 by 1 → `PastTheDevice` with the device's own
limit, nothing recorded); `tests::a_validation_error_inside_the_scopes_is_returned_as_the_device_s_words` (a buffer one
byte past `max_buffer_size` inside `captured` → `Device`, the handler empty).

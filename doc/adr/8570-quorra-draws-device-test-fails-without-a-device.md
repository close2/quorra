# 8570 — `quorra-draw`'s device test fails without a device

Session 3045. Status: **accepted**. Context: review 2482's I02, ADR 0004 ("A skipped GPU suite is
worse than a failing one: it reports success while verifying nothing").

`a_page_is_drawn_at_its_size_in_dots_and_its_colour` returned, and so passed, when the binary exited 1
with "no graphics device", which is exactly what a regression in `render-raster`'s headless bring-up,
the adapter selection or the lock hook produces. The early return is removed: no device is a failure
with the command's standard error in its message. This machine has a hardware adapter and lavapipe,
and CI's `test` job installs lavapipe; no other job runs this crate's tests.

The planted check: the test run with `VK_ICD_FILENAMES` naming no file and `WGPU_BACKEND=vulkan` fails.

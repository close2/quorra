# 8559 — A video picture is checked against the device's limits, and its allocations are scoped for memory

Session 3044. Status: **accepted**. Finding 2475-R06. Context: `crates/render-raster/src/video.rs` (`captured`, `make_sized`), ADR 3529, 2313-S01.

## What was wrong

`captured` pushed validation and internal error scopes and not out-of-memory, and nothing compared a picture with the device's limits, so an allocation the device could not make reached the uncaptured handler and `convert` answered with an empty texture.

## Decision

`captured` pushes an `OutOfMemory` scope as well, and `make_sized` refuses a picture whose sides pass `max_texture_dimension_2d` or whose buffer passes `max_buffer_size` or `max_storage_buffer_binding_size` before the device is asked, naming the limit. No crate budget is added: the device's stated limits are the bound, and the out-of-memory scope catches what lies inside them and still cannot be had.

## Tests

`video_conversion::a_picture_past_the_device_s_side_is_refused_by_name`: a picture one texel past the side is refused naming `max_texture_dimension_2d`; without the check it was wgpu's bare "Validation Error".

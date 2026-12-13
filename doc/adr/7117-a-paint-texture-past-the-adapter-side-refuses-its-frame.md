# 7117 — A paint texture past the adapter's side refuses its frame

Session 2864. Status: **accepted**, built in `raster/crates/raster-gpu/src/device/resident.rs`
(`Device::refuse_oversized_paint_textures`, `texture_fits`), `error/render.rs`
(`RenderError::PaintTextureTooLarge`), and `crates/viewer-device/src/renderer/lanes.rs` (`remembered`). Context:
review 2313 finding S01; ADR 1831 and CLAUDE.md principle 2 (a frame the device refuses is drawn on the processor,
said aloud); ADR 0056 (one enum for a refused frame).

## The question

An image's or a mesh's texture reached `create_texture` at a size never compared with the adapter's
`max_texture_dimension_2d`, which `Limits::max_target_size` already carries for targets and the atlas. A 1 x 20 000
image (80 KB) passed every upload check. Past the limit `create_texture` is a wgpu validation error: in the window it
is recorded by the one uncaptured-error handler and the frame is wrong with nothing typed; on every headless device,
which installs no handler, wgpu's default handler panics, and the workspace builds with panic=abort. A planted run of
this round's test without the check panics in both cases with `wgpu error: Validation Error`.

## The decision

- **The frame refuses, not the upload.** What texture an image becomes is the frame's choice: drawn reduced it is
  made at its reduction's grid (`div_ceil` of each side by the encode's factors), drawn at one device pixel a sample
  or more it is made full size. Refusing at upload would send every frame of a wide scan to the processor, including
  the page-width ones that need a small texture. A mesh is always made full size, and is checked at the same place
  so that one refusal covers both.
- **Phase one.** The check runs in `submit_encoded` beside `price_internal_textures`, before any texture, buffer or
  target is acquired, so a refused frame draws nothing and acquires nothing. A texture an earlier frame made is not
  re-checked (it fitted); an id the device has not got is left to `fill_sampled`'s refusal, which names it, so the
  order of the existing refusals does not move.
- **What it becomes.** `RenderError::PaintTextureTooLarge { resource, width, height, limit }`, carried as
  `QuorraRasterError::Render`, which the window already answers by drawing the frame on the processor and saying
  so in the title and on the terminal. `remembered` keeps it as a fact about the frame: the same pages at the same
  magnification ask the same texture.
- **What the user sees.** The page magnified past the point where an image's full-size texture would exceed the
  card's side (16 384 texels on the RX 580 and on lavapipe) is drawn correctly by the processor lane, with the
  refusal's words said aloud; zooming back out returns it to the device.

## Not done

Tiling an over-limit texture as the atlas tiles would keep such a frame on the device. It is a construction of its
own and has no measured case; the refusal is the correct answer until one exists. A recording uncaptured-error
handler on headless devices (the review's second suggestion) is not added: with this check no known path reaches
`create_texture` past the limit, and a handler would turn a future validation error into a silently wrong frame.

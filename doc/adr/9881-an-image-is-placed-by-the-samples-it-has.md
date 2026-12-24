# 9881 — An image is placed by the samples it has

Status: accepted, 2026-12-23; the built part is `render-cpu`'s `image.rs`.
Context: review 2373, finding P04.

## The question

The software rasteriser maps an image's samples onto the unit square by dividing by its width and
height, and took both through a 16-bit integer, clamped at 65 535. ISO 32000-2 §8.9.5.2 maps the whole
image to the unit square whatever its size, and a strip of a scanned drawing is longer than that. Such an
image was drawn too large, and its end fell outside the page.

## Decision

**The dimension is narrowed to `f32` directly.** Every integer below `2^24` is exact there, and past it
the error is a part in `2^24` of the image, less than a pixel of any raster this program makes.

## What was not chosen

Refusing the image. Its samples were already decoded and bounded where it was read.

## Consequences

Only an image with a side above 65 535 samples changes.

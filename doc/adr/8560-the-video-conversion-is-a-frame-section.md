# 8560 — The video conversion is a frame section of its own

Session 3044. Status: **accepted**. Finding 2475-R07. Context: ADR 2664, ADR 3093, `raster/crates/raster-gpu/src/section.rs`, `crates/render-raster/src/lib.rs`.

## What was wrong

The conversion recorded, submitted and waited through the device's own `wgpu` handles, inside the lifetime section and no frame section, so the lock log recorded none of its holds and no clock could start inside it.

## Decision

`raster-gpu`'s `InSection` gains `framed` and `framed_mut`, which run work on the wrapped value inside a `DeviceWork::Frame` section of the device it shares — the seam for a caller that uses the device's handles directly. `convert_picture`, `VideoSink::convert` and `VideoSink::read_back` each run inside one, compile included. Additive: no existing caller changes.

## Tests

`tests/video_sections.rs`: a recording hook that also takes the shared lock; each of the three calls is told as exactly one frame section (none before).

# 10140 — What is drawn while nobody waits stands beside the page

Status: accepted. Session 3307. Review 3303's P07. Amends ADRs 0443 and 0699, whose cost it removes.

Code: `crates/render-raster/src/present.rs` (`QuorraWindowRenderer::render_aside`),
`crates/render-raster/src/cache.rs` (`begin_beside`), `crates/viewer-device/src/renderer/retained.rs`,
`sharp.rs`.

## Context

A window at rest draws each page small, for a later view to stand on (ADR 0443), and the settled view at
twice its size (ADR 0699). Both went through the slot that holds the window's own scene, which keeps one
encode. So each replaced it, and the first frame after a rest, whether a caret, a hover or the start of a
scroll, encoded a page that had not changed. Both ADRs record that as a cost taken; ADR 0443 measured
82.0 ms for the frame against 1.9 ms as a replay.

## Decision

**An idle draw leaves the held scene and its encode as they were.** Where the held scene draws the idle
frame too, which a scene that read no view does at any placement (ADR 0702), it is drawn through
`Device::render`, which reads a scene and keeps no encode. Otherwise a scene is built beside it, drawn
once and let go. It is culled to its frame, because nothing later is drawn from it.

**A scene beside the page's uses the page lane's caches**, so the outlines the page uploaded are found
and none is sent twice. The caches protect what the current scene used by a clock that a build moves; a
scene beside the retained one does not move it, and what it touches is stamped one tick back. So the
page's resources stay protected while its encode names them, and the idle scene's own are the first to go
when the device runs short. A page that is finished by passes of its own (ADR 3701) begins a frame for
each, and those stand under the same rule.

A processor's picture is uploaded the same way, and the chrome's lane is not touched by any of it.

## What it costs

One translation of the page for each idle draw of an arrangement whose scene is of its own view, where the
slot was rebuilt for it before as well: the count is the same, and the rebuild of the window's scene after
it is gone. A glyph atlas that has to be repacked for the small picture still takes the page's encode with
it, as any frame's repack does.

The idle build of ADR 2134 still goes last, now because it is the dearest of the three and not because
the others would undo it.

## What shows it

`crates/render-raster/tests/idle_draws_keep_the_page.rs`: after each page drawn small and the view drawn
at twice its size, the window's next frame is `EncodeSource::Replayed` with its scene kept, for one page
and for a spread, and the idle draws upload no outline. `viewer-device`'s
`the_frame_after_a_rest_replays_the_page` asks it of the render thread. `cache.rs`'s
`a_scene_beside_the_retained_one_does_not_make_its_outlines_evictable` holds the clock.

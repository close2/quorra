# 3098 — The glyph and page walk audit findings are answered

2026-12-20, `pdf-viewer-lane5`, branch `round-3098` on `main` `efdbe3c4f`. ADRs 8982 to 8989 unused; no
question. Lane 5, the audit queue from the back: Q090's glyph-walk findings 2321-W39 to W44, Q089's
page-walk findings W23 to W27 and glyph-walk W37.

- **Each finding checked against the code and the walk as `main` has them**: twelve were queued
  `open?`; eleven are stale and one held in part.
- **Stale, fixed by the walks' last re-reads.** `cb06817d7` (the page walk): W23 (`Command`'s five
  variants, a shading a `Paint`, clips and soft masks tables by `ClipId` and `SoftMaskId`), W24
  (`TargetSpec` is width, height and transform; `for_page` takes the scale and the pixel bound),
  W26 (stage 7's stale stand-in cites `viewer-device/src/stale.rs`), W27 (the n-th recovered page
  object in ascending object number, with its box in stage 2's diagram). `8432abe7e` (the glyph
  walk): W37 (`without_point_contours` first, an empty outline `Ok(None)`, then
  `wound_counter_clockwise`, text and diagram), W39 (the outline cache bounded in bytes by
  `MAX_OUTLINE_BYTES`, over the font's faces and the borrowed ones of ADR 3067), W40 (one
  `Unsupported::Font` sentence per kind of loss per font), W41 (all four `CodeMapping` variants and
  the substituted composite route), W42 (the tiling branch of `fill_glyph`, ADR 0735 cited for the
  tiled stroke), W43 (a hidden layer drops fill and stroke and keeps the clip, §8.11.3.1), W44
  (`drawn_glyph` is named as the step `outline` takes before stage 3's cache, and sits in stage 3's
  diagram). Each was read against `display_list.rs`, `backend.rs`, `page.rs`, `drawing.rs`,
  `content.rs`, `paint.rs` and `glyph_painting.rs` as they stand; none of the text contradicts them.
- **Held in part: W25.** The page walk's stage 6 named a group's alpha, clip, blend mode, soft mask,
  isolated and knockout flags and its blending space, but not `alpha_is_shape`; it now says what
  the field is (an equality that lets a backend composite without a second channel, which a backend
  may always ignore).
- **Teaching**: the page walk's stage 6 re-read whole against `display_list.rs`, `render-cpu`'s
  `compose.rs`, `blend.rs`, `groups.rs`, `soft_mask.rs` and `raster-gpu`'s `compose.rs`, stamped
  (`how-a-page-lands-on-the-screen.md#Stage 6`); the stamp file is unchanged, since no file the stage
  rests on moved. Every other stage of both walks was read only for the findings and is not stamped.
- **Queue**: all twelve marked in the round's audit queue (eleven STALE with their commit, W25 FIXED
  r3098). No owner audit file, review or manifest edited; no ledger row moves.
- Left: the text walk's W33 to W36 (lane 6's), which this round did not read.

**Gates.** `final.sh` on the final source, a docs-only change with no crate file edited, so the template's
clippy, bins, nextest and rustdoc stages (which build and test crates) were not run and no `-p` set
was named: fmt 0, Windows lint 0, conformance 0 without `records` (562 of 562); the first run's one
failure, this record naming a path outside the tree, was fixed and the whole stage rerun on the
final source, the two stamps equal. The teaching gate passes with the stage 6 stamp. Then `records`
alone, on this paragraph: exit 0.

# 10067 — Text is clipped away by the clip's path and not by its rectangle

Status: accepted, 2026-12-24; built in `pdf-model` `content/clipped.rs`, `content/text/show.rs`. Amends ADR 10061 point 4. Context:
the third doubt of round 3291's draft. Tests: `content/clipped.rs`, `tests/replaced_text_ledger.rs`
(`text_outside_the_shape_of_a_clip_is_away_though_it_is_inside_its_rectangle`).

## The question

ADR 10061 leaves text out of the layer under a picture where the page does not show it, and judged a clip by the rectangle around
it. ISO 32000-2 section 8.5.4 clips by the path. Text in the corner of the rectangle of a round clip is on no page, and was laid
under the picture for a reader to find.

## Decision

1. **The path decides, for the text the rectangle does not settle.** The interpreter holds it: each clip of the display list has its
   path, its transformation, its fill rule and the clip it stands in.
2. **Every doubt is answered by keeping the text.** A glyph's box that touches the path is in. A curve is taken for the hull of its
   control points, an eighth of it at a time. A box each clip of a chain leaves some of is in, though the clips may
   share nothing of it.
3. **It is bounded.** A step is one command of a clip's path looked at once, and one run of a page has 33 million. Past them the
   rectangle decides alone, as it did.

Only a caller that keeps a ledger asks, so a page drawn for a window pays nothing for it.

## Cost

The box of a glyph is as tall as its font's ascent and descent, so a mark that is clipped away inside a box that is not is still
laid. Text hidden by its colour or under other marks is laid as before (ADR 10061).

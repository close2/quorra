# 9729 — A full field is measured by the layout that draws it

Status: accepted. Session 3220. Review 3211 finding I11. Clauses: ISO 32000-2 §12.7.5.3's Table 231 bit 24, §12.5.4,
§12.5.5, §12.7.4.3.

## Context

A text field that may not scroll accepts no text past the end of its box. `accepted_prefix` found that end with a box and
a layout of its own: `/Rect` less the border's width, in the plain layout. The drawing insets by the border's thickness,
which is twice the width under a relief; it lays the text out in the stored stream's `/BBox` where there is one; and it
sets a rich text field in its `/DS`. So a field took characters its own edge then clipped, or refused some it had room
for.

## Decision

1. **The box is `frame`'s**, which the caret, a click and a selection are already answered from.
2. **The layout is `field_text`'s**, on the value as typed and unformatted. It echoes a password, takes the rich text
   route and falls back to this program's face by itself, so none of the three is repeated here.
3. **A value that cannot be laid out is accepted.** The function's own statement said so and the code refused every
   prefix; the drawing reports what is missing.

Not settled here: a regenerated stream that names a font of its own under the `/DA`'s name is drawn in that font, and the
caret's layout and this one measure in `/DR`'s.

Tests: `pdf-model`'s `variable_text`: `a_field_that_may_not_scroll_is_full_where_its_text_reaches_its_box`.

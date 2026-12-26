# 10061 — The text under a picture is laid in pieces the page shows

> **Amended by ADR 10289**: a character is laid whatever the width of its box, and one of no size counts as unseen.

Status: accepted, 2026-12-24; built in `fonts/photographed/pieces.rs`, `text_layer.rs`, and in `pdf-model`
`content/ledger.rs` (`Replaced`, `clipped_away`), `content/marked.rs`, `content/text/show.rs`. Amends ADR 9981.
Context: review 3290, findings C03, C04, C07 and C08. Tests: `tests/archive/the_picture_is_always_had.rs`,
`pieces_tests.rs`.

## The question

ADR 9981 lays each character code's text at the box of its glyph. Four kinds of text did not come back:

- a replacement (ISO 32000-2 section 14.9.4's `/ActualText`) of more than 256 units of UTF-16. It was one code's
  destination, and section 9.10.3 gives a destination "up to 512 bytes", so readers drop it, this one among them;
- a replacement over a drawing: a letter that is a path or an image has no glyph, so its text had no place, and the
  report said the page's text was all there;
- vertical writing: every glyph was laid upright, so a line of ten characters read back as ten lines;
- and text the page does not show, off its edge or clipped away, was laid although nobody can see it.

## Decision

1. **A replacement is cut into pieces of at most 256 units**, after a space where there is one, each over its share
   of the box.
2. **A drawing that stands for characters has the rectangle of its marks.** The interpreter already kept that
   rectangle for a structure element's content (section 14.8.3.3); it keeps it for a replaced sequence too, but only
   for a caller that asks for a ledger. Where the text goes on from the drawing without a break, it is laid on the line
   of the glyph beside it and reaches to it, because a reader infers a space from a gap.
3. **Vertical writing is laid as text that runs down the page**, its box turned a quarter. Section 9.4.4 lets a text
   matrix turn a line, and every reader follows one, while the writing mode of section 9.7.4.3 would ask for a composite
   font and its `CMap`, for glyphs that mark nothing.
4. **Text wholly off the page or wholly outside the bounds of its clip is left out and counted**, in
   `PhotographedPage::unseen_characters`. The bounds and not the path: text inside the rectangle of a clip that is no
   rectangle stays, so that nothing visible is lost.
5. What `Interpretation::text` and `text_layer` answer does not change; a viewer's selection and search read those.

## Cost

A character that is half off the page is laid whole. A drawn letter three lines tall is found on its first line only.
A replacement's pieces share its box evenly, so a word in it is found near its place and not at it. Text hidden by its
colour, or under other marks, is still laid: nothing in the file says that it is not meant to be read.

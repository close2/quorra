# 10069 — A drawn initial stands on the line of its word, and a vertical run is one glyph wide

Status: accepted, 2026-12-24; built in `pdf-archive-convert` `fonts/photographed/pieces.rs` (`joined`, `beside`, `down_the_page`).
Amends ADR 10061 points 2 and 3. Context: review 3292, findings C03 and C04. Tests: `pieces_tests.rs`,
`tests/archive/the_picture_is_always_had.rs` (`a_drawn_initial_after_a_heading_is_read_back_with_its_word`).

## The question

- A drawing that is a letter was laid on the line of the glyph before it in the text, if there is one. In a book that is the
  heading's or the last paragraph's, whose line the letter does not stand on, and then the letter kept a box several lines tall.
  ISO 32000-2 section 14.9.4 gives "inline graphics corresponding to letters in an illuminated manuscript" as a case.
- A replacement over several glyphs of vertical writing was laid in a box as wide as the run is long.

## Decision

1. **Of the glyph before a drawing and the one after it, the drawing is on the line it covers more of**, and on its own where it meets
   neither. It reaches to each of the two that stands on that line.
2. **One letter, then a break, then small letters is a drawn initial and its word**, where they are no more than half an em
   apart. The break is this reader's inference and no statement of the file: a drawing has no glyph, so the distance was
   measured from the heading. Farther apart the letter is laid on the line and not up to the word.
3. **A vertical run's box is as long as the run and one em wide**, the em being the height of one of its glyphs (section 9.7.4.3).

What `Interpretation::text` answers for a page is as it was: only what the archive holds under a picture changes.

## Cost

Half an em is a choice. A single drawn letter that is a word by itself, such as the article "A", is joined to a word that follows it
that closely after a heading.

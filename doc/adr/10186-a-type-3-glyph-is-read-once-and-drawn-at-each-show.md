# 10186 — A Type 3 glyph is read once and drawn at each show

Status: accepted. Session 3322. Builds 3303-P16 of [review 3303](../reviews/3303-performance-evaluated.md).
Code: `crates/pdf-model/src/content/run/remembered.rs`; `draw_type3_glyph`'s use of it in
`crates/pdf-model/src/content/text/type3.rs`.
Clauses: ISO 32000-2 §9.6.4, §8.6.8, §8.7.2, §8.9.7, §7.8.3.

## What was counted

A glyph description is a content stream, and §9.6.4 runs it at each show. A page of one bitmap glyph, an inline image of
8 by 8 samples under `d1`, took 31 700 instructions a show. About 7 400 found the inline image's end, 7 000 drew it,
3 800 told the operators apart, 1 400 fetched the stream, and most of the rest cloned state and wrote two strings for
a report nobody asked for.

## Decision

**What is remembered is the reading, not the marks.** The second show of a description reads it into a list of what it
does: `d1`, `q`, `Q`, `cm`, a path filled, an inline image. Every later show does those things with the same functions
that do them for any other mark, so everything a show brings of its own is taken there as it always was: the colour
`d1` leaves to it, the clip, the soft mask, the blend mode, the overprint, the hidden layer, the pattern whose cell it
stands in, the matrices.

**The list is closed.** A description with any other operator is interpreted at every show, as before: one that sets a
colour, a graphics state or a clip, strokes, shows text, does `Do`, opens marked content. So is one whose reading
repairs, reports or cuts anything, because a report belongs to the page and is made each time.

**What it is kept under is two things:**

- the **object** the description is. Not the glyph's name or its code: two fonts may give one name to two
  descriptions. A description that is no indirect object is not kept;
- the **resources** it was read with, told by the dictionary's own map (ADR 10123 has why). An inline image's `/CS` may
  name an entry of theirs, and Issue #128's search gives one description another font's dictionary.

**What a run stops at is asked before a show is drawn from a reading.** Where the depth of nested streams is reached, or
the loop's check of the display list's size falls inside the glyph, the description is interpreted, and stops or
reports where it did. The operators are counted, and the saved states charged, as a run does it.

A page read for a ledger is interpreted throughout, since a ledger is told of every operator.

## The bounds

Eight MiB in one interpretation; past it no further description is kept. Nothing outlives the interpretation.

## What it is worth

The page of one bitmap glyph: 31 700 instructions a show before and 11 950 after, counted at 20 000 and 40 000 shows.
The page `bitmap_glyph_kinstructions` counts, 4 000 shows of twenty-six letters, a quarter of them paths: 165.5 million
instructions before and 64.8 million after, the C library's among them.
What is left is the image's own drawing.

## What it costs

An operator added to the interpreter is not in the list until somebody adds it, which costs time and is never wrong. A
change to what `q`, `cm`, a fill or an inline image does before it reaches `end_path` or `draw_image` has to be made in
both places, and the test below is what says so.

Two small functions the interpreter's loop reads its operands with have a copy for each of the two readers
(`Operator::operands_counted`, `corners_from`), as `next_step` has (ADR 4078). Shared, the compiler made calls of the
loop's own, and `named_space_kinstructions` rose from 34 116 to 34 491, past its band. With the copies it reads 34 303.

## What holds it

`a_page_of_remembered_glyphs_is_the_page_as_written` shows twenty-one descriptions in eight settings, two fonts and
three shows each, and holds the whole interpretation (the display list command for command, the text, the reports, the
charges) to one in which every description is interpreted. The three tests of the module were seen red with each of
these left out in turn: the resources in the key; the object in the key; `d1`; the matrix `Q` puts back; the order of
`cm`; the filling rule; the name an image's space was stated under; the operators counted; the saved states charged; the
points charged; the host's allowance for nested streams; and, of what keeps a description off the list, a colour set
under `d0`, operands too many or too few, a number repaired, a `q` left open, and an image without its extent.

One call is made without having been seen to matter: the settling of §11.6.4.3's alpha source at the end of a show.
Three things a run does are left out, because no operator of the list asks for them: the state a pattern set by the
description would begin with, the description's place on the chain that names a cycle, and the question whether the
layer is hidden, since a glyph of a hidden layer is not drawn at all.

`bitmap_glyph_kinstructions` in `doc/checks/turn-path.toml` holds the count.

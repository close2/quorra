# 10066 — What a page's reading says of its text is of one run, and says why a mark is missing

Status: accepted, 2026-12-24; built in `pdf-model` `content/ledger.rs` (`Ledger::begin_run`, `Marks`), `content/marked.rs`,
`content/image.rs`, and in `pdf-archive-convert` `fonts/photographed/pieces.rs`, `photographed.rs`. Amends ADR 10061. Context:
review 3292, findings C01 and C05. Tests: `pdf-model` `tests/replaced_text_ledger.rs`, `tests/archive/the_picture_is_always_had.rs`
(`text_that_stands_for_what_was_not_drawn_is_not_said_to_be_clipped_away`).

## The question

The ledger ADR 10061 extends says where the content is that an `/ActualText` stands for. It was wrong in two ways.

- **A page may be run more than once.** One whose group is `DeviceCMYK` (ISO 32000-2 section 11.4.7) is run for three components
  and again for the fourth, each run writing the whole text and taking back the spaces it supposed too soon. The places
  the first run recorded were kept beside the second's, moved back a second time, and named other text.
- **A sequence without marks has one of several reasons, and one was given for all**: the text was said to lie off the page or to
  be clipped away. It may be an image this reader refused, or a layer turned off, or nothing at all.

## Decision

1. **Each run of a page's content begins with nothing recorded of its text.** What the lists that cannot differ hold (the
   resources selected, the marks a font lacks) stays.
2. **The ledger says which of four it is** (`Marks`): the rectangle of the marks; refused, with the rectangle where it is known;
   clipped away; or nothing, which is also what section 8.11 hides.
3. **Text that stands for an image this reader could not draw is laid where the image would be**, the unit square of section 8.9.5
   under the transformation in force, as far as the clip leaves it. The picture lacks the image and is said to
   (`picture-incomplete`), and the text is all that is left of it.
4. **Where nothing says the place, the text is left out and counted for that reason** (`PhotographedPage::unplaced_characters`), and
   what is hidden is not counted, as hidden glyphs are not.
5. **A page none of whose text is laid is not said to have its text under the picture** (`PhotographedPage::text_laid`).

## Cost

One rectangle and one flag more on each open marked-content sequence, on a tagged page only. A sequence that drew one mark and
was refused another has the rectangle of what was drawn.

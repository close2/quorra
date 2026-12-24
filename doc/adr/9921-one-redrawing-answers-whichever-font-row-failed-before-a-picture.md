# 9921 — One redrawing answers whichever font row failed, after the rewrites and before a picture

Status: accepted, 2026-12-24; built in `crates/pdf-archive-convert/src/redrawn.rs`, `config.rs` and
`doc/profiles/`.
Context: ADRs 9869 (what a site accepts it accepts there), 9870 (the picture is the last step), 9901,
9903.

## The question

ADR 9869 has a profile accept a loss at the site it names and nowhere else. Some forty font rows can
hold what outlines answer, from an unembedded program to a refused `CMap`, and one act answers them
all: the font is written anew. Which site states the loss, and where does the act stand among a site's
steps?

## The ways

- **At `fonts/font-programs-embedded`.** The loss taken there would act at rows whose own site says
  `stop`, which ADR 9869 forbids.
- **At each of the forty rows.** One decision forty times, and a row left out by an oversight refuses a
  document the others would convert.
- **In the profile's head**, chosen, as `recovered-structure` is: `[profile] program-redrawn`, with
  `"discard"` or `"append-statement"`. The condition is the document's and not a row's.

## Decision

1. The key authorises the redrawing for the document. **A row whose site says `stop` in its own words
   keeps its refusal**: the redrawing is not made for it.
2. **The order is rewrite, redrawing, picture.** What loses nothing or only a reading comes first, as
   every site already has it. The redrawing keeps the page's text, so it comes before the picture,
   which keeps only its marks, wherever the picture stands in the site's list. ADR 9870's order of a
   site's own steps is unchanged.
3. A page another row keeps as a picture anyway is not redrawn for: its text goes with the picture.
4. A loss of a reading beside the redrawing (ADR 9903) is asked at the rows that failed and at
   `fonts/font-programs-embedded`, the row whose losses those are.
5. A redrawing that was made and left a row unanswered is reported with that row. The document keeps
   the first conversion's answer.
6. A file derived from another, an attachment converted to PDF/A or a tool's output, is converted
   once and not redrawn: 18 conversions for every attachment is a bound nobody set for a document.

## Cost

A site's list does not show the redrawing, so each shipped profile says it at its key and at the rows
that name the picture.

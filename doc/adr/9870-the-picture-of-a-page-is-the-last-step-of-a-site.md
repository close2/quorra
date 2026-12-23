# 9870 — The picture of a page is the last step of a site

Status: accepted, 2026-12-23. Context: the owner's words of 2026-12-22 on the last resort; ADRs 2394, 2516,
3996, 9513, 9869. Code: `config/steps.rs` (`picture:page`), `fenced.rs` (`HELD_BY_A_PAGE`, `held_pages`),
`lib.rs` (`with_the_pictures_last`, `with_the_fewest_pictures`), `report.rs` (`Tried`). Tests: `tests/archive/an_answer_at_its_own_site.rs`,
`tests/archive/content_stream_photographs.rs`, `tests/archive/image_smoothing.rs`, `tests/archive/photographed.rs`, `tests/profiles.rs`.

## The question

A page could be kept as a picture for faults in eighteen rows, and one key at the font row granted it
for all of them. A profile that said `stop` at a transfer function got the picture anyway. And the
picture was taken first: an inline image packed by LZW, which can be packed again losing nothing, cost
its page the text.

## Decision

**`picture:page` is a step of a site's `try` list, the last one, and is taken only for a site that names
it.** A site that says `stop` takes none.

- **Which sites.** Every one whose fault a page's content holds, or an object only that content draws
  with. The picture takes the page's `/Contents`, `/Resources` and `/Group`, so such a fault leaves the
  file. A site whose fault is the document's, the file's, an annotation's or the output intent's refuses
  the step when the configuration is read. The four rows of a forbidden annotation take it, for its marks
  (ADR 9871).
- **When.** The document is decided without pictures first. Only the sites left unanswered that name the
  picture are then given it, and the document is prepared once more. A document no picture is needed
  for pays nothing; one that needs it is prepared twice.
- **And after a file that failed.** A step can answer a row in the decisions and leave it failing in the file
  written. That file is refused, so the picture is tried then too, where the row's site names it.
- **On as few pages as answer.** Rows are given their pictures together, and one may have failed only for
  what stood on another's page: a damaged font on every page, whose new face waited on one page with an
  undefined operator. With two or more pages pictured, each row is decided once more without its own, and stays
  without where every row is still answered on no more pages. Two rows that failed for one font each leave
  the count as it is when the other still asks, so an equal count goes on to the next row, and the result is
  taken if it ends on fewer pages. The row on the most pages is asked first: one whose pages are all among
  another's can go at no change, and the larger could then not. This is an order that does well, not a search
  for the least number. So those pages keep their text. The same is done where the pictures are
  drawn with annotations' marks (ADR 9871); the rows of the marks themselves keep theirs there, and no
  result with more marks unplaced is taken.
- **Only pages a row was found on.** A row given a picture that no page's content holds pictures no page; the
  walk also passes such pages, and they keep their text.
- **Marks blended in four components** are pictured beside a `/DefaultCMYK` this conversion supplies, not for
  a row that failed. Another row's picture on another page changes nothing about them, so their pages are
  pictured with it.
- **What the report says.** `tried` lists each step that was tried before the one that answered, or
  before the refusal, with why it did not do.
- **At levels U and A** the step is passed over: a picture holds no text, and those levels ask for it.
- **Never where a fault would stay.** If an annotation, or a page not pictured, draws with the same
  object, the picture is not taken and the refusal says so.

`at-least-a-scan` names it at every such site. `state-every-loss` names it at the eighteen it reached
before. `as-shown` names it at the four rows of ADR 9871 alone, because a page kept as a picture loses the
text its window offered.

ADR 9513 left open why no picture reached a CMap built on another. The row reports the CMap stream, and
the walk that looks for its page did not follow a font's `/Encoding`. It does now, and
`state-every-loss` names the picture there.

## What it costs

Counted in instructions, one conversion to PDF/A-2b. A clean file of 2000 pages costs the same with
`at-least-a-scan` and with `as-shown`, 1.678 G each: nothing is looked for. The same file with one
undefined operator on one page costs 2.199 G, and 500 pages cost 0.643 G against 0.492 G clean, so finding
the page and deciding again adds about a third at either length. The walk stops at 4194304 names of objects and
65536 objects under annotations; at most 32 pages are pictured; and each further decision adds a row to
those pictured or tries to take one away, of which there are fewer than fifty.

## What else could have been done

**Order the picture by what each document would lose.** Two outcomes of one document would have to be
compared, and the author of a profile could not say which comes first. A list says it.

## Left

The whole document as pictures. The grammar reserves no word for it and refuses `picture:document`
as unknown until it is built.

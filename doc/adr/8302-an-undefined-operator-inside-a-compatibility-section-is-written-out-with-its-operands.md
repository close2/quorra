# 8302 — An undefined operator inside a compatibility section is written out with its operands

Session 3012. Status: **accepted, built**. Amends ADR 0816's fence for one half of
`graphics/only-operators-the-base-standard-defines` (`doc/todo/72` section 2, item 2). Context: ADRs
0816, 2638, 3558, 3698. Clauses: ISO 32000-2 §7.8.2 and Table 33; ISO 19005-2 section 6.2.2; ISO
19005-4 section 6.2.2.

## The question

Both parts of ISO 19005 forbid the operator outright: "Content streams shall not contain any
operators not defined in ISO 32000-1 even if such operators are bracketed by the BX/EX
compatibility operators" (part 4: "in ISO 32000-2:—"). Meeting the row means taking the operator out
of the producer's content stream, which ADR 0816's fence stops unless an argument shows no mark
moves. ADR 3698 made that argument for an undefined operator with no operand before it; one with
operands stayed fenced.

## The argument

§7.8.2 says of the section `BX` and `EX` bracket:

> They bracket a compatibility section, a portion of a content stream within which unrecognised
> operators shall be ignored without error.

and Table 33's `BX`: "Unrecognised operators (along with their operands) shall be ignored without
error until the balancing EX operator is encountered". So the standard itself states what every
conforming reader draws: the page without the operator and without its operands. Taking both out
changes nothing such a reader draws, and invents no mark — the fence's own test. This reader does
the same (`pdf_model::content::run` clears the operands and logs nothing inside a section).

Outside a section §7.8.2 states an error instead, and what a page then draws is each reader's
tolerance; that half stays fenced by name, refused with the row's sentence, and only ADR 3698's
case (no operand, so the clearing clears nothing) is written there.

## What is built

`as_drawn`'s walk counts the `BX` sections open in a content stream and carries the count through
a page's `/Contents` array; a form starts at none, so the walk never counts a section the reader
does not. Inside one, an operator no table defines is written, with its operands, as one white-space
character, under the loss `content-as-drawn` and the proof by drawing both files (ADR 3558). The
loss is honest rather than nominal: §7.8.2 says the mechanism "enables a PDF processor to use
operators defined in later versions of PDF", so what is gone is the meaning a later edition might
give the operator. It is left, and the page keeps its answer, where an operand began in an earlier
stream, where an operand holds a write of its own, inside an array or dictionary, or in a file one
of whose streams did not decode (ADR 3698's reason).

## Measured

The converter census (`archive_corpus`'s `the_shipped_profiles_list_what_real_producers_files_refuse_on`
over pdf.js and `doc/corpora`, and `the_shipped_profiles_list_every_refusal_by_site_and_reason` over
the veraPDF corpus), before and after: see the record, `doc/history/3012-*`.

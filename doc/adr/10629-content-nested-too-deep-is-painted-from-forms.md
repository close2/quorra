# 10629 — Content nested too deep is painted from forms

Status: accepted. Session 3417. Finding 3239-M10. Clauses: ISO 19005-2 section 6.1.13; ISO 32000-2 §8.4.2, §8.10.1. The picture of ADR 3996
comes after what is here.

## Context

PDF/A-2 admits `q` and `Q` nested 28 deep in one content stream. A generator that wraps each group in a `q` passes that easily.

| mitigation | what is lost |
|---|---|
| the part past the bound painted from a form XObject | nothing: §8.10.1 has `Do` save the graphics state, paint the stream and restore it, which is what `q … Q` does |
| `q` and `Q` removed where nothing between them changes the state | nothing, but few files are only that |
| the page as a picture | the page's content |
| stop | the archive |

## Decision

The first. Each `q … Q` past the bound becomes `/XXDeepN Do`. The form has the resources of the stream it came from, an identity matrix and a box
wider than any page, so it clips nothing; one that nests too deep itself is treated the same way. Every profile has it, `refuse-any-loss` too,
because nothing is lost. It is done first, in memory, and the document is judged again. The history says how many forms were made.

A part that does not stand by itself is left: one that ends a marked sequence or a text object it did not begin, or one that holds content the
structure tree names by `/MCID`, which §14.7.5.2 looks for in the page. There the picture of the page answers where a profile takes one.

## Not chosen

*Removing pairs that change nothing.* It would answer fewer files with a second reading of what each operator changes.

*Carrying `/MCID` content into a form with `/Stm`.* It can be done and is a rewrite of the structure tree; no more than the refusal is claimed here.

Tests: `values_past_a_bound::what_nests_too_deep_is_painted_from_forms_and_draws_the_same`,
`a_deep_part_that_ends_a_marked_sequence_is_left_to_the_picture`; `archive_chains`.

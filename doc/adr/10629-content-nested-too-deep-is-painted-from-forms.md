# 10629 — Content nested too deep is painted from forms

Status: accepted. Session 3417. Finding 3239-M10. Clauses: ISO 19005-2 section 6.1.13; ISO 32000-2 §8.4.2, §8.7.2, §8.7.3.1, §8.10.1. The picture of ADR 3996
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

The first. Each `q … Q` past the bound becomes `/XXDeepN Do`. The form's box is wider than any page, so it clips nothing; one that nests too deep
itself is treated the same way. Every profile has it, `refuse-any-loss` too, because nothing is lost. It is done first, in memory, and the
document is judged again. The history says how many forms were made.

A pattern takes two things from the stream it is selected in, and the form is another stream than the page.

- *Its place.* §8.7.2 maps a pattern to "the form's default user space". So the form states the inverse of every `cm` in force around it for its
  `/Matrix`, and its content begins with the `cm` the inverse took away: the pattern lies where it lay.
- *Its beginning.* §8.7.3.1 begins a tiling's cell in the state at the beginning of the parent stream. Where the page set something before the
  part, the part names a copy of the pattern whose cell sets it back.

A page whose content stands in several streams reads them as one (§7.8.2), so they are joined into one and the forms are taken out of that. The
forms of one resource dictionary share one, an object of its own: a form costs its own content and not a copy of what the page names.

These parts are left, and the refusal names them: one that begins or ends a marked sequence or a text object of the part around it; one that holds
content the structure tree names by `/MCID`, which §14.7.5.2 looks for in the page; one of a form that states no resources of its own; one with a
pattern that cannot begin as it did (a soft mask, a blend mode, an alpha or a transfer function set before it, or a rendering intent before a
shading); and what is past 4096 forms or 256 MB of content in one file, which are this program's bounds. There the picture of the page answers
where a profile takes one.

## Not chosen

*Removing pairs that change nothing.* It would answer fewer files with a second reading of what each operator changes.

*Carrying `/MCID` content into a form with `/Stm`.* It can be done and is a rewrite of the structure tree; no more than the refusal is claimed here.

Tests: `values_past_a_bound::what_nests_too_deep_is_painted_from_forms_and_draws_the_same`,
`a_deep_part_that_ends_a_marked_sequence_is_left_to_the_picture`,
`a_pattern_in_a_deep_part_is_placed_and_begun_as_the_page_has_it`, `a_deep_part_whose_pattern_cannot_begin_as_it_did_is_left`,
`a_page_in_several_streams_is_brought_within_the_bound`, `many_deep_parts_do_not_repeat_what_the_page_names`; `archive_chains`.

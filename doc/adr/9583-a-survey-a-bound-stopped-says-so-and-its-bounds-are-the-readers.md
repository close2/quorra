# 9583 — A survey one of its bounds stopped says so, and its bounds are past what a file needs

Status: accepted. Session 3182. Review 3171 findings G01 and T08. Clauses: ISO 19005-2 and ISO 19005-4 section
6.2.2. Builds on ADR 4397 and `doc/questions/A1746`.

## Context

The content survey stopped at 20 million tokens, 4 096 nested streams a document, eight levels of nesting and
nine smaller bounds, and said none of it: the rows over the unread part reported *met*. ADR 4397 gives every cut
of a reader's bound one reading, "not fully read", and the survey recorded no cut. A form nine deep painting
DeviceRGB passed, though `pdf_model`'s interpreter draws sixty-four deep.

## Decision

1. **Each bound of the survey is a `bound_classes!` entry** (`archive/survey-*`, `repairs.rs`) and reaching one is
   recorded on the document with where it was reached, once a bound. The report prints them under ADR 4397's
   sentence. The verdict line is unchanged, as A1746 answered for every cut.
2. **The depth is the interpreter's**, 64, so no stream the reader paints is one the survey passes over.
3. **131 072 walks of nested streams**, where 4 096 was one Type 3 font of sixty glyphs on seventy pages.
4. **A nested walk is charged for its length**: a token per 32 bytes beside its tokens. ADR 9584 walks a stream
   once a starting state, and a megabyte of spaces under 20 000 identifiers cost 181 thousand million
   instructions; charged, it costs 5.9 thousand million and is a cut.
5. **A string past the 4 MiB of shown strings is a cut, and the strings kept are judged**: the glyph rows used to
   skip the font whole.

Measured over the 4 385 files of `veraPDF-corpus`, `doc/corpora` and pdf.js's tests, and over `doc/specs`: no
file reaches a bound. The dearest hostile file tried, 130 000 forms under sixty open identifiers, takes 28
thousand million instructions and 297 MB.

Tests: `pdf-archive`'s `survey_starts_and_bounds`: `a_form_nine_deep_is_judged`,
`a_form_past_the_depth_bound_is_a_cut`, `the_last_of_many_sibling_forms_is_judged`,
`a_font_showing_more_than_the_budget_is_judged_on_what_was_kept`,
`a_long_stream_of_few_tokens_is_charged_for_its_length`.

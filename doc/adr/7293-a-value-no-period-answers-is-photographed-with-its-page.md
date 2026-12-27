# 7293 — A value no period answers is photographed with its page

> **Amended by ADR 10628**: the picture is the last step: a name, a string and a number are written within their bounds first.

Session 2886. Status: **accepted**, built in `crates/pdf-archive-convert/src/fenced.rs` (`VALUES`, `value_pages`),
`integer_reals.rs` (`Walked::unanswered`) and `decision.rs`. Answers review 2320's L03 under the owner's
`doc/questions/A1176` (Option 1). Context: ADRs 2516, 3533, 3535, 3996. Tests: `pdf-archive-convert`
`archive::content_stream_photographs::a_real_past_its_bound_in_a_content_stream_is_photographed_at_2b_and_refused_at_2u_and_2a`,
`archive::integer_reals::a_page_holding_only_integers_a_period_answers_is_not_photographed_where_the_profile_may`.

## The question

A1176 widens `as-if-printed`'s photograph at PDF/A-2b and PDF/A-4, and keeps the refusal at 2u and 2a, to every
content-stream fault of ISO 19005-2 section 6.1.13. ADR 3996 built the `q` nesting and left the values written inside a
content stream out, because `integer_reals` answers their integers losing nothing and was prepared after the photographed
pages were chosen: a photograph chosen from the row's report would take pages the lossless rewrite keeps. The review
found the remaining half still refused at 2b under `as-if-printed`, by a sentence saying no conforming file can be made.

## The decision

The row's pages are chosen from `integer_reals`' own walk, not from the report (which keeps one place per kind, at the
extreme). The walk is a function of the document and the survey alone, so it runs before the photographs are chosen; its
`unanswered` streams — a real, string or name past its bound, or an integer where §7.3.3 forbids a real or that is past
the real bound too — are the ones only a photograph takes out. Every page drawing such a stream is photographed; a stream
an annotation's appearance reaches, or that no page draws, keeps the row's refusal, as the other fenced rows do (ADR
2803). The rewrite then settles with those photographs known and writes the integers it answers in every stream left on
its page. A page holding only such integers is never photographed and keeps its text.

The row is not added to `fenced::ROWS`, whose membership gates other preparations (interpolation, the blended pages, the
font statement page) on any failure of the row, which would move a document whose integers alone failed it. Where the
rewrite could not settle, the photographed row is refused by the rewrite's sentence rather than answered. The refusal
sentence of the content-stream half is now `LIMITS_IN_A_CONTENT_STREAM`, which names the photograph; the six rows that
bound the file's objects keep `IMPLEMENTATION_LIMITS`, since a photograph does not take an object out.

## Cost

One more walk of the content streams where the row failed and `page-as-image` is granted. A document failing this row
with only integers and also blended `DeviceCMYK` pages may now have both kinds of photograph; the output is held to the
target afterwards, so such a file is refused rather than wrong.

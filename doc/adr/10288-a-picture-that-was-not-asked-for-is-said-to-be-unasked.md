# 10288 — A picture that was not asked for is said to be unasked

Status: accepted, 2026-12-26. Context: ADRs 9870, 9983, 10062; finding 3290-C10. Amends ADR 9983. Code: `crates/pdf-archive-convert/src/lib.rs`
(`why_no_picture`, `blended_and_unasked`). Test: `fonts/photographed/kept_tests.rs`.

One conversion decides a document a bounded number of times. The rows one page's picture leaves unanswered are given theirs in a further decision, and
where the count ended first the row was refused with "no page takes it", which is what is said of a picture that was tried. A person then looked for a
fault in the page.

The `DeviceCMYK` row blended in four components is asked for beside the other rows' pictures. Where the count ended before that, its refusal named no
picture at all, though its own site asks for one. It is told in the same words.

The refusal and the report now say that the pages were not asked for as pictures, and that the count was the reason. The two are told apart by what the
decision was given: a row that is not among the rows pictured was never asked. The bounds do not move.

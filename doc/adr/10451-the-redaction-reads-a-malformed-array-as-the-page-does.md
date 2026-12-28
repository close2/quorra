# 10451 — The redaction reads a malformed array as the page does

Status: accepted. Session 3380. Review 3231's S01, the half that ADR 9988 left. Clauses: ISO 32000-2 §8.4.3.6, §8.7.3.1, §8.7.4.3, §8.9.5.2,
§8.10.2, §7.9.5. Code: `pdf-transform` (`redact/stated.rs`), `pdf-model` (`view/script_annotations.rs`, `pdfua.rs`).

## Context

ADR 9988 has the page read an array of numbers no further than an element that is none. The redaction still closed the gap in a `/Decode`,
a tiling pattern's `/BBox` and a dash. It also took a form's `/Matrix` of seven elements for none, where the page reads the first six
(ADR 9883). So it cut at places where the page shows something else: a form moved by such a matrix kept what was marked.

## Decision

**One module, `stated`, holds the readers, and each gives the page's answer for the same entry**: nothing past the gap for a `/Decode` and
a `/BBox`; the first four or six elements, each in its place, for a form; no pattern at all for a dash, where the one in force stays
(ADR 3335). The `d` operator takes the array and the phase that stand nearest to it, as the page does (ADR 3354).

An annotation's `/Rect` is four numbers or none (ADR 3416), for a script and for the PDF/UA check too. The second read an element written
as a reference as no number, and now resolves it.

The converter's `has_area` in `sites.rs` already asks for four elements, all numbers. Nothing changes there.

## What shows it

`an_array_that_is_not_all_numbers_is_read_as_the_page_reads_it` compares the written page with the source outside the region. It fails with
each of the three old readings put back.

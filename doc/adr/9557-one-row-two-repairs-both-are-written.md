# 9557 — One row, two repairs: both are written

Status: accepted. Session 3178. Left by record 3164. Clauses: ISO 32000-2 §8.4.2, §9.8.1 (Table 120);
ISO 19005-2 and ISO 19005-4 section 5.1. Builds on ADRs 3558, 3733, 6494, 9511.

## Context

`PDFBOX-5350-…-p1-reduced.pdf` became an output that still failed section 5.1. The `Q` of ADR 9511 *was*
written. What failed was the other repair of the page: its descriptor's `/Descent` is above zero. ADR 6494
writes that depth as part of the whole-file rewrite, and the write asked whether the row's decision was
`WholeFileRewritten`. Once an operator is written out the one decision is `RunWrittenAsDrawn`, so the descriptor
was passed over.

`issue6413.pdf` was refused although its `Q` could be written: its page has two content streams, and an answer
was counted only where *every* stream of the page had been rewritten.

## Decision

**A descriptor's extent is written whenever the row was answered**, whichever loss its decision names. The
section's other whole-file repairs need no decision of their own.

**A class is answered where one of the holder's streams was written and the proof no longer reads the class
there** (ADR 3733). The proof reads a page's streams together, so a stream with nothing to change proves nothing
against it. The three neighbouring answers (runs, exponents, integers as reals) asked the same of every stream
and now ask it of one; the output's own check holds each of them to having missed none.

**The report counts what was written**: added text objects, `EMC`s, `Q`s and cut image data beside the runs. A
page given only a `Q` was reported as "0 done".

Tests: `descriptor_extent::a_descent_above_zero_is_written_beside_an_operator_written_as_drawn`,
`repaired_operators::a_save_left_open_in_one_of_several_streams_is_balanced_at_the_end_of_the_last`.

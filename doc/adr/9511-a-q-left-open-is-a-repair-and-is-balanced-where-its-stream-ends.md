# 9511 — A `q` left open is a repair, said by both readers and balanced where its stream ends

Status: accepted. Session 3164. Review 2384 finding C04. Clauses: ISO 32000-2 §8.4.2, §8.10.1; ISO 19005-2 and
ISO 19005-4 section 5.1. Builds on ADRs 3541, 3558, 3614, 3733, 3734.

## Context

§8.4.2: "Occurrences of the q and Q operators shall be balanced within a given content stream (or within the
sequence of streams specified in a page dictionary's Contents array)." The interpreter logged one half, a `Q`
with nothing saved (`model/restore-with-nothing-saved`), and said nothing of the other: a stream ending with a
`q` still open. The stack was carried to the stream's end and dropped there, and the grammar a validator walks
(`content::grammar`) answered only marked-content and compatibility sections at its end. No pixel moves — a
form's caller restores its own state at the `Do` (§8.10.1), and a page's state ends with the page — so the
departure was invisible to the reader and to the validator alike.

## Decision

**A new class, `model/save-left-open` (§8.4.2), logged by both readers at the stream's end.** The interpreter's
`report_leftover` says it where the run ends with a state saved, which in a divided read is the last piece's
stack, holding the spine's saves of the same stream. `Grammar::end` reads it off the tokens where any `q` is
unbalanced; `COVERAGE` lists it as the grammar's. A page's `/Contents` array is one stream for both readers, so
a `q` in one of its streams balanced in the next is no repair.

**The archive conversion balances it where the profile grants `content-as-drawn`.** The class breaches section
5.1 through the base standard (`pdf-archive`'s `repairs.rs`). `as_drawn` writes a `Q` for each open `q` at the end
of a form's stream or of the last stream of a page's `/Contents`, after any `EMC` ADR 3734 writes there, with an
end-of-line marker first; it adds none inside a text object the producer left open (Figure 9 admits no `Q`
there), after operands no operator took, or past the saves the grammar follows (`Grammar::saves_open`, 1024).
The page is drawn twice and the write stands only where it draws the same (ADR 3558) and the proof's file needs
no repair of the class (ADR 3733). The loss is `content-as-drawn`; the report counts the `Q`s. Elsewhere the
class refuses by name, and a profile granting `page-as-image` photographs the page.

**Cost.** A source with a `q` left open now fails section 5.1 at the validator, which it always did by the
clause and did not by this tree's report; under a profile that grants neither loss it is refused where it was
converted before. That is the correction, not a regression.

Tests: `content::grammar`'s `a_save_left_open_is_the_class_at_the_streams_end`; `pdf-model`'s
`repair_classes::a_save_left_open_is_logged_at_the_content`; `pdf-archive-convert`'s
`repaired_operators::a_save_left_open_is_balanced_where_its_stream_ends`.

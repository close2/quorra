# 6893 — A structure destination beside the same page destination taken off

Superseded in part by ADR 11583 (a structure destination with none beside it).
Session 2836. Status: **accepted**. Context: ADRs 4718, 6853, 6870. Clauses: ISO 32000-2
§12.3.2.3, Table 202's `/SD` "(PDF 2.0)"; ISO 32000-1 section 12.3.2.2 and Table 199; ISO 19005-2 sections
5.1 and 6.1.2 (paraphrased, ADR 0187). Code: `crates/pdf-archive-convert/src/lowering.rs`
(`Removed::StructureDestination`, `same_place`), `Rewrite::StructureDestinationRemoved`. Tests: two
in `crates/pdf-archive-convert/tests/archive.rs`.

## Context

Four sources stop on `file-structure/file-header` at part 2 for a structure destination: two
state `/SD` in a go-to action beside a `/D`, two state a link's `/Dest` whose first element is a
structure element. ISO 32000-1 has no structure destination. §12.3.2.3 defines what one does:

> The structure element shall be used to identify the page to which the content belongs and,
> using that page, the structure destination shall behave identically to a destination.

Table 202 says a structure destination "should take precedence over destination in the D entry".

## Decision

1. **`/SD` beside a `/D` naming the same page and the same view is taken off: nothing is lost.**
   The clause gives a structure destination no behaviour but its page, found by the clause's own
   algorithm, and Table 149's view of it. Where `/D` is that page and that view, a PDF 2.0 reader,
   which prefers `/SD`, and a PDF 1.7 reader, which reads only `/D`, go to the same place. The
   element itself is not a place the clause sends a reader to, so no loss is stated.
2. **`/SD` beside a `/D` naming another page or view stays refused**, named: the two readers would
   go to different places, and choosing which the producer meant is not a restatement.
3. **A destination whose own first element is a structure element stays refused**, named: no `/D`
   stands beside it, and a PDF 1.7 reader reads that element as a page object. §12.3.2.3's
   algorithm would find a page to write in its place, a destination the producer did not write.
4. **Only actions the cross-reference table lists, and only as many as the survey read.**
   Otherwise one written inside another object would keep the key, as ADR 6870 has it.

## Consequences

`8.2.5.20-t02-pass-a` and `-fail-a` (PDF/UA-2) leave this row: each `/SD` names a `/Span` whose
`/Pg` is the page `/D` names, with `/Fit` on both. `-pass-b` and `-fail-b` keep the refusal of
decision 3.

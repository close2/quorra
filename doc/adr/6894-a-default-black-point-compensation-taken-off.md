# 6894 — A default black point compensation taken off

Superseded in part by ADR 11581 (what is not restated is kept at a loss).
Session 2836. Status: **accepted**. Context: ADRs 4718, 6853, 6870. Clauses: ISO 32000-2 Table 57's
`/UseBlackPtComp` "(PDF 2.0)", Table 51 and §8.6.5.9; ISO 19005-2 sections 5.1 and 6.1.2
(paraphrased, ADR 0187). Code: `crates/pdf-archive-convert/src/lowering.rs`
(`Removed::DefaultCompensation`), `Rewrite::DefaultCompensationRemoved`. Test: one in
`crates/pdf-archive-convert/tests/archive.rs`.

## Context

Table 51 gives the graphics state a black point compensation parameter whose initial value is
`Default`, and §8.6.5.9 says:

> If the value is not given or set to Default , then the behaviour is left to the PDF processor to
> determine.

A PDF 1.7 reader has no such parameter and decides for itself, which is `Default`'s meaning.

## Decision

1. **`/UseBlackPtComp /Default` is taken off where every graphics state stating the key states
   `Default`.** The parameter is then `Default` throughout every page either way.
2. **`ON` or `OFF` stays refused**, named: each decides a conversion a PDF 1.7 reader leaves to
   itself, and whether a page holds a CIE-based conversion it would change is not read here.
3. Only objects the cross-reference table lists, as many as the survey read (ADR 6870).

## Consequences

`PDF 2.0 image with BPC` (`pdf20examples`) states `/ON` and keeps its refusal, now with its reason.

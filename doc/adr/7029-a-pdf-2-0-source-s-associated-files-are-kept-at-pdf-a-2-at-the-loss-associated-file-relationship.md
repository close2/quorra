# 7029 — A PDF 2.0 source's associated files are kept at PDF/A-2, at the loss `associated-file-relationship`

Session 2853. Status: **accepted**. Context: `doc/questions/Q2332` item 1 and the owner's answer
`A2332` (option b); ADRs 4718, 4775, 4815, 6853, 6917. Clauses: ISO 19005-2 sections 5.1 and 6.1.2
(paraphrased, ADR 0187); ISO 32000-2 §14.13, Table 29's and Table 355's `/AF`, Table 43's
`/AFRelationship` and `/Thumb`, each marked "(PDF 2.0)". Code: `crates/pdf-archive-convert/src/lowering.rs`
(`is_associated_file_key`, `Lowering::losses`), `header.rs` (the history), `config.rs`
(`[profile] associated-file-relationship`), `decision.rs` (`Loss::AssociatedFileRelationship`).
Tests: `tests/archive/associated_files.rs`.

## Context

ADR 6853 found 22 census sources at 2b, all veraPDF fixtures, refused on the file header for these
keys alone. ISO 32000-1 does not forbid a key it does not define, so a file that keeps them still
meets it (section 5.1), and a PDF 1.7 reader draws every page the same. What it does not read is the
relationship (`Source`, `Data`, …) and the attachment's thumbnail. The attached file stays where the
document files it.

## Decision

The owner chose (b): **keep the bytes, at a stated loss.** The lowering of a PDF 2.0 source at part 2
keeps `/AF` in the catalog or a structure element, and `/AFRelationship` and `/Thumb` in a file
specification, and asks the loss `associated-file-relationship` of the operator's authorisations, as
it asks `unmapped-structure-type` (ADR 4815, ADR 6917). The report names each key and its count; the
header's `xmpMM:History` entry says the keys are kept and what a PDF 1.7 reader does not read. The
same keys in any other object are not among the answer and stay refused.

`[profile] associated-file-relationship = "discard"` takes the loss. `append-statement` is refused
as a configuration error, since no appended page states an associated file yet; taking a loss a
profile asked to see stated, silently, would be the worse half. `as-shown` and `as-if-printed`, the
two profiles that already take `unmapped-structure-type`, take it.

## Consequences

Under `as-shown` the 22 sources are written; veraPDF 1.30.3 passes 11 at 2b. The other 11 fail
ISO 19005-2 section 6.8 alone: each embeds a PDF/A-4 file, which `pdf-archive`'s
`embedded_file_is_itself_pdfa` admits deliberately (its comment names the rule as left
unimplemented). That row is the next thing these files need, not this one. Without a profile, all 22
stop on the header as `unauthorised`, naming the loss.

# 7229 — A permanent identifier is kept only where it is one

Session 2878. Status: **accepted** and built. Narrows ADR 3971 (a rewrite keeps the source's
permanent identifier) for the archival conversion. Clauses: ISO 19005-2 section 6.1.3, ISO 19005-4
section 5.1 (paraphrased, ADR 0187); ISO 32000-2 §14.4 and Table 15. Code:
`crates/pdf-archive-convert/src/rewrite.rs` (`kept_permanent_identifier`), its one other caller
`src/recovered.rs`. Test: `tests/archive.rs`'s
`a_permanent_identifier_shorter_than_table_15_allows_is_not_carried_into_the_output`.

## Context

The veraPDF suite's `6-1-3-t01-fail-b` states `/ID [<><>]`. The validator fails it (each half is
empty), the conversion answers the row with the whole-file rewrite, and the rewrite — following ADR
3971, because a conversion updates a document rather than making another — handed
`pdf_syntax::serialize::permanent_identifier`'s answer to the assembly. That answer is the source's
first element whatever it holds, so the empty string went back into the output's trailer, and the
second verdict refused the file under both profiles and both parts.

ISO 32000-2 Table 15 says what the element must be to be an identifier at all: "Each PDF file
identifier byte-string shall have a minimum length of 16 bytes." `pdf_syntax::write`'s fresh copy
already holds a source's identifier to that floor before keeping it.

## Decision

1. **A source's first element is kept only where it is at least sixteen bytes.** Below that the
   source states no permanent identifier, and §14.4's other case governs: the file is written as
   first written, both halves the digest of the bytes written.
2. **The floor is held in the converter, not in `pdf-syntax`.** `permanent_identifier` is a reader
   of what a trailer states and has other callers (`optimize`, `redact`, `merge`) whose outputs
   claim no part of ISO 19005; moving the floor there is a separate argument for those verbs.
3. **Nothing is recorded in `xmpMM:History`.** The identifier is not content and no clause is read
   through a silence: Table 15 states the length outright.

## Consequences

`6-1-3-t01-fail-b` converts at 2b and 4 under `as-shown` and `as-if-printed`, and veraPDF passes
each output. A source whose permanent identifier is eight bytes, which this crate's validator does
not fail (it asks only for a non-empty string), now has it replaced rather than carried — the
output is the stricter one, and the validator's own floor is a question for its row's owner.

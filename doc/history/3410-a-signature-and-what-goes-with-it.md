# 3410 — Four honest signatures are permitted again, and a fifth is refused with its reason

2026-12-27. ADRs 10594 to 10597. No question for the owner (Q2905 not used).

Since round 3363 a certified document signed by one more person was told as broken in five held signatures. Four of them are permitted
again at the levels that permit signing: a field may name its new signature as its default value too, and may state an entry of nobody's
that holds nothing. The same holds for a field that was waiting for its signature, which may gain a `/DR` for its seal as well.

Closed on the way: a signed field could name any default value at all, so that resetting the form put a signature there that nobody had
signed by.

The fifth, one signature in two fields with a seal each, stays refused by §12.7.5.5, and the report now says so.

Review 3411 read this and found five faults, all of them real, and they are mended. A field that waited for its signature could gain
an empty name, lock or language as if no table knew the entry. A default value went with a `/V` that was no signature. A field under a
signed one took its signature for a value, which was so before this round. The report called one signature shown once "at two
places", and called the same signature applied as well. And some tests passed without what they were for.

A sixth was found by comparing all 1345 held files that have a signature, where 53 had been compared: `GHOSTSCRIPT-702394-1.pdf`,
refused since round 3378. An update after its signature writes the form's signature flags and nothing else. Table 257 closes its list
at "signing", and nobody signed, so the refusal stands; the report now says that the flags changed (ADR 10597).

Files: `crates/pdf-signature/src/revision.rs`, `revision/claim.rs`, `revision/signing.rs`, `revision/tests/what_a_signature_brings.rs` (new),
`crates/viewer-core/src/notes.rs`.

**Gates.** No gate ran (0 of 0): the build round runs them. Run here: every test of `pdf-signature`, clippy over its tests, and the
comparison of 53 held files before and after; for the sixth, of the 1345.

# 8629 — A delta CRL set aside is said as a delta, beside the answer and in its place

Session 3053. Status: **accepted**. Finding 2468-S07. Context: RFC 5280 sections 5.2.4, 5.2.5, 6.3.1 (b); ADR 4249; `crates/pdf-signature/src/revocation.rs`, `verdict/applicability.rs`; `crates/viewer-core/src/notes.rs`.

## What was wrong

ADR 4249 sets `use-deltas` false, so a delta CRL's critical `deltaCRLIndicator` is an unrecognised critical extension. That decision stands. But the decline was said only where nothing else answered, and then as the bare identifier ("the critical extension 2.5.29.27"); where the complete list answered Good, the delta's note was dropped and the report listed the delta as one more "revocation list about the signer's certificate". A reader whose document holds a newer delta than the list that answered was never told it was not applied, which is the evidence ADR 4249's first reopening trigger needs.

## Decision

- `CertificateList::is_delta` names the case: the critical extension the reader stopped at is 2.5.29.27.
- Where a delta is the list that would answer, `Undetermined::DeltaNotApplied` (new variant on a `non_exhaustive` enum) says so in words.
- REQ-4.5-01 d) ii)'s times about the signer's certificate report a delta as `TimeKind::DeltaListSetAside` (new variant) with its own `thisUpdate`, not as `ListIssued`; viewer-core's sentence says it was set aside and why.

The verdict does not change: the delta's entries still revoke, and a Good from the complete list is still Good. Only what is said changes. The note covers the signer's certificate, the one REQ-4.5-01 d) reports times for; a delta about an authority higher on the path is still said only where it is what would have answered.

## Tests

`revocation/delta_tests.rs` over `tests/fixtures/delta_revocation/` (a CA's complete list and a newer delta, neither naming the leaf): a delta alone answers `DeltaNotApplied` (before: `UnrecognisedCriticalExtension("2.5.29.27")`); both, in either order, answer Good. `applicability/tests.rs` `a_delta_list_is_reported_as_set_aside` (before: two `ListIssued`). viewer-core `a_delta_list_set_aside_is_said_as_not_applied`.

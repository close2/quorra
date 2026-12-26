# 10359 — A statement whose signature was not checked is reported as that

Status: accepted. Session 3357. Finding 3356-C05. Standards: RFC 5280 section 6.3.3, RFC 6960; ETSI TS 119 102-2.
Amends ADRs 9706 and 10345.

## Context

ADR 10345 leaves a revocation list out of the report where the issuer's key did not sign it. It also left out a list whose
signature this program does not compute, an algorithm it has no arithmetic for or work it stopped before the end. Such a list
may be genuine and may say that the certificate was revoked. The person read nothing about it. An OCSP response went the same
way.

## Decision

`Assurance::StatedUnchecked` is a third standing beside what was proved and what a list its issuer signed states. The time is
reported with the words that the signature could not be checked, and that whether the issuer made it is not known. A list or
response whose signature was computed and is not the issuer's still states nothing.

## Consequences

No verdict moves: the validation path takes no answer from an unchecked statement. A host that matches on `Assurance` has one
more case.

Tests: `verdict::applicability::tests::a_statement_whose_signature_is_not_computed_is_reported_as_that`; `viewer-core`'s
`notes`, `a_list_whose_signature_was_not_checked_is_said_as_that`.

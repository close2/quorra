# 9283 — A level says which of REQ-4.2-03's constraints the validation missed

Status: accepted. Session 3135. Answers review 2388's Y12. Amends ADR 4004. Specification:
ETSI TS 119 172-4 REQ-4.2-03 c) and h), REQ-4.4.2-06.

## Context

`level::determine` folded REQ-4.2-03 h) (a signed reference to the signing certificate) and the
run under c) (revocation status checked, from information fresh at the best signature time) into
one `total_passed: bool`, and the report then listed every constraint and said only that the
validation "did not pass". A signature lacking the signed reference was said in the words of a
stale CRL.

## Decision

`Level::validation` is a `Validation` holding the two answers, `references_its_certificate` and
`status_checked_and_fresh`; `Validation::total_passed` is both. `join` and Annex A's type read
`total_passed`, as before; the report's not-qualified sentence names the constraint, or the two,
that were not met.

## Consequences

`Level` is a public type of `pdf-signature`, and its one field changed shape; its readers in this
tree are the report and the tests.

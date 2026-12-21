# 9335 — A document signer's keyUsage is asked

Status: accepted. Session 3142. Answers review 2319's G10. Clauses: ISO 32000-2 §12.8.1; RFC 5280
sections 4.2.1.3 and 6.1.3.

## Context

`Signature::trust` validated the signer's path with `Purpose::Unstated`, and the path walk asked
`keyUsage` only as `keyCertSign` of a certificate that signs another. A signer certificate whose
`keyUsage` asserts `keyEncipherment` alone therefore anchored a document signature.

## Decision

`trust::Purpose::DocumentSigning` is the purpose `Signature::trust` states, and the one the report's own path
(`viewer_core::notes::trust_as_of`) passes. It names no
`KeyPurposeId` (§12.8 names none) and asks, of the target certificate alone and only where it states
a `keyUsage`, that `digitalSignature` or `nonRepudiation` be asserted: section 4.2.1.3 gives those
two bits to a key that verifies signatures other than on certificates and CRLs. A target asserting
neither is `PathRefusal::KeyUsageForbidsDocumentSigning`. An absent extension restricts nothing.

## Consequences

`revocation_wanted` and the policy rules' signer search keep `Purpose::Unstated`: the first only
names locations, and the second is ETSI TS 119 172-4's own walk with its own report. The witness is a
two-certificate P-256 hierarchy issued for the test (`trust::tests`); the same path with no purpose
stated is anchored, so the refusal is the purpose's.

# 9705 — A signer's extended key usage is asked for what it excludes

Status: accepted. Session 3210. Review 3201 finding T09. Amends ADR 9335. Clauses: RFC 5280 section 4.2.1.12; RFC 9336
sections 1 and 3. The text of RFC 9336 is not held in this tree; it was read at the RFC Editor's site for this decision.

## Context

ADR 9335 asked a document signer's `keyUsage` and no `KeyPurposeId`, since ISO 32000-2 §12.8 names none. A certificate
that itself names only time stamping was then a document signer's without a word.

## Decision

RFC 5280 section 4.2.1.12: "the certificate MUST only be used for one of the purposes indicated". A signer whose
extension names nothing but TLS server or client authentication, time stamping or OCSP signing is refused as
`PathRefusal::ExtendedKeyUsageForbidsDocumentSigning`, which names the extension.

**Where the line falls is a choice.** RFC 9336 section 1 records that document signers are issued under email protection,
code signing or a vendor's own purpose, there having been none for documents. So one of those, `id-kp-documentSigning`,
`anyExtendedKeyUsage`, or any purpose this program has no name for, admits the certificate: it cannot say that an
unknown purpose is not documents.

## Consequences

An extension that does not decode is not a refusal here. A critical one is still refused as unrecognised.

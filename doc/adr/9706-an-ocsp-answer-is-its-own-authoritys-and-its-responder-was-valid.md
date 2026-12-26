# 9706 — An OCSP answer is its own authority's, and its responder was valid when it answered

> **Amended by ADR 10359**: a response whose signature could not be checked is reported as that.

Status: accepted. Session 3210. Review 3201 findings T13, T14. Clauses: RFC 6960 sections 4.1.1 and 4.2.2.2; RFC 5280
section 6.1.3. The text of RFC 6960 is not held in this tree; it was read at the RFC Editor's site for this decision.

## Decision

1. **The applicability report matches an answer by RFC 6960 section 4.1.1's whole `CertID`**: the issuer's name and key
   hashes beside the serial number. The name is the certificate's own word and is always compared. Where the issuer is an
   anchor or a certificate the signature carries, the answer must also be one the validation path takes: the key's hash,
   and an authorised responder's signature.
2. **A delegated responder's certificate must include the response's `producedAt`**, by RFC 5280 section 6.1.3 (a)(2).
   Section 4.2.2.2 delegates by a certificate and leaves further rejection criteria to the client. The instant is the one
   the delegate signed, since an archived answer outlives its responder. The reason is its own:
   `Undetermined::ResponderNotValidWhenItAnswered`.

## Consequences

Where the issuer's certificate is only in the document security store, the report compares the name and not the key. The
times it takes from revocation lists are still taken without checking the list's signature.

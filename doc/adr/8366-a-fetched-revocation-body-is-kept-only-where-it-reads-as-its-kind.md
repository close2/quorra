# 8366 — A fetched revocation body is kept only where it reads as its kind

Session 3020. Status: **accepted**, built in `crates/viewer-core/src/viewer/navigation.rs` (`revocation_material`) and
`crates/viewer-core/src/notes.rs` (`RevocationKind::reads`). Answers review 2468's S03. Test: `viewer-core`
`fetched_revocation::a_fetched_body_that_does_not_read_as_its_kind_is_not_kept`.

## Context

A host hands every 2xx body it fetched to `Command::RevocationMaterial`, which kept it under the kind its location was
named as (ADR 4201), and `Command::SaveRevocation` wrote what was kept into §12.8.4.3's store (ADR 4215). A page of
HTML, a truncated list or a forged response from a plain-http server was therefore written into the reader's file.
ISO 32000-2 Table 261 says what each array holds: `/CRLs` "each containing a DER-encoded Certificate Revocation List
(CRL)", `/OCSPs` "each containing a DER-encoded Online Certificate Status Protocol (OCSP) response", `/Certs` "each
containing one DER-encoded X.509 certificate".

## Decision

A body is kept only where it reads as its kind, by the readers validation uses: `revocation::certificate_list` (RFC 5280
section 5.1), `revocation::ocsp_response` (RFC 6960 section 4.2.1, a successful status and a basic response) and
`wanted::published_certificates` (section 4.2.2.1, at least one certificate). One that does not is said with the
reader's refusal and dropped; an answer kept earlier from the same location stays. The check is at the hand-in, not at
the save, so what validation reads and what a save writes are one set.

## Consequences

- A CRL whose signature no anchor verifies still reads, is kept and may be written: the store's arrays are "CRLs that
  may be used in the validation", and whether one answers a status is validation's question, as it is for the
  producer's own `/CRLs`. The same holds for a caIssuers certificate that validates under no anchor: Table 261's
  `/Certs` holds certificates that "may be used", and a stored certificate is only ever a path candidate here (ADR
  4247); the finding's second sentence is answered by this reading rather than by a filter.
- A non-successful OCSP status (`tryLater`, say) is not kept, since it states no status that could be used.

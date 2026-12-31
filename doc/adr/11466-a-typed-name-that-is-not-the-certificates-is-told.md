# 11466 — A typed name that is not the certificate's is told

Status: accepted, 2026-12-31. Clauses: ISO 32000-2 Table 255, `/Name`. Code: `crates/viewer-core/src/signed.rs`, `crates/viewer-host/src/signature_strip/card.rs`.

## The question

A signature dictionary may carry a name that whoever signed typed there. The certificate carries one that an issuer wrote. The window shows the certificate's (ADR 11111). Many viewers show the other, and the two may name two
persons.

## Decision

1. **The card says both where they differ**: *The document says: the signer is "…". That name was typed by whoever signed; the certificate has another.* The certificate's name stays at the head of the card and on the plate.
2. **Other spaces and other capitals are no other name.** Everything else is: whether *A. Berg* is *Anna Berg* is for a person to say.
3. **On the card only.** Signing programs put a company, an account or an address there, so a warning beside the page would mostly be a wrong one.
4. **Where no certificate gives a name** there is nothing to compare, and the typed name is told as what it is, as before.

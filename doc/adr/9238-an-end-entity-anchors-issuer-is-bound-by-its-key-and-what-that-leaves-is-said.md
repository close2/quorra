# 9238 — An end-entity anchor's issuer is bound by its key, and what that leaves unvalidated is said

Session 3130. Status: **accepted, built** (`pdf-signature`'s `trust.rs`: `anchor_revocation`'s
comment; `viewer-core`'s `notes.rs`: `anchor_revocation_sentence`). Context: review 2468-S06;
ADR 4160, which built the route; ADR 4059.

## The question

Under `EndEntityAnchors::Current` a listed signer is a path of no certificates, and ADR 4160 asks
its revocation through the certificate the document carries that issued it. That certificate is
admitted on its name, on the signer's signature verifying under its key, and on its own validity,
`cA` and key usage — fields of a certificate whose signature nothing checks — and its own status is
never asked. The review asks for a choice: validate the issuer's path, or say the limit.

## The decision

**The limit is said; the issuer's path is not validated**, because RFC 5280 leaves no path to
validate. Section 6.3.3 (f) reads: "Obtain and validate the certification path for the issuer of
the complete CRL. The trust anchor for the certification path MUST be the same as the trust anchor
used to validate the target certificate." Here the trust anchor *is* the target, an end entity:
section 4.2.1.9 gives it no `cA`, so by section 6.1.4 (k) it issues nothing and no path ends at it.
Validating the issuer under some other anchor the reader supplied would break the same `MUST`, and
would turn the listed run into the reader's local one, which ADR 4059 keeps apart.

What the route does rest on is one verified fact: the signer's own signature verifies under the
issuer's key, so a list or response verified under that key was signed by whoever issued the
signer, and no forged certificate can lend another key that standing. The issuer certificate's
validity, `cA` and key usage are its own unverified claims, and they are used only to narrow — a
certificate that says of itself it is no authority, or not current, is not asked through — never to
admit a key the signature did not bind.

What it cannot rule out is an issuer key that its own authority revoked, signing a list that calls
the signer good. That residue is now said: each sentence that reports a status asked through the
issuer adds that nothing validated the issuer's own certificate or asked its own status, and names
section 6.3.3 (f) as the reason.

## What it costs

A longer sentence in the signature notes. The test is `notes.rs`'s
`a_listed_signers_revocation_is_said_with_the_issuer_it_was_asked_through`, which now asks for the
limit; ADR 4160's `revocation/tests.rs` test still holds the key binding.

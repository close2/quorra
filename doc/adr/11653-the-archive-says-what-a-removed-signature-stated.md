# 11653 — The archive says what a removed signature stated

Status: accepted, 2027-01-01. Built in `crates/pdf-archive-convert/src/signatures/stated.rs`. Finding 3248-M03, as far as the document itself holds it. Clauses:
ISO 32000-2 §12.8.1, §12.8.3.3.1 and §12.8.5. Tests: `tests/archive/what_a_signature_stated.rs`.

## The problem

A conversion rewrites the bytes a signature covers, so the signature goes. The archive kept the signer's name, the day and the reason, and what this
program found when it checked the value. Who had vouched for that name stood in the certificate, and went with it.

## Decision

Three things are read from the signature's value and written wherever a signature is described, in the report, on the appended page and in
the history:

- the signer's certificate: its subject, its issuer, its serial number, and the time it says it is good for;
- the signer's own clock, the signed `signingTime` attribute (RFC 5652 section 11.3);
- the instant an embedded timestamp states, and whose certificate it carries: the `signature-time-stamp` attribute of a signature
  (RFC 3161 Appendix A), or the value of a document timestamp (§12.8.5).

The issuer and the serial number together find the certificate again (RFC 5280 section 4.1.2.2), so a dispute years later has a place to start.

**Each says that it was not verified here.** No path to an authority is built, no revocation is asked, and the token's own signature is not
checked. A window does that with the trust a person gave it. A conversion has none, and would write its answer into a file that is read for
decades. What a source states can be repeated truthfully. What it proves is not decided here.

## Cost

A name in a certificate can be very long or hold control characters: 300 characters are repeated, and no control character. The signer's identity stands
in the archive in the clear, as it stood in the source.

## Not chosen

The certificate or the whole signed value embedded. It proves nothing without the bytes it covered, and a profile that wants it keeps the
signed original attached (ADR 9166).

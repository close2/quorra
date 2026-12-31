# 11544 — Whom a copy can be made for is the certificate's to say

Status: accepted. Session 3533. Clauses: ISO 32000-2 §7.6.5.1, §7.6.5.3; RFC 5652 section 6, RFC 5753, RFC 5280 section 4.2.

## Context

§7.6.5.3 leaves the form of the envelope to CMS and lists the ciphers a reader takes. Which certificates may be used to encrypt is not its subject; it is
RFC 5280's.

## Decision

**The envelope.** AES-256 in CBC mode over the content. For an RSA key, key transport with PKCS #1 v1.5, which every reader of these files has; OAEP is read
here and many readers do not have it. For an elliptic-curve key, the one-pass Diffie-Hellman of RFC 5753 with the hash of the curve's strength and a 256-bit
AES wrap, a new ephemeral key for each person. People are named by issuer and serial number, which every certificate has.

**Refused by name, before anything is written:**

- a key that only signs (DSA, Edwards curves, RSA-PSS), one the certificate binds to OAEP, one on a curve this
  program does not compute, and a damaged one;
- a stated key usage without `keyEncipherment` for RSA, or `keyAgreement` for an elliptic curve, or with `decipherOnly`;
- an extended key usage that names only other purposes: a server, a client, code, time stamps, OCSP;
- a critical extension this program does not know, which RFC 5280 section 4.2 has a user of the certificate reject;
- two certificates with one issuer and number that are not the same, since a list could not tell them apart.

**Said, and the copy is made:**

- a certificate that has run out or does not hold yet. RFC 5280 section 4.1.2.5 has the period be about how long the authority keeps its word on the
  certificate. The key opens the copy the day after as the day before, and people do send each other certificates that have run out;
- an RSA key of fewer than 2048 bits;
- that nobody checked whose certificate it is. A path to an authority would say little of the certificate a colleague made for themselves, and those are
  most of what is handed round. The person hears it beside the names, each time.

**Primitives.** Everything is from the packages `pdf-pki` had: `aes`, `cbc`, the curve packages, `sha2`, `getrandom` through the caller. RFC 3394's wrap is written beside its
unwrap and held to the RFC's vectors. No package is added.

## Not chosen

- Refusing a certificate that has run out: the person cannot do anything about it, and the copy would open.
- OAEP where the certificate does not ask for it: a copy its reader cannot open is worse than an older padding, whose known attack asks a server that
  answers many tries, and a file is no such server.

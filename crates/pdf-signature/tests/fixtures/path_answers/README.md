# Fixtures for one answer per certificate

What `generate.py` wrote (`python3 -I generate.py`, Python's `cryptography`). Every key was
generated for the test and discarded; nothing names a real server. T is 2026-10-01T00:00:00Z, the
instant the tests take the signature to be proven at.

- `root.der` the anchor, `ca.der` the authority it issued, `leaf.der` the signer that one issued
  (serial 1001).
- `ca-later.crl` the root's list, revoking the authority at T plus one day; `leaf-earlier.crl` and
  `leaf-held.crl` the authority's lists, revoking the signer and holding it at T minus one day, and
  `leaf-compromised.crl` revoking it for a compromised key at T plus one day.
- `leaf-timestamping.der`, `leaf-tls.der`, `leaf-email.der`, `leaf-vendor.der` signers whose
  `extKeyUsage`, not critical, names time stamping; TLS server and client authentication; client
  authentication and email protection; time stamping and a purpose of nobody's.
- `late.ocsp` a good answer about the signer by a delegate whose certificate ended a day before the
  response's `producedAt`; `current.ocsp` the same by one whose had not. `producedAt` is the moment
  the script ran, so the tests read it from the response.
- `other.ocsp` a good answer by another authority about its own certificate 1001.

The script writes four certificates more, which the responses carry and no test opens.

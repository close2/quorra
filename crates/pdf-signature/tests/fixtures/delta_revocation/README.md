# Delta revocation fixtures

What `generate.py` wrote (`python3 -I generate.py`, Python's `cryptography`), for RFC 5280 section
5.2.4's delta CRL, which this program does not apply (section 6.3.1 (b)'s `use-deltas` false, ADR
4249). Every key was generated for the test and discarded; nothing names a real server.

- `ca.der` the anchor (serial 0x200); `leaf.der` a certificate it issued (serial 0x201).
- `complete.crl` the CA's complete list, CRL number 1, issued 2026-09-01, naming 0x202 only.
- `delta.crl` the CA's delta list on base 1 (`deltaCRLIndicator`, critical), CRL number 2, issued
  2026-09-15, naming 0x203 only.

Neither list names the leaf. The tests ask at 2026-10-01T00:00:00Z, inside both windows.

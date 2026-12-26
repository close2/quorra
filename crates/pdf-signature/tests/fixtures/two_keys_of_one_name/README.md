# Fixtures for an authority of two keys

What `generate.py` wrote (`python3 -I generate.py`, Python's `cryptography`). Every key was
generated for the test and discarded; nothing names a real server.

- `first.der` and `second.der` two certificates of one name, "two keys CA", each under a key of its
  own, both signed by themselves.
- `leaf.der` the signer the first key issued (serial 1001).
- `by-the-second.crl` a list under the shared name, signed by the second key, revoking 1001 for a
  compromised key on 2026-09-01.

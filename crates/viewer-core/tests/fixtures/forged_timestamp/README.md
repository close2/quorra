# A time-stamp token whose time somebody else restated

`token.der` is `../signature_timestamp_revocation/token.der` with its `genTime` changed to
2027-01-01T00:00:00Z, its message imprint changed to the SHA-256 of no octets, its `messageDigest`
attribute made to agree, and its signed attributes signed again by a key that is not the authority's.
It still carries the authority's certificate and names it as its signer, so its signature does not
verify. `forger.der` is the self-signed certificate of the key it was signed with.

`python3 forge.py` makes both again with a new key, which it does not keep.

The test that reads them is `a_time_signed_by_another_key_is_no_instant` in `src/notes.rs`
(ISO 32000-2 §12.8.5, Table 255; ADR 9955).

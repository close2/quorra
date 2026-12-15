# 7777 — A signed document and its timestamp token are fuzzed

Session 2946. Status: **accepted**. Answers 2366-Z03. Context: ISO 32000-2 §12.8.1, §12.8.2,
§12.8.4.3, §12.8.5; RFC 3161; `pdf_signature::{signature, timestamp, ess}`.

## Decision

Two targets, as the finding drew them, because their inputs are two different things.

- **`signed_document`**: a file opened under `Limits::DEFAULT`, then for every signature and usage
  rights signature (at most 16 each) everything the viewer asks — coverage, the revision it covers,
  the excluded range, integrity, authenticity, the certificates, `/DocMDP`'s and the locks' readings,
  and over its CMS object the timestamp token, the signature timestamp, the ESS bindings and PAdES's
  departures and profile — then the permissions, the locks, the transform methods and §12.8.4.3's
  store and its material.
- **`timestamp_token`**: bytes to `timestamp::tst_info`, and to `cms::signed_data` and then
  `token_of`; every slice a `TSTInfo` hands back is a part of the input.

**The finding's "every `/ByteRange` lies inside the file" is not a property of the reader.**
`/ByteRange` is the file's statement, read as stated, and `Signature::coverage` and `integrity` are
what answer one that reaches past the end; the target asks them instead of asserting the range away.
Seeds: the signed documents on the disk and `crates/pdf-signature/tests/fixtures`, one per structure
and set of signature entries; `timestamp_token` takes `cms`'s recipe.

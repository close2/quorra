# 10710 — What a save took out of the security store is said

Status: accepted. Session 3444. Puts `doc/questions/A2855` into code for the store. Clauses: ISO 32000-2
§12.8.4.3, Tables 261 and 262; §12.8.2.2.2. Code: `crates/pdf-signature/src/signature/store_losses.rs`,
`crates/viewer-core/src/notes.rs`.

## Context

A change to the document security store is no change to the document (§12.8.2.2.2), so a save that emptied it was
passed over in silence. Without the material a signature may no longer be checkable. Honest programs take
material out too: a newer revocation list replaces an older one.

## Decision

1. **What the store of the signed revision, or of one after it, held and the current store does not is counted by
   kind**: certificates, CRLs, OCSP answers, `/VRI` records. Said once for the document, and nothing ranks it.
2. **Streams are compared by what they decode to**, so a store written again with the same material lost nothing.
   A stream that does not decode was no material, and is not counted.
3. **A `/VRI` record is lost where it is gone or no longer holds one of the kinds of thing it held.**
4. **The reading is bounded** by the store's own bounds and by 256 MiB parsed over all revisions. Where the current
   store is cut, nothing is counted and the report says that it is not known; where an earlier one is, it says
   that more may be lost.

## Consequences

A stream that stands in one place in every revision is decoded once, and the current store is decoded only where an
earlier one named something it does not name in the same place.

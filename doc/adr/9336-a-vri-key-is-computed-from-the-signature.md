# 9336 — A VRI key is computed from the signature it names

Status: accepted. Session 3142. Answers review 2319's G11 and G12. Clauses: ISO 32000-2 §12.8.4.3
(Table 261 and its footnote a), §12.8.4.4 (Table 262).

## Context

The report attributed a VRI's `/TS` time to "signature {key}", the key as the file wrote it, and
never computed a key; a VRI naming no signature of the file, or a key in lower case, went unnoticed.
Two of those sentences also ran across a source line inside one literal, so a reader saw eighteen
spaces in the middle of each.

## Decision

1. `pdf_signature::signature::vri_key` is Table 261's key: SHA-1, base-16, upper case, over what the
   table's footnote a says is hashed for a document signature — the bytes of the complete
   hexadecimal string in `/Contents`, zero padding included. `doc/md`'s conversion of the standard
   dropped that footnote; the printed page states it, so it is cited here and not quoted.
2. `Vri::names` answers which signature's key it is, which one it is with letters in lower case, or
   none. `viewer_core::notes` names the signature by its place and `/Name`, and says a mis-cased or
   unmatched key in a sentence of its own.
3. The literals are joined with `\` continuations; the witness asserts the report holds no two
   spaces in a row.

## Consequences

`notes::tests::a_vri_is_attributed_to_the_signature_whose_digest_its_key_is` fails on the earlier
code and passes on this one. §12.8.4.3's ledger row no longer says the key is not computed.

# 10597 — The form's flags written alone are no signing, and are named

Status: accepted. Session 3410. Clauses: ISO 32000-2 §12.7.3 Tables 224 and 225, §12.8.2.2.2 Table 257. Keeps ADR 10437.

## Context

`GHOSTSCRIPT-702394-1.pdf` holds one signature, which covers the file up to its last update. That update writes the form dictionary again
with `/SigFlags 3` and changes nothing else. It was told as "a signature applied" and permitted at levels 2 and 3 until ADR 10437, and has been
refused at every level since, as "a change this program will not put a name to".

The writer looks honest. What the two flags say was so before they were written: the document "contains at least one signature field",
and "contains signatures that may be invalidated if the PDF file is saved (written) in a way that alters its previous contents". A
program signed, and wrote the flags of its signature an update too late.

## Decision

1. **The refusal stands.** Table 257's level 2 is a closed list: "Permitted changes shall be filling in forms, instantiating page templates, and
   signing; other changes shall invalidate the signature." The update fills in no field, adds no page and applies no signature. The clause asks which
   operation a change is, and not whether what it writes is true or does harm. Table 224 makes the entry optional with a default of 0, so nothing obliged
   anybody to write it after the signature.
2. **It has a kind of its own**, `Kind::SignatureFlags`: a form, or a catalog with the form written in it, whose `/SigFlags` moved and
   nothing else did, where no signature applied accounts for it. That is a form where nobody signed, and one that lost a flag or gained one that
   Table 225 does not define although somebody did. No level lists it. The report says that the flags changed.
3. **The name covers the flags alone.** Where the same dictionary changed in anything else it is a change without a name, as before.

## Not chosen

*Permitting it because the flags are true.* That is a rule about harmless changes, and Table 257 has none. The dates of a save are the one such
admission, and the owner made it (`doc/questions/A2770`, ADR 10342) for what every save writes beside a permitted change.

*Taking it for the end of the signing before it.* The signature covers a range of octets, and the flags are not in it. The signer signed a
document that did not have them.

## Consequences

The signature of `GHOSTSCRIPT-702394-1.pdf` states no `/DocMDP`, so no level is in force in that file: a person reads there that the flags changed after
the signature. In a certified file the same update is told as one that its author does not permit. A program that writes the flags in the update
that signs is permitted, as it was.

Tests: `revision::tests::what_a_signature_brings::flags_that_no_signature_accounts_for_are_named_and_are_no_signing`; `viewer-core`'s
`notes::tests::flags_written_after_a_signature_are_not_called_a_signature_applied`.

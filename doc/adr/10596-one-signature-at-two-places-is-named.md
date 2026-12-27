# 10596 — One signature at two places is no signature applied, and is named

Status: accepted. Session 3410. Finding 3411-C02. Clauses: ISO 32000-2 §12.7.5.5, §12.8.2.2.2 Table 257. Keeps ADRs 10379 and 10436.

## Context

An update of `sumatrapdf-854-0.pdf` made one signature and two signature fields, on two pages, each with a seal of its own and both with the
same `/V`. It is refused at every level since ADR 10379, and the report gave no reason: "a change this program will not put a name to".

Read by its letter, the clause speaks of a field: "signature fields shall never refer to more than one annotation", and here each field has
one. Its reason speaks of the signature: "The location of a signature within a document can have a bearing on its legal meaning. For this
reason", and its note: "If more than one location is associated with a signature, the meaning can become ambiguous."

## Decision

1. **The refusal stands.** Two fields that share a value give one signature two locations, which is what the sentence is there to prevent; a second
   field is only another way to write it. One of the seals stands beside a text its signer may not have meant, and the file does not
   say which.
2. **It has a kind of its own**, `Kind::SignatureAtTwoPlaces`, on the signature's dictionary and on the fields or widgets that show it, so
   that the report does not also call it a signature applied. No level lists it. The report gives the clause and its reason.
3. **The name is given only where the signature is seen at two places**: where two dictionaries that may show it are in the annotations of
   pages. Two that share a signature are refused also where only one of them is on a page, as before, and are then a change without a
   name: it stands at one place, and the report does not say two.

## Not chosen

*Permitting two fields and refusing one field with two widgets.* The page looks the same in both.

*Permitting it because the signer covered both seals.* The new signature does cover them. Whoever certified the document before asks what was
added since, and the answer has to say where the new signature stands.

## Consequences

A program that puts one signature on several pages writes a file whose earlier certification is told as broken. The way the clause leaves it is
a signature for each place, or one seal in a field and nothing of the signature's in the others.

The pages and the form that list such a field are still told as a change without a name, beside the fields that have one.

Tests: `revision::tests::what_a_signature_brings::one_signature_with_two_seals_is_named_as_that`, and `viewer-core`'s
`notes::tests::a_signature_shown_at_two_places_is_not_called_applied`.

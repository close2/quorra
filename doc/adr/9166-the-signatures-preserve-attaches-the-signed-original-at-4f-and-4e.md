# 9166 — The signatures' `preserve` attaches the signed original whole at 4f and 4e

Status: accepted. Session 3121. Builds on ADR 9134 (the signatures' `record`), ADR 1270 (the attachment machinery
`original = "attach"` uses) and ADR 2820 (the associated file's `/ModDate` from the document's own).
Clauses: ISO 32000-2 §7.11.3 (Table 43), §7.11.4 (Tables 44 and 45), §12.7.6.2 (Table 240), §12.8.1, §14.13.2,
§14.13.3; ISO 19005-2 section 6.8; ISO 19005-4 section 6.9, Annex A, Annex B.

## Context

ADR 9134 built the signatures' `record` and refused `attach-source = true` by name. `doc/pdf-a-mitigations.md` names
the other half: under 4f and 4e the signed original attached whole, the one way an archive keeps the cryptography
itself, as a separate file somebody can still verify. ISO 19005-2 section 6.8 and ISO 19005-4 section 6.9 require an
embedded file to conform to a part of ISO 19005; Annex A lifts that for 4f and Annex B for 4e.

## Decision

1. **Where it reads.** `attach-source = true` at the signatures' `preserve` is read at every target, as the row is
   (ADR 9134), and refused naming the target at every target `holds_a_file_unchanged` says holds no file unchanged
   (2a, 2b, 2u, 4) — RFC 0007 section 4.6's error naming both, as `keep-xfa = "attach"` is refused. A configuration is
   read at all six targets before any document (RFC 0014 section 6), so no shipped profile names the key.
2. **What is attached** is the source's bytes as opened, `source.bytes()`, which are the bytes every signature was made
   over even where `document` is a structure this reader rebuilt (ADR 2523). It is attached wherever the removal is
   carried out — every signature reachable and `signature-assertion` authorised — on `attach::attach`, filed as
   `signed-original.pdf`.
3. **Its media type is known**: §14.13.2's "valid MIME type value" for a file this conversion opened as a PDF is
   `application/pdf`, the type §12.7.6.2's Table 240 itself names for submitting a document "as PDF". The
   `application/octet-stream` of ADR 1270 is the clause's answer for a type not known, which this is not.
4. **Its relationship is `Source`** (Table 43: "the original source material for the associated content"), its
   `/ModDate` the document's own Table 349 entry (ADR 2820), and it joins the catalog's `/AF` (§14.13.3).
5. **The page and the history name it.** Where `record` names `page`, each signature's entry adds `Still carried by:`
   the file's name; the history's attachment entry (`PRESERVED_AS_AN_ATTACHMENT`) names it as every attachment is.
6. **The loss is taken only with the file.** The row binds part 2 alone, so no part 4 decision refuses for it; a
   conversion whose attachment fails (no `/ModDate`, no room for the file) is refused with the attachment's reason
   rather than written with the original kept nowhere. The page names the file only in a conversion that holds it.

## Consequences

Witnesses at 4f and 4e: `bug854315` and `issue17069` convert, veraPDF-compliant, the attachment byte-identical to the
source; `signed_verified`, `issue16553` and `Orellana2022` state no Info `/ModDate` and are refused by name. That date
is the attachment's most common refusal; reading another statement of the latest modification is ADR 2820's to reopen.

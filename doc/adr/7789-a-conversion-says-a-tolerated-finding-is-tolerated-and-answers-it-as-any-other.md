# 7789 — A conversion says a tolerated finding is tolerated, and answers it as any other

Session 2948, an archive round. Status: **accepted and built** (`pdf_archive_convert::Tolerated`,
the field `Decided::tolerated`, its text and JSON forms in `crates/pdf-archive-convert/src/report.rs`,
folded over a second pass by `settle::fold_decided`; the tests
`a_tolerated_finding_is_said_tolerated_and_answered_as_any_other` and
`a_requirement_both_passes_decided_folds_both_tolerances`; the converter corpus's line *decided over
a finding tolerated elsewhere*). ADRs 7509, 7566, 7598; `doc/questions/A2355` and its amendment.

## The question

ADR 7509 made the validator say, beside a failed place, that the rest of the PDF world tolerates it.
The converter answers that same failure, and its report said only the loss: a person asked to give
up a signature's assertion was not told that the departure it is given up over is one ISO 32000-2,
RFC 5652 and veraPDF accept. Two questions follow. Does the report carry the tolerance, and does the
tolerance change what the conversion does?

## Where a tolerated finding reaches a decision

Every argued tolerance on the PDF/A side sits on one row, `signatures/signature-object-conforms-to-pkcs7`
(ISO 19005-2 Annex B.1, read against RFC 2315): the signing algorithm (DSA, ECDSA, `EdDSA`,
RSASSA-PSS), the version 2 attribute certificate, the `other` certificate and revocation formats,
the signer named by its key identifier, and `SignedData` versions 3 to 5 (`pdf_archive::tolerance`).
The converter's table answers the row by removing the signature value at `signature-assertion`'s
loss (ADR 7037). PDF/UA's one tolerance, a part 1 `Caption` or `BlockQuote` holding content (ADR
7598), reaches the converter only through `accessibility::unshown`, as `Unshown::PartNotMet`, which
names no finding; it is not a `Decided` row and is left (below).

## The report carries it

`Decided::tolerated` is `Tolerated::of(judgement)`: whether the failure is tolerated wholly (the
validator's own `Judgement::tolerated`, which is false for a list cut short), how many kept places
carry a tolerance, and each distinct `Tolerance` as the validator gave it, evidence and all. It is
read off the judgement and never decided again, so the two reports cannot say different things.
The text form prints it under the decision, the JSON form as `tolerated` beside `notes`, with the
validator's own `is` sentence. A second pass that fails the row again folds its tolerances in, and
the row is wholly tolerated only where both passes were.

## The decision does not move

ISO 19005-2 Annex B.1 states a `shall`, and no erratum or clarification amends it; the owner's
amended `A2355` rules that a tolerance never weakens the verdict, and a converter that left a
tolerated value in place would write a file its own stage three holds to the target and fails. No
sentence of the part lets the bytes stay as written, so the conversion answers a tolerated finding
exactly as an untolerated one. It costs nothing further: any rewrite moves every byte a signature
covered (ISO 32000-2 §12.8.1), so the source's signatures leave the output whatever the row says, and
section 3.6's `SignatureDecision` asks the same authorisation. What the tolerance changes is what the
person deciding knows, which is ADR 0927's condition: what was done, and over what, is reported.

## Not done

> **Amended by ADR 7853**: `Unshown::PartNotMet` now carries the findings and their tolerances, and
> a cut claim says its finding was tolerated; the first paragraph below no longer holds.

The PDF/UA claim cut: `Unshown::PartNotMet` would have to carry the `Unmet` values (a change to
`pdf_model::pdfua`'s public type) before a cut claim could say its finding was tolerated. Stage three's
`Achieved::still_failing` carries no tolerance; nothing the converter writes fails a tolerated row,
because the value goes.

# 2948 — A conversion says a tolerated finding is tolerated, and answers it as any other

2026-12-15, `pdf-viewer-lane4`, `round-2948` (`main` at 23ebd0e8c), an archive round. ADR 7789.

- **Where a tolerance meets a decision.** Every argued PDF/A tolerance is an arm of one row,
  `signatures/signature-object-conforms-to-pkcs7` (ISO 19005-2 Annex B.1, RFC 2315): four signer
  algorithms, a v2 attribute certificate, `other` certificate and revocation formats, a signer named
  by key identifier, `SignedData` versions 3 to 5 (`pdf_archive::tolerance`). The table
  answers the row by removing the value at `signature-assertion`'s loss, and `Decided` said only the
  loss. PDF/UA's one tolerance (ADR 7598) reaches the converter as `Unshown::PartNotMet`, which names
  no finding; it is not a `Decided` row and is left.
- **The report carries it (ADR 7789).** `Decided::tolerated` is `Tolerated::of(judgement)`: wholly
  or in part (the validator's `Judgement::tolerated`), how many kept places, and each distinct
  `Tolerance` with the validator's own evidence. Text: *tolerated elsewhere at N place(s)* under the
  decision and each tolerance's evidence; JSON: `tolerated` with the validator's `is` sentence. A
  second pass folds its tolerances in (`settle::fold_decided`).
- **The decision does not move.** Annex B.1 is a `shall`, A2355's amendment keeps it a failure, and
  no sentence of the part lets the value stay; the source's signatures leave every rewrite anyway
  (§12.8.1), under the same authorisation. Tests: `a_tolerated_finding_is_said_tolerated_and_answered_as_any_other`
  (the validator's ECDSA vector in a part 2 signed form; decision, both forms, the evidence equal to
  the validator's, and the authorised output conforming), `a_requirement_both_passes_decided_folds_both_tolerances`.
- **Corpus.** The converter's sweep prints a line per row *decided over a finding tolerated
  elsewhere*, and prints none: no veraPDF corpus document's decided row carries one. The other PKCS
  #7 refusal, `Orellana2022` in the profiles census, is no `ContentInfo` and carries no tolerance.
- **The seven CFF layouts round 2944 left refused**, read byte by byte and written into §9.9's note:
  `020747`, `178360` and `477139` inflate to bytes their Adler-32 does not match or stop on an
  error, and `bug1308536`'s Private DICT operands encode no number: the value is not in the file.
  Three are not shown to need inventing: `10531_2004_Article_5096977` and `507618` end a Private DICT
  with `.5` and the reserved 12 15; `bug1146106`'s `FDSelect` begins at glyph 1 under one Font DICT,
  whose glyph 0 calls no subroutine. ADR 7277's reason for that file does not hold for it.
- Teaching: `how-a-document-becomes-pdfa.md` Stages 1-5 and the whole walk re-read whole and stamped;
  Stages 2 and 5 now name the tolerance. Ledger: §9.9's note, no status. No audit file, no question.
- Left: the three CFF restatements above (pdf-font); PDF/UA's `PartNotMet` naming its findings with
  their tolerances (`pdf_model::pdfua`).

**Gates.** `final.sh` (both stamps e4ad2ecf6c29f92a), `-p` set `pdf-archive-convert` and its 14 reverse
dependencies: fmt 0, clippy 0, bins 0, windows 0, nextest 0 (3 609 of 3 609, 45 skipped), audit-diff 0
(failed 0, expected 0), doc 0, fuzz 0, gates bins 0, the validator's corpus 0, the converter's corpus 0.
Conformance 100 (548 of 549), failing only this paragraph's placeholder; rerun alone after it was
written: 0 (549 of 549). The converter's corpus printed every line round 2944's did, and no tolerance line.

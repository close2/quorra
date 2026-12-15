# 7509 — A failed finding carries the ecosystem's tolerance, and the verdict stays strict

Session 2913, an archive round. Status: **accepted and built** (`pdf_archive::tolerance`, `Finding::tolerated`,
`Findings::record_tolerated`, `Judgement::tolerated`; the PKCS #7 row's signing-algorithm arm in
`crates/pdf-archive/src/table/interaction/pkcs7.rs`). `doc/questions/A2355` and its amendment of 2026-12-14;
ADRs 7037, 4886, 3605; `doc/questions/A2083`; `pdf-association/pdf-issues#873`.

## The question

The owner's amended A2355: keep `Outcome::Failed` strict, and evaluate a severity or ecosystem-compatibility
annotation that tells a caller which failures the rest of the PDF world tolerates. The two named cases are
RFC 2315's digest-encryption reading (ADR 7037) and ADR 4886's direct content in `Caption` and `BlockQuote`.

## What is ruled out

A `Warning` outcome, or anything else `Report::verdict` reads. A published `shall` fails until an erratum
(`amended_by`) or a clarification (`clarified_by`, `Outcome::OutsideValidation`) says otherwise. Ecosystem
evidence is neither, and principle 5 makes it evidence about our reading at most. Nothing that failed before
this ADR passes after it.

## The shape

- **On the finding, not the row.** One row holds several arms. The PKCS #7 row reports RFC 5652 additions,
  and it also reports bytes that are malformed under both RFCs. A row-level mark would shelter the second
  kind under evidence about the first. `Finding::tolerated: Option<Tolerance>` is set by the arm that
  decides the departure, through `Findings::record_tolerated`, from a constant in `pdf_archive::tolerance`.
  It is never inferred from another tool's output at run time.
- **On the judgement, derived.** `Judgement::tolerated()` is true only where every kept place carries a
  tolerance and the list is whole (`total == places.len()`). A prefix answers false, because a place past
  the bound was never seen.
- **`Tolerance` says what it is.** It holds `tolerated` (a sentence), `evidence` and `argued_in` (this
  ADR). Each `Evidence` is a `Standard` (a clause of another PDF-family standard), `AssistiveTechnology`
  (an observation) or a `Validator` (a tool, and why it passes the file). The text report and the JSON
  say "evidence about the ecosystem, not a reading of the standard" wherever a tolerance is printed.
- **No tolerance is not the same as "hard breakage".** An unannotated failure is one nobody has argued a
  tolerance for. A two-valued severity would have claimed breakage for 300-odd rows nobody read for it.

## The RFC 2315 arm, argued

Only the signing-algorithm arm of `digest_encryption` carries a tolerance:

- **every scheme**: ISO 32000-2:2020 12.8.3.3.1 says the CMS object conforms to RFC 5652, whose
  `signatureAlgorithm` admits any scheme. veraPDF does not check Annex B.1's PKCS #7 sentence (Q2355).
- **DSA**: ISO 32000-1:2008 Table 257 and ISO 32000-2:2020 Table 260 list it under `adbe.pkcs7.detached`
  from PDF 1.6. PDF/A-2's own base standard admits a scheme its annex's RFC does not.
- **ECDSA**: ISO 32000-2:2020 Table 260 (PDF 2.0). **EdDSA**: ISO/TS 32002:2022 Table 2 adds it to Table 260.
- **RSASSA-PSS**: no table lists it, so only the two shared facts apply.

**A tolerated departure never hides another one.** The algorithm is read where the member falls. It is
reported only after every later member, and every later signer, is read. A malformed value is reported for
its malformation, unannotated (test `a_tolerated_algorithm_never_shelters_a_later_malformation`).

The row's other RFC 5652 arms have the same 12.8.3.3.1 evidence: versions 3 to 5, `subjectKeyIdentifier`,
attribute certificates, `other` revocation information. They are **not annotated here**, because A2355
named the algorithm. They are the next candidates, each to be argued separately.

## ADR 4886's case: evaluated, not built

`Caption` and `BlockQuote` holding content are judged by `pdf_model::pdfua::nesting`. That code reports
`Unmet::Nesting`, an error enum with no rows, no `Judgement` and no report of its own. `pdf-archive` reads
no PDF/UA clause. The evidence is ISO 32000-2's reclassification of both types (A2083 declined to back-port
it), assistive technology presenting the content (`@willkil` on pdf-issues#873), and veraPDF's PDF/UA-1
profile having no such rule (ADR 4886). To carry it, the tolerance type would have to move below
`pdf-model`, or PDF/UA would need a report of its own. Both are a different crate's change, and this
round's ownership is `pdf-archive`'s report.

## Consequences

`Finding` gains a public field. No crate outside `pdf-archive` builds a `Finding` literally; the converter
clones them. Verdicts, the converter's decisions and every gate that reads `Outcome` are unchanged.

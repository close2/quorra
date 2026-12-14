Status: complete
Given: 2026-12-14, in conversation — transcribed by the round
Owes: keep strict Outcome::Failed verdicts (do not downgrade ISO errors to warnings), and evaluate adding a severity / ecosystem-compatibility annotation on Judgement (covering spec-strict rules tolerated by AT/PDF 2.0/veraPDF such as this row and ADR 4886 / pdf-issues#873) plus structured JSON report output

> Q2355: agreed
> (follow-up on pdf-issues#873 & strict-spec failures): keep errors as errors rather than downgrading them to warnings, and consider adding a severity/compatibility annotation and JSON output so callers can distinguish real breakage from spec-strict / ecosystem-accepted findings.

Reading: Option 1 (Yes) — RFC 2315 §9.4 binds the algorithm; keep the `digest_encryption` check as built.

Amendment (2026-12-14, following `@willkil`'s feedback on `pdf-association/pdf-issues#873` that `Caption`/`BlockQuote` direct content is still presented by AT and might be shown as a warning):
- Do **not** introduce a `Warning` outcome that weakens `Verdict::Conforms` for published ISO `shall` clauses without an official erratum (`amended_by`) or clarification (`clarified_by` / `OutsideValidation`).
- Instead, evaluate keeping `Outcome::Failed` while attaching a severity / ecosystem-compatibility annotation (for example distinguishing hard breakage from spec-strict findings accepted by AT, PDF 2.0, or veraPDF, such as `ADR 4886` / `pdf-issues#873` and this RFC 2315 algorithm check), and exposing it in structured JSON output alongside `Report::format`.

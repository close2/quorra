# 9134 — The signatures' `preserve` records each signature where `record` names, at every target

Status: accepted. Session 3117. Builds on ADR 1007 (the signatures' removal and the report's sentence per signature),
ADR 2542 (`signature-assertion` asked at every target), ADR 9062 (the encryption's `preserve`, the same shape) and the
first authoring amendment (`doc/scope-ratifications.md`).
Clauses: ISO 32000-2 §12.8.1, §12.8.2.2 (Table 257), §12.8.5; ISO 19005-2 section 6.1.12.

## Context

`no-data-loss`, `state-every-loss` and `keep-everything` answer `file-structure/document-signature-states-no-digest`
with `remedy = "preserve"` and `record = ["report", "history", "page"]`. The site was named unbuilt, so the profiles
authorised no `signature-assertion` and every signed source they would rewrite was refused. `doc/pdf-a-mitigations.md`
names the `preserve` there: what each signature stated — who signed, when, and what verifying it over the source found —
written into the report, into `xmpMM:History` and, where asked, onto a page, because a rewrite leaves no signature that
verifies (§12.8.1). The row binds part 2 only, while the conversion asks the loss of every signed source at every target.

## Decision

1. **A `preserve` at the site takes `signature-assertion` as a `discard` there does**, at every target
   (`ASKED_AT_EVERY_TARGET`); the report names every signature wherever the loss is taken (ADR 1007). `record` and
   `on-missing-password` are read as at the encryption's row, and the row is read at every target, as its loss is.
2. **`history`** writes one `xmpMM:History` entry (action `converted`) whose parameters are the report's own sentence
   per signature, and makes the packet wanted as the other recorded-only entries do (ADR 8701).
3. **`page`** writes a section of the statement page of its own, one entry per signature after every other entry, naming
   no requirement: the loss word and its line, what holds the signature, its kind, `/Name`, `/M`, `/Reason`, the `DocMDP`
   permission where one was enforced, and the coverage, integrity and authenticity sentences this program wrote over the
   source. Every value the source states is escaped as the page escapes names. A page that cannot be composed refuses the
   source with the composition's reason, as a stated `recovered-structure` does (ADR 2596).
4. Both are written only where the removal is carried out — every signature reachable and the loss authorised — since a
   record of a removal no output made would be false. The encryption's own claim stays the encryption row's.

## Consequences

The three profiles now convert signed sources they refused, at every target, where nothing else refuses: `profiles.rs`'s
signature test names them among the profiles granting the loss. `Listed` gains `signature_records`. The `attach-source`
half of the mitigation (4f/4e: the signed original attached whole) is not built and is not read here.

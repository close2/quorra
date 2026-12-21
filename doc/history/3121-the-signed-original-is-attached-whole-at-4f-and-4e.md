# 3121 — The signed original is attached whole at 4f and 4e, and the permissions' `preserve` records each handler

2026-12-21, `pdf-viewer-lane4`, `round-3121` off `round-3117` (8474aba83, on `main` 6d0ed4587), stacked. ADRs 9166 and
9167 (9168 to 9173 unused); no question.

- **The signatures' `attach-source`** (ADR 9166). `attach-source = true` at the signatures' `preserve` reads at PDF/A-4f
  and 4e and is refused by name at 2a, 2b, 2u and 4 (`config.rs::check_source_row`); `Preservation::attaches_the_source`
  carries it. Where the removal is carried out the source's bytes are filed whole through `attach::attach`, the
  machinery `original = "attach"` uses (ADR 1270), as `signed-original.pdf`, `application/pdf`, §14.13's `Source`,
  `/ModDate` from Info, named from the catalog's `/AF`; each signature's page entry gains *Still carried by*.
  `Prepared::source_kept` names the site, and a conversion whose asked-for attachment was not filed is refused
  (`Refusal::Reconstructed`) rather than carrying out the removal with the source kept nowhere.
- **The permissions' `preserve`** (ADR 9167, answer `Mechanical`, argued per target in `doc/pdf-a-mitigations.md`):
  `record` ⊆ `report`, `history` (one `xmpMM:History` entry naming each removed handler), `page` refused by name since
  nothing a reader saw is lost; `attach-source` as above, filed as `original.pdf` where the signatures' row does not ask.
  The row leaves `unbuilt`. `keep-everything`, `no-data-loss` and `state-every-loss` now state
  `record = ["report", "history"]` without `attach-source`, as a profile is read at all six targets (RFC 0014 §6).
- **Tests.** `every_loss_stated`: the signed original attached at 4f and 4e; refused by name where it cannot be;
  nothing attached without the key; the permissions' history entry; its source attached at 4e; its `page` and
  `attach-source` refused where no file is held. `config.rs`'s signature-row test now covers the attachment.
- **Witnesses** (library, `plan_of` + `convert`; the command line reads a configuration at all six targets first and so
  cannot carry the key): `bug854315` and `issue17069` at 4f and 4e written, veraPDF compliant, the attachment
  byte-identical to the source (`qpdf --show-attachment`). `signed_verified`, `issue16553`, `Orellana2022` refused by
  name: no Info `/ModDate` to date the attachment (ADR 2820).
- **`archive_corpus`** (gates workers rebuilt; before = round 3117's walk on its own final source): both exit 0, and
  the two logs agree line for line — no verdict changed. No corpus line names `permissions-dictionary-keys`, and the
  corpus walks `no-data-loss` and `state-every-loss` only. Brief item 3 not taken: the most-refusing sites under
  `state-every-loss` are `unauthorised` profile choices and the Type 1 format restatement (8, `not-built-yet`).
- **Teaching.** `how-a-document-becomes-pdfa.md`: The whole walk and Stages 1 to 5 re-read whole and stamped. Stage 1
  gains `attach-source` and the permissions row; Stage 2 the fourth refusal beside the decisions; Stage 3 the attached
  original and the handlers' history entry; Stage 5 that entry; the walk's diagram the refusal; Stage 4 unchanged.
- Ledger: §12.8.6 and §14.13.2 stay `implemented`, each gaining a test. No owner audit file edited.

**Gates.** `final.sh` over `pdf-archive-convert` and its 14 reverse dependencies, at 8474aba83 with this round's diff
(stamp `1d625625ef5606c6` at start and end): fmt 0, clippy 0, bins 0, windows 0, nextest 0 (3812 passed, 45 skipped),
audit 0 (failed 0, expected 0, the manifest unchanged), doc 0, conf 0 (563 passed), fuzz 0. After this paragraph
`cargo nextest run -p conformance --test records` ran alone.

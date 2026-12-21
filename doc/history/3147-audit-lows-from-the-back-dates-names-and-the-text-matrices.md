# 3147 — Audit lows from the back: what a person made, a script's modification, and the text matrices

2026-12-21, `pdf-viewer-lane5`, branch `round-3147` on `main` `f26be544b`. ADRs 9375 to 9379 (9380
to 9382 unused); no question. Lane 5, audit.

- **2388-Y17** (`pdf-transform`): stale. 8776da744 (ADR 7470) asks for appearances only where a
  construction was refused, and constructs only for carried pages' widgets.
  `form_subset::a_source_whose_fields_all_stay_behind_does_not_ask_for_appearances` pins it; against
  the audited `asks` alone it fails. **Y18**: `plan_unsigned`'s doc line is back above it.
- **2379-N06**: stale. 23c74319e (ADR 6333) writes the 2.0 date form at every version.
- **2379-N07** (`pdf-model`, ADR 9376): an annotation a person made gets `/NM`
  `annotation-<n>-<g>`, left out where the page already shows that name. A markup also gets
  `/CreationDate` at the save's instant, and a later retyping moves `/M` alone.
- **2379-N08** (ADR 9379): a script's `Hidden` or popup change on the file's annotation is Table
  258's `Modify`, so a `/UR3` withholding it is withdrawn.
- **2379-N09** (`viewer-core`): `Edit::SetFreeText` and `Query::FreeTextAt` say the file's own free
  text annotation takes the edit too, as ADR 0304's replacement.
- **2379-N10** (ADR 9377): a file put on a page writes `/F 4`, as `add_markup` does; the transform's
  `--attach` shares the function.
- **2384-C06** (ADR 9378): a stack entry carries `Tm`/`Tlm` with its text object's number in the
  run; `Q` restores them only inside that object, and a divided stream's next piece inherits entries
  marked as belonging to none. **C07**: the `ri` arm's false comment is gone.
- **2384-C04, C05 left open**: each new repair class owes rows in `pdf-archive`'s `repairs.rs` and
  `pdf-archive-convert`'s `base_standard.rs` and `as_drawn.rs`, which lane 4's stack changes.
- **2471-M04** (`pdf-font`, ADR 9375): measured under callgrind on three URW Type 1 programs.
  `Stored::of` cost 8.14 M instructions against a 12.83 M parse, and is 6.54 M with two read-once
  copies gone. The second decryption stays until `read-fonts` exposes a Type 1 charstring. On a
  document whose page one draws embedded Type 1 glyphs, a counted launch row may fall.
- New tests (four) each failed first against the audited code. Ledger rows touched (§8.4.2, §9.4.1,
  §9.4.2, §12.5.6.2, §12.5.6.15, §12.8.2.3): implemented before and after.

**Gates.** `final.sh` on the final source over the 4 crates changed and their reverse
dependencies, 33 in all: fmt 0, clippy 0, bins 0, Windows lint 0, nextest 0 (10 521 of 10 521;
audit-diff failed 0, expected 0), rustdoc 0, conformance 0 without `records` (565 of 565), and with
`pdf-font` and `pdf-model` changed, `pdf-model`'s `corpus`, `raster_golden` and `drawn_while_read`
under `--profile gates` 0 each, fuzz 0; the two stamps are equal. Teaching stages re-read whole
and stamped: the form-field walk's whole walk and stages 1, 2, 3 and 6 (stage 6 now names the
`/CreationDate` and `/NM`), the glyph walk's 1 and 3, the page walk's 3 and 7, the signature
walk's 3, 4 and 5, and the selection walk's whole walk and stages 1, 2 and 5; the rest stood. Then
`records` alone, on this paragraph: exit 0.

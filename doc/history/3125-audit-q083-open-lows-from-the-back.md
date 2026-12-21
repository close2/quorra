# 3125 — Audit Q083's open lows are answered, from the back

2026-12-21, `pdf-viewer-lane5`, branch `round-3125` off `main` `6c8c7b458`. ADRs 9198 to 9205; no
question. Lane 5, the audit queue from the back: § Q083's V06, V07, V11, V12, V14, V15, M05, M06,
M07, T06, each re-checked against `main` and found open. M03 and M04 stay `open — after lane4`.

- **V06** (`viewer-core` `editing.rs`, `open.rs`): `Store` travels through `save` and `Held::Save`
  to `write`, which sets `revocation_stored` once the file exists; a `no` or a failure sets nothing (ADR 9198).
- **V07** (`viewer-ffi`): `quorra_save_revocation`, `Session::save_revocation`, the header's comments
  on acts 25 to 27 and the Windows import; 474 signatures, 457 declared (ADR 9202).
- **V11**: `Open::kept_budget` is the memo budget less what the memo holds; the kept pages and the
  read-ahead are charged into it, so the two keep to one figure (ADR 9201).
- **V12**: `extract_granted` and `press_granted` report a `yes` that released nothing (ADR 9199).
- **V14**: the §12.3.3 line sits on `activate` again; no test, the finding names none.
- **V15** (`viewer-host` `dropping.rs`): a file URI's octets are the path on Unix, an `OsString`;
  a NUL is refused; elsewhere the path stays UTF-8 (ADR 9200).
- **M05** (`pdf-font` `drawing.rs`): `stood_in_for`'s reason follows what is drawn; a program with
  no `.notdef` cannot be built (`read-fonts` makes one), so the test is the refused `.notdef` (ADR 9203).
- **M06** (`pdf-model` `attachment.rs`): `named` is `tree::lookup` by bytes, with no list cap; the
  collection caller's `named_text` is the text form; `TargetStep::NamedChild` holds bytes (ADR 9204).
- **M07** (`markup.rs`): the `/NM` check asks a per-page name index built once per file's targets;
  an import onto a crowded page took 64.8 s and takes 0.29 s (ADR 9205).
- **T06** (`pdf-vfs` `inventory.rs`): every plain name is claimed before any suffix is given
  (ADR 4135's rule, now in the order it needs).
- **Tests**: each fix has one that failed on the old code, by mutation or construction; new
  `viewer-ffi/tests/save_revocation.rs`. Ledger rows of the clauses touched were not `unreviewed`.
- **Teaching**: re-read whole and stamped, page walk's 7; form walk's 2, 3, 6 and whole; glyph walk's
  1, 2, 3 and whole; signature walk's 3, 4, 5; text walk's 2, 3, 4, 5 and whole. Corrected: glyph 3
  (nothing stands in for a `.notdef` that is refused), form 3 (a `yes` that finds nothing says so),
  signature 3 (the store is written only by the save `SaveRevocation` asks for).
- **Trap**: a type alias inserted above a function slid under its doc comment (`stated_name`); the
  diff caught it, in the round that fixed V14's instance of the same.
**Gates.** `final.sh` on `6c8c7b458` plus this tree, 33 crates (the stamp equal at start and end): fmt 0,
clippy 0, bins 0, Windows lint 0, nextest 0 (10 455 run, 10 455 passed), doc 0, conformance 0 (563
passed, `records` apart), fuzz 0, pdf-model's `corpus` 0, `raster_golden` 0 (no movement), `drawn_while_read` 0.
No failure, so none differs from the empty `expected-failures-current.json`; `audit-diff` says
failed 0, expected 0. Rustdoc caught two private intra-doc links in `attachment.rs` before the run
(plain code spans now). `records` run alone after this paragraph.

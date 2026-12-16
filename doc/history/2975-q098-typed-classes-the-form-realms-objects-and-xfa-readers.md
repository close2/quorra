# 2975 — Q098: typed corpus classes, the form realm's naked members and numbers, and two XFA readers

2026-12-16, `pdf-viewer-lane5`, branch `round-2975` on `main` `501c77bac`. ADRs 8005 to 8011 (8012 unused); no
question. Lane 5, the second audit lane, queue Q098 from the back. Each finding was re-read on `main`; all held.

- **2485-O02, O03** (ADR 8005): `corpus_classes::classify` matches `SyntaxError`'s variants —
  `RecipientRequired` is `Locked` (§7.6.5.1), `UnsupportedEncryption` alone `EncryptionUnread` — and an unreadable
  file is `Unopenable`; the verdicts are collected, so no poisoned lock drops one. Test: `corpus-classes`
  `tests/classify.rs`.
- **2487-H02** (ADR 8006): XFA 3.3 page 413's naked `rawValue`, `isNull`, `resolveNode`, `resolveNodes` are the
  current container's, ahead of a container of that name; a method called by its naked name reads the `with`
  scope as `this`. **H03** (ADR 8007): a container's number and a list's index live in the run's maps keyed by
  object identity, never on the object, so no script reads, rewrites or forges one. **H05** (ADR 8008): every
  poll is charged a slice, a finished run at most what it was handed, and a caught refusal keeps the count.
  Tests: three new in `pdf-script/tests/xfa_javascript.rs`.
- **2488-X04**, its KDirNotify site (ADR 8009): `the_kio_worker` fails without `dbus-run-session` unless
  `PDFVIEWER_KIO_WITHOUT_BUS` accepts it, and then prints "not judged". Its four other sites are left, named.
- **2489-Z10** (ADR 8010): a `contentArea` without `w` or `h` is `Noted::ContentAreaSizeAbsent`, repair class
  `model/xfa-content-area-size-absent` (mapped in `pdf-archive`); `AttributeUnusable`'s documentation and sentence
  say what it covers. **Z14** (ADR 8011): (a) a zone is `Z` or signed (page 1046), fixed; (b) the null clause on
  the empty value is answered — Example 26.36 maps `""` to null, so the formatter's input holds no difference.
- **2498-R15**: answered as `doc/todo/82` — which private walks walk the reference graph and what folding each
  costs; none folded (the smallest, `media.rs`, adds two bound classes and changes what a re-met reference costs).
- **Left of Q098** for the Sonnet round: O04, O05, O07, O09, Z12 (comments, quotations, counts), untouched.
- **Ledger**: no row changed; §7.6.5.1, §12.7.3 and Annex K stay `implemented`. No owner audit file edited;
  no teaching stage names a touched file.

**Gates.** `final.sh` (`-p` xfa-form, pdf-model, pdf-archive, pdf-script, corpus-classes, pdf-vfs-ffi and every
reverse dependency; pdf-model's corpus walk, `raster_golden` and `drawn_while_read` at `--profile gates`; fuzz
check), stamps equal: fmt 0, clippy 0, bins 0, Windows lint 0, nextest 0 (9651 of 9651; audit-diff failed 0,
expected 0), rustdoc 0, corpus 0, raster_golden 0, drawn_while_read 0, fuzz 0; conformance 100, its one failure
this paragraph's placeholder (`every_record_since_the_rule_states_its_gates`). Conformance alone, rerun on this
record: 0 (559 of 559).

# 3156 — A halftone's name is kept as a file of its own entry at 4f and 4e

2026-12-21, `pdf-viewer-lane4`, `round-3156` off `round-3154` (d25768a13). ADR 9447 (9448 to 9454 unused).

- **The ranking.** `--remedy-sites` over the nine shipped profiles at 2b, 2u, 2a, 4f and 4e, then
  `archive_unbuilt --who` over both corpora for every answer not carried out, then each witness converted
  under the profile. Held aside: Q2654's transfer rows, Q2645's language rows, the `supply` rows waiting on an
  operator's own value (an empty role map or tag, ADR 9294's container). Still refused at the site under
  `keep-everything`: `graphics/no-halftone-name` 7, `destination-profile-class-and-colour-space` 3,
  `halftone-type-is-one-or-five` 2, `no-halftone-origin-in-a-graphics-state` 1. The first was built.
- **Held texts**: §10.6.5.1 defines `HalftoneName` only as a halftone's byte string entry (Tables 128 to 132),
  §14.13.2 asks only a valid MIME type; no file format. **The choice (ADR 9447)** is ADR 9431's:
  `halftone-names.txt`, one line per halftone, `halftone 7 0 R: /HalftoneName <44656661756C74>`,
  `application/octet-stream`, `Source`. The rest of the halftone stays, so the name is all that leaves. The
  decision is `Configured` with `HalftoneNameRemoved` and `PRESERVED_HALFTONE_NAME`, which states the loss:
  a press holding a halftone of that name now screens with the dictionary's parameters.
- **Built.** `halftones.rs::name_file`; `config.rs` reads `keep` at that row alone, and an attachment there
  is refused at the four targets holding no file (`attaches_the_producers_own`); the attachment step files it
  (`statement_files`, `statement_keeping`); `lib.rs::preserved_by_attachment` picks the sentence.
  `keep-everything` states the row at 4f and 4e and `stop` elsewhere. Its unbuilt count falls by one at
  each target. `transfer.rs`'s `history` doc line, which sat above `file_for`, is back above `history`.
- **Test first.** `a_halftone_name_goes_and_is_kept_as_a_file_at_four_f_and_four_e` (was `Unauthorised`) and
  `a_halftone_name_kept_as_a_file_is_refused_where_the_target_holds_no_file` (the part 2 file loaded) pass.
- **The witnesses** (`--in-process`, `keep-everything`, before and after). `endchar.pdf`: refused at the
  row at 2b, 4f and 4e before; now converts at 4f and 4e, veraPDF passes both, the file answering Annex A's
  embedded file too. Isartor `6-5-3-t04-fail-b` and `-c`: now answered at the row and refused only at
  A2608's annotation rows. `reserve3.pdf`, `ESUjulyaugust2002.pdf`, veraPDF `6-2-5-t04-fail-a` (two copies):
  refused by Table 45, no `/ModDate`. At 2b each is refused at the row, by `stop` where the unbuilt
  `preserve` refused before. Both archive corpora against round 3154's run: the same lines.
- **Next**: `destination-profile-class-and-colour-space`'s `preserve`, where the replacement moves colour.
- Code: `pdf-archive-convert`'s `halftones.rs`, `config.rs`, `lib.rs`, `attach.rs` (docs), `prepare.rs`,
  `prepare/annotations_and_attachments.rs`, `transfer.rs` (a doc line), `tests/archive.rs`. Docs: ADR 9447,
  `doc/pdf-a-mitigations.md`, `doc/todo/66`, `doc/profiles/keep-everything.toml`. Ledger: §7.11.3, §7.11.4.1,
  §10.6.5.1, §14.13.2 stay `implemented`. Audit files: none. Teaching: the PDF/A walk's five stages and The
  whole walk re-read whole; Stages 1, 2, 3 and 5 corrected (Stage 1's "one key" was out of date); stamped.

**Gates.** `final.sh` over `pdf-archive-convert` and its 14 reverse dependencies on `round-3154` (stacked, not
brought to main), both stamps `589e95f599c6252d`: fmt, clippy, bins, windows 0; nextest 0 (3 834 of 3 834, 45
skipped); audit-diff 0 (failed 0, expected 0); doc, conformance (records left out), fuzz, gates bins 0; the
validator's corpus 0 and archive_corpus 0. Then `records` alone, after this paragraph: 0.

# 3108 — The encryption's `preserve` keeps its claim on the statement page

2026-12-20, `pdf-viewer-lane4`, `round-3108` stacked on `land-D` (05135788a), a normal round (lane 4). ADR 9062 (9063
to 9069 unused); question Q2608.

- **The re-rank** (`examples/archive_unbuilt`, clean source, alone): pdf.js and `doc/corpora`, 1450 of 1477 opened,
  0 unbuilt sites at 2b, 2u, 2a, 4, 4f and 4e; the veraPDF corpus, 2908 of 2908, 0 at every target. No ranked site.
- **`doc/todo/66`'s unbuilt `preserve`/`supply` rows by documents reached** (`--who`, pdf.js+corpora/veraPDF):
  `annotations/appearance-dictionary-holds-only-normal` 46/6 (keep-everything 4f, 4e); `metadata/extension-schema-
  container-fields` 11/35 (an empty operator's map); `graphics/no-transfer-function-in-a-graphics-state` 27/6 (4f, 4e,
  with an unread `evidence`); `forms/no-action-on-widget-or-field` 24/6 (4f XFDF); `file-structure/no-encryption` 23/4
  (keep-everything, all six); the rest 9 or fewer. The top row is the owner's: its catalogue entry calls the attachment
  "almost certainly not worth doing", and a form as a file needs a format; Q2608 recommends `stop`. The next two build
  nothing a shipped profile uses, the XFDF is past the round, so it took `no-encryption`.
- **Built** (ADR 9062): a `preserve` at `file-structure/no-encryption` takes the loss `encryption`; `record` names where
  the claim is kept, `report` and `history` wherever the loss is taken (ADR 1187), `page` on the statement page under
  the loss: the handler with `/V` and `/R`, a `Permitted:` or `Withheld:` line per Table 22 operation, and whether the
  owner password opened the source. Any other `record` word, and an `on-missing-password` other than `stop`, is
  refused by name. `Preservation` gains `keeps_the_claim`. Tests: three in `config.rs`, two in
  `tests/archive/every_loss_stated.rs` (a fixture withholding bit 5, converted under the shipped profile at part 4).
- **Before and after** (`quorra-transform archive --in-process --config doc/profiles/keep-everything.toml`, the clean
  release binary against this one, over the 27 witnesses): all 27 refused at 2b, 4 and 4f before; 14 now convert at 2b
  and the same 14 at 4, all 28 outputs veraPDF-compliant: `88702.pdf`, `simple-password-copy.pdf`,
  `simple-password-nocopy.pdf`, `encryption_nocopy.pdf`, `encryption_noprinting.pdf`, `encryption_notextaccess.pdf`,
  `PDFBOX-2725-878725.pdf`, pdf.js's `bug900822`, `issue17215`, `issue7665` and `pr6531_2`, and veraPDF's
  `6-1-3-t02-fail-a` under `PDF_A-2b` and under `PDF_A-4` and `7.16-t01-fail-a` under `PDF_UA-1`; the other 13 stay
  refused at other sites, and at 4f all 27 do. `archive_corpus` was not walked: no profile it sweeps states this row.
- **Found, not fixed**: `auth-event-ef-open.pdf` at 4f exits 2 on a stream §7.6's decryption refused, also on the clean
  binary under `as-shown` or `--authorise encryption`: a write error where a refusal is owed.
- Ledger: §7.6.4.2 stays `implemented`, gaining the statement entry and the fixture. `doc/pdf-a-mitigations.md`,
  `doc/todo/66` rewritten as *what is*; `how-a-document-becomes-pdfa.md` Stage 1 re-read whole (the encryption row's
  `preserve` now authorises its loss, ADR 9062 added to its note) and stamped with The whole walk, unchanged. No owner
  audit file edited. Left: Q2608; the signature rows' `record`; the write error above; the 4f XFDF.

**Gates.** `final.sh` over `pdf-archive-convert` and the 14 crates of round 3101's set, at 05135788a (stamp
`ac60b4285bee259a` at start and end): fmt 0, clippy 0, bins 0, windows 0, nextest 0 (3801 passed, 45 skipped;
audit-diff failed 0, expected 0, the manifest unchanged), doc 0, conf 100, fuzz 0. Conformance failed two tests: the
teaching stamp check, on 37 stages of other walks whose files the stacked `land-D` commits changed, and
`evidence`, on this record naming a scratch path, since corrected and rerun alone (3 passed). After this paragraph,
`cargo nextest run -p conformance --test records` ran alone: it fails only on the base's 3092 record, 44 lines.

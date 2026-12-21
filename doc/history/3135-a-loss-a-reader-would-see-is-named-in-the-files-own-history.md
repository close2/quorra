# 3135 — A loss a reader would see is named in the file's own history

2026-12-21, `pdf-viewer-lane5`, `round-3135` on `main` (04b25a283), an audit-queue round (lane 5). ADRs 9278 to 9283.
Review 2390's Q07, review 2389's S06 and review 2388's Y21, Y20, Y15 and Y12, each re-checked open on `main` first.

- **Q07 (ADR 9278).** `prepare/named_rewrites.rs` names the rewrites the audit listed as unrecorded (the JPEG 2000
  colour boxes, a halftone replaced or its origin removed, `/DefaultRGB`, an image's `/Alternates` and `/OPI`, a form's
  `/OPI`, blend mode, rendering intent, annotation flags, page boundary, extra appearance states, `NeedAppearances`, the
  two language rewrites, a signature's value) in one `xmpMM:History` entry each: clause, rewrite, loss, places, objects.
  The entry is a condition of the rewrite, put on `decide` because several rows route on a preparation rather than on
  `obstacle`. `glyphs-from-to-unicode` was already in the substitution's entry. Four tests failed on `main`; three
  outputs pass veraPDF (PDF/A-4). Three older tests that searched the whole file for `/OPI` or `HTO` now search outside
  the packet, which names the key. Left: the signature removal `signature_decision` asks with no failed signature row.
- **S06 (ADR 9279).** The 12.6.4.9 and 13.3 notes open with the player; a `ledger_notes` gate holds every row naming
  `viewer-host/src/sound.rs` to neither retired sentence. The 7.4.10 note says what reader and writer now do.
- **Y21 (ADR 9280).** `/V 1` beside `/R 2` or `/R 3` is Table 21's pair by Table 22's bits 9, 11 and 12 in `/P`.
- **Y20 (ADR 9281).** The writer takes a stream's crypt filter from a first `/Crypt` stage only, as the reader does; a
  later `/Crypt … /Name /Identity` had written an `/StmF` stream in the clear.
- **Y15 (ADR 9282).** `quorra.h`'s two comments name `ENFORCE` at `WARN` and `READ_ONLY` at `ON`.
- **Y12 (ADR 9283).** `Level::validation` holds h) and the status run apart; the report names the one that failed.
- **Left:** Y17 and Y18 (round 3112 is not on `main`); Y03, Y04, Y07, Y08, S04, S05, S07 by the brief.
- **Corpora.** The converter's corpus (veraPDF's, pdf.js's and `doc/corpora`'s collections) and the
  validator's corpus ran on `main`'s source and on this one: the sorted result lines are identical, so no verdict moved and
  no document is refused for want of a place in its packet (ADR 9278) or by Y21's pairing.

**Gates.** `final.sh` on the final source (branch at `main`; the source stamp is the same before and after): fmt 0,
  clippy `-D warnings --all-targets` over the ten crates and `conformance` 0, worker bins 0, Windows lint 0, nextest
  `--lib --bins --tests` 0 (9292 passed, failures equal to `expected-failures-current.json`'s: none), rustdoc
  `-D warnings --document-private-items` 0, conformance without `records` 0 (564 passed), `fuzz` `cargo check --bins` 0.
  pdf-model's `corpus`, `raster_golden` and `drawn_while_read` in the `gates` profile: the stage's 101 was the scratch
  target still naming a deleted source copy; rerun in a fresh scratch target it is 0 (19 passed, 5 skipped). `records` ran
  alone after this paragraph.

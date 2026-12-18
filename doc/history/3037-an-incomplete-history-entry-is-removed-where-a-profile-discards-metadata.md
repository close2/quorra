# 3037 — An incomplete history entry is removed where a profile discards metadata

2026-12-18, `pdf-viewer-lane4`, `round-3037` (`main` at d78da1ad8), a normal round (lane 4). ADRs 8501–8502.

- **Re-rank.** `not-built-yet` refusals under the shipped profiles, documents × levels: in the real
  producers' files the Type 1 format (17 files; `BlueScale` past section 5.6 in eight), fonts not
  embedded (22, many sentences), CFF format (5), sfnt format (5); in veraPDF the write mode (4), then
  six groups of two, part 4's provenance and collection pair among them. Read for what the file
  states (ADR 8469): `BlueScale` is the producer's value (ADRs 7325, 8023); the CFF group's Private
  DICT runs past a program whose Flate data fails its Adler check, bytes the file no longer holds;
  the write mode is ADR 8487's. Each rule binds every level, so no kind moves to `not-this-target`.
- **Built (ADR 8501).** `metadata/provenance-recorded-action-fields-four`: an `xmpMM:History` entry
  stating no `action` or no `when` is removed (`prepare/history_entries.rs`, the newest `Edited`
  writer), the loss `metadata-property`, each cut entry's fields in the conversion's own entry.
  `pdf_archive::incomplete_history_entries` is the row's own reading by position. `as-if-printed`
  and `as-shown` take `discard`; `only-metadata-loss` and `keep-everything` keep their `stop`.
  `pdf_model::xmp`'s editor asked for the history's landmark before the items property, so a cut
  naming `xmpMM:History` removed nothing: fixed, with a test. veraPDF `6-7-5-t01-pass-b`, `-c` at 4,
  both profiles: refused (exit 4) → converted (exit 0), each output veraPDF compliant; `-pass-a`
  converted before and after.
- **Collection pair (ADR 8502).** `6-2-10-3-1` `a`/`b`: CMap Adobe-Japan1, CIDFont Adobe-Identity,
  program Adobe-Korea1. §9.7.4.2 favours the program, §9.10.2's third method reads the CMap, and
  `Identity-H` (§9.7.5.2) keeps the CIDs but drops that reading; nothing ranks them. The refusal
  stays, and its sentence (`THREE_COLLECTIONS`) now says three collections are named.
- **Tests.** `tests/archive/history_entries_cut.rs` (cut under `as-shown`, output conforms; refused
  under `only-metadata-loss`), fails on the old source; a Korea1 program keeps the refusal in
  `collection_from_program.rs`; units in `xmp.rs` and `history_entries.rs`.
- Ledger: ISO 19005 rows are not ledger clauses; §9.7.4.2, §9.10.2 implemented → implemented.
  Teaching: pdfa *The whole walk*, *Stages 2, 3, 5* re-read whole after the last edit, *Stages 1, 4*
  whole this round; Stage 3 names the cut; stamped. Audit files: none. `doc/todo/72` §4,
  `doc/todo/66`, `pdf-a-mitigations.md`, `pdfa-remedies.md` updated.
- Left: the Type 1 `BlueScale` group, the largest, stays the producer's value until a reading of
  section 5.6 says what a reader does past it.

**Gates.** `final.sh` over `pdf-model`, `pdf-archive`, `pdf-archive-convert` and every reverse
dependency (32 crates): fmt, clippy, bins, windows, fuzz, nextest (9429 passed), audit-diff (failed 0,
expected 0), doc, gates bins, pdf-model's corpus, raster_golden and drawn_while_read, the archive
validator corpus and `archive_corpus`: each 0. conformance 100, on this paragraph alone while it was
pending; rerun on the filled record, 0. The stamps are equal (76b823ee0786439d) at the run's start
and end.

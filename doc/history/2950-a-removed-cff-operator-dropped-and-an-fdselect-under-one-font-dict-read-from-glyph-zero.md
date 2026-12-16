# 2950 — A removed CFF operator dropped, and an `FDSelect` under one Font DICT read from glyph 0

2026-12-15, `pdf-viewer-lane4`, `round-2950` (`main` at 74cca209f), a clause round. ADRs 7805, 7806.

- **`.5 12 15` (ADR 7805).** `10531_2004_Article_5096977` (`MathematicalPi-One`) and `507618` (two
  subsets) end a Private DICT with a well-formed real `.5` and `12 15`. Technical Note #5176's Appendix A
  says the 16 March 2000 edition removed `ForceBoldThreshhold` from Table 23, and Appendix H lists
  `12 15` reserved: under the edition ISO 32000-2 cites the entry states nothing, so
  `with_layout_followed` drops it, operands and operator. Any other reserved operator, `12 16` included,
  stays refused by name.
- **`bug1146106` (ADR 7806, amending ADR 7277).** Its format 3 `FDSelect` is one range from glyph 1,
  FD 0, under one Font DICT. Section 19 says the first range must start at glyph 0, so it is not
  valid as written; it is not ambiguous, since an FD index accesses a Font DICT of the INDEX and
  under one every index the format can state is 0. The restatement writes `first` as 0 in place; the
  reader reads it so (`cff::selected_font_dict`, every route of `cff.rs` and `cff_cids_given.rs`), where
  glyph 0 failed as `selects no subfont`. Two Font DICTs or more keep the refusal.
- **All three convert** under `as-if-printed` at 2b and 4, the CFF row *changed, losing nothing*;
  veraPDF passes all six outputs. The rewrite's sentence names the two new restatements.
- **Corpus** (`archive_corpus`'s real-producer sweeps, against round 2948's log as sorted lines; nothing
  else moved). `fonts/compact-font-programs-follow-their-format` lists 2 where it listed 5 (corpora:
  `020747`, `178360`, `477139`) and 2 where it listed 3 (pdf.js: `bug1308536`, `issue8097_reduced`),
  in all eight sweeps. Converted, corpora: `as-if-printed` 438→440 at 2b and 448→450 at 4,
  `as-shown` 404→405 and 413→414, `state-every-loss` 403→404 and 410→411 (one file refuses on another
  row there); pdf.js +1 under each of the four profiles at both parts (`bug1146106`). The veraPDF sweep,
  the validator's corpus, `pdf-model`'s `corpus`, `raster_golden` and `drawn_while_read` are unchanged.
- **Left.** PDF/UA's `PartNotMet` naming its findings with their tolerances: `Unshown` is a public
  `Copy` enum used in 22 files across `pdf-model`, `pdf-transform` and `pdf-archive-convert`, and a
  `Vec<Unmet>` in it ends `Copy`; it is a round of its own.
- Teaching: `how-a-glyph-reaches-the-screen.md` Stage 2 names `selected_font_dict`; it and the whole walk,
  and `how-a-document-becomes-pdfa.md` Stage 3 and the whole walk, re-read whole and stamped. Ledger: §9.9's
  note, no status. No audit file, no question.

**Gates.** `final.sh` (both stamps 405c71cc1766db61), `-p` set `pdf-font`, `pdf-archive-convert` and every
reverse dependency of `pdf-font` (33 crates): fmt 0, clippy 0, bins 0, windows 0, nextest 0 (9 971 of 9 971,
85 skipped), audit-diff 0 (failed 0, expected 0), doc 0, fuzz 0, gates bins 0, `pdf-model` corpus 0,
raster_golden 0, drawn_while_read 0, the validator's corpus 0, the converter's corpus 0. Conformance 100,
failing only this paragraph's placeholder; rerun alone after it was written: 0 (549 of 549).
